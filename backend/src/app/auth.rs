use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration as ChronoDuration, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use rand::{RngCore, rngs::OsRng as TokenRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::AppState;

const ISSUER: &str = "arttechpos";
const REFRESH_TOKEN_BYTES: usize = 48;

#[derive(Clone)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub access_token_ttl_seconds: u64,
    pub refresh_token_ttl_days: i64,
}

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    iss: String,
    iat: usize,
    exp: usize,
    jti: String,
}

#[derive(Debug, Serialize)]
pub struct ApiError {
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

#[derive(Debug, Deserialize)]
struct RefreshRequest {
    refresh_token: String,
}

#[derive(Debug, Deserialize)]
struct LogoutRequest {
    refresh_token: String,
}

#[derive(Debug, Serialize)]
struct TokenResponse {
    access_token: String,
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
}

#[derive(sqlx::FromRow)]
struct UserRecord {
    id: Uuid,
    username: String,
    password_hash: String,
    display_name: String,
    is_active: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/login", post(login))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/me", get(me))
}

async fn login(
    State(state): State<AppState>,
    Json(input): Json<LoginRequest>,
) -> Result<Json<TokenResponse>, (StatusCode, Json<ApiError>)> {
    if input.username.trim().is_empty() || input.password.is_empty() {
        return Err(ApiError::unauthorized());
    }

    let user = sqlx::query_as::<_, UserRecord>(
        "SELECT id, username, password_hash, display_name, is_active
         FROM app_user WHERE username = $1 OR email = $1 LIMIT 1",
    )
    .bind(input.username.trim())
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "authentication user lookup failed");
        ApiError::internal()
    })?;

    let Some(user) = user else {
        return Err(ApiError::unauthorized());
    };

    let parsed_hash = PasswordHash::new(&user.password_hash).map_err(|error| {
        tracing::error!(error = %error, "stored password hash is invalid");
        ApiError::internal()
    })?;
    if Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed_hash)
        .is_err()
        || !user.is_active
    {
        return Err(ApiError::unauthorized());
    }

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "failed to start login transaction");
        ApiError::internal()
    })?;
    sqlx::query("UPDATE app_user SET last_login_at = NOW() WHERE id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "failed to update last login");
            ApiError::internal()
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
        ApiError::internal()
    })?;

    let response = issue_session(&state.pool, &state.auth, &user, None)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "failed to issue authentication session");
            ApiError::internal()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "failed to commit login transaction");
        ApiError::internal()
    })?;
    Ok(Json(response))
}

async fn refresh(
    State(state): State<AppState>,
    Json(input): Json<RefreshRequest>,
) -> Result<Json<TokenResponse>, (StatusCode, Json<ApiError>)> {
    let token_hash = hash_refresh_token(&input.refresh_token);
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    let row = sqlx::query_as::<
        _,
        (
            Uuid,
            Uuid,
            chrono::DateTime<Utc>,
            Option<chrono::DateTime<Utc>>,
        ),
    >(
        "SELECT rt.id, rt.user_id, rt.expires_at, rt.revoked_at
         FROM refresh_token rt WHERE rt.token_hash = $1 FOR UPDATE",
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "refresh token lookup failed");
        ApiError::internal()
    })?;

    let Some((token_id, user_id, expires_at, revoked_at)) = row else {
        return Err(ApiError::unauthorized());
    };
    if revoked_at.is_some() || expires_at <= Utc::now() {
        sqlx::query(
            "UPDATE refresh_token SET revoked_at = COALESCE(revoked_at, NOW()) WHERE id = $1",
        )
        .bind(token_id)
        .execute(&mut *tx)
        .await
        .ok();
        let _ = tx.commit().await;
        return Err(ApiError::unauthorized());
    }

    let user = sqlx::query_as::<_, UserRecord>(
        "SELECT id, username, password_hash, display_name, is_active FROM app_user WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;
    let Some(user) = user.filter(|user| user.is_active) else {
        let _ = tx.rollback().await;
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
        .map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO refresh_token (id, user_id, token_hash, expires_at, family_id)
         SELECT $1, $2, $3, $4, family_id FROM refresh_token WHERE id = $5",
    )
    .bind(new_id)
    .bind(user_id)
    .bind(new_hash)
    .bind(new_expires)
    .bind(token_id)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let user_view = load_user_view(&mut tx, &user)
        .await
        .map_err(|_| ApiError::internal())?;
    let access_token =
        create_access_token(&state.auth, user.id).map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok(Json(TokenResponse {
        access_token,
        refresh_token: new_refresh,
        token_type: "Bearer",
        expires_in: state.auth.access_token_ttl_seconds,
        user: user_view,
    }))
}

async fn logout(
    State(state): State<AppState>,
    Json(input): Json<LogoutRequest>,
) -> Result<StatusCode, (StatusCode, Json<ApiError>)> {
    let hash = hash_refresh_token(&input.refresh_token);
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
    Ok(StatusCode::NO_CONTENT)
}

async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UserView>, (StatusCode, Json<ApiError>)> {
    let token = bearer_token(&headers).ok_or_else(ApiError::unauthorized)?;
    let user_id =
        validate_access_token(&state.auth, token).map_err(|_| ApiError::unauthorized())?;
    let user = sqlx::query_as::<_, UserRecord>(
        "SELECT id, username, password_hash, display_name, is_active FROM app_user WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "current user lookup failed");
        ApiError::internal()
    })?
    .filter(|user| user.is_active)
    .ok_or_else(ApiError::unauthorized)?;

    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let view = load_user_view(&mut tx, &user)
        .await
        .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(Json(view))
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
        access_token: create_access_token(config, user.id)?,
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

fn create_access_token(config: &AuthConfig, user_id: Uuid) -> anyhow::Result<String> {
    let now = Utc::now().timestamp() as usize;
    let claims = Claims {
        sub: user_id.to_string(),
        iss: ISSUER.to_owned(),
        iat: now,
        exp: now + config.access_token_ttl_seconds as usize,
        jti: Uuid::new_v4().to_string(),
    };
    Ok(encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(config.jwt_secret.as_bytes()),
    )?)
}

fn validate_access_token(config: &AuthConfig, token: &str) -> anyhow::Result<Uuid> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&[ISSUER]);
    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(config.jwt_secret.as_bytes()),
        &validation,
    )?
    .claims;
    Ok(Uuid::parse_str(&claims.sub)?)
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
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
}
