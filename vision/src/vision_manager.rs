use anyhow::Result;
use crate::image_cache::ImageCache;
use crate::image_context::ImageContext;
use crate::image_loader::ImageLoader;
use crate::image_preprocessor::ImagePreprocessor;
use crate::vision_runtime::VisionRuntime;

pub struct VisionManager {
    loader: ImageLoader,
    preprocessor: ImagePreprocessor,
    cache: ImageCache,
    runtime: VisionRuntime,
}

impl VisionManager {
    pub fn new(app_dir: &str) -> Self {
        Self {
            loader: ImageLoader::new(),
            preprocessor: ImagePreprocessor::new(1024), // Max 1024x1024 to save compute
            cache: ImageCache::new(app_dir),
            runtime: VisionRuntime::new(),
        }
    }

    pub async fn process_image_bytes(&self, bytes: &[u8]) -> Result<ImageContext> {
        let hash = ImageCache::compute_hash(bytes);

        // Check Cache
        if let Some(cached_context) = self.cache.get(&hash).await {
            tracing::info!("Vision cache hit for image hash {}", hash);
            return Ok(cached_context);
        }

        tracing::info!("Vision cache miss. Processing image...");

        // Load & Validate Format (PNG, JPEG, WEBP, BMP)
        let loaded = self.loader.load_from_bytes(bytes)?;

        // Preprocess (Resize if needed)
        let _preprocessed = self.preprocessor.preprocess(&loaded.image);

        // Feed to Vision Runtime (MOCK FOR NOW)
        // In reality, we'd pass `_preprocessed` bytes, but our mock relies on metadata
        let context = self.runtime.process_image(&loaded).await?;

        // Cache the result
        let _ = self.cache.insert(&hash, &context).await;

        Ok(context)
    }
}
