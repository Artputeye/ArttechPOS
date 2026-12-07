use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let database_url =
        std::env::var("DATABASE_URL").context("DATABASE_URL must be set for migrations")?;

    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect(&database_url)
        .await
        .context("failed to connect to the configured ArttechPOS database")?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("SQLx migrations failed; inspect the migration ledger and database state")?;

    tracing::info!("ArttechPOS database migrations are up to date");
    pool.close().await;

    Ok(())
}
