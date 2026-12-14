use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::path::PathBuf;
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
            "invalid_catalogue_data",
            "Review the category, unit, product, and price details",
        )
    }
}

#[derive(Debug, Serialize, FromRow)]
struct Category {
    id: Uuid,
    parent_id: Option<Uuid>,
    code: Option<String>,
    name: String,
    is_active: bool,
}

#[derive(Debug, Deserialize)]
struct CategoryInput {
    parent_id: Option<Uuid>,
    code: Option<String>,
    name: String,
}

#[derive(Debug, Serialize, FromRow)]
struct Unit {
    id: Uuid,
    code: String,
    name: String,
    decimal_places: i16,
    is_active: bool,
    sort_order: i16,
}

#[derive(Debug, Deserialize)]
struct UnitInput {
    code: String,
    name: String,
    decimal_places: i16,
    sort_order: i16,
    is_active: Option<bool>,
}

#[derive(Debug, Serialize, FromRow)]
struct Product {
    id: Uuid,
    category_id: Option<Uuid>,
    sku: String,
    name: String,
    description: Option<String>,
    product_type: String,
    base_unit_id: Uuid,
    base_unit_code: String,
    base_unit_name: String,
    cost_price: String,
    base_price: String,
    track_stock: bool,
    is_active: bool,
    quantity_on_hand: String,
    image_url: Option<String>,
    barcode: Option<String>,
}

#[derive(Debug, Serialize, FromRow)]
struct ProductUnit {
    id: Uuid,
    unit_id: Uuid,
    unit_code: String,
    unit_name: String,
    decimal_places: i16,
    conversion_factor: String,
    can_purchase: bool,
    can_sell: bool,
    is_base_unit: bool,
}

#[derive(Debug, Deserialize)]
struct ProductUnitInput {
    unit_id: Uuid,
    conversion_factor: String,
    can_purchase: bool,
    can_sell: bool,
    price: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ProductUpdateInput {
    category_id: Option<Uuid>,
    sku: String,
    name: String,
    description: Option<String>,
    cost_price: String,
    base_price: String,
    barcode: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ProductInput {
    category_id: Option<Uuid>,
    sku: String,
    name: String,
    description: Option<String>,
    product_type: String,
    base_unit_id: Uuid,
    cost_price: String,
    base_price: Option<String>,
    track_stock: bool,
    barcode: Option<String>,
    units: Vec<ProductUnitInput>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/categories", get(list_categories).post(create_category))
        .route("/units", get(list_units).post(create_unit))
        .route("/units/{unit_id}", put(update_unit))
        .route("/products", get(list_products).post(create_product))
        .route(
            "/products/{product_id}",
            put(update_product).delete(deactivate_product),
        )
        .route("/products/{product_id}/units", get(list_product_units))
        .route("/products/{product_id}/image", post(upload_product_image))
        .layer(DefaultBodyLimit::max(2 * 1024 * 1024 + 64 * 1024))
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
    super::authz::require_permission(&state.pool, actor, permission).await.map_err(|error| {
        tracing::warn!(actor_id = %actor, permission, error = ?error, "catalogue permission denied");
        ApiError::response(StatusCode::FORBIDDEN, "forbidden", "You are not allowed to access catalogue data")
    })?;
    Ok(actor)
}

fn clean_required(value: &mut String, max: usize) -> bool {
    *value = value.trim().to_owned();
    !value.is_empty() && value.chars().count() <= max
}

fn clean_optional(value: &mut Option<String>, max: usize) -> bool {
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

fn valid_decimal(value: &str, max_places: usize, allow_zero: bool) -> bool {
    let value = value.trim();
    if value.is_empty() || value.starts_with('-') || value.contains(['e', 'E', '+']) {
        return false;
    }
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    if parts.next().is_some() || whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if let Some(fraction) = fraction
        && (fraction.is_empty()
            || fraction.len() > max_places
            || !fraction.chars().all(|c| c.is_ascii_digit()))
    {
        return false;
    }
    allow_zero && value.parse::<f64>().is_ok_and(|n| n >= 0.0)
        || !allow_zero && value.parse::<f64>().is_ok_and(|n| n > 0.0)
}

async fn list_categories(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Category>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "catalogue.read").await?;
    let rows = sqlx::query_as::<_, Category>(
        "SELECT id, parent_id, code, name, is_active FROM category ORDER BY name, id",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error = %error, "category list failed");
        ApiError::internal()
    })?;
    Ok(Json(rows))
}

