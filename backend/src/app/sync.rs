use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use uuid::Uuid;

use super::{
    AppState,
    offline_ingestion::{OfflineSaleEvent, verify_device_signature, verify_grant_envelope},
    sales,
};

#[derive(Debug, Serialize)]
struct SyncError {
    code: &'static str,
    message: &'static str,
}

impl SyncError {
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

#[derive(Debug, Serialize, Deserialize)]
struct SyncAcknowledgement {
    offline_sale_id: Uuid,
    accepted: bool,
    idempotent_replay: bool,
    sale_id: Uuid,
    sale_no: String,
    accepted_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct GrantState {
    stored_payload: serde_json::Value,
    stored_payload_hash: Vec<u8>,
    stored_key_id: String,
    stored_user_id: Uuid,
    stored_device_id: Uuid,
    stored_passkey_id: Uuid,
    stored_snapshot_id: Uuid,
    stored_issued_at: DateTime<Utc>,
    stored_expires_at: DateTime<Utc>,
    grant_revoked_at: Option<DateTime<Utc>>,
    device_assigned_user_id: Option<Uuid>,
    device_public_key_x: Option<Vec<u8>>,
    device_public_key_y: Option<Vec<u8>>,
    device_revoked_at: Option<DateTime<Utc>>,
    user_is_active: bool,
    user_password_reset_required: bool,
    can_create_sales: bool,
    passkey_user_id: Uuid,
    passkey_device_id: Uuid,
    passkey_credential_id: Vec<u8>,
    passkey_public_key_x: Vec<u8>,
    passkey_public_key_y: Vec<u8>,
    passkey_revoked_at: Option<DateTime<Utc>>,
    snapshot_user_id: Uuid,
    snapshot_device_id: Uuid,
    snapshot_payload_hash: Vec<u8>,
    snapshot_payload: serde_json::Value,
    snapshot_expires_at: DateTime<Utc>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/sales", post(sync_sale))
}

fn acknowledgement_response(status: StatusCode, body: SyncAcknowledgement) -> Response {
    let mut response = (status, Json(body)).into_response();
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    response
}

fn decode_key_coordinate(value: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(value).ok()
}

#[derive(Debug, Deserialize)]
struct SnapshotCatalogueItem {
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
    unit_price: String,
    track_stock: bool,
}

#[derive(Debug, FromRow)]
struct CurrentCatalogueItem {
    product_id: Uuid,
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
    unit_price: String,
    track_stock: bool,
}

async fn ensure_snapshot_is_current(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    snapshot: &serde_json::Value,
    input: &sales::CheckoutInput,
) -> Result<(), (StatusCode, Json<SyncError>)> {
    let stale = || {
        SyncError::response(
            StatusCode::CONFLICT,
            "offline_snapshot_stale",
            "Catalogue pricing, units, product data or VAT configuration changed; refresh the snapshot before reconciling this sale",
        )
    };

    let snapshot_tax_status = snapshot["vat_registration_status"]
        .as_str()
        .ok_or_else(stale)?;
    let snapshot_vat_registered = snapshot["business_vat_registered"]
        .as_bool()
        .ok_or_else(stale)?;
    let current_tax_status: String = sqlx::query_scalar(
        "SELECT vat_registration_status FROM tax_configuration WHERE effective_at<=NOW() ORDER BY version DESC LIMIT 1",
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline snapshot current tax lookup failed");
        SyncError::internal()
    })?
    .ok_or_else(stale)?;
    let current_vat_registered: bool = sqlx::query_scalar(
        "SELECT vat_registered FROM business_profile WHERE is_active=TRUE",
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline snapshot current business VAT lookup failed");
        SyncError::internal()
    })?
    .unwrap_or(true);
    if snapshot_tax_status != current_tax_status
        || snapshot_vat_registered != current_vat_registered
    {
        return Err(stale());
    }

