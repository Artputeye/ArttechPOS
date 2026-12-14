use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, patch, put},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use super::{AppState, auth};

#[derive(Debug, Serialize)]
struct ApiError {
    code: &'static str,
    message: &'static str,
}

impl ApiError {
    fn response(
        status: StatusCode,
        code: &'static str,
        message: &'static str,
    ) -> (StatusCode, Json<Self>) {
        (status, Json(Self { code, message }))
    }
    fn internal() -> (StatusCode, Json<Self>) {
        Self::response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "An internal error occurred",
        )
    }
    fn forbidden() -> (StatusCode, Json<Self>) {
        Self::response(
            StatusCode::FORBIDDEN,
            "forbidden",
            "You are not allowed to manage staff accounts",
        )
    }
}

#[derive(Debug, Serialize, FromRow)]
struct UserListItem {
    id: Uuid,
    username: String,
    email: Option<String>,
    display_name: String,
    is_active: bool,
    password_reset_required: bool,
    roles: Vec<String>,
    created_at: DateTime<Utc>,
    last_login_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
struct CreateUserRequest {
    username: String,
    email: Option<String>,
    display_name: String,
    role_code: String,
    temporary_password: String,
}

#[derive(Debug, Deserialize)]
struct UpdateUserRequest {
    display_name: String,
    email: Option<String>,
    reason: String,
}

#[derive(Debug, Deserialize)]
struct UpdateStatusRequest {
    is_active: bool,
    reason: String,
}

#[derive(Debug, Deserialize)]
struct AssignRoleRequest {
    role_code: String,
    reason: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_users).post(create_user))
        .route("/{user_id}", get(get_user).patch(update_user))
        .route("/{user_id}/status", patch(update_status))
        .route("/{user_id}/role", put(assign_role))
}

async fn authorize(
    state: &AppState,
    headers: &axum::http::HeaderMap,
    permission: &'static str,
) -> Result<Uuid, (StatusCode, Json<ApiError>)> {
    let actor = auth::authenticated_user_id(&state.pool, &state.auth, headers)
        .await
        .map_err(|(status, _)| {
            if status == StatusCode::INTERNAL_SERVER_ERROR {
                ApiError::internal()
            } else {
                ApiError::response(status, "unauthorized", "A valid session is required")
            }
        })?;
    super::authz::require_permission(&state.pool, actor, permission).await.map_err(|error| {
        tracing::warn!(actor_id = %actor, permission, error = ?error, "user administration permission denied");
        ApiError::forbidden()
    })?;
    Ok(actor)
}

fn validate_reason(reason: &str) -> bool {
    (10..=500).contains(&reason.trim().chars().count())
}

fn validate_role(role: &str) -> bool {
    matches!(role, "manager" | "cashier")
}

async fn list_users(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<Json<Vec<UserListItem>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "users.read").await?;
    let users = sqlx::query_as::<_, UserListItem>(
        "SELECT u.id, u.username, u.email, u.display_name, u.is_active,
                u.password_reset_required,
                COALESCE(array_agg(r.code ORDER BY r.code) FILTER (WHERE r.code IS NOT NULL), ARRAY[]::VARCHAR[]) AS roles,
                u.created_at, u.last_login_at
         FROM app_user u
         LEFT JOIN user_role ur ON ur.user_id = u.id
         LEFT JOIN role r ON r.id = ur.role_id
         GROUP BY u.id
         ORDER BY u.created_at DESC, u.username ASC"
    ).fetch_all(&state.pool).await.map_err(|error| {
        tracing::error!(error = %error, "staff account list failed");
        ApiError::internal()
    })?;
    Ok(Json(users))
}

