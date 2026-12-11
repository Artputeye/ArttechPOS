use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use uuid::Uuid;

use super::{AppState, auth};

type HmacSha256 = Hmac<Sha256>;
const SNAPSHOT_TTL_HOURS: i64 = 24;
const CHALLENGE_TTL_MINUTES: i64 = 2;
const MAX_SNAPSHOT_PRODUCTS: i64 = 5_000;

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
    fn unauthorized() -> (StatusCode, Json<Self>) {
        Self::response(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "A valid session is required",
        )
    }
    fn forbidden() -> (StatusCode, Json<Self>) {
        Self::response(
            StatusCode::FORBIDDEN,
            "forbidden",
            "You are not allowed to use this offline device",
        )
    }
}

#[derive(Debug, Deserialize)]
struct EnrollDeviceInput {
    device_code: String,
    display_name: String,
    assigned_user_id: Uuid,
    public_key_x: String,
    public_key_y: String,
}
#[derive(Debug, Deserialize)]
struct RevokeDeviceInput {
    reason: String,
}
#[derive(Debug, Deserialize)]
struct SnapshotRequest {
    device_id: Uuid,
    challenge_id: Uuid,
    signature: String,
}
#[derive(Debug, Serialize, FromRow)]
struct DeviceView {
    id: Uuid,
    device_code: String,
    display_name: String,
    platform: String,
    assigned_user_id: Option<Uuid>,
    assigned_user_name: Option<String>,
    registered_at: DateTime<Utc>,
    last_seen_at: Option<DateTime<Utc>>,
    last_snapshot_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
}
#[derive(Debug, Serialize)]
struct ChallengeResponse {
    challenge_id: Uuid,
    nonce: String,
    expires_at: DateTime<Utc>,
}
#[derive(Debug, Deserialize, FromRow, Serialize)]
struct SnapshotProduct {
    product_id: Uuid,
    product_unit_id: Uuid,
    sku: String,
    product_name: String,
    barcode: Option<String>,
    unit_code: String,
    unit_name: String,
    unit_precision: i16,
    conversion_factor: String,
    base_unit_code: String,
    base_unit_name: String,
    base_precision: i16,
    quantity_on_hand: String,
    unit_price: String,
    track_stock: bool,
}
#[derive(Debug, Deserialize, Serialize)]
struct SnapshotClaims {
    version: u8,
    snapshot_id: Uuid,
    user_id: Uuid,
    device_id: Uuid,
    issued_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    vat_registration_status: String,
    business_vat_registered: bool,
    catalogue: Vec<SnapshotProduct>,
}
#[derive(Debug, Deserialize)]
struct VerifySnapshotInput {
    claims: SnapshotClaims,
    signature: String,
}
#[derive(Debug, Serialize)]
struct SnapshotVerification {
    valid: bool,
    snapshot_id: Uuid,
    expires_at: DateTime<Utc>,
}
#[derive(Debug, FromRow)]
struct SnapshotIssueRecord {
    payload_hash: Vec<u8>,
    issued_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}
#[derive(Debug, Serialize)]
struct SignedSnapshot {
    claims: SnapshotClaims,
    signature: String,
    signed_payload: String,
}
#[derive(FromRow)]
struct DeviceKeyRecord {
    public_key_x: Option<Vec<u8>>,
    public_key_y: Option<Vec<u8>>,
    revoked_at: Option<DateTime<Utc>>,
}
#[derive(FromRow)]
struct ChallengeRecord {
    nonce: Vec<u8>,
    expires_at: DateTime<Utc>,
    consumed_at: Option<DateTime<Utc>>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/devices", get(list_devices).post(enroll_device))
        .route("/devices/mine", get(list_my_devices))
        .route("/devices/{device_id}/revoke", post(revoke_device))
        .route("/devices/{device_id}/challenge", post(create_challenge))
        .route("/snapshots", post(issue_snapshot))
        .route("/snapshots/verify", post(verify_snapshot))
}

