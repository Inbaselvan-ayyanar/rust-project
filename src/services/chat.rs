/// RAG chat service.
///
/// Implements the full RAG loop and parses the structured JSON
/// response from the LLM into the ChatResponse format.

use crate::{
    api::response::{
        ChatResponse, ContentItem, SectionResponse, SourceResponse,
    },
    db,
    domain::{
        message::{CreateMessage, Message, MessageRole},
        message_source::CreateMessageSource,
    },
    errors::AppError,
    ingestion::embedder::Embedder,
    llm::{
        openai::LlmClient,
        prompt::{apply_sliding_window, build_prompt},
    },
    vector::search::{search_chunks, RetrievedChunk},
};
use qdrant_client::Qdrant;
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

const HISTORY_TOKEN_BUDGET: i32 = 3000;
const RAG_TOP_K:            u64 = 5;

/// The result of a single RAG chat turn.
pub struct ChatResult {
    pub message_id:        Uuid,
    pub raw_response:      String,
    pub structured:        Option<StructuredAnswer>,
    pub sources:           Vec<RetrievedChunk>,
}

/// The parsed structured answer from the LLM.
#[derive(Debug, Deserialize)]
pub struct StructuredAnswer {
    pub summary:  String,
    pub sections: Vec<StructuredSection>,
}

#[derive(Debug, Deserialize)]
pub struct StructuredSection {
    pub title:      String,
    #[serde(rename = "type")]
    pub section_type: String,
    pub language:   Option<String>,
    pub file_path:  Option<String>,
    pub start_line: Option<i32>,
    pub end_line:   Option<i32>,
    pub github_url: Option<String>,
    pub content:    Vec<Value>,
}

