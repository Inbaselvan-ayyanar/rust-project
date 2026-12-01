/// Qdrant upsert operations.
///
/// Handles collection creation and chunk upsert.
/// Point IDs are stable hashes of (repo_id + file_path + chunk_index)
/// so re-ingesting a repository is idempotent — existing points are
/// overwritten with updated content rather than duplicated.

use anyhow::{Context, Result};
use qdrant_client::{
    Payload,
    qdrant::{
        CreateCollectionBuilder, Distance, PointStruct,
        UpsertPointsBuilder, VectorParamsBuilder, CollectionExistsRequest,
    },
    Qdrant,
};
use serde_json::json;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use uuid::Uuid;

/// A chunk ready to be upserted into Qdrant.
#[derive(Debug, Clone)]
pub struct ChunkPoint {
    pub repo_id:     Uuid,
    pub file_path:   String,
    pub start_line:  usize,
    pub end_line:    usize,
    pub language:    String,
    pub content:     String,
    pub chunk_index: usize,
    pub embedding:   Vec<f32>,
}

/// Ensure the repository_chunks collection exists.
/// Creates it if absent, skips if already present.
pub async fn ensure_collection(
    client:          &Qdrant,
    collection_name: &str,
    vector_dimension: u64,
) -> Result<()> {
    let exists = client
        .collection_exists(collection_name)
        .await
        .context("failed to check collection existence")?;

    if exists {
        tracing::debug!("collection '{}' already exists", collection_name);
        return Ok(());
    }

    tracing::info!(
        "creating collection '{}' with dimension {}",
        collection_name, vector_dimension
    );

    client
        .create_collection(
            CreateCollectionBuilder::new(collection_name)
                .vectors_config(
                    VectorParamsBuilder::new(vector_dimension, Distance::Cosine),
                ),
        )
        .await
        .context("failed to create Qdrant collection")?;

    tracing::info!("collection '{}' created", collection_name);
    Ok(())
}

/// Upsert a batch of chunk points into Qdrant.
/// Uses content-addressed IDs so re-ingestion is safe.
pub async fn upsert_chunks(
    client:          &Qdrant,
    collection_name: &str,
    chunks:          Vec<ChunkPoint>,
) -> Result<()> {
    if chunks.is_empty() {
        return Ok(());
    }

    let points: Vec<PointStruct> = chunks
        .into_iter()
        .map(|chunk| {
            let point_id = stable_hash_id(
                &chunk.repo_id.to_string(),
                &chunk.file_path,
                chunk.chunk_index,
            );

            let payload = Payload::try_from(json!({
                "repo_id":     chunk.repo_id.to_string(),
                "file_path":   chunk.file_path,
                "start_line":  chunk.start_line,
                "end_line":    chunk.end_line,
                "language":    chunk.language,
                "content":     chunk.content,
                "chunk_index": chunk.chunk_index,
            }))
            .expect("payload serialisation failed");

            PointStruct::new(point_id, chunk.embedding, payload)
        })
        .collect();

    tracing::debug!("upserting {} points into '{}'", points.len(), collection_name);

    client
        .upsert_points(
            UpsertPointsBuilder::new(collection_name, points).wait(true),
        )
        .await
        .context("failed to upsert points into Qdrant")?;

    Ok(())
}

/// Generate a stable u64 point ID from repo_id + file_path + chunk_index.
/// Deterministic — same inputs always produce the same ID.
/// This makes re-ingestion idempotent.
fn stable_hash_id(repo_id: &str, file_path: &str, chunk_index: usize) -> u64 {
    let mut hasher = DefaultHasher::new();
    repo_id.hash(&mut hasher);
    file_path.hash(&mut hasher);
    chunk_index.hash(&mut hasher);
    hasher.finish()
}
