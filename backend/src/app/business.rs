use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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
    fn invalid() -> (StatusCode, Json<Self>) {
        Self::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_business_profile",
            "Review the business and branch details",
        )
    }
}

#[derive(Debug, Serialize, FromRow)]
struct BusinessProfile {
    id: Uuid,
    legal_name: String,
    trade_name: Option<String>,
    tax_id: String,
    head_office_code: Option<String>,
    address_line: String,
    subdistrict: Option<String>,
    district: Option<String>,
    province: Option<String>,
    postal_code: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    promptpay_phone: Option<String>,
    vat_registered: bool,
    default_currency: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
struct BranchProfile {
    id: Uuid,
    branch_code: String,
    name: String,
    is_head_office: bool,
    address_line: Option<String>,
    subdistrict: Option<String>,
    district: Option<String>,
    province: Option<String>,
    postal_code: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
struct BusinessSetupResponse {
    configured: bool,
    business: Option<BusinessProfile>,
    branch: Option<BranchProfile>,
}

#[derive(Debug, Deserialize, Serialize)]
struct BusinessInput {
    legal_name: String,
    trade_name: Option<String>,
    tax_id: String,
    head_office_code: Option<String>,
    address_line: String,
    subdistrict: Option<String>,
    district: Option<String>,
    province: Option<String>,
    postal_code: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    promptpay_phone: Option<String>,
    vat_registered: bool,
}

#[derive(Debug, Deserialize, Serialize)]
struct BranchInput {
    branch_code: String,
    name: String,
    is_head_office: bool,
    address_line: Option<String>,
    subdistrict: Option<String>,
    district: Option<String>,
    province: Option<String>,
    postal_code: Option<String>,
    phone: Option<String>,
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SaveBusinessSetupRequest {
    business: BusinessInput,
    branch: BranchInput,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(get_setup).put(save_setup))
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
        tracing::warn!(actor_id = %actor, permission, error = ?error, "business settings permission denied");
        ApiError::response(StatusCode::FORBIDDEN, "forbidden", "You are not allowed to manage business settings")
    })?;
    Ok(actor)
}

fn optional_text(value: &mut Option<String>, max: usize) -> bool {
    if let Some(raw) = value {
        let trimmed = raw.trim().to_owned();
        if trimmed.is_empty() {
            *value = None;
            return true;
        }
        if trimmed.chars().count() > max {
            return false;
        }
        *value = Some(trimmed);
    }
    true
}

fn required_text(value: &mut String, max: usize) -> bool {
    *value = value.trim().to_owned();
    !value.is_empty() && value.chars().count() <= max
}

fn valid_email(value: &Option<String>) -> bool {
    value.as_ref().is_none_or(|email| {
        email.len() <= 254
            && email.contains('@')
            && !email.starts_with('@')
            && !email.ends_with('@')
    })
}

