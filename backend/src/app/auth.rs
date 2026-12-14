use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{
    Json, Router,
    extract::{ConnectInfo, Path, State},
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{AUTHORIZATION, CACHE_CONTROL, COOKIE, HOST, ORIGIN, RETRY_AFTER, SET_COOKIE},
    },
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration as ChronoDuration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use rand::{RngCore, rngs::OsRng as TokenRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use std::net::SocketAddr;
use uuid::Uuid;

use super::AppState;

const ISSUER: &str = "arttechpos";
const REFRESH_TOKEN_BYTES: usize = 48;
const REFRESH_COOKIE_NAME: &str = "arttechpos_refresh";
const REQUEST_MARKER_HEADER: &str = "x-arttechpos-request";

#[derive(Clone)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub access_token_ttl_seconds: u64,
    pub refresh_token_ttl_days: i64,
    pub refresh_cookie_secure: bool,
    pub login_max_attempts: i32,
    pub login_ip_max_attempts: i32,
    pub login_window_seconds: i64,
    pub login_lockout_seconds: i64,
    pub trusted_proxy_ips: Vec<ipnet::IpNet>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    iss: String,
    iat: usize,
    exp: usize,
    jti: String,
    auth_version: i64,
}

#[derive(Debug, Serialize)]
pub(super) struct ApiError {
    code: &'static str,
    message: &'static str,
}

impl ApiError {
    fn new(
        status: StatusCode,
        code: &'static str,
        message: &'static str,
    ) -> (StatusCode, Json<Self>) {
        (status, Json(Self { code, message }))
    }

    fn unauthorized() -> (StatusCode, Json<Self>) {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Invalid credentials or session",
        )
    }

    fn forbidden() -> (StatusCode, Json<Self>) {
        Self::new(
            StatusCode::FORBIDDEN,
            "request_rejected",
            "The request could not be verified",
        )
    }

    fn internal() -> (StatusCode, Json<Self>) {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "An internal error occurred",
        )
    }
}

#[derive(Debug, Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Debug, Serialize)]
struct TokenResponse {
    access_token: String,
    #[serde(skip_serializing)]
    refresh_token: String,
    token_type: &'static str,
    expires_in: u64,
    user: UserView,
}

#[derive(Debug, Serialize)]
struct UserView {
    id: Uuid,
    username: String,
    display_name: String,
    roles: Vec<String>,
    permissions: Vec<String>,
    password_reset_required: bool,
}

#[derive(sqlx::FromRow)]
struct UserRecord {
    id: Uuid,
    username: String,
    password_hash: String,
    display_name: String,
    is_active: bool,
    password_reset_required: bool,
    auth_version: i64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/login", post(login))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/me", get(me).patch(update_display_name))
        .route("/password/change", post(change_password))
        .route("/users/{user_id}/password-reset", post(reset_password))
}

