use crate::errors::AppError;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn insert_project_repository(
    pool: &PgPool,
    project_id: Uuid,
    repo_id: Uuid,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO project_repositories (project_id, repo_id)
        VALUES ($1, $2)
        "#,
    )
    .bind(project_id)
    .bind(repo_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn delete_project_repository(
    pool: &PgPool,
    project_id: Uuid,
    repo_id: Uuid,
) -> Result<bool, AppError> {
    let result = sqlx::query(
        r#"
        DELETE FROM project_repositories
        WHERE project_id = $1 AND repo_id = $2
        "#,
    )
    .bind(project_id)
    .bind(repo_id)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn find_repo_ids_by_project(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Vec<Uuid>, AppError> {
    let rows = sqlx::query_as::<_, (Uuid,)>(
        r#"
        SELECT repo_id
        FROM project_repositories
        WHERE project_id = $1
        "#,
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|r| r.0).collect())
}

pub async fn project_repository_exists(
    pool: &PgPool,
    project_id: Uuid,
    repo_id: Uuid,
) -> Result<bool, AppError> {
    let row = sqlx::query_as::<_, (bool,)>(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM project_repositories
            WHERE project_id = $1 AND repo_id = $2
        )
        "#,
    )
    .bind(project_id)
    .bind(repo_id)
    .fetch_one(pool)
    .await?;

    Ok(row.0)
}
