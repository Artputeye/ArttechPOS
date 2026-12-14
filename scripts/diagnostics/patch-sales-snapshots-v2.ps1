$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
function Edit([string]$p,[string]$old,[string]$new) {
 $s=[IO.File]::ReadAllText($p,$enc)
 if(-not $s.Contains($old)){throw "Not found: $p"}
 [IO.File]::WriteAllText($p,$s.Replace($old,$new),[Text.UTF8Encoding]::new($false))
}
$nl=[Environment]::NewLine
Edit 'backend/migrations/20261208000600_add_receipts_returns_tax_admin.sql' '-- Immutable receipt identity snapshots, compensating sale adjustments, and controlled tax administration.' ('-- Immutable receipt identity snapshots, compensating sale adjustments, and controlled tax administration.'+$nl+'CREATE SEQUENCE pos_sale_adjustment_number_seq;')
Edit 'backend/src/app/sales_adjustments.rs' 'base_unit_name: String, unit_price: String, track_stock_snapshot: bool,' 'base_unit_name: String, unit_price: String, line_total: String, track_stock_snapshot: bool,'
Edit 'backend/src/app/sales_adjustments.rs' 'base_unit_name,unit_price::text,track_stock_snapshot' 'base_unit_name,unit_price::text,line_total::text,track_stock_snapshot'
Edit 'backend/src/app/sales_adjustments.rs' '&line.line_total_placeholder()' '&line.line_total'
Edit 'backend/src/app/sales.rs' 'grand_total::text,tax_status,occurred_at FROM pos_sale WHERE id=$1' 's.grand_total::text,s.tax_status,s.occurred_at FROM pos_sale s WHERE s.id=$1'
$path='backend/src/app/sales.rs'
$s=[IO.File]::ReadAllText($path,$enc)
$old='sqlx::query("INSERT INTO pos_sale(id,sale_no,idempotency_key,branch_id,cashier_id,status,subtotal,discount_total,tax_total,grand_total,tax_status,occurred_at)'
$start=$s.IndexOf($old)
if($start -lt 0){throw 'POS sale header insert not found'}
$end=$s.IndexOf('")',$start)
if($end -lt 0){throw 'POS sale header SQL end not found'}
$rest=$s.Substring($start,$end-$start+2)
$rest=$rest.Replace('tax_status,occurred_at)','tax_status,occurred_at,business_legal_name,business_trade_name,business_tax_id,business_address,branch_code,branch_name,branch_address,cashier_display_name)')
$rest=$rest.Replace('$7,$8)','$7,$8,(SELECT legal_name FROM business_profile WHERE is_active=TRUE),(SELECT trade_name FROM business_profile WHERE is_active=TRUE),(SELECT tax_id FROM business_profile WHERE is_active=TRUE),(SELECT concat_ws(chr(44)||chr(32),address_line,subdistrict,district,province,postal_code) FROM business_profile WHERE is_active=TRUE),(SELECT branch_code FROM branch_profile WHERE id=$4),(SELECT name FROM branch_profile WHERE id=$4),(SELECT concat_ws(chr(44)||chr(32),address_line,subdistrict,district,province,postal_code) FROM branch_profile WHERE id=$4),(SELECT display_name FROM app_user WHERE id=$5))')
$s=$s.Substring(0,$start)+$rest+$s.Substring($end+2)
$s=$s.Replace('base_unit_name,unit_price,line_total) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8,$9,$10::numeric,$11::numeric,$12,$13,$14::numeric,$15::numeric)','base_unit_name,unit_price,line_total,track_stock_snapshot) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8,$9,$10::numeric,$11::numeric,$12,$13,$14::numeric,$15::numeric,$16)')
$s=$s.Replace('.bind(&line.base_unit_code).bind(&line.base_unit_name).bind(&line.unit_price).bind(&line.line_total)','.bind(&line.base_unit_code).bind(&line.base_unit_name).bind(&line.unit_price).bind(&line.line_total).bind(line.track_stock)')
[IO.File]::WriteAllText($path,$s,[Text.UTF8Encoding]::new($false))
