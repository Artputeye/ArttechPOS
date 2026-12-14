use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use uuid::Uuid;

use super::{AppState, auth};

#[derive(Debug, Serialize)]
pub(super) struct ApiError {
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
            "invalid_sale",
            "Review products, quantities, prices and payment amounts",
        )
    }
}

#[derive(Debug, FromRow, Serialize)]
struct SellableProduct {
    product_id: Uuid,
    product_unit_id: Uuid,
    sku: String,
    product_name: String,
    image_url: Option<String>,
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
    #[serde(skip_serializing)]
    cost_price: Option<String>,
    track_stock: bool,
}

#[derive(Debug, Serialize, FromRow)]
struct PromptPaySettings {
    promptpay_phone: Option<String>,
    recipient_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReportDateQuery {
    from: Option<String>,
    to: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
struct SalesReportSummary {
    sales_count: i64,
    subtotal_total: String,
    discount_total: String,
    refund_total: String,
    net_sales: String,
    tax_total: String,
    cost_total: String,
    gross_profit: Option<String>,
    sale_line_count: i64,
    costed_line_count: i64,
    cost_coverage_percent: String,
}

fn report_dates(
    query: &ReportDateQuery,
) -> Result<(Option<NaiveDate>, Option<NaiveDate>), (StatusCode, Json<ApiError>)> {
    let from = query
        .from
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| ApiError::invalid()))
        .transpose()?;
    let to = query
        .to
        .as_deref()
        .filter(|value| !value.is_empty())
        .map(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| ApiError::invalid()))
        .transpose()?;
    if from.zip(to).is_some_and(|(start, end)| start > end) {
        return Err(ApiError::invalid());
    }
    Ok((from, to))
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct SaleLineInput {
    pub(super) product_unit_id: Uuid,
    pub(super) quantity: String,
}
#[derive(Debug, Deserialize, Serialize)]
struct PaymentInput {
    method: String,
    amount: String,
    amount_received: Option<String>,
}
#[derive(Debug, Deserialize, Serialize)]
pub(super) struct CheckoutInput {
    pub(super) idempotency_key: Uuid,
    pub(super) lines: Vec<SaleLineInput>,
    payments: Vec<PaymentInput>,
    pub(super) occurred_at: Option<DateTime<Utc>>,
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
    refund_total: String,
    promotion_title_snapshot: Option<String>,
    tax_status: String,
    occurred_at: DateTime<Utc>,
}
#[derive(Debug, Serialize, FromRow)]
struct SalePayment {
    method: String,
    amount: String,
    amount_received: Option<String>,
    change_amount: String,
}
#[derive(Debug, Serialize)]
pub(super) struct CheckoutResult {
    sale: SaleSummary,
    payments: Vec<SalePayment>,
    idempotent_replay: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/products", get(search_products))
        .route("/recent", get(list_recent))
        .route("/report", get(sales_report))
        .route("/payment-settings", get(payment_settings))
        .route("/checkout", post(checkout))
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
                "You are not allowed to access POS sales",
            )
        })?;
    Ok(actor)
}

fn valid_decimal(value: &str, scale: usize, positive: bool) -> bool {
    let value = value.trim();
    if value.is_empty() || value.starts_with('-') || value.contains(['e', 'E', '+']) {
        return false;
    }
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    if parts.next().is_some()
        || whole.is_empty()
        || whole.len() > 14
        || !whole.chars().all(|c| c.is_ascii_digit())
    {
        return false;
    }
    if let Some(f) = fraction
        && (f.is_empty() || f.len() > scale || !f.chars().all(|c| c.is_ascii_digit()))
    {
        return false;
    }
    let nonzero = value.chars().any(|c| c.is_ascii_digit() && c != '0');
    !positive || nonzero
}

async fn payment_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<PromptPaySettings>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "sales.read").await?;
    let settings = sqlx::query_as::<_, PromptPaySettings>(
        "SELECT promptpay_phone, COALESCE(NULLIF(trade_name, ''), legal_name) AS recipient_name
         FROM business_profile WHERE is_active = TRUE",
    )
    .fetch_optional(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "POS payment settings lookup failed");
        ApiError::internal()
    })?
    .unwrap_or(PromptPaySettings {
        promptpay_phone: None,
        recipient_name: None,
    });
    Ok(Json(settings))
}

