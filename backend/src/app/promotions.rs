use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, put},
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
    fn invalid() -> (StatusCode, Json<Self>) {
        Self::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_promotion",
            "Review promotion details and date range",
        )
    }
}

#[derive(Debug, Serialize, FromRow)]
struct Promotion {
    id: Uuid,
    promotion_type: String,
    title: String,
    description: Option<String>,
    image_url: Option<String>,
    product_id: Option<Uuid>,
    buy_quantity: Option<String>,
    get_quantity: Option<String>,
    discount_value: Option<String>,
    minimum_subtotal: String,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    priority: i32,
    is_active: bool,
}

#[derive(Debug, Deserialize)]
struct PromotionInput {
    promotion_type: String,
    title: String,
    description: Option<String>,
    image_url: Option<String>,
    product_id: Option<Uuid>,
    buy_quantity: Option<String>,
    get_quantity: Option<String>,
    discount_value: Option<String>,
    minimum_subtotal: Option<String>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    priority: Option<i32>,
    is_active: Option<bool>,
}

fn clean(value: &mut String, max: usize) -> bool {
    *value = value.trim().to_owned();
    !value.is_empty() && value.chars().count() <= max
}
fn valid_amount(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value.starts_with('-') || value.contains(['e', 'E', '+']) {
        return false;
    }
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    !whole.is_empty()
        && whole.len() <= 14
        && whole.chars().all(|c| c.is_ascii_digit())
        && fraction
            .map(|f| !f.is_empty() && f.len() <= 2 && f.chars().all(|c| c.is_ascii_digit()))
            .unwrap_or(true)
        && parts.next().is_none()
}
fn validate(input: &mut PromotionInput) -> Result<(), (StatusCode, Json<ApiError>)> {
    input.promotion_type = input.promotion_type.trim().to_ascii_lowercase();
    if !["display", "percent", "fixed", "bogo"].contains(&input.promotion_type.as_str())
        || !clean(&mut input.title, 160)
        || input.ends_at <= input.starts_at
        || input
            .description
            .as_ref()
            .is_some_and(|v| v.chars().count() > 2000)
        || input.image_url.as_ref().is_some_and(|v| {
            let v = v.trim();
            !v.is_empty() && !(v.starts_with("https://") || v.starts_with("http://"))
        })
    {
        return Err(ApiError::invalid());
    }
    input.description = input
        .description
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    input.image_url = input
        .image_url
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if input.image_url.as_ref().is_some_and(|value| {
        value.chars().count() > 2048
            || !(value.starts_with("https://") || value.starts_with("http://"))
    }) {
        return Err(ApiError::invalid());
    }
    if input.promotion_type == "display" {
        input.discount_value = None;
        input.product_id = None;
        input.buy_quantity = None;
        input.get_quantity = None;
        input.minimum_subtotal = Some("0".into());
    } else if input.promotion_type == "bogo" {
        let valid_quantity = |value: Option<&String>| {
            value.is_some_and(|v| {
                !v.is_empty()
                    && v.len() <= 5
                    && v.chars().all(|c| c.is_ascii_digit())
                    && v.parse::<u32>().is_ok_and(|n| n > 0 && n <= 10000)
            })
        };
        if input.product_id.is_none()
            || !valid_quantity(input.buy_quantity.as_ref())
            || !valid_quantity(input.get_quantity.as_ref())
        {
            return Err(ApiError::invalid());
        }
        input.discount_value = None;
        input.minimum_subtotal = Some("0".into());
    } else {
        input.buy_quantity = None;
        input.get_quantity = None;
        let Some(value) = input.discount_value.as_ref() else {
            return Err(ApiError::invalid());
        };
        if !valid_amount(value) {
            return Err(ApiError::invalid());
        }
        let min = input.minimum_subtotal.as_deref().unwrap_or("0");
        if !valid_amount(min) {
            return Err(ApiError::invalid());
        }
    }
    if !(-10000..=10000).contains(&input.priority.unwrap_or(0)) {
        return Err(ApiError::invalid());
    }
    Ok(())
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
                ApiError::response(status, "unauthorized", "A valid session is required")
            }
        })?;
    super::authz::require_permission(&state.pool, actor, permission)
        .await
        .map_err(|_| {
            ApiError::response(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Manager permission is required",
            )
        })?;
    Ok(actor)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", put(update))
        .route("/display", get(active_display))
        .route("/discounts", get(active_discounts))
}

async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Promotion>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "promotions.read").await?;
    let rows = sqlx::query_as::<_, Promotion>(
        "SELECT id,promotion_type,title,description,image_url,product_id,buy_quantity::text,get_quantity::text,discount_value::text,minimum_subtotal::text,starts_at,ends_at,priority,is_active FROM promotion ORDER BY priority DESC,created_at DESC"
    ).fetch_all(&state.pool).await.map_err(|e| { tracing::error!(error=%e,"promotion list failed"); ApiError::internal() })?;
    Ok(Json(rows))
}

