$ErrorActionPreference = 'Stop'
$line = Get-Content -LiteralPath '.env' -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
if (-not $line) { throw 'DATABASE_URL missing' }
$raw = $line.Substring('DATABASE_URL='.Length).Trim().Trim([char]34).Trim([char]39)
$b = [UriBuilder]::new([uri]$raw)
if ($b.Host -notin @('localhost','127.0.0.1','::1')) { throw 'Verification is restricted to local PostgreSQL' }
$b.Path = '/arttechpos_migration_clean_test'
$sql = "SELECT (SELECT COUNT(*) FROM _sqlx_migrations WHERE success)::text || '|' || (SELECT COUNT(*) FROM tax_configuration)::text || '|' || (SELECT vat_registration_status || ':' || tax_calculation_mode FROM tax_configuration ORDER BY version DESC LIMIT 1) || '|' || (SELECT COUNT(*) FROM pg_trigger WHERE NOT tgisinternal AND tgname='trg_tax_configuration_immutable') || '|' || (SELECT COUNT(*) FROM pos_sale WHERE tax_status='not_registered')::text;"
& 'C:\Program Files\PostgreSQL\18\bin\psql.exe' $b.Uri.AbsoluteUri -X -A -t -v ON_ERROR_STOP=1 -c $sql
exit $LASTEXITCODE
