use crate::{
    domain::repository::{CreateRepository, IngestionStatus, Repository},
    errors::AppError,
};
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn insert_repository(
    pool: &PgPool,
    input: &CreateRepository,
) -> Result<Repository, AppError> {
    let repo = sqlx::query_as::<_, Repository>(
        r#"
        INSERT INTO repositories (github_url, owner, name, default_branch)
        VALUES ($1, $2, $3, $4)
        RETURNING
            id, github_url, owner, name, default_branch,
            ingestion_status, ingested_at, created_at
        "#,
    )
    .bind(&input.github_url)
    .bind(&input.owner)
    .bind(&input.name)
    .bind(&input.default_branch)
    .fetch_one(pool)
    .await?;

    Ok(repo)
}

pub async fn find_repository_by_id(
    pool: &PgPool,
    repo_id: Uuid,
) -> Result<Option<Repository>, AppError> {
    let repo = sqlx::query_as::<_, Repository>(
        r#"
        SELECT id, github_url, owner, name, default_branch,
               ingestion_status, ingested_at, created_at
        FROM repositories
        WHERE id = $1
        "#,
    )
    .bind(repo_id)
    .fetch_optional(pool)
    .await?;

    Ok(repo)
}

pub async fn find_repository_by_url(
    pool: &PgPool,
    github_url: &str,
) -> Result<Option<Repository>, AppError> {
    let repo = sqlx::query_as::<_, Repository>(
        r#"
        SELECT id, github_url, owner, name, default_branch,
               ingestion_status, ingested_at, created_at
        FROM repositories
        WHERE github_url = $1
        "#,
    )
    .bind(github_url)
    .fetch_optional(pool)
    .await?;

    Ok(repo)
}

pub async fn find_repositories_by_project(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Vec<Repository>, AppError> {
    let repos = sqlx::query_as::<_, Repository>(
        r#"
        SELECT r.id, r.github_url, r.owner, r.name, r.default_branch,
               r.ingestion_status, r.ingested_at, r.created_at
        FROM repositories r
        INNER JOIN project_repositories pr ON pr.repo_id = r.id
        WHERE pr.project_id = $1
        ORDER BY pr.added_at ASC
        "#,
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;

    Ok(repos)
}

pub async fn update_ingestion_status(
    pool: &PgPool,
    repo_id: Uuid,
    status: IngestionStatus,
) -> Result<bool, AppError> {
    let result = sqlx::query(
        r#"
        UPDATE repositories
        SET ingestion_status = $1
        WHERE id = $2
        "#,
    )
    .bind(status.as_str())
    .bind(repo_id)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}

pub async fn update_ingested_at(
    pool: &PgPool,
    repo_id: Uuid,
    ingested_at: DateTime<Utc>,
) -> Result<bool, AppError> {
    let result = sqlx::query(
        r#"
        UPDATE repositories
        SET ingested_at = $1,
            ingestion_status = 'completed'
        WHERE id = $2
        "#,
    )
    .bind(ingested_at)
    .bind(repo_id)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}
