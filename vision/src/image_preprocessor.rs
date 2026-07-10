use image::{imageops::FilterType, DynamicImage};

pub struct ImagePreprocessor {
    max_dimension: u32,
}

impl ImagePreprocessor {
    pub fn new(max_dimension: u32) -> Self {
        Self { max_dimension }
    }

    pub fn preprocess(&self, img: &DynamicImage) -> DynamicImage {
        let width = img.width();
        let height = img.height();

        if width <= self.max_dimension && height <= self.max_dimension {
            return img.clone();
        }

        // Resize proportionally if it exceeds the maximum dimensions
        img.resize(self.max_dimension, self.max_dimension, FilterType::Lanczos3)
    }
}
