use crate::{
    api::response::{RepositoryResponse, RepositoryStatusResponse, SuccessResponse},
    errors::AppError,
    services,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddRepositoryRequest {
    /// Full GitHub URL e.g. https://github.com/owner/repo
    pub github_url: String,
}

/// POST /projects/:project_id/repositories
/// Add a GitHub repository to a project and automatically start ingestion.
#[utoipa::path(
    post,
    path = "/projects/{project_id}/repositories",
    tag = "repositories",
    params(("project_id" = Uuid, Path, description = "Project ID")),
    request_body = AddRepositoryRequest,
    responses(
        (status = 201, description = "Repository added and ingestion started", body = RepositoryResponse),
        (status = 400, description = "Invalid URL"),
        (status = 404, description = "Project not found"),
        (status = 409, description = "Already associated"),
    )
)]
pub async fn add_repository(
    State(state): State<AppState>,
    Path(project_id): Path<Uuid>,
    Json(body): Json<AddRepositoryRequest>,
) -> Result<impl IntoResponse, AppError> {
    let repo = services::repository::add_repository_to_project(
        &state.db,
        state.qdrant.clone(),
        state.embedder.clone(),
        state.config.github_token.clone(),
        project_id,
        body.github_url,
        state.config.qdrant_collection.clone(),
        state.config.max_file_size_bytes,
        state.config.ingestion_concurrency,
        state.config.embedding_batch_size,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(RepositoryResponse::from(repo))))
}

/// GET /projects/:project_id/repositories
#[utoipa::path(
    get,
    path = "/projects/{project_id}/repositories",
    tag = "repositories",
    params(("project_id" = Uuid, Path, description = "Project ID")),
    responses(
        (status = 200, description = "List of repositories", body = Vec<RepositoryResponse>),
    )
)]
pub async fn list_repositories(
    State(state): State<AppState>,
    Path(project_id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let repos =
        services::repository::list_project_repositories(&state.db, project_id).await?;
    let response: Vec<RepositoryResponse> = repos.into_iter().map(Into::into).collect();
    Ok(Json(response))
}

/// DELETE /projects/:project_id/repositories/:repo_id
#[utoipa::path(
    delete,
    path = "/projects/{project_id}/repositories/{repo_id}",
    tag = "repositories",
    params(
        ("project_id" = Uuid, Path, description = "Project ID"),
        ("repo_id"    = Uuid, Path, description = "Repository ID"),
    ),
    responses(
        (status = 200, description = "Removed",           body = SuccessResponse),
        (status = 404, description = "Association not found"),
    )
)]
pub async fn remove_repository(
    State(state): State<AppState>,
    Path((project_id, repo_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, AppError> {
    services::repository::remove_repository_from_project(
        &state.db, project_id, repo_id,
    )
    .await?;
    Ok(Json(SuccessResponse::ok()))
}

/// GET /repositories/:repo_id/status
#[utoipa::path(
    get,
    path = "/repositories/{repo_id}/status",
    tag = "repositories",
    params(("repo_id" = Uuid, Path, description = "Repository ID")),
    responses(
        (status = 200, description = "Ingestion status",   body = RepositoryStatusResponse),
        (status = 404, description = "Repository not found"),
    )
)]
pub async fn get_repository_status(
    State(state): State<AppState>,
    Path(repo_id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let repo = services::repository::get_repository(&state.db, repo_id).await?;
    Ok(Json(RepositoryStatusResponse::from(repo)))
}
