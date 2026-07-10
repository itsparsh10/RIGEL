use anyhow::{anyhow, Result};
use image::{DynamicImage, ImageFormat};
use std::io::Cursor;
use crate::image_metadata::ImageMetadata;

pub struct LoadedImage {
    pub image: DynamicImage,
    pub metadata: ImageMetadata,
    pub original_bytes: Vec<u8>,
}

pub struct ImageLoader;

impl ImageLoader {
    pub fn new() -> Self {
        Self {}
    }

    pub fn load_from_bytes(&self, bytes: &[u8]) -> Result<LoadedImage> {
        // Guess format
        let format = image::guess_format(bytes).map_err(|e| anyhow!("Unsupported image format: {}", e))?;
        
        // Ensure it's a supported format based on user requirements
        match format {
            ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Bmp => {}
            _ => return Err(anyhow!("Format not supported. Only PNG, JPEG, WEBP, and BMP are allowed.")),
        }

        let img = image::load(Cursor::new(bytes), format)?;
        let width = img.width();
        let height = img.height();

        let metadata = ImageMetadata {
            format: format!("{:?}", format),
            width,
            height,
            aspect_ratio: width as f32 / height as f32,
            original_size_bytes: bytes.len(),
        };

        Ok(LoadedImage {
            image: img,
            metadata,
            original_bytes: bytes.to_vec(),
        })
    }
}
