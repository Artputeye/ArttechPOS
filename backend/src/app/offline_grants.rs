use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
    routing::post,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use p256::ecdsa::signature::Signer;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use uuid::Uuid;

use super::{AppState, auth};

const GRANT_TTL_HOURS: i64 = 12;
const GRANT_VERSION: u8 = 1;
const GRANT_SCOPE: &str = "offline.sales.create";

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

#[derive(Debug, Deserialize)]
struct GrantRequest {
    snapshot_id: Uuid,
}

#[derive(Debug, FromRow)]
struct GrantSource {
    snapshot_expires_at: DateTime<Utc>,
    snapshot_payload_hash: Vec<u8>,
    device_public_key_x: Vec<u8>,
    device_public_key_y: Vec<u8>,
    passkey_id: Uuid,
    credential_id: Vec<u8>,
    credential_public_key_x: Vec<u8>,
    credential_public_key_y: Vec<u8>,
}

#[derive(Debug, Serialize, Deserialize)]
struct OfflineGrantClaims {
    version: u8,
    grant_id: Uuid,
    key_id: String,
    user_id: Uuid,
    device_id: Uuid,
    device_public_key_x: String,
    device_public_key_y: String,
    passkey_id: Uuid,
    credential_id: String,
    passkey_public_key_x: String,
    passkey_public_key_y: String,
    rp_id: String,
    origin: String,
    snapshot_id: Uuid,
    snapshot_payload_hash: String,
    issued_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    scopes: Vec<String>,
}

#[derive(Debug, Serialize)]
struct SignedOfflineGrant {
    claims: OfflineGrantClaims,
    signature: String,
    signed_payload: String,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/devices/{device_id}/grants", post(issue_grant))
}