async fn active_display(
    State(state): State<AppState>,
) -> Result<Json<Vec<Promotion>>, (StatusCode, Json<ApiError>)> {
    let rows = sqlx::query_as::<_, Promotion>(
        "SELECT id,promotion_type,title,description,image_url,product_id,buy_quantity::text,get_quantity::text,discount_value::text,minimum_subtotal::text,starts_at,ends_at,priority,is_active FROM promotion WHERE promotion_type='display' AND is_active=TRUE AND starts_at<=NOW() AND ends_at>NOW() ORDER BY priority DESC,created_at DESC LIMIT 8"
    ).fetch_all(&state.pool).await.map_err(|e| { tracing::error!(error=%e,"active display promotion lookup failed"); ApiError::internal() })?;
    Ok(Json(rows))
}

async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<PromotionInput>,
) -> Result<(StatusCode, Json<Promotion>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "promotions.create").await?;
    validate(&mut input)?;
    let row = sqlx::query_as::<_, Promotion>(
        "INSERT INTO promotion(id,promotion_type,title,description,image_url,product_id,buy_quantity,get_quantity,discount_value,minimum_subtotal,starts_at,ends_at,priority,is_active,created_by) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8::numeric,$9::numeric,$10::numeric,$11,$12,$13,$14,$15) RETURNING id,promotion_type,title,description,image_url,product_id,buy_quantity::text,get_quantity::text,discount_value::text,minimum_subtotal::text,starts_at,ends_at,priority,is_active"
    ).bind(Uuid::new_v4()).bind(&input.promotion_type).bind(&input.title).bind(&input.description).bind(&input.image_url)
        .bind(input.product_id).bind(&input.buy_quantity).bind(&input.get_quantity).bind(&input.discount_value).bind(input.minimum_subtotal.as_deref().unwrap_or("0")).bind(input.starts_at).bind(input.ends_at)
        .bind(input.priority.unwrap_or(0)).bind(input.is_active.unwrap_or(true)).bind(actor)
        .fetch_one(&state.pool).await.map_err(|e| { tracing::error!(error=%e,"promotion create failed"); ApiError::internal() })?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(mut input): Json<PromotionInput>,
) -> Result<Json<Promotion>, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "promotions.create").await?;
    validate(&mut input)?;
    let row = sqlx::query_as::<_, Promotion>(
        "UPDATE promotion SET promotion_type=$2,title=$3,description=$4,image_url=$5,product_id=$6,buy_quantity=$7::numeric,get_quantity=$8::numeric,discount_value=$9::numeric,minimum_subtotal=$10::numeric,starts_at=$11,ends_at=$12,priority=$13,is_active=$14,updated_at=NOW() WHERE id=$1 RETURNING id,promotion_type,title,description,image_url,product_id,buy_quantity::text,get_quantity::text,discount_value::text,minimum_subtotal::text,starts_at,ends_at,priority,is_active"
    ).bind(id).bind(&input.promotion_type).bind(&input.title).bind(&input.description).bind(&input.image_url)
        .bind(input.product_id).bind(&input.buy_quantity).bind(&input.get_quantity).bind(&input.discount_value).bind(input.minimum_subtotal.as_deref().unwrap_or("0")).bind(input.starts_at).bind(input.ends_at)
        .bind(input.priority.unwrap_or(0)).bind(input.is_active.unwrap_or(true))
        .fetch_optional(&state.pool).await.map_err(|e| { tracing::error!(error=%e,"promotion update failed"); ApiError::internal() })?
        .ok_or_else(|| ApiError::response(StatusCode::NOT_FOUND,"promotion_not_found","Promotion was not found"))?;
    sqlx::query("INSERT INTO audit_log(id,actor_user_id,action,entity_type,entity_id,after_data,occurred_at) VALUES($1,$2,'promotion.updated','promotion',$3,jsonb_build_object('title',$4,'type',$5,'active',$6),NOW())")
        .bind(Uuid::new_v4()).bind(actor).bind(id).bind(&row.title).bind(&row.promotion_type).bind(row.is_active)
        .execute(&state.pool).await.map_err(|e| { tracing::error!(error=%e,"promotion audit failed"); ApiError::internal() })?;
    Ok(Json(row))
}

async fn active_discounts(
    State(state): State<AppState>,
) -> Result<Json<Vec<Promotion>>, (StatusCode, Json<ApiError>)> {
    let rows = sqlx::query_as::<_, Promotion>(
        "SELECT id,promotion_type,title,description,image_url,product_id,buy_quantity::text,get_quantity::text,discount_value::text,minimum_subtotal::text,starts_at,ends_at,priority,is_active FROM promotion WHERE promotion_type IN ('percent','fixed','bogo') AND is_active=TRUE AND starts_at<=NOW() AND ends_at>NOW() ORDER BY priority DESC,created_at DESC LIMIT 20"
    ).fetch_all(&state.pool).await.map_err(|e| { tracing::error!(error=%e,"active discount promotion lookup failed"); ApiError::internal() })?;
    Ok(Json(rows))
}
