$ErrorActionPreference='Continue'
$line=Get-Content -LiteralPath '.env' -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
$raw=$line.Substring('DATABASE_URL='.Length).Trim().Trim([char]34).Trim([char]39)
$b=[UriBuilder]::new([uri]$raw); $b.Path='/arttechpos_migration_clean_test'
& 'C:\Program Files\PostgreSQL\18\bin\psql.exe' $b.Uri.AbsoluteUri -X -A -t -F '|' -c "SELECT id,code,name FROM unit WHERE id IN ('00000000-0000-4000-8000-000000000202','00000000-0000-4000-8000-000000000203');"
exit $LASTEXITCODE
