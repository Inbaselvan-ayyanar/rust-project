/// Qdrant search operations.
///
/// Used in Phase 5 (RAG loop) to retrieve relevant chunks
/// for a given query vector, filtered to the repositories
/// a project has access to.

use anyhow::{Context, Result};
use qdrant_client::{
    qdrant::{Condition, Filter, QueryPointsBuilder},
    Qdrant,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A retrieved chunk returned by a semantic search.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetrievedChunk {
    pub repo_id:     Uuid,
    pub file_path:   String,
    pub start_line:  u64,
    pub end_line:    u64,
    pub language:    String,
    pub content:     String,
    pub chunk_index: u64,
    pub score:       f32,
}

/// Search for the top-K chunks most similar to `query_vector`,
/// filtered to only the repositories belonging to the project.
///
/// `repo_ids` comes from `db::project_repositories::find_repo_ids_by_project`.
pub async fn search_chunks(
    client:          &Qdrant,
    collection_name: &str,
    query_vector:    Vec<f32>,
    repo_ids:        &[Uuid],
    limit:           u64,
) -> Result<Vec<RetrievedChunk>> {
    if repo_ids.is_empty() {
        return Ok(vec![]);
    }

    // Build the repo_id filter — only return chunks from repos this project owns.
    let repo_id_strings: Vec<String> =
        repo_ids.iter().map(|id| id.to_string()).collect();

    let filter = Filter::must(
        repo_id_strings
            .iter()
            .map(|id| Condition::matches("repo_id", id.clone()))
            .collect::<Vec<_>>(),
    );

    let response = client
        .query(
            QueryPointsBuilder::new(collection_name)
                .query(query_vector)
                .filter(filter)
                .limit(limit)
                .with_payload(true),
        )
        .await
        .context("Qdrant search failed")?;

    let chunks = response
        .result
        .into_iter()
        .filter_map(|point| {
            let payload = point.payload;
            let score   = point.score;

            let repo_id = payload.get("repo_id")?.as_str()?.parse::<Uuid>().ok()?;
            let file_path   = payload.get("file_path")?.as_str()?.to_string();
            let start_line  = payload.get("start_line")?.as_integer()? as u64;
            let end_line    = payload.get("end_line")?.as_integer()? as u64;
            let language    = payload.get("language")?.as_str()?.to_string();
            let content     = payload.get("content")?.as_str()?.to_string();
            let chunk_index = payload.get("chunk_index")?.as_integer()? as u64;

            Some(RetrievedChunk {
                repo_id,
                file_path,
                start_line,
                end_line,
                language,
                content,
                chunk_index,
                score,
            })
        })
        .collect();

    Ok(chunks)
}
