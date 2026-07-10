use anyhow::Result;
use std::sync::Arc;
use mark5_ai::inference::{InferenceEngine, ChatMessage as InferenceChatMessage};
use mark5_documents::DocumentEngine;
use mark5_memory::MemoryEngine;
use mark5_memory::retriever;
use mark5_memory::fact_extractor;
use mark5_memory::session_summary;
use mark5_ai::model::ModelManager;
use mark5_storage::chat_db::ChatDb;
use crate::prompt_builder;
use crate::attachment_context;
use crate::intent_detector;

/// Default similarity threshold for memory retrieval (configurable via settings).
pub const DEFAULT_SIMILARITY_THRESHOLD: f32 = 0.45;

pub struct ChatOrchestrator {
    pub inference_engine: Arc<InferenceEngine>,
    pub document_engine: Arc<DocumentEngine>,
    pub memory_engine: Arc<MemoryEngine>,
    pub model_manager: Arc<ModelManager>,
    pub chat_db: Arc<ChatDb>,
}

impl ChatOrchestrator {
    pub fn new(
        inference_engine: Arc<InferenceEngine>,
        document_engine: Arc<DocumentEngine>,
        memory_engine: Arc<MemoryEngine>,
        model_manager: Arc<ModelManager>,
        chat_db: Arc<ChatDb>,
    ) -> Self {
        Self {
            inference_engine,
            document_engine,
            memory_engine,
            model_manager,
            chat_db,
        }
    }

    /// Get the current similarity threshold from settings, or use default.
    fn get_threshold(&self) -> f32 {
        self.chat_db.get_setting("similarity_threshold")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(DEFAULT_SIMILARITY_THRESHOLD)
    }

    /// Primary entrypoint — matches the user's architecture exactly:
    ///
    /// USER MESSAGE → Intent Detection → Need Memory?
    ///   NO  → Clean Prompt → Local LLM → Generate Reply
    ///   YES → Embed Query → Semantic Vector Search (facts+summaries)
    ///         + FTS5 Keyword Search (chat history)
    ///         → Threshold Filter → Rank → Top 3 → Build Memory Block
    ///         → Inject Into System Prompt → Local LLM → Generate Response
    ///         → Store Conversation → Background Memory Extractor → Save Facts
    pub fn prepare_context(
        &self,
        session_messages: &[(String, String)],
        user_message: &str,
    ) -> Result<String> {
        // ── STEP 1: Intent Detection ─────────────────────────────────────
        let intent = intent_detector::detect_intent(user_message);

        // ── Determine which path to take ─────────────────────────────────
        let needs_memory = matches!(intent, intent_detector::Intent::MemoryRecall
            | intent_detector::Intent::DocumentQuestion);

        if !needs_memory {
            // ── NO MEMORY PATH: Clean prompt straight to LLM ──────────────
            // Greetings, casual chat, coding, etc. don't need retrieval
            return Ok(prompt_builder::build_system_prompt(&[], ""));
        }

        // ── YES MEMORY/DOCUMENT PATH ─────────────────────────────────────
        let threshold = self.get_threshold();
        let model_profile = prompt_builder::detect_model_profile(&self.model_manager);

        // ── Semantic Vector Search (facts + summaries) ───────────────────
        let memories = retriever::retrieve_top_memories_with_threshold(
            &self.memory_engine.db,
            &self.document_engine,
            user_message,
            threshold,
        ).unwrap_or_default();

        // ── FTS5 Keyword Search (chat history — only for MemoryRecall) ──
        let memory_items: Vec<String> = memories.into_iter().map(|m| m.content).collect();
        let mut all_items = memory_items;

        if matches!(intent, intent_detector::Intent::MemoryRecall) {
            if let Ok(chat_history) = self.chat_db.search_messages_for_recall(user_message, 3) {
                for hit in &chat_history {
                    let formatted = format!("[From '{}'] {}: {}", hit.session_name, hit.role, hit.content);
                    if !all_items.iter().any(|i| i.contains(&formatted) || formatted.contains(i)) {
                        all_items.push(formatted);
                    }
                }
            }
        }

        // ── Take top N based on model profile (no hardcoded cap) ────────
        let top_items: Vec<String> = all_items.into_iter().take(model_profile.retrieval_depth).collect();

        // ── Document Context (for DocumentQuestion or when docs attached) ─
        let doc_context = attachment_context::build_attachment_context(
            session_messages,
            &self.document_engine,
            user_message,
        );

        // ── Inject Into System Prompt → Return ──────────────────────────
        Ok(prompt_builder::build_system_prompt(&top_items, &doc_context))
    }

