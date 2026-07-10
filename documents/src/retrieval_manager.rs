use anyhow::Result;
use crate::embedding_model::LocalEmbeddingModel;
use crate::vector_store::VectorStore;
use std::sync::Arc;

use crate::cache::Cache;
use crate::metadata_filter::MetadataFilter;
use crate::query_embedder::QueryEmbedder;
use crate::reranker::Reranker;
use crate::similarity_search::{ScoredResult, SimilaritySearch};

pub struct RetrievalManager {
    query_embedder: QueryEmbedder,
    similarity_search: SimilaritySearch,
    reranker: Reranker,
    cache: Cache,
}

impl RetrievalManager {
    pub fn new(model: Arc<LocalEmbeddingModel>, store: Arc<VectorStore>) -> Self {
        Self {
            query_embedder: QueryEmbedder::new(model),
            similarity_search: SimilaritySearch::new(store),
            reranker: Reranker::new(),
            cache: Cache::new(),
        }
    }

    pub fn retrieve(
        &self,
        query: &str,
        top_k: usize,
        filter: Option<MetadataFilter>,
    ) -> Result<Vec<ScoredResult>> {
        // 1. Check cache (only if no filter is provided, to keep logic simple)
        if filter.is_none() {
            if let Some(cached_results) = self.cache.get(query) {
                tracing::info!("Cache hit for query: {}", query);
                // Even from cache, we might want to respect top_k
                let mut results = cached_results;
                results.truncate(top_k);
                return Ok(results);
            }
        }

        tracing::info!("Cache miss. Generating embedding for query: {}", query);
        // 2. Generate Embedding
        let query_vector = self.query_embedder.embed_query(query)?;

        // 3. Similarity Search (we pull a bit more than top_k to give reranker something to work with)
        let search_top_k = top_k * 2;
        let search_results = self.similarity_search.search(&query_vector, search_top_k, filter.as_ref())?;

        // 4. Rerank
        let final_results = self.reranker.rank(search_results, top_k)?;

        // 5. Cache result (if no filter)
        if filter.is_none() {
            self.cache.set(query, final_results.clone());
        }

        Ok(final_results)
    }

    pub fn clear_cache(&self) {
        self.cache.clear();
    }
}
