use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct MessageSource {
    pub id:         Uuid,
    pub message_id: Uuid,
    pub repo_id:    Uuid,
    pub file_path:  String,
    pub start_line: i32,
    pub end_line:   i32,
    pub chunk_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateMessageSource {
    pub message_id: Uuid,
    pub repo_id:    Uuid,
    pub file_path:  String,
    pub start_line: i32,
    pub end_line:   i32,
    pub chunk_text: String,
}

impl MessageSource {
    pub fn github_url(&self, owner: &str, repo: &str, branch: &str) -> String {
        format!(
            "https://github.com/{owner}/{repo}/blob/{branch}/{}#L{}-L{}",
            self.file_path, self.start_line, self.end_line
        )
    }
}
