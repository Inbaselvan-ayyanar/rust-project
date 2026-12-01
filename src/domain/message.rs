use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
    System,
}

impl MessageRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::User      => "user",
            Self::Assistant => "assistant",
            Self::System    => "system",
        }
    }
}

impl TryFrom<String> for MessageRole {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        match s.as_str() {
            "user"      => Ok(Self::User),
            "assistant" => Ok(Self::Assistant),
            "system"    => Ok(Self::System),
            other       => Err(format!("unknown message role: {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct Message {
    pub id:              Uuid,
    pub conversation_id: Uuid,
    pub role:            String,
    pub content:         String,
    pub token_count:     i32,
    pub turn_index:      i32,
    pub created_at:      DateTime<Utc>,
}

impl Message {
    pub fn role(&self) -> Result<MessageRole, String> {
        MessageRole::try_from(self.role.clone())
    }

    pub fn estimate_tokens(content: &str) -> i32 {
        ((content.len() as f32) / 4.0).ceil() as i32
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateMessage {
    pub conversation_id: Uuid,
    pub role:            MessageRole,
    pub content:         String,
    pub token_count:     i32,
    pub turn_index:      i32,
}
