use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use futures::stream::{self, Stream};
use serde::{Deserialize, Serialize};
use tower_http::services::{ServeDir, ServeFile};

use crate::chat::ChatOrchestrator;
use crate::model_catalog::{CatalogModel, DownloadStatus, ModelDownloadManager};
use mark5_ai::inference::{ChatMessage as InferenceChatMessage, InferenceEngine};
use mark5_ai::model::ModelManager;
use mark5_documents::DocumentEngine;
use mark5_memory::MemoryEngine;
use mark5_storage::chat_db::{ChatDb, ChatSession};
use mark5_system::events::EventBus;

#[derive(Clone)]
pub struct ApiState {
    pub model_manager: Arc<ModelManager>,
    pub inference_engine: Arc<InferenceEngine>,
    pub event_bus: Arc<EventBus>,
    pub chat_db: Arc<ChatDb>,
    pub document_engine: Arc<DocumentEngine>,
    pub memory_engine: Arc<MemoryEngine>,
    pub chat_orchestrator: Arc<ChatOrchestrator>,
    pub performance: Arc<mark5_performance::PerformanceManager>,
    pub model_downloads: Arc<ModelDownloadManager>,
    pub models_dir: PathBuf,
    /// Tracks the last session ID seen for detecting session switches.
    /// When the user switches to a new chat, we trigger a session-end summary for the previous one.
    pub last_session_id: Arc<Mutex<Option<String>>>,
}

#[derive(Serialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: Option<T>,
    pub error: Option<String>,
}

impl<T> ApiResponse<T> {
    pub fn success(data: T) -> Self {
        ApiResponse {
            success: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn error(error: String) -> Self {
        ApiResponse {
            success: false,
            data: None,
            error: Some(error),
        }
    }
}

async fn health_check() -> impl IntoResponse {
    StatusCode::OK
}

async fn get_diagnostics(State(state): State<ApiState>) -> Json<ApiResponse<serde_json::Value>> {
    let active_model = state.model_manager.get_active_model();
    let stats = state.performance.get_current_stats();
    
    let info = serde_json::json!({
        "status": "ok",
        "cpu_usage": stats.cpu_usage,
        "ram_usage_bytes": stats.total_memory_usage,
        "active_model": active_model.map(|m| m.name),
        "inference_engine_port": state.inference_engine.chat(vec![]).await.is_ok(),
    });
    Json(ApiResponse::success(info))
}

async fn get_models(State(state): State<ApiState>) -> Json<ApiResponse<Vec<mark5_ai::model::Model>>> {
    let models = state.model_manager.list_models();
    Json(ApiResponse::success(models))
}

#[derive(Serialize)]
pub struct CatalogItemView {
    #[serde(flatten)]
    pub entry: CatalogModel,
    pub installed: bool,
    pub download: Option<DownloadStatus>,
}

async fn get_models_catalog(State(state): State<ApiState>) -> Json<ApiResponse<Vec<CatalogItemView>>> {
    let items = state
        .model_downloads
        .catalog()
        .into_iter()
        .map(|entry| {
            let installed = state.model_downloads.is_installed(&entry.filename);
            let download = state.model_downloads.get_status(&entry.id);
            CatalogItemView {
                entry,
                installed,
                download,
            }
        })
        .collect();
    Json(ApiResponse::success(items))
}

#[derive(Deserialize)]
pub struct DownloadModelRequest {
    pub id: String,
}

fn parse_size_label_to_bytes(label: &str) -> u64 {
    let has_gb = label.to_uppercase().contains("GB");
    let has_mb = label.to_uppercase().contains("MB");
    let val_str: String = label.chars().filter(|c| c.is_digit(10) || *c == '.').collect();
    if let Ok(val) = val_str.parse::<f64>() {
        if has_gb {
            (val * 1024.0 * 1024.0 * 1024.0) as u64
        } else if has_mb {
            (val * 1024.0 * 1024.0) as u64
        } else {
            0
        }
    } else {
        0
    }
}

fn format_size(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.1} MB", mb)
    }
}

