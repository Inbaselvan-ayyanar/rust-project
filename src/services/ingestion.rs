/// Ingestion service.
///
/// Validates preconditions and spawns the async ingestion pipeline.
/// Returns immediately — the pipeline runs in the background.

use crate::{
    db,
    domain::repository::IngestionStatus,
    errors::AppError,
    ingestion::{
        chunker::ChunkConfig,
        embedder::Embedder,
        github::GitHubClient,
        pipeline::{run_ingestion, PipelineConfig},
    },
};
use qdrant_client::Qdrant;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

/// Trigger ingestion for a repository that belongs to a project.
///
/// Guards:
///   - project must exist
///   - repo must be associated with the project
///   - repo must not already be running or completed
///
/// Returns Ok(true)  if ingestion was started.
/// Returns Ok(false) if it was skipped (already completed or running).
pub async fn trigger_ingestion(
    pool:       &PgPool,
    qdrant:     Arc<Qdrant>,
    embedder:   Arc<Embedder>,
    github_token: Option<String>,
    project_id: Uuid,
    repo_id:    Uuid,
    collection: String,
    max_file_size_bytes: u64,
    concurrency: usize,
    batch_size:  usize,
) -> Result<bool, AppError> {
    // Ensure the project exists.
    db::projects::find_project_by_id(pool, project_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Project not found".into()))?;

    // Ensure the repository exists.
    let repo = db::repositories::find_repository_by_id(pool, repo_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Repository not found".into()))?;

    // Ensure the repo is associated with this project.
    let associated =
        db::project_repositories::project_repository_exists(pool, project_id, repo_id)
            .await?;
    if !associated {
        return Err(AppError::NotFound(
            "Repository is not associated with this project".into(),
        ));
    }

    // Skip if already running or completed.
    let status = repo
        .status()
        .map_err(|e| AppError::Internal(e))?;

    match status {
        IngestionStatus::Running => {
            tracing::info!("ingestion already running for repo {}", repo_id);
            return Ok(false);
        }
        IngestionStatus::Completed => {
            tracing::info!("repo {} already ingested — skipping", repo_id);
            return Ok(false);
        }
        _ => {}
    }

    // Build GitHub client.
    let github = GitHubClient::new(github_token)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let config = PipelineConfig {
        collection_name: collection,
        max_file_size_bytes,
        concurrency,
        batch_size,
        chunk_config: ChunkConfig::default(),
    };

    let pool_clone = pool.clone();

    // Spawn the pipeline as a background task.
    tokio::spawn(async move {
        if let Err(e) = run_ingestion(
            pool_clone,
            qdrant,
            embedder,
            github,
            repo_id,
            repo.owner.clone(),
            repo.name.clone(),
            repo.default_branch.clone(),
            config,
        )
        .await
        {
            tracing::error!("ingestion failed for repo {}: {}", repo_id, e);
        }
    });

    Ok(true)
}
