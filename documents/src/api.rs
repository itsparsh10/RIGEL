use axum::{
    body::Body,
    extract::{Multipart, Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::Serialize;
use std::path::Path as StdPath;
use std::sync::Arc;
use crate::document_manager::DocumentManager;
use crate::metadata::DocumentListItem;
use crate::processing_tracker::ProcessingStatus;
use crate::upload_store::{file_type_from_name, format_file_size};

#[derive(Clone)]
pub struct EmbeddingApiState {
    pub manager: Arc<DocumentManager>,
}

#[derive(Serialize)]
pub struct StatusResponse {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub fn create_embedding_router(manager: Arc<DocumentManager>) -> Router {
    let state = EmbeddingApiState { manager };

    Router::new()
        .route("/upload", post(upload_document))
        .route("/register", post(register_file))
        .route("/documents", get(get_documents))
        .route("/status/:id", get(get_status))
        .route("/content/:id", get(get_content))
        .route("/download/:id", get(download_document))
        .route("/document/:id", delete(delete_document))
        .with_state(state)
}

fn status_to_string(status: ProcessingStatus) -> (String, Option<String>) {
    match status {
        ProcessingStatus::Processing => ("processing".to_string(), None),
        ProcessingStatus::Ready => ("ready".to_string(), None),
        ProcessingStatus::Error(msg) => ("error".to_string(), Some(msg)),
    }
}

fn resolve_display_name(filename: &str, stored_path: &str) -> String {
    if !filename.trim().is_empty() {
        return filename.to_string();
    }
    if !stored_path.is_empty() {
        if let Some(name) = StdPath::new(stored_path).file_name() {
            let s = name.to_string_lossy().to_string();
            // Strip uuid prefix: "abc123_report.pdf" -> "report.pdf"
            if let Some(idx) = s.find('_') {
                let rest = &s[idx + 1..];
                if !rest.is_empty() {
                    return rest.to_string();
                }
            }
            return s;
        }
    }
    "Untitled".to_string()
}

fn resolve_file_type(filename: &str, file_type: &str) -> String {
    if !file_type.is_empty() {
        return file_type.to_string();
    }
    file_type_from_name(filename)
}

async fn upload_document(
    State(state): State<EmbeddingApiState>,
    mut multipart: Multipart,
) -> Json<StatusResponse> {
    while let Ok(Some(field)) = multipart.next_field().await {
        let file_name = if let Some(name) = field.file_name() {
            name.to_string()
        } else {
            continue;
        };

        if let Ok(data) = field.bytes().await {
            let doc_id = state
                .manager
                .start_upload_async(file_name, data.to_vec());

            return Json(StatusResponse {
                status: "processing".to_string(),
                id: Some(doc_id),
                error: None,
            });
        }
    }

    Json(StatusResponse {
        status: "error".to_string(),
        id: None,
        error: Some("No file uploaded".to_string()),
    })
}

async fn register_file(
    State(state): State<EmbeddingApiState>,
    mut multipart: Multipart,
) -> Json<StatusResponse> {
    while let Ok(Some(field)) = multipart.next_field().await {
        let file_name = if let Some(name) = field.file_name() {
            name.to_string()
        } else {
            continue;
        };

        if let Ok(data) = field.bytes().await {
            match state.manager.register_file_only(&file_name, &data) {
                Ok(doc_id) => {
                    return Json(StatusResponse {
                        status: "ready".to_string(),
                        id: Some(doc_id),
                        error: None,
                    });
                }
                Err(e) => {
                    return Json(StatusResponse {
                        status: "error".to_string(),
                        id: None,
                        error: Some(e.to_string()),
                    });
                }
            }
        }
    }

    Json(StatusResponse {
        status: "error".to_string(),
        id: None,
        error: Some("No file uploaded".to_string()),
    })
}

async fn get_documents(State(state): State<EmbeddingApiState>) -> Json<Vec<DocumentListItem>> {
    match state.manager.get_embedding_manager().get_documents() {
        Ok(docs) => {
            let items: Vec<DocumentListItem> = docs
                .into_iter()
                .map(|d| {
                    let status = state.manager.get_processing_status(&d.id);
                    let status_str = match status {
                        ProcessingStatus::Ready => "Ready",
                        ProcessingStatus::Processing => "Processing",
                        ProcessingStatus::Error(_) => "Error",
                    };
                    let name = resolve_display_name(&d.metadata.filename, &d.metadata.stored_path);
                    let file_type = resolve_file_type(&name, &d.metadata.file_type);
                    DocumentListItem {
                        id: d.id.clone(),
                        name,
                        status: status_str.to_string(),
                        size: format_file_size(d.metadata.file_size),
                        date: d.metadata.created_at.clone(),
                        file_type,
                    }
                })
                .collect();
            Json(items)
        }
        Err(e) => {
            tracing::error!("Failed to get documents: {}", e);
            Json(vec![])
        }
    }
}

async fn get_status(
    State(state): State<EmbeddingApiState>,
    Path(id): Path<String>,
) -> Json<StatusResponse> {
    let (status, error) = status_to_string(state.manager.get_processing_status(&id));
    Json(StatusResponse {
        status,
        id: Some(id),
        error,
    })
}

async fn get_content(
    State(state): State<EmbeddingApiState>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    let status = state.manager.get_processing_status(&id);
    if status != ProcessingStatus::Ready {
        let (status_str, error) = status_to_string(status);
        return Json(serde_json::json!({
            "success": false,
            "status": status_str,
            "error": error,
        }));
    }

    match state.manager.get_document_text(&id) {
        Ok(text) => {
            let filename = state
                .manager
                .get_embedding_manager()
                .get_store()
                .get_document_filename(&id)
                .ok()
                .flatten();
            Json(serde_json::json!({
                "success": true,
                "id": id,
                "filename": filename,
                "text": text,
                "char_count": text.chars().count(),
            }))
        }
        Err(e) => Json(serde_json::json!({
            "success": false,
            "error": e.to_string(),
        })),
    }
}

async fn download_document(
    State(state): State<EmbeddingApiState>,
    Path(id): Path<String>,
) -> Response {
    let stored_path = match state
        .manager
        .get_embedding_manager()
        .get_store()
        .get_stored_path(&id)
    {
        Ok(Some(p)) if !p.is_empty() => p,
        _ => {
            return (StatusCode::NOT_FOUND, "File not found on disk").into_response();
        }
    };

    let path = StdPath::new(&stored_path);
    if !path.exists() {
        return (StatusCode::NOT_FOUND, "File not found").into_response();
    }

    let filename = state
        .manager
        .get_embedding_manager()
        .get_store()
        .get_document_filename(&id)
        .ok()
        .flatten()
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| resolve_display_name("", &stored_path));

    match tokio::fs::read(&stored_path).await {
        Ok(bytes) => {
            let disposition = format!("attachment; filename=\"{}\"", filename);
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "application/octet-stream")
                .header(header::CONTENT_DISPOSITION, disposition)
                .body(Body::from(bytes))
                .unwrap_or_else(|_| {
                    (StatusCode::INTERNAL_SERVER_ERROR, "Failed to build response").into_response()
                })
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to read file: {}", e),
        )
            .into_response(),
    }
}

async fn delete_document(
    State(state): State<EmbeddingApiState>,
    Path(id): Path<String>,
) -> Json<StatusResponse> {
    match state.manager.delete_document(&id) {
        Ok(_) => {
            state.manager.tracker().remove(&id);
            Json(StatusResponse {
                status: "deleted".to_string(),
                id: Some(id),
                error: None,
            })
        }
        Err(e) => {
            tracing::error!("Failed to delete document {}: {}", id, e);
            Json(StatusResponse {
                status: "error".to_string(),
                id: None,
                error: Some(e.to_string()),
            })
        }
    }
}

// --- Retrieval Routing & Handlers (Consolidated) ---

use crate::metadata_filter::MetadataFilter;
use crate::retrieval_manager::RetrievalManager;
use crate::similarity_search::ScoredResult;
use serde::Deserialize;

#[derive(Clone)]
pub struct RetrievalState {
    pub manager: Arc<RetrievalManager>,
}

pub fn create_retrieval_router(manager: Arc<RetrievalManager>) -> Router {
    let state = RetrievalState { manager };

    Router::new()
        .route("/search", post(search_handler))
        .route("/preview", post(search_handler))
        .route("/stats", get(stats_handler))
        .route("/cache", delete(clear_cache_handler))
        .with_state(state)
}

#[derive(Deserialize)]
pub struct SearchRequest {
    pub query: String,
    pub top_k: Option<usize>,
    pub filter: Option<MetadataFilter>,
}

#[derive(Serialize)]
pub struct SearchResponse {
    pub results: Vec<ScoredResult>,
}

async fn search_handler(
    State(state): State<RetrievalState>,
    Json(payload): Json<SearchRequest>,
) -> Json<SearchResponse> {
    let top_k = payload.top_k.unwrap_or(5);
    
    match state.manager.retrieve(&payload.query, top_k, payload.filter) {
        Ok(results) => Json(SearchResponse { results }),
        Err(e) => {
            tracing::error!("Retrieval error: {}", e);
            Json(SearchResponse { results: vec![] })
        }
    }
}

async fn stats_handler(State(_state): State<RetrievalState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "online",
        "description": "Retrieval Engine is active"
    }))
}

async fn clear_cache_handler(State(state): State<RetrievalState>) -> Json<serde_json::Value> {
    state.manager.clear_cache();
    Json(serde_json::json!({
        "status": "cleared"
    }))
}
