use axum::{
    extract::{Multipart, State},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use std::sync::Arc;

use crate::vision_manager::VisionManager;
use crate::image_context::ImageContext;

#[derive(Clone)]
pub struct VisionState {
    pub manager: Arc<VisionManager>,
}

pub fn create_vision_router(manager: Arc<VisionManager>) -> Router {
    let state = VisionState { manager };

    Router::new()
        .route("/analyze", post(analyze_handler))
        .route("/describe", post(describe_handler))
        .route("/context", post(context_handler))
        .route("/status", get(status_handler))
        .with_state(state)
}

async fn status_handler() -> impl IntoResponse {
    Json(json!({ "status": "ok", "engine": "mark5_vision" }))
}

async fn analyze_handler(
    State(state): State<VisionState>,
    mut multipart: Multipart,
) -> Result<Json<ImageContext>, (axum::http::StatusCode, String)> {
    if let Some(field) = multipart.next_field().await.map_err(|e| {
        (axum::http::StatusCode::BAD_REQUEST, format!("Multipart error: {}", e))
    })? {
        let data = field.bytes().await.map_err(|e| {
            (axum::http::StatusCode::BAD_REQUEST, format!("Failed to read bytes: {}", e))
        })?;

        let context = state.manager.process_image_bytes(&data).await.map_err(|e| {
            (axum::http::StatusCode::INTERNAL_SERVER_ERROR, format!("Vision processing failed: {}", e))
        })?;

        return Ok(Json(context));
    }

    Err((axum::http::StatusCode::BAD_REQUEST, "No image provided".to_string()))
}

async fn describe_handler(
    State(state): State<VisionState>,
    multipart: Multipart,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let ctx = analyze_handler(State(state), multipart).await?;
    Ok(Json(json!({ "description": ctx.description })))
}

async fn context_handler(
    State(state): State<VisionState>,
    multipart: Multipart,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let ctx = analyze_handler(State(state), multipart).await?;
    Ok(Json(json!({ "structured_context": ctx.to_prompt_string() })))
}
