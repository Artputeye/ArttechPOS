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
    fn invalid() -> (StatusCode, Json<Self>) {
        Self::response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_inventory_data",
            "Review the quantities, units, costs, and document details",
        )
    }
}

#[derive(Debug, FromRow)]
struct Mapping {
    product_id: Uuid,
    track_stock: bool,
    product_unit_id: Uuid,
    unit_code: String,
    unit_name: String,
    unit_precision: i16,
    conversion_factor: String,
    base_unit_code: String,
    base_unit_name: String,
    base_precision: i16,
}

#[derive(Debug, Deserialize)]
struct ReceiptLineInput {
    product_unit_id: Uuid,
    quantity: String,
    unit_cost: Option<String>,
}
#[derive(Debug, Deserialize)]
struct ReceiptInput {
    supplier_reference: Option<String>,
    notes: Option<String>,
    occurred_at: Option<DateTime<Utc>>,
    lines: Vec<ReceiptLineInput>,
}
#[derive(Debug, Deserialize)]
struct AdjustmentLineInput {
    product_unit_id: Uuid,
    direction: String,
    quantity: String,
    note: Option<String>,
}
#[derive(Debug, Deserialize)]
struct AdjustmentInput {
    reason: String,
    occurred_at: Option<DateTime<Utc>>,
    lines: Vec<AdjustmentLineInput>,
}

#[derive(Debug, Serialize, FromRow)]
struct Balance {
    product_id: Uuid,
    sku: String,
    product_name: String,
    base_unit_code: String,
    base_unit_name: String,
    quantity_on_hand: String,
}
#[derive(Debug, Serialize, FromRow)]
struct Movement {
    id: Uuid,
    product_id: Uuid,
    sku: String,
    product_name: String,
    movement_type: String,
    quantity_delta: String,
    entered_quantity: Option<String>,
    entered_unit_code: Option<String>,
    entered_unit_name: Option<String>,
    conversion_factor: Option<String>,
    base_unit_code: Option<String>,
    base_unit_name: Option<String>,
    unit_cost: Option<String>,
    source_type: String,
    source_id: Uuid,
    occurred_at: DateTime<Utc>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/balances", get(list_balances))
        .route("/movements", get(list_movements))
        .route("/receipts", post(post_receipt))
        .route("/adjustments", post(post_adjustment))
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
                "You are not allowed to manage inventory",
            )
        })?;
    Ok(actor)
}

fn valid_decimal(value: &str, max_scale: usize, positive: bool) -> bool {
    let value = value.trim();
    if value.is_empty() || value.starts_with('-') || value.contains(['e', 'E', '+']) {
        return false;
    }
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or_default();
    if whole.len() > 14 {
        return false;
    }
    let fraction = parts.next();
    if parts.next().is_some() || whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if let Some(fraction) = fraction
        && (fraction.is_empty()
            || fraction.len() > max_scale
            || !fraction.chars().all(|c| c.is_ascii_digit()))
    {
        return false;
    }
    let nonzero = value.chars().any(|c| c.is_ascii_digit() && c != '0');
    if positive { nonzero } else { true }
}

fn clean_optional(value: &mut Option<String>, max: usize) -> bool {
    if let Some(raw) = value {
        let value = raw.trim().to_owned();
        if value.is_empty() {
            *raw = String::new();
            return true;
        }
        if value.chars().count() > max {
            return false;
        }
        *raw = value;
    }
    true
}

async fn load_mapping(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
) -> Result<Mapping, (StatusCode, Json<ApiError>)> {
    sqlx::query_as::<_, Mapping>(
        "SELECT p.id AS product_id,p.track_stock,pu.id AS product_unit_id,u.code AS unit_code,u.name AS unit_name,u.decimal_places AS unit_precision,pu.can_purchase,pu.conversion_factor::text AS conversion_factor,bu.code AS base_unit_code,bu.name AS base_unit_name,bu.decimal_places AS base_precision FROM product_unit pu JOIN product p ON p.id=pu.product_id JOIN unit u ON u.id=pu.unit_id JOIN unit bu ON bu.id=p.base_unit_id WHERE pu.id=$1 AND pu.is_active=TRUE AND p.is_active=TRUE FOR SHARE OF pu,p,u,bu"
    ).bind(id).fetch_optional(&mut **tx).await.map_err(|error| {
        tracing::error!(error=%error,"inventory unit lookup failed"); ApiError::internal()
    })?.ok_or_else(ApiError::invalid)
}

