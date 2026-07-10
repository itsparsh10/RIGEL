use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageContext {
    pub description: String,
    pub detected_elements: Vec<String>,
    pub metadata_summary: String,
    #[serde(default)]
    pub extracted_text: String,
}

impl ImageContext {
    pub fn to_prompt_string(&self) -> String {
        let mut parts = vec![
            "[IMAGE CONTEXT]".to_string(),
            format!("Metadata: {}", self.metadata_summary),
        ];

        if !self.extracted_text.is_empty() {
            parts.push(format!("Extracted Text:\n{}", self.extracted_text));
        }

        parts.push(format!("Elements: {}", self.detected_elements.join(", ")));
        parts.push(format!("Description: {}", self.description));
        parts.push("[/IMAGE CONTEXT]".to_string());

        parts.join("\n")
    }
}