async fn search_products(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<SellableProduct>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "sales.read").await?;
    let q = query.q.unwrap_or_default().trim().to_owned();
    if q.chars().count() > 100 {
        return Err(ApiError::invalid());
    }
    let pattern = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
    let rows = sqlx::query_as::<_, SellableProduct>(
        "SELECT p.id AS product_id,pu.id AS product_unit_id,p.sku,p.name AS product_name,p.image_url,
         (SELECT b.barcode FROM product_barcode b WHERE b.product_id=p.id ORDER BY b.is_primary DESC,b.barcode LIMIT 1) AS barcode,
         u.code AS unit_code,u.name AS unit_name,u.decimal_places AS unit_precision,
         pu.conversion_factor::text AS conversion_factor,bu.code AS base_unit_code,bu.name AS base_unit_name,
         bu.decimal_places AS base_precision,COALESCE(sb.quantity_on_hand,0)::text AS quantity_on_hand,
         pp.unit_price::text AS unit_price,NULLIF(p.cost_price,0)::text AS cost_price,p.track_stock
         FROM product p
         JOIN product_unit pu ON pu.product_id=p.id AND pu.is_active=TRUE AND pu.can_sell=TRUE
         JOIN unit u ON u.id=pu.unit_id
         JOIN unit bu ON bu.id=p.base_unit_id
         JOIN price_list pl ON pl.is_default=TRUE AND pl.is_active=TRUE
         JOIN LATERAL (SELECT unit_price FROM product_price x WHERE x.price_list_id=pl.id AND x.product_unit_id=pu.id
           AND x.valid_from<=NOW() AND (x.valid_to IS NULL OR x.valid_to>NOW())
           ORDER BY x.valid_from DESC LIMIT 1) pp ON TRUE
         LEFT JOIN stock_balance sb ON sb.product_id=p.id
         WHERE p.is_active=TRUE AND ( $1='' OR p.sku ILIKE $2 OR p.name ILIKE $2
           OR EXISTS (SELECT 1 FROM product_barcode b WHERE b.product_id=p.id AND b.barcode ILIKE $2))
         ORDER BY CASE WHEN EXISTS (SELECT 1 FROM product_barcode b WHERE b.product_id=p.id AND b.barcode=$3) THEN 0 ELSE 1 END,
           p.name,pu.sort_order,u.code LIMIT 100"
    ).bind(&q).bind(&pattern).bind(&q).fetch_all(&state.pool).await.map_err(|error| {
        tracing::error!(error=%error, "POS product search failed"); ApiError::internal()
    })?;
    Ok(Json(rows))
}

async fn load_sale(
    pool: &sqlx::PgPool,
    id: Uuid,
    replay: bool,
) -> Result<CheckoutResult, (StatusCode, Json<ApiError>)> {
    let sale = sqlx::query_as::<_, SaleSummary>(
        "SELECT s.id,s.sale_no,CASE WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='void') THEN 'void' WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='refund') AND COALESCE((SELECT SUM(ai.returned_quantity) FROM pos_sale_adjustment_item ai JOIN pos_sale_adjustment a ON a.id=ai.adjustment_id WHERE a.sale_id=s.id),0) >= COALESCE((SELECT SUM(si.entered_quantity) FROM pos_sale_item si WHERE si.sale_id=s.id),0) THEN 'refunded' WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id) THEN 'partially_refunded' ELSE s.status END AS status,s.currency,s.subtotal::text,s.discount_total::text,s.tax_total::text,
         s.grand_total::text,COALESCE((SELECT SUM(a.refund_total) FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='refund'),0)::text AS refund_total,s.promotion_title_snapshot,s.tax_status,s.occurred_at FROM pos_sale s WHERE s.id=$1",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "POS sale lookup failed");
        ApiError::internal()
    })?;
    let payments = sqlx::query_as::<_, SalePayment>(
        "SELECT method,amount::text,amount_received::text,change_amount::text FROM pos_sale_payment WHERE sale_id=$1 ORDER BY created_at,id"
    ).bind(id).fetch_all(pool).await.map_err(|error| {
        tracing::error!(error=%error, "POS payment lookup failed"); ApiError::internal()
    })?;
    Ok(CheckoutResult {
        sale,
        payments,
        idempotent_replay: replay,
    })
}

