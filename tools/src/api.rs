use axum::{
    extract::{State, Json},
    response::IntoResponse,
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::tool_manager::ToolManager;
use crate::tool_response::ToolResponse;

#[derive(Clone)]
pub struct ToolsState {
    pub manager: Arc<ToolManager>,
}

pub fn create_tools_router(manager: Arc<ToolManager>) -> Router {
    let state = ToolsState { manager };

    Router::new()
        .route("/status", get(status_handler))
        .route("/list", get(list_tools_handler))
        .route("/execute", post(execute_handler))
        .with_state(state)
}

async fn status_handler() -> impl IntoResponse {
    Json(json!({ "status": "ok", "engine": "mark5_tools" }))
}

async fn list_tools_handler(State(state): State<ToolsState>) -> impl IntoResponse {
    let tools = state.manager.get_available_tools().await;
    Json(json!({ "available_tools": tools }))
}

#[derive(Deserialize)]
struct ExecuteRequest {
    query: String,
    args: Value,
}

async fn execute_handler(
    State(state): State<ToolsState>,
    Json(payload): Json<ExecuteRequest>,
) -> Result<Json<ToolResponse>, (axum::http::StatusCode, String)> {
    match state.manager.process_query(&payload.query, payload.args).await {
        Ok(res) => Ok(Json(res)),
        Err(e) => Err((
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to execute tool: {}", e),
        )),
    }
}
