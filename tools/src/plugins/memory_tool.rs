use anyhow::Result;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::any::Any;

use crate::plugin_interface::Tool;
use crate::tool_response::ToolResponse;

pub struct MemoryTool;

#[async_trait]
impl Tool for MemoryTool {
    fn name(&self) -> &str {
        "memory_tool"
    }

    fn description(&self) -> &str {
        "Store or retrieve long-term user preferences and conversational memories."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ["store", "retrieve"] },
                "content": { "type": "string" }
            },
            "required": ["action"]
        })
    }

    async fn execute(&self, args: Value) -> Result<ToolResponse> {
        let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("retrieve");
        Ok(ToolResponse::success(json!({
            "result": format!("Memory {} executed successfully.", action)
        })))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
