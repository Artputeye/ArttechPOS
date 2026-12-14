use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::collections::HashSet;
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
            "invalid_adjustment",
            "Review the reason, returned quantities and refund method",
        )
    }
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
                "You are not allowed to access this sales operation",
            )
        })?;
    Ok(actor)
}

#[derive(Debug, Serialize, FromRow)]
struct SaleSummary {
    id: Uuid,
    sale_no: String,
    status: String,
    currency: String,
    subtotal: String,
    discount_total: String,
    tax_total: String,
    grand_total: String,
    tax_status: String,
    occurred_at: DateTime<Utc>,
}
#[derive(Debug, Serialize, FromRow)]
struct ReceiptIdentity {
    business_legal_name: Option<String>,
    business_trade_name: Option<String>,
    business_tax_id: Option<String>,
    business_address: Option<String>,
    branch_code: Option<String>,
    branch_name: Option<String>,
    branch_address: Option<String>,
    cashier_display_name: Option<String>,
}
#[derive(Debug, Serialize, FromRow)]
struct SaleLine {
    id: Uuid,
    product_name: String,
    sku: String,
    entered_quantity: String,
    entered_unit_code: String,
    entered_unit_name: String,
    unit_price: String,
    line_total: String,
}
#[derive(Debug, Serialize, FromRow)]
struct SalePayment {
    method: String,
    amount: String,
    amount_received: Option<String>,
    change_amount: String,
}
#[derive(Debug, Serialize, FromRow)]
struct AdjustmentSummary {
    adjustment_no: String,
    adjustment_type: String,
    reason: String,
    refund_total: String,
    occurred_at: DateTime<Utc>,
}
#[derive(Debug, Serialize)]
struct SaleDetail {
    sale: SaleSummary,
    identity: ReceiptIdentity,
    lines: Vec<SaleLine>,
    payments: Vec<SalePayment>,
    adjustments: Vec<AdjustmentSummary>,
}
#[derive(Debug, FromRow)]
struct SaleLineForAdjustment {
    id: Uuid,
    product_id: Uuid,
    product_unit_id: Uuid,
    entered_quantity: String,
    entered_unit_code: String,
    entered_unit_name: String,
    conversion_factor: String,
    base_quantity: String,
    base_unit_code: String,
    base_unit_name: String,
    line_total: String,
    entered_unit_precision: i16,
    base_unit_precision: i16,
    track_stock_snapshot: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/{sale_id}", get(get_sale))
        .route("/{sale_id}/void", post(void_sale))
        .route("/{sale_id}/refund", post(refund_sale))
}

async fn load_detail(
    pool: &sqlx::PgPool,
    sale_id: Uuid,
) -> Result<SaleDetail, (StatusCode, Json<ApiError>)> {
    let sale = sqlx::query_as::<_, SaleSummary>(
        "SELECT s.id,s.sale_no,
         CASE WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='void') THEN 'void'
         WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='refund')
          AND COALESCE((SELECT SUM(ai.returned_quantity) FROM pos_sale_adjustment_item ai JOIN pos_sale_adjustment a ON a.id=ai.adjustment_id WHERE a.sale_id=s.id),0)
              >= COALESCE((SELECT SUM(si.entered_quantity) FROM pos_sale_item si WHERE si.sale_id=s.id),0) THEN 'refunded'
         WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id) THEN 'partially_refunded'
         ELSE s.status END AS status,
         s.currency,s.subtotal::text,s.discount_total::text,s.tax_total::text,s.grand_total::text,s.tax_status,s.occurred_at
         FROM pos_sale s WHERE s.id=$1"
    ).bind(sale_id).fetch_one(pool).await.map_err(|error| {
        tracing::error!(error=%error, sale_id=%sale_id, "POS receipt sale lookup failed");
        ApiError::response(StatusCode::NOT_FOUND, "sale_not_found", "Sale was not found")
    })?;
    let identity = sqlx::query_as::<_, ReceiptIdentity>(
        "SELECT business_legal_name,business_trade_name,business_tax_id,business_address,
         branch_code,branch_name,branch_address,cashier_display_name FROM pos_sale WHERE id=$1",
    )
    .bind(sale_id)
    .fetch_one(pool)
    .await
    .map_err(|_| ApiError::internal())?;
    let lines = sqlx::query_as::<_, SaleLine>(
        "SELECT id,product_name,sku,entered_quantity::text,entered_unit_code,entered_unit_name,
         unit_price::text,line_total::text FROM pos_sale_item WHERE sale_id=$1 ORDER BY created_at,id"
    ).bind(sale_id).fetch_all(pool).await.map_err(|_| ApiError::internal())?;
    let payments = sqlx::query_as::<_, SalePayment>(
        "SELECT method,amount::text,amount_received::text,change_amount::text FROM pos_sale_payment WHERE sale_id=$1 ORDER BY created_at,id"
    ).bind(sale_id).fetch_all(pool).await.map_err(|_| ApiError::internal())?;
    let adjustments = sqlx::query_as::<_, AdjustmentSummary>(
        "SELECT adjustment_no,adjustment_type,reason,refund_total::text,occurred_at
         FROM pos_sale_adjustment WHERE sale_id=$1 ORDER BY occurred_at,id",
    )
    .bind(sale_id)
    .fetch_all(pool)
    .await
    .map_err(|_| ApiError::internal())?;
    Ok(SaleDetail {
        sale,
        identity,
        lines,
        payments,
        adjustments,
    })
}

