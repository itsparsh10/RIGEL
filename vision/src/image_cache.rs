use anyhow::Result;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use tokio::sync::RwLock;
use crate::image_context::ImageContext;

pub struct ImageCache {
    cache_dir: PathBuf,
    // In-memory lookup mapped by SHA256 string to context
    memory_cache: RwLock<HashMap<String, ImageContext>>,
}

impl ImageCache {
    pub fn new(app_dir: &str) -> Self {
        let path = PathBuf::from(app_dir).join("cache").join("vision_cache");
        let _ = fs::create_dir_all(&path);
        
        Self {
            cache_dir: path,
            memory_cache: RwLock::new(HashMap::new()),
        }
    }

    pub fn compute_hash(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex::encode(hasher.finalize())
    }

    pub async fn get(&self, hash: &str) -> Option<ImageContext> {
        let mem = self.memory_cache.read().await;
        if let Some(ctx) = mem.get(hash) {
            return Some(ctx.clone());
        }
        drop(mem);

        // Check disk
        let file_path = self.cache_dir.join(format!("{}.json", hash));
        if let Ok(content) = fs::read_to_string(&file_path) {
            if let Ok(ctx) = serde_json::from_str::<ImageContext>(&content) {
                // Populate memory
                let mut mem = self.memory_cache.write().await;
                mem.insert(hash.to_string(), ctx.clone());
                return Some(ctx);
            }
        }
        None
    }

    pub async fn insert(&self, hash: &str, context: &ImageContext) -> Result<()> {
        let mut mem = self.memory_cache.write().await;
        mem.insert(hash.to_string(), context.clone());
        drop(mem);

        let file_path = self.cache_dir.join(format!("{}.json", hash));
        let json = serde_json::to_string(context)?;
        fs::write(file_path, json)?;
        
        Ok(())
    }
}
