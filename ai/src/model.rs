
use mark5_system::events::{Event, EventBus, ModelState};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub quantization: Option<String>,
    pub context_size: u32,
    pub state: ModelState,
    pub supports_vision: bool,
    #[serde(skip, default)]
    pub loaded_at: Option<Instant>,
    #[serde(skip, default)]
    pub last_used: Option<Instant>,
    pub ram_usage_bytes: Option<u64>,
    pub load_time_ms: Option<u64>,
}

pub struct ModelManager {
    models: Arc<parking_lot::Mutex<HashMap<String, Model>>>,
    active_model_id: Arc<parking_lot::Mutex<Option<String>>>,
    event_bus: Arc<EventBus>,
}

impl ModelManager {
    pub fn new(event_bus: Arc<EventBus>) -> Self {
        ModelManager {
            models: Arc::new(parking_lot::Mutex::new(HashMap::new())),
            active_model_id: Arc::new(parking_lot::Mutex::new(None)),
            event_bus,
        }
    }

    pub async fn scan_models(&self, models_dir: &Path) -> Result<()> {
        let mut discovered = Vec::new();

        if models_dir.exists() {
            let mut read_dir = fs::read_dir(models_dir).await.context("Failed to read models dir")?;
            while let Some(entry) = read_dir.next_entry().await.context("Failed to read dir entry")? {
                let path = entry.path();
                if path.is_file() {
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        if ext == "gguf" {
                            let name = entry.file_name().to_string_lossy().to_string();
                            let id = format!("model_{}", name.replace(".", "_"));
                            let metadata = fs::metadata(&path).await.context("Failed to get file metadata")?;
                            let supports_vision = is_vision_model_name(&name);

                            discovered.push(Model {
                                id,
                                name,
                                path: path.clone(),
                                size_bytes: metadata.len(),
                                quantization: None,
                                context_size: 4096,
                                state: ModelState::Unloaded,
                                supports_vision,
                                loaded_at: None,
                                last_used: None,
                                ram_usage_bytes: None,
                                load_time_ms: None,
                            });
                        }
                    }
                }
            }
        }

        let mut models = self.models.lock();
        models.clear();
        for model in discovered {
            models.insert(model.id.clone(), model);
        }

        Ok(())
    }

    pub fn get_model(&self, id: &str) -> Option<Model> {
        let models = self.models.lock();
        models.get(id).cloned()
    }

    pub fn list_models(&self) -> Vec<Model> {
        let models = self.models.lock();
        let mut list: Vec<Model> = models.values().cloned().collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list
    }

    /// Find a model by exact GGUF filename (e.g. from config default_model).
    pub fn find_by_filename(&self, filename: &str) -> Option<Model> {
        let models = self.models.lock();
        models.values().find(|m| m.name == filename).cloned()
    }

    /// Prefer instruct chat models over coder-only; larger Qwen over smaller when picking fallback.
    pub fn best_default_candidate(&self) -> Option<Model> {
        let list = self.list_models();
        list.iter()
            .max_by(|a, b| model_priority_score(&a.name).cmp(&model_priority_score(&b.name)))
            .cloned()
    }

    pub fn update_model_state(&self, id: &str, new_state: ModelState) {
        let mut models = self.models.lock();
        if let Some(model) = models.get_mut(id) {
            model.state = new_state;
            if new_state == ModelState::Active {
                model.last_used = Some(Instant::now());
            }
            self.event_bus.publish(Event::ModelStateChanged {
                model_id: id.to_string(),
                state: new_state,
            });
        }
    }

    pub fn set_active_model(&self, id: &str) {
        let mut active = self.active_model_id.lock();
        *active = Some(id.to_string());
        self.update_model_state(id, ModelState::Active);
    }

    pub fn deactivate_model(&self) {
        let mut active = self.active_model_id.lock();
        if let Some(id) = active.take() {
            self.update_model_state(&id, ModelState::Unloaded);
        }
    }

    pub fn get_active_model(&self) -> Option<Model> {
        let active_id = self.active_model_id.lock();
        active_id.as_ref().and_then(|id| self.get_model(id))
    }

    pub fn get_lru_idle_model(&self) -> Option<String> {
        let models = self.models.lock();
        models
            .values()
            .filter(|m| m.state == ModelState::Idle)
            .min_by_key(|m| m.last_used.unwrap_or(Instant::now() - Duration::from_secs(u64::MAX)))
            .map(|m| m.id.clone())
    }

    pub fn set_model_ram_usage(&self, id: &str, ram_bytes: u64) {
        let mut models = self.models.lock();
        if let Some(model) = models.get_mut(id) {
            model.ram_usage_bytes = Some(ram_bytes);
        }
    }

    pub fn set_model_load_time(&self, id: &str, load_time_ms: u64) {
        let mut models = self.models.lock();
        if let Some(model) = models.get_mut(id) {
            model.load_time_ms = Some(load_time_ms);
        }
    }
}

fn is_vision_model_name(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("llava")
        || n.contains("vision")
        || n.contains("qwen2-vl")
        || n.contains("qwen-vl")
        || n.contains("-vl")
        || n.contains("_vl")
}

/// Higher score = better default for general chat + memory.
fn model_priority_score(name: &str) -> u32 {
    let n = name.to_lowercase();
    let mut score = 0u32;
    if n.contains("instruct") {
        score += 100;
    }
    if n.contains("1.5b") {
        score += 80;
    } else if n.contains("1.7b") {
        score += 75;
    } else if n.contains("1b") && !n.contains("0.5") {
        score += 70;
    } else if n.contains("3b") || n.contains("3.8b") {
        score += 90;
    } else if n.contains("7b") {
        score += 85;
    } else if n.contains("0.5b") || n.contains("0.6b") {
        score += 25;
    } else if n.contains("360m") || n.contains("500m") {
        score += 15;
    }
    if n.contains("q4_k_m") {
        score += 10;
    }
    if n.contains("coder") && !n.contains("instruct") {
        score = score.saturating_sub(30);
    }
    score
}