async fn get_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(sale_id): Path<Uuid>,
) -> Result<Json<SaleDetail>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "sales.read").await?;
    Ok(Json(load_detail(&state.pool, sale_id).await?))
}

#[derive(Debug, Deserialize)]
struct VoidInput {
    idempotency_key: Uuid,
    reason: String,
    refund_method: String,
}
#[derive(Debug, Deserialize)]
struct ReturnLineInput {
    sale_item_id: Uuid,
    quantity: String,
}
#[derive(Debug, Deserialize)]
struct RefundInput {
    idempotency_key: Uuid,
    reason: String,
    refund_method: String,
    lines: Vec<ReturnLineInput>,
}

fn valid_reason(value: &str) -> bool {
    let n = value.trim().chars().count();
    (10..=500).contains(&n)
}
fn valid_refund_method(method: &str) -> bool {
    matches!(
        method,
        "cash" | "bank_transfer" | "promptpay_qr" | "credit_debit_card" | "e_wallet"
    )
}
async fn create_adjustment_header(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    sale_id: Uuid,
    actor: Uuid,
    key: Uuid,
    kind: &str,
    reason: &str,
    total: &str,
) -> Result<(Uuid, String), (StatusCode, Json<ApiError>)> {
    let id = Uuid::new_v4();
    let number: String = sqlx::query_scalar(
        "SELECT CASE WHEN $1='void' THEN 'V-' ELSE 'R-' END || to_char(CURRENT_DATE,'YYYYMMDD') || '-' || lpad(nextval('pos_sale_adjustment_number_seq')::text,8,'0')"
    ).bind(kind).fetch_one(&mut **tx).await.map_err(|error| {
        tracing::error!(error=%error, "POS adjustment number allocation failed"); ApiError::internal()
    })?;
    sqlx::query(
        "INSERT INTO pos_sale_adjustment(id,adjustment_no,idempotency_key,sale_id,adjustment_type,reason,refund_total,created_by)
         VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8)"
    ).bind(id).bind(&number).bind(key).bind(sale_id).bind(kind).bind(reason.trim()).bind(total).bind(actor)
      .execute(&mut **tx).await.map_err(|error| {
        tracing::error!(error=%error, "POS adjustment header insert failed"); ApiError::internal()
      })?;
    Ok((id, number))
}

