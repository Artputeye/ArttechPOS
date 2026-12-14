$ErrorActionPreference = 'Stop'
$line = Get-Content -LiteralPath '.env' | Where-Object { $_ -match '^SERENA_POSTGRES_SUPERUSER_URL=' } | Select-Object -First 1
if (-not $line) { throw 'Test database connection is not configured.' }
$url = $line.Substring('SERENA_POSTGRES_SUPERUSER_URL='.Length).Trim().Trim('"')
$builder = [System.UriBuilder]::new($url)
$builder.Path = '/arttechpos_offline_verify_test'
$target = $builder.Uri.AbsoluteUri
$database = & psql -w -d $target -Atqc 'SELECT current_database()'
if ($LASTEXITCODE -ne 0 -or $database.Trim() -ne 'arttechpos_offline_verify_test') { throw 'Refusing to inspect an unexpected database.' }
& psql -w -d $target -v ON_ERROR_STOP=1 -c 'SELECT version,description,success FROM _sqlx_migrations ORDER BY version DESC LIMIT 5'
if ($LASTEXITCODE -ne 0) { throw 'Could not inspect SQLx migration ledger.' }
