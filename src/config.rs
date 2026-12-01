use anyhow::{Context, Result};
use dotenvy::dotenv;
use std::env;

/// Central configuration loaded from environment variables.
/// Every field maps directly to a variable in `.env`.
#[derive(Debug, Clone)]
pub struct AppConfig {
    // Server
    pub host: String,
    pub port: u16,

    // PostgreSQL
    pub database_url: String,
    pub db_max_connections: u32,

    // Redis
    pub redis_url: String,

    // Qdrant
    pub qdrant_url: String,
    pub qdrant_api_key: Option<String>,
    pub qdrant_collection: String,

    // LLM (used in Phase 5)
    pub llm_api_key: String,
    pub llm_model: String,
    pub llm_base_url: String,

    // GitHub (used in Phase 4)
    pub github_token: Option<String>,

    // Embeddings (Phase 4)
    pub embedding_model:       String,
    pub embedding_batch_size:  usize,
    pub ingestion_concurrency: usize,
    pub max_file_size_bytes:   u64,
    pub model_cache_dir:       String,

    // JWT (used in Phase 6)
    pub jwt_secret: String,
    pub jwt_expiry_seconds: u64,

    // Application
    pub rust_log: String,
}

impl AppConfig {
    /// Load configuration from the environment, optionally reading a `.env` file first.
    pub fn load() -> Result<Self> {
        // Best-effort: load .env if present; silently continue if absent.
        let _ = dotenv();

        Ok(Self {
            // Server
            host: env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string()),
            port: env::var("PORT")
                .unwrap_or_else(|_| "8080".to_string())
                .parse::<u16>()
                .context("PORT must be a valid u16")?,

            // PostgreSQL
            database_url: env::var("DATABASE_URL")
                .context("DATABASE_URL must be set")?,
            db_max_connections: env::var("DB_MAX_CONNECTIONS")
                .unwrap_or_else(|_| "10".to_string())
                .parse::<u32>()
                .context("DB_MAX_CONNECTIONS must be a valid u32")?,

            // Redis
            redis_url: env::var("REDIS_URL")
                .unwrap_or_else(|_| "redis://127.0.0.1:6379".to_string()),

            // Qdrant
            qdrant_url: env::var("QDRANT_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:6334".to_string()),
            qdrant_api_key: env::var("QDRANT_API_KEY").ok(),
            qdrant_collection: env::var("QDRANT_COLLECTION")
                .unwrap_or_else(|_| "repository_chunks".to_string()),

            // LLM
            llm_api_key: env::var("LLM_API_KEY")
                .unwrap_or_else(|_| "placeholder".to_string()),
            llm_model: env::var("LLM_MODEL")
                .unwrap_or_else(|_| "gpt-4o-mini".to_string()),
            llm_base_url: env::var("LLM_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".to_string()),

            // GitHub
            github_token: env::var("GITHUB_TOKEN").ok(),

            // Embeddings
            embedding_model: env::var("EMBEDDING_MODEL")
                .unwrap_or_else(|_| "BAAI/bge-small-en-v1.5".to_string()),
            embedding_batch_size: env::var("EMBEDDING_BATCH_SIZE")
                .unwrap_or_else(|_| "32".to_string())
                .parse::<usize>()
                .context("EMBEDDING_BATCH_SIZE must be a valid usize")?,
            ingestion_concurrency: env::var("INGESTION_CONCURRENCY")
                .unwrap_or_else(|_| "5".to_string())
                .parse::<usize>()
                .context("INGESTION_CONCURRENCY must be a valid usize")?,
            max_file_size_bytes: env::var("MAX_FILE_SIZE_BYTES")
                .unwrap_or_else(|_| "512000".to_string())
                .parse::<u64>()
                .context("MAX_FILE_SIZE_BYTES must be a valid u64")?,
            model_cache_dir: env::var("MODEL_CACHE_DIR")
                .unwrap_or_else(|_| ".model_cache".to_string()),

            // JWT
            jwt_secret: env::var("JWT_SECRET")
                .unwrap_or_else(|_| "change-me-in-production".to_string()),
            jwt_expiry_seconds: env::var("JWT_EXPIRY_SECONDS")
                .unwrap_or_else(|_| "86400".to_string())
                .parse::<u64>()
                .context("JWT_EXPIRY_SECONDS must be a valid u64")?,

            // Logging
            rust_log: env::var("RUST_LOG")
                .unwrap_or_else(|_| "proj1=debug,tower_http=debug".to_string()),
        })
    }
}