async fn get_user(
    State(state): State<AppState>,
    Path(user_id): Path<Uuid>,
    headers: axum::http::HeaderMap,
) -> Result<Json<UserListItem>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "users.read").await?;
    let user = sqlx::query_as::<_, UserListItem>(
        "SELECT u.id, u.username, u.email, u.display_name, u.is_active,
                u.password_reset_required,
                COALESCE(array_agg(r.code ORDER BY r.code) FILTER (WHERE r.code IS NOT NULL), ARRAY[]::VARCHAR[]) AS roles,
                u.created_at, u.last_login_at
         FROM app_user u
         LEFT JOIN user_role ur ON ur.user_id = u.id
         LEFT JOIN role r ON r.id = ur.role_id
         WHERE u.id = $1
         GROUP BY u.id"
    ).bind(user_id).fetch_optional(&state.pool).await.map_err(|error| {
        tracing::error!(error = %error, "staff account detail lookup failed");
        ApiError::internal()
    })?.ok_or_else(|| ApiError::response(StatusCode::NOT_FOUND, "user_not_found", "The requested user was not found"))?;
    Ok(Json(user))
}
async fn create_user(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(input): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<UserListItem>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "users.create").await?;
    let username = input.username.trim().to_lowercase();
    let display_name = input.display_name.trim();
    let email = input
        .email
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if !(3..=80).contains(&username.chars().count())
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        || !(1..=160).contains(&display_name.chars().count())
        || email.is_some_and(|value| value.len() > 254 || !value.contains('@'))
        || !validate_role(&input.role_code)
        || !(8..=128).contains(&input.temporary_password.chars().count())
    {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_user",
            "Check the account fields, role, and temporary password",
        ));
    }
    let password_hash = auth::hash_password(&input.temporary_password).map_err(|error| {
        tracing::error!(error = %error, "temporary password hashing failed");
        ApiError::internal()
    })?;
    let user_id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "create user transaction failed");
        ApiError::internal()
    })?;
    sqlx::query("SELECT pg_advisory_xact_lock(7419202601)")
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "user administration lock failed");
            ApiError::internal()
        })?;
    let role_id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM role WHERE code = $1")
        .bind(&input.role_code)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "role lookup failed");
            ApiError::internal()
        })?
        .ok_or_else(|| {
            ApiError::response(
                StatusCode::BAD_REQUEST,
                "invalid_role",
                "The selected role is not available",
            )
        })?;
    sqlx::query(
        "INSERT INTO app_user (id, username, email, password_hash, display_name, is_active, password_reset_required)
         VALUES ($1, $2, $3, $4, $5, TRUE, TRUE)"
    ).bind(user_id).bind(&username).bind(email).bind(password_hash).bind(display_name)
        .execute(&mut *tx).await.map_err(|error| {
            if matches!(&error, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505")) {
                return ApiError::response(StatusCode::CONFLICT, "user_conflict", "The username or email is already in use");
            }
            tracing::error!(error = %error, "staff account creation failed");
            ApiError::internal()
        })?;
    sqlx::query("INSERT INTO user_role (user_id, role_id) VALUES ($1, $2)")
        .bind(user_id)
        .bind(role_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "initial role assignment failed");
            ApiError::internal()
        })?;
    sqlx::query(
        "INSERT INTO audit_log (id, actor_user_id, action, entity_type, entity_id, after_data)
         VALUES ($1, $2, 'users.created', 'app_user', $3, jsonb_build_object('username', $4, 'role', $5, 'is_active', TRUE))"
    ).bind(Uuid::new_v4()).bind(actor).bind(user_id).bind(&username).bind(&input.role_code)
        .execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error = %error, "user creation audit failed");
            ApiError::internal()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "user creation commit failed");
        ApiError::internal()
    })?;
    let user = sqlx::query_as::<_, UserListItem>(
        "SELECT u.id, u.username, u.email, u.display_name, u.is_active, u.password_reset_required,
                ARRAY[$2::VARCHAR] AS roles, u.created_at, u.last_login_at
         FROM app_user u WHERE u.id = $1",
    )
    .bind(user_id)
    .bind(&input.role_code)
    .fetch_one(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "created user reload failed");
        ApiError::internal()
    })?;
    Ok((StatusCode::CREATED, Json(user)))
}

