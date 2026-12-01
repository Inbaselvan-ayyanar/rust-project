use crate::{
    db,
    domain::project::{CreateProject, Project},
    errors::AppError,
};
use sqlx::PgPool;
use uuid::Uuid;

/// Create a new project owned by the given user.
pub async fn create_project(
    pool: &PgPool,
    user_id: Uuid,
    name: String,
    description: Option<String>,
) -> Result<Project, AppError> {
    if name.trim().is_empty() {
        return Err(AppError::Validation("Project name cannot be empty".into()));
    }

    let input = CreateProject {
        user_id,
        name: name.trim().to_string(),
        description: description.map(|d| d.trim().to_string()),
    };

    db::projects::insert_project(pool, &input).await
}

/// Get a single project by ID.
/// Returns 404 if the project does not exist.
pub async fn get_project(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Project, AppError> {
    db::projects::find_project_by_id(pool, project_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Project not found".into()))
}

/// List all projects belonging to a user.
pub async fn list_projects(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<Project>, AppError> {
    db::projects::find_projects_by_user(pool, user_id).await
}

/// Delete a project by ID.
/// Cascades to conversations and project_repository associations.
/// Returns 404 if the project does not exist.
pub async fn delete_project(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<(), AppError> {
    let deleted = db::projects::delete_project(pool, project_id).await?;

    if !deleted {
        return Err(AppError::NotFound("Project not found".into()));
    }

    Ok(())
}