async fn login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<LoginRequest>,
) -> Result<Response, Response> {
    let client_ip =
        super::client_ip::resolve(peer.ip(), &headers, &state.auth.trusted_proxy_ips).to_string();
    let identifier = input.username.trim().to_lowercase();

    let retry_after =
        super::login_rate_limit::consume(&state.pool, &state.auth, &identifier, &client_ip)
            .await
            .map_err(|error| {
                tracing::error!(error = %error, "login rate-limit check failed");
                ApiError::internal().into_response()
            })?;
    if let Some(seconds) = retry_after {
        let mut response = (
            StatusCode::TOO_MANY_REQUESTS,
            Json(ApiError {
                code: "rate_limited",
                message: "Too many login attempts. Try again later.",
            }),
        )
            .into_response();
        response.headers_mut().insert(
            RETRY_AFTER,
            HeaderValue::from_str(&seconds.to_string())
                .unwrap_or_else(|_| HeaderValue::from_static("900")),
        );
        return Err(response);
    }

    if identifier.is_empty() || input.password.is_empty() {
        return Err(ApiError::unauthorized().into_response());
    }

    let user = sqlx::query_as::<_, UserRecord>(
        "SELECT id, username, password_hash, display_name, is_active, password_reset_required, auth_version
         FROM app_user WHERE username = $1 OR email = $1 LIMIT 1",
    )
    .bind(input.username.trim())
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "authentication user lookup failed");
        ApiError::internal().into_response()
    })?;

    let Some(user) = user else {
        return Err(ApiError::unauthorized().into_response());
    };

    let parsed_hash = PasswordHash::new(&user.password_hash).map_err(|error| {
        tracing::error!(error = %error, "stored password hash is invalid");
        ApiError::internal().into_response()
    })?;
    if Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed_hash)
        .is_err()
        || !user.is_active
    {
        return Err(ApiError::unauthorized().into_response());
    }

    super::login_rate_limit::clear_account(&state.pool, &identifier)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "failed to clear successful login attempts");
            ApiError::internal().into_response()
        })?;

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "failed to start login transaction");
        ApiError::internal().into_response()
    })?;
    sqlx::query("UPDATE app_user SET last_login_at = NOW() WHERE id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "failed to update last login");
            ApiError::internal().into_response()
        })?;
    insert_audit(
        &mut tx,
        Some(user.id),
        "auth.login.succeeded",
        "app_user",
        user.id,
    )
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "failed to write login audit event");
        ApiError::internal().into_response()
    })?;

    let response = issue_session(&state.pool, &state.auth, &user, None)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "failed to issue authentication session");
            ApiError::internal().into_response()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "failed to commit login transaction");
        ApiError::internal().into_response()
    })?;

    let cookie = refresh_cookie(
        &response.refresh_token,
        state.auth.refresh_token_ttl_days,
        state.auth.refresh_cookie_secure,
    )
    .map_err(|error| {
        tracing::error!(error = %error, "failed to create refresh cookie");
        ApiError::internal().into_response()
    })?;
    let mut http_response = Json(response).into_response();
    http_response.headers_mut().insert(SET_COOKIE, cookie);
    http_response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(http_response)
}

