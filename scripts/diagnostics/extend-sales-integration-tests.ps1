$ErrorActionPreference='Stop'
$enc=[Text.Encoding]::UTF8
$nl=[char]10
$p='backend/src/app/integration_tests.rs'
$s=[IO.File]::ReadAllText($p,$enc).Replace([Environment]::NewLine,$nl)
function Rep([string]$old,[string]$new) {
 if(-not $script:s.Contains($old)){throw 'Integration test patch anchor not found'}
 $script:s=$script:s.Replace($old,$new)
}
Rep '.nest("/api/v1/sales", super::sales::router())' ('.nest("/api/v1/sales", super::sales::router().merge(super::sales_adjustments::router()))'+$nl+'            .nest("/api/v1/tax", super::tax::router())')
$anchor='        assert_eq!(cashier_inventory.status(), StatusCode::OK, "Cashier can read stock balances");'
$tax=$anchor+$nl+'        let manager_tax = get_json_auth(&app, "/api/v1/tax/", &access).await;'+$nl+'        assert_eq!(manager_tax.status(), StatusCode::OK, "Manager can read tax configuration");'+$nl+'        assert_eq!(json_body(manager_tax).await?["vat_registration_status"], "not_registered");'+$nl+'        let cashier_tax = get_json_auth(&app, "/api/v1/tax/", &cashier_access).await;'+$nl+'        assert_eq!(cashier_tax.status(), StatusCode::FORBIDDEN, "Cashier cannot manage tax registration");'
Rep $anchor $tax
Rep '        pos_sale_ids.push(Uuid::parse_str(cashier_sale_body["sale"]["id"].as_str().unwrap())?);' '        let cashier_sale_id = Uuid::parse_str(cashier_sale_body["sale"]["id"].as_str().unwrap())?;'+$nl+'        pos_sale_ids.push(cashier_sale_id);'
$anchor='        assert_eq!(negative_balance.parse::<f64>()?, -31.0);'
$extra=@'
        let receipt = get_json_auth(&app, &format!("/api/v1/sales/{}", sale_id), &access).await;
        assert_eq!(receipt.status(), StatusCode::OK, "Manager can retrieve the immutable receipt detail");
        let receipt_body = json_body(receipt).await?;
        assert_eq!(receipt_body["identity"]["business_legal_name"], "Integration Test Retail Co., Ltd.");
        assert_eq!(receipt_body["sale"]["tax_status"], "not_registered");
        assert_eq!(receipt_body["lines"].as_array().unwrap().len(), 2);
        let cashier_refund_denied = post_json_auth(
            &app,
            &format!("/api/v1/sales/{}/void", cashier_sale_id),
            json!({"idempotency_key":Uuid::new_v4(),"reason":"Cashier must not void sales","refund_method":"cash"}),
            &cashier_access,
        ).await;
        assert_eq!(cashier_refund_denied.status(), StatusCode::FORBIDDEN, "Cashier cannot void or refund sales");
        let bottle_sale_item: Uuid = sqlx::query_scalar(
            "SELECT id FROM pos_sale_item WHERE sale_id=$1 AND entered_unit_code='btl' ORDER BY created_at,id LIMIT 1"
        ).bind(sale_id).fetch_one(&pool).await?;
        let case_sale_item: Uuid = sqlx::query_scalar(
            "SELECT id FROM pos_sale_item WHERE sale_id=$1 AND entered_unit_code='case' ORDER BY created_at,id LIMIT 1"
        ).bind(sale_id).fetch_one(&pool).await?;
        let first_refund_key = Uuid::new_v4();
        let first_refund = post_json_auth(
            &app,
            &format!("/api/v1/sales/{}/refund", sale_id),
            json!({"idempotency_key":first_refund_key,"reason":"Customer returned one bottle","refund_method":"cash","lines":[{"sale_item_id":bottle_sale_item,"quantity":"1"}]}),
            &access,
        ).await;
        assert_eq!(first_refund.status(), StatusCode::OK, "Manager can record a partial item return");
        let first_refund_body = json_body(first_refund).await?;
        assert_eq!(first_refund_body["sale"]["status"], "partially_refunded");
        let after_partial_return: String = sqlx::query_scalar("SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1")
            .bind(inventory_product_id.unwrap()).fetch_one(&pool).await?;
        assert_eq!(after_partial_return.parse::<f64>()?, -30.0);
        let refund_replay = post_json_auth(
            &app,
            &format!("/api/v1/sales/{}/refund", sale_id),
            json!({"idempotency_key":first_refund_key,"reason":"Customer returned one bottle","refund_method":"cash","lines":[{"sale_item_id":bottle_sale_item,"quantity":"1"}]}),
            &access,
        ).await;
        assert_eq!(refund_replay.status(), StatusCode::OK, "Retrying the same refund is idempotent");
        let second_refund = post_json_auth(
            &app,
            &format!("/api/v1/sales/{}/refund", sale_id),
            json!({"idempotency_key":Uuid::new_v4(),"reason":"Customer returned remaining goods","refund_method":"bank_transfer","lines":[{"sale_item_id":bottle_sale_item,"quantity":"1"},{"sale_item_id":case_sale_item,"quantity":"1"}]}),
            &access,
        ).await;
        assert_eq!(second_refund.status(), StatusCode::OK);
        let second_refund_body = json_body(second_refund).await?;
        assert_eq!(second_refund_body["sale"]["status"], "refunded");
        let over_refund = post_json_auth(
            &app,
            &format!("/api/v1/sales/{}/refund", sale_id),
            json!({"idempotency_key":Uuid::new_v4(),"reason":"Attempt to return too many units","refund_method":"cash","lines":[{"sale_item_id":bottle_sale_item,"quantity":"1"}]}),
            &access,
        ).await;
        assert_eq!(over_refund.status(), StatusCode::CONFLICT, "A returned quantity cannot exceed the original sale");
        let voided = post_json_auth(
            &app,
            &format!("/api/v1/sales/{}/void", cashier_sale_id),
            json!({"idempotency_key":Uuid::new_v4(),"reason":"Cashier selected an incorrect item","refund_method":"cash"}),
            &access,
        ).await;
        assert_eq!(voided.status(), StatusCode::OK, "Manager can void a complete unadjusted sale");
        let voided_body = json_body(voided).await?;
        assert_eq!(voided_body["sale"]["status"], "void");
        let after_void: String = sqlx::query_scalar("SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1")
            .bind(inventory_product_id.unwrap()).fetch_one(&pool).await?;
        assert_eq!(after_void.parse::<f64>()?, -4.0, "Void and returns must restore stock in base units");