fn validate_request(request: &mut SaveBusinessSetupRequest) -> bool {
    if !required_text(&mut request.business.legal_name, 250)
        || !required_text(&mut request.business.tax_id, 20)
        || !required_text(&mut request.business.address_line, 4000)
        || !required_text(&mut request.branch.branch_code, 20)
        || !required_text(&mut request.branch.name, 200)
    {
        return false;
    }
    let tax_id: String = request
        .business
        .tax_id
        .chars()
        .filter(|ch| *ch != '-' && !ch.is_whitespace())
        .collect();
    if tax_id.len() != 13 || !tax_id.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    request.business.tax_id = tax_id;

    for value in [
        &mut request.business.trade_name,
        &mut request.business.head_office_code,
        &mut request.business.subdistrict,
        &mut request.business.district,
        &mut request.business.province,
        &mut request.business.postal_code,
        &mut request.business.phone,
        &mut request.business.email,
        &mut request.business.promptpay_phone,
        &mut request.branch.address_line,
        &mut request.branch.subdistrict,
        &mut request.branch.district,
        &mut request.branch.province,
        &mut request.branch.postal_code,
        &mut request.branch.phone,
        &mut request.branch.email,
    ] {
        if !optional_text(value, 4000) {
            return false;
        }
    }
    if let Some(phone) = request.business.promptpay_phone.as_mut() {
        let normalized: String = phone
            .chars()
            .filter(|ch| *ch != '-' && !ch.is_whitespace())
            .collect();
        if normalized.len() != 10
            || !normalized.starts_with('0')
            || !normalized
                .as_bytes()
                .get(1)
                .is_some_and(|digit| matches!(*digit, b'6' | b'8' | b'9'))
            || !normalized.bytes().all(|byte| byte.is_ascii_digit())
        {
            return false;
        }
        *phone = normalized;
    }

    !(request
        .business
        .trade_name
        .as_ref()
        .is_some_and(|v| v.chars().count() > 250)
        || request
            .business
            .head_office_code
            .as_ref()
            .is_some_and(|v| v.chars().count() > 10)
        || request
            .business
            .subdistrict
            .as_ref()
            .is_some_and(|v| v.chars().count() > 120)
        || request
            .business
            .district
            .as_ref()
            .is_some_and(|v| v.chars().count() > 120)
        || request
            .business
            .province
            .as_ref()
            .is_some_and(|v| v.chars().count() > 120)
        || request
            .business
            .postal_code
            .as_ref()
            .is_some_and(|v| v.chars().count() > 10)
        || request
            .branch
            .address_line
            .as_ref()
            .is_some_and(|v| v.chars().count() > 4000)
        || request
            .branch
            .subdistrict
            .as_ref()
            .is_some_and(|v| v.chars().count() > 120)
        || request
            .branch
            .district
            .as_ref()
            .is_some_and(|v| v.chars().count() > 120)
        || request
            .branch
            .province
            .as_ref()
            .is_some_and(|v| v.chars().count() > 120)
        || request
            .branch
            .postal_code
            .as_ref()
            .is_some_and(|v| v.chars().count() > 10)
        || request
            .business
            .phone
            .as_ref()
            .is_some_and(|v| v.chars().count() > 50)
        || request
            .branch
            .phone
            .as_ref()
            .is_some_and(|v| v.chars().count() > 50)
        || request
            .branch
            .email
            .as_ref()
            .is_some_and(|v| v.chars().count() > 254)
        || !valid_email(&request.business.email)
        || !valid_email(&request.branch.email))
}

async fn get_setup(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<Json<BusinessSetupResponse>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "business.read").await?;
    let business = sqlx::query_as::<_, BusinessProfile>(
        "SELECT id, legal_name, trade_name, tax_id, head_office_code, address_line,
                subdistrict, district, province, postal_code, phone, email, promptpay_phone,
                vat_registered, default_currency, created_at, updated_at
         FROM business_profile WHERE is_active = TRUE",
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "business profile lookup failed");
        ApiError::internal()
    })?;
    let branch = sqlx::query_as::<_, BranchProfile>(
        "SELECT id, branch_code, name, is_head_office, address_line, subdistrict,
                district, province, postal_code, phone, email, created_at, updated_at
         FROM branch_profile WHERE is_active = TRUE",
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "branch profile lookup failed");
        ApiError::internal()
    })?;
    Ok(Json(BusinessSetupResponse {
        configured: business.is_some() && branch.is_some(),
        business,
        branch,
    }))
}

