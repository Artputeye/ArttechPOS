$ErrorActionPreference = 'Stop'
$line = Get-Content -LiteralPath '.env' | Where-Object { $_ -match '^SERENA_POSTGRES_SUPERUSER_URL=' } | Select-Object -First 1
if (-not $line) { throw 'Test database connection is not configured.' }
$url = $line.Substring('SERENA_POSTGRES_SUPERUSER_URL='.Length).Trim().Trim('"')
$b = [System.UriBuilder]::new($url); $b.Path = '/arttechpos_offline_verify_test'; $target = $b.Uri.AbsoluteUri
$db = & psql -w -d $target -Atqc 'SELECT current_database()'
if ($LASTEXITCODE -ne 0 -or $db.Trim() -ne 'arttechpos_offline_verify_test') { throw 'Refusing migration ledger update outside the isolated verification database.' }
$file = Join-Path (Get-Location) 'backend/migrations/20261209000200_add_offline_sale_ingestion.sql'
$hash = (Get-FileHash -LiteralPath $file -Algorithm SHA384).Hash.ToLowerInvariant()
$sql = "INSERT INTO _sqlx_migrations(version,description,success,checksum,execution_time) SELECT 20261209000200,'add_offline_sale_ingestion',TRUE,decode('$hash','hex'),0 WHERE NOT EXISTS (SELECT 1 FROM _sqlx_migrations WHERE version=20261209000200)"
& psql -w -d $target -v ON_ERROR_STOP=1 -c $sql
if ($LASTEXITCODE -ne 0) { throw 'Could not register the already-applied migration in SQLx ledger.' }
$check = & psql -w -d $target -Atqc "SELECT success AND checksum=decode('$hash','hex') FROM _sqlx_migrations WHERE version=20261209000200 AND description='add_offline_sale_ingestion'"
if ($LASTEXITCODE -ne 0 -or $check.Trim() -ne 't') { throw 'SQLx migration ledger checksum verification failed.' }
Write-Output 'SQLx migration ledger entry and SHA-384 checksum verified in arttechpos_offline_verify_test.'
