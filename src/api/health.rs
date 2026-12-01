use crate::state::AppState;
use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use serde_json::json;

/// GET /health
///
/// Returns the live status of every backing service.
/// A 200 means all connections are reachable.
/// A 503 means at least one dependency is unavailable.
pub async fn health_check(State(state): State<AppState>) -> impl IntoResponse {
    let db_ok = sqlx::query("SELECT 1")
        .execute(&state.db)
        .await
        .is_ok();

    let redis_ok = async {
        let mut conn = state.redis.get().await.ok()?;
        deadpool_redis::redis::cmd("PING")
            .query_async::<String>(&mut conn)
            .await
            .ok()
    }
    .await
    .is_some();

    let qdrant_ok = state.qdrant.list_collections().await.is_ok();

    let all_ok = db_ok && redis_ok && qdrant_ok;

    let status = if all_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    let body = Json(json!({
        "status": if all_ok { "ok" } else { "degraded" },
        "services": {
            "postgres": if db_ok     { "ok" } else { "unavailable" },
            "redis":    if redis_ok  { "ok" } else { "unavailable" },
            "qdrant":   if qdrant_ok { "ok" } else { "unavailable" },
        }
    }));

    (status, body)
}
