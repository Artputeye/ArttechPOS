$ErrorActionPreference = "Stop"
$root = (Get-Location).Path
$envFile = Join-Path $root ".env"
if (-not (Test-Path -LiteralPath $envFile -PathType Leaf)) { throw ".env is required" }
$line = Get-Content -LiteralPath $envFile -Encoding UTF8 | Where-Object { $_ -match "^DATABASE_URL=" } | Select-Object -First 1
if (-not $line) { throw "DATABASE_URL is missing from .env" }
$raw = $line.Substring("DATABASE_URL=".Length).Trim().Trim([char]34).Trim([char]39)
$builder = [System.UriBuilder]::new([uri]$raw)
if ($builder.Host -notin @("localhost", "127.0.0.1", "::1")) { throw "Migration is restricted to local PostgreSQL" }
$builder.Path = "/arttechpos_migration_clean_test"
$env:DATABASE_URL = $builder.Uri.AbsoluteUri
$log = Join-Path $env:TEMP "arttechpos-login-rate-limit-migration.log"
$command = "cargo clean -p arttechpos-api >> `"$log`" 2>&1 && cargo run --manifest-path backend/Cargo.toml --bin migrate >> `"$log`" 2>&1"
cmd.exe /d /c $command
$code = $LASTEXITCODE
if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log }
if ($code -ne 0) { exit $code }
Write-Output "LOGIN_RATE_LIMIT_MIGRATION_PASSED"
exit 0