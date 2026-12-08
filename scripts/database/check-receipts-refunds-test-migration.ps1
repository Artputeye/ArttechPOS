$ErrorActionPreference='Continue'
$line=Get-Content -LiteralPath '.env' -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
$raw=$line.Substring('DATABASE_URL='.Length).Trim().Trim([char]34).Trim([char]39)
$b=[UriBuilder]::new([uri]$raw); $b.Path='/arttechpos_migration_clean_test'
$sql="SELECT version,description,success FROM _sqlx_migrations ORDER BY version; SELECT to_regclass('public.pos_sale_adjustment') AS adjustment_table, to_regclass('public.tax_configuration') AS tax_table;"
& 'C:\Program Files\PostgreSQL\18\bin\psql.exe' $b.Uri.AbsoluteUri -X -A -t -F '|' -v ON_ERROR_STOP=1 -c $sql
exit $LASTEXITCODE
