use anyhow::{Context, bail};
use webauthn_rs::prelude::{Url, Webauthn, WebauthnBuilder};

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub database_max_connections: u32,
    pub auth_jwt_secret: String,
    pub access_token_ttl_seconds: u64,
    pub refresh_token_ttl_days: i64,
    pub auth_cookie_secure: bool,
    pub auth_login_max_attempts: i32,
    pub auth_login_ip_max_attempts: i32,
    pub auth_login_window_seconds: i64,
    pub auth_login_lockout_seconds: i64,
    pub auth_trusted_proxy_ips: Vec<ipnet::IpNet>,
    pub webauthn: Option<Webauthn>,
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
        let auth_cookie_secure = parse_env("AUTH_COOKIE_SECURE", false)?;
        let auth_login_max_attempts = parse_env("AUTH_LOGIN_MAX_ATTEMPTS", 5_i32)?;
        let auth_login_ip_max_attempts = parse_env("AUTH_LOGIN_IP_MAX_ATTEMPTS", 30_i32)?;
        let auth_login_window_seconds = parse_env("AUTH_LOGIN_WINDOW_SECONDS", 900_i64)?;
        let auth_login_lockout_seconds = parse_env("AUTH_LOGIN_LOCKOUT_SECONDS", 900_i64)?;
        let auth_trusted_proxy_ips = parse_trusted_proxy_ips()?;
        let webauthn = parse_webauthn_config()?;

        if database_max_connections == 0 {
            bail!("DATABASE_MAX_CONNECTIONS must be greater than zero");
        }
        if auth_jwt_secret.len() < 32 {
            bail!("AUTH_JWT_SECRET must contain at least 32 bytes");
        }
        if access_token_ttl_seconds == 0 || refresh_token_ttl_days <= 0 {
            bail!("Authentication token lifetimes must be greater than zero");
        }
        if auth_login_max_attempts <= 0
            || auth_login_ip_max_attempts <= 0
            || auth_login_window_seconds <= 0
            || auth_login_lockout_seconds <= 0
        {
            bail!("Authentication login rate-limit settings must be greater than zero");
        }

        Ok(Self {
            host,
            port,
            database_url,
            database_max_connections,
            auth_jwt_secret,
            access_token_ttl_seconds,
            refresh_token_ttl_days,
            auth_cookie_secure,
            auth_login_max_attempts,
            auth_login_ip_max_attempts,
            auth_login_window_seconds,
            auth_login_lockout_seconds,
            auth_trusted_proxy_ips,
            webauthn,
        })
    }
}

fn parse_webauthn_config() -> anyhow::Result<Option<Webauthn>> {
    let rp_id = std::env::var("WEBAUTHN_RP_ID").ok();
    let rp_origin = std::env::var("WEBAUTHN_RP_ORIGIN").ok();

    match (rp_id, rp_origin) {
        (None, None) => Ok(None),
        (Some(rp_id), Some(rp_origin)) => {
            if rp_id.trim().is_empty() {
                bail!("WEBAUTHN_RP_ID must not be empty");
            }
            let origin =
                Url::parse(&rp_origin).context("WEBAUTHN_RP_ORIGIN must be a valid URL")?;
            let builder = WebauthnBuilder::new(rp_id.trim(), &origin)
                .context("invalid WebAuthn relying-party configuration")?;
            Ok(Some(
                builder
                    .build()
                    .context("failed to build WebAuthn relying party")?,
            ))
        }
        _ => bail!("WEBAUTHN_RP_ID and WEBAUTHN_RP_ORIGIN must be configured together"),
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

fn parse_trusted_proxy_ips() -> anyhow::Result<Vec<ipnet::IpNet>> {
    match std::env::var("AUTH_TRUSTED_PROXY_IPS") {
        Ok(value) => parse_trusted_proxy_ips_value(&value),
        Err(std::env::VarError::NotPresent) => Ok(Vec::new()),
        Err(error) => Err(error).context("failed to read AUTH_TRUSTED_PROXY_IPS"),
    }
}

fn parse_trusted_proxy_ips_value(value: &str) -> anyhow::Result<Vec<ipnet::IpNet>> {
    let networks = value
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            entry.parse::<ipnet::IpNet>().with_context(|| {
                format!("AUTH_TRUSTED_PROXY_IPS contains an invalid IP or CIDR: {entry}")
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    if networks.iter().any(|network| network.prefix_len() == 0) {
        bail!("AUTH_TRUSTED_PROXY_IPS must not contain a default route (0.0.0.0/0 or ::/0)");
    }

    Ok(networks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trusted_proxy_networks_accept_explicit_ipv4_and_ipv6_ranges() {
        let networks = parse_trusted_proxy_ips_value("127.0.0.1/32, 2001:db8::/32")
            .expect("valid trusted proxy networks");
        assert_eq!(networks.len(), 2);
    }

    #[test]
    fn trusted_proxy_networks_reject_default_routes() {
        assert!(parse_trusted_proxy_ips_value("0.0.0.0/0").is_err());
        assert!(parse_trusted_proxy_ips_value("::/0").is_err());
    }

    #[test]
    fn trusted_proxy_networks_reject_invalid_entries() {
        assert!(parse_trusted_proxy_ips_value("not-an-ip").is_err());
    }
}
