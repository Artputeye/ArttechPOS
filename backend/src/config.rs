use anyhow::{Context, bail};

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub database_max_connections: u32,
    pub auth_jwt_secret: String,
    pub access_token_ttl_seconds: u64,
    pub refresh_token_ttl_days: i64,
}

impl AppConfig {
    pub fn from_env() -> anyhow::Result<Self> {
        let host = std::env::var("APP_HOST").unwrap_or_else(|_| "0.0.0.0".to_owned());
        let port = parse_env("APP_PORT", 8080_u16)?;
        let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
        let database_max_connections = parse_env("DATABASE_MAX_CONNECTIONS", 10_u32)?;
        let auth_jwt_secret = std::env::var("AUTH_JWT_SECRET")
            .context("AUTH_JWT_SECRET must be set (use a random secret of at least 32 bytes)")?;
        let access_token_ttl_seconds = parse_env("AUTH_ACCESS_TOKEN_TTL_SECONDS", 900_u64)?;
        let refresh_token_ttl_days = parse_env("AUTH_REFRESH_TOKEN_TTL_DAYS", 30_i64)?;

        if database_max_connections == 0 {
            bail!("DATABASE_MAX_CONNECTIONS must be greater than zero");
        }
        if auth_jwt_secret.len() < 32 {
            bail!("AUTH_JWT_SECRET must contain at least 32 bytes");
        }
        if access_token_ttl_seconds == 0 || refresh_token_ttl_days <= 0 {
            bail!("Authentication token lifetimes must be greater than zero");
        }

        Ok(Self {
            host,
            port,
            database_url,
            database_max_connections,
            auth_jwt_secret,
            access_token_ttl_seconds,
            refresh_token_ttl_days,
        })
    }
}

fn parse_env<T>(key: &str, default: T) -> anyhow::Result<T>
where
    T: std::str::FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    match std::env::var(key) {
        Ok(value) => value
            .parse()
            .with_context(|| format!("{key} has an invalid value")),
        Err(std::env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(error).with_context(|| format!("failed to read {key}")),
    }
}
