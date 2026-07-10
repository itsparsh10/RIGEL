use std::sync::Arc;

use mark5_documents::metadata_filter::MetadataFilter;
use mark5_documents::DocumentEngine;

const MAX_DOC_CHARS: usize = 14_000;
const MAX_IMAGE_CONTEXT_CHARS: usize = 6_000;

#[derive(Debug, Clone)]
enum ActiveScope {
    Document {
        doc_id: String,
        filename: Option<String>,
    },
    Image {
        context: String,
    },
    None,
}

/// Extract plain text from a message content value that may be:
/// - A plain string (most common)
/// - A JSON-serialized object with `content` and/or `llmContext` fields (stored structured format)
/// - A JSON array of multi-modal parts like `[{ type: "text", text: "..." }, { type: "image_url", ... }]`
pub fn expand_message_content(content: &str) -> String {
    // First, try to parse as JSON Value
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(content) {
        return expand_value_content(&v);
    }
    // Fallback: treat as plain string
    content.to_string()
}

/// Recursively extract plain text from any serde_json::Value type.
pub fn expand_value_content(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => {
            // String might itself be serialized JSON — recurse
            if let Ok(inner) = serde_json::from_str::<serde_json::Value>(s) {
                return expand_value_content(&inner);
            }
            s.clone()
        }
        serde_json::Value::Object(obj) => {
            let mut parts = Vec::new();
            // Extract text content field
            if let Some(text) = obj.get("content").and_then(|v| v.as_str()) {
                if !text.is_empty() {
                    parts.push(text.to_string());
                }
            }
            // Extract LLM context field
            if let Some(ctx) = obj.get("llmContext") {
                let ctx_str = match ctx {
                    serde_json::Value::String(s) => s.clone(),
                    _ => ctx.to_string(),
                };
                if !ctx_str.is_empty() {
                    parts.push(ctx_str);
                }
            }
            if !parts.is_empty() {
                return parts.join("\n\n");
            }
            // Fallback: serialize the whole object
            serde_json::to_string(obj).unwrap_or_default()
        }
        serde_json::Value::Array(arr) => {
            // Multi-modal content (e.g. [{ type: "text", text: "..." }, { type: "image_url", ... }])
            // Extract only the text parts, skip image_url parts
            let texts: Vec<String> = arr.iter()
                .filter_map(|item| {
                    let ty = item.get("type").and_then(|t| t.as_str())?;
                    if ty == "text" {
                        item.get("text").and_then(|v| v.as_str().map(String::from))
                    } else {
                        None  // Skip image_url and other non-text parts
                    }
                })
                .filter(|t| !t.is_empty())
                .collect();
            if !texts.is_empty() {
                texts.join("\n\n")
            } else {
                // No text parts found — return serialized array
                serde_json::to_string(arr).unwrap_or_default()
            }
        }
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn extract_doc_id(content: &str) -> Option<String> {
    if let Some(rest) = content.find("doc_id=") {
        let rest = &content[rest + 7..];
        let end = rest
            .find(|c: char| c.is_whitespace() || c == ']' || c == '"')
            .unwrap_or(rest.len());
        let id = &rest[..end];
        if id.len() >= 8 {
            return Some(id.to_string());
        }
    }
    None
}
fn extract_filename(content: &str) -> Option<String> {
    if let Some(start) = content.find("filename=\"") {
        let rest = &content[start + 10..];
        if let Some(end) = rest.find('"') {
            return Some(rest[..end].to_string());
        }
    }
    None
}

fn extract_image_block(content: &str) -> String {
    if let Some(start) = content.find("[IMAGE CONTEXT") {
        let end = content[start..]
            .find("[/IMAGE CONTEXT]")
            .map(|i| start + i + 17)
            .unwrap_or(content.len());
        return content[start..end].to_string();
    }
    String::new()
}

/// Resolve which single attachment is active for this request.
/// Walks user messages newest-first — most recent attachment wins.
fn resolve_active_scope(messages: &[(String, String)]) -> ActiveScope {
    for (role, content) in messages.iter().rev() {
        if role != "user" {
            continue;
        }

        if content.contains("[IMAGE CONTEXT") {
            let block = extract_image_block(content);
            if !block.is_empty() {
                return ActiveScope::Image { context: block };
            }
        }

        if let Some(doc_id) = extract_doc_id(content) {
            return ActiveScope::Document {
                doc_id,
                filename: extract_filename(content),
            };
        }
    }
    ActiveScope::None
}

pub fn build_attachment_context(
    messages: &[(String, String)],
    document_engine: &Arc<DocumentEngine>,
    last_user_query: &str,
) -> String {
    let scope = resolve_active_scope(messages);
    let mut parts = Vec::new();

    match scope {
        ActiveScope::Document { doc_id, filename } => {
            if let Ok(text) = document_engine.document_manager.get_document_text(&doc_id) {
                if !text.trim().is_empty() {
                    let fname = filename
                        .or_else(|| {
                            document_engine
                                .get_store()
                                .get_document_filename(&doc_id)
                                .ok()
                                .flatten()
                        })
                        .unwrap_or_else(|| "document".to_string());

                    parts.push(format!(
                        "[DOCUMENT: {}]\n{}\n[/DOCUMENT]",
                        fname,
                        truncate(&text, MAX_DOC_CHARS)
                    ));
                }
            }

            if !last_user_query.trim().is_empty() {
                let filter = MetadataFilter {
                    project_id: None,
                    document_id: Some(doc_id),
                    filename: None,
                    file_type: None,
                };
                if let Ok(results) =
                    document_engine.retrieval_manager.retrieve(last_user_query.trim(), 5, Some(filter))
                {
                    for res in results {
                        if res.similarity_score > 0.20 {
                            parts.push(format!(
                                "[RELEVANT EXCERPT]:\n{}\n[/EXCERPT]",
                                res.text
                            ));
                        }
                    }
                }
            }
        }
        ActiveScope::Image { context } => {
            parts.push(truncate(&context, MAX_IMAGE_CONTEXT_CHARS));
        }
        ActiveScope::None => {
            // No attachment in scope — do not run global RAG (prevents old PDF leakage)
        }
    }

    parts.join("\n\n")
}

pub fn extract_active_doc_id(messages: &[(String, String)]) -> Option<String> {
    match resolve_active_scope(messages) {
        ActiveScope::Document { doc_id, .. } => Some(doc_id),
        _ => None,
    }
}

pub fn last_message_has_fresh_attachment(content: &str) -> bool {
    content.contains("[DOCUMENT CONTEXT:")
        || content.contains("[IMAGE CONTEXT")
        || content.contains("[Attached Document:")
        || content.starts_with("[{")
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_recent_doc_wins() {
        let msgs = vec![
            ("user".into(), "[DOCUMENT CONTEXT: doc_id=old-doc-id filename=\"a.pdf\"]\nold".into()),
            ("assistant".into(), "answer about old".into()),
            ("user".into(), "follow up question".into()),
        ];
        let scope = resolve_active_scope(&msgs);
        match scope {
            ActiveScope::Document { doc_id, .. } => assert_eq!(doc_id, "old-doc-id"),
            _ => panic!("expected document scope, got {:?}", scope),
        }
    }
}
