$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='backend/src/app/sales.rs'
$s=[IO.File]::ReadAllText($p,$enc)
$start=$s.IndexOf('struct PendingLine {')
if($start -lt 0){throw 'PendingLine struct missing'}
$end=$s.IndexOf(([string][char]10+'}'),$start)
if($end -lt 0){throw 'PendingLine struct end missing'}
$end+=2
$new=@'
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
'@
$s=$s.Substring(0,$start)+$new+$s.Substring($end)
$needle='            base_precision: row.base_precision,'
if(-not $s.Contains($needle)){throw 'PendingLine base precision assignment missing'}
$s=$s.Replace($needle,$needle+[Environment]::NewLine+'            unit_price: row.unit_price,')
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