async fn save_setup(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Json(mut request): Json<SaveBusinessSetupRequest>,
) -> Result<Json<BusinessSetupResponse>, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "business.update").await?;
    // This business is not VAT-registered. Do not allow the profile form/API to
    // accidentally enable VAT registration; tax status is managed separately.
    request.business.vat_registered = false;
    if !validate_request(&mut request) {
        return Err(ApiError::invalid());
    }

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error = %error, "business settings transaction start failed");
        ApiError::internal()
    })?;

    let before_business = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(profile) FROM business_profile profile WHERE is_active = TRUE FOR UPDATE",
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "business profile snapshot failed");
        ApiError::internal()
    })?;
    let before_branch = sqlx::query_scalar::<_, Value>(
        "SELECT to_jsonb(branch) FROM branch_profile branch WHERE is_active = TRUE FOR UPDATE",
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "branch profile snapshot failed");
        ApiError::internal()
    })?;

    let business = sqlx::query_as::<_, BusinessProfile>(
        "INSERT INTO business_profile (
            id, legal_name, trade_name, tax_id, head_office_code, address_line,
            subdistrict, district, province, postal_code, phone, email, promptpay_phone, vat_registered, default_currency
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,'THB')
         ON CONFLICT (is_active) WHERE is_active = TRUE DO UPDATE SET
            legal_name = EXCLUDED.legal_name, trade_name = EXCLUDED.trade_name,
            tax_id = EXCLUDED.tax_id, head_office_code = EXCLUDED.head_office_code,
            address_line = EXCLUDED.address_line, subdistrict = EXCLUDED.subdistrict,
            district = EXCLUDED.district, province = EXCLUDED.province,
            postal_code = EXCLUDED.postal_code, phone = EXCLUDED.phone,
            email = EXCLUDED.email, promptpay_phone = EXCLUDED.promptpay_phone,
            vat_registered = EXCLUDED.vat_registered, updated_at = NOW()
         RETURNING id, legal_name, trade_name, tax_id, head_office_code, address_line,
                   subdistrict, district, province, postal_code, phone, email, promptpay_phone,
                   vat_registered, default_currency, created_at, updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(&request.business.legal_name)
    .bind(&request.business.trade_name)
    .bind(&request.business.tax_id)
    .bind(&request.business.head_office_code)
    .bind(&request.business.address_line)
    .bind(&request.business.subdistrict)
    .bind(&request.business.district)
    .bind(&request.business.province)
    .bind(&request.business.postal_code)
    .bind(&request.business.phone)
    .bind(&request.business.email)
    .bind(&request.business.promptpay_phone)
    .bind(request.business.vat_registered)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "business profile save failed");
        ApiError::internal()
    })?;

    let branch = sqlx::query_as::<_, BranchProfile>(
        "INSERT INTO branch_profile (
            id, branch_code, name, is_head_office, address_line, subdistrict,
            district, province, postal_code, phone, email
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
         ON CONFLICT (is_active) WHERE is_active = TRUE DO UPDATE SET
            branch_code = EXCLUDED.branch_code, name = EXCLUDED.name,
            is_head_office = EXCLUDED.is_head_office, address_line = EXCLUDED.address_line,
            subdistrict = EXCLUDED.subdistrict, district = EXCLUDED.district,
            province = EXCLUDED.province, postal_code = EXCLUDED.postal_code,
            phone = EXCLUDED.phone, email = EXCLUDED.email, updated_at = NOW()
         RETURNING id, branch_code, name, is_head_office, address_line, subdistrict,
                   district, province, postal_code, phone, email, created_at, updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(&request.branch.branch_code)
    .bind(&request.branch.name)
    .bind(request.branch.is_head_office)
    .bind(&request.branch.address_line)
    .bind(&request.branch.subdistrict)
    .bind(&request.branch.district)
    .bind(&request.branch.province)
    .bind(&request.branch.postal_code)
    .bind(&request.branch.phone)
    .bind(&request.branch.email)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "branch profile save failed");
        if matches!(&error, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505")) {
            ApiError::response(
                StatusCode::CONFLICT,
                "branch_code_conflict",
                "The branch code is already in use",
            )
        } else {
            ApiError::internal()
        }
    })?;

    let business_after = serde_json::to_value(&business).map_err(|error| {
        tracing::error!(error = %error, "business profile audit snapshot serialization failed");
        ApiError::internal()
    })?;
    let branch_after = serde_json::to_value(&branch).map_err(|error| {
        tracing::error!(error = %error, "branch profile audit snapshot serialization failed");
        ApiError::internal()
    })?;
    for (entity_type, entity_id, before_data, after_data) in [
        (
            "business_profile",
            business.id,
            before_business,
            business_after,
        ),
        ("branch_profile", branch.id, before_branch, branch_after),
    ] {
        sqlx::query(
            "INSERT INTO audit_log (id, actor_user_id, action, entity_type, entity_id, before_data, after_data)
             VALUES ($1,$2,'business.settings.saved',$3,$4,$5,$6)",
        )
        .bind(Uuid::new_v4())
        .bind(actor)
        .bind(entity_type)
        .bind(entity_id)
        .bind(before_data)
        .bind(after_data)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "business settings audit insert failed");
            ApiError::internal()
        })?;
    }

    tx.commit().await.map_err(|error| {
        tracing::error!(error = %error, "business settings transaction commit failed");
        ApiError::internal()
    })?;

    Ok(Json(BusinessSetupResponse {
        configured: true,
        business: Some(business),
        branch: Some(branch),
    }))
}
