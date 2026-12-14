use axum::{
    Router,
    routing::{get, get_service},
};
use p256::ecdsa::SigningKey;
use sqlx::PgPool;
use tower_http::services::{ServeDir, ServeFile};
use webauthn_rs::prelude::Webauthn;

pub mod auth;
pub mod authz;
pub mod business;
pub mod catalogue;
mod client_ip;
mod health;
pub mod inventory;
pub mod network;
mod login_rate_limit;
pub mod offline;
pub mod offline_grants;
mod offline_ingestion;
pub mod offline_passkeys;
pub mod promotions;
pub mod sales;
pub mod sales_adjustments;
pub mod sync;
pub mod tax;
pub mod users;

#[cfg(test)]
#[path = "app/integration_tests.rs"]
mod integration_tests;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub auth: auth::AuthConfig,
    pub webauthn: Option<Webauthn>,
    pub webauthn_rp_id: Option<String>,
    pub webauthn_rp_origin: Option<String>,
    pub offline_grant_signing_key: Option<SigningKey>,
    pub offline_grant_key_id: Option<String>,
}

pub struct App {
    pub router: Router,
    pub host: String,
    pub port: u16,
}

pub fn build(pool: PgPool, config: crate::config::AppConfig) -> App {
    let state = AppState {
        pool,
        auth: auth::AuthConfig {
            jwt_secret: config.auth_jwt_secret,
            access_token_ttl_seconds: config.access_token_ttl_seconds,
            refresh_token_ttl_days: config.refresh_token_ttl_days,
            refresh_cookie_secure: config.auth_cookie_secure,
            login_max_attempts: config.auth_login_max_attempts,
            login_ip_max_attempts: config.auth_login_ip_max_attempts,
            login_window_seconds: config.auth_login_window_seconds,
            login_lockout_seconds: config.auth_login_lockout_seconds,
            trusted_proxy_ips: config.auth_trusted_proxy_ips,
        },
        webauthn: config.webauthn,
        webauthn_rp_id: config.webauthn_rp_id,
        webauthn_rp_origin: config.webauthn_rp_origin,
        offline_grant_signing_key: config
            .offline_grant_signing_key
            .map(|key| SigningKey::from_slice(&key).expect("validated P-256 offline grant key")),
        offline_grant_key_id: config.offline_grant_key_id,
    };

    let index_file = config.web_dir.join("index.html");
    let upload_dir = std::path::PathBuf::from(
        std::env::var("APP_UPLOAD_DIR").unwrap_or_else(|_| "uploads".to_owned()),
    );
    let router = Router::new()
        .route(
            "/dashboard",
            get_service(ServeFile::new(index_file.clone())),
        )
        .route("/pos", get_service(ServeFile::new(index_file.clone())))
        .route(
            "/back-office",
            get_service(ServeFile::new(index_file.clone())),
        )
        .route(
            "/customer-display",
            get_service(ServeFile::new(index_file.clone())),
        )
        .route(
            "/settings/promotions",
            get_service(ServeFile::new(index_file.clone())),
        )
        .route(
            "/settings/{*path}",
            get_service(ServeFile::new(index_file.clone())),
        )
        .route("/health/live", get(health::live))
        .route("/health/ready", get(health::ready))
        .nest_service("/uploads", ServeDir::new(upload_dir))
        .nest("/api/v1/auth", auth::router())
        .nest("/api/v1/business", business::router())
        .nest("/api/v1/catalogue", catalogue::router())
        .nest("/api/v1/promotions", promotions::router())
        .nest("/api/v1/inventory", inventory::router())
        .nest("/api/v1/network", network::router())
        .nest(
            "/api/v1/offline",
            offline::router()
                .merge(offline_passkeys::router())
                .merge(offline_grants::router()),
        )
        .nest(
            "/api/v1/sales",
            sales::router().merge(sales_adjustments::router()),
        )
        .nest("/api/v1/tax", tax::router())
        .nest("/api/v1/sync", sync::router())
        .nest("/api/v1/users", users::router())
        .with_state(state)
        .nest(
            "/api",
            Router::new().fallback(|| async { axum::http::StatusCode::NOT_FOUND }),
        )
        .fallback_service(
            ServeDir::new(config.web_dir.clone())
                .append_index_html_on_directories(true)
                .not_found_service(ServeFile::new(config.web_dir.join("index.html"))),
        );

    App {
        router,
        host: config.host,
        port: config.port,
    }
}
