use crate::{
    api::response::{
        ConversationResponse, ConversationWithMessagesResponse,
        MessageResponse, SourceResponse, SuccessResponse,
    },
    db,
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
pub struct CreateConversationRequest {
    pub title: Option<String>,
}

/// POST /projects/:project_id/conversations
#[utoipa::path(
    post,
    path = "/projects/{project_id}/conversations",
    tag = "conversations",
    params(("project_id" = Uuid, Path, description = "Project ID")),
    request_body = CreateConversationRequest,
    responses(
        (status = 201, description = "Conversation created", body = ConversationResponse),
        (status = 404, description = "Project not found"),
    )
)]
pub async fn create_conversation(
    State(state): State<AppState>,
    Path(project_id): Path<Uuid>,
    Json(body): Json<CreateConversationRequest>,
) -> Result<impl IntoResponse, AppError> {
    let conv = services::conversation::create_conversation(
        &state.db,
        project_id,
        body.title,
    )
    .await?;

    Ok((StatusCode::CREATED, Json(ConversationResponse::from(conv))))
}

/// GET /projects/:project_id/conversations
#[utoipa::path(
    get,
    path = "/projects/{project_id}/conversations",
    tag = "conversations",
    params(("project_id" = Uuid, Path, description = "Project ID")),
    responses(
        (status = 200, description = "List of conversations", body = Vec<ConversationResponse>),
    )
)]
pub async fn list_conversations(
    State(state): State<AppState>,
    Path(project_id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let convs =
        services::conversation::list_conversations(&state.db, project_id).await?;

    let response: Vec<ConversationResponse> =
        convs.into_iter().map(Into::into).collect();

    Ok(Json(response))
}

/// GET /projects/:project_id/conversations/:conv_id
#[utoipa::path(
    get,
    path = "/projects/{project_id}/conversations/{conv_id}",
    tag = "conversations",
    params(
        ("project_id" = Uuid, Path, description = "Project ID"),
        ("conv_id"    = Uuid, Path, description = "Conversation ID"),
    ),
    responses(
        (status = 200, description = "Conversation with messages", body = ConversationWithMessagesResponse),
        (status = 404, description = "Conversation not found"),
    )
)]
pub async fn get_conversation(
    State(state): State<AppState>,
    Path((project_id, conv_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, AppError> {
    let conv = services::conversation::get_conversation(&state.db, conv_id).await?;

    if conv.project_id != project_id {
        return Err(AppError::NotFound("Conversation not found".into()));
    }

    let messages =
        db::messages::find_messages_by_conversation(&state.db, conv.id).await?;

    // For each assistant message, load its sources.
    let mut message_responses = Vec::new();
    for msg in messages {
        let sources = if msg.role == "assistant" {
            db::message_sources::find_sources_by_message(&state.db, msg.id).await?
        } else {
            vec![]
        };

        let source_responses: Vec<SourceResponse> = sources
            .iter()
            .enumerate()
            .map(|(i, s)| SourceResponse {
                index:      i + 1,
                file_path:  s.file_path.clone(),
                start_line: s.start_line,
                end_line:   s.end_line,
                repo:       s.repo_id.to_string(),
                repo_owner: "unknown".to_string(),
                repo_name:  "unknown".to_string(),
                language:   "unknown".to_string(),
                github_url: format!(
                    "https://github.com/unknown/unknown/blob/main/{}#L{}-L{}",
                    s.file_path, s.start_line, s.end_line
                ),
            })
            .collect();

        message_responses.push(MessageResponse {
            id:         msg.id,
            role:       msg.role,
            content:    msg.content,
            created_at: msg.created_at,
            sources:    source_responses,
        });
    }

    Ok(Json(ConversationWithMessagesResponse {
        id:         conv.id,
        project_id: conv.project_id,
        title:      conv.title,
        created_at: conv.created_at,
        messages:   message_responses,
    }))
}

/// DELETE /projects/:project_id/conversations/:conv_id
#[utoipa::path(
    delete,
    path = "/projects/{project_id}/conversations/{conv_id}",
    tag = "conversations",
    params(
        ("project_id" = Uuid, Path, description = "Project ID"),
        ("conv_id"    = Uuid, Path, description = "Conversation ID"),
    ),
    responses(
        (status = 200, description = "Deleted", body = SuccessResponse),
        (status = 404, description = "Conversation not found"),
    )
)]
pub async fn delete_conversation(
    State(state): State<AppState>,
    Path((_project_id, conv_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, AppError> {
    services::conversation::delete_conversation(&state.db, conv_id).await?;
    Ok(Json(SuccessResponse::ok()))
}
