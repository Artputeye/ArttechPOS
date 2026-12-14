from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

def replace_once(relative_path: str, old: str, new: str) -> None:
    path = ROOT / relative_path
    content = path.read_text(encoding="utf-8")
    count = content.count(old)
    if count != 1:
        raise RuntimeError(f"{relative_path}: expected one match, found {count}: {old[:100]!r}")
    path.write_text(content.replace(old, new), encoding="utf-8", newline="")

replace_once(
    "backend/Cargo.toml",
    'tower = { version = "0.5", features = ["util"] }',
    'tower = { version = "0.5", features = ["util"] }\ntower-http = { version = "0.6", features = ["fs"] }',
)
replace_once(
    "backend/src/config.rs",
    "use anyhow::{Context, bail};",
    "use anyhow::{Context, bail};\nuse std::path::PathBuf;",
)
replace_once(
    "backend/src/config.rs",
    "    pub port: u16,\n    pub database_url: String,",
    "    pub port: u16,\n    pub web_dir: PathBuf,\n    pub database_url: String,",
)
replace_once(
    "backend/src/config.rs",
    '        let port = parse_env("APP_PORT", 8080_u16)?;\n        let database_url',
    '        let port = parse_env("APP_PORT", 8080_u16)?;\n        let web_dir = std::env::var_os("APP_WEB_DIR")\n            .map(PathBuf::from)\n            .unwrap_or_else(|| PathBuf::from("web"));\n        let database_url',
)
replace_once(
    "backend/src/config.rs",
    "            host,\n            port,\n            database_url,",
    "            host,\n            port,\n            web_dir,\n            database_url,",
)
replace_once(
    "backend/src/app.rs",
    "use axum::{Router, routing::get};",
    "use axum::{Router, routing::get};\nuse tower_http::services::ServeDir;",
)
old = '''    let router = Router::new()
        .route("/health/live", get(health::live))
        .route("/health/ready", get(health::ready))
        .nest("/api/v1/auth", auth::router())
        .nest("/api/v1/business", business::router())
        .nest("/api/v1/catalogue", catalogue::router())
        .nest("/api/v1/inventory", inventory::router())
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
        .with_state(state);
'''
new = '''    let router = Router::new()
        .route("/health/live", get(health::live))
        .route("/health/ready", get(health::ready))
        .nest("/api/v1/auth", auth::router())
        .nest("/api/v1/business", business::router())
        .nest("/api/v1/catalogue", catalogue::router())
        .nest("/api/v1/inventory", inventory::router())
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
        .fallback_service(ServeDir::new(config.web_dir));
'''
replace_once("backend/src/app.rs", old, new)

print("Applied production static hosting configuration.")
