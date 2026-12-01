use crate::{
    api::response::{ChatResponse, SourceResponse},
    db,
    errors::AppError,
    services,
    services::chat::build_chat_response,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct SendMessageRequest {
    /// The user's question or message.
    pub message: String,
}

/// POST /projects/:project_id/conversations/:conv_id/message
#[utoipa::path(
    post,
    path = "/projects/{project_id}/conversations/{conv_id}/message",
    tag = "chat",
    params(
        ("project_id" = Uuid, Path, description = "Project ID"),
        ("conv_id"    = Uuid, Path, description = "Conversation ID"),
    ),
    request_body = SendMessageRequest,
    responses(
        (status = 200, description = "Structured AI response", body = ChatResponse),
        (status = 400, description = "No repositories ingested"),
        (status = 404, description = "Conversation not found"),
    )
)]
pub async fn send_message(
    State(state): State<AppState>,
    Path((project_id, conv_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<SendMessageRequest>,
) -> Result<impl IntoResponse, AppError> {
    if body.message.trim().is_empty() {
        return Err(AppError::Validation("Message cannot be empty".into()));
    }

    let question = body.message.trim().to_string();

    let result = services::chat::chat(
        &state.db,
        state.qdrant.clone(),
        state.embedder.clone(),
        &state.llm,
        &state.config.qdrant_collection,
        project_id,
        conv_id,
        question.clone(),
    )
    .await?;

    // Build source responses with full GitHub deep links.
    let mut source_responses: Vec<SourceResponse> = Vec::new();

    for (i, chunk) in result.sources.iter().enumerate() {
        let (owner, name, branch, language) =
            if let Ok(Some(repo)) =
                db::repositories::find_repository_by_id(&state.db, chunk.repo_id).await
            {
                (repo.owner, repo.name, repo.default_branch, chunk.language.clone())
            } else {
                (
                    "unknown".to_string(),
                    "unknown".to_string(),
                    "main".to_string(),
                    chunk.language.clone(),
                )
            };

        let github_url = format!(
            "https://github.com/{}/{}/blob/{}/{}#L{}-L{}",
            owner, name, branch, chunk.file_path, chunk.start_line, chunk.end_line,
        );

        source_responses.push(SourceResponse {
            index:      i + 1,
            file_path:  chunk.file_path.clone(),
            start_line: chunk.start_line as i32,
            end_line:   chunk.end_line as i32,
            repo:       format!("{}/{}", owner, name),
            repo_owner: owner,
            repo_name:  name,
            language,
            github_url,
        });
    }

    let message_id = result.message_id;
    let mut response = build_chat_response(question, result, source_responses);

    // Fix the conversation_id which was incorrectly set in the service
    response.conversation_id = conv_id;
    response.message_id      = message_id;

    Ok(Json(response))
}
