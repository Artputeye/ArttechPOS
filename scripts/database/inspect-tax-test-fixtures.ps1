$ErrorActionPreference='Continue'
$line=Get-Content -LiteralPath '.env' -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
$raw=$line.Substring('DATABASE_URL='.Length).Trim().Trim([char]34).Trim([char]39)
$b=[UriBuilder]::new([uri]$raw); $b.Path='/arttechpos_migration_clean_test'
$sql="SELECT 'business' AS kind,id::text,legal_name,is_active::text FROM business_profile UNION ALL SELECT 'branch',id::text,branch_code,is_active::text FROM branch_profile UNION ALL SELECT 'user',id::text,username,is_active::text FROM app_user WHERE username LIKE 'it-%' ORDER BY 1,3;"
& 'C:\Program Files\PostgreSQL\18\bin\psql.exe' $b.Uri.AbsoluteUri -X -A -t -F '|' -v ON_ERROR_STOP=1 -c $sql
exit $LASTEXITCODE