async fn authorize(
    state: &AppState,
    headers: &HeaderMap,
    permission: &'static str,
) -> Result<Uuid, (StatusCode, Json<ApiError>)> {
    let actor = auth::authenticated_user_id(&state.pool, &state.auth, headers)
        .await
        .map_err(|(status, _)| {
            if status == StatusCode::INTERNAL_SERVER_ERROR {
                ApiError::internal()
            } else {
                ApiError::unauthorized()
            }
        })?;
    super::authz::require_permission(&state.pool, actor, permission)
        .await
        .map_err(|_| ApiError::forbidden())?;
    Ok(actor)
}

fn no_store<T: Serialize>(body: T) -> Response {
    let mut response = Json(body).into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn decode_coordinate(value: &str) -> Option<[u8; 32]> {
    let bytes = URL_SAFE_NO_PAD.decode(value).ok()?;
    bytes.try_into().ok()
}

pub(super) fn verify_device_signature(x: &[u8], y: &[u8], nonce: &[u8], signature: &[u8]) -> bool {
    if x.len() != 32 || y.len() != 32 || nonce.len() != 32 {
        return false;
    }
    let mut point = Vec::with_capacity(65);
    point.push(4);
    point.extend_from_slice(x);
    point.extend_from_slice(y);
    let Ok(key) = VerifyingKey::from_sec1_bytes(&point) else {
        return false;
    };
    let Ok(signature) = Signature::from_slice(signature) else {
        return false;
    };
    key.verify(nonce, &signature).is_ok()
}

fn sign_snapshot(
    secret: &str,
    claims: &SnapshotClaims,
) -> Result<(String, Vec<u8>), serde_json::Error> {
    let payload = serde_json::to_vec(claims)?;
    let derived_key = Sha256::digest(
        [
            b"arttechpos:offline-snapshot:v1:".as_slice(),
            secret.as_bytes(),
        ]
        .concat(),
    );
    let mut mac =
        HmacSha256::new_from_slice(&derived_key).expect("SHA-256 output is a valid HMAC key");
    mac.update(&payload);
    let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok((signature, payload))
}

fn verify_snapshot_signature(secret: &str, claims: &SnapshotClaims, signature: &str) -> bool {
    let Ok(signature_bytes) = URL_SAFE_NO_PAD.decode(signature.as_bytes()) else {
        return false;
    };
    let Ok(payload) = serde_json::to_vec(claims) else {
        return false;
    };
    let derived_key = Sha256::digest(
        [
            b"arttechpos:offline-snapshot:v1:".as_slice(),
            secret.as_bytes(),
        ]
        .concat(),
    );
    let Ok(mut mac) = HmacSha256::new_from_slice(&derived_key) else {
        return false;
    };
    mac.update(&payload);
    mac.verify_slice(&signature_bytes).is_ok()
}

async fn list_devices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "offline.devices.manage").await?;
    let rows = sqlx::query_as::<_, DeviceView>(
        "SELECT d.id,d.device_code,d.display_name,d.platform,d.assigned_user_id,
                u.display_name AS assigned_user_name,d.registered_at,d.last_seen_at,
                d.last_snapshot_at,d.revoked_at
         FROM pos_device d LEFT JOIN app_user u ON u.id=d.assigned_user_id
         ORDER BY d.registered_at DESC,d.id",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device list failed");
        ApiError::internal()
    })?;
    Ok(no_store(rows))
}

async fn list_my_devices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "offline.snapshot.issue").await?;
    let rows = sqlx::query_as::<_, DeviceView>(
        "SELECT d.id,d.device_code,d.display_name,d.platform,d.assigned_user_id,
                u.display_name AS assigned_user_name,d.registered_at,d.last_seen_at,
                d.last_snapshot_at,d.revoked_at
         FROM pos_device d LEFT JOIN app_user u ON u.id=d.assigned_user_id
         WHERE d.assigned_user_id=$1 ORDER BY d.registered_at DESC,d.id",
    )
    .bind(actor)
    .fetch_all(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "assigned offline device list failed");
        ApiError::internal()
    })?;
    Ok(no_store(rows))
}