async fn ensure_base_precision(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    quantity: &str,
    factor: &str,
    precision: i16,
) -> Result<String, (StatusCode, Json<ApiError>)> {
    let (base, exact): (String, bool) = sqlx::query_as(
        "SELECT ($1::numeric * $2::numeric)::text, ($1::numeric * $2::numeric) = round($1::numeric * $2::numeric, $3)"
    ).bind(quantity).bind(factor).bind(precision).fetch_one(&mut **tx).await.map_err(|error| {
        tracing::error!(error=%error,"inventory conversion failed"); ApiError::invalid()
    })?;
    if !exact {
        return Err(ApiError::invalid());
    }
    Ok(base)
}

async fn apply_balance(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    product_id: Uuid,
    delta: &str,
    allow_negative: bool,
) -> Result<(), (StatusCode, Json<ApiError>)> {
    let current: Option<String> = sqlx::query_scalar(
        "SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1 FOR UPDATE",
    )
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error,"stock balance lock failed");
        ApiError::internal()
    })?;
    let current = current.unwrap_or_else(|| "0".to_owned());
    let next_is_negative: bool = sqlx::query_scalar("SELECT ($1::numeric + $2::numeric) < 0")
        .bind(&current)
        .bind(delta)
        .fetch_one(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error,"stock balance calculation failed");
            ApiError::internal()
        })?;
    if next_is_negative && !allow_negative {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "insufficient_stock",
            "This adjustment would make stock negative",
        ));
    }
    sqlx::query("INSERT INTO stock_balance (product_id,quantity_on_hand) VALUES ($1,$2::numeric) ON CONFLICT (product_id) DO UPDATE SET quantity_on_hand=stock_balance.quantity_on_hand + EXCLUDED.quantity_on_hand,updated_at=NOW()")
        .bind(product_id).bind(delta).execute(&mut **tx).await.map_err(|error| {
            tracing::error!(error=%error,"stock balance update failed"); ApiError::internal()
        })?;
    Ok(())
}

async fn list_balances(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Balance>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "inventory.read").await?;
    let rows = sqlx::query_as::<_, Balance>(
        "SELECT p.id AS product_id,p.sku,p.name AS product_name,u.code AS base_unit_code,u.name AS base_unit_name,COALESCE(sb.quantity_on_hand,0)::text AS quantity_on_hand FROM product p JOIN unit u ON u.id=p.base_unit_id LEFT JOIN stock_balance sb ON sb.product_id=p.id WHERE p.track_stock=TRUE ORDER BY p.name,p.sku"
    ).fetch_all(&state.pool).await.map_err(|error| {
        tracing::error!(error=%error,"stock balance list failed"); ApiError::internal()
    })?;
    Ok(Json(rows))
}

async fn list_movements(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Movement>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "inventory.read").await?;
    let rows = sqlx::query_as::<_, Movement>(
        "SELECT sm.id,sm.product_id,p.sku,p.name AS product_name,sm.movement_type,sm.quantity_delta::text AS quantity_delta,sm.entered_quantity::text AS entered_quantity,sm.entered_unit_code,sm.entered_unit_name,sm.conversion_factor::text AS conversion_factor,sm.base_unit_code,sm.base_unit_name,sm.unit_cost::text AS unit_cost,sm.source_type,sm.source_id,sm.occurred_at FROM stock_movement sm JOIN product p ON p.id=sm.product_id ORDER BY sm.occurred_at DESC,sm.created_at DESC LIMIT 100"
    ).fetch_all(&state.pool).await.map_err(|error| {
        tracing::error!(error=%error,"stock movement list failed"); ApiError::internal()
    })?;
    Ok(Json(rows))
}

