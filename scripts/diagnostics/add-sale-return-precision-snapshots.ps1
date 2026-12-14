$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='backend/src/app/sales.rs'
$s=[IO.File]::ReadAllText($p,$enc)
function Rep([string]$old,[string]$new) { if(-not $script:s.Contains($old)){throw 'Sales precision patch anchor not found'}; $script:s=$script:s.Replace($old,$new) }
Rep '            unit_price: row.unit_price,' '            unit_precision: row.unit_precision,'+[Environment]::NewLine+'            base_precision: row.base_precision,'+[Environment]::NewLine+'            unit_price: row.unit_price,'
Rep 'unit_price,line_total,track_stock_snapshot) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8,$9,$10::numeric,$11::numeric,$12,$13,$14::numeric,$15::numeric,$16)' 'unit_price,line_total,track_stock_snapshot,entered_unit_precision,base_unit_precision) VALUES($1,$2,$3,$4,$5,$6,$7::numeric,$8,$9,$10::numeric,$11::numeric,$12,$13,$14::numeric,$15::numeric,$16,$17,$18)'
Rep '.bind(&line.unit_price).bind(&line.line_total).bind(line.track_stock)' '.bind(&line.unit_price).bind(&line.line_total).bind(line.track_stock).bind(line.unit_precision).bind(line.base_precision)'
Rep '    unit_price: String,'+[Environment]::NewLine+'    line_total: String,' '    unit_precision: i16,'+[Environment]::NewLine+'    base_precision: i16,'+[Environment]::NewLine+'    unit_price: String,'+[Environment]::NewLine+'    line_total: String,'
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
$p='backend/src/app/sales_adjustments.rs'
$s=[IO.File]::ReadAllText($p,$enc)
function Rep2([string]$old,[string]$new) { if(-not $script:s.Contains($old)){throw 'Refund precision patch anchor not found'}; $script:s=$script:s.Replace($old,$new) }
Rep2 '    unit_price: String,'+[Environment]::NewLine+'    line_total: String,'+[Environment]::NewLine+'    track_stock_snapshot: bool,' '    unit_price: String,'+[Environment]::NewLine+'    line_total: String,'+[Environment]::NewLine+'    entered_unit_precision: i16,'+[Environment]::NewLine+'    base_unit_precision: i16,'+[Environment]::NewLine+'    track_stock_snapshot: bool,'
Rep2 'unit_price::text,line_total::text,track_stock_snapshot' 'unit_price::text,line_total::text,entered_unit_precision,base_unit_precision,track_stock_snapshot'
Rep2 'if !valid_decimal(&requested.quantity, 4) {' 'if !valid_decimal(&requested.quantity, 4) {'
Rep2 '        let (_already, remaining, base, refund): (String, bool, String, String) = sqlx::query_as(' '        if !valid_decimal(&requested.quantity, line.entered_unit_precision as usize) { return Err(ApiError::invalid()); }'+[Environment]::NewLine+'        let (_already, remaining, base, refund, base_exact): (String, bool, String, String, bool) = sqlx::query_as('
Rep2 '             ($2::numeric*$4::numeric)::text,round($2::numeric*$5::numeric,2)::text"' '             ($2::numeric*$4::numeric)::text,round($2::numeric*$5::numeric,2)::text,($2::numeric*$4::numeric)=round($2::numeric*$4::numeric,$6)"'
Rep2 '.bind(&line.unit_price)' '.bind(&line.unit_price).bind(line.base_unit_precision)'
Rep2 '        if !remaining {' '        if !remaining || !base_exact {'
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
