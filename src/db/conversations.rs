use crate::{
    domain::conversation::{Conversation, CreateConversation},
    errors::AppError,
};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn insert_conversation(
    pool: &PgPool,
    input: &CreateConversation,
) -> Result<Conversation, AppError> {
    let conversation = sqlx::query_as::<_, Conversation>(
        r#"
        INSERT INTO conversations (project_id, title)
        VALUES ($1, $2)
        RETURNING id, project_id, title, created_at
        "#,
    )
    .bind(input.project_id)
    .bind(&input.title)
    .fetch_one(pool)
    .await?;

    Ok(conversation)
}

pub async fn find_conversation_by_id(
    pool: &PgPool,
    conversation_id: Uuid,
) -> Result<Option<Conversation>, AppError> {
    let conversation = sqlx::query_as::<_, Conversation>(
        r#"
        SELECT id, project_id, title, created_at
        FROM conversations
        WHERE id = $1
        "#,
    )
    .bind(conversation_id)
    .fetch_optional(pool)
    .await?;

    Ok(conversation)
}

pub async fn find_conversations_by_project(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Vec<Conversation>, AppError> {
    let conversations = sqlx::query_as::<_, Conversation>(
        r#"
        SELECT id, project_id, title, created_at
        FROM conversations
        WHERE project_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?;

    Ok(conversations)
}

pub async fn delete_conversation(
    pool: &PgPool,
    conversation_id: Uuid,
) -> Result<bool, AppError> {
    let result = sqlx::query(
        r#"
        DELETE FROM conversations
        WHERE id = $1
        "#,
    )
    .bind(conversation_id)
    .execute(pool)
    .await?;

    Ok(result.rows_affected() > 0)
}