async fn download_model(
    State(state): State<ApiState>,
    Json(req): Json<DownloadModelRequest>,
) -> Json<ApiResponse<DownloadStatus>> {
    let Some(entry) = state
        .model_downloads
        .catalog()
        .into_iter()
        .find(|e| e.id == req.id)
    else {
        return Json(ApiResponse::error("Unknown model id".to_string()));
    };

    if state.model_downloads.is_installed(&entry.filename) {
        return Json(ApiResponse::success(DownloadStatus {
            id: entry.id,
            status: "complete".to_string(),
            progress: 100.0,
            bytes_downloaded: 0,
            total_bytes: None,
            error: None,
        }));
    }

    // Check available storage space on the models directory
    if let Some((_, available, _, _)) = crate::portable::get_disk_space(&state.models_dir) {
        let model_size_bytes = parse_size_label_to_bytes(&entry.size_label);
        let min_required = model_size_bytes.saturating_add(500 * 1024 * 1024); // model size + 500 MB
        if available < min_required {
            return Json(ApiResponse::error(format!(
                "Insufficient storage! Model requires {} space, but only {} is available. A minimum of 500 MB must remain free after download.",
                format_size(model_size_bytes),
                format_size(available)
            )));
        }
    }

    state.model_downloads.clone().start_download(
        entry.clone(),
        state.model_manager.clone(),
        state.models_dir.clone(),
    );

    Json(ApiResponse::success(DownloadStatus {
        id: entry.id,
        status: "downloading".to_string(),
        progress: 0.0,
        bytes_downloaded: 0,
        total_bytes: None,
        error: None,
    }))
}

