use anyhow::{Context, bail};
use std::path::PathBuf;
use webauthn_rs::prelude::{Url, Webauthn, WebauthnBuilder};

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub web_dir: PathBuf,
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
    pub webauthn_rp_id: Option<String>,
    pub webauthn_rp_origin: Option<String>,
    pub offline_grant_signing_key: Option<[u8; 32]>,
    pub offline_grant_key_id: Option<String>,
}

impl AppConfig {
    pub fn from_env() -> anyhow::Result<Self> {
        let host = std::env::var("APP_HOST").unwrap_or_else(|_| "0.0.0.0".to_owned());
        let port = parse_env("APP_PORT", 8080_u16)?;
        let web_dir = std::env::var_os("APP_WEB_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("web"));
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
        let webauthn_rp_id = std::env::var("WEBAUTHN_RP_ID").ok();
        let webauthn_rp_origin = std::env::var("WEBAUTHN_RP_ORIGIN").ok();
        let (offline_grant_signing_key, offline_grant_key_id) =
            parse_offline_grant_signing_config()?;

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
            web_dir,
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
            webauthn_rp_id,
            webauthn_rp_origin,
            offline_grant_signing_key,
            offline_grant_key_id,
        })
    }
}

fn parse_offline_grant_signing_config() -> anyhow::Result<(Option<[u8; 32]>, Option<String>)> {
    parse_offline_grant_signing_config_values(
        std::env::var("OFFLINE_GRANT_SIGNING_KEY").ok().as_deref(),
        std::env::var("OFFLINE_GRANT_KEY_ID").ok().as_deref(),
    )
}

fn parse_offline_grant_signing_config_values(
    key: Option<&str>,
    key_id: Option<&str>,
) -> anyhow::Result<(Option<[u8; 32]>, Option<String>)> {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    match (key, key_id) {
        (None, None) => Ok((None, None)),
        (Some(encoded), Some(id)) => {
            if id.trim().is_empty() || id.len() > 64 {
                bail!("OFFLINE_GRANT_KEY_ID must contain 1 to 64 non-whitespace characters");
            }
            let bytes = URL_SAFE_NO_PAD
                .decode(encoded.trim())
                .context("OFFLINE_GRANT_SIGNING_KEY must be base64url without padding")?;
            let secret: [u8; 32] = bytes.try_into().map_err(|_| {
                anyhow::anyhow!("OFFLINE_GRANT_SIGNING_KEY must decode to exactly 32 bytes")
            })?;
            p256::ecdsa::SigningKey::from_slice(&secret)
                .context("OFFLINE_GRANT_SIGNING_KEY must be a valid P-256 private scalar")?;
            Ok((Some(secret), Some(id.to_owned())))
        }
        _ => {
            bail!("OFFLINE_GRANT_SIGNING_KEY and OFFLINE_GRANT_KEY_ID must be configured together")
        }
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
    fn offline_grant_signing_config_is_optional_only_when_both_values_are_absent() {
        assert_eq!(
            parse_offline_grant_signing_config_values(None, None).unwrap(),
            (None, None)
        );
        assert!(parse_offline_grant_signing_config_values(Some("AQ"), None).is_err());
        assert!(parse_offline_grant_signing_config_values(None, Some("key-1")).is_err());
    }

    #[test]
    fn offline_grant_signing_config_validates_key_encoding_and_scalar() {
        use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
        let valid_scalar =
            URL_SAFE_NO_PAD.encode([0u8; 31].into_iter().chain([1]).collect::<Vec<_>>());
        let parsed =
            parse_offline_grant_signing_config_values(Some(&valid_scalar), Some("grant-key-1"))
                .unwrap();
        assert!(parsed.0.is_some());
        assert_eq!(parsed.1.as_deref(), Some("grant-key-1"));
        assert!(
            parse_offline_grant_signing_config_values(Some("not-base64!"), Some("key-1")).is_err()
        );
        assert!(parse_offline_grant_signing_config_values(Some("AQ"), Some("key-1")).is_err());
        assert!(
            parse_offline_grant_signing_config_values(
                Some(&URL_SAFE_NO_PAD.encode([0u8; 32])),
                Some("key-1")
            )
            .is_err()
        );
        assert!(parse_offline_grant_signing_config_values(Some(&valid_scalar), Some(" ")).is_err());
    }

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
