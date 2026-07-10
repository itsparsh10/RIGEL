use anyhow::Result;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::any::Any;

use crate::plugin_interface::Tool;
use crate::tool_response::ToolResponse;

pub struct RetrievalTool;

#[async_trait]
impl Tool for RetrievalTool {
    fn name(&self) -> &str {
        "retrieval_tool"
    }

    fn description(&self) -> &str {
        "Search through indexed documents, PDFs, and notes using Vector Search."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string" }
            },
            "required": ["query"]
        })
    }

    async fn execute(&self, args: Value) -> Result<ToolResponse> {
        let query = args.get("query").and_then(|v| v.as_str()).unwrap_or("unknown");
        Ok(ToolResponse::success(json!({
            "documents": [
                format!("Mock retrieved chunk for query: {}", query)
            ]
        })))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
