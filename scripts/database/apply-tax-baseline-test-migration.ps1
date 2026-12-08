$ErrorActionPreference = 'Continue'
$line = Get-Content -LiteralPath '.env' -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
if (-not $line) { throw 'DATABASE_URL missing from .env' }
$raw = $line.Substring('DATABASE_URL='.Length).Trim().Trim([char]34).Trim([char]39)
$builder = [UriBuilder]::new([uri]$raw)
if ($builder.Host -notin @('localhost','127.0.0.1','::1')) { throw 'Migration validation is restricted to local PostgreSQL' }
$builder.Path = '/arttechpos_migration_clean_test'
$env:DATABASE_URL = $builder.Uri.AbsoluteUri
& cargo clean --manifest-path backend/Cargo.toml -p arttechpos-api 2>&1 | ForEach-Object { $_.ToString() }
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
& cargo run --manifest-path backend/Cargo.toml --bin migrate 2>&1 | ForEach-Object { $_.ToString() }
exit $LASTEXITCODE