async fn create_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<CategoryInput>,
) -> Result<(StatusCode, Json<Category>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "catalogue.manage").await?;
    if !clean_required(&mut input.name, 160) || !clean_optional(&mut input.code, 60) {
        return Err(ApiError::invalid());
    }
    let id = Uuid::new_v4();
    let row = sqlx::query_as::<_, Category>(
        "INSERT INTO category (id, parent_id, code, name) VALUES ($1,$2,$3,$4) RETURNING id,parent_id,code,name,is_active"
    ).bind(id).bind(input.parent_id).bind(input.code).bind(input.name).fetch_one(&state.pool).await.map_err(|error| {
        if let Some(db) = error.as_database_error()
            && (db.is_unique_violation() || db.is_foreign_key_violation()) {
            return ApiError::response(StatusCode::CONFLICT, "category_conflict", "The category code or parent category is invalid");
        }
        tracing::error!(error = %error, "category create failed"); ApiError::internal()
    })?;
    audit(
        &state,
        actor,
        "category.created",
        "category",
        id,
        None,
        serde_json::to_value(&row).ok(),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn list_units(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Unit>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "catalogue.read").await?;
    let rows = sqlx::query_as::<_, Unit>(
        "SELECT id,code,name,decimal_places,is_active,sort_order FROM unit ORDER BY sort_order,name,id"
    ).fetch_all(&state.pool).await.map_err(|error| {
        tracing::error!(error = %error, "unit list failed"); ApiError::internal()
    })?;
    Ok(Json(rows))
}

async fn create_unit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<UnitInput>,
) -> Result<(StatusCode, Json<Unit>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "catalogue.manage").await?;
    input.code = input.code.trim().to_ascii_uppercase();
    if !clean_required(&mut input.code, 30)
        || !clean_required(&mut input.name, 80)
        || !(0..=4).contains(&input.decimal_places)
    {
        return Err(ApiError::invalid());
    }
    let id = Uuid::new_v4();
    let row = sqlx::query_as::<_, Unit>(
        "INSERT INTO unit (id,code,name,decimal_places,sort_order,is_active) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id,code,name,decimal_places,is_active,sort_order"
    ).bind(id).bind(input.code).bind(input.name).bind(input.decimal_places).bind(input.sort_order).bind(input.is_active.unwrap_or(true)).fetch_one(&state.pool).await.map_err(|error| {
        if error.as_database_error().is_some_and(|db| db.is_unique_violation()) { return ApiError::response(StatusCode::CONFLICT, "unit_code_exists", "A unit with this code already exists"); }
        tracing::error!(error = %error, "unit create failed"); ApiError::internal()
    })?;
    audit(
        &state,
        actor,
        "unit.created",
        "unit",
        id,
        None,
        serde_json::to_value(&row).ok(),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn update_unit(
    State(state): State<AppState>,
    Path(unit_id): Path<Uuid>,
    headers: HeaderMap,
    Json(mut input): Json<UnitInput>,
) -> Result<Json<Unit>, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "catalogue.manage").await?;
    input.code = input.code.trim().to_ascii_uppercase();
    if !clean_required(&mut input.code, 30)
        || !clean_required(&mut input.name, 80)
        || !(0..=4).contains(&input.decimal_places)
    {
        return Err(ApiError::invalid());
    }
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error,"unit update transaction failed");
        ApiError::internal()
    })?;
    let before = sqlx::query_as::<_, Unit>(
        "SELECT id,code,name,decimal_places,is_active,sort_order FROM unit WHERE id=$1 FOR UPDATE",
    )
    .bind(unit_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error,"unit lookup failed");
        ApiError::internal()
    })?
    .ok_or_else(|| {
        ApiError::response(
            StatusCode::NOT_FOUND,
            "unit_not_found",
            "The unit was not found",
        )
    })?;
    let in_use: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM product WHERE base_unit_id=$1) OR EXISTS(SELECT 1 FROM product_unit WHERE unit_id=$1)")
        .bind(unit_id).fetch_one(&mut *tx).await.map_err(|error| { tracing::error!(error=%error,"unit usage lookup failed"); ApiError::internal() })?;
    if in_use && input.decimal_places != before.decimal_places {
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "unit_precision_in_use",
            "Decimal precision cannot change after the unit is used by a product",
        ));
    }
    let row = sqlx::query_as::<_, Unit>("UPDATE unit SET code=$2,name=$3,decimal_places=$4,sort_order=$5,is_active=$6,updated_at=NOW() WHERE id=$1 RETURNING id,code,name,decimal_places,is_active,sort_order")
        .bind(unit_id).bind(input.code).bind(input.name).bind(input.decimal_places).bind(input.sort_order).bind(input.is_active.unwrap_or(before.is_active)).fetch_one(&mut *tx).await.map_err(|error| {
            if error.as_database_error().is_some_and(|db| db.is_unique_violation()) { return ApiError::response(StatusCode::CONFLICT, "unit_code_exists", "A unit with this code already exists"); }
            tracing::error!(error=%error,"unit update failed"); ApiError::internal()
        })?;
    insert_audit(
        &mut tx,
        actor,
        "unit.updated",
        "unit",
        unit_id,
        Some(serde_json::to_value(&before).unwrap_or_default()),
        Some(serde_json::to_value(&row).unwrap_or_default()),
    )
    .await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error,"unit update commit failed");
        ApiError::internal()
    })?;
    Ok(Json(row))
}

