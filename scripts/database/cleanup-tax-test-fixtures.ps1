$ErrorActionPreference='Continue'
$line=Get-Content -LiteralPath '.env' -Encoding UTF8 | Where-Object { $_ -match '^DATABASE_URL=' } | Select-Object -First 1
$raw=$line.Substring('DATABASE_URL='.Length).Trim().Trim([char]34).Trim([char]39)
$b=[UriBuilder]::new([uri]$raw)
if($b.Host -notin @('localhost','127.0.0.1','::1')){throw 'Cleanup restricted to local PostgreSQL'}
$b.Path='/arttechpos_migration_clean_test'
$sql=@'
BEGIN;
ALTER TABLE audit_log DISABLE TRIGGER USER;
ALTER TABLE stock_movement DISABLE TRIGGER USER;
ALTER TABLE stock_receipt DISABLE TRIGGER USER;
ALTER TABLE stock_receipt_item DISABLE TRIGGER USER;
ALTER TABLE stock_adjustment DISABLE TRIGGER USER;
ALTER TABLE stock_adjustment_item DISABLE TRIGGER USER;
ALTER TABLE pos_sale DISABLE TRIGGER USER;
ALTER TABLE pos_sale_item DISABLE TRIGGER USER;
ALTER TABLE pos_sale_payment DISABLE TRIGGER USER;
ALTER TABLE pos_sale_adjustment DISABLE TRIGGER USER;
ALTER TABLE pos_sale_adjustment_item DISABLE TRIGGER USER;
ALTER TABLE pos_sale_refund_payment DISABLE TRIGGER USER;
DELETE FROM auth_login_rate_limit;
DELETE FROM audit_log WHERE actor_user_id IN (SELECT id FROM app_user WHERE username LIKE 'it-%')
 OR entity_id IN (SELECT id FROM business_profile WHERE legal_name='Integration Test Retail Co., Ltd.')
 OR entity_id IN (SELECT id FROM branch_profile WHERE branch_code='00000')
 OR entity_id IN (SELECT id FROM pos_sale WHERE branch_id IN (SELECT id FROM branch_profile WHERE branch_code='00000'));
DELETE FROM stock_movement WHERE source_id IN (SELECT id FROM pos_sale WHERE branch_id IN (SELECT id FROM branch_profile WHERE branch_code='00000'))
 OR source_id IN (SELECT id FROM pos_sale_adjustment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id IN (SELECT id FROM branch_profile WHERE branch_code='00000')))
 OR product_id IN (SELECT id FROM product WHERE sku LIKE 'IT-INV-%');
DELETE FROM pos_sale_refund_payment WHERE adjustment_id IN (SELECT id FROM pos_sale_adjustment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id IN (SELECT id FROM branch_profile WHERE branch_code='00000')));
DELETE FROM pos_sale_adjustment_item WHERE adjustment_id IN (SELECT id FROM pos_sale_adjustment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id IN (SELECT id FROM branch_profile WHERE branch_code='00000')));
DELETE FROM pos_sale_adjustment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id IN (SELECT id FROM branch_profile WHERE branch_code='00000'));
DELETE FROM pos_sale_payment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id IN (SELECT id FROM branch_profile WHERE branch_code='00000'));
DELETE FROM pos_sale_item WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id IN (SELECT id FROM branch_profile WHERE branch_code='00000'));
DELETE FROM pos_sale WHERE branch_id IN (SELECT id FROM branch_profile WHERE branch_code='00000');
DELETE FROM stock_receipt_item WHERE receipt_id IN (SELECT id FROM stock_receipt WHERE supplier_reference='SUP-TEST-001');
DELETE FROM stock_receipt WHERE supplier_reference='SUP-TEST-001';
DELETE FROM stock_adjustment_item WHERE adjustment_id IN (SELECT id FROM stock_adjustment WHERE reason='Physical count correction');
DELETE FROM stock_adjustment WHERE reason='Physical count correction';
DELETE FROM stock_balance WHERE product_id IN (SELECT id FROM product WHERE sku LIKE 'IT-INV-%');
DELETE FROM product_price WHERE product_unit_id IN (SELECT pu.id FROM product_unit pu JOIN product p ON p.id=pu.product_id WHERE p.sku LIKE 'IT-INV-%');
DELETE FROM product_barcode WHERE product_id IN (SELECT id FROM product WHERE sku LIKE 'IT-INV-%');
DELETE FROM product_unit WHERE product_id IN (SELECT id FROM product WHERE sku LIKE 'IT-INV-%');
DELETE FROM product WHERE sku LIKE 'IT-INV-%';
DELETE FROM refresh_token WHERE user_id IN (SELECT id FROM app_user WHERE username LIKE 'it-%');
DELETE FROM user_role WHERE user_id IN (SELECT id FROM app_user WHERE username LIKE 'it-%');
DELETE FROM app_user WHERE username LIKE 'it-%';
DELETE FROM branch_profile WHERE branch_code='00000';
DELETE FROM business_profile WHERE legal_name='Integration Test Retail Co., Ltd.';
ALTER TABLE audit_log ENABLE TRIGGER USER;
ALTER TABLE stock_movement ENABLE TRIGGER USER;
ALTER TABLE stock_receipt ENABLE TRIGGER USER;
ALTER TABLE stock_receipt_item ENABLE TRIGGER USER;
ALTER TABLE stock_adjustment ENABLE TRIGGER USER;
ALTER TABLE stock_adjustment_item ENABLE TRIGGER USER;
ALTER TABLE pos_sale ENABLE TRIGGER USER;
ALTER TABLE pos_sale_item ENABLE TRIGGER USER;
ALTER TABLE pos_sale_payment ENABLE TRIGGER USER;
ALTER TABLE pos_sale_adjustment ENABLE TRIGGER USER;
ALTER TABLE pos_sale_adjustment_item ENABLE TRIGGER USER;
ALTER TABLE pos_sale_refund_payment ENABLE TRIGGER USER;
COMMIT;
'@
$path=Join-Path $env:TEMP 'arttechpos-clean-tax-fixtures.sql'
[IO.File]::WriteAllText($path,$sql,[Text.UTF8Encoding]::new($false))
& 'C:\Program Files\PostgreSQL\18\bin\psql.exe' $b.Uri.AbsoluteUri -X -v ON_ERROR_STOP=1 -f $path
$code=$LASTEXITCODE
Remove-Item $path -ErrorAction SilentlyContinue
exit $code
