use crate::{
    db,
    domain::conversation::{Conversation, CreateConversation},
    errors::AppError,
};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn create_conversation(
    pool:       &PgPool,
    project_id: Uuid,
    title:      Option<String>,
) -> Result<Conversation, AppError> {
    // Ensure the project exists.
    db::projects::find_project_by_id(pool, project_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Project not found".into()))?;

    db::conversations::insert_conversation(
        pool,
        &CreateConversation { project_id, title },
    )
    .await
}

pub async fn get_conversation(
    pool:            &PgPool,
    conversation_id: Uuid,
) -> Result<Conversation, AppError> {
    db::conversations::find_conversation_by_id(pool, conversation_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Conversation not found".into()))
}

pub async fn list_conversations(
    pool:       &PgPool,
    project_id: Uuid,
) -> Result<Vec<Conversation>, AppError> {
    db::conversations::find_conversations_by_project(pool, project_id).await
}

pub async fn delete_conversation(
    pool:            &PgPool,
    conversation_id: Uuid,
) -> Result<(), AppError> {
    let deleted =
        db::conversations::delete_conversation(pool, conversation_id).await?;

    if !deleted {
        return Err(AppError::NotFound("Conversation not found".into()));
    }

    Ok(())
}