async fn issue_grant(
    State(state): State<AppState>,
    Path(device_id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<GrantRequest>,
) -> Result<Response, (StatusCode, Json<ApiError>)> {
    let actor = auth::authenticated_user_id(&state.pool, &state.auth, &headers)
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
                "You are not allowed to issue an offline grant",
            )
        })?;

    let Some(signing_key) = state.offline_grant_signing_key.as_ref() else {
        return Err(ApiError::response(
            StatusCode::SERVICE_UNAVAILABLE,
            "offline_grants_not_configured",
            "Offline grant signing is not configured",
        ));
    };
    let Some(key_id) = state.offline_grant_key_id.as_deref() else {
        return Err(ApiError::response(
            StatusCode::SERVICE_UNAVAILABLE,
            "offline_grants_not_configured",
            "Offline grant signing is not configured",
        ));
    };
    let Some(rp_id) = state.webauthn_rp_id.as_deref() else {
        return Err(ApiError::response(
            StatusCode::SERVICE_UNAVAILABLE,
            "webauthn_not_configured",
            "WebAuthn is not configured",
        ));
    };
    let Some(origin) = state.webauthn_rp_origin.as_deref() else {
        return Err(ApiError::response(
            StatusCode::SERVICE_UNAVAILABLE,
            "webauthn_not_configured",
            "WebAuthn is not configured",
        ));
    };

    let source = sqlx::query_as::<_, GrantSource>(
        "SELECT s.user_id AS snapshot_user_id,
                s.device_id AS snapshot_device_id,
                s.expires_at AS snapshot_expires_at,
                s.payload_hash AS snapshot_payload_hash,
                d.public_key_x AS device_public_key_x,
                d.public_key_y AS device_public_key_y,
                c.id AS passkey_id,
                c.credential_id,
                c.public_key_x AS credential_public_key_x,
                c.public_key_y AS credential_public_key_y
         FROM offline_snapshot_issue s
         JOIN pos_device d ON d.id=s.device_id
         JOIN offline_passkey_credential c
           ON c.user_id=s.user_id AND c.device_id=s.device_id AND c.revoked_at IS NULL
         WHERE s.id=$1 AND s.user_id=$2 AND s.device_id=$3
           AND s.expires_at > NOW()
           AND d.assigned_user_id=s.user_id AND d.revoked_at IS NULL
         ORDER BY c.last_used_at DESC NULLS LAST, c.created_at DESC
         LIMIT 1",
    )
    .bind(input.snapshot_id)
    .bind(actor)
    .bind(device_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline authorization grant source lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::FORBIDDEN,
            "grant_source_invalid",
            "An active snapshot and assigned device with an active passkey are required",
        )
    })?;

    if source.credential_id.is_empty()
        || source.credential_public_key_x.len() != 32
        || source.credential_public_key_y.len() != 32
        || source.snapshot_payload_hash.len() != 32
    {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "grant_source_invalid",
            "The registered passkey or snapshot is invalid",
        ));
    }

    let now = Utc::now();
    let expires_at = std::cmp::min(
        source.snapshot_expires_at,
        now + Duration::hours(GRANT_TTL_HOURS),
    );
    if expires_at <= now {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "snapshot_expired",
            "The offline catalogue snapshot has expired",
        ));
    }

    let grant_id = Uuid::new_v4();
    let claims = OfflineGrantClaims {
        version: GRANT_VERSION,
        grant_id,
        key_id: key_id.to_owned(),
        user_id: actor,
        device_id,
        device_public_key_x: URL_SAFE_NO_PAD.encode(&source.device_public_key_x),
        device_public_key_y: URL_SAFE_NO_PAD.encode(&source.device_public_key_y),
        passkey_id: source.passkey_id,
        credential_id: URL_SAFE_NO_PAD.encode(&source.credential_id),
        passkey_public_key_x: URL_SAFE_NO_PAD.encode(&source.credential_public_key_x),
        passkey_public_key_y: URL_SAFE_NO_PAD.encode(&source.credential_public_key_y),
        rp_id: rp_id.to_owned(),
        origin: origin.to_owned(),
        snapshot_id: input.snapshot_id,
        snapshot_payload_hash: URL_SAFE_NO_PAD.encode(&source.snapshot_payload_hash),
        issued_at: now,
        expires_at,
        scopes: vec![GRANT_SCOPE.to_owned()],
    };
    let payload = serde_json::to_vec(&claims).map_err(|error| {
        tracing::error!(error=%error, "offline grant serialization failed");
        ApiError::internal()
    })?;
    let signature: p256::ecdsa::Signature = signing_key.sign(&payload);
    let payload_hash = Sha256::digest(&payload).to_vec();

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "offline grant transaction start failed");
        ApiError::internal()
    })?;
    sqlx::query(
        "INSERT INTO offline_authorization_grant
         (id,user_id,device_id,passkey_credential_id,snapshot_id,key_id,payload,payload_hash,issued_at,expires_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
    )
    .bind(grant_id)
    .bind(actor)
    .bind(device_id)
    .bind(source.passkey_id)
    .bind(input.snapshot_id)
    .bind(key_id)
    .bind(serde_json::to_value(&claims).map_err(|_| ApiError::internal())?)
    .bind(payload_hash)
    .bind(now)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline grant persistence failed");
        ApiError::internal()
    })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, "offline grant transaction commit failed");
        ApiError::internal()
    })?;

    let mut response = Json(SignedOfflineGrant {
        claims,
        signature: URL_SAFE_NO_PAD.encode(signature.to_bytes()),
        signed_payload: URL_SAFE_NO_PAD.encode(&payload),
    })
    .into_response();
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::{SigningKey, signature::Verifier};

    #[test]
    fn grant_signature_verifies_only_the_exact_serialized_claims() {
        let signing_key = SigningKey::from_slice(&[1_u8; 32]).expect("valid P-256 scalar");
        let issued_at = DateTime::from_timestamp(1_800_000_000, 0).expect("valid timestamp");
        let claims = OfflineGrantClaims {
            version: GRANT_VERSION,
            grant_id: Uuid::nil(),
            key_id: "offline-grant-test".to_owned(),
            user_id: Uuid::nil(),
            device_id: Uuid::nil(),
            device_public_key_x: URL_SAFE_NO_PAD.encode([5_u8; 32]),
            device_public_key_y: URL_SAFE_NO_PAD.encode([6_u8; 32]),
            passkey_id: Uuid::nil(),
            credential_id: "credential".to_owned(),
            passkey_public_key_x: URL_SAFE_NO_PAD.encode([2_u8; 32]),
            passkey_public_key_y: URL_SAFE_NO_PAD.encode([3_u8; 32]),
            rp_id: "localhost".to_owned(),
            origin: "http://localhost:5173".to_owned(),
            snapshot_id: Uuid::nil(),
            snapshot_payload_hash: URL_SAFE_NO_PAD.encode([4_u8; 32]),
            issued_at,
            expires_at: issued_at + Duration::hours(GRANT_TTL_HOURS),
            scopes: vec![GRANT_SCOPE.to_owned()],
        };

        let payload = serde_json::to_vec(&claims).expect("claims serialize");
        let signature: p256::ecdsa::Signature = signing_key.sign(&payload);

        assert_eq!(signature.to_bytes().len(), 64);
        signing_key
            .verifying_key()
            .verify(&payload, &signature)
            .expect("signature verifies against exact claims");

        let mut tampered_payload = payload;
        tampered_payload.push(b' ');
        assert!(
            signing_key
                .verifying_key()
                .verify(&tampered_payload, &signature)
                .is_err(),
            "modified claims must not verify"
        );
    }

    #[test]
    fn grant_claims_are_limited_to_ordinary_offline_sales() {
        assert_eq!(GRANT_SCOPE, "offline.sales.create");
        assert_eq!(GRANT_TTL_HOURS, 12);
    }
}
