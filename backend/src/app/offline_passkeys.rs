use argon2::{Argon2, PasswordHash, PasswordVerifier};
use axum::{
    Json, Router,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use std::net::SocketAddr;
use uuid::Uuid;
use webauthn_rs::prelude::{
    COSEAlgorithm, COSEKeyType, CreationChallengeResponse, ECDSACurve, PasskeyRegistration,
    RegisterPublicKeyCredential,
};

use super::{AppState, auth};

const REGISTRATION_TTL_MINUTES: i64 = 5;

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
}

#[derive(Debug, Serialize)]
struct RegistrationStartResponse {
    ceremony_id: Uuid,
    options: CreationChallengeResponse,
    expires_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
struct RegistrationStartInput {
    current_password: String,
    device_challenge_id: Uuid,
    device_signature: String,
}

#[derive(Debug, Deserialize)]
struct RegistrationFinishInput {
    ceremony_id: Uuid,
    credential: RegisterPublicKeyCredential,
}

#[derive(Debug, FromRow)]
struct RegistrationRow {
    state: Value,
    expires_at: DateTime<Utc>,
    consumed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow)]
struct DeviceProofRecord {
    public_key_x: Option<Vec<u8>>,
    public_key_y: Option<Vec<u8>>,
    revoked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow)]
struct DeviceChallengeRecord {
    nonce: Vec<u8>,
    expires_at: DateTime<Utc>,
    consumed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow)]
struct UserIdentity {
    username: String,
    display_name: String,
    password_hash: String,
}

#[derive(Debug, Serialize, FromRow)]
struct PasskeyView {
    id: Uuid,
    created_at: DateTime<Utc>,
    last_used_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/devices/{device_id}/passkeys", get(list_passkeys))
        .route(
            "/devices/{device_id}/passkeys/registration/start",
            post(start_registration),
        )
        .route(
            "/devices/{device_id}/passkeys/registration/finish",
            post(finish_registration),
        )
        .route(
            "/devices/{device_id}/passkeys/{passkey_id}",
            post(revoke_passkey),
        )
}

async fn authorize(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Uuid, (StatusCode, Json<ApiError>)> {
    let actor = auth::authenticated_user_id(&state.pool, &state.auth, headers)
        .await
        .map_err(|(status, _)| {
            if status == StatusCode::INTERNAL_SERVER_ERROR {
                ApiError::internal()
            } else {
                ApiError::response(
                    StatusCode::UNAUTHORIZED,
                    "unauthorized",
                    "A valid session is required",
                )
            }
        })?;
    super::authz::require_permission(&state.pool, actor, "offline.snapshot.issue")
        .await
        .map_err(|_| {
            ApiError::response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "You are not allowed to use this offline device",
            )
        })?;
    Ok(actor)
}

fn no_store<T: Serialize>(body: T) -> Response {
    let mut response = Json(body).into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn no_store_status<T: Serialize>(status: StatusCode, body: T) -> Response {
    let mut response = (status, Json(body)).into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn unavailable() -> (StatusCode, Json<ApiError>) {
    ApiError::response(
        StatusCode::SERVICE_UNAVAILABLE,
        "webauthn_not_configured",
        "WebAuthn is not configured for this deployment",
    )
}

async fn ensure_device_assigned(
    state: &AppState,
    device_id: Uuid,
    user_id: Uuid,
) -> Result<(), (StatusCode, Json<ApiError>)> {
    let active = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
            SELECT 1 FROM pos_device
            WHERE id=$1 AND assigned_user_id=$2 AND revoked_at IS NULL
        )",
    )
    .bind(device_id)
    .bind(user_id)
    .fetch_one(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline passkey device lookup failed");
        ApiError::internal()
    })?;

    if !active {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "device_not_assigned",
            "This active offline device is not assigned to the signed-in user",
        ));
    }
    Ok(())
}

async fn list_passkeys(
    State(state): State<AppState>,
    Path(device_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers).await?;
    ensure_device_assigned(&state, device_id, actor).await?;
    let rows = sqlx::query_as::<_, PasskeyView>(
        "SELECT id,created_at,last_used_at,revoked_at
         FROM offline_passkey_credential
         WHERE user_id=$1 AND device_id=$2
         ORDER BY created_at DESC,id",
    )
    .bind(actor)
    .bind(device_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline passkey list failed");
        ApiError::internal()
    })?;
    Ok(no_store(rows))
}

