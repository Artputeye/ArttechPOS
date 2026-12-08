use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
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
}
#[derive(Debug, Serialize, FromRow)]
struct TaxConfiguration {
    id: Uuid,
    version: i64,
    vat_registration_status: String,
    tax_calculation_mode: String,
    effective_at: DateTime<Utc>,
    reason: String,
    created_at: DateTime<Utc>,
}
#[derive(Debug, Deserialize)]
struct SaveTaxConfiguration {
    vat_registration_status: String,
    tax_calculation_mode: String,
    effective_at: Option<DateTime<Utc>>,
    reason: String,
}
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/current", get(get_current))
        .route("/", post(create_version))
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
                ApiError::response(status, "unauthorized", "A valid session is required")
            }
        })?;
    super::authz::require_permission(&state.pool, actor, "tax.manage")
        .await
        .map_err(|_| {
            ApiError::response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Only a Manager can manage tax registration settings",
            )
        })?;
    Ok(actor)
}
async fn get_current(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<TaxConfiguration>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers).await?;
    let row=sqlx::query_as::<_,TaxConfiguration>(
        "SELECT id,version,vat_registration_status,tax_calculation_mode,effective_at,reason,created_at
         FROM tax_configuration WHERE effective_at<=NOW() ORDER BY version DESC LIMIT 1"
    ).fetch_optional(&state.pool).await.map_err(|error|{
        tracing::error!(error=%error,"Tax configuration read failed");ApiError::internal()
    })?.ok_or_else(||ApiError::response(StatusCode::CONFLICT,"tax_configuration_missing","Tax configuration has not been initialized"))?;
    Ok(Json(row))
}
async fn create_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<SaveTaxConfiguration>,
) -> Result<(StatusCode, Json<TaxConfiguration>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers).await?;
    input.vat_registration_status = input.vat_registration_status.trim().to_ascii_lowercase();
    input.tax_calculation_mode = input.tax_calculation_mode.trim().to_ascii_lowercase();
    input.reason = input.reason.trim().to_owned();
    let valid = (input.vat_registration_status == "not_registered"
        && input.tax_calculation_mode == "not_applicable")
        || (input.vat_registration_status == "registered"
            && ["vat_inclusive", "vat_exclusive"].contains(&input.tax_calculation_mode.as_str()));
    if !valid || !(10..=500).contains(&input.reason.chars().count()) {
        return Err(ApiError::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_tax_configuration",
            "Choose a valid VAT status and tax mode, and provide an audit reason of 10-500 characters",
        ));
    }
    let effective_at = input.effective_at.unwrap_or_else(Utc::now);
    let now = Utc::now();
    if effective_at < now || effective_at > now + chrono::Duration::minutes(1) {
        return Err(ApiError::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "retroactive_tax_change_forbidden",
            "Tax registration changes take effect immediately and cannot be backdated or scheduled.",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let current:Option<(i64,String,String,DateTime<Utc>)>=sqlx::query_as(
        "SELECT version,vat_registration_status,tax_calculation_mode,effective_at FROM tax_configuration ORDER BY version DESC LIMIT 1 FOR UPDATE"
    ).fetch_optional(&mut *tx).await.map_err(|_|ApiError::internal())?;
    let version = if let Some((current_version, _, _, previous_effective)) = current {
        if effective_at < previous_effective {
            return Err(ApiError::response(
                StatusCode::UNPROCESSABLE_ENTITY,
                "tax_effective_date_order",
                "A new tax configuration must not precede the previous configuration",
            ));
        }
        current_version + 1
    } else {
        1
    };
    let business_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM business_profile WHERE is_active=TRUE)")
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| ApiError::internal())?;
    if !business_exists {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "business_setup_required",
            "Configure the business profile before changing tax registration",
        ));
    }
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO tax_configuration(id,version,vat_registration_status,tax_calculation_mode,effective_at,reason,created_by)
         VALUES($1,$2,$3,$4,$5,$6,$7)"
    ).bind(id).bind(version).bind(&input.vat_registration_status).bind(&input.tax_calculation_mode)
     .bind(effective_at).bind(&input.reason).bind(actor).execute(&mut *tx).await.map_err(|error|{
        tracing::error!(error=%error,"Tax configuration version insert failed");ApiError::internal()
     })?;
    sqlx::query(
        "UPDATE business_profile SET vat_registered=$1,updated_at=NOW() WHERE is_active=TRUE",
    )
    .bind(input.vat_registration_status == "registered")
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error,"Business VAT registration state update failed");
        ApiError::internal()
    })?;
    sqlx::query(
        "INSERT INTO audit_log(id,actor_user_id,action,entity_type,entity_id,reason,after_data,occurred_at)
         VALUES($1,$2,'tax.configuration.created','tax_configuration',$3,$4,
         jsonb_build_object('version',$5,'vat_registration_status',$6,'tax_calculation_mode',$7,'effective_at',$8),NOW())"
    ).bind(Uuid::new_v4()).bind(actor).bind(id).bind(&input.reason).bind(version)
     .bind(&input.vat_registration_status).bind(&input.tax_calculation_mode).bind(effective_at)
     .execute(&mut *tx).await.map_err(|error|{
        tracing::error!(error=%error,"Tax configuration audit insert failed");ApiError::internal()
     })?;
    tx.commit().await.map_err(|_| ApiError::internal())?;
    let row=sqlx::query_as::<_,TaxConfiguration>(
        "SELECT id,version,vat_registration_status,tax_calculation_mode,effective_at,reason,created_at FROM tax_configuration WHERE id=$1"
    ).bind(id).fetch_one(&state.pool).await.map_err(|_|ApiError::internal())?;
    Ok((StatusCode::CREATED, Json(row)))
}
