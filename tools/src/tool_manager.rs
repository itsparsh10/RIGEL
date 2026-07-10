use serde_json::Value;
use std::sync::Arc;
use anyhow::Result;

use crate::plugin_interface::Tool;
use crate::tool_executor::ToolExecutor;
use crate::tool_registry::ToolRegistry;
use crate::tool_response::ToolResponse;
use crate::tool_router::ToolRouter;

use crate::plugins::{MemoryTool, RetrievalTool, VisionTool};

pub struct ToolManager {
    pub registry: Arc<ToolRegistry>,
}

impl ToolManager {
    pub async fn new() -> Self {
        let registry = Arc::new(ToolRegistry::new());

        // Register default internal plugins
        registry.register(Arc::new(VisionTool)).await;
        registry.register(Arc::new(MemoryTool)).await;
        registry.register(Arc::new(RetrievalTool)).await;

        Self { registry }
    }

    pub async fn register_custom_tool(&self, tool: Arc<dyn Tool>) {
        self.registry.register(tool).await;
    }

    pub async fn process_query(&self, query: &str, args: Value) -> Result<ToolResponse> {
        // 1. Determine tool (Heuristic Router)
        let selected_tool = match ToolRouter::determine_tool(query, &self.registry).await {
            Some(t) => t,
            None => return Ok(ToolResponse::error("No suitable tool found for the request.")),
        };

        // 2. Execute tool
        let response = ToolExecutor::execute(selected_tool, args).await;

        Ok(response)
    }

    pub async fn get_available_tools(&self) -> Vec<String> {
        self.registry.list_tools().await
    }
}