async fn get_download_status(
    State(state): State<ApiState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Json<ApiResponse<DownloadStatus>> {
    match state.model_downloads.get_status(&id) {
        Some(s) => Json(ApiResponse::success(s)),
        None => Json(ApiResponse::error("No download job".to_string())),
    }
}

async fn cancel_download_model(
    State(state): State<ApiState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Json<ApiResponse<()>> {
    state.model_downloads.cancel_download(&id);
    Json(ApiResponse::success(()))
}

async fn download_stream(
    State(state): State<ApiState>,
) -> Sse<impl Stream<Item = Result<SseEvent, std::convert::Infallible>>> {
    let stream = stream::unfold(
        (state.model_downloads.clone(), Instant::now()),
        move |(downloads, _last_tick)| async move {
            tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;
            let statuses = downloads.all_statuses();
            let event = SseEvent::default()
                .json_data(&statuses)
                .unwrap_or_else(|_| SseEvent::default().data("[]"));
            Some((Ok(event), (downloads, Instant::now())))
        },
    );

    Sse::new(stream).keep_alive(KeepAlive::default())
}

async fn delete_downloaded_model(
    State(state): State<ApiState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Json<ApiResponse<()>> {
    // Try to find the model by:
    // 1. Direct ID lookup (works when using model_ prefixed IDs)
    // 2. Filename from catalog (works when using catalog IDs like "smollm2-360m")
    let model = state.model_manager.get_model(&id).or_else(|| {
        // Look up catalog entry by ID, then find by filename
        let catalog_entry = state.model_downloads.catalog().into_iter().find(|e| e.id == id);
        if let Some(entry) = catalog_entry {
            state.model_manager.find_by_filename(&entry.filename)
        } else {
            None
        }
    });

    if let Some(model) = model {
        let model_id = model.id.clone();
        if state.model_manager.get_active_model().map(|m| m.id == model_id) == Some(true) {
            let _ = state.inference_engine.unload_model(&model_id).await;
        }
        
        let path = PathBuf::from(&model.path);
        if path.exists() {
            if let Err(e) = std::fs::remove_file(&path) {
                return Json(ApiResponse::error(format!("Failed to delete model file: {}", e)));
            }
        }
        if let Err(e) = state.model_manager.scan_models(&state.models_dir).await {
            return Json(ApiResponse::error(format!("Failed to rescan models: {}", e)));
        }
        Json(ApiResponse::success(()))
    } else {
        Json(ApiResponse::error("Model not found".to_string()))
    }
}

async fn rescan_models(State(state): State<ApiState>) -> Json<ApiResponse<()>> {
    match state.model_manager.scan_models(&state.models_dir).await {
        Ok(_) => Json(ApiResponse::success(())),
        Err(e) => Json(ApiResponse::error(e.to_string())),
    }
}

#[derive(Deserialize)]
pub struct LoadModelRequest {
    pub model_id: String,
}

async fn load_model(
    State(state): State<ApiState>,
    Json(req): Json<LoadModelRequest>,
) -> impl IntoResponse {
    tracing::info!("Loading model: {}", req.model_id);

    match state.inference_engine.load_model_by_name(&req.model_id).await {
        Ok(_) => (StatusCode::OK, Json(ApiResponse::success(()))),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(ApiResponse::error(e.to_string()))),
    }
}

async fn unload_model(
    State(state): State<ApiState>,
    Json(req): Json<LoadModelRequest>,
) -> impl IntoResponse {
    tracing::info!("Unloading model: {}", req.model_id);

    match state.inference_engine.unload_model(&req.model_id).await {
        Ok(_) => (StatusCode::OK, Json(ApiResponse::success(()))),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(ApiResponse::error(e.to_string()))),
    }
}

#[derive(Deserialize)]
pub struct ChatMessage {
    pub role: String,
    #[serde(default)]
    pub content: serde_json::Value,
}

#[derive(Deserialize)]
pub struct ChatRequest {
    pub messages: Vec<ChatMessage>,
    pub stream: Option<bool>,
    #[serde(rename = "sessionId")]
    pub session_id: Option<String>,
}

#[derive(Serialize)]
pub struct ChatResponse {
    pub content: String,
}

pub async fn chat(
    State(state): State<ApiState>,
    Json(req): Json<ChatRequest>,
) -> impl IntoResponse {
    let stream = req.stream.unwrap_or(false);

    // ── Normalize for context building (extract text only) ────────────────
    let normalized: Vec<(String, String)> = req
        .messages
        .iter()
        .map(|m| {
            let text = crate::attachment_context::expand_value_content(&m.content);
            (m.role.clone(), text)
        })
        .collect();

    let last_user_content = req
        .messages
        .iter()
        .rev()
        .find(|m| m.role == "user")
        .map(|m| crate::attachment_context::expand_value_content(&m.content))
        .unwrap_or_default();

    let system_content = match state.chat_orchestrator.prepare_context(&normalized, &last_user_content) {
        Ok(prompt) => prompt,
        Err(e) => {
            tracing::error!("Failed to build system prompt context: {}", e);
            "You are a helpful assistant.".to_string()
        }
    };

    // ── Build inference messages preserving original content types ────────
    // The inference engine's ChatMessage uses serde_json::Value for content,
    // so we can pass multi-modal arrays directly for image messages.
    let mut messages: Vec<InferenceChatMessage> = req
        .messages
        .into_iter()
        .map(|m| InferenceChatMessage {
            role: m.role,
            content: m.content, // Preserve original value (string, array for images, etc.)
        })
        .collect();

    if let Some(sys) = messages.iter_mut().find(|m| m.role == "system") {
        // ── Merge: keep the original system prompt instructions from frontend
        //    but inject our memory/document context at the end
        let original = sys.content.as_str().unwrap_or("").to_string();
        sys.content = serde_json::Value::String(merge_system_prompts(&original, &system_content));
    } else {
        // No system message from frontend — insert ours
        messages.insert(
            0,
            InferenceChatMessage {
                role: "system".to_string(),
                content: serde_json::Value::String(system_content),
            },
        );
    }

    if stream {
        match state.inference_engine.chat_stream(messages).await {
            Ok(res) => {
                let stream = res.bytes_stream();
                let body = axum::body::Body::from_stream(stream);
                let headers = axum::http::HeaderMap::from_iter(vec![
                    (axum::http::header::CONTENT_TYPE, axum::http::HeaderValue::from_static("text/event-stream")),
                    (axum::http::header::CACHE_CONTROL, axum::http::HeaderValue::from_static("no-cache")),
                    (axum::http::header::CONNECTION, axum::http::HeaderValue::from_static("keep-alive")),
                ]);
                (StatusCode::OK, headers, body).into_response()
            }
            Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(ApiResponse::<()>::error(e.to_string()))).into_response(),
        }
    } else {
        match state.inference_engine.chat(messages).await {
            Ok(content) => {
                let response = ChatResponse { content };
                (StatusCode::OK, Json(ApiResponse::success(response))).into_response()
            }
            Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(ApiResponse::<()>::error(e.to_string()))).into_response(),
        }
    }
}

