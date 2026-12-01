use crate::{
    domain::message_source::{CreateMessageSource, MessageSource},
    errors::AppError,
};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn insert_message_source(
    pool: &PgPool,
    input: &CreateMessageSource,
) -> Result<MessageSource, AppError> {
    let source = sqlx::query_as::<_, MessageSource>(
        r#"
        INSERT INTO message_sources
            (message_id, repo_id, file_path, start_line, end_line, chunk_text)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, message_id, repo_id, file_path, start_line, end_line, chunk_text
        "#,
    )
    .bind(input.message_id)
    .bind(input.repo_id)
    .bind(&input.file_path)
    .bind(input.start_line)
    .bind(input.end_line)
    .bind(&input.chunk_text)
    .fetch_one(pool)
    .await?;

    Ok(source)
}

pub async fn insert_message_sources_bulk(
    pool: &PgPool,
    inputs: &[CreateMessageSource],
) -> Result<Vec<MessageSource>, AppError> {
    if inputs.is_empty() {
        return Ok(vec![]);
    }

    let mut tx = pool.begin().await?;
    let mut sources = Vec::with_capacity(inputs.len());

    for input in inputs {
        let source = sqlx::query_as::<_, MessageSource>(
            r#"
            INSERT INTO message_sources
                (message_id, repo_id, file_path, start_line, end_line, chunk_text)
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, message_id, repo_id, file_path, start_line, end_line, chunk_text
            "#,
        )
        .bind(input.message_id)
        .bind(input.repo_id)
        .bind(&input.file_path)
        .bind(input.start_line)
        .bind(input.end_line)
        .bind(&input.chunk_text)
        .fetch_one(&mut *tx)
        .await?;

        sources.push(source);
    }

    tx.commit().await?;
    Ok(sources)
}

pub async fn find_sources_by_message(
    pool: &PgPool,
    message_id: Uuid,
) -> Result<Vec<MessageSource>, AppError> {
    let sources = sqlx::query_as::<_, MessageSource>(
        r#"
        SELECT id, message_id, repo_id, file_path, start_line, end_line, chunk_text
        FROM message_sources
        WHERE message_id = $1
        ORDER BY start_line ASC
        "#,
    )
    .bind(message_id)
    .fetch_all(pool)
    .await?;

    Ok(sources)
}
