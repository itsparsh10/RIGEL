use std::sync::Arc;
use crate::plugin_interface::Tool;
use crate::tool_registry::ToolRegistry;

pub struct ToolRouter;

impl ToolRouter {
    /// Heuristic matching for the test suite. 
    /// In a real system, the LLM generates a JSON tool call block with the exact function name.
    /// Since we are testing the Engine without a live LLM, we simulate intent detection.
    pub async fn determine_tool(query: &str, registry: &Arc<ToolRegistry>) -> Option<Arc<dyn Tool>> {
        let query_lower = query.to_lowercase();
        
        let target_name = if query_lower.contains("image") {
            "vision_tool"
        } else if query_lower.contains("remember") || query_lower.contains("preference") {
            "memory_tool"
        } else if query_lower.contains("search") || query_lower.contains("pdf") || query_lower.contains("notes") {
            "retrieval_tool"
        } else if query_lower.contains("weather") {
            "weather_tool"
        } else {
            return None;
        };

        registry.get(target_name).await
    }
}
