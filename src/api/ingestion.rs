use crate::{errors::AppError, services, state::AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

/// POST /projects/:project_id/repositories/:repo_id/ingest
#[utoipa::path(
    post,
    path = "/projects/{project_id}/repositories/{repo_id}/ingest",
    tag = "repositories",
    params(
        ("project_id" = Uuid, Path, description = "Project ID"),
        ("repo_id"    = Uuid, Path, description = "Repository ID"),
    ),
    responses(
        (status = 202, description = "Ingestion started"),
        (status = 200, description = "Already ingested or running"),
        (status = 404, description = "Project or repository not found"),
    )
)]
pub async fn trigger_ingestion(
    State(state): State<AppState>,
    Path((project_id, repo_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, AppError> {
    let started = services::ingestion::trigger_ingestion(
        &state.db,
        state.qdrant.clone(),
        state.embedder.clone(),
        state.config.github_token.clone(),
        project_id,
        repo_id,
        state.config.qdrant_collection.clone(),
        state.config.max_file_size_bytes,
        state.config.ingestion_concurrency,
        state.config.embedding_batch_size,
    )
    .await?;

    let (status, message) = if started {
        (StatusCode::ACCEPTED, "Ingestion started")
    } else {
        (StatusCode::OK, "Ingestion already completed or running")
    };

    Ok((status, Json(json!({ "message": message, "repo_id": repo_id }))))
}
