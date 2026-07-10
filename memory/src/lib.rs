pub mod fact_extractor;
pub mod embedding;
pub mod vector_store;
pub mod retriever;
pub mod hybrid_retriever;
pub mod ranker;
pub mod session_summary;

use anyhow::Result;
use std::path::PathBuf;
use std::sync::Arc;
use mark5_storage::memory_db::{Memory, MemoryDb, SessionSummary};
use mark5_storage::chat_db::ChatDb;
use mark5_documents::DocumentEngine;

/// Threshold for considering two memories semantically identical (cosine similarity).
/// > 0.92: Update existing (information is identical, just refresh timestamp)
/// 0.80-0.92: Merge (related information, combine both)
/// < 0.80: Insert as new
const DEDUP_UPDATE_THRESHOLD: f32 = 0.92;
const DEDUP_MERGE_THRESHOLD: f32 = 0.80;

pub struct MemoryEngine {
    pub db: Arc<MemoryDb>,
    pub document_engine: Arc<DocumentEngine>,
}

impl MemoryEngine {
    pub fn new(
        data_dir: PathBuf,
        document_engine: Arc<DocumentEngine>,
    ) -> Result<Self> {
        let db = MemoryDb::new(data_dir)?;
        Ok(Self {
            db: Arc::new(db),
            document_engine,
        })
    }

    /// Retrieve memories relevant to a query using semantic search
    pub fn retrieve_memories(&self, query: &str) -> Result<Vec<String>> {
        retriever::retrieve_top_memory_strings(&self.db, &self.document_engine, query)
    }

    /// Retrieve memories with source type annotations (for hybrid/rich formatting)
    pub fn retrieve_memories_with_metadata(&self, query: &str) -> Result<Vec<retriever::RetrievedMemory>> {
        retriever::retrieve_top_memories(&self.db, &self.document_engine, query)
    }

    /// Perform hybrid retrieval across memory.db + chat.db
    pub fn hybrid_retrieve(
        &self,
        chat_db: &Arc<ChatDb>,
        query: &str,
        search_chat_history: bool,
    ) -> Result<Vec<hybrid_retriever::HybridResult>> {
        hybrid_retriever::hybrid_retrieve(&self.db, chat_db, &self.document_engine, query, search_chat_history)
    }

    /// Estimate importance of a memory fact (0.0–1.0) based on content signals.
    /// Higher importance = more likely to be retained in context budget.
    pub fn compute_importance(content: &str) -> f32 {
        let lower = content.to_lowercase();
        
        // Identity facts (name, age, etc.) — highest importance
        if lower.contains("name") || lower.contains("user is") || lower.contains("user's")
            || lower.contains("i am ") || lower.contains("i'm ") {
            return 1.0;
        }
        
        // Project/work facts — high importance
        if lower.contains("project") || lower.contains("startup") || lower.contains("company")
            || lower.contains("building") || lower.contains("working on") || lower.contains("job")
            || lower.contains("work as") || lower.contains("study") {
            return 0.9;
        }
        
        // Pet/family facts — high importance
        if lower.contains("dog") || lower.contains("cat") || lower.contains("pet")
            || lower.contains("wife") || lower.contains("husband") || lower.contains("son")
            || lower.contains("daughter") || lower.contains("parent") || lower.contains("family") {
            return 0.85;
        }
        
        // Preferences/likes — medium-high importance
        if lower.contains("like") || lower.contains("love") || lower.contains("enjoy")
            || lower.contains("prefer") || lower.contains("favourite") || lower.contains("favorite")
            || lower.contains("interested") {
            return 0.75;
        }
        
        // Location — medium importance
        if lower.contains("live in") || lower.contains("from ") || lower.contains("based in")
            || lower.contains("city") || lower.contains("country") {
            return 0.7;
        }
        
        // Casual statements — lower importance
        if lower.contains("ate") || lower.contains("watched") || lower.contains("played") {
            return 0.3;
        }
        
        // Default moderate importance
        0.5
    }

    /// Add a new fact memory with auto-generated embedding AND three-level dedup strategy:
    /// - Similarity > 0.92: Update existing (same info, refresh timestamp)
    /// - Similarity 0.80–0.92: Merge (related info, combine both contents)
    /// - Similarity < 0.80: Insert as new
    pub fn add_memory(&self, content: String) -> Result<String> {
        let embedding = embedding::generate_embedding(&self.document_engine.get_model(), &content)?;
        let importance = Self::compute_importance(&content);

        // ── Dedup check ─────────────────────────────────────────────────
        let existing = self.db.get_all_memories()?;
        for mem in &existing {
            if let Some(ref emb) = mem.embedding {
                let similarity = vector_store::cosine_similarity(&embedding, emb);
                
                if similarity > DEDUP_UPDATE_THRESHOLD {
                    // Near-identical — update existing to refresh timestamp
                    tracing::info!(
                        "Memory update: updating existing '{}' (sim={:.3})",
                        mem.content.chars().take(60).collect::<String>(),
                        similarity,
                    );
                    self.db.update_memory(&mem.id, content, Some(embedding))?;
                    return Ok(mem.id.clone());
                }
                
                if similarity >= DEDUP_MERGE_THRESHOLD {
                    // Related — merge contents to avoid information loss
                    let merged = format!("{}; {}", mem.content, content);
                    tracing::info!(
                        "Memory merge: combining '{}' + '{}' (sim={:.3})",
                        mem.content.chars().take(60).collect::<String>(),
                        content.chars().take(60).collect::<String>(),
                        similarity,
                    );
                    let merged_embedding = embedding::generate_embedding(
                        &self.document_engine.get_model(),
                        &merged,
                    )?;
                    self.db.update_memory(&mem.id, merged, Some(merged_embedding))?;
                    return Ok(mem.id.clone());
                }
            }
        }

        // ── No duplicate — insert fresh with importance ────────────────
        self.db.add_memory_with_importance(content, Some(embedding), importance, "pattern")
    }

    /// Add a session summary with auto-generated embedding
    pub fn add_session_summary(&self, session_id: String, summary: String) -> Result<String> {
        let embedding = embedding::generate_embedding(&self.document_engine.get_model(), &summary)?;
        self.db.add_session_summary(session_id, summary, Some(embedding))
    }

    /// Delete a single memory by ID
    pub fn delete_memory(&self, id: &str) -> Result<()> {
        self.db.delete_memory(id)
    }

    /// Delete a single session summary by ID
    pub fn delete_summary(&self, id: &str) -> Result<()> {
        self.db.delete_summary(id)
    }

    /// Clear all memories and summaries
    pub fn clear_all_memories(&self) -> Result<()> {
        self.db.delete_all_memories()
    }

    /// Get all memories (most recent first)
    pub fn get_all_memories(&self) -> Result<Vec<Memory>> {
        self.db.get_all_memories()
    }

    /// Get all session summaries (most recent first)
    pub fn get_all_summaries(&self) -> Result<Vec<SessionSummary>> {
        self.db.get_all_summaries()
    }

    /// Get memory count
    pub fn get_memory_count(&self) -> Result<usize> {
        self.db.get_memory_count()
    }

    /// Get summary count
    pub fn get_summary_count(&self) -> Result<usize> {
        self.db.get_summary_count()
    }
}
