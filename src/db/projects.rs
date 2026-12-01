use crate::{
    domain::project::{CreateProject, Project},
    errors::AppError,
};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn insert_project(
    pool: &PgPool,
    input: &CreateProject,
) -> Result<Project, AppError> {
    let project = sqlx::query_as::<_, Project>(
        r#"
        INSERT INTO projects (user_id, name, description)
        VALUES ($1, $2, $3)
        RETURNING id, user_id, name, description, created_at
        "#,
    )
    .bind(input.user_id)
    .bind(&input.name)
    .bind(&input.description)
    .fetch_one(pool)
    .await?;

    Ok(project)
}

pub async fn find_project_by_id(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Option<Project>, AppError> {
    let project = sqlx::query_as::<_, Project>(
        r#"
        SELECT id, user_id, name, description, created_at
        FROM projects
        WHERE id = $1
        "#,
    )
    .bind(project_id)
    .fetch_optional(pool)
    .await?;

    Ok(project)
}

pub async fn find_projects_by_user(
    pool: &PgPool,
    user_id: Uuid,
) -> Result<Vec<Project>, AppError> {
    let projects = sqlx::query_as::<_, Project>(
        r#"
        SELECT id, user_id, name, description, created_at
        FROM projects
        WHERE user_id = $1
        ORDER BY created_at ASC
        "#,
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(projects)
}

pub async fn delete_project(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<bool, AppError> {
    let result = sqlx::query(
        r#"
        DELETE FROM projects
        WHERE id = $1
        "#,
    )
    .bind(project_id)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}