/// Merge the frontend's system prompt instructions with the backend's context.
/// This preserves the frontend's detailed formatting guidelines while adding
/// memory/document context from the backend retrieval pipeline.
fn merge_system_prompts(original: &str, backend_context: &str) -> String {
    // If backend context contains only base instructions (no memory/docs context),
    // prefer the frontend's more detailed version
    if backend_context.is_empty()
        || backend_context == "You are a helpful assistant."
        || (!backend_context.contains("Relevant context")
            && !backend_context.contains("Document context")
            && backend_context.len() < 200)
    {
        if !original.is_empty() {
            return original.to_string();
        }
        return backend_context.to_string();
    }

    // Backend has injected memory/document context — append it to frontend instructions
    if !original.is_empty() {
        format!("{}\n\n---\n{}\n---", original.trim(), backend_context.trim())
    } else {
        backend_context.to_string()
    }
}



pub async fn get_chats(State(state): State<ApiState>) -> Json<ApiResponse<Vec<ChatSession>>> {
    match state.chat_db.get_all_sessions() {
        Ok(sessions) => Json(ApiResponse::success(sessions)),
        Err(e) => {
            tracing::error!("Failed to get chats: {}", e);
            Json(ApiResponse::error(e.to_string()))
        }
    }
}

pub async fn upsert_chat(
    State(state): State<ApiState>,
    Json(session): Json<ChatSession>,
) -> Json<ApiResponse<()>> {
    match state.chat_db.upsert_session(&session) {
        Ok(_) => {
            // Build full conversation history for background processing
            let mut full_history: Vec<(String, String)> = Vec::new();
            for msg in &session.messages {
                let content = match &msg.content {
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Object(obj) => obj
                        .get("content")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    _ => continue,
                };
                full_history.push((msg.role.clone(), content));
            }

            if let (Some(user_msg), Some(asst_msg)) = last_exchange(&session) {
                state.chat_orchestrator.trigger_background_updates(
                    session.id.clone(),
                    user_msg,
                    asst_msg,
                    full_history.clone(),
                );
            }

            // ── Session-switch detection ────────────────────────────────
            // If the user saved a different session than last time, the previous one
            // has ended. Trigger an end-of-session summary for it.
            let prev_session_id = {
                let mut last = state.last_session_id.lock().unwrap();
                let prev = last.take();
                *last = Some(session.id.clone());
                prev
            };

            if let Some(prev_id) = prev_session_id {
                if prev_id != session.id {
                    // The previous session has ended — load its messages and generate a summary
                    if let Some(prev_history) = state.chat_db.get_messages(&prev_id).ok().map(|msgs| {
                        msgs.into_iter()
                            .filter_map(|m| {
                                let content = match &m.content {
                                    serde_json::Value::String(s) => s.clone(),
                                    serde_json::Value::Object(obj) => obj
                                        .get("content")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("")
                                        .to_string(),
                                    _ => String::new(),
                                };
                                if content.is_empty() { None } else { Some((m.role.clone(), content)) }
                            })
                            .collect::<Vec<_>>()
                    }) {
                        if !prev_history.is_empty() {
                            state.chat_orchestrator.trigger_session_end_summary(
                                prev_id,
                                prev_history,
                            );
                        }
                    }
                }
            }
            Json(ApiResponse::success(()))
        }
        Err(e) => {
            tracing::error!("Failed to upsert chat: {}", e);
            Json(ApiResponse::error(e.to_string()))
        }
    }
}

