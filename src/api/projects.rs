use crate::{
    api::response::{ProjectResponse, SuccessResponse},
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
pub struct CreateProjectRequest {
    /// Project name.
    pub name:        String,
    /// Optional description.
    pub description: Option<String>,
}

/// POST /projects
#[utoipa::path(
    post,
    path = "/projects",
    tag = "projects",
    request_body = CreateProjectRequest,
    responses(
        (status = 201, description = "Project created",    body = ProjectResponse),
        (status = 400, description = "Validation error"),
    )
)]
pub async fn create_project(
    State(state): State<AppState>,
    Json(body): Json<CreateProjectRequest>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = Uuid::nil(); // Phase 6: replace with JWT extracted user_id

    let project = services::project::create_project(
        &state.db, user_id, body.name, body.description,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(ProjectResponse::from(project))))
}

/// GET /projects
#[utoipa::path(
    get,
    path = "/projects",
    tag = "projects",
    responses(
        (status = 200, description = "List of projects", body = Vec<ProjectResponse>),
    )
)]
pub async fn list_projects(
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let user_id = Uuid::nil();
    let projects = services::project::list_projects(&state.db, user_id).await?;
    let response: Vec<ProjectResponse> = projects.into_iter().map(Into::into).collect();
    Ok(Json(response))
}

/// GET /projects/:project_id
#[utoipa::path(
    get,
    path = "/projects/{project_id}",
    tag = "projects",
    params(("project_id" = Uuid, Path, description = "Project ID")),
    responses(
        (status = 200, description = "Project",          body = ProjectResponse),
        (status = 404, description = "Project not found"),
    )
)]
pub async fn get_project(
    State(state): State<AppState>,
    Path(project_id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let project = services::project::get_project(&state.db, project_id).await?;
    Ok(Json(ProjectResponse::from(project)))
}

/// DELETE /projects/:project_id
#[utoipa::path(
    delete,
    path = "/projects/{project_id}",
    tag = "projects",
    params(("project_id" = Uuid, Path, description = "Project ID")),
    responses(
        (status = 200, description = "Deleted",          body = SuccessResponse),
        (status = 404, description = "Project not found"),
    )
)]
pub async fn delete_project(
    State(state): State<AppState>,
    Path(project_id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    services::project::delete_project(&state.db, project_id).await?;
    Ok(Json(SuccessResponse::ok()))
}
