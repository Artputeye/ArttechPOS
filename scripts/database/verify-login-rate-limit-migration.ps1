$ErrorActionPreference='Stop'
$line=Get-Content .env -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
$raw=$line.Substring('DATABASE_URL='.Length).Trim()
$uri=[UriBuilder]::new([uri]$raw)
if($uri.Host -notin @('localhost','127.0.0.1','::1')){throw 'not local'}
$uri.Path='/arttechpos_migration_clean_test'
$c=$uri.Uri
$parts=$c.UserInfo.Split(':',2)
$env:PGHOST=$c.Host
$env:PGPORT=$c.Port.ToString()
$env:PGUSER=[Uri]::UnescapeDataString($parts[0])
$env:PGPASSWORD=[Uri]::UnescapeDataString($parts[1])
$env:PGDATABASE='arttechpos_migration_clean_test'
$psql='C:\Program Files\PostgreSQL\18\bin\psql.exe'
& $psql -X -qAt -v ON_ERROR_STOP=1 -c 'SELECT current_database();' -c 'SELECT version, success FROM _sqlx_migrations ORDER BY version;' -c 'SELECT to_regclass(''public.auth_login_rate_limit'');' -c 'SELECT count(*) AS remaining_rate_limit_rows FROM auth_login_rate_limit;'
if($LASTEXITCODE -ne 0){throw 'verification query failed'}
Remove-Item Env:PGPASSWORD -ErrorAction SilentlyContinue