async fn post_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<ReceiptInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "inventory.manage").await?;
    if input.lines.is_empty()
        || input.lines.len() > 100
        || !clean_optional(&mut input.supplier_reference, 120)
        || !clean_optional(&mut input.notes, 2000)
    {
        return Err(ApiError::invalid());
    }
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error,"receipt transaction failed");
        ApiError::internal()
    })?;
    let line_count = input.lines.len();
    let mut lines = Vec::with_capacity(line_count);
    let mut seen = std::collections::HashSet::new();
    for line in input.lines {
        if !seen.insert(line.product_unit_id)
            || !valid_decimal(&line.quantity, 4, true)
            || line
                .unit_cost
                .as_ref()
                .is_some_and(|cost| !valid_decimal(cost, 4, false))
        {
            return Err(ApiError::invalid());
        }
        let mapping = load_mapping(&mut tx, line.product_unit_id).await?;
        if !mapping.track_stock
            || !valid_decimal(&line.quantity, mapping.unit_precision as usize, true)
        {
            return Err(ApiError::invalid());
        }
        let base_quantity = ensure_base_precision(
            &mut tx,
            &line.quantity,
            &mapping.conversion_factor,
            mapping.base_precision,
        )
        .await?;
        lines.push((mapping, line, base_quantity));
    }
    lines.sort_by_key(|(mapping, _, _)| mapping.product_id);
    if lines
        .windows(2)
        .any(|pair| pair[0].0.product_id == pair[1].0.product_id)
    {
        return Err(ApiError::invalid());
    }

    let receipt_id = Uuid::new_v4();
    let receipt_no = format!(
        "RCV-{}-{}",
        Utc::now().format("%Y%m%d"),
        receipt_id.simple().to_string()[..8].to_ascii_uppercase()
    );
    let occurred_at = input.occurred_at.unwrap_or_else(Utc::now);
    sqlx::query("INSERT INTO stock_receipt (id,receipt_no,status,supplier_reference,notes,occurred_at,created_by) VALUES ($1,$2,'posted',$3,$4,$5,$6)")
        .bind(receipt_id).bind(&receipt_no).bind(input.supplier_reference).bind(input.notes).bind(occurred_at).bind(actor)
        .execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error=%error,"receipt header insert failed"); ApiError::internal()
        })?;

    for (mapping, line, base_quantity) in lines {
        apply_balance(&mut tx, mapping.product_id, &base_quantity, false).await?;
        let item_id = Uuid::new_v4();
        sqlx::query("INSERT INTO stock_receipt_item (id,receipt_id,product_id,product_unit_id,entered_quantity,entered_unit_code,entered_unit_name,conversion_factor,base_quantity,base_unit_code,base_unit_name,entered_unit_cost) VALUES ($1,$2,$3,$4,$5::numeric,$6,$7,$8::numeric,$9::numeric,$10,$11,$12::numeric)")
            .bind(item_id).bind(receipt_id).bind(mapping.product_id).bind(mapping.product_unit_id).bind(&line.quantity).bind(&mapping.unit_code).bind(&mapping.unit_name).bind(&mapping.conversion_factor).bind(&base_quantity).bind(&mapping.base_unit_code).bind(&mapping.base_unit_name).bind(line.unit_cost.as_deref())
            .execute(&mut *tx).await.map_err(|error| {
                tracing::error!(error=%error,"receipt item insert failed"); ApiError::internal()
            })?;
        let unit_cost_base = if let Some(cost) = line.unit_cost.as_deref() {
            Some(
                sqlx::query_scalar::<_, String>("SELECT round($1::numeric / $2::numeric, 4)::text")
                    .bind(cost)
                    .bind(&mapping.conversion_factor)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(|error| {
                        tracing::error!(error=%error,"receipt cost conversion failed");
                        ApiError::internal()
                    })?,
            )
        } else {
            None
        };
        sqlx::query("INSERT INTO stock_movement (id,product_id,movement_type,quantity_delta,unit_cost,source_type,source_id,occurred_at,created_by,product_unit_id,entered_quantity,entered_unit_code,entered_unit_name,conversion_factor,base_unit_code,base_unit_name) VALUES ($1,$2,'receipt',$3::numeric,$4::numeric,'stock_receipt',$5,$6,$7,$8,$9::numeric,$10,$11,$12::numeric,$13,$14)")
            .bind(Uuid::new_v4()).bind(mapping.product_id).bind(&base_quantity).bind(unit_cost_base).bind(receipt_id).bind(occurred_at).bind(actor).bind(mapping.product_unit_id).bind(&line.quantity).bind(&mapping.unit_code).bind(&mapping.unit_name).bind(&mapping.conversion_factor).bind(&mapping.base_unit_code).bind(&mapping.base_unit_name)
            .execute(&mut *tx).await.map_err(|error| {
                tracing::error!(error=%error,"receipt movement insert failed"); ApiError::internal()
            })?;
    }
    sqlx::query("INSERT INTO audit_log (id,actor_user_id,action,entity_type,entity_id,after_data) VALUES ($1,$2,'stock.receipt.posted','stock_receipt',$3,$4)")
        .bind(Uuid::new_v4()).bind(actor).bind(receipt_id).bind(serde_json::json!({"receipt_no":receipt_no,"line_count":line_count}))
        .execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error=%error,"receipt audit insert failed"); ApiError::internal()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error,"receipt commit failed");
        ApiError::internal()
    })?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({"id":receipt_id,"receipt_no":receipt_no,"status":"posted"})),
    ))
}

