
use anyhow::Result;
use mark5_documents::embedding_model::LocalEmbeddingModel;
use std::sync::Arc;

pub fn generate_embedding(model: &Arc<LocalEmbeddingModel>, text: &str) -> Result<Vec<f32>> {
    model.embed_single(text.to_string())
}
