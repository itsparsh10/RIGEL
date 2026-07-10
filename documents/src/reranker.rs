use anyhow::Result;
use crate::similarity_search::ScoredResult;

pub struct Reranker {
    // In the future, this could hold an cross-encoder model for semantic reranking.
    // For now, it will simply return the top N results based on their cosine similarity.
}

impl Reranker {
    pub fn new() -> Self {
        Self {}
    }

    pub fn rank(&self, mut results: Vec<ScoredResult>, top_n: usize) -> Result<Vec<ScoredResult>> {
        // Just as a safety, we ensure they are sorted, though SimilaritySearch should have already sorted them.
        results.sort_by(|a, b| b.similarity_score.partial_cmp(&a.similarity_score).unwrap_or(std::cmp::Ordering::Equal));
        
        results.truncate(top_n);
        
        Ok(results)
    }
}
