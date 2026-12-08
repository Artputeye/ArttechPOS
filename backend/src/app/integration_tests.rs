use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use p256::ecdsa::{SigningKey, signature::Signer};

use axum::{
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;
use uuid::Uuid;
use webauthn_rs::prelude::{Url, WebauthnBuilder};

use crate::app::{
    AppState,
    auth::{self, AuthConfig, hash_password},
    authz::{AuthorizationError, require_permission},
};

const TEST_DB: &str = "arttechpos_migration_clean_test";
const TEST_PASSWORD: &str = "Integration-Test-Password-Only-2026!";

#[tokio::test]
async fn postgres_authentication_and_rbac_integration() {
    let Ok(url) = std::env::var("ARTTECHPOS_TEST_DATABASE_URL") else {
        eprintln!("Skipping auth integration test: ARTTECHPOS_TEST_DATABASE_URL is not set");
        return;
    };
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&url)
        .await
        .expect("connect integration-test database");
    let db: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&pool)
        .await
        .unwrap();
    let allowed_test_databases = [TEST_DB, "arttechpos_offline_verify_test"];
    assert!(
        allowed_test_databases.contains(&db.as_str()),
        "refusing to test against a non-disposable database: {db}"
    );

    let has_non_test_users: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM app_user WHERE username NOT LIKE 'it-%')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        !has_non_test_users,
        "refusing to reset non-test users in the integration database"
    );
    let has_non_test_business: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM business_profile WHERE trade_name NOT IN ('Integration Shop','Updated Integration Shop'))",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        !has_non_test_business,
        "refusing to reset a non-test business profile"
    );

    let has_non_test_branch: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM branch_profile WHERE name NOT IN ('Head Office'))",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!has_non_test_branch, "refusing to reset a non-test branch");

    sqlx::query("TRUNCATE TABLE app_user CASCADE")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("TRUNCATE TABLE business_profile, branch_profile CASCADE")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("TRUNCATE TABLE audit_log, auth_login_rate_limit")
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO tax_configuration (id,version,vat_registration_status,tax_calculation_mode,effective_at,reason,created_by)
         VALUES ('00000000-0000-4000-8000-000000000201',1,'not_registered','not_applicable',NOW(),
                 'Initial tax configuration based on the business owner confirmation that the business is not VAT registered.',NULL)
         ON CONFLICT (version) DO NOTHING",
    )
    .execute(&pool)
    .await
    .unwrap();

    let manager = Uuid::new_v4();
    let cashier = Uuid::new_v4();
    let mut created_user_id: Option<Uuid> = None;
    let mut business_fixture_ids: Option<(Uuid, Uuid)> = None;
    let mut inventory_product_id: Option<Uuid> = None;
    let mut inventory_receipt_id: Option<Uuid> = None;
    let mut inventory_adjustment_id: Option<Uuid> = None;
    let mut pos_sale_ids: Vec<Uuid> = Vec::new();
    let mut offline_device_id: Option<Uuid> = None;
    let suffix = Uuid::new_v4().simple().to_string();
    let manager_name = format!("it-manager-{suffix}");
    let cashier_name = format!("it-cashier-{suffix}");
    let password_hash = hash_password(TEST_PASSWORD).unwrap();

    sqlx::query(
        "INSERT INTO app_user (id, username, password_hash, display_name)
         VALUES ($1,$2,$3,'Test Manager'),($4,$5,$3,'Test Cashier')",
    )
    .bind(manager)
    .bind(&manager_name)
    .bind(&password_hash)
    .bind(cashier)
    .bind(&cashier_name)
    .execute(&pool)
    .await
    .unwrap();

    let scenario = async {
        sqlx::query(
            "INSERT INTO user_role (user_id, role_id)
             SELECT $1,id FROM role WHERE code='manager'
             UNION ALL
             SELECT $2,id FROM role WHERE code='cashier'",
        )
        .bind(manager)
        .bind(cashier)
        .execute(&pool)
        .await?;

        let app = auth::router()
            .nest("/api/v1/users", super::users::router())
            .nest("/api/v1/business", super::business::router())
            .nest("/api/v1/catalogue", super::catalogue::router())
            .nest("/api/v1/inventory", super::inventory::router())
            .nest("/api/v1/offline", super::offline::router().merge(super::offline_passkeys::router()))
            .nest("/api/v1/sales", super::sales::router().merge(super::sales_adjustments::router()))
            .nest("/api/v1/tax", super::tax::router())
            .nest("/api/v1/sync", super::sync::router())
            .with_state(AppState {
                pool: pool.clone(),
                auth: AuthConfig {
                    jwt_secret: "integration-test-secret-at-least-32-bytes-long".into(),
                    access_token_ttl_seconds: 900,
                    refresh_token_ttl_days: 30,
                    refresh_cookie_secure: false,
                    login_max_attempts: 5,
                    login_ip_max_attempts: 30,
                    login_window_seconds: 900,
                    login_lockout_seconds: 900,
                    trusted_proxy_ips: vec!["127.0.0.1/32".parse().unwrap()],
                },
                            webauthn: Some(
                    WebauthnBuilder::new("localhost", &Url::parse("http://localhost:5173").unwrap())
                        .unwrap()
                        .build()
                        .unwrap(),
                ),
            });

        let probe_name = format!("it-rate-probe-{suffix}");
        for _ in 0..5 {
            let attempt = post_json(
                &app,
                "/login",
                json!({"username":probe_name,"password":"wrong"}),
            )
            .await;
            assert_eq!(attempt.status(), StatusCode::UNAUTHORIZED);
        }
        let limited = post_json(
            &app,
            "/login",
            json!({"username":probe_name,"password":"wrong"}),
        )
        .await;
        assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(limited.headers().get(header::RETRY_AFTER).is_some());

        let bad = post_json(
            &app,
            "/login",
            json!({"username":manager_name,"password":"wrong"}),
        )
        .await;
        assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);

        let login = post_json(
            &app,
            "/login",
            json!({"username":manager_name,"password":TEST_PASSWORD}),
        )
        .await;
        assert_eq!(login.status(), StatusCode::OK);
        assert_eq!(login.headers()[header::CACHE_CONTROL], "no-store");
        let set_cookie = login.headers()[header::SET_COOKIE].to_str()?.to_owned();
        assert!(set_cookie.contains("HttpOnly"));
        assert!(set_cookie.contains("SameSite=Strict"));
        assert!(set_cookie.contains("Path=/api/v1/auth"));
        assert!(!set_cookie.split(';').any(|attribute| attribute.trim() == "Secure"));
        let old_cookie = cookie_pair(&set_cookie);
        let body = json_body(login).await?;
        assert!(body.get("refresh_token").is_none());
        let access = body["access_token"].as_str().unwrap().to_owned();
        let initial_business = get_json_auth(&app, "/api/v1/business", &access).await;
        assert_eq!(initial_business.status(), StatusCode::OK);
        assert_eq!(json_body(initial_business).await?["configured"], false);

        let invalid_setup = put_json_auth(
            &app,
            "/api/v1/business",
            json!({
                "business": {
                    "legal_name": "Integration Test Retail Co., Ltd.",
                    "trade_name": "Integration Shop",
                    "tax_id": "12345",
                    "head_office_code": "00000",
                    "address_line": "1 Test Road",
                    "subdistrict": "Test",
                    "district": "Test",
                    "province": "Chonburi",
                    "postal_code": "20000",
                    "phone": null,
                    "email": null,
                    "vat_registered": false
                },
                "branch": {
                    "branch_code": "00000",
                    "name": "Head Office",
                    "is_head_office": true,
                    "address_line": null,
                    "subdistrict": null,
                    "district": null,
                    "province": null,
                    "postal_code": null,
                    "phone": null,
                    "email": null
                }
            }),
            &access,
        )
        .await;
        assert_eq!(invalid_setup.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let saved_setup = put_json_auth(
            &app,
            "/api/v1/business",
            json!({
                "business": {
                    "legal_name": "Integration Test Retail Co., Ltd.",
                    "trade_name": "Integration Shop",
                    "tax_id": "1234567890123",
                    "head_office_code": "00000",
                    "address_line": "1 Test Road",
                    "subdistrict": "Test",
                    "district": "Test",
                    "province": "Chonburi",
                    "postal_code": "20000",
                    "phone": "038000000",
                    "email": "test@example.invalid",
                    "vat_registered": false
                },
                "branch": {
                    "branch_code": "00000",
                    "name": "Head Office",
                    "is_head_office": true,
                    "address_line": "1 Test Road",
                    "subdistrict": "Test",
                    "district": "Test",
                    "province": "Chonburi",
                    "postal_code": "20000",
                    "phone": "038000000",
                    "email": "test@example.invalid"
                }
            }),
            &access,
        )
        .await;
        assert_eq!(saved_setup.status(), StatusCode::OK);
        let saved_body = json_body(saved_setup).await?;
        assert_eq!(saved_body["configured"], true);
        assert_eq!(saved_body["business"]["tax_id"], "1234567890123");
        assert_eq!(saved_body["business"]["default_currency"], "THB");
        assert_eq!(saved_body["branch"]["branch_code"], "00000");
        business_fixture_ids = Some((
            Uuid::parse_str(saved_body["business"]["id"].as_str().unwrap())?,
            Uuid::parse_str(saved_body["branch"]["id"].as_str().unwrap())?,
        ));
        let audit_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_log WHERE actor_user_id = $1 AND entity_id = ANY($2)",
        )
        .bind(manager)
        .bind(vec![
            business_fixture_ids.unwrap().0,
            business_fixture_ids.unwrap().1,
        ])
        .fetch_one(&pool)
        .await?;
        assert_eq!(
            audit_count, 2,
            "business and branch changes must be audited"
        );
        let loaded_setup = get_json_auth(&app, "/api/v1/business", &access).await;
        assert_eq!(loaded_setup.status(), StatusCode::OK);
        assert_eq!(json_body(loaded_setup).await?["configured"], true);
        let updated_setup = put_json_auth(
            &app,
            "/api/v1/business",
            json!({
                "business": {
                    "legal_name": "Integration Test Retail Co., Ltd.",
                    "trade_name": "Updated Integration Shop",
                    "tax_id": "1234567890123",
                    "head_office_code": "00000",
                    "address_line": "1 Test Road",
                    "subdistrict": "Test",
                    "district": "Test",
                    "province": "Chonburi",
                    "postal_code": "20000",
                    "phone": "038000000",
                    "email": "test@example.invalid",
                    "vat_registered": false
                },
                "branch": {
                    "branch_code": "00000",
                    "name": "Head Office",
                    "is_head_office": true,
                    "address_line": "1 Test Road",
                    "subdistrict": "Test",
                    "district": "Test",
                    "province": "Chonburi",
                    "postal_code": "20000",
                    "phone": "038000000",
                    "email": "test@example.invalid"
                }
            }),
            &access,
        ).await;
        assert_eq!(updated_setup.status(), StatusCode::OK);
        let updated_body = json_body(updated_setup).await?;
        assert_eq!(updated_body["business"]["id"], business_fixture_ids.unwrap().0.to_string());
        assert_eq!(updated_body["branch"]["id"], business_fixture_ids.unwrap().1.to_string());
        assert_eq!(updated_body["business"]["trade_name"], "Updated Integration Shop");
        let update_audit_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM audit_log WHERE actor_user_id = $1 AND entity_id = ANY($2) AND before_data IS NOT NULL",
        )
        .bind(manager)
        .bind(vec![business_fixture_ids.unwrap().0, business_fixture_ids.unwrap().1])
        .fetch_one(&pool)
        .await?;
        assert_eq!(update_audit_count, 2, "updates must preserve before snapshots");

        let product_response = post_json_auth(
            &app,
            "/api/v1/catalogue/products",
            json!({
                "category_id": null,
                "sku": format!("IT-INV-{suffix}"),
                "name": "Integration Beer",
                "description": null,
                "product_type": "stock",
                "base_unit_id": "00000000-0000-4000-8000-000000000202",
                "cost_price": "0",
                "base_price": "65",
                "track_stock": true,
                "barcode": null,
                "units": [{
                    "unit_id": "00000000-0000-4000-8000-000000000203",
                    "conversion_factor": "24",
                    "can_purchase": true,
                    "can_sell": true,
                    "price": "685"
                }]
            }),
            &access,
        ).await;
        assert_eq!(product_response.status(), StatusCode::CREATED);
        let product_body = json_body(product_response).await?;
        let product_id = Uuid::parse_str(product_body["id"].as_str().unwrap())?;
        inventory_product_id = Some(product_id);
        let case_mapping_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM product_unit WHERE product_id=$1 AND unit_id='00000000-0000-4000-8000-000000000203' AND is_active=TRUE"
        ).bind(product_id).fetch_one(&pool).await?;

        let receipt_response = post_json_auth(
            &app,
            "/api/v1/inventory/receipts",
            json!({
                "supplier_reference": "SUP-TEST-001",
                "notes": "5 cases received",
                "lines": [{"product_unit_id":case_mapping_id,"quantity":"5","unit_cost":"685"}]
            }),
            &access,
        ).await;
        assert_eq!(receipt_response.status(), StatusCode::CREATED);
        let receipt_body = json_body(receipt_response).await?;
        let receipt_id = Uuid::parse_str(receipt_body["id"].as_str().unwrap())?;
        inventory_receipt_id = Some(receipt_id);
        let received_balance: String = sqlx::query_scalar(
            "SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1"
        ).bind(product_id).fetch_one(&pool).await?;
        assert_eq!(received_balance.parse::<f64>()?, 120.0, "five cases must add 120 bottles");

        let adjustment_response = post_json_auth(
            &app,
            "/api/v1/inventory/adjustments",
            json!({
                "reason": "Physical count correction",
                "lines": [{"product_unit_id":case_mapping_id,"direction":"decrease","quantity":"1","note":"One case damaged"}]
            }),
            &access,
        ).await;
        assert_eq!(adjustment_response.status(), StatusCode::CREATED);
        let adjustment_body = json_body(adjustment_response).await?;
        inventory_adjustment_id = Some(Uuid::parse_str(adjustment_body["id"].as_str().unwrap())?);
        let adjusted_balance: String = sqlx::query_scalar(
            "SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1"
        ).bind(product_id).fetch_one(&pool).await?;
        assert_eq!(adjusted_balance.parse::<f64>()?, 96.0, "decreasing one case must remove 24 bottles");
        let movement_snapshot: (String, String, String) = sqlx::query_as(
            "SELECT entered_quantity::text,entered_unit_code,conversion_factor::text FROM stock_movement WHERE source_id=$1 AND movement_type='receipt'"
        ).bind(receipt_id).fetch_one(&pool).await?;
        assert_eq!(movement_snapshot.0.parse::<f64>()?, 5.0);
        assert_eq!(movement_snapshot.1, "CASE");
        assert_eq!(movement_snapshot.2.parse::<f64>()?, 24.0);
        let immutable_receipt = sqlx::query("UPDATE stock_receipt SET notes='tampered' WHERE id=$1")
            .bind(receipt_id).execute(&pool).await;
        assert!(immutable_receipt.is_err(), "posted receipt headers must be immutable");
        let adjustment_id = inventory_adjustment_id.unwrap();
        let immutable_adjustment = sqlx::query("UPDATE stock_adjustment SET reason='tampered' WHERE id=$1")
            .bind(adjustment_id).execute(&pool).await;
        assert!(immutable_adjustment.is_err(), "posted adjustment headers must be immutable");
        let bottle_mapping_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM product_unit WHERE product_id=$1 AND is_base_unit=TRUE AND is_active=TRUE"
        ).bind(product_id).fetch_one(&pool).await?;
        let checkout_key = Uuid::new_v4();
        let checkout_payload = json!({
            "idempotency_key": checkout_key,
            "lines": [
                {"product_unit_id":case_mapping_id,"quantity":"1"},
                {"product_unit_id":bottle_mapping_id,"quantity":"2"}
            ],
            "payments": [
                {"method":"cash","amount":"500","amount_received":"1000"},
                {"method":"bank_transfer","amount":"315"}
            ]
        });
        let sale_response = post_json_auth(&app, "/api/v1/sales/checkout", checkout_payload.clone(), &access).await;
        assert_eq!(sale_response.status(), StatusCode::CREATED);
        let sale_body = json_body(sale_response).await?;
        let sale_id = Uuid::parse_str(sale_body["sale"]["id"].as_str().unwrap())?;
        assert_eq!(sale_body["sale"]["tax_status"], "not_registered");
        pos_sale_ids.push(sale_id);
        assert_eq!(sale_body["sale"]["grand_total"].as_str().unwrap().parse::<f64>()?, 815.0);
        assert_eq!(sale_body["payments"].as_array().unwrap().iter().find(|payment| payment["method"] == "cash").unwrap()["change_amount"].as_str().unwrap().parse::<f64>()?, 500.0);
        assert_eq!(sale_body["payments"].as_array().unwrap().len(), 2);
        let after_sale: String = sqlx::query_scalar("SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1")
            .bind(product_id).fetch_one(&pool).await?;
        assert_eq!(after_sale.parse::<f64>()?, 70.0, "one case and two bottles must deduct 26 bottles");
        let replay_response = post_json_auth(&app, "/api/v1/sync/sales", checkout_payload.clone(), &access).await;
        assert_eq!(replay_response.status(), StatusCode::OK);
        let replay_body = json_body(replay_response).await?;
        assert_eq!(replay_body["idempotent_replay"], true);

        let mut changed_payload = checkout_payload.clone();
        changed_payload["lines"][0]["quantity"] = json!("1.01");
        let changed_replay = post_json_auth(&app, "/api/v1/sync/sales", changed_payload, &access).await;
        assert_eq!(changed_replay.status(), StatusCode::CONFLICT);
        let changed_body = json_body(changed_replay).await?;
        assert_eq!(changed_body["code"], "idempotency_key_reused");
        let after_replay: String = sqlx::query_scalar("SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1")
            .bind(product_id).fetch_one(&pool).await?;
        assert_eq!(after_replay.parse::<f64>()?, 70.0, "idempotent retry must not deduct stock twice");
        let sale_movement: String = sqlx::query_scalar("SELECT SUM(quantity_delta)::text FROM stock_movement WHERE source_type='pos_sale' AND source_id=$1")
            .bind(sale_id).fetch_one(&pool).await?;
        assert_eq!(sale_movement.parse::<f64>()?, -26.0);

        assert_eq!(body["user"]["roles"][0], "manager");
        assert_eq!(body["user"]["password_reset_required"], false);
        assert!(
            body["user"]["permissions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p == "users.password.reset")
        );
        assert!(
            body["user"]["permissions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p == "inventory.negative_stock.override")
        );

        let me = app
            .clone()
            .oneshot(
                Request::get("/me")
                    .header(header::AUTHORIZATION, format!("Bearer {access}"))
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(me.status(), StatusCode::OK);
        assert_eq!(json_body(me).await?["id"], manager.to_string());
        let user_list = get_json_auth(&app, "/api/v1/users", &access).await;
        assert_eq!(user_list.status(), StatusCode::OK);
        let created = post_json_auth(
            &app,
            "/api/v1/users",
            json!({
                "username": format!("it-created-{suffix}"), "email": null,
                "display_name": "Created Staff", "role_code": "cashier",
                "temporary_password": "Created-Temporary-Password-2026!"
            }),
            &access,
        )
        .await;
        assert_eq!(created.status(), StatusCode::CREATED);
        let created_body = json_body(created).await?;
        assert_eq!(created_body["password_reset_required"], true);
        assert_eq!(created_body["roles"][0], "cashier");
        let created_id = Uuid::parse_str(created_body["id"].as_str().unwrap())?;
        let created_login = post_json_with_forwarded_ip(
            &app,
            "/login",
            json!({
                "username": format!("it-created-{suffix}"),
                "password": "Created-Temporary-Password-2026!"
            }),
            "198.51.100.45",
        )
        .await;
        assert_eq!(created_login.status(), StatusCode::OK);
        let created_access = json_body(created_login).await?["access_token"]
            .as_str()
            .unwrap()
            .to_owned();
        created_user_id = Some(created_id);
        let detail = get_json_auth(&app, &format!("/api/v1/users/{created_id}"), &access).await;
        assert_eq!(detail.status(), StatusCode::OK);
        assert_eq!(
            json_body(detail).await?["username"],
            format!("it-created-{suffix}")
        );

        let assigned = put_json_auth(
            &app,
            &format!("/api/v1/users/{created_id}/role"),
            json!({"role_code":"manager", "reason":"Integration test role elevation"}),
            &access,
        )
        .await;
        assert_eq!(assigned.status(), StatusCode::NO_CONTENT);
        let stale_created_access = get_json_auth(&app, "/me", &created_access).await;
        assert_eq!(stale_created_access.status(), StatusCode::UNAUTHORIZED);
        let deactivated = patch_json_auth(
            &app,
            &format!("/api/v1/users/{created_id}/status"),
            json!({"is_active":false, "reason":"Integration test account suspension"}),
            &access,
        )
        .await;
        assert_eq!(deactivated.status(), StatusCode::NO_CONTENT);
        let activated = patch_json_auth(
            &app,
            &format!("/api/v1/users/{created_id}/status"),
            json!({"is_active":true, "reason":"Integration test account reactivation"}),
            &access,
        )
        .await;
        assert_eq!(activated.status(), StatusCode::NO_CONTENT);
        let assigned_back = put_json_auth(
            &app,
            &format!("/api/v1/users/{created_id}/role"),
            json!({"role_code":"cashier", "reason":"Integration test role restore"}),
            &access,
        )
        .await;
        assert_eq!(assigned_back.status(), StatusCode::NO_CONTENT);
        let self_deactivate = patch_json_auth(
            &app,
            &format!("/api/v1/users/{manager}/status"),
            json!({"is_active":false, "reason":"Integration test self deactivation"}),
            &access,
        )
        .await;
        assert_eq!(self_deactivate.status(), StatusCode::CONFLICT);
        let last_manager_demote = put_json_auth(
            &app,
            &format!("/api/v1/users/{manager}/role"),
            json!({"role_code":"cashier", "reason":"Integration test last manager demotion"}),
            &access,
        )
        .await;
        assert_eq!(last_manager_demote.status(), StatusCode::CONFLICT);
        let anonymous = app
            .clone()
            .oneshot(Request::get("/me").body(Body::empty())?)
            .await?;
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        assert_eq!(
            require_permission(&pool, manager, "inventory.negative_stock.override").await,
            Ok(())
        );
        assert_eq!(
            require_permission(&pool, cashier, "inventory.negative_stock.override").await,
            Err(AuthorizationError::Forbidden)
        );

        let csrf = app
            .clone()
            .oneshot(cookie_post(
                "/refresh",
                &old_cookie,
                "https://attacker.example",
            ))
            .await?;
        assert_eq!(csrf.status(), StatusCode::FORBIDDEN);

        let rotated = app
            .clone()
            .oneshot(cookie_post(
                "/refresh",
                &old_cookie,
                "http://localhost:8080",
            ))
            .await?;
        assert_eq!(rotated.status(), StatusCode::OK);
        assert_eq!(rotated.headers()[header::CACHE_CONTROL], "no-store");
        let new_cookie = cookie_pair(rotated.headers()[header::SET_COOKIE].to_str()?);
        assert_ne!(new_cookie, old_cookie);
        assert!(json_body(rotated).await?.get("refresh_token").is_none());

        // Replaying a rotated-away token revokes every token in its family.
        let replay = app
            .clone()
            .oneshot(cookie_post(
                "/refresh",
                &old_cookie,
                "http://localhost:8080",
            ))
            .await?;
        assert_eq!(replay.status(), StatusCode::UNAUTHORIZED);
        let family_revoked = app
            .clone()
            .oneshot(cookie_post(
                "/refresh",
                &new_cookie,
                "http://localhost:8080",
            ))
            .await?;
        assert_eq!(family_revoked.status(), StatusCode::UNAUTHORIZED);

        let cashier_login = post_json(
            &app,
            "/login",
            json!({"username":cashier_name,"password":TEST_PASSWORD}),
        )
        .await;
        assert_eq!(cashier_login.status(), StatusCode::OK);
        let cashier_cookie = cookie_pair(cashier_login.headers()[header::SET_COOKIE].to_str()?);
        let cashier_body = json_body(cashier_login).await?;
        let cashier_access = cashier_body["access_token"].as_str().unwrap().to_owned();

        let device_signing_key = SigningKey::from_slice(&[1_u8; 32]).unwrap();
        let public_point = device_signing_key.verifying_key().to_encoded_point(false);
        let enrolled_device = post_json_auth(
            &app,
            "/api/v1/offline/devices",
            json!({
                "device_code":format!("it-device-{suffix}"),
                "display_name":"Integration Test Browser",
                "assigned_user_id":cashier,
                "public_key_x":URL_SAFE_NO_PAD.encode(public_point.x().unwrap().as_slice()),
                "public_key_y":URL_SAFE_NO_PAD.encode(public_point.y().unwrap().as_slice())
            }),
            &access,
        ).await;
        assert_eq!(enrolled_device.status(), StatusCode::CREATED, "Manager can enroll a cashier device");
        let enrolled_device_body = json_body(enrolled_device).await?;
        let device_id = Uuid::parse_str(enrolled_device_body["id"].as_str().unwrap())?;
        offline_device_id = Some(device_id);
        let my_devices = get_json_auth(&app, "/api/v1/offline/devices/mine", &cashier_access).await;
        assert_eq!(my_devices.status(), StatusCode::OK, "Cashier can list only assigned devices");
        assert_eq!(json_body(my_devices).await?.as_array().unwrap().len(), 1);

        let passkeys_before = get_json_auth(
            &app,
            &format!("/api/v1/offline/devices/{device_id}/passkeys"),
            &cashier_access,
        )
        .await;
        assert_eq!(passkeys_before.status(), StatusCode::OK);
        assert_eq!(json_body(passkeys_before).await?.as_array().unwrap().len(), 0);

        let passkey_device_challenge_response = post_json_auth(
            &app,
            &format!("/api/v1/offline/devices/{device_id}/challenge"),
            json!({}),
            &cashier_access,
        )
        .await;
        assert_eq!(passkey_device_challenge_response.status(), StatusCode::OK);
        let passkey_device_challenge = json_body(passkey_device_challenge_response).await?;
        let passkey_device_nonce = URL_SAFE_NO_PAD.decode(passkey_device_challenge["nonce"].as_str().unwrap())?;
        let passkey_device_signature: p256::ecdsa::Signature = device_signing_key.sign(&passkey_device_nonce);
        let passkey_device_signature = URL_SAFE_NO_PAD.encode(passkey_device_signature.to_bytes());
        let passkey_device_challenge_id = passkey_device_challenge["challenge_id"].as_str().unwrap();
        let wrong_passkey_password = post_json_auth(
            &app,
            &format!("/api/v1/offline/devices/{device_id}/passkeys/registration/start"),
            json!({"current_password":"wrong","device_challenge_id":passkey_device_challenge_id,"device_signature":passkey_device_signature}),
            &cashier_access,
        )
        .await;
        assert_eq!(wrong_passkey_password.status(), StatusCode::UNAUTHORIZED);
        let passkey_start = post_json_auth(
            &app,
            &format!("/api/v1/offline/devices/{device_id}/passkeys/registration/start"),
            json!({"current_password":TEST_PASSWORD,"device_challenge_id":passkey_device_challenge_id,"device_signature":passkey_device_signature}),
            &cashier_access,
        )
        .await;
        assert_eq!(passkey_start.status(), StatusCode::OK, "Assigned cashier can start a password-reauthenticated WebAuthn ceremony");
        assert_eq!(passkey_start.headers()[header::CACHE_CONTROL], "no-store");
        let passkey_start_body = json_body(passkey_start).await?;
        assert!(passkey_start_body["options"]["publicKey"]["challenge"].as_str().is_some());
        assert_eq!(passkey_start_body["options"]["publicKey"]["rp"]["id"], "localhost");
        assert_eq!(passkey_start_body["options"]["publicKey"]["authenticatorSelection"]["userVerification"], "required");
        assert!(passkey_start_body["options"]["publicKey"]["pubKeyCredParams"].as_array().unwrap().iter().any(|parameter| parameter["alg"] == -7), "registration options must offer ES256");
        let ceremony_id = Uuid::parse_str(passkey_start_body["ceremony_id"].as_str().unwrap())?;
        let ceremony_binding: (Uuid, Uuid) = sqlx::query_as(
            "SELECT user_id,device_id FROM offline_passkey_registration WHERE id=$1",
        )
        .bind(ceremony_id)
        .fetch_one(&pool)
        .await?;
        assert_eq!(ceremony_binding, (cashier, device_id));
        let device_challenge_consumed: bool = sqlx::query_scalar(
            "SELECT consumed_at IS NOT NULL FROM offline_device_challenge WHERE id=$1",
        )
        .bind(Uuid::parse_str(passkey_device_challenge_id)?)
        .fetch_one(&pool)
        .await?;
        assert!(device_challenge_consumed, "passkey registration consumes the enrolled-device proof once");

        let challenge_response = post_json_auth(
            &app,
            &format!("/api/v1/offline/devices/{device_id}/challenge"),
            json!({}),
            &cashier_access,
        ).await;
        assert_eq!(challenge_response.status(), StatusCode::OK, "Assigned device can request a challenge");
        assert_eq!(challenge_response.headers()[header::CACHE_CONTROL], "no-store");
        let challenge_body = json_body(challenge_response).await?;
        let nonce = URL_SAFE_NO_PAD.decode(challenge_body["nonce"].as_str().unwrap())?;
        let device_signature: p256::ecdsa::Signature = device_signing_key.sign(&nonce);
        let snapshot_response = post_json_auth(
            &app,
            "/api/v1/offline/snapshots",
            json!({
                "device_id":device_id,
                "challenge_id":challenge_body["challenge_id"],
                "signature":URL_SAFE_NO_PAD.encode(device_signature.to_bytes())
            }),
            &cashier_access,
        ).await;
        assert_eq!(snapshot_response.status(), StatusCode::OK, "Server issues a signed snapshot after P-256 proof");
        assert_eq!(snapshot_response.headers()[header::CACHE_CONTROL], "no-store");
        let snapshot_body = json_body(snapshot_response).await?;
        assert_eq!(snapshot_body["claims"]["user_id"], cashier.to_string());
        assert_eq!(snapshot_body["claims"]["device_id"], device_id.to_string());
        let snapshot_issued = chrono::DateTime::parse_from_rfc3339(
            snapshot_body["claims"]["issued_at"].as_str().unwrap(),
        )?;
        let snapshot_expires = chrono::DateTime::parse_from_rfc3339(
            snapshot_body["claims"]["expires_at"].as_str().unwrap(),
        )?;
        assert_eq!(snapshot_expires - snapshot_issued, chrono::Duration::hours(24));
        assert!(!snapshot_body["claims"]["catalogue"].as_array().unwrap().is_empty());
        assert!(snapshot_body["signature"].as_str().is_some());
        let snapshot_verify = post_json_auth(
            &app,
            "/api/v1/offline/snapshots/verify",
            json!({"claims":snapshot_body["claims"].clone(),"signature":snapshot_body["signature"].clone()}),
            &cashier_access,
        ).await;
        assert_eq!(snapshot_verify.status(), StatusCode::OK, "Issued snapshot passes server-side signature, hash, ownership and expiry verification");
        assert_eq!(json_body(snapshot_verify).await?["valid"], true);
        let mut tampered_claims = snapshot_body["claims"].clone();
        tampered_claims["catalogue"][0]["unit_price"] = json!("0.01");
        let tampered_snapshot = post_json_auth(
            &app,
            "/api/v1/offline/snapshots/verify",
            json!({"claims":tampered_claims,"signature":snapshot_body["signature"].clone()}),
            &cashier_access,
        ).await;
        assert_eq!(tampered_snapshot.status(), StatusCode::FORBIDDEN, "Tampered snapshot claims are rejected");
        let replay_challenge = post_json_auth(
            &app,
            "/api/v1/offline/snapshots",
            json!({
                "device_id":device_id,
                "challenge_id":challenge_body["challenge_id"],
                "signature":URL_SAFE_NO_PAD.encode(device_signature.to_bytes())
            }),
            &cashier_access,
        ).await;
        assert_eq!(replay_challenge.status(), StatusCode::FORBIDDEN, "A challenge cannot be reused");

        let revoke_device = post_json_auth(
            &app,
            &format!("/api/v1/offline/devices/{device_id}/revoke"),
            json!({"reason":"Integration test device revocation"}),
            &access,
        ).await;
        assert_eq!(revoke_device.status(), StatusCode::NO_CONTENT);
        let revoked_snapshot = post_json_auth(
            &app,
            "/api/v1/offline/snapshots/verify",
            json!({"claims":snapshot_body["claims"].clone(),"signature":snapshot_body["signature"].clone()}),
            &cashier_access,
        ).await;
        assert_eq!(revoked_snapshot.status(), StatusCode::FORBIDDEN, "A previously issued snapshot is rejected after device revocation");
        let revoked_challenge = post_json_auth(
            &app,
            &format!("/api/v1/offline/devices/{device_id}/challenge"),
            json!({}),
            &cashier_access,
        ).await;
        assert_eq!(revoked_challenge.status(), StatusCode::FORBIDDEN, "Revoked devices cannot request new challenges");

        let cashier_inventory = get_json_auth(&app, "/api/v1/inventory/balances", &cashier_access).await;
        assert_eq!(cashier_inventory.status(), StatusCode::OK, "Cashier can read stock balances");
        let manager_tax = get_json_auth(&app, "/api/v1/tax/current", &access).await;
        assert_eq!(manager_tax.status(), StatusCode::OK, "Manager can read tax configuration");
        assert_eq!(json_body(manager_tax).await?["vat_registration_status"], "not_registered");
        let cashier_tax = get_json_auth(&app, "/api/v1/tax/current", &cashier_access).await;
        assert_eq!(cashier_tax.status(), StatusCode::FORBIDDEN, "Cashier cannot manage tax registration");
        let cashier_sale = post_json_auth(
            &app,
            "/api/v1/sales/checkout",
            json!({
                "idempotency_key":Uuid::new_v4(),
                "lines":[{"product_unit_id":bottle_mapping_id,"quantity":"1"}],
                "payments":[{"method":"cash","amount":"65","amount_received":"100"}]
            }),
            &cashier_access,
        ).await;
        assert_eq!(cashier_sale.status(), StatusCode::CREATED, "Cashier can complete a sale");
        let cashier_sale_body = json_body(cashier_sale).await?;
        let cashier_sale_id = Uuid::parse_str(cashier_sale_body["sale"]["id"].as_str().unwrap())?;
        assert_eq!(cashier_sale_body["payments"][0]["change_amount"].as_str().unwrap().parse::<f64>()?, 35.0);
        let manager_overstock_sale = post_json_auth(
            &app,
            "/api/v1/sales/checkout",
            json!({
                "idempotency_key":Uuid::new_v4(),
                "lines":[{"product_unit_id":bottle_mapping_id,"quantity":"100"}],
                "payments":[{"method":"cash","amount":"6500","amount_received":"6500"}]
            }),
            &access,
        ).await;
        assert_eq!(manager_overstock_sale.status(), StatusCode::CREATED, "Manager can approve a negative stock sale");
        let manager_overstock_body = json_body(manager_overstock_sale).await?;
        pos_sale_ids.push(Uuid::parse_str(manager_overstock_body["sale"]["id"].as_str().unwrap())?);
        let negative_balance: String = sqlx::query_scalar("SELECT quantity_on_hand::text FROM stock_balance WHERE product_id=$1")
            .bind(inventory_product_id.unwrap()).fetch_one(&pool).await?;
        assert_eq!(negative_balance.parse::<f64>()?, -31.0);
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
            "SELECT id FROM pos_sale_item WHERE sale_id=$1 AND upper(entered_unit_code)='BTL' ORDER BY created_at,id LIMIT 1"
        ).bind(sale_id).fetch_one(&pool).await?;
        let case_sale_item: Uuid = sqlx::query_scalar(
            "SELECT id FROM pos_sale_item WHERE sale_id=$1 AND upper(entered_unit_code)='CASE' ORDER BY created_at,id LIMIT 1"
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
        let cashier_overstock_sale = post_json_auth(
            &app,
            "/api/v1/sales/checkout",
            json!({
                "idempotency_key":Uuid::new_v4(),
                "lines":[{"product_unit_id":bottle_mapping_id,"quantity":"1"}],
                "payments":[{"method":"cash","amount":"65","amount_received":"65"}]
            }),
            &cashier_access,
        ).await;
        assert_eq!(cashier_overstock_sale.status(), StatusCode::CONFLICT, "Cashier cannot sell over stock");
        let cashier_adjustment = post_json_auth(
            &app,
            "/api/v1/inventory/adjustments",
            json!({"reason":"Cashier must not adjust","lines":[{"product_unit_id":"00000000-0000-4000-8000-000000000201","direction":"increase","quantity":"1"}]}),
            &cashier_access,
        ).await;
        assert_eq!(cashier_adjustment.status(), StatusCode::FORBIDDEN);
        let cashier_business = get_json_auth(&app, "/api/v1/business", &cashier_access).await;
        assert_eq!(cashier_business.status(), StatusCode::FORBIDDEN);
        let cashier_user_list = get_json_auth(&app, "/api/v1/users", &cashier_access).await;
        assert_eq!(cashier_user_list.status(), StatusCode::FORBIDDEN);
        let logout = app
            .clone()
            .oneshot(cookie_post(
                "/logout",
                &cashier_cookie,
                "http://localhost:8080",
            ))
            .await?;
        assert_eq!(logout.status(), StatusCode::NO_CONTENT);
        assert!(
            logout.headers()[header::SET_COOKIE]
                .to_str()?
                .contains("Max-Age=0")
        );
        let after_logout = app
            .clone()
            .oneshot(cookie_post(
                "/refresh",
                &cashier_cookie,
                "http://localhost:8080",
            ))
            .await?;
        assert_eq!(after_logout.status(), StatusCode::UNAUTHORIZED);
        let denied_reset = post_json_auth(
            &app,
            &format!("/users/{cashier}/password-reset"),
            json!({
                "new_password": "Temporary-Password-2026!",
                "reason": "Employee requested a password reset"
            }),
            &cashier_access,
        )
        .await;
        assert_eq!(denied_reset.status(), StatusCode::FORBIDDEN);

        let temporary_password = "Temporary-Password-2026!";
        let manager_reset = post_json_auth(
            &app,
            &format!("/users/{cashier}/password-reset"),
            json!({
                "new_password": temporary_password,
                "reason": "Employee requested a password reset"
            }),
            &access,
        )
        .await;
        assert_eq!(manager_reset.status(), StatusCode::NO_CONTENT);
        let stale_cashier_access = app
            .clone()
            .oneshot(
                Request::get("/me")
                    .header(header::AUTHORIZATION, format!("Bearer {cashier_access}"))
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(
            stale_cashier_access.status(),
            StatusCode::UNAUTHORIZED,
            "Manager reset immediately invalidates existing access tokens"
        );
        let cashier_old_access = app
            .clone()
            .oneshot(
                Request::get("/me")
                    .header(header::AUTHORIZATION, format!("Bearer {cashier_access}"))
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(
            cashier_old_access.status(),
            StatusCode::UNAUTHORIZED,
            "Manager reset must immediately invalidate the target user's access tokens",
        );
        sqlx::query(
            "INSERT INTO user_role (user_id, role_id)
             SELECT $1, id FROM role WHERE code = 'manager'
             ON CONFLICT DO NOTHING",
        )
        .bind(cashier)
        .execute(&pool)
        .await?;
        assert_eq!(
            require_permission(&pool, cashier, "users.password.reset").await,
            Err(AuthorizationError::Forbidden),
            "a forced password reset must block privileged permissions",
        );

        let old_password_login = post_json_with_forwarded_ip(
            &app,
            "/login",
            json!({"username":cashier_name,"password":TEST_PASSWORD}),
            "198.51.100.44",
        )
        .await;
        assert_eq!(old_password_login.status(), StatusCode::UNAUTHORIZED);

        let temporary_login = post_json_with_forwarded_ip(
            &app,
            "/login",
            json!({"username":cashier_name,"password":temporary_password}),
            "198.51.100.44",
        )
        .await;
        assert_eq!(temporary_login.status(), StatusCode::OK);
        let temporary_cookie = cookie_pair(temporary_login.headers()[header::SET_COOKIE].to_str()?);
        let temporary_body = json_body(temporary_login).await?;
        assert_eq!(temporary_body["user"]["password_reset_required"], true);
        let temporary_access = temporary_body["access_token"].as_str().unwrap().to_owned();

        let invalid_change = post_json_auth(
            &app,
            "/password/change",
            json!({
                "current_password": "wrong-current-password",
                "new_password": "Permanent-Password-2026!"
            }),
            &temporary_access,
        )
        .await;
        assert_eq!(invalid_change.status(), StatusCode::UNAUTHORIZED);

        let changed = post_json_auth(
            &app,
            "/password/change",
            json!({
                "current_password": temporary_password,
                "new_password": "Permanent-Password-2026!"
            }),
            &temporary_access,
        )
        .await;
        assert_eq!(changed.status(), StatusCode::NO_CONTENT);
        let stale_temporary_access = app
            .clone()
            .oneshot(
                Request::get("/me")
                    .header(header::AUTHORIZATION, format!("Bearer {temporary_access}"))
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(
            stale_temporary_access.status(),
            StatusCode::UNAUTHORIZED,
            "self-service password change immediately invalidates existing access tokens"
        );
        let stale_temporary_access = app
            .clone()
            .oneshot(
                Request::get("/me")
                    .header(header::AUTHORIZATION, format!("Bearer {temporary_access}"))
                    .body(Body::empty())?,
            )
            .await?;
        assert_eq!(
            stale_temporary_access.status(),
            StatusCode::UNAUTHORIZED,
            "Self-service password change must immediately invalidate the old access token",
        );
        assert!(
            changed.headers()[header::SET_COOKIE]
                .to_str()?
                .contains("Max-Age=0")
        );

        let revoked_refresh = app
            .clone()
            .oneshot(cookie_post(
                "/refresh",
                &temporary_cookie,
                "http://localhost:8080",
            ))
            .await?;
        assert_eq!(revoked_refresh.status(), StatusCode::UNAUTHORIZED);

        let temporary_reuse = post_json_with_forwarded_ip(
            &app,
            "/login",
            json!({"username":cashier_name,"password":temporary_password}),
            "198.51.100.44",
        )
        .await;
        assert_eq!(temporary_reuse.status(), StatusCode::UNAUTHORIZED);

        let permanent_login = post_json_with_forwarded_ip(
            &app,
            "/login",
            json!({"username":cashier_name,"password":"Permanent-Password-2026!"}),
            "198.51.100.44",
        )
        .await;
        assert_eq!(permanent_login.status(), StatusCode::OK);
        let permanent_body = json_body(permanent_login).await?;
        assert_eq!(permanent_body["user"]["password_reset_required"], false);
        assert_eq!(
            require_permission(&pool, cashier, "users.password.reset").await,
            Ok(()),
            "privileged permissions are restored after the required password change",
        );
        sqlx::query(
            "DELETE FROM user_role
             WHERE user_id = $1 AND role_id = (SELECT id FROM role WHERE code = 'manager')",
        )
        .bind(cashier)
        .execute(&pool)
        .await?;
        for index in 0..19 {
            let attempt = post_json(
                &app,
                "/login",
                json!({
                    "username": format!("it-ip-probe-{suffix}-{index}"),
                    "password": "wrong"
                }),
            )
            .await;
            assert_eq!(attempt.status(), StatusCode::UNAUTHORIZED);
        }
        let ip_limited = post_json(
            &app,
            "/login",
            json!({
                "username": format!("it-ip-probe-final-{suffix}"),
                "password": "wrong"
            }),
        )
        .await;
        assert_eq!(ip_limited.status(), StatusCode::TOO_MANY_REQUESTS);
        assert!(ip_limited.headers().get(header::RETRY_AFTER).is_some());
        for (client_ip, suffix_ip) in [("198.51.100.31", "proxy-a"), ("198.51.100.32", "proxy-b")] {
            for index in 0..30 {
                let attempt = post_json_with_forwarded_ip(
                    &app,
                    "/login",
                    json!({
                        "username": format!("it-{suffix_ip}-{suffix}-{index}"),
                        "password": "wrong"
                    }),
                    client_ip,
                )
                .await;
                assert_eq!(attempt.status(), StatusCode::UNAUTHORIZED);
            }
            let limited = post_json_with_forwarded_ip(
                &app,
                "/login",
                json!({
                    "username": format!("it-{suffix_ip}-final-{suffix}"),
                    "password": "wrong"
                }),
                client_ip,
            )
            .await;
            assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
        }
        anyhow::Ok(())
    }
    .await;

    // Remove only this run's fixtures. Restore the immutable audit trigger in the
    // same transaction before committing cleanup.
    let cleanup = async {
        let mut tx = pool.begin().await?;
        sqlx::query("ALTER TABLE audit_log DISABLE TRIGGER trg_audit_log_immutable")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM auth_login_rate_limit").execute(&mut *tx).await?;
        sqlx::query("DELETE FROM audit_log WHERE actor_user_id = ANY($1)")
            .bind(vec![manager, cashier])
            .execute(&mut *tx)
            .await?;
        if let Some(device_id) = offline_device_id {
            sqlx::query("DELETE FROM offline_passkey_registration WHERE device_id=$1")
                .bind(device_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM offline_passkey_credential WHERE device_id=$1")
                .bind(device_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM offline_snapshot_issue WHERE device_id=$1")
                .bind(device_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM offline_device_challenge WHERE device_id=$1")
                .bind(device_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM audit_log WHERE device_id=$1")
                .bind(device_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_device WHERE id=$1")
                .bind(device_id).execute(&mut *tx).await?;
        }
        if !pos_sale_ids.is_empty() {
            sqlx::query("ALTER TABLE stock_movement DISABLE TRIGGER trg_stock_movement_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale DISABLE TRIGGER trg_pos_sale_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_item DISABLE TRIGGER trg_pos_sale_item_immutable").execute(&mut *tx).await?;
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
            sqlx::query("DELETE FROM pos_sale WHERE id=ANY($1)").bind(&pos_sale_ids).execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_movement ENABLE TRIGGER trg_stock_movement_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale ENABLE TRIGGER trg_pos_sale_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_item ENABLE TRIGGER trg_pos_sale_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_payment ENABLE TRIGGER trg_pos_sale_payment_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_adjustment ENABLE TRIGGER trg_pos_sale_adjustment_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_adjustment_item ENABLE TRIGGER trg_pos_sale_adjustment_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_refund_payment ENABLE TRIGGER trg_pos_sale_refund_payment_immutable").execute(&mut *tx).await?;
        }
        if let Some((business_id, branch_id)) = business_fixture_ids {
            // A scenario can fail before recording every sale ID. Clean all sales
            // for this isolated branch so the original scenario error is not hidden
            // by a branch_profile foreign-key failure during teardown.
            sqlx::query("ALTER TABLE stock_movement DISABLE TRIGGER trg_stock_movement_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale DISABLE TRIGGER trg_pos_sale_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_item DISABLE TRIGGER trg_pos_sale_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_payment DISABLE TRIGGER trg_pos_sale_payment_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_adjustment DISABLE TRIGGER trg_pos_sale_adjustment_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_adjustment_item DISABLE TRIGGER trg_pos_sale_adjustment_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_refund_payment DISABLE TRIGGER trg_pos_sale_refund_payment_immutable").execute(&mut *tx).await?;
            sqlx::query("DELETE FROM stock_movement WHERE (source_type='pos_sale' AND source_id IN (SELECT id FROM pos_sale WHERE branch_id=$1)) OR (source_type='pos_sale_adjustment' AND source_id IN (SELECT id FROM pos_sale_adjustment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id=$1)))").bind(branch_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_refund_payment WHERE adjustment_id IN (SELECT id FROM pos_sale_adjustment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id=$1))").bind(branch_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_adjustment_item WHERE adjustment_id IN (SELECT id FROM pos_sale_adjustment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id=$1))").bind(branch_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_adjustment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id=$1)").bind(branch_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_payment WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id=$1)").bind(branch_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale_item WHERE sale_id IN (SELECT id FROM pos_sale WHERE branch_id=$1)").bind(branch_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pos_sale WHERE branch_id=$1").bind(branch_id).execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_movement ENABLE TRIGGER trg_stock_movement_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale ENABLE TRIGGER trg_pos_sale_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_item ENABLE TRIGGER trg_pos_sale_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_payment ENABLE TRIGGER trg_pos_sale_payment_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_adjustment ENABLE TRIGGER trg_pos_sale_adjustment_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_adjustment_item ENABLE TRIGGER trg_pos_sale_adjustment_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE pos_sale_refund_payment ENABLE TRIGGER trg_pos_sale_refund_payment_immutable").execute(&mut *tx).await?;
            sqlx::query("DELETE FROM business_profile WHERE id = $1")
                .bind(business_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM branch_profile WHERE id = $1")
                .bind(branch_id)
                .execute(&mut *tx)
                .await?;
        }

        if let Some(product_id) = inventory_product_id {
            sqlx::query("ALTER TABLE stock_movement DISABLE TRIGGER trg_stock_movement_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_receipt DISABLE TRIGGER trg_stock_receipt_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_receipt_item DISABLE TRIGGER trg_stock_receipt_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_adjustment_item DISABLE TRIGGER trg_posted_stock_adjustment_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_adjustment DISABLE TRIGGER trg_posted_stock_adjustment_immutable").execute(&mut *tx).await?;
            if let Some(receipt_id) = inventory_receipt_id {
                sqlx::query("DELETE FROM stock_movement WHERE source_id=$1 AND source_type='stock_receipt'").bind(receipt_id).execute(&mut *tx).await?;
                sqlx::query("DELETE FROM stock_receipt_item WHERE receipt_id=$1").bind(receipt_id).execute(&mut *tx).await?;
                sqlx::query("DELETE FROM stock_receipt WHERE id=$1").bind(receipt_id).execute(&mut *tx).await?;
            }
            if let Some(adjustment_id) = inventory_adjustment_id {
                sqlx::query("DELETE FROM stock_movement WHERE source_id=$1 AND source_type='stock_adjustment'").bind(adjustment_id).execute(&mut *tx).await?;
                sqlx::query("DELETE FROM stock_adjustment_item WHERE adjustment_id=$1").bind(adjustment_id).execute(&mut *tx).await?;
                sqlx::query("DELETE FROM stock_adjustment WHERE id=$1").bind(adjustment_id).execute(&mut *tx).await?;
            }
            sqlx::query("DELETE FROM stock_balance WHERE product_id=$1").bind(product_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM product_price WHERE product_unit_id IN (SELECT id FROM product_unit WHERE product_id=$1)").bind(product_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM product_barcode WHERE product_id=$1").bind(product_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM product_unit WHERE product_id=$1").bind(product_id).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM product WHERE id=$1").bind(product_id).execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_movement ENABLE TRIGGER trg_stock_movement_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_receipt ENABLE TRIGGER trg_stock_receipt_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_receipt_item ENABLE TRIGGER trg_stock_receipt_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_adjustment_item ENABLE TRIGGER trg_posted_stock_adjustment_item_immutable").execute(&mut *tx).await?;
            sqlx::query("ALTER TABLE stock_adjustment ENABLE TRIGGER trg_posted_stock_adjustment_immutable").execute(&mut *tx).await?;
        }
        sqlx::query("DELETE FROM auth_login_rate_limit")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM refresh_token WHERE user_id = ANY($1)")
            .bind(vec![manager, cashier])
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM user_role WHERE user_id = ANY($1)")
            .bind(vec![manager, cashier])
            .execute(&mut *tx)
            .await?;
        if let Some(created_id) = created_user_id {
            sqlx::query("DELETE FROM audit_log WHERE actor_user_id = $1 OR entity_id = $1")
                .bind(created_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM refresh_token WHERE user_id = $1")
                .bind(created_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM user_role WHERE user_id = $1")
                .bind(created_id)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM app_user WHERE id = $1")
                .bind(created_id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("DELETE FROM app_user WHERE id = ANY($1)")
            .bind(vec![manager, cashier])
            .execute(&mut *tx)
            .await?;
        sqlx::query("ALTER TABLE audit_log ENABLE TRIGGER trg_audit_log_immutable")
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        anyhow::Ok(())
    }
    .await;

    if let Err(error) = cleanup {
        panic!("integration fixture cleanup failed: {error:#}");
    }
    if let Err(error) = scenario {
        panic!("authentication integration scenario failed: {error:#}");
    }
    pool.close().await;
}

async fn post_json(app: &axum::Router, path: &str, body: Value) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::post(path)
                .extension(ConnectInfo(
                    "127.0.0.1:55000".parse::<std::net::SocketAddr>().unwrap(),
                ))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn post_json_auth(
    app: &axum::Router,
    path: &str,
    body: Value,
    access_token: &str,
) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::post(path)
                .extension(ConnectInfo(
                    "127.0.0.1:55000".parse::<std::net::SocketAddr>().unwrap(),
                ))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {access_token}"))
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}
async fn get_json_auth(
    app: &axum::Router,
    path: &str,
    access_token: &str,
) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::get(path)
                .header(header::AUTHORIZATION, format!("Bearer {access_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}
async fn patch_json_auth(
    app: &axum::Router,
    path: &str,
    body: Value,
    access_token: &str,
) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::patch(path)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {access_token}"))
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}
async fn put_json_auth(
    app: &axum::Router,
    path: &str,
    body: Value,
    access_token: &str,
) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::put(path)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {access_token}"))
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}
async fn post_json_with_forwarded_ip(
    app: &axum::Router,
    path: &str,
    body: Value,
    client_ip: &str,
) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::post(path)
                .extension(ConnectInfo(
                    "127.0.0.1:55000".parse::<std::net::SocketAddr>().unwrap(),
                ))
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-forwarded-for", client_ip)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}
fn cookie_pair(set_cookie: &str) -> String {
    set_cookie.split(';').next().unwrap().to_owned()
}

fn cookie_post(path: &str, cookie: &str, origin: &str) -> Request<Body> {
    Request::post(path)
        .header(header::COOKIE, cookie)
        .header("x-arttechpos-request", "1")
        .header(header::ORIGIN, origin)
        .header(header::HOST, "localhost:8080")
        .body(Body::empty())
        .unwrap()
}

async fn json_body(response: axum::response::Response) -> anyhow::Result<Value> {
    let bytes = to_bytes(response.into_body(), usize::MAX).await?;
    Ok(serde_json::from_slice(&bytes)?)
}
