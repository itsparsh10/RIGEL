use anyhow::Result;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::any::Any;

use crate::plugin_interface::Tool;
use crate::tool_response::ToolResponse;

pub struct VisionTool;

#[async_trait]
impl Tool for VisionTool {
    fn name(&self) -> &str {
        "vision_tool"
    }

    fn description(&self) -> &str {
        "Analyze an image and return structured context about its contents."
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "image_path": { "type": "string" },
                "query": { "type": "string" }
            },
            "required": ["image_path"]
        })
    }

    async fn execute(&self, args: Value) -> Result<ToolResponse> {
        let image_path = args.get("image_path").and_then(|v| v.as_str()).unwrap_or("unknown");
        Ok(ToolResponse::success(json!({
            "context": format!("Extracted vision context for {}", image_path)
        })))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
