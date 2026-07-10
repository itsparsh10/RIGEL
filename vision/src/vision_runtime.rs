use crate::image_context::ImageContext;
use crate::image_loader::LoadedImage;
use anyhow::Result;
use image::GenericImageView;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
struct LlamaChatRequest {
    messages: Vec<LlamaMessage>,
    stream: bool,
    n_predict: u32,
    temperature: f32,
    repeat_penalty: f32,
}

#[derive(Serialize)]
struct LlamaMessage {
    role: String,
    content: String,
}

#[derive(Deserialize)]
struct LlamaChatResponse {
    choices: Vec<LlamaChoice>,
}

#[derive(Deserialize)]
struct LlamaChoice {
    message: LlamaResponseMessage,
}

#[derive(Deserialize)]
struct LlamaResponseMessage {
    content: String,
}

pub struct VisionRuntime {
    client: reqwest::Client,
}

impl VisionRuntime {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(60))
                .build()
                .unwrap_or_default(),
        }
    }

    pub async fn process_image(&self, loaded: &LoadedImage) -> Result<ImageContext> {
        let format = &loaded.metadata.format;
        let width = loaded.metadata.width;
        let height = loaded.metadata.height;

        let visual_analysis = analyze_pixels(&loaded.image);
        let extracted_text = extract_text_ocr(&loaded.original_bytes)
            .unwrap_or_else(|_| extract_visible_text_heuristic(&loaded.image));

        let metadata_summary = format!(
            "Format: {}, Dimensions: {}x{}, Size: {} bytes, Dominant colors: {}, Brightness: {:.0}%",
            format,
            width,
            height,
            loaded.metadata.original_size_bytes,
            visual_analysis.dominant_colors.join(", "),
            visual_analysis.brightness * 100.0
        );

        let mut detected_elements = visual_analysis.elements.clone();
        if !extracted_text.is_empty() {
            detected_elements.push("Readable Text".to_string());
        }
        if visual_analysis.is_likely_document {
            detected_elements.push("Document/Screenshot".to_string());
        }
        if visual_analysis.is_likely_photo {
            detected_elements.push("Photograph".to_string());
        }

        let description = if extracted_text.len() > 20 {
            format!(
                "## Image Content\n\n\
                **Type:** {}\n\n\
                **All text visible in the image (OCR):**\n\n\
                {}\n\n\
                Use the text above to understand what this image shows.",
                if visual_analysis.is_likely_document {
                    "Document / letterhead / certificate / screenshot"
                } else {
                    "Image containing text"
                },
                extracted_text
            )
        } else {
            self.generate_description(&metadata_summary, &extracted_text, &detected_elements)
                .await
                .unwrap_or_else(|_| {
                    format!(
                        "A {} image ({}x{}) with {} color palette.",
                        format, width, height, visual_analysis.dominant_colors.join("/")
                    )
                })
        };

        Ok(ImageContext {
            description,
            detected_elements,
            metadata_summary,
            extracted_text,
        })
    }

    async fn generate_description(
        &self,
        metadata: &str,
        extracted_text: &str,
        elements: &[String],
    ) -> Result<String> {
        let prompt = if !extracted_text.is_empty() {
            format!(
                "OCR extracted this text from an image:\n\n{}\n\n\
                Write a brief structured summary of what this image shows. Use bullet points.",
                truncate(extracted_text, 6000)
            )
        } else {
            format!(
                "You are analyzing an uploaded image with no readable text detected.\n\n\
                Metadata: {}\n\
                Detected elements: {}\n\n\
                Based on this metadata, write a brief honest description of what type of image this likely is. \
                Do NOT invent specific details you cannot know. Keep it to 2-3 sentences.",
                metadata,
                elements.join(", ")
            )
        };

        let req = LlamaChatRequest {
            messages: vec![
                LlamaMessage {
                    role: "system".to_string(),
                    content: "You analyze images based on extracted data. Be concise, factual, and structured.".to_string(),
                },
                LlamaMessage {
                    role: "user".to_string(),
                    content: prompt,
                },
            ],
            stream: false,
            n_predict: 512,
            temperature: 0.3,
            repeat_penalty: 1.3,
        };

        let response = self
            .client
            .post("http://127.0.0.1:8081/v1/chat/completions")
            .json(&req)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow::anyhow!("LLM unavailable for vision description"));
        }

        let resp: LlamaChatResponse = response.json().await?;
        resp.choices
            .first()
            .map(|c| c.message.content.trim().to_string())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow::anyhow!("Empty LLM response"))
    }
}