async fn list_recent(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ReportDateQuery>,
) -> Result<Json<Vec<SaleSummary>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "sales.read").await?;
    let (from, to) = report_dates(&query)?;
    let rows = sqlx::query_as::<_, SaleSummary>(
        "SELECT s.id,s.sale_no,CASE WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='void') THEN 'void' WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='refund') AND COALESCE((SELECT SUM(ai.returned_quantity) FROM pos_sale_adjustment_item ai JOIN pos_sale_adjustment a ON a.id=ai.adjustment_id WHERE a.sale_id=s.id),0) >= COALESCE((SELECT SUM(si.entered_quantity) FROM pos_sale_item si WHERE si.sale_id=s.id),0) THEN 'refunded' WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id) THEN 'partially_refunded' ELSE s.status END AS status,s.currency,s.subtotal::text,s.discount_total::text,s.tax_total::text,
         s.grand_total::text,COALESCE((SELECT SUM(a.refund_total) FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='refund'),0)::text AS refund_total,s.promotion_title_snapshot,s.tax_status,s.occurred_at FROM pos_sale s
         WHERE ($1::date IS NULL OR s.occurred_at >= $1::date)
           AND ($2::date IS NULL OR s.occurred_at < $2::date + INTERVAL '1 day')
         ORDER BY s.occurred_at DESC",
    )
    .bind(from).bind(to)
    .fetch_all(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "POS sales register failed");
        ApiError::internal()
    })?;
    Ok(Json(rows))
}

async fn sales_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ReportDateQuery>,
) -> Result<Json<SalesReportSummary>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "sales.read").await?;
    let (from, to) = report_dates(&query)?;
    let report = sqlx::query_as::<_, SalesReportSummary>(
        "WITH selected_sales AS (
            SELECT s.id,s.subtotal,s.discount_total,s.tax_total,s.grand_total,
              COALESCE((SELECT SUM(a.refund_total) FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='refund'),0) AS refund_total,
              EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='void') AS is_void
            FROM pos_sale s
            WHERE ($1::date IS NULL OR s.occurred_at >= $1::date)
              AND ($2::date IS NULL OR s.occurred_at < $2::date + INTERVAL '1 day')
         ), valid_sales AS (SELECT * FROM selected_sales WHERE NOT is_void),
         line_costs AS (
            SELECT si.sale_id,COUNT(*)::bigint AS line_count,
              COUNT(si.cost_total_snapshot)::bigint AS costed_line_count,
              COALESCE(SUM(si.cost_total_snapshot),0) - COALESCE(SUM(
                CASE WHEN si.unit_cost_snapshot IS NULL THEN 0 ELSE
                  (SELECT COALESCE(SUM(ai.base_quantity * si.unit_cost_snapshot),0)
                   FROM pos_sale_adjustment_item ai JOIN pos_sale_adjustment a ON a.id=ai.adjustment_id
                   WHERE ai.sale_item_id=si.id AND a.adjustment_type='refund') END),0) AS net_cost
            FROM pos_sale_item si JOIN valid_sales s ON s.id=si.sale_id GROUP BY si.sale_id
         )
         SELECT COUNT(s.id)::bigint AS sales_count,
           COALESCE(SUM(s.subtotal),0)::text AS subtotal_total,
           COALESCE(SUM(s.discount_total),0)::text AS discount_total,
           COALESCE(SUM(s.refund_total),0)::text AS refund_total,
           COALESCE(SUM(s.grand_total-s.refund_total),0)::text AS net_sales,
           COALESCE(SUM(s.tax_total),0)::text AS tax_total,
           COALESCE(SUM(lc.net_cost),0)::text AS cost_total,
           CASE WHEN COALESCE(SUM(lc.line_count),0)=COALESCE(SUM(lc.costed_line_count),0)
             THEN (COALESCE(SUM(s.grand_total-s.refund_total),0)-COALESCE(SUM(lc.net_cost),0))::text ELSE NULL END AS gross_profit,
           COALESCE(SUM(lc.line_count),0)::bigint AS sale_line_count,
           COALESCE(SUM(lc.costed_line_count),0)::bigint AS costed_line_count,
           CASE WHEN COALESCE(SUM(lc.line_count),0)=0 THEN '100'
             ELSE round(100.0*COALESCE(SUM(lc.costed_line_count),0)/SUM(lc.line_count),2)::text END AS cost_coverage_percent
         FROM valid_sales s LEFT JOIN line_costs lc ON lc.sale_id=s.id",
    )
    .bind(from).bind(to)
    .fetch_one(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "POS sales report query failed");
        ApiError::internal()
    })?;
    Ok(Json(report))
}