async fn refresh(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    ensure_cookie_request(&headers, state.auth.refresh_cookie_secure)?;
    let refresh_token = refresh_token_from_cookie(&headers).ok_or_else(ApiError::unauthorized)?;
    let token_hash = hash_refresh_token(refresh_token);
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "failed to start refresh transaction");
        ApiError::internal()
    })?;

    let row = sqlx::query_as::<
        _,
        (
            Uuid,
            Uuid,
            chrono::DateTime<Utc>,
            Option<chrono::DateTime<Utc>>,
            Uuid,
        ),
    >(
        "SELECT rt.id, rt.user_id, rt.expires_at, rt.revoked_at, rt.family_id
         FROM refresh_token rt WHERE rt.token_hash = $1 FOR UPDATE",
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "refresh token lookup failed");
        ApiError::internal()
    })?;

    let Some((token_id, user_id, expires_at, revoked_at, family_id)) = row else {
        return Err(ApiError::unauthorized());
    };

    if revoked_at.is_some() {
        // A rotated token was replayed. Revoke every token in its family.
        sqlx::query(
            "UPDATE refresh_token
             SET revoked_at = COALESCE(revoked_at, NOW())
             WHERE family_id = $1",
        )
        .bind(family_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "refresh token family revocation failed");
            ApiError::internal()
        })?;
        tx.commit().await.map_err(|error| {
            tracing::error!(error = %error, "failed to commit refresh token family revocation");
            ApiError::internal()
        })?;
        return Err(ApiError::unauthorized());
    }

    if expires_at <= Utc::now() {
        sqlx::query("UPDATE refresh_token SET revoked_at = NOW() WHERE id = $1")
            .bind(token_id)
            .execute(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error = %error, "expired refresh token revocation failed");
                ApiError::internal()
            })?;
        tx.commit().await.map_err(|error| {
            tracing::error!(error = %error, "failed to commit expired refresh token revocation");
            ApiError::internal()
        })?;
        return Err(ApiError::unauthorized());
    }

    let user = sqlx::query_as::<_, UserRecord>(
        "SELECT id, username, password_hash, display_name, is_active, password_reset_required, auth_version FROM app_user WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "refresh user lookup failed");
        ApiError::internal()
    })?;
    let Some(user) = user.filter(|user| user.is_active) else {
        tx.rollback().await.map_err(|error| {
            tracing::error!(error = %error, "failed to rollback inactive refresh session");
            ApiError::internal()
        })?;
        return Err(ApiError::unauthorized());
    };

    let new_refresh = create_refresh_token();
    let new_hash = hash_refresh_token(&new_refresh);
    let new_id = Uuid::new_v4();
    let new_expires = Utc::now() + ChronoDuration::days(state.auth.refresh_token_ttl_days);
    sqlx::query("UPDATE refresh_token SET revoked_at = NOW() WHERE id = $1")
        .bind(token_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "old refresh token revocation failed");
            ApiError::internal()
        })?;
    sqlx::query(
        "INSERT INTO refresh_token (id, user_id, token_hash, expires_at, family_id)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(new_id)
    .bind(user_id)
    .bind(new_hash)
    .bind(new_expires)
    .bind(family_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "refresh token rotation insert failed");
        ApiError::internal()
    })?;

    let user_view = load_user_view(&mut tx, &user).await.map_err(|error| {
        tracing::error!(error = %error, "refresh user permissions lookup failed");
        ApiError::internal()
    })?;
    let access_token =
        create_access_token(&state.auth, user.id, user.auth_version).map_err(|error| {
            tracing::error!(error = %error, "access token creation failed");
            ApiError::internal()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "failed to commit refresh token rotation");
        ApiError::internal()
    })?;

    let response_body = TokenResponse {
        access_token,
        refresh_token: new_refresh.clone(),
        token_type: "Bearer",
        expires_in: state.auth.access_token_ttl_seconds,
        user: user_view,
    };
    let cookie = refresh_cookie(
        &new_refresh,
        state.auth.refresh_token_ttl_days,
        state.auth.refresh_cookie_secure,
    )
    .map_err(|error| {
        tracing::error!(error = %error, "failed to create rotated refresh cookie");
        ApiError::internal()
    })?;
    let mut response = Json(response_body).into_response();
    response.headers_mut().insert(SET_COOKIE, cookie);
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    ensure_cookie_request(&headers, state.auth.refresh_cookie_secure)?;
    if let Some(token) = refresh_token_from_cookie(&headers) {
        let hash = hash_refresh_token(token);
        sqlx::query(
            "UPDATE refresh_token SET revoked_at = COALESCE(revoked_at, NOW()) WHERE token_hash = $1",
        )
        .bind(hash)
        .execute(&state.pool)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "logout token revocation failed");
            ApiError::internal()
        })?;
    }

    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(
        SET_COOKIE,
        clear_refresh_cookie(state.auth.refresh_cookie_secure),
    );
    Ok(response)
}

async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UserView>, (StatusCode, Json<ApiError>)> {
    let token = bearer_token(&headers).ok_or_else(ApiError::unauthorized)?;
    let (user_id, token_version) =
        validate_access_token(&state.auth, token).map_err(|_| ApiError::unauthorized())?;
    let user = sqlx::query_as::<_, UserRecord>(
        "SELECT id, username, password_hash, display_name, is_active, password_reset_required, auth_version FROM app_user WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "current user lookup failed");
        ApiError::internal()
    })?
    .filter(|user| user.is_active && user.auth_version == token_version)
    .ok_or_else(ApiError::unauthorized)?;

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "failed to start current user transaction");
        ApiError::internal()
    })?;
    let view = load_user_view(&mut tx, &user).await.map_err(|error| {
        tracing::error!(error = %error, "current user permissions lookup failed");
        ApiError::internal()
    })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "failed to commit current user transaction");
        ApiError::internal()
    })?;
    Ok(Json(view))
}

