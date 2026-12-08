$ErrorActionPreference='Stop'
$line=Get-Content -LiteralPath '.env' -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
if(-not $line){throw 'DATABASE_URL missing'}
$raw=$line.Substring('DATABASE_URL='.Length).Trim().Trim([char]34).Trim([char]39)
$b=[UriBuilder]::new([uri]$raw)
if($b.Host -notin @('localhost','127.0.0.1','::1')){throw 'Local DB only'}
$b.Path='/arttechpos_migration_clean_test'
$q="SELECT (SELECT COUNT(*) FROM _sqlx_migrations WHERE success), (SELECT COUNT(*) FROM _sqlx_migrations), (SELECT COUNT(*) FROM permission WHERE code IN ('business.read','business.update')), (SELECT COUNT(*) FROM role_permission rp JOIN role r ON r.id=rp.role_id JOIN permission p ON p.id=rp.permission_id WHERE r.code='manager' AND p.code IN ('business.read','business.update')), (SELECT COUNT(*) FROM business_profile WHERE is_active), (SELECT COUNT(*) FROM branch_profile WHERE is_active), (SELECT COUNT(*) FROM permission)"
& 'C:\Program Files\PostgreSQL\18\bin\psql.exe' $b.Uri.AbsoluteUri -Atc $q