/// Run one complete RAG turn for a conversation.
pub async fn chat(
    pool:            &PgPool,
    qdrant:          Arc<Qdrant>,
    embedder:        Arc<Embedder>,
    llm:             &LlmClient,
    collection_name: &str,
    project_id:      Uuid,
    conversation_id: Uuid,
    user_message:    String,
) -> Result<ChatResult, AppError> {
    // ── Validate conversation belongs to project ───────────────────────────
    let conversation = db::conversations::find_conversation_by_id(pool, conversation_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Conversation not found".into()))?;

    if conversation.project_id != project_id {
        return Err(AppError::Forbidden);
    }

    // ── Get project repo IDs for Qdrant scoping ────────────────────────────
    let repo_ids =
        db::project_repositories::find_repo_ids_by_project(pool, project_id).await?;

    if repo_ids.is_empty() {
        return Err(AppError::BadRequest(
            "This project has no repositories attached. Add a repository first.".into(),
        ));
    }

    // ── Load conversation history ──────────────────────────────────────────
    let all_messages =
        db::messages::find_messages_by_conversation(pool, conversation_id).await?;
    let history = apply_sliding_window(&all_messages, HISTORY_TOKEN_BUDGET);

    // ── Embed user query ───────────────────────────────────────────────────
    let query_vector = tokio::task::spawn_blocking({
        let embedder = Arc::clone(&embedder);
        let msg      = user_message.clone();
        move || embedder.embed_single(&msg)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
    .map_err(|e| AppError::Internal(e.to_string()))?;

    // ── Semantic search in Qdrant ──────────────────────────────────────────
    let chunks = search_chunks(
        &qdrant,
        collection_name,
        query_vector,
        &repo_ids,
        RAG_TOP_K,
    )
    .await
    .map_err(|e| AppError::ExternalService(e.to_string()))?;

    // ── Build prompt ───────────────────────────────────────────────────────
    let prompt = build_prompt(&history, &chunks, &user_message);

    // ── Call LLM ──────────────────────────────────────────────────────────
    let raw_response = llm
        .complete(&prompt)
        .await
        .map_err(|e| AppError::ExternalService(e.to_string()))?;

    // ── Parse structured JSON response ─────────────────────────────────────
    // Extract JSON from the response — the LLM sometimes wraps it in ```json
    let json_str = extract_json(&raw_response);
    let structured: Option<StructuredAnswer> =
        serde_json::from_str(json_str).ok();

    if structured.is_none() {
        tracing::warn!(
            "LLM did not return valid structured JSON — raw response: {}",
            &raw_response[..raw_response.len().min(200)]
        );
    }

    // ── Persist user message ───────────────────────────────────────────────
    let next_turn = db::messages::get_max_turn_index(pool, conversation_id)
        .await? + 1;

    let user_tokens = Message::estimate_tokens(&user_message);
    db::messages::insert_message(
        pool,
        &CreateMessage {
            conversation_id,
            role:        MessageRole::User,
            content:     user_message.clone(),
            token_count: user_tokens,
            turn_index:  next_turn,
        },
    )
    .await?;

    // ── Persist assistant message ──────────────────────────────────────────
    let assistant_tokens = Message::estimate_tokens(&raw_response);
    let assistant_msg = db::messages::insert_message(
        pool,
        &CreateMessage {
            conversation_id,
            role:        MessageRole::Assistant,
            content:     raw_response.clone(),
            token_count: assistant_tokens,
            turn_index:  next_turn + 1,
        },
    )
    .await?;

    // ── Persist source citations ───────────────────────────────────────────
    if !chunks.is_empty() {
        let source_inputs: Vec<CreateMessageSource> = chunks
            .iter()
            .map(|chunk| CreateMessageSource {
                message_id: assistant_msg.id,
                repo_id:    chunk.repo_id,
                file_path:  chunk.file_path.clone(),
                start_line: chunk.start_line as i32,
                end_line:   chunk.end_line as i32,
                chunk_text: chunk.content.clone(),
            })
            .collect();

        db::message_sources::insert_message_sources_bulk(pool, &source_inputs).await?;
    }

    Ok(ChatResult {
        message_id:   assistant_msg.id,
        raw_response,
        structured,
        sources: chunks,
    })
}

/// Extract a JSON string from a potentially markdown-wrapped response.
/// Handles cases like:
///   ```json { ... } ```
///   { ... }
fn extract_json(text: &str) -> &str {
    let text = text.trim();

    // Strip ```json ... ``` wrapper if present
    if let Some(start) = text.find("```json") {
        let after = &text[start + 7..];
        if let Some(end) = after.rfind("```") {
            return after[..end].trim();
        }
    }

    // Strip ``` ... ``` wrapper
    if let Some(start) = text.find("```") {
        let after = &text[start + 3..];
        if let Some(end) = after.rfind("```") {
            return after[..end].trim();
        }
    }

    // Find the first { and last } 
    if let (Some(start), Some(end)) = (text.find('{'), text.rfind('}')) {
        return &text[start..=end];
    }

    text
}

/// Convert the parsed StructuredAnswer into the API response format.
pub fn build_chat_response(
    question:        String,
    result:          ChatResult,
    source_responses: Vec<SourceResponse>,
) -> ChatResponse {
    match result.structured {
        Some(structured) => {
            let sections = structured
                .sections
                .into_iter()
                .map(|s| SectionResponse {
                    title:        s.title,
                    section_type: s.section_type,
                    language:     s.language,
                    file_path:    s.file_path,
                    start_line:   s.start_line,
                    end_line:     s.end_line,
                    github_url:   s.github_url,
                    content:      parse_content_items(s.content),
                })
                .collect();

            ChatResponse {
                question,
                summary:         structured.summary,
                sections,
                sources:         source_responses,
                conversation_id: result.message_id, // set properly in handler
                message_id:      result.message_id,
            }
        }

        // Fallback — wrap raw response in a single text section
        None => {
            let fallback_section = SectionResponse {
                title:        "Answer".to_string(),
                section_type: "text".to_string(),
                language:     None,
                file_path:    None,
                start_line:   None,
                end_line:     None,
                github_url:   None,
                content: vec![ContentItem::Paragraph {
                    text: result.raw_response,
                }],
            };

            ChatResponse {
                question,
                summary:         "See answer below.".to_string(),
                sections:        vec![fallback_section],
                sources:         source_responses,
                conversation_id: result.message_id,
                message_id:      result.message_id,
            }
        }
    }
}

/// Parse raw JSON content items into typed ContentItem enums.
fn parse_content_items(items: Vec<Value>) -> Vec<ContentItem> {
    items
        .into_iter()
        .filter_map(|item| {
            let item_type = item.get("type")?.as_str()?;
            match item_type {
                "paragraph" => Some(ContentItem::Paragraph {
                    text: item.get("text")?.as_str()?.to_string(),
                }),
                "heading" => Some(ContentItem::Heading {
                    level: item.get("level")?.as_u64()? as u8,
                    text:  item.get("text")?.as_str()?.to_string(),
                }),
                "point" => Some(ContentItem::Point {
                    level: item.get("level")?.as_u64()? as u8,
                    text:  item.get("text")?.as_str()?.to_string(),
                }),
                "code_line" => Some(ContentItem::CodeLine {
                    indent: item.get("indent")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as u8,
                    text: item.get("text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                }),
                "blank" => Some(ContentItem::Blank),
                _ => None,
            }
        })
        .collect()
}