async fn insert_return_line(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    adjustment_id: Uuid,
    line: &SaleLineForAdjustment,
    quantity: &str,
    base_quantity: &str,
    refund_amount: &str,
    actor: Uuid,
) -> Result<(), (StatusCode, Json<ApiError>)> {
    sqlx::query(
        "INSERT INTO pos_sale_adjustment_item(id,adjustment_id,sale_item_id,product_id,product_unit_id,returned_quantity,
         entered_unit_code,entered_unit_name,conversion_factor,base_quantity,base_unit_code,base_unit_name,refund_amount,track_stock_snapshot)
         VALUES($1,$2,$3,$4,$5,$6::numeric,$7,$8,$9::numeric,$10::numeric,$11,$12,$13::numeric,$14)"
    ).bind(Uuid::new_v4()).bind(adjustment_id).bind(line.id).bind(line.product_id).bind(line.product_unit_id)
      .bind(quantity).bind(&line.entered_unit_code).bind(&line.entered_unit_name).bind(&line.conversion_factor)
      .bind(base_quantity).bind(&line.base_unit_code).bind(&line.base_unit_name).bind(refund_amount).bind(line.track_stock_snapshot)
      .execute(&mut **tx).await.map_err(|error| {
        tracing::error!(error=%error, "POS adjustment item insert failed"); ApiError::internal()
      })?;
    if line.track_stock_snapshot {
        sqlx::query("INSERT INTO stock_balance(product_id,quantity_on_hand) VALUES($1,0) ON CONFLICT(product_id) DO NOTHING")
            .bind(line.product_id).execute(&mut **tx).await.map_err(|_| ApiError::internal())?;
        sqlx::query("UPDATE stock_balance SET quantity_on_hand=quantity_on_hand+$2::numeric,updated_at=NOW() WHERE product_id=$1")
            .bind(line.product_id).bind(base_quantity).execute(&mut **tx).await.map_err(|_| ApiError::internal())?;
        sqlx::query(
            "INSERT INTO stock_movement(id,product_id,movement_type,quantity_delta,source_type,source_id,occurred_at,created_by,
             product_unit_id,entered_quantity,entered_unit_code,entered_unit_name,conversion_factor,base_unit_code,base_unit_name)
             VALUES($1,$2,'reversal',$3::numeric,'pos_sale_adjustment',$4,NOW(),$5,$6,$7::numeric,$8,$9,$10::numeric,$11,$12)"
        ).bind(Uuid::new_v4()).bind(line.product_id).bind(base_quantity).bind(adjustment_id).bind(actor)
          .bind(line.product_unit_id).bind(quantity).bind(&line.entered_unit_code).bind(&line.entered_unit_name)
          .bind(&line.conversion_factor).bind(&line.base_unit_code).bind(&line.base_unit_name)
          .execute(&mut **tx).await.map_err(|error| {
            tracing::error!(error=%error, "POS return stock movement failed"); ApiError::internal()
          })?;
    }
    Ok(())
}

async fn record_refund_payment(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    adjustment_id: Uuid,
    method: &str,
    amount: &str,
) -> Result<(), (StatusCode, Json<ApiError>)> {
    sqlx::query("INSERT INTO pos_sale_refund_payment(id,adjustment_id,method,amount) VALUES($1,$2,$3,$4::numeric)")
        .bind(Uuid::new_v4()).bind(adjustment_id).bind(method).bind(amount)
        .execute(&mut **tx).await.map_err(|error| {
            tracing::error!(error=%error, "POS refund payment insert failed"); ApiError::internal()
        })?;
    Ok(())
}

async fn void_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(sale_id): Path<Uuid>,
    Json(input): Json<VoidInput>,
) -> Result<Json<SaleDetail>, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "sales.refund").await?;
    if !valid_reason(&input.reason) || !valid_refund_method(&input.refund_method) {
        return Err(ApiError::invalid());
    }
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text,0))")
        .bind(input.idempotency_key)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;
    if let Some(existing) = sqlx::query_scalar::<_, Uuid>(
        "SELECT sale_id FROM pos_sale_adjustment WHERE idempotency_key=$1",
    )
    .bind(input.idempotency_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    {
        if existing != sale_id {
            return Err(ApiError::invalid());
        }
        tx.commit().await.map_err(|_| ApiError::internal())?;
        return Ok(Json(load_detail(&state.pool, sale_id).await?));
    }
    let (total, status): (String, String) =
        sqlx::query_as("SELECT grand_total::text,status FROM pos_sale WHERE id=$1 FOR UPDATE")
            .bind(sale_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| ApiError::internal())?
            .ok_or_else(|| {
                ApiError::response(
                    StatusCode::NOT_FOUND,
                    "sale_not_found",
                    "Sale was not found",
                )
            })?;
    let has_adjustment: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pos_sale_adjustment WHERE sale_id=$1)")
            .bind(sale_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| ApiError::internal())?;
    if status != "posted" || has_adjustment {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "sale_not_voidable",
            "Only an unadjusted posted sale can be voided",
        ));
    }
    let (adjustment_id, _number) = create_adjustment_header(
        &mut tx,
        sale_id,
        actor,
        input.idempotency_key,
        "void",
        &input.reason,
        &total,
    )
    .await?;
    let lines = sqlx::query_as::<_, SaleLineForAdjustment>(
        "SELECT id,product_id,product_unit_id,entered_quantity::text,entered_unit_code,entered_unit_name,
         conversion_factor::text,base_quantity::text,base_unit_code,base_unit_name,line_total::text,entered_unit_precision,base_unit_precision,track_stock_snapshot
         FROM pos_sale_item WHERE sale_id=$1 ORDER BY id"
    ).bind(sale_id).fetch_all(&mut *tx).await.map_err(|_| ApiError::internal())?;
    for line in &lines {
        insert_return_line(
            &mut tx,
            adjustment_id,
            line,
            &line.entered_quantity,
            &line.base_quantity,
            &line.line_total,
            actor,
        )
        .await?;
    }
    record_refund_payment(&mut tx, adjustment_id, &input.refund_method, &total).await?;
    sqlx::query("INSERT INTO audit_log(id,actor_user_id,action,entity_type,entity_id,reason,after_data,occurred_at) VALUES($1,$2,'pos.sale.voided','pos_sale_adjustment',$3,$4,jsonb_build_object('sale_id',$5,'refund_total',$6::numeric),NOW())")
        .bind(Uuid::new_v4()).bind(actor).bind(adjustment_id).bind(input.reason.trim()).bind(sale_id).bind(&total)
        .execute(&mut *tx).await.map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(Json(load_detail(&state.pool, sale_id).await?))
}