async fn update_display_name(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<UpdateDisplayNameRequest>,
) -> Result<Json<UserView>, (StatusCode, Json<ApiError>)> {
    let user_id = authenticated_user_id(&state.pool, &state.auth, &headers).await?;
    let display_name = input.display_name.trim();
    let length = display_name.chars().count();
    if !(1..=160).contains(&length) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_display_name",
            "Display name must contain between 1 and 160 characters",
        ));
    }

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "display name update transaction failed");
        ApiError::internal()
    })?;
    let user = sqlx::query_as::<_, UserRecord>(
        "UPDATE app_user SET display_name = $1, updated_at = NOW() WHERE id = $2 AND is_active = TRUE
         RETURNING id, username, password_hash, display_name, is_active, password_reset_required, auth_version",
    )
    .bind(display_name)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "display name update failed");
        ApiError::internal()
    })?
    .ok_or_else(ApiError::unauthorized)?;

    insert_audit(
        &mut tx,
        Some(user_id),
        "auth.display_name.updated",
        "app_user",
        user_id,
    )
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "display name audit failed");
        ApiError::internal()
    })?;
    let view = load_user_view(&mut tx, &user).await.map_err(|error| {
        tracing::error!(error = %error, "updated user permissions lookup failed");
        ApiError::internal()
    })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "display name update commit failed");
        ApiError::internal()
    })?;
    Ok(Json(view))
}

#[derive(Debug, Deserialize)]
struct UpdateDisplayNameRequest {
    display_name: String,
}

#[derive(Debug, Deserialize)]
struct ChangePasswordRequest {
    current_password: String,
    new_password: String,
}

#[derive(Debug, Deserialize)]
struct ResetPasswordRequest {
    new_password: String,
    reason: String,
}

fn password_policy_error(password: &str) -> Option<(StatusCode, Json<ApiError>)> {
    let length = password.chars().count();
    if !(8..=128).contains(&length) {
        return Some(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_password",
            "Password must contain between 8 and 128 characters",
        ));
    }
    None
}

pub(super) async fn authenticated_user_id(
    pool: &PgPool,
    config: &AuthConfig,
    headers: &HeaderMap,
) -> Result<Uuid, (StatusCode, Json<ApiError>)> {
    let token = bearer_token(headers).ok_or_else(ApiError::unauthorized)?;
    let (user_id, token_version) =
        validate_access_token(config, token).map_err(|_| ApiError::unauthorized())?;
    let current_version = sqlx::query_scalar::<_, i64>(
        "SELECT auth_version FROM app_user WHERE id = $1 AND is_active = TRUE",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "access token version lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(ApiError::unauthorized)?;
    if current_version != token_version {
        return Err(ApiError::unauthorized());
    }
    Ok(user_id)
}

async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ChangePasswordRequest>,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let user_id = authenticated_user_id(&state.pool, &state.auth, &headers).await?;
    if let Some(error) = password_policy_error(&input.new_password) {
        return Err(error);
    }

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "password change transaction failed");
        ApiError::internal()
    })?;
    let user = sqlx::query_as::<_, UserRecord>(
        "SELECT id, username, password_hash, display_name, is_active, password_reset_required, auth_version
         FROM app_user WHERE id = $1 AND is_active = TRUE FOR UPDATE",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "password change user lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(ApiError::unauthorized)?;

    let parsed_hash = PasswordHash::new(&user.password_hash).map_err(|error| {
        tracing::error!(error = %error, "stored password hash is invalid");
        ApiError::internal()
    })?;
    if Argon2::default()
        .verify_password(input.current_password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return Err(ApiError::unauthorized());
    }

    let new_hash = hash_password(&input.new_password).map_err(|error| {
        tracing::error!(error = %error, "new password hashing failed");
        ApiError::internal()
    })?;
    sqlx::query(
        "UPDATE app_user
         SET password_hash = $2, password_reset_required = FALSE, auth_version = auth_version + 1, updated_at = NOW()
         WHERE id = $1",
    )
    .bind(user_id)
    .bind(new_hash)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "password update failed");
        ApiError::internal()
    })?;
    sqlx::query(
        "UPDATE refresh_token SET revoked_at = COALESCE(revoked_at, NOW())
         WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "password change session revocation failed");
        ApiError::internal()
    })?;
    insert_audit(
        &mut tx,
        Some(user_id),
        "auth.password.changed",
        "app_user",
        user_id,
    )
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "password change audit failed");
        ApiError::internal()
    })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "password change commit failed");
        ApiError::internal()
    })?;

    let mut response = StatusCode::NO_CONTENT.into_response();
    response.headers_mut().insert(
        SET_COOKIE,
        clear_refresh_cookie(state.auth.refresh_cookie_secure),
    );
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