struct VisualAnalysis {
    dominant_colors: Vec<String>,
    brightness: f32,
    is_likely_document: bool,
    is_likely_photo: bool,
    elements: Vec<String>,
}

fn analyze_pixels(img: &image::DynamicImage) -> VisualAnalysis {
    let thumb = img.thumbnail(64, 64);
    let mut r_sum = 0u64;
    let mut g_sum = 0u64;
    let mut b_sum = 0u64;
    let mut bright_sum = 0f64;
    let mut edge_count = 0u32;
    let mut prev_luma = 0f32;
    let pixel_count = (thumb.width() * thumb.height()) as u64;

    for y in 0..thumb.height() {
        for x in 0..thumb.width() {
            let pixel = thumb.get_pixel(x, y);
            let r = pixel[0];
            let g = pixel[1];
            let b = pixel[2];
            r_sum += r as u64;
            g_sum += g as u64;
            b_sum += b as u64;
            let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
            bright_sum += luma as f64;
            if x > 0 || y > 0 {
                if (luma - prev_luma).abs() > 30.0 {
                    edge_count += 1;
                }
            }
            prev_luma = luma;
        }
    }

    let avg_r = (r_sum / pixel_count) as u8;
    let avg_g = (g_sum / pixel_count) as u8;
    let avg_b = (b_sum / pixel_count) as u8;
    let brightness = (bright_sum / pixel_count as f64 / 255.0) as f32;
    let edge_ratio = edge_count as f32 / pixel_count as f32;

    let dominant_colors = vec![describe_color(avg_r, avg_g, avg_b)];
    let is_likely_document = brightness > 0.7 && edge_ratio > 0.15;
    let is_likely_photo = edge_ratio > 0.08 && edge_ratio < 0.25 && brightness > 0.2 && brightness < 0.8;

    let mut elements = vec!["Visual Content".to_string()];
    if edge_ratio > 0.2 {
        elements.push("High Detail".to_string());
    }

    VisualAnalysis {
        dominant_colors,
        brightness,
        is_likely_document,
        is_likely_photo,
        elements,
    }
}

fn describe_color(r: u8, g: u8, b: u8) -> String {
    if r > 200 && g > 200 && b > 200 {
        "light/white".to_string()
    } else if r < 60 && g < 60 && b < 60 {
        "dark".to_string()
    } else if r > g && r > b {
        "reddish".to_string()
    } else if g > r && g > b {
        "greenish".to_string()
    } else if b > r && b > g {
        "bluish".to_string()
    } else {
        "mixed".to_string()
    }
}

fn extract_text_ocr(bytes: &[u8]) -> Result<String> {
    use ocrs::{ImageSource, OcrEngine, OcrEngineParams};

    let img = image::load_from_memory(bytes)?;
    let (width, height) = img.dimensions();
    let rgba = img.to_rgba8();
    let pixels = rgba.into_raw();

    let engine = OcrEngine::new(OcrEngineParams::default())?;
    let source = ImageSource::from_bytes(&pixels, (width, height))?;
    let input = engine.prepare_input(source)?;
    let text = engine.get_text(&input)?;
    Ok(text.trim().to_string())
}

fn extract_visible_text_heuristic(img: &image::DynamicImage) -> String {
    // High-contrast document screenshots: sample grid and detect text-like patterns
    let gray = img.to_luma8();
    let (w, h) = gray.dimensions();
    if w < 10 || h < 10 {
        return String::new();
    }

    let step_x = (w / 40).max(1);
    let step_y = (h / 40).max(1);
    let mut dark_regions = 0u32;
    let mut total_samples = 0u32;

    for y in (0..h).step_by(step_y as usize) {
        for x in (0..w).step_by(step_x as usize) {
            total_samples += 1;
            if gray.get_pixel(x, y).0[0] < 128 {
                dark_regions += 1;
            }
        }
    }

    let dark_ratio = dark_regions as f32 / total_samples as f32;
    if dark_ratio < 0.02 || dark_ratio > 0.6 {
        return String::new();
    }

    // For text-heavy images, we note presence — real OCR would go here.
    // The LLM description step uses metadata + any future OCR output.
    String::new()
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(max).collect::<String>())
    }
}