async fn refund_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(sale_id): Path<Uuid>,
    Json(input): Json<RefundInput>,
) -> Result<Json<SaleDetail>, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "sales.refund").await?;
    if !valid_reason(&input.reason)
        || !valid_refund_method(&input.refund_method)
        || input.lines.is_empty()
        || input.lines.len() > 100
    {
        return Err(ApiError::invalid());
    }
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text,0))")
        .bind(input.idempotency_key)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;
    if let Some(existing) = sqlx::query_scalar::<_, Uuid>(
        "SELECT sale_id FROM pos_sale_adjustment WHERE idempotency_key=$1",
    )
    .bind(input.idempotency_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    {
        if existing != sale_id {
            return Err(ApiError::invalid());
        }
        tx.commit().await.map_err(|_| ApiError::internal())?;
        return Ok(Json(load_detail(&state.pool, sale_id).await?));
    }
    let status: String = sqlx::query_scalar("SELECT status FROM pos_sale WHERE id=$1 FOR UPDATE")
        .bind(sale_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?
        .ok_or_else(|| {
            ApiError::response(
                StatusCode::NOT_FOUND,
                "sale_not_found",
                "Sale was not found",
            )
        })?;
    let has_void:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pos_sale_adjustment WHERE sale_id=$1 AND adjustment_type='void')").bind(sale_id).fetch_one(&mut *tx).await.map_err(|_|ApiError::internal())?;
    if status != "posted" || has_void {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "sale_not_refundable",
            "This sale is not eligible for refund",
        ));
    }
    let mut lines_to_return = Vec::new();
    let mut seen_sale_items = HashSet::new();
    let mut total = "0".to_owned();
    for requested in &input.lines {
        if !seen_sale_items.insert(requested.sale_item_id) {
            return Err(ApiError::invalid());
        }
        if !valid_decimal(&requested.quantity, 4) {
            return Err(ApiError::invalid());
        }
        let line=sqlx::query_as::<_,SaleLineForAdjustment>(
            "SELECT id,product_id,product_unit_id,entered_quantity::text,entered_unit_code,entered_unit_name,
             conversion_factor::text,base_quantity::text,base_unit_code,base_unit_name,line_total::text,entered_unit_precision,base_unit_precision,track_stock_snapshot
             FROM pos_sale_item WHERE id=$1 AND sale_id=$2 FOR SHARE"
        ).bind(requested.sale_item_id).bind(sale_id).fetch_optional(&mut *tx).await.map_err(|_|ApiError::internal())?
         .ok_or_else(ApiError::invalid)?;
        if !valid_decimal(&requested.quantity, line.entered_unit_precision as usize) {
            return Err(ApiError::invalid());
        }
        let (_already,remaining,base,refund,base_exact):(String,bool,String,String,bool)=sqlx::query_as(
            "SELECT COALESCE((SELECT SUM(ai.returned_quantity) FROM pos_sale_adjustment_item ai JOIN pos_sale_adjustment a ON a.id=ai.adjustment_id WHERE ai.sale_item_id=$1),0)::text,
             COALESCE((SELECT SUM(ai.returned_quantity) FROM pos_sale_adjustment_item ai JOIN pos_sale_adjustment a ON a.id=ai.adjustment_id WHERE ai.sale_item_id=$1),0)+$2::numeric <= $3::numeric,
             ($2::numeric*$4::numeric)::text,
             CASE WHEN COALESCE((SELECT SUM(ai.returned_quantity) FROM pos_sale_adjustment_item ai JOIN pos_sale_adjustment a ON a.id=ai.adjustment_id WHERE ai.sale_item_id=$1),0)+$2::numeric >= $3::numeric
               THEN GREATEST($6::numeric-COALESCE((SELECT SUM(ai.refund_amount) FROM pos_sale_adjustment_item ai JOIN pos_sale_adjustment a ON a.id=ai.adjustment_id WHERE ai.sale_item_id=$1),0),0)::text
               ELSE round($2::numeric*$6::numeric/$3::numeric,2)::text END,
             ($2::numeric*$4::numeric)=round($2::numeric*$4::numeric,$5)"
        ).bind(line.id).bind(&requested.quantity).bind(&line.entered_quantity).bind(&line.conversion_factor).bind(line.base_unit_precision).bind(&line.line_total)
         .fetch_one(&mut *tx).await.map_err(|_|ApiError::invalid())?;
        if !remaining || !base_exact {
            return Err(ApiError::response(
                StatusCode::CONFLICT,
                "return_quantity_exceeded",
                "Returned quantity exceeds the quantity originally sold",
            ));
        }
        total = sqlx::query_scalar("SELECT ($1::numeric+$2::numeric)::text")
            .bind(&total)
            .bind(&refund)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| ApiError::internal())?;
        lines_to_return.push((line, requested.quantity.clone(), base, refund));
    }
    let (prior_refunds,grand_total):(String,String)=sqlx::query_as(
        "SELECT COALESCE((SELECT SUM(refund_total) FROM pos_sale_adjustment WHERE sale_id=$1),0)::text,grand_total::text FROM pos_sale WHERE id=$1"
    ).bind(sale_id).fetch_one(&mut *tx).await.map_err(|_|ApiError::internal())?;
    let within_total: bool = sqlx::query_scalar("SELECT $1::numeric+$2::numeric <= $3::numeric")
        .bind(prior_refunds)
        .bind(&total)
        .bind(grand_total)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;
    if !within_total {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "refund_exceeds_sale",
            "Refund total exceeds the remaining sale value",
        ));
    }
    let (adjustment_id, _number) = create_adjustment_header(
        &mut tx,
        sale_id,
        actor,
        input.idempotency_key,
        "refund",
        &input.reason,
        &total,
    )
    .await?;
    for (line, qty, base, refund) in &lines_to_return {
        insert_return_line(&mut tx, adjustment_id, line, qty, base, refund, actor).await?;
    }
    record_refund_payment(&mut tx, adjustment_id, &input.refund_method, &total).await?;
    sqlx::query("INSERT INTO audit_log(id,actor_user_id,action,entity_type,entity_id,reason,after_data,occurred_at) VALUES($1,$2,'pos.sale.refunded','pos_sale_adjustment',$3,$4,jsonb_build_object('sale_id',$5,'refund_total',$6::numeric,'line_count',$7),NOW())")
        .bind(Uuid::new_v4()).bind(actor).bind(adjustment_id).bind(input.reason.trim()).bind(sale_id).bind(&total).bind(lines_to_return.len() as i32)
        .execute(&mut *tx).await.map_err(|_|ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(Json(load_detail(&state.pool, sale_id).await?))
}

fn valid_decimal(value: &str, scale: usize) -> bool {
    let v = value.trim();
    if v.is_empty() || v.starts_with('-') || v.contains(['e', 'E', '+']) {
        return false;
    }
    let mut parts = v.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    !whole.is_empty()
        && whole.len() <= 14
        && whole.chars().all(|c| c.is_ascii_digit())
        && fraction.is_none_or(|f| {
            !f.is_empty() && f.len() <= scale && f.chars().all(|c| c.is_ascii_digit())
        })
        && parts.next().is_none()
        && v.chars().any(|c| c.is_ascii_digit() && c != '0')
}