async fn post_adjustment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<AdjustmentInput>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "inventory.manage").await?;
    input.reason = input.reason.trim().to_owned();
    if input.reason.chars().count() < 5
        || input.reason.chars().count() > 500
        || input.lines.is_empty()
        || input.lines.len() > 100
    {
        return Err(ApiError::invalid());
    }
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error,"adjustment transaction failed");
        ApiError::internal()
    })?;
    let line_count = input.lines.len();
    let mut lines = Vec::with_capacity(line_count);
    let mut seen = std::collections::HashSet::new();
    for line in input.lines {
        if !seen.insert(line.product_unit_id)
            || !matches!(line.direction.as_str(), "increase" | "decrease")
            || !valid_decimal(&line.quantity, 4, true)
            || line
                .note
                .as_ref()
                .is_some_and(|note| note.chars().count() > 500)
        {
            return Err(ApiError::invalid());
        }
        let mapping = load_mapping(&mut tx, line.product_unit_id).await?;
        if !mapping.track_stock
            || !valid_decimal(&line.quantity, mapping.unit_precision as usize, true)
        {
            return Err(ApiError::invalid());
        }
        let base_quantity = ensure_base_precision(
            &mut tx,
            &line.quantity,
            &mapping.conversion_factor,
            mapping.base_precision,
        )
        .await?;
        lines.push((mapping, line, base_quantity));
    }
    lines.sort_by_key(|(mapping, _, _)| mapping.product_id);
    if lines
        .windows(2)
        .any(|pair| pair[0].0.product_id == pair[1].0.product_id)
    {
        return Err(ApiError::invalid());
    }

    let adjustment_id = Uuid::new_v4();
    let adjustment_no = format!(
        "ADJ-{}-{}",
        Utc::now().format("%Y%m%d"),
        adjustment_id.simple().to_string()[..8].to_ascii_uppercase()
    );
    let occurred_at = input.occurred_at.unwrap_or_else(Utc::now);
    sqlx::query("INSERT INTO stock_adjustment (id,adjustment_no,status,reason,occurred_at,created_by,posted_at) VALUES ($1,$2,'posted',$3,$4,$5,NOW())")
        .bind(adjustment_id).bind(&adjustment_no).bind(&input.reason).bind(occurred_at).bind(actor)
        .execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error=%error,"adjustment header insert failed"); ApiError::internal()
        })?;
    let mut needs_negative_override = false;
    for (mapping, line, base_quantity) in &lines {
        let delta = if line.direction == "decrease" {
            format!("-{base_quantity}")
        } else {
            base_quantity.clone()
        };
        let current: Option<String> = sqlx::query_scalar(
            "SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1 FOR UPDATE",
        )
        .bind(mapping.product_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error,"adjustment balance lock failed");
            ApiError::internal()
        })?;
        let next_negative: bool = sqlx::query_scalar("SELECT ($1::numeric + $2::numeric) < 0")
            .bind(current.as_deref().unwrap_or("0"))
            .bind(&delta)
            .fetch_one(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"adjustment balance calculation failed");
                ApiError::internal()
            })?;
        needs_negative_override |= next_negative;
    }
    if needs_negative_override {
        super::authz::require_permission(&state.pool, actor, "inventory.negative_stock.override")
            .await
            .map_err(|_| {
                ApiError::response(
                    StatusCode::FORBIDDEN,
                    "negative_stock_override_required",
                    "Negative stock adjustments require Manager authorization",
                )
            })?;
    }
    for (mapping, line, base_quantity) in lines {
        let delta = if line.direction == "decrease" {
            format!("-{base_quantity}")
        } else {
            base_quantity.clone()
        };
        apply_balance(&mut tx, mapping.product_id, &delta, needs_negative_override).await?;
        let item_id = Uuid::new_v4();
        sqlx::query("INSERT INTO stock_adjustment_item (id,adjustment_id,product_id,quantity_delta,note,product_unit_id,entered_quantity,entered_unit_code,entered_unit_name,conversion_factor,base_unit_code,base_unit_name) VALUES ($1,$2,$3,$4::numeric,$5,$6,$7::numeric,$8,$9,$10::numeric,$11,$12)")
            .bind(item_id).bind(adjustment_id).bind(mapping.product_id).bind(&delta).bind(&line.note).bind(mapping.product_unit_id).bind(&line.quantity).bind(&mapping.unit_code).bind(&mapping.unit_name).bind(&mapping.conversion_factor).bind(&mapping.base_unit_code).bind(&mapping.base_unit_name)
            .execute(&mut *tx).await.map_err(|error| {
                tracing::error!(error=%error,"adjustment item insert failed"); ApiError::internal()
            })?;
        sqlx::query("INSERT INTO stock_movement (id,product_id,movement_type,quantity_delta,source_type,source_id,occurred_at,created_by,product_unit_id,entered_quantity,entered_unit_code,entered_unit_name,conversion_factor,base_unit_code,base_unit_name) VALUES ($1,$2,'adjustment',$3::numeric,'stock_adjustment',$4,$5,$6,$7,$8::numeric,$9,$10,$11::numeric,$12,$13)")
            .bind(Uuid::new_v4()).bind(mapping.product_id).bind(&delta).bind(adjustment_id).bind(occurred_at).bind(actor).bind(mapping.product_unit_id).bind(&line.quantity).bind(&mapping.unit_code).bind(&mapping.unit_name).bind(&mapping.conversion_factor).bind(&mapping.base_unit_code).bind(&mapping.base_unit_name)
            .execute(&mut *tx).await.map_err(|error| {
                tracing::error!(error=%error,"adjustment movement insert failed"); ApiError::internal()
            })?;
    }
    sqlx::query("INSERT INTO audit_log (id,actor_user_id,action,entity_type,entity_id,after_data) VALUES ($1,$2,'stock.adjustment.posted','stock_adjustment',$3,$4)")
        .bind(Uuid::new_v4()).bind(actor).bind(adjustment_id).bind(serde_json::json!({"adjustment_no":adjustment_no,"reason":input.reason,"line_count":line_count}))
        .execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error=%error,"adjustment audit insert failed"); ApiError::internal()
        })?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error,"adjustment commit failed");
        ApiError::internal()
    })?;
    Ok((
        StatusCode::CREATED,
        Json(
            serde_json::json!({"id":adjustment_id,"adjustment_no":adjustment_no,"status":"posted"}),
        ),
    ))
}