async fn enroll_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<EnrollDeviceInput>,
) -> Result<(StatusCode, Json<DeviceView>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "offline.devices.manage").await?;
    input.device_code = input.device_code.trim().to_owned();
    input.display_name = input.display_name.trim().to_owned();
    if !(8..=80).contains(&input.device_code.len())
        || !input
            .device_code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        || !(2..=120).contains(&input.display_name.chars().count())
    {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_device",
            "Check the device code and display name",
        ));
    }
    let Some(public_key_x) = decode_coordinate(&input.public_key_x) else {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_device_key",
            "The device public key is invalid",
        ));
    };
    let Some(public_key_y) = decode_coordinate(&input.public_key_y) else {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_device_key",
            "The device public key is invalid",
        ));
    };
    let mut point = Vec::with_capacity(65);
    point.push(4);
    point.extend_from_slice(&public_key_x);
    point.extend_from_slice(&public_key_y);
    if VerifyingKey::from_sec1_bytes(&point).is_err() {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_device_key",
            "The device public key is invalid",
        ));
    }

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "offline device enrollment transaction failed");
        ApiError::internal()
    })?;
    let branch_id =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM branch_profile WHERE is_active=TRUE")
            .fetch_optional(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error, "active branch lookup failed");
                ApiError::internal()
            })?
            .ok_or_else(|| {
                ApiError::response(
                    StatusCode::CONFLICT,
                    "branch_not_configured",
                    "Configure an active branch before enrolling devices",
                )
            })?;
    let assigned_user_active = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
            SELECT 1 FROM app_user u
            JOIN user_role ur ON ur.user_id=u.id
            JOIN role_permission rp ON rp.role_id=ur.role_id
            JOIN permission p ON p.id=rp.permission_id
            WHERE u.id=$1 AND u.is_active=TRUE AND u.password_reset_required=FALSE
              AND p.code='offline.snapshot.issue'
         )",
    )
    .bind(input.assigned_user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device user lookup failed");
        ApiError::internal()
    })?;
    if !assigned_user_active {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_device_user",
            "Select an active user who has completed password setup and has offline snapshot permission",
        ));
    }
    let active_device_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM pos_device WHERE assigned_user_id=$1 AND revoked_at IS NULL",
    )
    .bind(input.assigned_user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device count lookup failed");
        ApiError::internal()
    })?;
    if active_device_count >= 5 {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "device_limit_reached",
            "A staff account can have at most five active offline devices",
        ));
    }

    let device_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO pos_device (id,branch_id,device_code,display_name,platform,assigned_user_id,public_key_x,public_key_y)
         VALUES ($1,$2,$3,$4,'web-pwa',$5,$6,$7)",
    )
    .bind(device_id)
    .bind(branch_id)
    .bind(&input.device_code)
    .bind(&input.display_name)
    .bind(input.assigned_user_id)
    .bind(public_key_x.as_slice())
    .bind(public_key_y.as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .is_some_and(|database| database.is_unique_violation())
        {
            ApiError::response(
                StatusCode::CONFLICT,
                "device_code_conflict",
                "The device code is already registered",
            )
        } else {
            tracing::error!(error=%error, "offline device insert failed");
            ApiError::internal()
        }
    })?;
    sqlx::query(
        "INSERT INTO audit_log(id,actor_user_id,device_id,action,entity_type,entity_id,after_data,occurred_at)
         VALUES($1,$2,$3,'offline.device.enrolled','pos_device',$3,
                jsonb_build_object('device_code',$4,'display_name',$5,'assigned_user_id',$6),NOW())",
    )
    .bind(Uuid::new_v4())
    .bind(actor)
    .bind(device_id)
    .bind(&input.device_code)
    .bind(&input.display_name)
    .bind(input.assigned_user_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device enrollment audit failed");
        ApiError::internal()
    })?;
    let device = sqlx::query_as::<_, DeviceView>(
        "SELECT d.id,d.device_code,d.display_name,d.platform,d.assigned_user_id,
                u.display_name AS assigned_user_name,d.registered_at,d.last_seen_at,
                d.last_snapshot_at,d.revoked_at
         FROM pos_device d LEFT JOIN app_user u ON u.id=d.assigned_user_id WHERE d.id=$1",
    )
    .bind(device_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device readback failed");
        ApiError::internal()
    })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, "offline device enrollment commit failed");
        ApiError::internal()
    })?;
    Ok((StatusCode::CREATED, Json(device)))
}