    let catalogue = snapshot["catalogue"].as_array().ok_or_else(stale)?;
    for line in &input.lines {
        let snapshot_item = catalogue
            .iter()
            .find(|item| {
                item["product_unit_id"].as_str() == Some(line.product_unit_id.to_string().as_str())
            })
            .cloned()
            .ok_or_else(stale)?;
        let snapshot_item: SnapshotCatalogueItem =
            serde_json::from_value(snapshot_item).map_err(|_| stale())?;
        if snapshot_item.product_unit_id != line.product_unit_id {
            return Err(stale());
        }

        let current = sqlx::query_as::<_, CurrentCatalogueItem>(
            "SELECT p.id AS product_id,p.sku,p.name AS product_name,
             (SELECT b.barcode FROM product_barcode b WHERE b.product_id=p.id ORDER BY b.is_primary DESC,b.barcode LIMIT 1) AS barcode,
             u.code AS unit_code,u.name AS unit_name,u.decimal_places AS unit_precision,
             pu.conversion_factor::text AS conversion_factor,
             bu.code AS base_unit_code,bu.name AS base_unit_name,bu.decimal_places AS base_precision,
             pp.unit_price::text AS unit_price,p.track_stock
             FROM product_unit pu
             JOIN product p ON p.id=pu.product_id
             JOIN unit u ON u.id=pu.unit_id
             JOIN unit bu ON bu.id=p.base_unit_id
             JOIN price_list pl ON pl.is_default=TRUE AND pl.is_active=TRUE
             JOIN LATERAL (
                 SELECT unit_price FROM product_price x
                 WHERE x.price_list_id=pl.id AND x.product_unit_id=pu.id
                   AND x.valid_from<=NOW() AND (x.valid_to IS NULL OR x.valid_to>NOW())
                 ORDER BY x.valid_from DESC LIMIT 1
             ) pp ON TRUE
             WHERE pu.id=$1 AND pu.is_active=TRUE AND pu.can_sell=TRUE AND p.is_active=TRUE
             FOR SHARE OF pu,p,u,bu",
        )
        .bind(line.product_unit_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "offline snapshot current catalogue lookup failed");
            SyncError::internal()
        })?
        .ok_or_else(stale)?;

        if snapshot_item.product_id != current.product_id
            || snapshot_item.sku != current.sku
            || snapshot_item.product_name != current.product_name
            || snapshot_item.barcode != current.barcode
            || snapshot_item.unit_code != current.unit_code
            || snapshot_item.unit_name != current.unit_name
            || snapshot_item.unit_precision != current.unit_precision
            || snapshot_item.conversion_factor != current.conversion_factor
            || snapshot_item.base_unit_code != current.base_unit_code
            || snapshot_item.base_unit_name != current.base_unit_name
            || snapshot_item.base_precision != current.base_precision
            || snapshot_item.unit_price != current.unit_price
            || snapshot_item.track_stock != current.track_stock
        {
            return Err(stale());
        }
    }
    Ok(())
}