async fn reset_password(
    State(state): State<AppState>,
    Path(target_user_id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<ResetPasswordRequest>,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let actor_id = authenticated_user_id(&state.pool, &state.auth, &headers).await?;
    super::authz::require_permission(&state.pool, actor_id, "users.password.reset")
        .await
        .map_err(|error| {
            tracing::warn!(actor_id = %actor_id, error = ?error, "password reset permission denied");
            (
                error.status_code(),
                Json(ApiError {
                    code: "forbidden",
                    message: "You are not allowed to reset passwords",
                }),
            )
        })?;

    if let Some(error) = password_policy_error(&input.new_password) {
        return Err(error);
    }
    let reason = input.reason.trim();
    if !(10..=500).contains(&reason.chars().count()) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "invalid_reason",
            "A reset reason between 10 and 500 characters is required",
        ));
    }

    let new_hash = hash_password(&input.new_password).map_err(|error| {
        tracing::error!(error = %error, "password reset hashing failed");
        ApiError::internal()
    })?;
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "password reset transaction failed");
        ApiError::internal()
    })?;
    let target_exists =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM app_user WHERE id = $1 FOR UPDATE")
            .bind(target_user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error = %error, "password reset target lookup failed");
                ApiError::internal()
            })?;
    if target_exists.is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "user_not_found",
            "The requested user was not found",
        ));
    }

    sqlx::query(
        "UPDATE app_user
         SET password_hash = $2, password_reset_required = TRUE, auth_version = auth_version + 1, updated_at = NOW()
         WHERE id = $1",
    )
    .bind(target_user_id)
    .bind(new_hash)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "manager password reset update failed");
        ApiError::internal()
    })?;
    sqlx::query(
        "UPDATE refresh_token SET revoked_at = COALESCE(revoked_at, NOW())
         WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(target_user_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "manager password reset session revocation failed");
        ApiError::internal()
    })?;
    sqlx::query(
        "INSERT INTO audit_log (id, actor_user_id, action, entity_type, entity_id, reason)
         VALUES ($1, $2, 'auth.password.reset_by_manager', 'app_user', $3, $4)",
    )
    .bind(Uuid::new_v4())
    .bind(actor_id)
    .bind(target_user_id)
    .bind(reason)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "manager password reset audit failed");
        ApiError::internal()
    })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "manager password reset commit failed");
        ApiError::internal()
    })?;

    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}
async fn issue_session(
    pool: &PgPool,
    config: &AuthConfig,
    user: &UserRecord,
    family_id: Option<Uuid>,
) -> anyhow::Result<TokenResponse> {
    let refresh_token = create_refresh_token();
    let refresh_hash = hash_refresh_token(&refresh_token);
    let refresh_expires = Utc::now() + ChronoDuration::days(config.refresh_token_ttl_days);
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO refresh_token (id, user_id, token_hash, expires_at, family_id)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(user.id)
    .bind(refresh_hash)
    .bind(refresh_expires)
    .bind(family_id.unwrap_or_else(Uuid::new_v4))
    .execute(&mut *tx)
    .await?;
    let user_view = load_user_view(&mut tx, user).await?;
    tx.commit().await?;

    Ok(TokenResponse {
        access_token: create_access_token(config, user.id, user.auth_version)?,
        refresh_token,
        token_type: "Bearer",
        expires_in: config.access_token_ttl_seconds,
        user: user_view,
    })
}