async fn verify_device_proof(
    state: &AppState,
    user_id: Uuid,
    device_id: Uuid,
    challenge_id: Uuid,
    encoded_signature: &str,
) -> Result<(), (StatusCode, Json<ApiError>)> {
    let signature = URL_SAFE_NO_PAD
        .decode(encoded_signature.as_bytes())
        .map_err(|_| {
            ApiError::response(
                StatusCode::BAD_REQUEST,
                "invalid_device_signature",
                "The device proof could not be verified",
            )
        })?;
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "passkey device-proof transaction failed");
        ApiError::internal()
    })?;
    let device = sqlx::query_as::<_, DeviceProofRecord>(
        "SELECT public_key_x,public_key_y,revoked_at FROM pos_device
         WHERE id=$1 AND assigned_user_id=$2 FOR UPDATE",
    )
    .bind(device_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "passkey device-proof lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::FORBIDDEN,
            "device_not_assigned",
            "The offline device is not assigned to this user",
        )
    })?;
    let (Some(public_key_x), Some(public_key_y)) = (device.public_key_x, device.public_key_y)
    else {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "device_key_missing",
            "The offline device key is not registered",
        ));
    };
    if device.revoked_at.is_some() {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "device_revoked",
            "The offline device has been revoked",
        ));
    }
    let challenge = sqlx::query_as::<_, DeviceChallengeRecord>(
        "SELECT nonce,expires_at,consumed_at FROM offline_device_challenge
         WHERE id=$1 AND device_id=$2 AND user_id=$3 FOR UPDATE",
    )
    .bind(challenge_id)
    .bind(device_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "passkey device challenge lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_challenge",
            "The device challenge is invalid or expired",
        )
    })?;
    if challenge.consumed_at.is_some()
        || challenge.expires_at <= Utc::now()
        || !super::offline::verify_device_signature(
            &public_key_x,
            &public_key_y,
            &challenge.nonce,
            &signature,
        )
    {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "invalid_device_signature",
            "The device proof could not be verified",
        ));
    }
    let consumed = sqlx::query(
        "UPDATE offline_device_challenge SET consumed_at=NOW()
         WHERE id=$1 AND consumed_at IS NULL AND expires_at>NOW()",
    )
    .bind(challenge_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "passkey device challenge consumption failed");
        ApiError::internal()
    })?;
    if consumed.rows_affected() != 1 {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "challenge_already_used",
            "Request a new device challenge",
        ));
    }
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, "passkey device-proof commit failed");
        ApiError::internal()
    })?;
    Ok(())
}
async fn start_registration(
    State(state): State<AppState>,
    Path(device_id): Path<Uuid>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<RegistrationStartInput>,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers).await?;
    ensure_device_assigned(&state, device_id, actor).await?;
    let Some(webauthn) = state.webauthn.as_ref() else {
        return Err(unavailable());
    };

    let user = sqlx::query_as::<_, UserIdentity>(
        "SELECT username,display_name,password_hash FROM app_user
         WHERE id=$1 AND is_active=TRUE AND password_reset_required=FALSE",
    )
    .bind(actor)
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline passkey user lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::FORBIDDEN,
            "user_not_ready",
            "Complete account setup before registering an offline authenticator",
        )
    })?;

    if input.current_password.chars().count() > 128 {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_password",
            "The current password is invalid",
        ));
    }
    let client_ip =
        super::client_ip::resolve(peer.ip(), &headers, &state.auth.trusted_proxy_ips).to_string();
    let identifier = user.username.trim().to_lowercase();
    let retry_after =
        super::login_rate_limit::consume(&state.pool, &state.auth, &identifier, &client_ip)
            .await
            .map_err(|error| {
                tracing::error!(error=%error, "passkey enrollment rate-limit check failed");
                ApiError::internal()
            })?;
    if retry_after.is_some() {
        return Err(ApiError::response(
            StatusCode::TOO_MANY_REQUESTS,
            "reauthentication_rate_limited",
            "Too many passkey enrollment attempts; try again later",
        ));
    }

    let parsed_hash = PasswordHash::new(&user.password_hash).map_err(|error| {
        tracing::error!(error=%error, user_id=%actor, "stored password hash is invalid during passkey registration");
        ApiError::internal()
    })?;
    if Argon2::default()
        .verify_password(input.current_password.as_bytes(), &parsed_hash)
        .is_err()
    {
        return Err(ApiError::response(
            StatusCode::UNAUTHORIZED,
            "reauthentication_failed",
            "The current password could not be verified",
        ));
    }

    super::login_rate_limit::clear_account(&state.pool, &identifier)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "passkey enrollment rate-limit reset failed");
            ApiError::internal()
        })?;

    verify_device_proof(
        &state,
        actor,
        device_id,
        input.device_challenge_id,
        &input.device_signature,
    )
    .await?;

    let (options, registration_state) = webauthn
        .start_passkey_registration(actor, &user.username, &user.display_name, None)
        .map_err(|error| {
            tracing::warn!(error=%error, user_id=%actor, "offline passkey registration could not start");
            ApiError::response(
                StatusCode::BAD_REQUEST,
                "passkey_registration_unavailable",
                "A passkey registration could not be started",
            )
        })?;
    let state_json = serde_json::to_value(&registration_state).map_err(|error| {
        tracing::error!(error=%error, "offline passkey registration state serialization failed");
        ApiError::internal()
    })?;
    let ceremony_id = Uuid::new_v4();
    let expires_at = Utc::now() + Duration::minutes(REGISTRATION_TTL_MINUTES);

    sqlx::query(
        "INSERT INTO offline_passkey_registration(id,user_id,device_id,state,expires_at)
         VALUES($1,$2,$3,$4,$5)",
    )
    .bind(ceremony_id)
    .bind(actor)
    .bind(device_id)
    .bind(state_json)
    .bind(expires_at)
    .execute(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline passkey registration ceremony insert failed");
        ApiError::internal()
    })?;

    Ok(no_store(RegistrationStartResponse {
        ceremony_id,
        options,
        expires_at,
    }))
}