'@
Rep $anchor ($anchor+$nl+$extra)
$old=@'
            sqlx::query("ALTER TABLE pos_sale_payment DISABLE TRIGGER trg_pos_sale_payment_immutable").execute(&mut *tx).await?;
            sqlx::query("DELETE FROM stock_movement WHERE source_type='pos_sale' AND source_id=ANY($1)").bind(&pos_sale_ids).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_payment WHERE sale_id=ANY($1)").bind(&pos_sale_ids).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_item WHERE sale_id=ANY($1)").bind(&pos_sale_ids).execute(&mut *tx).await?;
'@
$old=$old.Replace([Environment]::NewLine,$nl)
$new=@'
            sqlx::query("ALTER TABLE pos_sale_payment DISABLE TRIGGER trg_pos_sale_payment_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_adjustment DISABLE TRIGGER trg_pos_sale_adjustment_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_adjustment_item DISABLE TRIGGER trg_pos_sale_adjustment_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_refund_payment DISABLE TRIGGER trg_pos_sale_refund_payment_immutable").execute(&mut *tx).await?;
            sqlx::query("DELETE FROM stock_movement WHERE (source_type='pos_sale' AND source_id=ANY($1)) OR (source_type='pos_sale_adjustment' AND source_id IN (SELECT id FROM pos_sale_adjustment WHERE sale_id=ANY($1)))").bind(&pos_sale_ids).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_refund_payment WHERE adjustment_id IN (SELECT id FROM pos_sale_adjustment WHERE sale_id=ANY($1))").bind(&pos_sale_ids).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_adjustment_item WHERE adjustment_id IN (SELECT id FROM pos_sale_adjustment WHERE sale_id=ANY($1))").bind(&pos_sale_ids).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_adjustment WHERE sale_id=ANY($1)").bind(&pos_sale_ids).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_payment WHERE sale_id=ANY($1)").bind(&pos_sale_ids).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_item WHERE sale_id=ANY($1)").bind(&pos_sale_ids).execute(&mut *tx).await?;
'@
$new=$new.Replace([Environment]::NewLine,$nl)
Rep $old $new
$old='            sqlx::query("ALTER TABLE pos_sale_payment ENABLE TRIGGER trg_pos_sale_payment_immutable").execute(&mut *tx).await?;'
$new=$old+$nl+'            sqlx::query("ALTER TABLE pos_sale_adjustment ENABLE TRIGGER trg_pos_sale_adjustment_immutable").execute(&mut *tx).await?;'+$nl+'            sqlx::query("ALTER TABLE pos_sale_adjustment_item ENABLE TRIGGER trg_pos_sale_adjustment_item_immutable").execute(&mut *tx).await?;'+$nl+'            sqlx::query("ALTER TABLE pos_sale_refund_payment ENABLE TRIGGER trg_pos_sale_refund_payment_immutable").execute(&mut *tx).await?;'
Rep $old $new
[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))
