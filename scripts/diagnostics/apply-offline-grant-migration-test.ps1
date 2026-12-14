$ErrorActionPreference = 'Stop'
$env:PGCONNECT_TIMEOUT = '5'
$envFile = Join-Path (Get-Location) '.env'
if (-not (Test-Path -LiteralPath $envFile)) { throw 'Project .env is missing; refusing to choose a database.' }
$line = Get-Content -LiteralPath $envFile | Where-Object { $_ -match '^SERENA_POSTGRES_SUPERUSER_URL=' } | Select-Object -First 1
if (-not $line) { throw 'SERENA_POSTGRES_SUPERUSER_URL is not configured.' }
$url = $line.Substring('SERENA_POSTGRES_SUPERUSER_URL='.Length).Trim().Trim('"')
$targetBuilder = [System.UriBuilder]::new($url)
$targetBuilder.Path = '/arttechpos_offline_verify_test'
$targetUrl = $targetBuilder.Uri.AbsoluteUri
$dbName = & psql -w -d $targetUrl -Atqc 'SELECT current_database()'
if ($LASTEXITCODE -ne 0) { throw 'Could not identify the target database.' }
if ($dbName.Trim() -ne 'arttechpos_offline_verify_test') { throw "Refusing migration against unexpected database: $($dbName.Trim())" }
$migration = Join-Path (Get-Location) 'backend/migrations/20261209000100_add_offline_authorization_grants.sql'
& psql -w -d $targetUrl -v ON_ERROR_STOP=1 -f $migration
if ($LASTEXITCODE -ne 0) { throw 'Offline authorization grant migration failed.' }
$count = & psql -w -d $targetUrl -Atqc "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema='public' AND table_name='offline_authorization_grant'"
if ($LASTEXITCODE -ne 0 -or $count.Trim() -ne '1') { throw 'Migration verification failed.' }
Write-Output "Migration applied and verified in $($dbName.Trim())."