async fn load_user_view(
    tx: &mut Transaction<'_, Postgres>,
    user: &UserRecord,
) -> anyhow::Result<UserView> {
    let roles = sqlx::query_scalar::<_, String>(
        "SELECT r.code FROM role r
         INNER JOIN user_role ur ON ur.role_id = r.id
         WHERE ur.user_id = $1 ORDER BY r.code",
    )
    .bind(user.id)
    .fetch_all(&mut **tx)
    .await?;
    let permissions = sqlx::query_scalar::<_, String>(
        "SELECT DISTINCT p.code FROM permission p
         INNER JOIN role_permission rp ON rp.permission_id = p.id
         INNER JOIN user_role ur ON ur.role_id = rp.role_id
         WHERE ur.user_id = $1 ORDER BY p.code",
    )
    .bind(user.id)
    .fetch_all(&mut **tx)
    .await?;

    Ok(UserView {
        id: user.id,
        username: user.username.clone(),
        display_name: user.display_name.clone(),
        roles,
        permissions,
        password_reset_required: user.password_reset_required,
    })
}

async fn insert_audit(
    tx: &mut Transaction<'_, Postgres>,
    actor_id: Option<Uuid>,
    action: &str,
    entity_type: &str,
    entity_id: Uuid,
) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO audit_log (id, actor_user_id, action, entity_type, entity_id)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(actor_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn create_access_token(
    config: &AuthConfig,
    user_id: Uuid,
    auth_version: i64,
) -> anyhow::Result<String> {
    let now = Utc::now().timestamp() as usize;
    let claims = Claims {
        sub: user_id.to_string(),
        iss: ISSUER.to_owned(),
        iat: now,
        exp: now + config.access_token_ttl_seconds as usize,
        jti: Uuid::new_v4().to_string(),
        auth_version,
    };
    Ok(encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(config.jwt_secret.as_bytes()),
    )?)
}

fn validate_access_token(config: &AuthConfig, token: &str) -> anyhow::Result<(Uuid, i64)> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(config.jwt_secret.as_bytes()),
        &validation,
    )?
    .claims;
    Ok((Uuid::parse_str(&claims.sub)?, claims.auth_version))
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

fn ensure_cookie_request(
    headers: &HeaderMap,
    secure_required: bool,
) -> Result<(), (StatusCode, Json<ApiError>)> {
    let marker_valid = headers
        .get(REQUEST_MARKER_HEADER)
        .and_then(|value| value.to_str().ok())
        == Some("1");
    let origin = headers.get(ORIGIN).and_then(|value| value.to_str().ok());
    let origin_host = origin
        .and_then(|value| {
            value
                .strip_prefix("https://")
                .or_else(|| value.strip_prefix("http://"))
        })
        .unwrap_or_default()
        .trim_end_matches('/');
    let request_host = headers
        .get(HOST)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let secure_scheme_valid =
        !secure_required || origin.is_some_and(|value| value.starts_with("https://"));

    if marker_valid
        && !origin_host.is_empty()
        && origin_host.eq_ignore_ascii_case(request_host)
        && secure_scheme_valid
    {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

fn refresh_token_from_cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .map(str::trim)
        .find_map(|cookie| cookie.strip_prefix(&format!("{REFRESH_COOKIE_NAME}=")))
        .filter(|token| !token.is_empty())
}

fn refresh_cookie(
    token: &str,
    ttl_days: i64,
    secure: bool,
) -> Result<HeaderValue, axum::http::header::InvalidHeaderValue> {
    let max_age = ttl_days.saturating_mul(24 * 60 * 60);
    let secure_attribute = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{REFRESH_COOKIE_NAME}={token}; HttpOnly; SameSite=Strict; Path=/api/v1/auth; Max-Age={max_age}{secure_attribute}"
    ))
}