async fn revoke_device(
    State(state): State<AppState>,
    Path(device_id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<RevokeDeviceInput>,
) -> Result<StatusCode, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "offline.devices.manage").await?;
    let reason = input.reason.trim();
    if !(10..=500).contains(&reason.chars().count()) {
        return Err(ApiError::response(
            StatusCode::BAD_REQUEST,
            "invalid_reason",
            "Provide a reason between 10 and 500 characters",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "offline device revocation transaction failed");
        ApiError::internal()
    })?;
    let row = sqlx::query_as::<_, DeviceKeyRecord>(
        "SELECT public_key_x,public_key_y,revoked_at FROM pos_device WHERE id=$1 FOR UPDATE",
    )
    .bind(device_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::NOT_FOUND,
            "device_not_found",
            "The device was not found",
        )
    })?;
    if row.revoked_at.is_some() {
        tx.rollback().await.ok();
        return Ok(StatusCode::NO_CONTENT);
    }
    sqlx::query("UPDATE pos_device SET revoked_at=NOW(),updated_at=NOW() WHERE id=$1")
        .bind(device_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "offline device revocation failed");
            ApiError::internal()
        })?;
    sqlx::query(
        "INSERT INTO audit_log(id,actor_user_id,device_id,action,entity_type,entity_id,reason,before_data,after_data,occurred_at)
         VALUES($1,$2,$3,'offline.device.revoked','pos_device',$3,$4,
                jsonb_build_object('revoked_at',NULL),jsonb_build_object('revoked_at',NOW()),NOW())",
    )
    .bind(Uuid::new_v4())
    .bind(actor)
    .bind(device_id)
    .bind(reason)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device revocation audit failed");
        ApiError::internal()
    })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, "offline device revocation commit failed");
        ApiError::internal()
    })?;
    Ok(StatusCode::NO_CONTENT)
}

async fn create_challenge(
    State(state): State<AppState>,
    Path(device_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "offline.snapshot.issue").await?;
    let mut nonce = [0_u8; 32];
    OsRng.fill_bytes(&mut nonce);
    let expires_at = Utc::now() + Duration::minutes(CHALLENGE_TTL_MINUTES);
    let device_active = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM pos_device WHERE id=$1 AND assigned_user_id=$2 AND revoked_at IS NULL
         AND public_key_x IS NOT NULL AND public_key_y IS NOT NULL)",
    )
    .bind(device_id)
    .bind(actor)
    .fetch_one(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device ownership lookup failed");
        ApiError::internal()
    })?;
    if !device_active {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "snapshot_device_revoked",
            "The offline device is not active",
        ));
    }
    let challenge_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO offline_device_challenge(id,device_id,user_id,nonce,expires_at) VALUES($1,$2,$3,$4,$5)",
    )
    .bind(challenge_id)
    .bind(device_id)
    .bind(actor)
    .bind(nonce.as_slice())
    .bind(expires_at)
    .execute(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device challenge insert failed");
        ApiError::internal()
    })?;
    sqlx::query("UPDATE pos_device SET last_seen_at=NOW(),updated_at=NOW() WHERE id=$1")
        .bind(device_id)
        .execute(&state.pool)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "offline device last-seen update failed");
            ApiError::internal()
        })?;
    Ok(no_store(ChallengeResponse {
        challenge_id,
        nonce: URL_SAFE_NO_PAD.encode(nonce),
        expires_at,
    }))
}

