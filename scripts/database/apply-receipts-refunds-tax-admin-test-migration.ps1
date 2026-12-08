$ErrorActionPreference='Continue'
$line=Get-Content -LiteralPath '.env' -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
if(-not $line){throw 'DATABASE_URL missing'}
$raw=$line.Substring('DATABASE_URL='.Length).Trim().Trim([char]34).Trim([char]39)
$b=[UriBuilder]::new([uri]$raw)
if($b.Host -notin @('localhost','127.0.0.1','::1')){throw 'Migration restricted to local PostgreSQL'}
$b.Path='/arttechpos_migration_clean_test'
$env:DATABASE_URL=$b.Uri.AbsoluteUri
$log=Join-Path $env:TEMP 'arttechpos-receipts-refunds-migration.log'
cmd.exe /d /c ('cargo clean -p arttechpos-api > "'+$log+'" 2>&1')
$cleanCode=$LASTEXITCODE
if($cleanCode -ne 0){Get-Content $log; exit $cleanCode}
cmd.exe /d /c ('cargo run --manifest-path backend/Cargo.toml --bin migrate >> "'+$log+'" 2>&1')
$code=$LASTEXITCODE
if(Test-Path $log){Get-Content -LiteralPath $log}
exit $code
