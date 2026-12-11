use anyhow::{Context, bail};
use argon2::{
    Argon2, PasswordHasher,
    password_hash::{SaltString, rand_core::OsRng},
};
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
    let username = required_env("BOOTSTRAP_MANAGER_USERNAME")?;
    let email = std::env::var("BOOTSTRAP_MANAGER_EMAIL")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let display_name = required_env("BOOTSTRAP_MANAGER_DISPLAY_NAME")?;
    let password = required_env("BOOTSTRAP_MANAGER_PASSWORD")?;
    if password.len() < 8 {
        bail!("BOOTSTRAP_MANAGER_PASSWORD must be at least 8 characters");
    }
    if username.len() > 80 || display_name.len() > 160 {
        bail!("Manager username or display name exceeds the database limit");
    }

    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .context("failed to connect to ArttechPOS database")?;

    let mut tx = pool.begin().await?;
    let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM app_user")
        .fetch_one(&mut *tx)
        .await?;
    if user_count != 0 {
        if std::env::var("BOOTSTRAP_MANAGER_RESET_EXISTING").as_deref() != Ok("1") {
            bail!(
                "Bootstrap refused: app_user is not empty; set BOOTSTRAP_MANAGER_RESET_EXISTING=1 only for an intentional password reset"
            );
        }

        let salt = SaltString::generate(&mut OsRng);
        let password_hash = Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|error| anyhow::anyhow!(error.to_string()))?
            .to_string();
        let updated = sqlx::query(
            "UPDATE app_user
             SET password_hash = $2, password_reset_required = FALSE,
                 auth_version = auth_version + 1, updated_at = NOW()
             WHERE username = $1 OR email = $1",
        )
        .bind(&username)
        .bind(password_hash)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            bail!(
                "Password reset expected exactly one matching account; no password change was confirmed"
            );
        }
        tx.commit().await?;
        pool.close().await;
        println!(
            "Existing Manager password updated from the environment. Secret was not displayed or logged."
        );
        return Ok(());
    }

    let manager_role_id: Uuid = sqlx::query_scalar("SELECT id FROM role WHERE code = 'manager'")
        .fetch_one(&mut *tx)
        .await
        .context("Manager role is missing; apply database migrations first")?;

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| anyhow::anyhow!(error.to_string()))?
        .to_string();
    let user_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO app_user (id, username, email, password_hash, display_name)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(username)
    .bind(email)
    .bind(password_hash)
    .bind(display_name)
    .execute(&mut *tx)
    .await?;

    sqlx::query("INSERT INTO user_role (user_id, role_id) VALUES ($1, $2)")
        .bind(user_id)
        .bind(manager_role_id)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        "INSERT INTO audit_log (id, actor_user_id, action, entity_type, entity_id, reason)
         VALUES ($1, $2, 'auth.manager.bootstrapped', 'app_user', $2, 'One-time initial manager bootstrap')",
    )
    .bind(Uuid::new_v4())
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    pool.close().await;
    println!("Initial Manager account created. Password was not displayed or logged.");
    Ok(())
}

fn required_env(key: &str) -> anyhow::Result<String> {
    let value = std::env::var(key).with_context(|| format!("{key} must be set"))?;
    if value.trim().is_empty() {
        bail!("{key} must not be empty");
    }
    Ok(value)
}