pub(super) fn validate_checkout_input(
    input: &mut CheckoutInput,
) -> Result<(), (StatusCode, Json<ApiError>)> {
    if input.lines.is_empty()
        || input.lines.len() > 100
        || input.payments.is_empty()
        || input.payments.len() > 10
    {
        return Err(ApiError::invalid());
    }
    for line in &mut input.lines {
        line.quantity = line.quantity.trim().to_owned();
        if !valid_decimal(&line.quantity, 4, true) {
            return Err(ApiError::invalid());
        }
    }
    let allowed_methods = [
        "cash",
        "bank_transfer",
        "promptpay_qr",
        "credit_debit_card",
        "e_wallet",
    ];
    for payment in &mut input.payments {
        payment.method = payment.method.trim().to_ascii_lowercase();
        payment.amount = payment.amount.trim().to_owned();
        if !allowed_methods.contains(&payment.method.as_str())
            || !valid_decimal(&payment.amount, 2, true)
        {
            return Err(ApiError::invalid());
        }
        if payment.method == "cash" {
            let Some(received) = payment.amount_received.as_mut() else {
                return Err(ApiError::invalid());
            };
            *received = received.trim().to_owned();
            if !valid_decimal(received, 2, true) {
                return Err(ApiError::invalid());
            }
        } else if payment.amount_received.is_some() {
            return Err(ApiError::invalid());
        }
    }
    Ok(())
}

pub(super) fn checkout_request_hash(
    input: &CheckoutInput,
) -> Result<Vec<u8>, (StatusCode, Json<ApiError>)> {
    Ok(Sha256::digest(serde_json::to_vec(input).map_err(|error| {
        tracing::error!(error=%error, "POS checkout fingerprint serialization failed");
        ApiError::internal()
    })?)
    .to_vec())
}

