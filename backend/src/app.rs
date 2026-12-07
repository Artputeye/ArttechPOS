use axum::{Router, routing::get};
use sqlx::PgPool;

pub mod auth;
pub mod authz;
mod health;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub auth: auth::AuthConfig,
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
        },
    };

    let router = Router::new()
        .route("/health/live", get(health::live))
        .route("/health/ready", get(health::ready))
        .nest("/api/v1/auth", auth::router())
        .with_state(state);

    App {
        router,
        host: config.host,
        port: config.port,
    }
}
