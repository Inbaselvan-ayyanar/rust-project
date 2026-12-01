/// Ingestion pipeline coordinator.
///
/// Orchestrates the full flow for one repository:
///   GitHub API → filter → chunk → embed → upsert to Qdrant → update PG status
///
/// Runs as an async Tokio task so the HTTP handler returns 202 immediately
/// and the caller can poll GET /repositories/{id}/status for progress.

use crate::{
    db,
    domain::repository::IngestionStatus,
    ingestion::{
        chunker::{chunk_file, ChunkConfig},
        embedder::Embedder,
        filter::{detect_language, should_process},
        github::GitHubClient,
    },
    vector::store::{ensure_collection, upsert_chunks, ChunkPoint},
};
use anyhow::Result;
use chrono::Utc;
use futures::stream::{self, StreamExt};
use qdrant_client::Qdrant;
use sqlx::PgPool;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use uuid::Uuid;

/// Configuration passed into the pipeline.
#[derive(Debug, Clone)]
pub struct PipelineConfig {
    pub collection_name:    String,
    pub max_file_size_bytes: u64,
    pub concurrency:        usize,
    pub batch_size:         usize,
    pub chunk_config:       ChunkConfig,
}

/// Progress counters exposed for the status endpoint.
#[derive(Debug, Default)]
pub struct IngestionProgress {
    pub total_files:     AtomicUsize,
    pub processed_files: AtomicUsize,
    pub total_chunks:    AtomicUsize,
    pub failed_files:    AtomicUsize,
}

