use crate::config::AppConfig;
use crate::ingestion::embedder::Embedder;
use anyhow::{Context, Result};
use deadpool_redis::{Config as RedisConfig, Pool as RedisPool, Runtime};
use qdrant_client::Qdrant;
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::time::Duration;

/// Initialise and return the PostgreSQL connection pool.
pub async fn init_postgres(cfg: &AppConfig) -> Result<PgPool> {
    tracing::info!("connecting to PostgreSQL…");

    let pool = PgPoolOptions::new()
        .max_connections(cfg.db_max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&cfg.database_url)
        .await
        .context("failed to connect to PostgreSQL")?;

    // Verify the connection is live.
    sqlx::query("SELECT 1")
        .execute(&pool)
        .await
        .context("PostgreSQL health check failed")?;

    tracing::info!("PostgreSQL connection pool ready");
    Ok(pool)
}

/// Initialise and return the Redis connection pool.
pub async fn init_redis(cfg: &AppConfig) -> Result<RedisPool> {
    tracing::info!("connecting to Redis…");

    let redis_cfg = RedisConfig::from_url(&cfg.redis_url);
    let pool = redis_cfg
        .create_pool(Some(Runtime::Tokio1))
        .context("failed to create Redis connection pool")?;

    // Verify by pinging.
    let mut conn = pool
        .get()
        .await
        .context("failed to acquire Redis connection")?;

    deadpool_redis::redis::cmd("PING")
        .query_async::<String>(&mut conn)
        .await
        .context("Redis PING failed")?;

    tracing::info!("Redis connection pool ready");
    Ok(pool)
}

/// Initialise and return the Qdrant client.
pub async fn init_qdrant(cfg: &AppConfig) -> Result<Qdrant> {
    tracing::info!("connecting to Qdrant…");

    let client = match &cfg.qdrant_api_key {
        Some(key) => Qdrant::from_url(&cfg.qdrant_url)
            .api_key(key.clone())
            .build()
            .context("failed to build Qdrant client")?,
        None => Qdrant::from_url(&cfg.qdrant_url)
            .build()
            .context("failed to build Qdrant client")?,
    };

    // Verify by listing collections (lightweight call).
    client
        .list_collections()
        .await
        .context("Qdrant health check failed")?;

    tracing::info!("Qdrant client ready");
    Ok(client)
}

/// Initialise the Candle embedding model.
pub async fn init_embedder(cfg: &AppConfig) -> Result<Embedder> {
    tracing::info!("loading embedding model '{}'…", cfg.embedding_model);

    // Run blocking model load on a thread pool thread so we don't
    // block the Tokio runtime.
    let model_name = cfg.embedding_model.clone();
    let cache_dir  = cfg.model_cache_dir.clone();

    let embedder = tokio::task::spawn_blocking(move || {
        Embedder::load(&model_name, &cache_dir)
    })
    .await
    .context("embedder thread panicked")?
    .context("failed to load embedding model")?;

    tracing::info!(
        "embedding model ready — dimension: {}",
        embedder.dimension
    );
    Ok(embedder)
}
