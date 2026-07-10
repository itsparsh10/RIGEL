use anyhow::Result;
use crate::embedding_model::LocalEmbeddingModel;
use std::sync::Arc;

pub struct QueryEmbedder {
    model: Arc<LocalEmbeddingModel>,
}

impl QueryEmbedder {
    pub fn new(model: Arc<LocalEmbeddingModel>) -> Self {
        Self { model }
    }

    pub fn embed_query(&self, query: &str) -> Result<Vec<f32>> {
        self.model.embed_single(query.to_string())
    }
}