/// Run the full ingestion pipeline for one repository.
///
/// This function is meant to be spawned with `tokio::spawn`.
/// It updates the repository's ingestion_status in Postgres at every
/// stage so the status endpoint always reflects current progress.
pub async fn run_ingestion(
    pool:     PgPool,
    qdrant:   Arc<Qdrant>,
    embedder: Arc<Embedder>,
    github:   GitHubClient,
    repo_id:  Uuid,
    owner:    String,
    repo:     String,
    branch:   String,
    config:   PipelineConfig,
) -> Result<()> {
    tracing::info!("starting ingestion for {}/{}", owner, repo);

    // ── Mark as running ───────────────────────────────────────────────────────
    db::repositories::update_ingestion_status(
        &pool,
        repo_id,
        IngestionStatus::Running,
    )
    .await?;

    // ── Ensure Qdrant collection exists ───────────────────────────────────────
    ensure_collection(
        &qdrant,
        &config.collection_name,
        embedder.dimension as u64,
    )
    .await?;

    // ── Fetch file tree ───────────────────────────────────────────────────────
    let tree = match github.fetch_file_tree(&owner, &repo, &branch).await {
        Ok(t) => t,
        Err(e) => {
            tracing::error!("failed to fetch file tree for {}/{}: {}", owner, repo, e);
            db::repositories::update_ingestion_status(
                &pool,
                repo_id,
                IngestionStatus::Failed,
            )
            .await?;
            return Err(e);
        }
    };

    // ── Filter to processable files ───────────────────────────────────────────
    let files_to_process: Vec<_> = tree
        .into_iter()
        .filter(|entry| {
            should_process(&entry.path, entry.size, config.max_file_size_bytes)
        })
        .collect();

    let total_files = files_to_process.len();
    tracing::info!(
        "{}/{}: {} files to process after filtering",
        owner, repo, total_files
    );

    if total_files == 0 {
        tracing::warn!("no processable files found for {}/{}", owner, repo);
        db::repositories::update_ingested_at(&pool, repo_id, Utc::now()).await?;
        return Ok(());
    }

    // Shared progress counters.
    let progress = Arc::new(IngestionProgress {
        total_files: AtomicUsize::new(total_files),
        ..Default::default()
    });

    // ── Fetch file contents concurrently ─────────────────────────────────────
    let github    = Arc::new(github);
    let owner_arc = Arc::new(owner.clone());
    let repo_arc  = Arc::new(repo.clone());
    let branch_arc = Arc::new(branch.clone());
    let config_arc = Arc::new(config.clone());
    let progress_arc = Arc::clone(&progress);

    // Collect all chunks from all files.
    let all_chunks: Vec<ChunkPoint> = stream::iter(files_to_process)
        .map(|entry| {
            let github     = Arc::clone(&github);
            let owner      = Arc::clone(&owner_arc);
            let repo       = Arc::clone(&repo_arc);
            let branch     = Arc::clone(&branch_arc);
            let cfg        = Arc::clone(&config_arc);
            let progress   = Arc::clone(&progress_arc);
            let repo_id    = repo_id;

            async move {
                let result = github
                    .fetch_file_content(&owner, &repo, &entry.path, &branch)
                    .await;

                match result {
                    Ok(Some(file)) => {
                        let language = detect_language(&file.path);
                        let chunks   = chunk_file(
                            &file.content,
                            language,
                            &cfg.chunk_config,
                        );

                        progress.processed_files.fetch_add(1, Ordering::Relaxed);
                        progress.total_chunks.fetch_add(chunks.len(), Ordering::Relaxed);

                        // Convert to ChunkPoints (without embeddings yet).
                        chunks
                            .into_iter()
                            .map(|chunk| ChunkPoint {
                                repo_id,
                                file_path:   file.path.clone(),
                                start_line:  chunk.start_line,
                                end_line:    chunk.end_line,
                                language:    language.to_string(),
                                content:     chunk.content,
                                chunk_index: chunk.chunk_index,
                                embedding:   vec![],  // filled in next step
                            })
                            .collect::<Vec<_>>()
                    }
                    Ok(None) => {
                        progress.processed_files.fetch_add(1, Ordering::Relaxed);
                        vec![]
                    }
                    Err(e) => {
                        tracing::warn!("failed to fetch {}: {}", entry.path, e);
                        progress.failed_files.fetch_add(1, Ordering::Relaxed);
                        vec![]
                    }
                }
            }
        })
        .buffer_unordered(config_arc.concurrency)
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .flatten()
        .collect();

    tracing::info!(
        "{}/{}: {} total chunks to embed",
        owner, repo, all_chunks.len()
    );

    if all_chunks.is_empty() {
        db::repositories::update_ingested_at(&pool, repo_id, Utc::now()).await?;
        return Ok(());
    }

    // ── Generate embeddings in batches ────────────────────────────────────────
    let texts: Vec<String> = all_chunks
        .iter()
        .map(|c| c.content.clone())
        .collect();

    let mut embedded_chunks: Vec<ChunkPoint> = Vec::with_capacity(all_chunks.len());

    for (batch_idx, (chunk_batch, text_batch)) in all_chunks
        .chunks(config_arc.batch_size)
        .zip(texts.chunks(config_arc.batch_size))
        .enumerate()
    {
        tracing::debug!(
            "embedding batch {}, size {}",
            batch_idx, text_batch.len()
        );

        let embeddings = embedder
            .embed_batch(&text_batch.to_vec())
            .map_err(|e| anyhow::anyhow!("embedding failed: {}", e))?;

        for (mut chunk, embedding) in chunk_batch.iter().cloned().zip(embeddings) {
            chunk.embedding = embedding;
            embedded_chunks.push(chunk);
        }
    }

    // ── Upsert into Qdrant in batches ─────────────────────────────────────────
    for batch in embedded_chunks.chunks(config_arc.batch_size) {
        upsert_chunks(&qdrant, &config_arc.collection_name, batch.to_vec()).await?;
    }

    // ── Mark as completed ─────────────────────────────────────────────────────
    db::repositories::update_ingested_at(&pool, repo_id, Utc::now()).await?;

    tracing::info!(
        "ingestion complete for {}/{}: {} chunks indexed",
        owner, repo, embedded_chunks.len()
    );

    Ok(())
}
