use crate::config::AppConfig;
use crate::ingestion::embedder::Embedder;
use crate::llm::openai::LlmClient;
use deadpool_redis::Pool as RedisPool;
use qdrant_client::Qdrant;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub config:   Arc<AppConfig>,
    pub db:       PgPool,
    pub redis:    RedisPool,
    pub qdrant:   Arc<Qdrant>,
    pub embedder: Arc<Embedder>,
    pub llm:      LlmClient,
}

impl AppState {
    pub fn new(
        config:   AppConfig,
        db:       PgPool,
        redis:    RedisPool,
        qdrant:   Qdrant,
        embedder: Embedder,
        llm:      LlmClient,
    ) -> Self {
        Self {
            config:   Arc::new(config),
            db,
            redis,
            qdrant:   Arc::new(qdrant),
            embedder: Arc::new(embedder),
            llm,
        }
    }
}
