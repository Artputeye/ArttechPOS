$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='backend/src/app/sales_adjustments.rs'
$s=[IO.File]::ReadAllText($p,$enc)
$old='    track_stock_snapshot: bool,'
if(-not $s.Contains($old)){throw 'SaleLineForAdjustment precision struct anchor missing'}
$s=$s.Replace($old,'    entered_unit_precision: i16,'+[Environment]::NewLine+'    base_unit_precision: i16,'+[Environment]::NewLine+$old)
$old='unit_price::text,line_total::text,track_stock_snapshot'
if(-not $s.Contains($old)){throw 'Sale adjustment SELECT precision anchor missing'}
$s=$s.Replace($old,'unit_price::text,line_total::text,entered_unit_precision,base_unit_precision,track_stock_snapshot')
$old='let (_already,remaining,base,refund):(String,bool,String,String)=sqlx::query_as('
if(-not $s.Contains($old)){throw 'Refund tuple precision anchor missing'}
$s=$s.Replace($old,'if !valid_decimal(&requested.quantity, line.entered_unit_precision as usize) { return Err(ApiError::invalid()); }'+[Environment]::NewLine+'        let (_already,remaining,base,refund,base_exact):(String,bool,String,String,bool)=sqlx::query_as(')
$old='($2::numeric*$4::numeric)::text,round($2::numeric*$5::numeric,2)::text"'
if(-not $s.Contains($old)){throw 'Refund SQL precision anchor missing'}
$s=$s.Replace($old,'($2::numeric*$4::numeric)::text,round($2::numeric*$5::numeric,2)::text,($2::numeric*$4::numeric)=round($2::numeric*$4::numeric,$6)"')
$old='.bind(&line.unit_price)'
if(-not $s.Contains($old)){throw 'Refund bind precision anchor missing'}
$s=$s.Replace($old,'.bind(&line.unit_price).bind(line.base_unit_precision)')
$old='if !remaining {'
if(-not $s.Contains($old)){throw 'Refund exact precision validation anchor missing'}
$s=$s.Replace($old,'if !remaining || !base_exact {')
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