fn clear_refresh_cookie(secure: bool) -> HeaderValue {
    let secure_attribute = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{REFRESH_COOKIE_NAME}=; HttpOnly; SameSite=Strict; Path=/api/v1/auth; Max-Age=0{secure_attribute}"
    ))
    .expect("static cookie attributes are valid")
}

fn create_refresh_token() -> String {
    let mut bytes = [0_u8; REFRESH_TOKEN_BYTES];
    TokenRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn hash_refresh_token(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| anyhow::anyhow!(error.to_string()))?
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_verifies_and_is_not_reversible() {
        let hash = hash_password("Strong-Test-Password-123!").expect("hash password");
        assert_ne!(hash, "Strong-Test-Password-123!");
        let parsed = PasswordHash::new(&hash).expect("parse hash");
        assert!(
            Argon2::default()
                .verify_password(b"Strong-Test-Password-123!", &parsed)
                .is_ok()
        );
        assert!(
            Argon2::default()
                .verify_password(b"wrong-password", &parsed)
                .is_err()
        );
    }

    #[test]
    fn refresh_tokens_are_random_and_stored_as_hashes() {
        let first = create_refresh_token();
        let second = create_refresh_token();
        assert_ne!(first, second);
        assert_ne!(hash_refresh_token(&first), first);
        assert_eq!(hash_refresh_token(&first), hash_refresh_token(&first));
    }

    #[test]
    fn refresh_cookie_is_http_only_secure_and_scoped_to_auth_routes() {
        let cookie = refresh_cookie("opaque-token", 30, true)
            .expect("refresh cookie")
            .to_str()
            .expect("valid cookie header")
            .to_owned();
        assert!(cookie.contains("HttpOnly"));
        assert!(cookie.contains("Secure"));
        assert!(cookie.contains("SameSite=Strict"));
        assert!(cookie.contains("Path=/api/v1/auth"));
        assert!(!cookie.contains("Domain="));
    }

    #[test]
    fn clearing_refresh_cookie_expires_it() {
        let cookie = clear_refresh_cookie(false)
            .to_str()
            .expect("valid cookie header")
            .to_owned();
        assert!(cookie.contains("Max-Age=0"));
        assert!(cookie.contains("HttpOnly"));
    }

    #[test]
    fn refresh_cookie_parser_only_returns_the_named_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_static("other=value; arttechpos_refresh=opaque-token"),
        );
        assert_eq!(refresh_token_from_cookie(&headers), Some("opaque-token"));
    }

    #[test]
    fn refresh_token_never_appears_in_json_response() {
        let response = TokenResponse {
            access_token: "access-token".to_owned(),
            refresh_token: "secret-refresh-token".to_owned(),
            token_type: "Bearer",
            expires_in: 900,
            user: UserView {
                id: Uuid::nil(),
                username: "test-user".to_owned(),
                display_name: "Test User".to_owned(),
                roles: vec![],
                permissions: vec![],
                password_reset_required: false,
            },
        };
        let json = serde_json::to_value(response).expect("serialize token response");
        assert!(json.get("refresh_token").is_none());
        assert_eq!(json["access_token"], "access-token");
    }

    #[test]
    fn cookie_endpoints_require_same_origin_request_marker() {
        let mut headers = HeaderMap::new();
        headers.insert(ORIGIN, HeaderValue::from_static("http://localhost:5173"));
        headers.insert(HOST, HeaderValue::from_static("localhost:5173"));
        assert!(ensure_cookie_request(&headers, false).is_err());
        headers.insert(REQUEST_MARKER_HEADER, HeaderValue::from_static("1"));
        assert!(ensure_cookie_request(&headers, false).is_ok());
        assert!(ensure_cookie_request(&headers, true).is_err());
        headers.insert(ORIGIN, HeaderValue::from_static("https://localhost:5173"));
        assert!(ensure_cookie_request(&headers, true).is_ok());
        headers.insert(HOST, HeaderValue::from_static("attacker.example"));
        assert!(ensure_cookie_request(&headers, false).is_err());
    }
}
