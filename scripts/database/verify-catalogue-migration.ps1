$ErrorActionPreference = "Stop"
$line = Get-Content -LiteralPath ".env" -Encoding UTF8 | Where-Object { $_ -match "^DATABASE_URL=" } | Select-Object -First 1
if (-not $line) { throw "DATABASE_URL missing" }
$raw = $line.Substring("DATABASE_URL=".Length).Trim().Trim([char]34).Trim([char]39)
$builder = [UriBuilder]::new([uri]$raw)
if ($builder.Host -notin @("localhost", "127.0.0.1", "::1")) { throw "Verification is restricted to local PostgreSQL" }
$builder.Path = "/arttechpos_migration_clean_test"
$query = "SELECT (SELECT COUNT(*) FROM _sqlx_migrations WHERE success)::text || '|' || (SELECT COUNT(*) FROM permission)::text || '|' || (SELECT COUNT(*) FROM role_permission rp JOIN role r ON r.id=rp.role_id JOIN permission p ON p.id=rp.permission_id WHERE r.code='manager' AND p.code IN ('catalogue.read','catalogue.manage','inventory.read','inventory.manage'))::text || '|' || (SELECT COUNT(*) FROM role_permission rp JOIN role r ON r.id=rp.role_id JOIN permission p ON p.id=rp.permission_id WHERE r.code='cashier' AND p.code IN ('catalogue.read','inventory.read'))::text || '|' || (SELECT COUNT(*) FROM unit)::text || '|' || (SELECT COUNT(*) FROM information_schema.tables WHERE table_schema='public' AND table_type='BASE TABLE')::text || '|' || (SELECT COUNT(*) FROM pg_trigger WHERE NOT tgisinternal AND tgname IN ('trg_audit_log_immutable','trg_stock_movement_immutable','trg_stock_receipt_immutable','trg_stock_receipt_item_immutable','trg_posted_stock_adjustment_item_immutable','trg_posted_stock_adjustment_immutable'))::text || '|' || (SELECT COUNT(*) FROM stock_receipt)::text || '|' || (SELECT COUNT(*) FROM stock_adjustment)::text;"
$psql = "C:\Program Files\PostgreSQL\18\bin\psql.exe"
& $psql $builder.Uri.AbsoluteUri -X -A -t -v ON_ERROR_STOP=1 -c $query
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
