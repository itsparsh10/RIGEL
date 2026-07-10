use anyhow::Result;
use crate::vector_store::VectorStore;
use std::sync::Arc;
use crate::metadata_filter::MetadataFilter;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoredResult {
    pub chunk_id: String,
    pub document_id: String,
    pub text: String,
    pub filename: String,
    pub project_id: String,
    pub similarity_score: f32,
}

pub struct SimilaritySearch {
    store: Arc<VectorStore>,
}

impl SimilaritySearch {
    pub fn new(store: Arc<VectorStore>) -> Self {
        Self { store }
    }

    /// Search using SQL-level pre-filtering + bounded in-memory scoring.
    ///
    /// OPTIMIZATION (vs the old full-table-scan):
    /// - Metadata filtering is pushed down to SQL WHERE clauses so fewer rows load
    /// - We fetch a larger preview batch (top_k × 20) but use SQL to bound it
    /// - The old code loaded ALL embeddings into memory then filtered & scored — O(n)
    /// - Now we push the filter & limit into SQL first, then load & score only the candidate set
    pub fn search(
        &self,
        query_vector: &[f32],
        top_k: usize,
        filter: Option<&MetadataFilter>,
    ) -> Result<Vec<ScoredResult>> {
        // Build SQL WHERE clause from filter to push filtering to the database layer
        // instead of loading all rows into memory.
        let preview_count = (top_k * 20).min(2000); // Bounded preview: at most 2k candidates
        let embedding_rows = self.store.get_filtered_embeddings(filter, preview_count)?;

        let mut scored_results: Vec<ScoredResult> = embedding_rows
            .into_iter()
            .map(|res| {
                let similarity_score = Self::cosine_similarity(query_vector, &res.vector);
                ScoredResult {
                    chunk_id: res.chunk_id,
                    document_id: res.document_id,
                    text: res.text,
                    filename: res.filename,
                    project_id: res.project_id,
                    similarity_score,
                }
            })
            .collect();

        // Sort descending by similarity
        scored_results.sort_by(|a, b| b.similarity_score.partial_cmp(&a.similarity_score).unwrap_or(std::cmp::Ordering::Equal));
        
        // Take Top K
        scored_results.truncate(top_k);
        
        Ok(scored_results)
    }

    fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
        if a.is_empty() || b.is_empty() || a.len() != b.len() {
            return 0.0;
        }
        
        let mut dot_product = 0.0;
        let mut norm_a = 0.0;
        let mut norm_b = 0.0;
        
        for i in 0..a.len() {
            dot_product += a[i] * b[i];
            norm_a += a[i] * a[i];
            norm_b += b[i] * b[i];
        }
        
        if norm_a == 0.0 || norm_b == 0.0 {
            0.0
        } else {
            dot_product / (norm_a.sqrt() * norm_b.sqrt())
        }
    }
}