async fn list_products(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Product>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "catalogue.read").await?;
    let rows = sqlx::query_as::<_, Product>(
        "SELECT p.id,p.category_id,p.sku,p.name,p.description,p.product_type,p.base_unit_id,u.code AS base_unit_code,u.name AS base_unit_name,p.cost_price::text AS cost_price,COALESCE((SELECT pp.unit_price::text FROM product_unit pu JOIN product_price pp ON pp.product_unit_id=pu.id JOIN price_list pl ON pl.id=pp.price_list_id WHERE pu.product_id=p.id AND pu.is_base_unit=TRUE AND pl.code='RETAIL' AND pp.valid_from<=NOW() AND (pp.valid_to IS NULL OR pp.valid_to>NOW()) ORDER BY pp.valid_from DESC LIMIT 1),'0') AS base_price,p.track_stock,p.is_active,COALESCE(sb.quantity_on_hand,0)::text AS quantity_on_hand,p.image_url,(SELECT b.barcode FROM product_barcode b WHERE b.product_id=p.id ORDER BY b.is_primary DESC,b.barcode LIMIT 1) AS barcode FROM product p JOIN unit u ON u.id=p.base_unit_id LEFT JOIN stock_balance sb ON sb.product_id=p.id ORDER BY p.name,p.sku"
    ).fetch_all(&state.pool).await.map_err(|error| {
        tracing::error!(error = %error, "product list failed"); ApiError::internal()
    })?;
    Ok(Json(rows))
}

