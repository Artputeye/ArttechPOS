[CmdletBinding()]
param()
$ErrorActionPreference = "Stop"
$envFile = Join-Path (Get-Location).Path ".env"
if (-not (Test-Path -LiteralPath $envFile -PathType Leaf)) { throw ".env is required for the isolated integration test" }
$line = Get-Content -LiteralPath $envFile -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
if (-not $line) { throw "DATABASE_URL is missing from .env" }
$rawUrl = $line.Substring("DATABASE_URL=".Length).Trim().Trim('"').Trim("'")
$builder = [System.UriBuilder]::new([uri]$rawUrl)
if ($builder.Host -notin @("localhost", "127.0.0.1", "::1")) { throw "Integration tests are restricted to a local PostgreSQL instance" }
$builder.Path = "/arttechpos_migration_clean_test"
$env:ARTTECHPOS_TEST_DATABASE_URL = $builder.Uri.AbsoluteUri
$log = Join-Path $env:TEMP "arttechpos-auth-test-$PID.log"
$command = 'cargo test --workspace -- --nocapture > "' + $log + '" 2>&1'
cmd.exe /d /c $command
$testExitCode = $LASTEXITCODE
if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log }
exit $testExitCode
