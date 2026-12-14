$ErrorActionPreference = 'Stop'
$line = Get-Content -LiteralPath '.env' | Where-Object { $_ -match '^SERENA_POSTGRES_SUPERUSER_URL=' } | Select-Object -First 1
$url = $line.Substring('SERENA_POSTGRES_SUPERUSER_URL='.Length).Trim().Trim('"')
$b = [System.UriBuilder]::new($url); $b.Path = '/arttechpos_offline_verify_test'
& psql -w -d $b.Uri.AbsoluteUri -v ON_ERROR_STOP=1 -c "SELECT column_name,data_type FROM information_schema.columns WHERE table_name='_sqlx_migrations' ORDER BY ordinal_position"
if ($LASTEXITCODE -ne 0) { throw 'Could not inspect migration ledger schema.' }