async fn finish_registration(
    State(state): State<AppState>,
    Path(device_id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<RegistrationFinishInput>,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers).await?;
    ensure_device_assigned(&state, device_id, actor).await?;
    let Some(webauthn) = state.webauthn.as_ref() else {
        return Err(unavailable());
    };

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "offline passkey registration transaction failed");
        ApiError::internal()
    })?;
    let row = sqlx::query_as::<_, RegistrationRow>(
        "SELECT state,expires_at,consumed_at
         FROM offline_passkey_registration
         WHERE id=$1 AND user_id=$2 AND device_id=$3
         FOR UPDATE",
    )
    .bind(input.ceremony_id)
    .bind(actor)
    .bind(device_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline passkey ceremony lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::BAD_REQUEST,
            "passkey_ceremony_invalid",
            "The passkey registration request is invalid or expired",
        )
    })?;

    if row.consumed_at.is_some() || row.expires_at <= Utc::now() {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "passkey_ceremony_expired",
            "The passkey registration request is invalid or expired",
        ));
    }
    let registration_state: PasskeyRegistration =
        serde_json::from_value(row.state).map_err(|error| {
            tracing::error!(error=%error, "offline passkey registration state deserialization failed");
            ApiError::internal()
        })?;
    let passkey = webauthn
        .finish_passkey_registration(&input.credential, &registration_state)
        .map_err(|error| {
            tracing::warn!(error=%error, user_id=%actor, device_id=%device_id, "offline passkey attestation verification failed");
            ApiError::response(
                StatusCode::FORBIDDEN,
                "passkey_registration_rejected",
                "The authenticator registration could not be verified",
            )
        })?;

    let public_key = passkey.get_public_key();
    if public_key.type_ != COSEAlgorithm::ES256 {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "passkey_algorithm_unsupported",
            "This deployment currently supports ES256 P-256 passkeys for offline reauthentication",
        ));
    }
    let (public_key_x, public_key_y) = match &public_key.key {
        COSEKeyType::EC_EC2(key) if key.curve == ECDSACurve::SECP256R1 => {
            let x: &[u8] = key.x.as_ref();
            let y: &[u8] = key.y.as_ref();
            (x.to_vec(), y.to_vec())
        }
        _ => {
            return Err(ApiError::response(
                StatusCode::BAD_REQUEST,
                "passkey_key_unsupported",
                "This deployment currently supports ES256 P-256 passkeys for offline reauthentication",
            ));
        }
    };
    if public_key_x.len() != 32 || public_key_y.len() != 32 {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "passkey_key_invalid",
            "The authenticator public key is invalid",
        ));
    }

    let passkey_json = serde_json::to_value(&passkey).map_err(|error| {
        tracing::error!(error=%error, "offline passkey credential serialization failed");
        ApiError::internal()
    })?;
    let credential_id = passkey.cred_id().to_vec();

    let consumed = sqlx::query(
        "UPDATE offline_passkey_registration SET consumed_at=NOW()
         WHERE id=$1 AND consumed_at IS NULL AND expires_at>NOW()",
    )
    .bind(input.ceremony_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline passkey ceremony consumption failed");
        ApiError::internal()
    })?;
    if consumed.rows_affected() != 1 {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "passkey_ceremony_replayed",
            "Start a new passkey registration request",
        ));
    }

    let passkey_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO offline_passkey_credential
         (id,user_id,device_id,credential_id,passkey,public_key_x,public_key_y)
         VALUES($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(passkey_id)
    .bind(actor)
    .bind(device_id)
    .bind(&credential_id)
    .bind(passkey_json)
    .bind(&public_key_x)
    .bind(&public_key_y)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .is_some_and(|database| database.is_unique_violation())
        {
            ApiError::response(
                StatusCode::CONFLICT,
                "passkey_already_registered",
                "This authenticator is already registered",
            )
        } else {
            tracing::error!(error=%error, "offline passkey credential insert failed");
            ApiError::internal()
        }
    })?;

    sqlx::query(
        "INSERT INTO audit_log(id,actor_user_id,device_id,action,entity_type,entity_id,after_data,occurred_at)
         VALUES($1,$2,$3,'offline.passkey.registered','offline_passkey_credential',$4,
                jsonb_build_object('device_id',$3),NOW())",
    )
    .bind(Uuid::new_v4())
    .bind(actor)
    .bind(device_id)
    .bind(passkey_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline passkey registration audit failed");
        ApiError::internal()
    })?;

    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, "offline passkey registration commit failed");
        ApiError::internal()
    })?;

    Ok(no_store_status(
        StatusCode::CREATED,
        PasskeyView {
            id: passkey_id,
            created_at: Utc::now(),
            last_used_at: None,
            revoked_at: None,
        },
    ))
}

