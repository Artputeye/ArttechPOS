use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::auth::AuthConfig;

/// Consume account and client-IP buckets atomically. Raw identifiers are never persisted.
pub async fn consume(
    pool: &PgPool,
    config: &AuthConfig,
    identifier: &str,
    client_ip: &str,
) -> anyhow::Result<Option<u64>> {
    let mut buckets = vec![
        (
            "account",
            key("account", identifier),
            config.login_max_attempts,
        ),
        ("ip", key("ip", client_ip), config.login_ip_max_attempts),
    ];
    // A stable lock order prevents deadlocks when two login requests overlap.
    buckets.sort_by(|left, right| left.0.cmp(right.0));

    let mut tx = pool.begin().await?;
    let retention_seconds = config
        .login_window_seconds
        .saturating_add(config.login_lockout_seconds) as f64;
    sqlx::query(
        "DELETE FROM auth_login_rate_limit WHERE updated_at < NOW() - make_interval(secs => $1)",
    )
    .bind(retention_seconds)
    .execute(&mut *tx)
    .await?;
    let mut retry_after = None;
    for (kind, bucket_key, max_attempts) in buckets {
        let blocked_until = sqlx::query_scalar::<_, Option<DateTime<Utc>>>(
            "INSERT INTO auth_login_rate_limit AS existing
                (bucket_kind, bucket_key, window_started_at, attempt_count, blocked_until, updated_at)
             VALUES ($1, $2, NOW(), 1, NULL, NOW())
             ON CONFLICT (bucket_kind, bucket_key) DO UPDATE SET
                window_started_at = CASE
                    WHEN existing.window_started_at <= NOW() - make_interval(secs => $4)
                    THEN NOW() ELSE existing.window_started_at END,
                attempt_count = CASE
                    WHEN existing.window_started_at <= NOW() - make_interval(secs => $4)
                    THEN 1 ELSE existing.attempt_count + 1 END,
                blocked_until = CASE
                    WHEN existing.blocked_until > NOW() THEN existing.blocked_until
                    WHEN existing.window_started_at <= NOW() - make_interval(secs => $4)
                    THEN NULL
                    WHEN existing.attempt_count + 1 > $3
                    THEN NOW() + make_interval(secs => $5)
                    ELSE NULL END,
                updated_at = NOW()
             RETURNING blocked_until",
        )
        .bind(kind)
        .bind(bucket_key)
        .bind(max_attempts)
        .bind(config.login_window_seconds as f64)
        .bind(config.login_lockout_seconds as f64)
        .fetch_one(&mut *tx)
        .await?;

        if let Some(until) = blocked_until.filter(|until| *until > Utc::now()) {
            let seconds = (until - Utc::now()).num_seconds().max(1) as u64;
            retry_after = Some(retry_after.unwrap_or(0_u64).max(seconds));
        }
    }
    tx.commit().await?;
    Ok(retry_after)
}

pub async fn clear_account(pool: &PgPool, identifier: &str) -> anyhow::Result<()> {
    sqlx::query(
        "DELETE FROM auth_login_rate_limit WHERE bucket_kind = 'account' AND bucket_key = $1",
    )
    .bind(key("account", identifier))
    .execute(pool)
    .await?;
    Ok(())
}

fn key(kind: &str, value: &str) -> Vec<u8> {
    let mut digest = Sha256::new();
    digest.update(b"arttechpos:login:");
    digest.update(kind.as_bytes());
    digest.update(b":");
    digest.update(value.as_bytes());
    digest.finalize().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_keys_are_stable_and_domain_separated() {
        assert_eq!(key("account", "manager"), key("account", "manager"));
        assert_ne!(key("account", "manager"), key("ip", "manager"));
        assert_ne!(key("account", "manager"), key("account", "cashier"));
        assert_ne!(key("account", "manager"), b"manager");
    }
}
