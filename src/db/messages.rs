use crate::{
    domain::message::{CreateMessage, Message},
    errors::AppError,
};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn insert_message(
    pool: &PgPool,
    input: &CreateMessage,
) -> Result<Message, AppError> {
    let message = sqlx::query_as::<_, Message>(
        r#"
        INSERT INTO messages (conversation_id, role, content, token_count, turn_index)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, conversation_id, role, content, token_count, turn_index, created_at
        "#,
    )
    .bind(input.conversation_id)
    .bind(input.role.as_str())
    .bind(&input.content)
    .bind(input.token_count)
    .bind(input.turn_index)
    .fetch_one(pool)
    .await?;

    Ok(message)
}

pub async fn find_messages_by_conversation(
    pool: &PgPool,
    conversation_id: Uuid,
) -> Result<Vec<Message>, AppError> {
    let messages = sqlx::query_as::<_, Message>(
        r#"
        SELECT id, conversation_id, role, content, token_count, turn_index, created_at
        FROM messages
        WHERE conversation_id = $1
        ORDER BY turn_index ASC
        "#,
    )
    .bind(conversation_id)
    .fetch_all(pool)
    .await?;

    Ok(messages)
}

pub async fn find_recent_messages(
    pool: &PgPool,
    conversation_id: Uuid,
    limit: i64,
) -> Result<Vec<Message>, AppError> {
    let messages = sqlx::query_as::<_, Message>(
        r#"
        SELECT id, conversation_id, role, content, token_count, turn_index, created_at
        FROM messages
        WHERE conversation_id = $1
        ORDER BY turn_index DESC
        LIMIT $2
        "#,
    )
    .bind(conversation_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    // Reverse to restore chronological (ascending) order.
    Ok(messages.into_iter().rev().collect())
}

pub async fn get_max_turn_index(
    pool: &PgPool,
    conversation_id: Uuid,
) -> Result<i32, AppError> {
    let row = sqlx::query_as::<_, (i32,)>(
        r#"
        SELECT COALESCE(MAX(turn_index), -1)
        FROM messages
        WHERE conversation_id = $1
        "#,
    )
    .bind(conversation_id)
    .fetch_one(pool)
    .await?;

    Ok(row.0)
}
