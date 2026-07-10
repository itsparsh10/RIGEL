use anyhow::Result;
use async_trait::async_trait;
use serde_json::Value;
use std::any::Any;

use crate::tool_response::ToolResponse;

#[async_trait]
pub trait Tool: Send + Sync {
    /// The unique name of the tool (e.g., "vision_tool")
    fn name(&self) -> &str;
    
    /// A description of what the tool does, used by the LLM to decide whether to call it
    fn description(&self) -> &str;
    
    /// JSON schema defining the arguments this tool expects
    fn parameters(&self) -> Value;
    
    /// Execute the tool with the provided parsed JSON arguments
    async fn execute(&self, args: Value) -> Result<ToolResponse>;

    /// Allow downcasting for testing or advanced specific extraction
    fn as_any(&self) -> &dyn Any;
}
