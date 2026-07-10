use anyhow::{anyhow, Result};
use fastembed::{TextEmbedding, InitOptions, EmbeddingModel};
use std::sync::Mutex;

pub struct LocalEmbeddingModel {
    model: Mutex<TextEmbedding>,
}

impl LocalEmbeddingModel {
    pub fn new() -> Result<Self> {
        let options = InitOptions::new(EmbeddingModel::BGEBaseENV15)
            .with_show_download_progress(true);
            
        let model = TextEmbedding::try_new(options)
            .map_err(|e| anyhow!("Failed to initialize FastEmbed model: {}", e))?;

        Ok(Self { model: Mutex::new(model) })
    }

    pub fn embed_batch(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>> {
        let mut model = self.model.lock().unwrap();
        let embeddings = model.embed(texts, None)
            .map_err(|e| anyhow!("Failed to generate embeddings: {}", e))?;
        
        Ok(embeddings)
    }

    pub fn embed_single(&self, text: String) -> Result<Vec<f32>> {
        let mut results = self.embed_batch(vec![text])?;
        results.pop().ok_or_else(|| anyhow!("No embedding returned"))
    }
}
