
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub ui: UIConfig,
    pub inference: InferenceConfig,
    pub memory: MemoryConfig,
    pub paths: PathsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UIConfig {
    pub auto_open: bool,
    pub window_width: u32,
    pub window_height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceConfig {
    pub default_model: Option<String>,
    pub context_size: u32,
    pub num_threads: u32,
    pub num_gpu_layers: u32,
    #[serde(default = "default_server_port")]
    pub server_port: u16,
}

fn default_server_port() -> u16 {
    8081
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryConfig {
    pub reserve_gb: f32,
    pub max_models_in_memory: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathsConfig {
    pub models_dir: PathBuf,
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub plugins_dir: PathBuf,
    pub uploads_dir: PathBuf,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            ui: UIConfig {
                auto_open: true,
                window_width: 1400,
                window_height: 900,
            },
            inference: InferenceConfig {
                default_model: None,
                context_size: 32768,
                num_threads: num_cpus::get() as u32,
                num_gpu_layers: 100,
                server_port: 8081,
            },
            memory: MemoryConfig {
                reserve_gb: 8.0,
                max_models_in_memory: 3,
            },
            paths: PathsConfig {
                models_dir: super::path_manager::models_dir(),
                data_dir: super::path_manager::data_dir(),
                logs_dir: super::path_manager::logs_dir(),
                cache_dir: super::path_manager::cache_dir(),
                plugins_dir: super::path_manager::app_root().join("plugins"),
                uploads_dir: super::path_manager::app_root().join("uploads"),
            },
        }
    }
}

impl AppConfig {
    pub fn load() -> Result<Self> {
        let project_root = super::path_manager::app_root().clone();
        Self::load_from_root(&project_root)
    }

    pub fn load_from_root(project_root: &PathBuf) -> Result<Self> {
        let config_path = project_root.join("config").join("settings.toml");
        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)?;
            let config: AppConfig = toml::from_str(&content)?;
            Ok(config)
        } else {
            let config = AppConfig::default();
            Ok(config)
        }
    }

    pub fn save(&self) -> Result<()> {
        let config_dir = super::path_manager::config_dir();
        if !config_dir.exists() {
            std::fs::create_dir_all(&config_dir)?;
        }
        let content = toml::to_string_pretty(self)?;
        std::fs::write(config_dir.join("settings.toml"), content)?;
        Ok(())
    }

    pub fn resolve_paths(&mut self, project_root: &PathBuf) {
        let resolve = |p: &PathBuf| {
            if p.is_absolute() {
                p.clone()
            } else {
                project_root.join(p)
            }
        };
        self.paths.models_dir = resolve(&self.paths.models_dir);
        self.paths.data_dir = resolve(&self.paths.data_dir);
        self.paths.logs_dir = resolve(&self.paths.logs_dir);
        self.paths.cache_dir = resolve(&self.paths.cache_dir);
        self.paths.plugins_dir = resolve(&self.paths.plugins_dir);
        self.paths.uploads_dir = resolve(&self.paths.uploads_dir);
    }
}