async fn update_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<Uuid>,
    Json(mut input): Json<ProductUpdateInput>,
) -> Result<Json<Product>, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "catalogue.manage").await?;
    if !clean_required(&mut input.sku, 80)
        || !clean_required(&mut input.name, 250)
        || !clean_optional(&mut input.description, 8000)
        || !valid_decimal(&input.cost_price, 4, true)
        || !valid_decimal(&input.base_price, 4, true)
        || input
            .barcode
            .as_mut()
            .is_some_and(|v| !clean_required(v, 100))
    {
        return Err(ApiError::invalid());
    }

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "product update transaction failed");
        ApiError::internal()
    })?;
    if let Some(category_id) = input.category_id {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM category WHERE id=$1 AND is_active=TRUE)",
        )
        .bind(category_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "product category validation failed");
            ApiError::internal()
        })?;
        if !exists {
            return Err(ApiError::invalid());
        }
    }

    let updated = sqlx::query(
        "UPDATE product SET category_id=$2,sku=$3,name=$4,description=$5,cost_price=$6::numeric,updated_at=NOW() WHERE id=$1",
    )
    .bind(product_id)
    .bind(input.category_id)
    .bind(&input.sku)
    .bind(&input.name)
    .bind(&input.description)
    .bind(&input.cost_price)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        if error.as_database_error().is_some_and(|db| db.is_unique_violation()) {
            return ApiError::response(StatusCode::CONFLICT, "sku_exists", "A product with this SKU already exists");
        }
        tracing::error!(error=%error, product_id=%product_id, "product update failed");
        ApiError::internal()
    })?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::response(
            StatusCode::NOT_FOUND,
            "product_not_found",
            "Product not found",
        ));
    }

    sqlx::query("DELETE FROM product_barcode WHERE product_id=$1")
        .bind(product_id).execute(&mut *tx).await.map_err(|error| {
            tracing::error!(error=%error, product_id=%product_id, "existing product barcode removal failed");
            ApiError::internal()
        })?;
    if let Some(barcode) = input.barcode.as_deref() {
        sqlx::query(
            "INSERT INTO product_barcode(id,product_id,barcode,is_primary) VALUES($1,$2,$3,TRUE)",
        )
        .bind(Uuid::new_v4())
        .bind(product_id)
        .bind(barcode)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|db| db.is_unique_violation())
            {
                return ApiError::response(
                    StatusCode::CONFLICT,
                    "barcode_exists",
                    "This barcode is already assigned to another product",
                );
            }
            tracing::error!(error=%error, product_id=%product_id, "product barcode update failed");
            ApiError::internal()
        })?;
    }

    let base_mapping_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM product_unit WHERE product_id=$1 AND is_base_unit=TRUE",
    )
    .bind(product_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, product_id=%product_id, "base product unit lookup failed");
        ApiError::internal()
    })?;
    let retail_id: Uuid =
        sqlx::query_scalar("SELECT id FROM price_list WHERE code='RETAIL' AND is_active=TRUE")
            .fetch_one(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error, "retail price list lookup failed");
                ApiError::internal()
            })?;
    sqlx::query(
        "UPDATE product_price SET valid_to=NOW() WHERE price_list_id=$1 AND product_unit_id=$2 AND valid_from<=NOW() AND (valid_to IS NULL OR valid_to>NOW())",
    )
    .bind(retail_id)
    .bind(base_mapping_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, product_id=%product_id, "current product price close failed");
        ApiError::internal()
    })?;
    sqlx::query(
        "INSERT INTO product_price (id,price_list_id,product_unit_id,unit_price,valid_from) VALUES ($1,$2,$3,$4::numeric,$5)",
    )
    .bind(Uuid::new_v4())
    .bind(retail_id)
    .bind(base_mapping_id)
    .bind(&input.base_price)
    .bind(Utc::now())
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, product_id=%product_id, "product price update failed");
        ApiError::internal()
    })?;

    let row = sqlx::query_as::<_, Product>(
        "SELECT p.id,p.category_id,p.sku,p.name,p.description,p.product_type,p.base_unit_id,u.code AS base_unit_code,u.name AS base_unit_name,p.cost_price::text AS cost_price,COALESCE((SELECT pp.unit_price::text FROM product_unit pu JOIN product_price pp ON pp.product_unit_id=pu.id JOIN price_list pl ON pl.id=pp.price_list_id WHERE pu.product_id=p.id AND pu.is_base_unit=TRUE AND pl.code='RETAIL' AND pp.valid_from<=NOW() AND (pp.valid_to IS NULL OR pp.valid_to>NOW()) ORDER BY pp.valid_from DESC LIMIT 1),'0') AS base_price,p.track_stock,p.is_active,COALESCE(sb.quantity_on_hand,0)::text AS quantity_on_hand,p.image_url,(SELECT b.barcode FROM product_barcode b WHERE b.product_id=p.id ORDER BY b.is_primary DESC,b.barcode LIMIT 1) AS barcode FROM product p JOIN unit u ON u.id=p.base_unit_id LEFT JOIN stock_balance sb ON sb.product_id=p.id WHERE p.id=$1",
    )
    .bind(product_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, product_id=%product_id, "updated product reload failed");
        ApiError::internal()
    })?;
    insert_audit(
        &mut tx,
        actor,
        "product.updated",
        "product",
        product_id,
        None,
        Some(serde_json::to_value(&row).unwrap_or_default()),
    )
    .await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, "product update commit failed");
        ApiError::internal()
    })?;
    Ok(Json(row))
}