async fn sync_sale(
    State(state): State<AppState>,
    Json(mut event): Json<OfflineSaleEvent>,
) -> Result<Response, (StatusCode, Json<SyncError>)> {
    let Some(signing_key) = state.offline_grant_signing_key.as_ref() else {
        return Err(SyncError::response(
            StatusCode::SERVICE_UNAVAILABLE,
            "offline_sync_not_configured",
            "Offline sale synchronization is not configured",
        ));
    };
    let Some(key_id) = state.offline_grant_key_id.as_deref() else {
        return Err(SyncError::response(
            StatusCode::SERVICE_UNAVAILABLE,
            "offline_sync_not_configured",
            "Offline sale synchronization is not configured",
        ));
    };

    let claims = &event.grant.claims;
    let signed_grant_payload =
        verify_grant_envelope(&event.grant, signing_key.verifying_key(), key_id).map_err(|_| {
            SyncError::response(
                StatusCode::FORBIDDEN,
                "offline_grant_invalid",
                "The offline authorization grant is invalid",
            )
        })?;

    if claims.user_id.is_nil()
        || claims.device_id.is_nil()
        || claims.snapshot_id.is_nil()
        || claims.grant_id.is_nil()
        || event.payload.idempotency_key != event.offline_sale_id
    {
        return Err(SyncError::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "offline_event_invalid",
            "The offline sale event identifiers are invalid",
        ));
    }

    let signed_checkout_payload = serde_json::to_vec(&event.payload).map_err(|_| {
        SyncError::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "offline_payload_invalid",
            "The offline sale payload is invalid",
        )
    })?;
    verify_device_signature(
        claims,
        event.offline_sale_id,
        &signed_checkout_payload,
        &event.device_signature,
    )
    .map_err(|_| {
        SyncError::response(
            StatusCode::FORBIDDEN,
            "offline_device_proof_invalid",
            "The enrolled device signature could not be verified",
        )
    })?;

    let occurred_at = event.payload.occurred_at.ok_or_else(|| {
        SyncError::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "offline_occurred_at_required",
            "An offline sale must include its original occurrence time",
        )
    })?;
    let now = Utc::now();
    if claims.issued_at > now
        || occurred_at < claims.issued_at
        || occurred_at > claims.expires_at
        || occurred_at > now + chrono::Duration::minutes(5)
    {
        return Err(SyncError::response(
            StatusCode::FORBIDDEN,
            "offline_grant_expired",
            "The offline sale is outside the authorization period",
        ));
    }

    sales::validate_checkout_input(&mut event.payload).map_err(|_| {
        SyncError::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "offline_payload_invalid",
            "Review the products, quantities and payment amounts",
        )
    })?;
    let request_hash =
        sales::checkout_request_hash(&event.payload).map_err(|_| SyncError::internal())?;

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "offline sale transaction start failed");
        SyncError::internal()
    })?;

    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text || ':' || $2::text,0))")
        .bind(claims.device_id)
        .bind(event.offline_sale_id)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "offline event idempotency lock failed");
            SyncError::internal()
        })?;

    if let Some((stored_user, stored_grant, stored_hash, stored_ack)) =
        sqlx::query_as::<_, (Uuid, Uuid, Vec<u8>, serde_json::Value)>(
            "SELECT user_id,grant_id,request_hash,acknowledgement
             FROM offline_sale_ingestion
             WHERE device_id=$1 AND offline_sale_id=$2",
        )
        .bind(claims.device_id)
        .bind(event.offline_sale_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "offline event replay lookup failed");
            SyncError::internal()
        })?
    {
        if stored_user != claims.user_id
            || stored_grant != claims.grant_id
            || stored_hash.as_slice() != request_hash.as_slice()
        {
            return Err(SyncError::response(
                StatusCode::CONFLICT,
                "offline_event_id_reused",
                "This offline sale identifier was already used for a different event",
            ));
        }
        let mut acknowledgement: SyncAcknowledgement =
            serde_json::from_value(stored_ack).map_err(|_| SyncError::internal())?;
        acknowledgement.idempotent_replay = true;
        tx.commit().await.map_err(|error| {
            tracing::error!(error=%error, "offline event replay transaction failed");
            SyncError::internal()
        })?;
        return Ok(acknowledgement_response(StatusCode::OK, acknowledgement));
    }

    // An already accepted event may be retried after its grant expires when
    // the original acknowledgement was lost. The exact signed event ID and
    // payload hash were matched above, so this path cannot create a new sale.
    if claims.expires_at <= now {
        return Err(SyncError::response(
            StatusCode::FORBIDDEN,
            "offline_grant_expired",
            "The offline sale is outside the authorization period",
        ));
    }

    let grant_state = sqlx::query_as::<_, GrantState>(
        "SELECT
            g.payload AS stored_payload,
            g.payload_hash AS stored_payload_hash,
            g.key_id AS stored_key_id,
            g.user_id AS stored_user_id,
            g.device_id AS stored_device_id,
            g.passkey_credential_id AS stored_passkey_id,
            g.snapshot_id AS stored_snapshot_id,
            g.issued_at AS stored_issued_at,
            g.expires_at AS stored_expires_at,
            g.revoked_at AS grant_revoked_at,
            d.assigned_user_id AS device_assigned_user_id,
            d.public_key_x AS device_public_key_x,
            d.public_key_y AS device_public_key_y,
            d.revoked_at AS device_revoked_at,
            u.is_active AS user_is_active,
            u.password_reset_required AS user_password_reset_required,
            EXISTS (
                SELECT 1
                FROM user_role ur
                JOIN role_permission rp ON rp.role_id=ur.role_id
                JOIN permission p ON p.id=rp.permission_id
                WHERE ur.user_id=u.id AND p.code='sales.create'
            ) AS can_create_sales,
            c.user_id AS passkey_user_id,
            c.device_id AS passkey_device_id,
            c.credential_id AS passkey_credential_id,
            c.public_key_x AS passkey_public_key_x,
            c.public_key_y AS passkey_public_key_y,
            c.revoked_at AS passkey_revoked_at,
            s.user_id AS snapshot_user_id,
            s.device_id AS snapshot_device_id,
            s.payload_hash AS snapshot_payload_hash,
            s.payload AS snapshot_payload,
            s.expires_at AS snapshot_expires_at
         FROM offline_authorization_grant g
         JOIN pos_device d ON d.id=g.device_id
         JOIN app_user u ON u.id=g.user_id
         JOIN offline_passkey_credential c ON c.id=g.passkey_credential_id
         JOIN offline_snapshot_issue s ON s.id=g.snapshot_id
         WHERE g.id=$1
         FOR UPDATE OF g,d,u,c,s",
    )
    .bind(claims.grant_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline grant state lookup failed");
        SyncError::internal()
    })?
    .ok_or_else(|| {
        SyncError::response(
            StatusCode::FORBIDDEN,
            "offline_grant_not_found",
            "The offline authorization grant is no longer valid",
        )
    })?;

    let expected_payload = serde_json::to_value(claims).map_err(|_| SyncError::internal())?;
    let expected_hash = Sha256::digest(&signed_grant_payload);
    let device_key_x = decode_key_coordinate(&claims.device_public_key_x);
    let device_key_y = decode_key_coordinate(&claims.device_public_key_y);
    let passkey_key_x = decode_key_coordinate(&claims.passkey_public_key_x);
    let passkey_key_y = decode_key_coordinate(&claims.passkey_public_key_y);
    let credential_id = URL_SAFE_NO_PAD.decode(&claims.credential_id).ok();
    let snapshot_hash = URL_SAFE_NO_PAD.decode(&claims.snapshot_payload_hash).ok();

    let rp_id_matches = state.webauthn_rp_id.as_deref() == Some(claims.rp_id.as_str());
    let origin_matches = state.webauthn_rp_origin.as_deref() == Some(claims.origin.as_str());
    let grant_is_current = grant_state.grant_revoked_at.is_none()
        && grant_state.stored_payload == expected_payload
        && grant_state.stored_payload_hash.as_slice() == expected_hash.as_slice()
        && grant_state.stored_key_id == claims.key_id
        && grant_state.stored_user_id == claims.user_id
        && grant_state.stored_device_id == claims.device_id
        && grant_state.stored_passkey_id == claims.passkey_id
        && grant_state.stored_snapshot_id == claims.snapshot_id
        && grant_state.stored_issued_at.timestamp_micros() == claims.issued_at.timestamp_micros()
        && grant_state.stored_expires_at.timestamp_micros() == claims.expires_at.timestamp_micros()
        && grant_state.stored_expires_at <= grant_state.snapshot_expires_at
        && grant_state.device_assigned_user_id == Some(claims.user_id)
        && grant_state.device_revoked_at.is_none()
        && grant_state.user_is_active
        && !grant_state.user_password_reset_required
        && grant_state.can_create_sales
        && grant_state.passkey_user_id == claims.user_id
        && grant_state.passkey_device_id == claims.device_id
        && grant_state.passkey_revoked_at.is_none()
        && credential_id.as_deref() == Some(grant_state.passkey_credential_id.as_slice())
        && passkey_key_x.as_deref() == Some(grant_state.passkey_public_key_x.as_slice())
        && passkey_key_y.as_deref() == Some(grant_state.passkey_public_key_y.as_slice())
        && device_key_x.as_deref() == grant_state.device_public_key_x.as_deref()
        && device_key_y.as_deref() == grant_state.device_public_key_y.as_deref()
        && snapshot_hash.as_deref() == Some(grant_state.snapshot_payload_hash.as_slice())
        && grant_state.snapshot_user_id == claims.user_id
        && grant_state.snapshot_device_id == claims.device_id
        && grant_state.snapshot_expires_at > now
        && rp_id_matches
        && origin_matches;

    if !grant_is_current {
        return Err(SyncError::response(
            StatusCode::FORBIDDEN,
            "offline_grant_revoked_or_stale",
            "The user, device, passkey, snapshot or offline grant is no longer active",
        ));
    }

    ensure_snapshot_is_current(&mut tx, &grant_state.snapshot_payload, &event.payload).await?;

    let sale_id = sales::create_sale_in_transaction(
        &state,
        &mut tx,
        claims.user_id,
        &event.payload,
        &request_hash,
        false,
    )
    .await
    .map_err(|(status, _)| {
        let (code, message) = if status == StatusCode::CONFLICT {
            (
                "offline_sale_conflict",
                "The sale conflicts with current stock or business configuration",
            )
        } else {
            (
                "offline_sale_rejected",
                "The offline sale could not be accepted",
            )
        };
        SyncError::response(status, code, message)
    })?;

    let sale_no = sqlx::query_scalar::<_, String>("SELECT sale_no FROM pos_sale WHERE id=$1")
        .bind(sale_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "offline sale receipt number lookup failed");
            SyncError::internal()
        })?;
    let accepted_at = sqlx::query_scalar::<_, DateTime<Utc>>("SELECT NOW()")
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "offline sale acknowledgement time lookup failed");
            SyncError::internal()
        })?;

    let acknowledgement = SyncAcknowledgement {
        offline_sale_id: event.offline_sale_id,
        accepted: true,
        idempotent_replay: false,
        sale_id,
        sale_no,
        accepted_at,
    };
    let acknowledgement_json =
        serde_json::to_value(&acknowledgement).map_err(|_| SyncError::internal())?;

    sqlx::query(
        "INSERT INTO offline_sale_ingestion
         (id,device_id,user_id,grant_id,snapshot_id,offline_sale_id,idempotency_key,request_hash,sale_id,acknowledgement,accepted_at)
         VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
    )
    .bind(Uuid::new_v4())
    .bind(claims.device_id)
    .bind(claims.user_id)
    .bind(claims.grant_id)
    .bind(claims.snapshot_id)
    .bind(event.offline_sale_id)
    .bind(event.offline_sale_id)
    .bind(&request_hash)
    .bind(sale_id)
    .bind(acknowledgement_json)
    .bind(accepted_at)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "offline sale acknowledgement persistence failed");
        SyncError::internal()
    })?;

    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, "offline sale transaction commit failed");
        SyncError::internal()
    })?;

    Ok(acknowledgement_response(
        StatusCode::CREATED,
        acknowledgement,
    ))
}
