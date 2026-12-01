pub mod chat;
pub mod conversations;
pub mod health;
pub mod ingestion;
pub mod middleware;
pub mod projects;
pub mod repositories;
pub mod response;

use crate::state::AppState;
use axum::{routing::{delete, get, post}, Router};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

// ── OpenAPI spec ──────────────────────────────────────────────────────────────

#[derive(OpenApi)]
#[openapi(
    info(
        title       = "GitHub Repository Assistant API",
        version     = "0.1.0",
        description = "AI-powered GitHub repository assistant with RAG-based chat"
    ),
    paths(
        // Projects
        projects::create_project,
        projects::list_projects,
        projects::get_project,
        projects::delete_project,
        // Repositories
        repositories::add_repository,
        repositories::list_repositories,
        repositories::remove_repository,
        repositories::get_repository_status,
        // Ingestion
        ingestion::trigger_ingestion,
        // Conversations
        conversations::create_conversation,
        conversations::list_conversations,
        conversations::get_conversation,
        conversations::delete_conversation,
        // Chat
        chat::send_message,
    ),
    components(schemas(
        // Request bodies
        projects::CreateProjectRequest,
        repositories::AddRepositoryRequest,
        conversations::CreateConversationRequest,
        chat::SendMessageRequest,
        // Responses
        response::ProjectResponse,
        response::RepositoryResponse,
        response::RepositoryStatusResponse,
        response::ConversationResponse,
        response::ConversationWithMessagesResponse,
        response::MessageResponse,
        response::SourceResponse,
        response::ChatResponse,
        response::SuccessResponse,
        // Domain
        crate::domain::project::Project,
        crate::domain::repository::Repository,
        crate::domain::conversation::Conversation,
        crate::domain::message::Message,
        crate::domain::message_source::MessageSource,
    )),
    tags(
        (name = "projects",      description = "Project management"),
        (name = "repositories",  description = "Repository management and ingestion"),
        (name = "conversations", description = "Conversation management"),
        (name = "chat",          description = "RAG-powered chat"),
    )
)]
pub struct ApiDoc;

/// Build and return the top-level Axum router with Swagger UI.
pub fn router(state: AppState) -> Router {
    Router::new()
        // ── Swagger UI ───────────────────────────────────────────────────────
        .merge(SwaggerUi::new("/docs")
            .url("/openapi.json", ApiDoc::openapi()))

        // ── Health ───────────────────────────────────────────────────────────
        .route("/health", get(health::health_check))

        // ── Projects ─────────────────────────────────────────────────────────
        .route("/projects",
            post(projects::create_project).get(projects::list_projects))
        .route("/projects/:project_id",
            get(projects::get_project).delete(projects::delete_project))

        // ── Project repositories ──────────────────────────────────────────────
        .route("/projects/:project_id/repositories",
            post(repositories::add_repository).get(repositories::list_repositories))
        .route("/projects/:project_id/repositories/:repo_id",
            delete(repositories::remove_repository))

        // ── Ingestion ─────────────────────────────────────────────────────────
        .route("/projects/:project_id/repositories/:repo_id/ingest",
            post(ingestion::trigger_ingestion))

        // ── Repository status ─────────────────────────────────────────────────
        .route("/repositories/:repo_id/status",
            get(repositories::get_repository_status))

        // ── Conversations ─────────────────────────────────────────────────────
        .route("/projects/:project_id/conversations",
            post(conversations::create_conversation)
            .get(conversations::list_conversations))
        .route("/projects/:project_id/conversations/:conv_id",
            get(conversations::get_conversation)
            .delete(conversations::delete_conversation))

        // ── Chat ──────────────────────────────────────────────────────────────
        .route("/projects/:project_id/conversations/:conv_id/message",
            post(chat::send_message))

        // ── Future ────────────────────────────────────────────────────────────
        // Phase 6: .route("/auth/register", post(...))
        // Phase 6: .route("/auth/login",    post(...))

        .with_state(state)
}