async fn deactivate_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "catalogue.manage").await?;
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error, "product deactivation transaction failed");
        ApiError::internal()
    })?;
    let updated = sqlx::query(
        "UPDATE product SET is_active=FALSE,updated_at=NOW() WHERE id=$1 AND is_active=TRUE",
    )
    .bind(product_id)
    .execute(&mut *tx)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, product_id=%product_id, "product deactivation failed");
        ApiError::internal()
    })?;
    if updated.rows_affected() == 0 {
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM product WHERE id=$1)")
            .bind(product_id).fetch_one(&mut *tx).await.map_err(|error| {
                tracing::error!(error=%error, product_id=%product_id, "product existence check failed");
                ApiError::internal()
            })?;
        if !exists {
            return Err(ApiError::response(
                StatusCode::NOT_FOUND,
                "product_not_found",
                "Product not found",
            ));
        }
        return Err(ApiError::response(
            StatusCode::CONFLICT,
            "product_inactive",
            "Product is already inactive",
        ));
    }
    insert_audit(
        &mut tx,
        actor,
        "product.deactivated",
        "product",
        product_id,
        None,
        Some(serde_json::json!({"is_active": false})),
    )
    .await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error, product_id=%product_id, "product deactivation commit failed");
        ApiError::internal()
    })?;
    Ok(Json(serde_json::json!({"is_active": false})))
}

async fn list_product_units(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<Uuid>,
) -> Result<Json<Vec<ProductUnit>>, (StatusCode, Json<ApiError>)> {
    authorize(&state, &headers, "catalogue.read").await?;
    let rows = sqlx::query_as::<_, ProductUnit>(
        "SELECT pu.id,pu.unit_id,u.code AS unit_code,u.name AS unit_name,u.decimal_places,pu.conversion_factor::text AS conversion_factor,pu.can_purchase,pu.can_sell,pu.is_base_unit FROM product_unit pu JOIN unit u ON u.id=pu.unit_id WHERE pu.product_id=$1 AND pu.is_active=TRUE AND u.is_active=TRUE ORDER BY pu.is_base_unit DESC,u.sort_order,u.name"
    )
    .bind(product_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|error| {
        tracing::error!(error=%error, product_id=%product_id, "product unit list failed");
        ApiError::internal()
    })?;
    Ok(Json(rows))
}

