use anyhow::Result;
use std::sync::Arc;
use mark5_storage::memory_db::MemoryDb;
use mark5_storage::chat_db::ChatDb;
use mark5_documents::DocumentEngine;
use crate::retriever;

/// A fully-scored retrieval result with source metadata
#[derive(Debug, Clone)]
pub struct HybridResult {
    pub content: String,
    pub source: &'static str,       // "fact", "summary", "chat_history"
    pub score: f32,
    pub recency_boost: f32,
    pub final_score: f32,
}

/// Number of keyword results to pull from chat history
const KEYWORD_RESULTS: usize = 5;

/// How many recent days before a result's recency boost decays to near-zero
const RECENCY_HALF_LIFE_DAYS: f32 = 7.0;

/// Perform hybrid retrieval across multiple sources:
/// 1. Vector search on memory.db (semantic facts + summaries) — low threshold
/// 2. Keyword search on chat.db (raw conversation history) — for recall queries
/// 3. Recency scoring for all results
///
/// The caller (ChatOrchestrator) decides how many items to inject based on model size.
pub fn hybrid_retrieve(
    memory_db: &Arc<MemoryDb>,
    chat_db: &Arc<ChatDb>,
    document_engine: &Arc<DocumentEngine>,
    query: &str,
    search_chat_history: bool,
) -> Result<Vec<HybridResult>> {
    let mut results: Vec<HybridResult> = Vec::new();

    // ── 1. Vector search on memory.db ──────────────────────────────────
    // Use the same threshold as normal retrieval (0.45)
    if let Ok(memories) = retriever::retrieve_top_memories(memory_db, document_engine, query) {
        for mem in memories {
            let recency = recency_boost(std::f32::MAX); // No timestamp info, assume old
            results.push(HybridResult {
                content: mem.content,
                source: mem.source,
                score: mem.score,
                recency_boost: recency,
                final_score: combine_scores(mem.score, recency),
            });
        }
    }

    // ── 2. Keyword search on chat.db ──────────────────────────────────
    // This catches things the embedding model might miss — exact matches, code snippets, etc.
    if search_chat_history {
        if let Ok(hits) = chat_db.search_messages_for_recall(query, KEYWORD_RESULTS) {
            for hit in hits {
                // Normalise keyword score (typically 0–20+) to a 0–1 range for combining
                let keyword_score = (hit.score / 50.0).clamp(0.0, 1.0);
                // Pass threshold only if keyword match was strong
                let recency = recency_boost(hit.updated_at as f32);
                // Combined: keyword_semantic + recency
                let combined = combine_scores(keyword_score * 0.6, recency * 0.4);

                // Only include if meaningful
                if combined > 0.1 {
                    results.push(HybridResult {
                        content: format!("[From '{}'] {}: {}", hit.session_name, hit.role, hit.content),
                        source: "chat_history",
                        score: keyword_score,
                        recency_boost: recency,
                        final_score: combined,
                    });
                }
            }
        }
    }

    // ── 3. Sort by final_score descending ──────────────────────────────
    results.sort_by(|a, b| b.final_score.partial_cmp(&a.final_score).unwrap_or(std::cmp::Ordering::Equal));

    // Deduplicate similar content strings
    results.dedup_by(|a, b| {
        // Check if one contains the other or they share significant overlap
        let a_short = a.content.chars().take(60).collect::<String>().to_lowercase();
        let b_short = b.content.chars().take(60).collect::<String>().to_lowercase();
        a_short == b_short || a.content.contains(&b.content) || b.content.contains(&a.content)
    });

    Ok(results)
}

/// Compute a recency boost factor (0.0–1.0).
/// `updated_at_secs` is a Unix timestamp in seconds; pass f32::MAX if unknown.
fn recency_boost(updated_at_secs: f32) -> f32 {
    if updated_at_secs >= 1.0e15 {
        // No timestamp — neutral boost
        return 0.5;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as f32;
    let age_secs = (now - updated_at_secs).max(0.0);
    let age_days = age_secs / 86400.0;
    // Exponential decay: boost = 0.5 * e^(-age_days / half_life)
    // At t=0: 0.5, at t=7 days: ~0.18, at t=30 days: ~0.01
    0.5 * (-age_days / RECENCY_HALF_LIFE_DAYS).exp()
}

/// Combine a semantic/keyword score (0–1) with a recency score (0–0.5).
fn combine_scores(semantic: f32, recency: f32) -> f32 {
    semantic * 0.7 + recency * 0.3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recency_boost_fresh() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as f32;
        let boost = recency_boost(now);
        assert!(boost > 0.4, "Fresh results should have high recency boost");
    }

    #[test]
    fn test_recency_boost_old() {
        let old = 1000000000.0; // ~2001
        let boost = recency_boost(old);
        assert!(boost < 0.05, "Very old results should have near-zero boost");
    }

    #[test]
    fn test_combine_scores() {
        let c = combine_scores(0.8, 0.5);
        assert!((c - 0.71).abs() < 0.01, "Combined score should be 0.7*0.8 + 0.3*0.5 = 0.71");
    }
}
