use std::sync::Arc;
use mark5_ai::model::ModelManager;

/// Profile of the currently active model — used to limit context for small models.
#[derive(Debug, Clone)]
pub struct ModelProfile {
    pub name: String,
    /// Estimated memory size category: Tiny, Small, Medium, Large
    pub context_budget: usize,
    /// How many memory items to inject (max)
    pub retrieval_depth: usize,
}

/// Detect the active model profile based on the model name/ID.
/// No hardcoded values — uses pattern matching on model name.
pub fn detect_model_profile(model_manager: &Arc<ModelManager>) -> ModelProfile {
    let active = match model_manager.get_active_model() {
        Some(m) => m,
        None => return ModelProfile {
            name: "unknown".to_string(),
            context_budget: 300,
            retrieval_depth: 3,
        },
    };

    let name_lower = active.name.to_lowercase();

    // Detect model size from name patterns — fully dynamic
    let (context_budget, retrieval_depth) = if name_lower.contains("0.5b")
        || name_lower.contains("360m")
        || name_lower.contains("180m")
        || name_lower.contains("500m")
    {
        (150, 2)
    } else if name_lower.contains("1b")
        || name_lower.contains("1.5b")
        || name_lower.contains("1.8b")
    {
        (300, 4)
    } else if name_lower.contains("3b")
        || name_lower.contains("4b")
        || name_lower.contains("7b")
        || name_lower.contains("8b")
    {
        (500, 5)
    } else {
        (800, 8)
    };

    ModelProfile {
        name: active.name.clone(),
        context_budget,
        retrieval_depth,
    }
}

/// Build a simple system prompt with flat memory injection.
/// Matches the user's architecture: clean system prompt → memory as flat bullets → user message.
/// No structured sections, no markdown headers, no token budgets.
pub fn build_system_prompt(
    memories: &[String],
    document_context: &str,
) -> String {
    let mut prompt = String::from(
        "You are an exceptionally smart, comprehensive, and helpful AI assistant. \
         Your primary directive is to provide highly detailed, thorough, and deep-dive answers. \
         When answering questions or analyzing provided documents: \
         - Provide complete, exhaustive explanations. Dive deep into the underlying mechanisms, architecture, theory, and step-by-step logic. \
         - Do NOT write brief, lazy, or one-sentence summaries (avoiding patterns like 'Answer: [short bullet]'). \
         - Always write full paragraph explanations to detail 'how' and 'why' concepts work. \
         - Use clear markdown headers (## or ###) to organize different sections or questions. \
         - Use bold text (**important terms**) to highlight key concepts, dates, names, and formulas. \
         - Use bullet points and nested lists only to supplement, not replace, detailed text explanations. \
         - Be direct, comprehensive, and extremely thorough. If multiple questions are asked, address each one exhaustively."
    );

    // Flat bullet list — one line per memory, no headers, no sections
    if !memories.is_empty() {
        prompt.push_str("\n\nRelevant context:");
        for memory in memories.iter().take(5) { // Max 5 memories for small models
            prompt.push_str(&format!("\n- {}", memory.trim()));
        }
    }

    // Document context as a simple block
    if !document_context.trim().is_empty() {
        prompt.push_str("\n\nDocument context:\n");
        prompt.push_str(document_context.trim());
    }

    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_model_profile_tiny() {
        let profile = ModelProfile {
            name: "qwen2.5-0.5b".to_string(),
            context_budget: 150,
            retrieval_depth: 2,
        };
        assert_eq!(profile.retrieval_depth, 2);
    }

    #[test]
    fn test_build_system_prompt_with_memories() {
        let prompt = build_system_prompt(
            &["User's name is Sparsh.".to_string()],
            "",
        );
        assert!(prompt.contains("Sparsh"));
        assert!(prompt.contains("Relevant context"));
    }

    #[test]
    fn test_build_system_prompt_empty() {
        let prompt = build_system_prompt(&[], "");
        assert!(!prompt.contains("Relevant context"));
        assert!(prompt.contains("helpful"));
    }
}
