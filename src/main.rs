use proj1::{
    config::AppConfig,
    startup::{init_postgres, init_qdrant, init_redis, init_embedder},
    state::AppState,
    llm::openai::LlmClient,
    api,
};
use anyhow::{Context, Result};
use std::net::SocketAddr;
use tower_http::{
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[tokio::main]
async fn main() -> Result<()> {
    // ── 1. Init basic stderr logging FIRST so errors are always visible ──────
    // This runs before config loading so any startup errors print to the logs.
    tracing_subscriber::registry()
        .with(EnvFilter::new(
            std::env::var("RUST_LOG")
                .unwrap_or_else(|_| "proj1=info,tower_http=info".to_string()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    // ── 2. Load config ───────────────────────────────────────────────────────
    let cfg = AppConfig::load().map_err(|e| {
        tracing::error!("failed to load config: {}", e);
        e
    })?;

    tracing::info!("starting proj1");
    tracing::info!(
        "config loaded — host={} port={} db={}",
        cfg.host,
        cfg.port,
        cfg.database_url
            .split('@')
            .last()
            .unwrap_or("(hidden)")
    );

    // ── 3. Connect to backing services ──────────────────────────────────────
    let db = init_postgres(&cfg).await?;

    // Run migrations automatically on startup
    tracing::info!("running database migrations…");
    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .context("failed to run database migrations")?;
    tracing::info!("migrations complete");

    let redis    = init_redis(&cfg).await?;
    let qdrant   = init_qdrant(&cfg).await?;
    let embedder = init_embedder(&cfg).await?;

    let llm = LlmClient::new(
        cfg.llm_api_key.clone(),
        cfg.llm_base_url.clone(),
        cfg.llm_model.clone(),
    )?;

    // ── 4. Build shared app state ────────────────────────────────────────────
    let state = AppState::new(cfg.clone(), db, redis, qdrant, embedder, llm);

    // ── 5. Build Axum router ─────────────────────────────────────────────────
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = api::router(state)
        .layer(TraceLayer::new_for_http())
        .layer(cors);

    // ── 6. Bind and serve ────────────────────────────────────────────────────
    let addr: SocketAddr = format!("{}:{}", cfg.host, cfg.port)
        .parse()
        .expect("invalid HOST:PORT");

    tracing::info!("listening on {addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("failed to install Ctrl-C handler");
    tracing::info!("shutdown signal received — draining…");
}
