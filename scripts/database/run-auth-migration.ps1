$ErrorActionPreference = 'Stop'
$root = 'D:\@Project\ArttechPOS'
Set-Location -LiteralPath $root
$line = Get-Content -LiteralPath '.env' -Encoding UTF8 |
    Where-Object { $_ -match '^\s*DATABASE_URL=' } |
    Select-Object -Last 1
if (-not $line) { throw 'DATABASE_URL missing from local .env' }
$raw = ($line -replace '^\s*DATABASE_URL\s*=\s*', '').Trim().Trim("'").Trim('"')
$uri = [Uri]$raw
$builder = [UriBuilder]::new($uri)
$builder.Path = '/arttechpos_migration_clean_test'
$env:DATABASE_URL = $builder.Uri.AbsoluteUri

$cargo = (Get-Command cargo.exe -ErrorAction Stop).Source
$stdout = Join-Path $env:TEMP 'arttechpos-auth-migration.out'
$stderr = Join-Path $env:TEMP 'arttechpos-auth-migration.err'
$process = Start-Process -FilePath $cargo -ArgumentList @('run','--manifest-path','backend/Cargo.toml','--bin','migrate') -WorkingDirectory $root -Wait -PassThru -NoNewWindow -RedirectStandardOutput $stdout -RedirectStandardError $stderr
if (Test-Path $stdout) { Get-Content $stdout }
if (Test-Path $stderr) { Get-Content $stderr }
if ($process.ExitCode -ne 0) { exit $process.ExitCode }

$credentials = $uri.UserInfo.Split(':', 2)
$env:PGHOST = $uri.Host
if ($uri.IsDefaultPort) { $env:PGPORT = '5432' } else { $env:PGPORT = $uri.Port.ToString() }
$env:PGUSER = [Uri]::UnescapeDataString($credentials[0])
$env:PGPASSWORD = [Uri]::UnescapeDataString($credentials[1])
$env:PGDATABASE = 'arttechpos_migration_clean_test'
$psql = 'C:\Program Files\PostgreSQL\18\bin\psql.exe'
$query = "SELECT 'migrations=' || count(*) || ';successful=' || count(*) FILTER (WHERE success) FROM _sqlx_migrations; SELECT 'refresh_family_column=' || count(*) FROM information_schema.columns WHERE table_schema='public' AND table_name='refresh_token' AND column_name='family_id'; SELECT 'family_index=' || count(*) FROM pg_indexes WHERE schemaname='public' AND tablename='refresh_token' AND indexname='ix_refresh_token_family_id';"
$result = & $psql -X -qAt -v ON_ERROR_STOP=1 -c $query
if ($LASTEXITCODE -ne 0) { throw 'Authentication migration verification failed' }
$result
Remove-Item Env:PGPASSWORD -ErrorAction SilentlyContinue
Remove-Item Env:DATABASE_URL -ErrorAction SilentlyContinue
Write-Output 'AUTH_MIGRATION_VALIDATION_PASSED'
