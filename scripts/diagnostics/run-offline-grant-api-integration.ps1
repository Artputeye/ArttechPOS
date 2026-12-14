$ErrorActionPreference = 'Stop'
$line = Get-Content .env | Where-Object { $_ -match '^SERENA_POSTGRES_SUPERUSER_URL=' } | Select-Object -First 1
if (-not $line) { throw 'Project admin URL missing.' }
$u = $line.Substring($line.IndexOf('=') + 1).Trim().Trim('"').Trim("'")
$b = New-Object System.UriBuilder($u)
$b.Path = '/arttechpos_offline_verify_test'
$env:ARTTECHPOS_TEST_DATABASE_URL = $b.Uri.AbsoluteUri
$env:PGDATABASE = $env:ARTTECHPOS_TEST_DATABASE_URL
$q = "SELECT current_database() || '|' || r.rolsuper::text || '|' || (EXISTS(SELECT 1 FROM app_user WHERE username NOT LIKE 'it-%'))::text || '|' || (EXISTS(SELECT 1 FROM business_profile WHERE trade_name NOT IN ('Integration Shop','Updated Integration Shop')))::text || '|' || (EXISTS(SELECT 1 FROM branch_profile WHERE name NOT IN ('Head Office')))::text FROM pg_roles r WHERE r.rolname=current_user"
$p = & psql -w -d $env:ARTTECHPOS_TEST_DATABASE_URL -Atc $q 2>$null
if ($LASTEXITCODE -ne 0 -or [string]$p -ne 'arttechpos_offline_verify_test|true|false|false|false') { throw 'Read-only preflight refused: test DB, superuser, or fixture guard did not match.' }
& cmd.exe /d /c 'cd /d D:\@Project\ArttechPOS\backend && cargo test --workspace postgres_authentication_and_rbac_integration -- --nocapture > "%TEMP%\arttechpos-offline-grant-api-integration.log" 2>&1'
$rc = $LASTEXITCODE
Get-Content (Join-Path $env:TEMP 'arttechpos-offline-grant-api-integration.log')
if ($rc -ne 0) { exit $rc }
Write-Output 'Verified isolated test DB and PostgreSQL superuser; API integration test completed.'
exit 0