/// Creates a sale using an existing transaction. The caller owns idempotency,
/// authorization and commit/rollback so online and offline paths can share the
/// exact same authoritative pricing, tax, unit conversion and stock rules.
pub(super) async fn create_sale_in_transaction(
    state: &AppState,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    actor: Uuid,
    input: &CheckoutInput,
    request_hash: &[u8],
    allow_negative_stock_override: bool,
) -> Result<Uuid, (StatusCode, Json<ApiError>)> {
    let branch_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM branch_profile WHERE is_active=TRUE FOR SHARE",
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "POS branch lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::CONFLICT,
            "branch_setup_required",
            "Configure the active business branch before selling",
        )
    })?;

    let tax_status = sqlx::query_scalar::<_, String>(
        "SELECT vat_registration_status FROM tax_configuration WHERE effective_at <= NOW() ORDER BY version DESC LIMIT 1",
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "POS tax configuration lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::CONFLICT,
            "tax_configuration_required",
            "Configure the business tax registration status before selling",
        )
    })?;
    let business_vat_registered = sqlx::query_scalar::<_, bool>(
        "SELECT vat_registered FROM business_profile WHERE is_active=TRUE FOR SHARE",
    )
    .fetch_optional(&mut **tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "POS business VAT status lookup failed");
        ApiError::internal()
    })?
    .unwrap_or(true);
    if tax_status != "not_registered" || business_vat_registered {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "vat_configuration_required",
            "VAT registration is active or inconsistent; complete VAT configuration before selling",
        ));
    }

    let mut subtotal = "0".to_owned();
    let mut pending_lines: Vec<PendingLine> = Vec::new();
    let occurred_at = input.occurred_at.unwrap_or_else(Utc::now);
    for line in &input.lines {
        let row = sqlx::query_as::<_,SellableProduct>(
            "SELECT p.id AS product_id,pu.id AS product_unit_id,p.sku,p.name AS product_name,p.image_url,
             (SELECT b.barcode FROM product_barcode b WHERE b.product_id=p.id ORDER BY b.is_primary DESC,b.barcode LIMIT 1) AS barcode,
             u.code AS unit_code,u.name AS unit_name,u.decimal_places AS unit_precision,
             pu.conversion_factor::text AS conversion_factor,bu.code AS base_unit_code,bu.name AS base_unit_name,
             bu.decimal_places AS base_precision,COALESCE(sb.quantity_on_hand,0)::text AS quantity_on_hand,
             pp.unit_price::text AS unit_price,NULLIF(p.cost_price,0)::text AS cost_price,p.track_stock
             FROM product_unit pu JOIN product p ON p.id=pu.product_id JOIN unit u ON u.id=pu.unit_id
             JOIN unit bu ON bu.id=p.base_unit_id JOIN price_list pl ON pl.is_default=TRUE AND pl.is_active=TRUE
             JOIN LATERAL (SELECT unit_price FROM product_price x WHERE x.price_list_id=pl.id AND x.product_unit_id=pu.id
               AND x.valid_from<=NOW() AND (x.valid_to IS NULL OR x.valid_to>NOW()) ORDER BY x.valid_from DESC LIMIT 1) pp ON TRUE
             LEFT JOIN stock_balance sb ON sb.product_id=p.id
             WHERE pu.id=$1 AND pu.is_active=TRUE AND pu.can_sell=TRUE AND p.is_active=TRUE FOR SHARE OF pu,p,u,bu"
        ).bind(line.product_unit_id).fetch_optional(&mut **tx).await.map_err(|error| {
            tracing::error!(error=%error, "POS checkout product lookup failed"); ApiError::internal()
        })?.ok_or_else(ApiError::invalid)?;
        if !valid_decimal(&line.quantity, row.unit_precision as usize, true) {
            return Err(ApiError::invalid());
        }
        let (base_qty, gross, exact): (String, String, bool) = sqlx::query_as(
            "SELECT ($1::numeric*$2::numeric)::text,round($1::numeric*$3::numeric,2)::text,
             ($1::numeric*$2::numeric)=round($1::numeric*$2::numeric,$4)",
        )
        .bind(&line.quantity)
        .bind(&row.conversion_factor)
        .bind(&row.unit_price)
        .bind(row.base_precision)
        .fetch_one(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error,"POS quantity conversion failed");
            ApiError::invalid()
        })?;
        if !exact {
            return Err(ApiError::invalid());
        }
        if row.track_stock {
            sqlx::query("INSERT INTO stock_balance(product_id,quantity_on_hand) VALUES($1,0) ON CONFLICT(product_id) DO NOTHING")
                .bind(row.product_id).execute(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"POS stock balance init failed"); ApiError::internal() })?;
            let available: String = sqlx::query_scalar(
                "SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1 FOR UPDATE",
            )
            .bind(row.product_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"POS stock lock failed");
                ApiError::internal()
            })?;
            let (remaining, nonnegative): (String, bool) = sqlx::query_as(
                "SELECT ($1::numeric-$2::numeric)::text,($1::numeric-$2::numeric)>=0",
            )
            .bind(&available)
            .bind(&base_qty)
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"POS stock calculation failed");
                ApiError::internal()
            })?;
            if !nonnegative {
                let can_override = allow_negative_stock_override
                    && super::authz::require_permission(
                        &state.pool,
                        actor,
                        "inventory.negative_stock.override",
                    )
                    .await
                    .is_ok();
                if !can_override {
                    return Err(ApiError::response(
                        StatusCode::CONFLICT,
                        "insufficient_stock",
                        "Insufficient stock. A Manager must approve this sale.",
                    ));
                }
            }
            sqlx::query("UPDATE stock_balance SET quantity_on_hand=$2::numeric,updated_at=NOW() WHERE product_id=$1")
                .bind(row.product_id).bind(&remaining).execute(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"POS stock update failed"); ApiError::internal() })?;
        }
        sqlx::query_scalar::<_, String>("SELECT ($1::numeric+$2::numeric)::text")
            .bind(&subtotal)
            .bind(&gross)
            .fetch_one(&mut **tx)
            .await
            .map(|value: String| subtotal = value)
            .map_err(|error| {
                tracing::error!(error=%error,"POS subtotal calculation failed");
                ApiError::internal()
            })?;
        pending_lines.push(PendingLine {
            product_id: row.product_id,
            product_unit_id: row.product_unit_id,
            sku: row.sku,
            product_name: row.product_name,
            quantity: line.quantity.clone(),
            unit_code: row.unit_code,
            unit_name: row.unit_name,
            conversion_factor: row.conversion_factor,
            base_quantity: base_qty.clone(),
            base_unit_code: row.base_unit_code,
            base_unit_name: row.base_unit_name,
            unit_precision: row.unit_precision,
            base_precision: row.base_precision,
            unit_price: row.unit_price,
            unit_cost_snapshot: row.cost_price.clone(),
            cost_total_snapshot: if let Some(unit_cost) = row.cost_price.as_deref() {
                Some(sqlx::query_scalar("SELECT round($1::numeric*$2::numeric,4)::text")
                    .bind(&base_qty).bind(unit_cost).fetch_one(&mut **tx).await.map_err(|error| {
                        tracing::error!(error=%error,"POS sale cost snapshot calculation failed"); ApiError::internal()
                    })?)
            } else { None },
            line_total: gross,
            discount_amount: "0".to_owned(),
            track_stock: row.track_stock,
        });
    }

    let promotion_line_values = pending_lines
        .iter()
        .map(|line| {
            serde_json::json!({
                "product_id": line.product_id,
                "gross": line.line_total,
                "base_quantity": line.base_quantity
            })
        })
        .collect::<Vec<_>>();
    let promotion_line_values = serde_json::to_value(promotion_line_values).unwrap_or_default();
    let candidates = sqlx::query_as::<_, PromotionCandidate>(
        "SELECT id,title,promotion_type,product_id,discount_value::text,buy_quantity::text,get_quantity::text,minimum_subtotal::text FROM promotion WHERE promotion_type IN ('percent','fixed','bogo') AND is_active=TRUE AND starts_at<=NOW() AND ends_at>NOW() ORDER BY priority DESC,created_at DESC LIMIT 20"
    ).fetch_all(&mut **tx).await.map_err(|error| {
        tracing::error!(error=%error,"POS active promotion lookup failed"); ApiError::internal()
    })?;
    let mut selected_promotion: Option<(Uuid, String, String, Option<Uuid>)> = None;
    for candidate in candidates {
        let (eligible_gross, eligible_base_quantity): (String, String) = sqlx::query_as(
            "SELECT COALESCE(SUM(x.gross::numeric),0)::text,COALESCE(SUM(x.base_quantity::numeric),0)::text FROM jsonb_to_recordset($1::jsonb) AS x(product_id uuid,gross text,base_quantity text) WHERE ($2::uuid IS NULL OR x.product_id=$2)"
        ).bind(&promotion_line_values).bind(candidate.product_id)
            .fetch_one(&mut **tx).await.map_err(|error| {
                tracing::error!(error=%error,"POS promotion eligibility calculation failed"); ApiError::internal()
            })?;
        let meets_minimum: bool = sqlx::query_scalar("SELECT $1::numeric >= $2::numeric")
            .bind(&eligible_gross)
            .bind(&candidate.minimum_subtotal)
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"POS promotion minimum check failed");
                ApiError::internal()
            })?;
        if !meets_minimum || eligible_gross == "0" {
            continue;
        }
        let discount: String = if candidate.promotion_type == "bogo" {
            let (Some(buy), Some(get)) = (
                candidate.buy_quantity.as_deref(),
                candidate.get_quantity.as_deref(),
            ) else {
                continue;
            };
            sqlx::query_scalar(
                "SELECT CASE WHEN $2::numeric > 0 THEN round($1::numeric * (floor($2::numeric / ($3::numeric + $4::numeric)) * $4::numeric) / $2::numeric,2)::text ELSE '0' END"
            ).bind(&eligible_gross).bind(&eligible_base_quantity).bind(buy).bind(get)
                .fetch_one(&mut **tx).await.map_err(|error| {
                    tracing::error!(error=%error,"POS BOGO discount calculation failed"); ApiError::internal()
                })?
        } else {
            let Some(value) = candidate.discount_value.as_deref() else {
                continue;
            };
            sqlx::query_scalar(
                "SELECT CASE WHEN $2='percent' THEN LEAST($1::numeric,round($1::numeric*$3::numeric/100,2)) ELSE LEAST($1::numeric,$3::numeric) END::text"
            ).bind(&eligible_gross).bind(&candidate.promotion_type).bind(value)
                .fetch_one(&mut **tx).await.map_err(|error| {
                    tracing::error!(error=%error,"POS product discount calculation failed"); ApiError::internal()
                })?
        };
        let is_positive: bool = sqlx::query_scalar("SELECT $1::numeric > 0")
            .bind(&discount)
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"POS promotion discount validation failed");
                ApiError::internal()
            })?;
        if is_positive {
            selected_promotion = Some((
                candidate.id,
                candidate.title,
                discount,
                candidate.product_id,
            ));
            break;
        }
    }
    let (promotion_id, promotion_title, discount_total, promotion_product_id) = selected_promotion
        .map(|(id, title, amount, product_id)| (Some(id), Some(title), amount, product_id))
        .unwrap_or((None, None, "0".to_owned(), None));
    let grand_total: String =
        sqlx::query_scalar("SELECT GREATEST($1::numeric-$2::numeric,0)::text")
            .bind(&subtotal)
            .bind(&discount_total)
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"POS discounted total calculation failed");
                ApiError::internal()
            })?;
    let mut remaining_discount = discount_total.clone();
    for line in &mut pending_lines {
        if promotion_product_id.is_some_and(|product_id| product_id != line.product_id) {
            continue;
        }
        let (applied, remaining): (String, String) = sqlx::query_as(
            "SELECT LEAST($1::numeric,$2::numeric)::text,GREATEST($1::numeric-$2::numeric,0)::text",
        )
        .bind(&remaining_discount)
        .bind(&line.line_total)
        .fetch_one(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error,"POS line discount allocation failed");
            ApiError::internal()
        })?;
        line.discount_amount = applied.clone();
        line.line_total = sqlx::query_scalar("SELECT ($1::numeric-$2::numeric)::text")
            .bind(&line.line_total)
            .bind(&applied)
            .fetch_one(&mut **tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"POS discounted line total failed");
                ApiError::internal()
            })?;
        remaining_discount = remaining;
    }

    let (payment_total,):(String,)=sqlx::query_as("SELECT COALESCE(SUM(x.amount::numeric),0)::text FROM jsonb_to_recordset($1::jsonb) AS x(amount text)")
        .bind(serde_json::to_value(&input.payments).unwrap_or_default()).fetch_one(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"POS payment sum failed"); ApiError::internal() })?;
    let paid: bool = sqlx::query_scalar("SELECT $1::numeric=$2::numeric")
        .bind(&payment_total)
        .bind(&grand_total)
        .fetch_one(&mut **tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error,"POS payment validation failed");
            ApiError::internal()
        })?;
    if !paid {
        return Err(ApiError::invalid());
    }

    let sale_id = Uuid::new_v4();
    let sale_no:String=sqlx::query_scalar("SELECT 'S-'||to_char(CURRENT_DATE,'YYYYMMDD')||'-'||lpad(nextval('pos_sale_number_seq')::text,8,'0')")
        .fetch_one(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"POS sale number failed"); ApiError::internal() })?;
    sqlx::query("INSERT INTO pos_sale(id,sale_no,idempotency_key,request_hash,branch_id,cashier_id,status,subtotal,discount_total,tax_total,grand_total,tax_status,occurred_at,business_legal_name,business_trade_name,business_tax_id,business_address,branch_code,branch_name,branch_address,cashier_display_name,promotion_id,promotion_title_snapshot) VALUES($1,$2,$3,$4,$5,$6,'posted',$7::numeric,$8::numeric,0,$9::numeric,$10,$11,(SELECT legal_name FROM business_profile WHERE is_active=TRUE),(SELECT trade_name FROM business_profile WHERE is_active=TRUE),(SELECT tax_id FROM business_profile WHERE is_active=TRUE),(SELECT concat_ws(chr(44)||chr(32),address_line,subdistrict,district,province,postal_code) FROM business_profile WHERE is_active=TRUE),(SELECT branch_code FROM branch_profile WHERE id=$5),(SELECT name FROM branch_profile WHERE id=$5),(SELECT concat_ws(chr(44)||chr(32),address_line,subdistrict,district,province,postal_code) FROM branch_profile WHERE id=$5),(SELECT display_name FROM app_user WHERE id=$6),$12,$13)")
        .bind(sale_id).bind(&sale_no).bind(input.idempotency_key).bind(request_hash).bind(branch_id).bind(actor).bind(&subtotal).bind(&discount_total).bind(&grand_total).bind(&tax_status).bind(occurred_at).bind(promotion_id).bind(promotion_title)
        .execute(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"POS sale header insert failed"); ApiError::internal() })?;
    for line in &pending_lines {
        sqlx::query("INSERT INTO pos_sale_item(id,sale_id,product_id,product_unit_id,sku,product_name,entered_quantity,entered_unit_code,entered_unit_name,conversion_factor,base_quantity,base_unit_code,base_unit_name,unit_price,discount_amount,line_total,track_stock_snapshot,entered_unit_precision,base_unit_precision,unit_cost_snapshot,cost_total_snapshot) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8,$9,$10::numeric,$11::numeric,$12,$13,$14::numeric,$15::numeric,$16::numeric,$17,$18,$19,$20::numeric,$21::numeric)")
            .bind(Uuid::new_v4()).bind(sale_id).bind(line.product_id).bind(line.product_unit_id).bind(&line.sku).bind(&line.product_name).bind(&line.quantity).bind(&line.unit_code).bind(&line.unit_name).bind(&line.conversion_factor).bind(&line.base_quantity).bind(&line.base_unit_code).bind(&line.base_unit_name).bind(&line.unit_price).bind(&line.discount_amount).bind(&line.line_total).bind(line.track_stock).bind(line.unit_precision).bind(line.base_precision).bind(&line.unit_cost_snapshot).bind(&line.cost_total_snapshot)
            .execute(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"POS sale line insert failed"); ApiError::internal() })?;
    }
    for line in &pending_lines {
        if line.track_stock {
            sqlx::query("INSERT INTO stock_movement(id,product_id,movement_type,quantity_delta,source_type,source_id,occurred_at,created_by,product_unit_id,entered_quantity,entered_unit_code,entered_unit_name,conversion_factor,base_unit_code,base_unit_name) VALUES($1,$2,'sale',-$3::numeric,'pos_sale',$4,$5,$6,$7,$8::numeric,$9,$10,$11::numeric,$12,$13)")
                .bind(Uuid::new_v4()).bind(line.product_id).bind(&line.base_quantity).bind(sale_id).bind(occurred_at).bind(actor)
                .bind(line.product_unit_id).bind(&line.quantity).bind(&line.unit_code).bind(&line.unit_name).bind(&line.conversion_factor)
                .bind(&line.base_unit_code).bind(&line.base_unit_name)
                .execute(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"POS stock movement failed"); ApiError::internal() })?;
        }
    }
    for payment in &input.payments {
        let (received, change): (Option<String>, String) = if payment.method == "cash" {
            let received = payment.amount_received.clone().unwrap_or_default();
            let change: String = sqlx::query_scalar("SELECT ($1::numeric-$2::numeric)::text")
                .bind(&received)
                .bind(&payment.amount)
                .fetch_one(&mut **tx)
                .await
                .map_err(|error| {
                    tracing::error!(error=%error,"POS cash change failed");
                    ApiError::internal()
                })?;
            let valid: bool = sqlx::query_scalar("SELECT $1::numeric >= $2::numeric")
                .bind(&received)
                .bind(&payment.amount)
                .fetch_one(&mut **tx)
                .await
                .map_err(|error| {
                    tracing::error!(error=%error,"POS cash validation failed");
                    ApiError::internal()
                })?;
            if !valid {
                return Err(ApiError::invalid());
            }
            (Some(received), change)
        } else {
            (None, "0".into())
        };
        sqlx::query("INSERT INTO pos_sale_payment(id,sale_id,method,amount,amount_received,change_amount) VALUES($1,$2,$3,$4::numeric,$5::numeric,$6::numeric)")
            .bind(Uuid::new_v4()).bind(sale_id).bind(&payment.method).bind(&payment.amount).bind(received).bind(change)
            .execute(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"POS payment insert failed"); ApiError::internal() })?;
    }
    sqlx::query("INSERT INTO audit_log(id,actor_user_id,action,entity_type,entity_id,after_data,occurred_at) VALUES($1,$2,'pos.sale.posted','pos_sale',$3,jsonb_build_object('sale_no',$4,'grand_total',$5::numeric,'discount_total',$7::numeric,'currency','THB','line_count',$6),NOW())")
        .bind(Uuid::new_v4()).bind(actor).bind(sale_id).bind(&sale_no).bind(&grand_total).bind(input.lines.len() as i32).bind(&discount_total)
        .execute(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"POS sale audit failed"); ApiError::internal() })?;
    Ok(sale_id)
}

