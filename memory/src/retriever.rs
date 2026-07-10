use anyhow::Result;
use std::sync::Arc;
use mark5_storage::memory_db::MemoryDb;
use mark5_documents::DocumentEngine;
use crate::vector_store;
use crate::embedding;

/// Cosine similarity threshold for fastembed models.
/// 0.82 was far too aggressive — small models typically score 0.55–0.75
/// even for semantically identical sentences.
pub const SIMILARITY_THRESHOLD: f32 = 0.45;

/// Maximum number of semantic memory items to retrieve from vector search.
pub const MAX_MEMORIES: usize = 8;

/// A single retrieval result with a type tag for downstream formatting.
#[derive(Debug, Clone)]
pub struct RetrievedMemory {
    pub content: String,
    pub source: &'static str,   // "fact", "summary"
    pub score: f32,
}

/// Retrieve memories using a dynamic threshold (from SearchPlan) instead of the fixed constant.
/// Falls back to SIMILARITY_THRESHOLD if threshold is 0.0 or negative.
pub fn retrieve_top_memories_with_threshold(
    db: &Arc<MemoryDb>,
    document_engine: &Arc<DocumentEngine>,
    query: &str,
    threshold: f32,
) -> Result<Vec<RetrievedMemory>> {
    let effective_threshold = if threshold > 0.0 { threshold } else { SIMILARITY_THRESHOLD };
    let model = document_engine.get_model();
    let query_embedding = embedding::generate_embedding(&model, query)?;

    let memories = db.get_all_memories()?;
    let summaries = db.get_all_summaries()?;

    let scored = vector_store::search_memories(
        &memories,
        &summaries,
        &query_embedding,
        effective_threshold,
    );

    // Separate into facts and summaries, then interleave for a balanced result set
    let mut fact_items: Vec<RetrievedMemory> = Vec::new();
    let mut summary_items: Vec<RetrievedMemory> = Vec::new();

    for item in &scored {
        let is_from_fact = memories.iter().any(|m| m.content == item.content);
        if is_from_fact {
            fact_items.push(RetrievedMemory {
                content: item.content.clone(),
                source: "fact",
                score: item.score,
            });
        } else {
            summary_items.push(RetrievedMemory {
                content: item.content.clone(),
                source: "summary",
                score: item.score,
            });
        }
    }

    // Stratify: take 2-3 facts and 1-2 summaries, then fill remaining slots
    let mut result: Vec<RetrievedMemory> = Vec::with_capacity(MAX_MEMORIES);
    let facts_to_take = fact_items.len().min(3);
    result.extend(fact_items.drain(..facts_to_take));
    let summaries_to_take = summary_items.len().min(2);
    result.extend(summary_items.drain(..summaries_to_take));
    for item in fact_items.iter().chain(summary_items.iter()) {
        if result.len() >= MAX_MEMORIES { break; }
        result.push(item.clone());
    }
    result.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

    Ok(result)
}

/// Retrieve memories using the default SIMILARITY_THRESHOLD constant.
/// Delegates to the dynamic-threshold version to avoid code duplication.
pub fn retrieve_top_memories(
    db: &Arc<MemoryDb>,
    document_engine: &Arc<DocumentEngine>,
    query: &str,
) -> Result<Vec<RetrievedMemory>> {
    // Default threshold — overridable via settings at runtime
    retrieve_top_memories_with_threshold(db, document_engine, query, SIMILARITY_THRESHOLD)
}

/// Retrieve only the top-scoring memory strings (plain Vec<String> for backward compat).
pub fn retrieve_top_memory_strings(
    db: &Arc<MemoryDb>,
    document_engine: &Arc<DocumentEngine>,
    query: &str,
) -> Result<Vec<String>> {
    let results = retrieve_top_memories(db, document_engine, query)?;
    Ok(results.into_iter().map(|r| r.content).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants() {
        assert!(SIMILARITY_THRESHOLD < 0.6, "Threshold must be usable for small embedding models");
        assert!(MAX_MEMORIES >= 5, "Should retrieve enough memories for rich context");
    }

    /// Test that retrieved results never exceed MAX_MEMORIES
    #[test]
    fn test_result_cap() {
        let mut results = Vec::new();
        for i in 0..20 {
            let source = if i % 2 == 0 { "fact" } else { "summary" };
            results.push(RetrievedMemory {
                content: format!("Item {}", i),
                source,
                score: 1.0 - (i as f32 * 0.05),
            });
        }
        // Sort descending by score
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());

        // Simulate the stratification logic from retrieve_top_memories
        let mut facts: Vec<_> = results.iter().filter(|r| r.source == "fact").cloned().collect();
        let mut summaries: Vec<_> = results.iter().filter(|r| r.source == "summary").cloned().collect();

        let mut stratified: Vec<RetrievedMemory> = Vec::with_capacity(MAX_MEMORIES);
        let facts_to_take = facts.len().min(3);
        stratified.extend(facts.drain(..facts_to_take));
        let summaries_to_take = summaries.len().min(2);
        stratified.extend(summaries.drain(..summaries_to_take));
        for item in facts.iter().chain(summaries.iter()) {
            if stratified.len() >= MAX_MEMORIES { break; }
            stratified.push(item.clone());
        }

        assert!(stratified.len() <= MAX_MEMORIES, "Stratified results should not exceed MAX_MEMORIES");
        // Should have at least 1 fact and 1 summary
        assert!(stratified.iter().any(|r| r.source == "fact"), "Should include at least one fact");
        assert!(stratified.iter().any(|r| r.source == "summary"), "Should include at least one summary");
    }

    /// Test that the stratification interleaves facts before summaries before extras
    #[test]
    fn test_stratification_order() {
        // 8 facts + 8 summaries → should yield 3 facts, 2 summaries, 3 more items
        let mut results: Vec<RetrievedMemory> = Vec::new();
        for i in (0..8).rev() {
            results.push(RetrievedMemory {
                content: format!("Fact {}", i),
                source: "fact",
                score: 0.8 - (i as f32 * 0.05),
            });
        }
        for i in (0..8).rev() {
            results.push(RetrievedMemory {
                content: format!("Summary {}", i),
                source: "summary",
                score: 0.75 - (i as f32 * 0.05),
            });
        }
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());

        let mut facts: Vec<_> = results.iter().filter(|r| r.source == "fact").cloned().collect();
        let mut summaries: Vec<_> = results.iter().filter(|r| r.source == "summary").cloned().collect();

        let mut stratified: Vec<RetrievedMemory> = Vec::with_capacity(MAX_MEMORIES);
        let facts_to_take = facts.len().min(3);
        stratified.extend(facts.drain(..facts_to_take));
        let summaries_to_take = summaries.len().min(2);
        stratified.extend(summaries.drain(..summaries_to_take));
        for item in facts.iter().chain(summaries.iter()) {
            if stratified.len() >= MAX_MEMORIES { break; }
            stratified.push(item.clone());
        }

        // First 3 should be facts, next 2 should be summaries
        assert_eq!(stratified[0].source, "fact");
        assert_eq!(stratified[2].source, "fact");
        assert_eq!(stratified[3].source, "summary");
        assert_eq!(stratified[4].source, "summary");
        assert_eq!(stratified.len(), 8);
    }
}