async fn update_user(
    State(state): State<AppState>,
    Path(user_id): Path<Uuid>,
    headers: axum::http::HeaderMap,
    Json(input): Json<UpdateUserRequest>,
) -> Result<StatusCode, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "users.update").await?;
    let display_name = input.display_name.trim().to_owned();
    let email = input
        .email
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let reason = input.reason.trim().to_owned();
    if !(1..=160).contains(&display_name.chars().count())
        || email
            .as_ref()
            .is_some_and(|value| value.len() > 254 || !value.contains('@'))
        || !validate_reason(&reason)
    {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_user",
            "Check the display name, email, and reason",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "user update transaction failed");
        ApiError::internal()
    })?;
    sqlx::query("SELECT pg_advisory_xact_lock(7419202601)")
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "user update lock failed");
            ApiError::internal()
        })?;
    let before = sqlx::query_as::<_, (String, Option<String>)>(
        "SELECT display_name, email FROM app_user WHERE id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "user update target lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::NOT_FOUND,
            "user_not_found",
            "The requested user was not found",
        )
    })?;
    sqlx::query(
        "UPDATE app_user SET display_name = $2, email = $3, updated_at = NOW() WHERE id = $1",
    )
    .bind(user_id)
    .bind(&display_name)
    .bind(email.as_deref())
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        if matches!(&error, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505")) {
            return ApiError::response(
                StatusCode::CONFLICT,
                "user_conflict",
                "The email is already in use",
            );
        }
        tracing::error!(error = %error, "staff account update failed");
        ApiError::internal()
    })?;
    sqlx::query(
        "INSERT INTO audit_log (id, actor_user_id, action, entity_type, entity_id, reason, before_data, after_data)
         VALUES ($1, $2, 'users.profile.updated', 'app_user', $3, $4,
                 jsonb_build_object('display_name', $5, 'email', $6),
                 jsonb_build_object('display_name', $7, 'email', $8))",
    )
    .bind(Uuid::new_v4())
    .bind(actor)
    .bind(user_id)
    .bind(&reason)
    .bind(&before.0)
    .bind(&before.1)
    .bind(&display_name)
    .bind(email.as_deref())
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "user profile audit failed");
        ApiError::internal()
    })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "user update commit failed");
        ApiError::internal()
    })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn update_status(
    State(state): State<AppState>,
    Path(user_id): Path<Uuid>,
    headers: axum::http::HeaderMap,
    Json(input): Json<UpdateStatusRequest>,
) -> Result<StatusCode, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "users.update").await?;
    if !validate_reason(&input.reason) {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_reason",
            "A reason between 10 and 500 characters is required",
        ));
    }
    if actor == user_id && !input.is_active {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "self_deactivation",
            "You cannot deactivate your own account",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "status update transaction failed");
        ApiError::internal()
    })?;
    sqlx::query("SELECT pg_advisory_xact_lock(7419202601)")
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "user administration lock failed");
            ApiError::internal()
        })?;
    let target = sqlx::query_as::<_, (bool, bool)>(
        "SELECT u.is_active, EXISTS(SELECT 1 FROM user_role ur JOIN role r ON r.id = ur.role_id WHERE ur.user_id = u.id AND r.code = 'manager')
         FROM app_user u WHERE u.id = $1 FOR UPDATE"
    ).bind(user_id).fetch_optional(&mut *tx).await.map_err(|error| {
        tracing::error!(error = %error, "status target lookup failed");
        ApiError::internal()
    })?.ok_or_else(|| ApiError::response(StatusCode::NOT_FOUND, "user_not_found", "The requested user was not found"))?;
    if target.0 == input.is_active {
        tx.commit().await.map_err(|error| {
            tracing::error!(error = %error, "status no-op commit failed");
            ApiError::internal()
        })?;
        return Ok(StatusCode::NO_CONTENT);
    }
    if !input.is_active && target.1 {
        let managers = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM app_user u JOIN user_role ur ON ur.user_id = u.id JOIN role r ON r.id = ur.role_id
             WHERE u.is_active = TRUE AND r.code = 'manager'"
        ).fetch_one(&mut *tx).await.map_err(|error| {
            tracing::error!(error = %error, "active manager count failed");
            ApiError::internal()
        })?;
        if managers <= 1 {
            return Err(ApiError::response(
                StatusCode::CONFLICT,
                "last_manager",
                "The last active Manager account cannot be deactivated",
            ));
        }
    }
    sqlx::query("UPDATE app_user SET is_active = $2, auth_version = auth_version + 1, updated_at = NOW() WHERE id = $1")
        .bind(user_id).bind(input.is_active).execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error = %error, "account status update failed");
            ApiError::internal()
        })?;
    sqlx::query("UPDATE refresh_token SET revoked_at = COALESCE(revoked_at, NOW()) WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user_id).execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error = %error, "status session revocation failed");
            ApiError::internal()
        })?;
    sqlx::query(
        "INSERT INTO audit_log (id, actor_user_id, action, entity_type, entity_id, reason, before_data, after_data)
         VALUES ($1, $2, 'users.status.changed', 'app_user', $3, $4, jsonb_build_object('is_active', $5), jsonb_build_object('is_active', $6))"
    ).bind(Uuid::new_v4()).bind(actor).bind(user_id).bind(input.reason.trim()).bind(target.0).bind(input.is_active)
        .execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error = %error, "status change audit failed");
            ApiError::internal()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "status update commit failed");
        ApiError::internal()
    })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn assign_role(
    State(state): State<AppState>,
    Path(user_id): Path<Uuid>,
    headers: axum::http::HeaderMap,
    Json(input): Json<AssignRoleRequest>,
) -> Result<StatusCode, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "users.roles.assign").await?;
    if !validate_role(&input.role_code) || !validate_reason(&input.reason) {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_role_or_reason",
            "Choose a supported role and provide a reason between 10 and 500 characters",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "role assignment transaction failed");
        ApiError::internal()
    })?;
    sqlx::query("SELECT pg_advisory_xact_lock(7419202601)")
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "user administration lock failed");
            ApiError::internal()
        })?;
    let target_exists =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM app_user WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error = %error, "role target lookup failed");
                ApiError::internal()
            })?
            .is_some();
    if !target_exists {
        return Err(ApiError::response(
            StatusCode::NOT_FOUND,
            "user_not_found",
            "The requested user was not found",
        ));
    }
    let old_role = sqlx::query_scalar::<_, String>(
        "SELECT CASE WHEN EXISTS (
             SELECT 1 FROM user_role ur JOIN role r ON r.id = ur.role_id
             WHERE ur.user_id = $1 AND r.code = 'manager'
         ) THEN 'manager' ELSE (
             SELECT r.code FROM user_role ur JOIN role r ON r.id = ur.role_id
             WHERE ur.user_id = $1 ORDER BY r.code LIMIT 1
         ) END",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "current role lookup failed");
        ApiError::internal()
    })?;
    if old_role.as_deref() == Some(&input.role_code) {
        tx.commit().await.map_err(|error| {
            tracing::error!(error = %error, "role no-op commit failed");
            ApiError::internal()
        })?;
        return Ok(StatusCode::NO_CONTENT);
    }
    if old_role.as_deref() == Some("manager") && input.role_code != "manager" {
        let active = sqlx::query_scalar::<_, bool>("SELECT is_active FROM app_user WHERE id = $1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error = %error, "manager active state lookup failed");
                ApiError::internal()
            })?;
        if active {
            let managers = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM app_user u JOIN user_role ur ON ur.user_id = u.id JOIN role r ON r.id = ur.role_id
                 WHERE u.is_active = TRUE AND r.code = 'manager'"
            ).fetch_one(&mut *tx).await.map_err(|error| {
                tracing::error!(error = %error, "active manager count failed");
                ApiError::internal()
            })?;
            if managers <= 1 {
                return Err(ApiError::response(
                    StatusCode::CONFLICT,
                    "last_manager",
                    "The last active Manager cannot be assigned another role",
                ));
            }
        }
    }
    let role_id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM role WHERE code = $1")
        .bind(&input.role_code)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "new role lookup failed");
            ApiError::internal()
        })?
        .ok_or_else(|| {
            ApiError::response(
                StatusCode::BAD_REQUEST,
                "invalid_role",
                "The selected role is not available",
            )
        })?;
    sqlx::query("DELETE FROM user_role WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "old role removal failed");
            ApiError::internal()
        })?;
    sqlx::query("INSERT INTO user_role (user_id, role_id) VALUES ($1, $2)")
        .bind(user_id)
        .bind(role_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "new role assignment failed");
            ApiError::internal()
        })?;
    sqlx::query(
        "UPDATE app_user SET auth_version = auth_version + 1, updated_at = NOW() WHERE id = $1",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "role change token invalidation failed");
        ApiError::internal()
    })?;
    sqlx::query("UPDATE refresh_token SET revoked_at = COALESCE(revoked_at, NOW()) WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user_id).execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error = %error, "role change session revocation failed");
            ApiError::internal()
        })?;
    sqlx::query(
        "INSERT INTO audit_log (id, actor_user_id, action, entity_type, entity_id, reason, before_data, after_data)
         VALUES ($1, $2, 'users.role.changed', 'app_user', $3, $4, jsonb_build_object('role', $5), jsonb_build_object('role', $6))"
    ).bind(Uuid::new_v4()).bind(actor).bind(user_id).bind(input.reason.trim()).bind(old_role).bind(&input.role_code)
        .execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error = %error, "role change audit failed");
            ApiError::internal()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "role assignment commit failed");
        ApiError::internal()
    })?;
    Ok(StatusCode::NO_CONTENT)
}