    /// Trigger asynchronous background memory extraction after response.
    /// Never blocks the response — runs in tokio background task.
    pub fn trigger_background_updates(
        &self,
        session_id: String,
        user_message: String,
        assistant_response: String,
        full_session_history: Vec<(String, String)>,
    ) {
        let inference = self.inference_engine.clone();
        let memory = self.memory_engine.clone();
        let model_mgr = self.model_manager.clone();

        tokio::spawn(async move {
            // --- Step A: Pattern-based Fact Extraction (fast, no LLM) ---
            let pattern_facts = fact_extractor::extract_potential_facts(&user_message, &assistant_response);
            for fact in &pattern_facts {
                tracing::info!("Background extractor: saving fact '{}'", fact);
                if let Err(e) = memory.add_memory(fact.clone()) {
                    tracing::warn!("Failed to save fact '{}': {}", fact, e);
                }
            }

            // --- Step B: LLM-based Fact Extraction (only if model loaded) ---
            let model_loaded = model_mgr.get_active_model().is_some();
            if model_loaded {
                let extraction_prompt = format!(
                    "Extract personal facts from this exchange. Reply with one fact per line, or 'NONE':\n\
                     User: {}\nAssistant: {}\nFacts:", user_message, assistant_response
                );

                let messages = vec![
                    InferenceChatMessage {
                        role: "system".to_string(),
                        content: serde_json::Value::String("Extract facts.".to_string()),
                    },
                    InferenceChatMessage {
                        role: "user".to_string(),
                        content: serde_json::Value::String(extraction_prompt),
                    },
                ];

                if let Ok(response) = inference.chat(messages).await {
                    for line in response.lines() {
                        let fact = line.trim().trim_start_matches('-').trim_start_matches('*').trim();
                        if fact.len() > 5 && fact != "NONE" {
                            if let Err(e) = memory.add_memory(fact.to_string()) {
                                tracing::warn!("Failed to save LLM fact: {}", e);
                            }
                        }
                    }
                }
            }

            // --- Step C: Session Summarization (every 15 messages) ---
            let message_count = full_session_history.len();
            if session_summary::should_generate_summary(message_count) {
                let history: Vec<String> = full_session_history.iter()
                    .take(50)
                    .map(|(r, c)| format!("{}: {}", r, c))
                    .collect();

                if let Ok(summary) = session_summary::generate_session_summary(&history) {
                    let trimmed = summary.trim().to_string();
                    if !trimmed.is_empty() && trimmed != "Empty conversation" {
                        let _ = memory.add_session_summary(session_id.clone(), trimmed);
                    }
                }
            }
        });
    }

    /// Trigger session-end summary when user switches chats.
    pub fn trigger_session_end_summary(
        &self,
        session_id: String,
        full_session_history: Vec<(String, String)>,
    ) {
        let memory = self.memory_engine.clone();

        tokio::spawn(async move {
            let count = full_session_history.len();
            if !session_summary::should_summarize_on_end(count) {
                return;
            }

            // Check existing summaries to avoid duplicates
            if let Ok(existing) = memory.get_all_summaries() {
                if existing.iter().any(|s| s.session_id == session_id) {
                    return;
                }
            }

            let history: Vec<String> = full_session_history.iter()
                .map(|(r, c)| format!("{}: {}", r, c))
                .collect();

            if let Ok(summary) = session_summary::generate_session_summary(&history) {
                let trimmed = summary.trim().to_string();
                if !trimmed.is_empty() && trimmed != "Empty conversation" {
                    let _ = memory.add_session_summary(session_id, trimmed);
                }
            }
        });
    }
}
