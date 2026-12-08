use axum::{Router, routing::get};
use sqlx::PgPool;
use webauthn_rs::prelude::Webauthn;

pub mod auth;
pub mod authz;
pub mod business;
pub mod catalogue;
mod client_ip;
mod health;
pub mod inventory;
mod login_rate_limit;
pub mod offline;
pub mod offline_passkeys;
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
    };

    let router = Router::new()
        .route("/health/live", get(health::live))
        .route("/health/ready", get(health::ready))
        .nest("/api/v1/auth", auth::router())
        .nest("/api/v1/business", business::router())
        .nest("/api/v1/catalogue", catalogue::router())
        .nest("/api/v1/inventory", inventory::router())
        .nest(
            "/api/v1/offline",
            offline::router().merge(offline_passkeys::router()),
        )
        .nest(
            "/api/v1/sales",
            sales::router().merge(sales_adjustments::router()),
        )
        .nest("/api/v1/tax", tax::router())
        .nest("/api/v1/sync", sync::router())
        .nest("/api/v1/users", users::router())
        .with_state(state);

    App {
        router,
        host: config.host,
        port: config.port,
    }
}