async fn upload_product_image(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<Uuid>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "catalogue.manage").await?;
    let field = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::invalid())?
        .ok_or_else(ApiError::invalid)?;
    if field.name() != Some("file") {
        return Err(ApiError::invalid());
    }
    let content_type = field.content_type().unwrap_or_default().to_owned();
    let bytes = field.bytes().await.map_err(|_| ApiError::invalid())?;
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return Err(ApiError::response(
            StatusCode::PAYLOAD_TOO_LARGE,
            "image_too_large",
            "Product images must be 2 MB or smaller",
        ));
    }
    let (extension, signature_valid) = match content_type.as_str() {
        "image/jpeg" => ("jpg", bytes.starts_with(&[0xff, 0xd8, 0xff])),
        "image/png" => (
            "png",
            bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]),
        ),
        "image/webp" => (
            "webp",
            bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        ),
        _ => {
            return Err(ApiError::response(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "unsupported_image_type",
                "Use a JPEG, PNG or WebP image",
            ));
        }
    };
    if !signature_valid {
        return Err(ApiError::invalid());
    }
    let directory =
        PathBuf::from(std::env::var("APP_UPLOAD_DIR").unwrap_or_else(|_| "uploads".to_owned()))
            .join("products");
    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(|error| {
            tracing::error!(error=%error, "product image directory creation failed");
            ApiError::internal()
        })?;
    let filename = format!("{}.{}", Uuid::new_v4(), extension);
    let path = directory.join(&filename);
    tokio::fs::write(&path, &bytes).await.map_err(|error| {
        tracing::error!(error=%error, "product image write failed");
        ApiError::internal()
    })?;
    let image_url = format!("/uploads/products/{filename}");
    let updated =
        sqlx::query_scalar::<_, Uuid>("UPDATE product SET image_url=$2 WHERE id=$1 RETURNING id")
            .bind(product_id)
            .bind(&image_url)
            .fetch_optional(&state.pool)
            .await;
    match updated {
        Ok(Some(_)) => {}
        Ok(None) => {
            let _ = tokio::fs::remove_file(&path).await;
            return Err(ApiError::response(
                StatusCode::NOT_FOUND,
                "product_not_found",
                "The product was not found",
            ));
        }
        Err(error) => {
            let _ = tokio::fs::remove_file(&path).await;
            tracing::error!(error=%error, actor_id=%actor, product_id=%product_id, "product image metadata update failed");
            return Err(ApiError::internal());
        }
    }
    sqlx::query("INSERT INTO audit_log(id,actor_user_id,action,entity_type,entity_id,after_data,occurred_at) VALUES($1,$2,'product.image.updated','product',$3,jsonb_build_object('image_url',$4),NOW())")
        .bind(Uuid::new_v4()).bind(actor).bind(product_id).bind(&image_url)
        .execute(&state.pool).await.map_err(|error| {
            tracing::error!(error=%error, actor_id=%actor, product_id=%product_id, "product image audit failed");
            ApiError::internal()
        })?;
    Ok((
        StatusCode::OK,
        Json(serde_json::json!({"image_url":image_url})),
    ))
}

