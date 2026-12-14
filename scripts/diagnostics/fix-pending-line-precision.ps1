$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='backend/src/app/sales.rs'
$s=[IO.File]::ReadAllText($p,$enc)
$s=[regex]::Replace($s,'struct PendingLine \{.*?\n\}',@'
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
    line_total: String,
    track_stock: bool,
}
'@,1)
$old='            unit_precision: row.unit_precision,'
if(-not $s.Contains($old)){throw 'pending line unit precision not found'}
$s=$s.Replace($old,$old+[Environment]::NewLine+'            base_precision: row.base_precision,')
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