async fn issue_snapshot(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<SnapshotRequest>,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "offline.snapshot.issue").await?;
    let signature = URL_SAFE_NO_PAD
        .decode(input.signature.as_bytes())
        .map_err(|_| {
            ApiError::response(
                StatusCode::BAD_REQUEST,
                "invalid_device_signature",
                "The device proof could not be verified",
            )
        })?;
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "offline snapshot transaction failed");
        ApiError::internal()
    })?;
    let device = sqlx::query_as::<_, DeviceKeyRecord>(
        "SELECT public_key_x,public_key_y,revoked_at FROM pos_device
         WHERE id=$1 AND assigned_user_id=$2 FOR UPDATE",
    )
    .bind(input.device_id)
    .bind(actor)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline snapshot device lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(ApiError::forbidden)?;
    if device.revoked_at.is_some() {
        return Err(ApiError::forbidden());
    }
    let (Some(public_key_x), Some(public_key_y)) = (device.public_key_x, device.public_key_y)
    else {
        return Err(ApiError::forbidden());
    };
    let challenge = sqlx::query_as::<_, ChallengeRecord>(
        "SELECT nonce,expires_at,consumed_at FROM offline_device_challenge
         WHERE id=$1 AND device_id=$2 AND user_id=$3 FOR UPDATE",
    )
    .bind(input.challenge_id)
    .bind(input.device_id)
    .bind(actor)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline snapshot challenge lookup failed");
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
        || !verify_device_signature(&public_key_x, &public_key_y, &challenge.nonce, &signature)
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
    .bind(input.challenge_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline challenge consumption failed");
        ApiError::internal()
    })?;
    if consumed.rows_affected() != 1 {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "challenge_already_used",
            "Request a new device challenge",
        ));
    }

    let catalogue = sqlx::query_as::<_, SnapshotProduct>(
        "SELECT p.id AS product_id,pu.id AS product_unit_id,p.sku,p.name AS product_name,
         (SELECT b.barcode FROM product_barcode b WHERE b.product_id=p.id ORDER BY b.is_primary DESC,b.barcode LIMIT 1) AS barcode,
         u.code AS unit_code,u.name AS unit_name,u.decimal_places AS unit_precision,
         pu.conversion_factor::text AS conversion_factor,bu.code AS base_unit_code,bu.name AS base_unit_name,
         bu.decimal_places AS base_precision,COALESCE(sb.quantity_on_hand,0)::text AS quantity_on_hand,
         pp.unit_price::text AS unit_price,p.track_stock
         FROM product p
         JOIN product_unit pu ON pu.product_id=p.id AND pu.is_active=TRUE AND pu.can_sell=TRUE
         JOIN unit u ON u.id=pu.unit_id
         JOIN unit bu ON bu.id=p.base_unit_id
         JOIN price_list pl ON pl.is_default=TRUE AND pl.is_active=TRUE
         JOIN LATERAL (SELECT unit_price FROM product_price x WHERE x.price_list_id=pl.id AND x.product_unit_id=pu.id
           AND x.valid_from<=NOW() AND (x.valid_to IS NULL OR x.valid_to>NOW())
           ORDER BY x.valid_from DESC LIMIT 1) pp ON TRUE
         LEFT JOIN stock_balance sb ON sb.product_id=p.id
         WHERE p.is_active=TRUE
         ORDER BY p.name,pu.sort_order,u.code LIMIT $1",
    )
    .bind(MAX_SNAPSHOT_PRODUCTS + 1)
    .fetch_all(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline catalogue snapshot query failed");
        ApiError::internal()
    })?;
    if catalogue.len() as i64 > MAX_SNAPSHOT_PRODUCTS {
        return Err(ApiError::response(
            StatusCode::PAYLOAD_TOO_LARGE,
            "catalogue_too_large",
            "The catalogue exceeds the supported offline snapshot size",
        ));
    }
    let (vat_registration_status,): (String,) = sqlx::query_as(
        "SELECT vat_registration_status FROM tax_configuration WHERE effective_at<=NOW() ORDER BY version DESC LIMIT 1",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline snapshot tax configuration lookup failed");
        ApiError::internal()
    })?;
    let business_vat_registered: bool =
        sqlx::query_scalar("SELECT vat_registered FROM business_profile WHERE is_active=TRUE")
            .fetch_optional(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error, "offline snapshot business VAT lookup failed");
                ApiError::internal()
            })?
            .unwrap_or(true);
    let issued_at = Utc::now();
    let expires_at = issued_at + Duration::hours(SNAPSHOT_TTL_HOURS);
    let snapshot_id = Uuid::new_v4();
    let claims = SnapshotClaims {
        version: 1,
        snapshot_id,
        user_id: actor,
        device_id: input.device_id,
        issued_at,
        expires_at,
        vat_registration_status,
        business_vat_registered,
        catalogue,
    };
    let (signature, payload) = sign_snapshot(&state.auth.jwt_secret, &claims).map_err(|error| {
        tracing::error!(error=%error, "offline snapshot serialization failed");
        ApiError::internal()
    })?;
    let payload_hash = Sha256::digest(&payload);
    sqlx::query(
        "INSERT INTO offline_snapshot_issue(id,device_id,user_id,payload_hash,issued_at,expires_at,payload)
         VALUES($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(snapshot_id)
    .bind(input.device_id)
    .bind(actor)
    .bind(payload_hash.as_slice())
    .bind(issued_at)
    .bind(expires_at)
    .bind(serde_json::to_value(&claims).map_err(|error| {
        tracing::error!(error=%error, "offline snapshot persistence serialization failed");
        ApiError::internal()
    })?)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline snapshot audit insert failed");
        ApiError::internal()
    })?;
    sqlx::query(
        "UPDATE pos_device SET last_snapshot_at=$2,last_seen_at=$2,updated_at=$2 WHERE id=$1",
    )
    .bind(input.device_id)
    .bind(issued_at)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline device snapshot timestamp update failed");
        ApiError::internal()
    })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, "offline snapshot transaction commit failed");
        ApiError::internal()
    })?;
    Ok(no_store(SignedSnapshot {
        claims,
        signature,
        signed_payload: URL_SAFE_NO_PAD.encode(payload),
    }))
}

