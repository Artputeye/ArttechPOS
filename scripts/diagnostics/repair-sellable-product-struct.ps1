$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='backend/src/app/sales.rs'
$s=[IO.File]::ReadAllText($p,$enc)
$start=$s.IndexOf('struct SellableProduct {')
if($start -lt 0){throw 'SellableProduct struct missing'}
$end=$s.IndexOf(([string][char]10+'}'),$start)
if($end -lt 0){throw 'SellableProduct struct end missing'}
$end+=2
$new=@'
struct SellableProduct {
    product_id: Uuid,
    product_unit_id: Uuid,
    sku: String,
    product_name: String,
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
    track_stock: bool,
}
'@
$s=$s.Substring(0,$start)+$new+$s.Substring($end)
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