async fn revoke_passkey(
    State(state): State<AppState>,
    Path((device_id, passkey_id)): Path<(Uuid, Uuid)>,
    headers: HeaderMap,
) -> Result<StatusCode, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers).await?;
    ensure_device_assigned(&state, device_id, actor).await?;

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "offline passkey revocation transaction failed");
        ApiError::internal()
    })?;
    let updated = sqlx::query(
        "UPDATE offline_passkey_credential
         SET revoked_at=COALESCE(revoked_at,NOW())
         WHERE id=$1 AND user_id=$2 AND device_id=$3 AND revoked_at IS NULL",
    )
    .bind(passkey_id)
    .bind(actor)
    .bind(device_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline passkey revocation failed");
        ApiError::internal()
    })?;
    if updated.rows_affected() == 0 {
        tx.rollback().await.ok();
        return Ok(StatusCode::NO_CONTENT);
    }

    sqlx::query(
        "INSERT INTO audit_log(id,actor_user_id,device_id,action,entity_type,entity_id,occurred_at)
         VALUES($1,$2,$3,'offline.passkey.revoked','offline_passkey_credential',$4,NOW())",
    )
    .bind(Uuid::new_v4())
    .bind(actor)
    .bind(device_id)
    .bind(passkey_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline passkey revocation audit failed");
        ApiError::internal()
    })?;

    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, "offline passkey revocation commit failed");
        ApiError::internal()
    })?;
    Ok(StatusCode::NO_CONTENT)
}