pub async fn delete_chat(
    State(state): State<ApiState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Json<ApiResponse<()>> {
    if let Err(e) = state.chat_db.delete_session(&id) {
        tracing::error!("Failed to delete chat session {}: {}", id, e);
        return Json(ApiResponse::error(e.to_string()));
    }
    Json(ApiResponse::success(()))
}

pub async fn get_setting(
    State(state): State<ApiState>,
    axum::extract::Path(key): axum::extract::Path<String>,
) -> Json<ApiResponse<String>> {
    match state.chat_db.get_setting(&key) {
        Some(val) => Json(ApiResponse::success(val)),
        None => Json(ApiResponse::success("".to_string())),
    }
}

#[derive(Deserialize)]
pub struct SettingRequest {
    pub value: String,
}

pub async fn set_setting(
    State(state): State<ApiState>,
    axum::extract::Path(key): axum::extract::Path<String>,
    Json(req): Json<SettingRequest>,
) -> Json<ApiResponse<()>> {
    match state.chat_db.set_setting(&key, &req.value) {
        Ok(_) => Json(ApiResponse::success(())),
        Err(e) => Json(ApiResponse::error(e.to_string())),
    }
}

#[derive(Deserialize)]
pub struct ClearSystemRequest {
    pub chats: bool,
    pub documents: bool,
    pub memory: bool,
}

pub async fn clear_system_data(
    State(state): State<ApiState>,
    Json(req): Json<ClearSystemRequest>,
) -> Json<ApiResponse<()>> {
    if req.chats {
        if let Err(e) = state.chat_db.clear_all_sessions() {
            return Json(ApiResponse::error(format!("Failed to clear chat sessions: {}", e)));
        }
    }
    if req.documents {
        if let Err(e) = state.document_engine.document_manager.clear_all() {
            return Json(ApiResponse::error(format!("Failed to clear document embeddings: {}", e)));
        }
    }
    if req.memory {
        if let Err(e) = state.memory_engine.clear_all_memories() {
            return Json(ApiResponse::error(format!("Failed to clear memories: {}", e)));
        }
    }
    Json(ApiResponse::success(()))
}

#[derive(Serialize)]
pub struct SystemStatsResponse {
    pub document_count: usize,
    pub embedding_count: usize,
    pub conversation_message_count: usize,
    pub user_preference_count: usize,
    pub cpu_usage: f32,
    pub ram_usage: u64,
    pub active_model: Option<String>,
    pub model_status: String,
    pub models_installed: usize,
    pub portable_ready: bool,
    pub total_memory: u64,
    pub storage_total: u64,
    pub storage_used: u64,
    pub storage_available: u64,
    pub storage_name: String,
    pub storage_mount: String,
    pub is_usb_drive: bool,
    pub temperature_c: Option<f32>,
    pub gpu_type: String,
}

pub async fn get_system_stats(State(state): State<ApiState>) -> Json<ApiResponse<SystemStatsResponse>> {
    let (document_count, embedding_count) = state.document_engine.get_store().get_counts().unwrap_or((0, 0));
    let conversation_message_count = state.memory_engine.db.get_all_summaries().map(|s| s.len()).unwrap_or(0);
    let user_preference_count = state.memory_engine.db.get_all_memories().map(|m| m.len()).unwrap_or(0);
    
    let stats = state.performance.get_current_stats();
    let active_model = state.model_manager.get_active_model().map(|m| m.name);
    let models_installed = state.model_manager.list_models().len();
    let model_status = if active_model.is_some() {
        "Active".to_string()
    } else if models_installed > 0 {
        "Loading".to_string()
    } else {
        "NoModel".to_string()
    };

    let app_root = mark5_system::path_manager::app_root();
    let disk_info = crate::portable::get_disk_space(app_root);
    
    let (storage_total, storage_available, storage_name, storage_mount) = match disk_info {
        Some((total, available, name, mount)) => (total, available, name, mount),
        None => (0, 0, "Unknown".to_string(), "Unknown".to_string()),
    };
    
    let storage_used = storage_total.saturating_sub(storage_available);
    
    let is_usb_drive = if cfg!(target_os = "macos") {
        app_root.to_string_lossy().starts_with("/Volumes/")
    } else if cfg!(target_os = "windows") {
        let path_str = app_root.to_string_lossy();
        path_str.len() >= 3 && !path_str.starts_with("C:") && !path_str.starts_with("c:")
    } else {
        false
    };

    Json(ApiResponse::success(SystemStatsResponse {
        document_count,
        embedding_count,
        conversation_message_count,
        user_preference_count,
        cpu_usage: stats.cpu_usage,
        ram_usage: stats.total_memory_usage,
        active_model,
        model_status,
        models_installed,
        portable_ready: models_installed > 0,
        total_memory: stats.total_memory,
        storage_total,
        storage_used,
        storage_available,
        storage_name,
        storage_mount,
        is_usb_drive,
        temperature_c: Some(stats.temperature_c),
        gpu_type: stats.gpu_type,
    }))
}

// ─── Memory API Handlers ───────────────────────────────────────────────────

#[derive(Serialize)]
pub struct MemoryItem {
    pub id: String,
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct SummaryItem {
    pub id: String,
    pub session_id: String,
    pub summary: String,
    pub created_at: String,
}

/// GET /api/memory — List all stored memories
async fn get_all_memories(
    State(state): State<ApiState>,
) -> Json<ApiResponse<Vec<MemoryItem>>> {
    match state.memory_engine.get_all_memories() {
        Ok(memories) => {
            let items: Vec<MemoryItem> = memories
                .into_iter()
                .map(|m| MemoryItem {
                    id: m.id,
                    content: m.content,
                    created_at: m.created_at.to_rfc3339(),
                    updated_at: m.updated_at.to_rfc3339(),
                })
                .collect();
            Json(ApiResponse::success(items))
        }
        Err(e) => {
            tracing::error!("Failed to get memories: {}", e);
            Json(ApiResponse::error(e.to_string()))
        }
    }
}

/// GET /api/memory/search?q=query — Search memories semantically
async fn search_memories(
    State(state): State<ApiState>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Json<ApiResponse<Vec<MemoryItem>>> {
    let query = params.get("q").cloned().unwrap_or_default();
    if query.trim().is_empty() {
        return Json(ApiResponse::error("Query parameter 'q' is required".to_string()));
    }

    match state.memory_engine.retrieve_memories(&query) {
        Ok(results) => {
            // Match the semantic search results against the full memory list
            let all = state.memory_engine.get_all_memories().unwrap_or_default();
            let items: Vec<MemoryItem> = all
                .into_iter()
                .filter(|m| results.iter().any(|r| m.content.contains(r.as_str()) || r.contains(&m.content)))
                .map(|m| MemoryItem {
                    id: m.id,
                    content: m.content,
                    created_at: m.created_at.to_rfc3339(),
                    updated_at: m.updated_at.to_rfc3339(),
                })
                .collect();
            Json(ApiResponse::success(items))
        }
        Err(e) => {
            tracing::error!("Failed to search memories: {}", e);
            Json(ApiResponse::error(e.to_string()))
        }
    }
}

/// GET /api/memory/summaries — List all session summaries
async fn get_all_summaries(
    State(state): State<ApiState>,
) -> Json<ApiResponse<Vec<SummaryItem>>> {
    match state.memory_engine.get_all_summaries() {
        Ok(summaries) => {
            let items: Vec<SummaryItem> = summaries
                .into_iter()
                .map(|s| SummaryItem {
                    id: s.id,
                    session_id: s.session_id,
                    summary: s.summary,
                    created_at: s.created_at.to_rfc3339(),
                })
                .collect();
            Json(ApiResponse::success(items))
        }
        Err(e) => {
            tracing::error!("Failed to get summaries: {}", e);
            Json(ApiResponse::error(e.to_string()))
        }
    }
}

/// DELETE /api/memory/:id — Delete a specific memory
async fn delete_memory(
    State(state): State<ApiState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Json<ApiResponse<()>> {
    match state.memory_engine.delete_memory(&id) {
        Ok(_) => Json(ApiResponse::success(())),
        Err(e) => {
            tracing::error!("Failed to delete memory {}: {}", id, e);
            Json(ApiResponse::error(e.to_string()))
        }
    }
}

/// DELETE /api/memory/summaries/:id — Delete a specific summary
async fn delete_summary(
    State(state): State<ApiState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Json<ApiResponse<()>> {
    match state.memory_engine.delete_summary(&id) {
        Ok(_) => Json(ApiResponse::success(())),
        Err(e) => {
            tracing::error!("Failed to delete summary {}: {}", id, e);
            Json(ApiResponse::error(e.to_string()))
        }
    }
}

pub fn create_router(
    model_manager: Arc<ModelManager>,
    inference_engine: Arc<InferenceEngine>,
    event_bus: Arc<EventBus>,
    chat_db: Arc<ChatDb>,
    document_engine: Arc<DocumentEngine>,
    memory_engine: Arc<MemoryEngine>,
    chat_orchestrator: Arc<ChatOrchestrator>,
    model_downloads: Arc<ModelDownloadManager>,
    models_dir: PathBuf,
    performance: Arc<mark5_performance::PerformanceManager>,
    vision: Arc<mark5_vision::VisionManager>,
    tools: Arc<mark5_tools::ToolManager>,
    frontend_dir: &str,
) -> Router {
    let state = ApiState {
        model_manager,
        inference_engine,
        event_bus,
        chat_db,
        document_engine: document_engine.clone(),
        memory_engine,
        chat_orchestrator,
        performance: performance.clone(),
        model_downloads,
        models_dir,
        last_session_id: Arc::new(Mutex::new(None)),
    };

    let api_router = Router::new()
        .route("/health", get(health_check))
        .route("/system/stats", get(get_system_stats))
        .route("/system/clear", post(clear_system_data))
        .route("/diagnostics", get(get_diagnostics))
        .route("/models", get(get_models))
        .route("/models/catalog", get(get_models_catalog))
        .route("/models/download", post(download_model))
        .route("/models/download/stream", get(download_stream))
        .route("/models/download/:id", get(get_download_status))
        .route("/models/download/cancel/:id", post(cancel_download_model))
        .route("/models/delete/:id", axum::routing::delete(delete_downloaded_model))
        .route("/models/rescan", post(rescan_models))
        .route("/models/load", post(load_model))
        .route("/models/unload", post(unload_model))
        .route("/settings/:key", get(get_setting))
        .route("/settings/:key", post(set_setting))
        .route("/chat", post(chat))
        .route("/chats", get(get_chats).post(upsert_chat))
        .route("/chats/:id", axum::routing::delete(delete_chat))
        // Memory API routes
        .route("/memory", get(get_all_memories))
        .route("/memory/search", get(search_memories))
        .route("/memory/summaries", get(get_all_summaries))
        .route("/memory/:id", axum::routing::delete(delete_memory))
        .route("/memory/summaries/:id", axum::routing::delete(delete_summary));

    let embedding_router = mark5_documents::api::create_embedding_router(
        document_engine.document_manager.clone()
    );

    let retrieval_router = mark5_documents::api::create_retrieval_router(
        document_engine.retrieval_manager.clone()
    );

    let performance_router = mark5_performance::api::create_performance_router(
        performance.clone()
    );

    let vision_router = mark5_vision::api::create_vision_router(
        vision.clone()
    );

    let tools_router = mark5_tools::api::create_tools_router(
        tools.clone()
    );

    let index_path = std::path::Path::new(frontend_dir).join("index.html");
    let assets_dir = std::path::Path::new(frontend_dir).join("assets");

    Router::new()
        .nest("/api", api_router)
        .with_state(state)
        .nest("/embedding", embedding_router)
        .nest("/retrieval", retrieval_router)
        .nest("/performance", performance_router)
        .nest("/vision", vision_router)
        .nest("/tools", tools_router)
        .nest_service("/assets", ServeDir::new(assets_dir))
        .fallback_service(
            ServeDir::new(frontend_dir)
                .fallback(ServeFile::new(index_path)),
        )
}

fn last_exchange(session: &ChatSession) -> (Option<String>, Option<String>) {
    let mut last_user: Option<String> = None;
    let mut last_assistant: Option<String> = None;
    for msg in &session.messages {
        let content = match &msg.content {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Object(obj) => obj
                .get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            _ => continue,
        };
        if msg.role == "user" {
            last_user = Some(content);
        } else if msg.role == "assistant" {
            last_assistant = Some(content);
        }
    }
    (last_user, last_assistant)
}
