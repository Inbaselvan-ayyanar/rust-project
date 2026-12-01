use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct SuccessResponse {
    pub success: bool,
}

impl SuccessResponse {
    pub fn ok() -> Self {
        Self { success: true }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProjectResponse {
    pub id:          Uuid,
    pub name:        String,
    pub description: Option<String>,
    pub created_at:  DateTime<Utc>,
}

impl From<crate::domain::project::Project> for ProjectResponse {
    fn from(p: crate::domain::project::Project) -> Self {
        Self {
            id:          p.id,
            name:        p.name,
            description: p.description,
            created_at:  p.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RepositoryResponse {
    pub id:               Uuid,
    pub github_url:       String,
    pub owner:            String,
    pub name:            String,
    pub default_branch:   String,
    pub ingestion_status: String,
    pub ingested_at:      Option<DateTime<Utc>>,
    pub created_at:       DateTime<Utc>,
}

impl From<crate::domain::repository::Repository> for RepositoryResponse {
    fn from(r: crate::domain::repository::Repository) -> Self {
        Self {
            id:               r.id,
            github_url:       r.github_url,
            owner:            r.owner,
            name:             r.name,
            default_branch:   r.default_branch,
            ingestion_status: r.ingestion_status,
            ingested_at:      r.ingested_at,
            created_at:       r.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RepositoryStatusResponse {
    pub repo_id:          Uuid,
    pub github_url:       String,
    pub ingestion_status: String,
    pub ingested_at:      Option<DateTime<Utc>>,
}

impl From<crate::domain::repository::Repository> for RepositoryStatusResponse {
    fn from(r: crate::domain::repository::Repository) -> Self {
        Self {
            repo_id:          r.id,
            github_url:       r.github_url,
            ingestion_status: r.ingestion_status,
            ingested_at:      r.ingested_at,
        }
    }
}

// ── Conversation responses ─────────────────────────────────────────────────────

#[derive(Debug, Serialize, ToSchema)]
pub struct ConversationResponse {
    pub id:         Uuid,
    pub project_id: Uuid,
    pub title:      Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<crate::domain::conversation::Conversation> for ConversationResponse {
    fn from(c: crate::domain::conversation::Conversation) -> Self {
        Self {
            id:         c.id,
            project_id: c.project_id,
            title:      c.title,
            created_at: c.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ConversationWithMessagesResponse {
    pub id:         Uuid,
    pub project_id: Uuid,
    pub title:      Option<String>,
    pub created_at: DateTime<Utc>,
    pub messages:   Vec<MessageResponse>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MessageResponse {
    pub id:         Uuid,
    pub role:       String,
    pub content:    String,
    pub created_at: DateTime<Utc>,
    pub sources:    Vec<SourceResponse>,
}

// ── Chat structured response ──────────────────────────────────────────────────

/// A single item within a section's content list.
/// The type determines how the frontend renders it.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentItem {
    /// Plain explanation text.
    Paragraph {
        text: String,
    },
    /// A subheading within the section.
    Heading {
        /// 2 = ##, 3 = ###
        level: u8,
        text:  String,
    },
    /// A bullet point, level 1 = top level, 2 = nested.
    Point {
        level: u8,
        text:  String,
    },
    /// One line of code. indent 0 = no indent, 1 = 4 spaces, etc.
    CodeLine {
        indent: u8,
        text:   String,
    },
    /// An empty line separator.
    Blank,
}

/// A section of the answer — either text explanation or code.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SectionResponse {
    /// Section heading.
    pub title: String,
    /// "text" | "code" | "code_suggestion"
    #[serde(rename = "type")]
    pub section_type: String,
    /// Programming language for code sections.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language:   Option<String>,
    /// File the code belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path:  Option<String>,
    /// First line in the original file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_line: Option<i32>,
    /// Last line in the original file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_line:   Option<i32>,
    /// GitHub deep link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github_url: Option<String>,
    /// Ordered content items.
    pub content: Vec<ContentItem>,
}

/// A source reference with GitHub deep link.
#[derive(Debug, Serialize, ToSchema)]
pub struct SourceResponse {
    pub index:      usize,
    pub file_path:  String,
    pub start_line: i32,
    pub end_line:   i32,
    pub repo:       String,
    pub repo_owner: String,
    pub repo_name:  String,
    pub language:   String,
    pub github_url: String,
}

/// The complete structured chat response.
#[derive(Debug, Serialize, ToSchema)]
pub struct ChatResponse {
    /// The user's original question.
    pub question:        String,
    /// Short 1-2 sentence summary shown at the top.
    pub summary:          String,
    /// Ordered sections of the answer.
    pub sections:         Vec<SectionResponse>,
    /// Source citations with GitHub links.
    pub sources:          Vec<SourceResponse>,
    pub conversation_id:  Uuid,
    pub message_id:       Uuid,
}
