use crate::{
    db,
    domain::repository::{CreateRepository, IngestionStatus, Repository},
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

/// Parse a GitHub URL into (owner, repo_name).
fn parse_github_url(url: &str) -> Result<(String, String), AppError> {
    let url = url.trim().trim_end_matches('/').trim_end_matches(".git");

    let prefix = "https://github.com/";
    if !url.starts_with(prefix) {
        return Err(AppError::Validation(
            "GitHub URL must start with https://github.com/".into(),
        ));
    }

    let path = &url[prefix.len()..];
    let parts: Vec<&str> = path.splitn(2, '/').collect();

    if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
        return Err(AppError::Validation(
            "GitHub URL must be in the format https://github.com/owner/repo".into(),
        ));
    }

    Ok((parts[0].to_string(), parts[1].to_string()))
}

/// Add a repository to a project and automatically start ingestion.
///
/// Deduplication:
///   - If URL already exists and is completed → reuse row, skip ingestion
///   - If URL already exists and is pending/failed → reuse row, re-trigger ingestion
///   - If URL is new → create row, trigger ingestion
pub async fn add_repository_to_project(
    pool:                &PgPool,
    qdrant:              Arc<Qdrant>,
    embedder:            Arc<Embedder>,
    github_token:        Option<String>,
    project_id:          Uuid,
    github_url:          String,
    collection:          String,
    max_file_size_bytes: u64,
    concurrency:         usize,
    batch_size:          usize,
) -> Result<Repository, AppError> {
    // Ensure the project exists.
    db::projects::find_project_by_id(pool, project_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Project not found".into()))?;

    // Parse owner and repo name.
    let (owner, repo_name) = parse_github_url(&github_url)?;
    let normalised_url = format!("https://github.com/{}/{}", owner, repo_name);

    // Deduplication — reuse existing row if URL already registered.
    let (repo, is_new) =
        match db::repositories::find_repository_by_url(pool, &normalised_url).await? {
            Some(existing) => (existing, false),
            None => {
                let input = CreateRepository {
                    github_url:     normalised_url.clone(),
                    owner:          owner.clone(),
                    name:           repo_name.clone(),
                    default_branch: "main".to_string(),
                };
                let created = db::repositories::insert_repository(pool, &input).await?;
                (created, true)
            }
        };

    // Guard against duplicate project-repository associations.
    if db::project_repositories::project_repository_exists(pool, project_id, repo.id).await? {
        return Err(AppError::Conflict(
            "Repository is already associated with this project".into(),
        ));
    }

    // Create the project-repository join.
    db::project_repositories::insert_project_repository(pool, project_id, repo.id).await?;

    // Auto-trigger ingestion:
    //   new repo         → always ingest
    //   existing repo    → only ingest if not already completed or running
    let status = repo.status().map_err(|e| AppError::Internal(e))?;

    let should_ingest = is_new
        || matches!(status, IngestionStatus::Pending | IngestionStatus::Failed);

    if should_ingest {
        tracing::info!(
            "auto-triggering ingestion for repo {} ({})",
            repo.id,
            normalised_url
        );

        let github = GitHubClient::new(github_token)
            .map_err(|e| AppError::Internal(e.to_string()))?;

        let config = PipelineConfig {
            collection_name:     collection,
            max_file_size_bytes,
            concurrency,
            batch_size,
            chunk_config: ChunkConfig::default(),
        };

        let pool_clone    = pool.clone();
        let repo_id       = repo.id;
        let owner_clone   = repo.owner.clone();
        let name_clone    = repo.name.clone();
        let branch_clone  = repo.default_branch.clone();

        tokio::spawn(async move {
            if let Err(e) = run_ingestion(
                pool_clone,
                qdrant,
                embedder,
                github,
                repo_id,
                owner_clone,
                name_clone,
                branch_clone,
                config,
            )
            .await
            {
                tracing::error!("auto-ingestion failed for repo {}: {}", repo_id, e);
            }
        });
    } else {
        tracing::info!(
            "repo {} already ingested — skipping ingestion",
            repo.id
        );
    }

    Ok(repo)
}

/// Remove a repository association from a project.
pub async fn remove_repository_from_project(
    pool:       &PgPool,
    project_id: Uuid,
    repo_id:    Uuid,
) -> Result<(), AppError> {
    let removed =
        db::project_repositories::delete_project_repository(pool, project_id, repo_id)
            .await?;

    if !removed {
        return Err(AppError::NotFound(
            "Repository association not found".into(),
        ));
    }

    Ok(())
}

/// List all repositories attached to a project.
pub async fn list_project_repositories(
    pool:       &PgPool,
    project_id: Uuid,
) -> Result<Vec<Repository>, AppError> {
    db::projects::find_project_by_id(pool, project_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Project not found".into()))?;

    db::repositories::find_repositories_by_project(pool, project_id).await
}

/// Get a single repository by ID.
pub async fn get_repository(
    pool:    &PgPool,
    repo_id: Uuid,
) -> Result<Repository, AppError> {
    db::repositories::find_repository_by_id(pool, repo_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Repository not found".into()))
}
