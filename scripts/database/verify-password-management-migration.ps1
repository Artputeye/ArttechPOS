$ErrorActionPreference = 'Stop'
$envFile = Join-Path (Get-Location).Path '.env'
$line = Get-Content -LiteralPath $envFile -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
if (-not $line) { throw 'DATABASE_URL is missing from .env' }
$raw = $line.Substring('DATABASE_URL='.Length).Trim().Trim([char]34).Trim([char]39)
$uri = [UriBuilder]::new([uri]$raw)
if ($uri.Host -notin @('localhost', '127.0.0.1', '::1')) { throw 'Verification is restricted to local PostgreSQL' }
$uri.Path = '/arttechpos_migration_clean_test'
$c = $uri.Uri
$parts = $c.UserInfo.Split(':', 2)
$env:PGHOST = $c.Host
$env:PGPORT = $c.Port.ToString()
$env:PGUSER = [Uri]::UnescapeDataString($parts[0])
$env:PGPASSWORD = [Uri]::UnescapeDataString($parts[1])
$env:PGDATABASE = 'arttechpos_migration_clean_test'
$psql = 'C:\Program Files\PostgreSQL\18\bin\psql.exe'
& $psql -X -qAt -v ON_ERROR_STOP=1 -c 'SELECT current_database();' -c "SELECT version, success FROM _sqlx_migrations WHERE version IN (20261207000300, 20261207000400) ORDER BY version;" -c "SELECT column_name FROM information_schema.columns WHERE table_name='app_user' AND column_name='password_reset_required';" -c "SELECT r.code, p.code FROM role r JOIN role_permission rp ON rp.role_id=r.id JOIN permission p ON p.id=rp.permission_id WHERE r.code='manager' AND p.code='users.password.reset';"
$code = $LASTEXITCODE
Remove-Item Env:PGPASSWORD -ErrorAction SilentlyContinue
if ($code -ne 0) { throw 'Password management migration verification failed' }
