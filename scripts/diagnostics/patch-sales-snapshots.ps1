$ErrorActionPreference = 'Stop'
$utf8 = [Text.Encoding]::UTF8
function Replace-Exact([string]$path,[string]$old,[string]$new) {
  $s = [IO.File]::ReadAllText($path,$utf8)
  if (-not $s.Contains($old)) { throw "Expected text not found in $path" }
  $s = $s.Replace($old,$new)
  [IO.File]::WriteAllText($path,$s,[Text.UTF8Encoding]::new($false))
}
Replace-Exact 'backend/src/app.rs' @'
pub mod sales;
pub mod users;
'@ @'
pub mod sales;
pub mod sales_adjustments;
pub mod tax;
pub mod users;
'@
Replace-Exact 'backend/src/app.rs' @'
        .nest("/api/v1/sales", sales::router())
        .nest("/api/v1/users", users::router())
'@ @'
        .nest("/api/v1/sales", sales::router().merge(sales_adjustments::router()))
        .nest("/api/v1/tax", tax::router())
        .nest("/api/v1/users", users::router())
'@
Replace-Exact 'backend/src/app/sales.rs' @'
        "SELECT id,sale_no,status,currency,subtotal::text,discount_total::text,tax_total::text,
         grand_total::text,tax_status,occurred_at FROM pos_sale ORDER BY occurred_at DESC LIMIT 30",
'@ @'
        "SELECT s.id,s.sale_no,CASE WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='void') THEN 'void' WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id AND a.adjustment_type='refund') AND COALESCE((SELECT SUM(ai.returned_quantity) FROM pos_sale_adjustment_item ai JOIN pos_sale_adjustment a ON a.id=ai.adjustment_id WHERE a.sale_id=s.id),0) >= COALESCE((SELECT SUM(si.entered_quantity) FROM pos_sale_item si WHERE si.sale_id=s.id),0) THEN 'refunded' WHEN EXISTS (SELECT 1 FROM pos_sale_adjustment a WHERE a.sale_id=s.id) THEN 'partially_refunded' ELSE s.status END AS status,s.currency,s.subtotal::text,s.discount_total::text,s.tax_total::text,s.grand_total::text,s.tax_status,s.occurred_at FROM pos_sale s ORDER BY s.occurred_at DESC LIMIT 30",
'@
Replace-Exact 'backend/src/app/sales.rs' @'
    sqlx::query("INSERT INTO pos_sale(id,sale_no,idempotency_key,branch_id,cashier_id,status,subtotal,discount_total,tax_total,grand_total,tax_status,occurred_at) VALUES($1,$2,$3,$4,$5,'posted',$6::numeric,0,0,$6::numeric,$7,$8)")
'@ @'
    sqlx::query("INSERT INTO pos_sale(id,sale_no,idempotency_key,branch_id,cashier_id,status,subtotal,discount_total,tax_total,grand_total,tax_status,occurred_at,business_legal_name,business_trade_name,business_tax_id,business_address,branch_code,branch_name,branch_address,cashier_display_name) VALUES($1,$2,$3,$4,$5,'posted',$6::numeric,0,0,$6::numeric,$7,$8,(SELECT legal_name FROM business_profile WHERE is_active=TRUE),(SELECT trade_name FROM business_profile WHERE is_active=TRUE),(SELECT tax_id FROM business_profile WHERE is_active=TRUE),(SELECT concat_ws(', ',address_line,subdistrict,district,province,postal_code) FROM business_profile WHERE is_active=TRUE),(SELECT branch_code FROM branch_profile WHERE id=$4),(SELECT name FROM branch_profile WHERE id=$4),(SELECT concat_ws(', ',address_line,subdistrict,district,province,postal_code) FROM branch_profile WHERE id=$4),(SELECT display_name FROM app_user WHERE id=$5))")
'@
Replace-Exact 'backend/src/app/sales.rs' @'
        sqlx::query("INSERT INTO pos_sale_item(id,sale_id,product_id,product_unit_id,sku,product_name,entered_quantity,entered_unit_code,entered_unit_name,conversion_factor,base_quantity,base_unit_code,base_unit_name,unit_price,line_total) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8,$9,$10::numeric,$11::numeric,$12,$13,$14::numeric,$15::numeric)")
'@ @'
        sqlx::query("INSERT INTO pos_sale_item(id,sale_id,product_id,product_unit_id,sku,product_name,entered_quantity,entered_unit_code,entered_unit_name,conversion_factor,base_quantity,base_unit_code,base_unit_name,unit_price,line_total,track_stock_snapshot) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8,$9,$10::numeric,$11::numeric,$12,$13,$14::numeric,$15::numeric,$16)")
'@
Replace-Exact 'backend/src/app/sales.rs' @'
            .bind(&line.base_unit_code).bind(&line.base_unit_name).bind(&line.unit_price).bind(&line.line_total)
'@ @'
            .bind(&line.base_unit_code).bind(&line.base_unit_name).bind(&line.unit_price).bind(&line.line_total).bind(line.track_stock)
'@
