use std::sync::Arc;
use serde_json::Value;

use crate::plugin_interface::Tool;
use crate::tool_response::ToolResponse;
use crate::tool_validator::ToolValidator;

pub struct ToolExecutor;

impl ToolExecutor {
    pub async fn execute(tool: Arc<dyn Tool>, args: Value) -> ToolResponse {
        tracing::info!("Executing tool: {}", tool.name());

        // 1. Validate arguments against the tool's schema
        if let Err(e) = ToolValidator::validate(&tool.parameters(), &args) {
            tracing::warn!("Tool validation failed for {}: {}", tool.name(), e);
            return ToolResponse::error(format!("Validation Error: {}", e));
        }

        // 2. Execute
        match tool.execute(args).await {
            Ok(res) => res,
            Err(e) => {
                tracing::error!("Tool execution failed for {}: {}", tool.name(), e);
                ToolResponse::error(format!("Execution Error: {}", e))
            }
        }
    }
}
