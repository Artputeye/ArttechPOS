$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$p='backend/src/app/sales_adjustments.rs'
$s=[IO.File]::ReadAllText($p,$enc)
$s=$s.Replace('use serde::{Deserialize, Serialize};','use serde::{Deserialize, Serialize};'+[Environment]::NewLine+'use std::collections::HashSet;')
$needle='    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;'
# formatted source may differ in two handlers; replace every occurrence by adding advisory lock, but body key names differ same.
$replacement=$needle+[Environment]::NewLine+'    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1::text,0))")'+[Environment]::NewLine+'        .bind(input.idempotency_key).execute(&mut *tx).await.map_err(|_| ApiError::internal())?;'
$count=([regex]::Matches($s,[regex]::Escape($needle))).Count
if($count -ne 2){throw "Expected two adjustment transactions, found $count"}
$s=$s.Replace($needle,$replacement)
$needle='    let mut lines_to_return = Vec::new();'
if(-not $s.Contains($needle)){$needle='    let mut lines_to_return=Vec::new();'}
if(-not $s.Contains($needle)){throw 'refund lines vector not found'}
$replacement='    let mut lines_to_return = Vec::new();'+[Environment]::NewLine+'    let mut seen_sale_items = HashSet::new();'
$s=$s.Replace($needle,$replacement)
$needle='    for requested in &input.lines {'
$replacement=$needle+[Environment]::NewLine+'        if !seen_sale_items.insert(requested.sale_item_id) { return Err(ApiError::invalid()); }'
if(-not $s.Contains($needle)){throw 'refund request loop not found'}
$s=$s.Replace($needle,$replacement)
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