pub(super) async fn checkout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<CheckoutInput>,
) -> Result<(StatusCode, Json<CheckoutResult>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "sales.create").await?;
    validate_checkout_input(&mut input)?;

    let request_hash = checkout_request_hash(&input)?;

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "POS transaction start failed");
        ApiError::internal()
    })?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text,0))")
        .bind(input.idempotency_key)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "POS idempotency lock failed");
            ApiError::internal()
        })?;
    if let Some((existing, existing_hash)) = sqlx::query_as::<_, (Uuid, Option<Vec<u8>>)>(
        "SELECT id,request_hash FROM pos_sale WHERE idempotency_key=$1",
    )
    .bind(input.idempotency_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, "POS idempotency lookup failed");
        ApiError::internal()
    })? {
        if existing_hash
            .as_deref()
            .is_some_and(|stored| stored != request_hash.as_slice())
        {
            return Err(ApiError::response(
                StatusCode::CONFLICT,
                "idempotency_key_reused",
                "This idempotency key was already used for a different sale payload",
            ));
        }
        tx.commit().await.map_err(|error| {
            tracing::error!(error=%error,"POS replay commit failed");
            ApiError::internal()
        })?;
        return Ok((
            StatusCode::OK,
            Json(load_sale(&state.pool, existing, true).await?),
        ));
    }

    let sale_id =
        create_sale_in_transaction(&state, &mut tx, actor, &input, &request_hash, true).await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error,"POS checkout commit failed");
        ApiError::internal()
    })?;
    Ok((
        StatusCode::CREATED,
        Json(load_sale(&state.pool, sale_id, false).await?),
    ))
}

#[derive(Debug, FromRow)]
struct PromotionCandidate {
    id: Uuid,
    title: String,
    promotion_type: String,
    product_id: Option<Uuid>,
    discount_value: Option<String>,
    buy_quantity: Option<String>,
    get_quantity: Option<String>,
    minimum_subtotal: String,
}

struct PendingLine {
    product_id: Uuid,
    product_unit_id: Uuid,
    sku: String,
    product_name: String,
    quantity: String,
    unit_code: String,
    unit_name: String,
    conversion_factor: String,
    base_quantity: String,
    base_unit_code: String,
    base_unit_name: String,
    unit_precision: i16,
    base_precision: i16,
    unit_price: String,
    unit_cost_snapshot: Option<String>,
    cost_total_snapshot: Option<String>,
    line_total: String,
    discount_amount: String,
    track_stock: bool,
}
