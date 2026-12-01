use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum IngestionStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

impl IngestionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending   => "pending",
            Self::Running   => "running",
            Self::Completed => "completed",
            Self::Failed    => "failed",
        }
    }
}

impl TryFrom<String> for IngestionStatus {
    type Error = String;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        match s.as_str() {
            "pending"   => Ok(Self::Pending),
            "running"   => Ok(Self::Running),
            "completed" => Ok(Self::Completed),
            "failed"    => Ok(Self::Failed),
            other       => Err(format!("unknown ingestion status: {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct Repository {
    pub id:               Uuid,
    pub github_url:       String,
    pub owner:            String,
    pub name:             String,
    pub default_branch:   String,
    pub ingestion_status: String,
    pub ingested_at:      Option<DateTime<Utc>>,
    pub created_at:       DateTime<Utc>,
}

impl Repository {
    pub fn status(&self) -> Result<IngestionStatus, String> {
        IngestionStatus::try_from(self.ingestion_status.clone())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateRepository {
    pub github_url:     String,
    pub owner:          String,
    pub name:           String,
    pub default_branch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ProjectRepository {
    pub project_id: Uuid,
    pub repo_id:    Uuid,
}