async fn verify_snapshot(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<VerifySnapshotInput>,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "offline.snapshot.issue").await?;
    let claims = &input.claims;
    let now = Utc::now();
    let valid_shape = claims.version == 1
        && claims.user_id == actor
        && claims.issued_at <= now + Duration::minutes(5)
        && claims.expires_at > now
        && claims.expires_at <= claims.issued_at + Duration::hours(SNAPSHOT_TTL_HOURS);
    if !valid_shape {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "snapshot_claims_invalid",
            "The offline snapshot claims are invalid",
        ));
    }
    if !verify_snapshot_signature(&state.auth.jwt_secret, claims, &input.signature) {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "snapshot_verification_failed",
            "The offline snapshot is invalid, expired, or not assigned to this user",
        ));
    }
    let issue = sqlx::query_as::<_, SnapshotIssueRecord>(
        "SELECT payload_hash,issued_at,expires_at FROM offline_snapshot_issue WHERE id=$1 AND user_id=$2 AND device_id=$3",
    )
    .bind(claims.snapshot_id)
    .bind(actor)
    .bind(claims.device_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline snapshot issue lookup failed");
        ApiError::internal()
    })?;
    let Some(issue) = issue else {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "snapshot_issue_missing",
            "The offline snapshot issue record was not found",
        ));
    };
    let payload = serde_json::to_vec(claims).map_err(|error| {
        tracing::error!(error=%error, "offline snapshot verification serialization failed");
        ApiError::internal()
    })?;
    let payload_hash = Sha256::digest(&payload);
    if issue.payload_hash.as_slice() != payload_hash.as_slice()
        || issue.issued_at.timestamp_micros() != claims.issued_at.timestamp_micros()
        || issue.expires_at.timestamp_micros() != claims.expires_at.timestamp_micros()
        || issue.expires_at <= now
    {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "snapshot_payload_mismatch",
            "The offline snapshot does not match its issue record",
        ));
    }
    let device_active = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM pos_device WHERE id=$1 AND assigned_user_id=$2 AND revoked_at IS NULL)",
    )
    .bind(claims.device_id)
    .bind(actor)
    .fetch_one(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline snapshot device status lookup failed");
        ApiError::internal()
    })?;
    if !device_active {
        return Err(ApiError::response(
            StatusCode::FORBIDDEN,
            "snapshot_device_revoked",
            "The offline device is not active",
        ));
    }
    Ok(no_store(SnapshotVerification {
        valid: true,
        snapshot_id: claims.snapshot_id,
        expires_at: claims.expires_at,
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::{SigningKey, signature::Signer};

    #[test]
    fn device_challenge_requires_the_registered_p256_private_key() {
        let signing_key = SigningKey::from_slice(&[1_u8; 32]).expect("valid test key");
        let point = signing_key.verifying_key().to_encoded_point(false);
        let nonce = [7_u8; 32];
        let signature: Signature = signing_key.sign(&nonce);
        assert!(verify_device_signature(
            point.x().expect("x coordinate").as_slice(),
            point.y().expect("y coordinate").as_slice(),
            &nonce,
            signature.to_bytes().as_slice(),
        ));
        assert!(!verify_device_signature(
            point.x().expect("x coordinate").as_slice(),
            point.y().expect("y coordinate").as_slice(),
            &[8_u8; 32],
            signature.to_bytes().as_slice(),
        ));
    }

    #[test]
    fn snapshot_claims_round_trip_preserves_signed_payload_and_database_time_precision() {
        let issued_at = Utc::now();
        let claims = SnapshotClaims {
            version: 1,
            snapshot_id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            device_id: Uuid::new_v4(),
            issued_at,
            expires_at: issued_at + Duration::hours(SNAPSHOT_TTL_HOURS),
            vat_registration_status: "not_registered".into(),
            business_vat_registered: false,
            catalogue: Vec::new(),
        };
        let (signature, payload) =
            sign_snapshot("round-trip-test-secret-at-least-32-bytes", &claims).unwrap();
        let decoded: SnapshotClaims = serde_json::from_slice(&payload).unwrap();
        let reencoded = serde_json::to_vec(&decoded).unwrap();
        assert_eq!(payload, reencoded);
        assert!(verify_snapshot_signature(
            "round-trip-test-secret-at-least-32-bytes",
            &decoded,
            &signature
        ));
        let database_timestamp =
            DateTime::from_timestamp_micros(decoded.issued_at.timestamp_micros()).unwrap();
        assert_eq!(
            database_timestamp.timestamp_micros(),
            decoded.issued_at.timestamp_micros()
        );
    }
    #[test]
    fn signed_snapshot_detects_payload_or_signature_changes() {
        let issued_at = Utc::now();
        let claims = SnapshotClaims {
            version: 1,
            snapshot_id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            device_id: Uuid::new_v4(),
            issued_at,
            expires_at: issued_at + Duration::hours(SNAPSHOT_TTL_HOURS),
            vat_registration_status: "not_registered".into(),
            business_vat_registered: false,
            catalogue: Vec::new(),
        };
        let (signature, _) = sign_snapshot("test-secret-at-least-32-bytes-long", &claims).unwrap();
        assert!(verify_snapshot_signature(
            "test-secret-at-least-32-bytes-long",
            &claims,
            &signature
        ));
        assert!(!verify_snapshot_signature(
            "different-secret-at-least-32-bytes",
            &claims,
            &signature
        ));
        assert!(!verify_snapshot_signature(
            "test-secret-at-least-32-bytes-long",
            &claims,
            "invalid"
        ));
    }
}