async fn create_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(mut input): Json<ProductInput>,
) -> Result<(StatusCode, Json<Product>), (StatusCode, Json<ApiError>)> {
    let actor = authorize(&state, &headers, "catalogue.manage").await?;
    if !clean_required(&mut input.sku, 80)
        || !clean_required(&mut input.name, 250)
        || !clean_optional(&mut input.description, 8000)
        || !matches!(input.product_type.as_str(), "stock" | "service")
        || !valid_decimal(&input.cost_price, 4, true)
        || input
            .base_price
            .as_ref()
            .is_some_and(|price| !valid_decimal(price, 4, true))
        || (input.product_type == "service" && input.track_stock)
        || input.units.len() > 20
    {
        return Err(ApiError::invalid());
    }
    if input
        .barcode
        .as_mut()
        .is_some_and(|v| !clean_required(v, 100))
    {
        return Err(ApiError::invalid());
    }
    if input.barcode.as_ref().is_some_and(|v| v.len() > 100) {
        return Err(ApiError::invalid());
    }

    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error,"product create transaction failed");
        ApiError::internal()
    })?;
    let base_precision: Option<i16> =
        sqlx::query_scalar("SELECT decimal_places FROM unit WHERE id=$1 AND is_active=TRUE")
            .bind(input.base_unit_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"base unit lookup failed");
                ApiError::internal()
            })?;
    let Some(base_precision) = base_precision else {
        return Err(ApiError::invalid());
    };
    if !valid_decimal("1", base_precision as usize, false) {
        return Err(ApiError::invalid());
    }
    if let Some(category_id) = input.category_id {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM category WHERE id=$1 AND is_active=TRUE)",
        )
        .bind(category_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| {
            tracing::error!(error=%error,"category validation failed");
            ApiError::internal()
        })?;
        if !exists {
            return Err(ApiError::invalid());
        }
    }
    let mut mappings = input.units;
    if mappings.iter().any(|m| m.unit_id == input.base_unit_id) {
        return Err(ApiError::invalid());
    }
    for mapping in &mappings {
        if !mapping.can_purchase && !mapping.can_sell {
            return Err(ApiError::invalid());
        }
        let precision: Option<i16> =
            sqlx::query_scalar("SELECT decimal_places FROM unit WHERE id=$1 AND is_active=TRUE")
                .bind(mapping.unit_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|error| {
                    tracing::error!(error=%error,"unit validation failed");
                    ApiError::internal()
                })?;
        let Some(_precision) = precision else {
            return Err(ApiError::invalid());
        };
        if !valid_decimal(&mapping.conversion_factor, base_precision as usize, false)
            || mapping
                .price
                .as_ref()
                .is_some_and(|p| !valid_decimal(p, 4, true))
        {
            return Err(ApiError::invalid());
        }
    }

    let product_id = Uuid::new_v4();
    sqlx::query("INSERT INTO product (id,category_id,base_unit_id,sku,name,description,product_type,cost_price,track_stock) VALUES ($1,$2,$3,$4,$5,$6,$7,$8::numeric,$9)")
        .bind(product_id).bind(input.category_id).bind(input.base_unit_id).bind(&input.sku).bind(&input.name).bind(&input.description).bind(&input.product_type).bind(&input.cost_price).bind(input.track_stock)
        .execute(&mut *tx).await.map_err(|error| {
            if error.as_database_error().is_some_and(|db| db.is_unique_violation()) { return ApiError::response(StatusCode::CONFLICT, "sku_exists", "A product with this SKU already exists"); }
            tracing::error!(error=%error,"product insert failed"); ApiError::internal()
        })?;
    let base_mapping_id = Uuid::new_v4();
    sqlx::query("INSERT INTO product_unit (id,product_id,unit_id,conversion_factor,can_purchase,can_sell,is_base_unit) VALUES ($1,$2,$3,1,TRUE,TRUE,TRUE)")
        .bind(base_mapping_id).bind(product_id).bind(input.base_unit_id).execute(&mut *tx).await.map_err(|error| { tracing::error!(error=%error,"base mapping insert failed"); ApiError::internal() })?;
    let retail_id: Uuid =
        sqlx::query_scalar("SELECT id FROM price_list WHERE code='RETAIL' AND is_active=TRUE")
            .fetch_one(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"retail price list lookup failed");
                ApiError::internal()
            })?;
    if let Some(price) = input.base_price {
        sqlx::query("INSERT INTO product_price (id,price_list_id,product_unit_id,unit_price,valid_from) VALUES ($1,$2,$3,$4::numeric,$5)")
            .bind(Uuid::new_v4()).bind(retail_id).bind(base_mapping_id).bind(price).bind(Utc::now())
            .execute(&mut *tx).await.map_err(|error| { tracing::error!(error=%error,"base unit price insert failed"); ApiError::internal() })?;
    }
    for mapping in mappings.drain(..) {
        let mapping_id = Uuid::new_v4();
        sqlx::query("INSERT INTO product_unit (id,product_id,unit_id,conversion_factor,can_purchase,can_sell) VALUES ($1,$2,$3,$4::numeric,$5,$6)")
            .bind(mapping_id).bind(product_id).bind(mapping.unit_id).bind(&mapping.conversion_factor).bind(mapping.can_purchase).bind(mapping.can_sell)
            .execute(&mut *tx).await.map_err(|error| { tracing::error!(error=%error,"product unit mapping insert failed"); ApiError::internal() })?;
        if let Some(price) = mapping.price {
            if !mapping.can_sell {
                return Err(ApiError::invalid());
            }
            sqlx::query("INSERT INTO product_price (id,price_list_id,product_unit_id,unit_price,valid_from) VALUES ($1,$2,$3,$4::numeric,$5)")
                .bind(Uuid::new_v4()).bind(retail_id).bind(mapping_id).bind(price).bind(Utc::now())
                .execute(&mut *tx).await.map_err(|error| { tracing::error!(error=%error,"product price insert failed"); ApiError::internal() })?;
        }
    }
    if let Some(barcode) = input.barcode {
        sqlx::query(
            "INSERT INTO product_barcode (id,product_id,barcode,is_primary) VALUES ($1,$2,$3,TRUE)",
        )
        .bind(Uuid::new_v4())
        .bind(product_id)
        .bind(barcode)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|db| db.is_unique_violation())
            {
                return ApiError::response(
                    StatusCode::CONFLICT,
                    "barcode_exists",
                    "This barcode is already assigned to another product",
                );
            }
            tracing::error!(error=%error,"product barcode insert failed");
            ApiError::internal()
        })?;
    }
    if input.track_stock {
        sqlx::query("INSERT INTO stock_balance (product_id,quantity_on_hand) VALUES ($1,0)")
            .bind(product_id)
            .execute(&mut *tx)
            .await
            .map_err(|error| {
                tracing::error!(error=%error,"stock balance initialization failed");
                ApiError::internal()
            })?;
    }
    let row = sqlx::query_as::<_, Product>(
        "SELECT p.id,p.category_id,p.sku,p.name,p.description,p.product_type,p.base_unit_id,u.code AS base_unit_code,u.name AS base_unit_name,p.cost_price::text AS cost_price,COALESCE((SELECT pp.unit_price::text FROM product_unit pu JOIN product_price pp ON pp.product_unit_id=pu.id JOIN price_list pl ON pl.id=pp.price_list_id WHERE pu.product_id=p.id AND pu.is_base_unit=TRUE AND pl.code='RETAIL' AND pp.valid_from<=NOW() AND (pp.valid_to IS NULL OR pp.valid_to>NOW()) ORDER BY pp.valid_from DESC LIMIT 1),'0') AS base_price,p.track_stock,p.is_active,COALESCE(sb.quantity_on_hand,0)::text AS quantity_on_hand,p.image_url,(SELECT b.barcode FROM product_barcode b WHERE b.product_id=p.id ORDER BY b.is_primary DESC,b.barcode LIMIT 1) AS barcode FROM product p JOIN unit u ON u.id=p.base_unit_id LEFT JOIN stock_balance sb ON sb.product_id=p.id WHERE p.id=$1"
    ).bind(product_id).fetch_one(&mut *tx).await.map_err(|error| { tracing::error!(error=%error,"product reload failed"); ApiError::internal() })?;
    insert_audit(
        &mut tx,
        actor,
        "product.created",
        "product",
        product_id,
        None,
        Some(serde_json::to_value(&row).unwrap_or_default()),
    )
    .await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error,"product create commit failed");
        ApiError::internal()
    })?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn audit(
    state: &AppState,
    actor: Uuid,
    action: &'static str,
    entity_type: &'static str,
    entity_id: Uuid,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
) -> Result<(), (StatusCode, Json<ApiError>)> {
    let mut tx = state.pool.begin().await.map_err(|error| {
        tracing::error!(error=%error,"audit transaction failed");
        ApiError::internal()
    })?;
    insert_audit(
        &mut tx,
        actor,
        action,
        entity_type,
        entity_id,
        before,
        after,
    )
    .await?;
    tx.commit().await.map_err(|error| {
        tracing::error!(error=%error,"audit commit failed");
        ApiError::internal()
    })
}

async fn insert_audit(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    actor: Uuid,
    action: &'static str,
    entity_type: &'static str,
    entity_id: Uuid,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
) -> Result<(), (StatusCode, Json<ApiError>)> {
    sqlx::query("INSERT INTO audit_log (id,actor_user_id,action,entity_type,entity_id,before_data,after_data) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(Uuid::new_v4()).bind(actor).bind(action).bind(entity_type).bind(entity_id).bind(before).bind(after)
        .execute(&mut **tx).await.map_err(|error| { tracing::error!(error=%error,"catalogue audit insert failed"); ApiError::internal() })?;
    Ok(())
}
