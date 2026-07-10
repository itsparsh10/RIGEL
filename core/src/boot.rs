use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use axum::Router;
use tower_http::cors::{Any, CorsLayer};

use crate::api::create_router;
use crate::chat::ChatOrchestrator;
use crate::model_catalog::ModelDownloadManager;
use crate::portable::configure_portable_env;
use mark5_ai::inference::InferenceEngine;
use mark5_ai::model::ModelManager;
use mark5_documents::DocumentEngine;
use mark5_memory::MemoryEngine;
use mark5_system::config::AppConfig;
use mark5_system::events::EventBus;
use mark5_system::services::ServiceManager;

pub struct BootManager {
    project_root: PathBuf,
    config: AppConfig,
}

impl BootManager {
    pub fn new(_project_root: PathBuf) -> Self {
        let resolved_root = mark5_system::path_manager::app_root().clone();
        let mut config = AppConfig::load_from_root(&resolved_root).unwrap_or_default();
        config.resolve_paths(&resolved_root);
        BootManager { project_root: resolved_root, config }
    }

    pub async fn boot(&self) -> Result<(Arc<EventBus>, Arc<ModelManager>, Arc<InferenceEngine>, Router, u16)> {
        tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .init();

        tracing::info!("Starting RIGEL — MK-I from {:?}", self.project_root);

        // Ensure all portable directories are present on disk
        mark5_system::path_manager::ensure_directories()?;
        std::fs::create_dir_all(&self.config.paths.uploads_dir)?;
        configure_portable_env(&self.config.paths.cache_dir, &self.config.paths.models_dir);

        println!("  \x1b[36m⟳\x1b[0m  \x1b[2m[6/8] Starting AI services...\x1b[0m");
        let event_bus = Arc::new(EventBus::new());
        let model_manager = Arc::new(ModelManager::new(event_bus.clone()));
        let inference_engine = Arc::new(InferenceEngine::new(
            self.config.inference.clone(),
            model_manager.clone(),
            event_bus.clone(),
        ));
        let _service_manager = Arc::new(ServiceManager::new(event_bus.clone()));

        model_manager.scan_models(&self.config.paths.models_dir).await?;
        println!("  \x1b[32m✓\x1b[0m  AI services started successfully.");

        let model_to_load = self
            .config
            .inference
            .default_model
            .as_ref()
            .filter(|n| !n.is_empty())
            .and_then(|name| model_manager.find_by_filename(name))
            .or_else(|| model_manager.best_default_candidate());

        if let Some(model) = model_to_load {
            tracing::info!("Auto-loading model: {}", model.name);
            let engine = inference_engine.clone();
            let model_id = model.id.clone();
            tokio::spawn(async move {
                if let Err(e) = engine.load_model(&model_id).await {
                    tracing::error!("Failed to auto-load model on boot: {}", e);
                } else {
                    tracing::info!("Successfully auto-loaded model: {}", model_id);
                }
            });
        } else {
            tracing::warn!(
                "No GGUF models in {:?}. Open Models page to download a recommended model.",
                self.config.paths.models_dir
            );
        }

        // Initialize SQLite Databases
        println!("  \x1b[36m⟳\x1b[0m  \x1b[2m[5/8] Running database migrations...\x1b[0m");
        let chat_db = Arc::new(mark5_storage::chat_db::ChatDb::new(self.config.paths.data_dir.clone())?);
        
        // Initialize Document and Memory Engines
        let document_engine = Arc::new(DocumentEngine::new(
            self.config.paths.data_dir.clone(),
            self.config.paths.uploads_dir.clone(),
        )?);

        let memory_engine = Arc::new(MemoryEngine::new(
            self.config.paths.data_dir.clone(),
            document_engine.clone(),
        )?);
        println!("  \x1b[32m✓\x1b[0m  Database migrations completed.");

        // Orchestrator — passes chat_db so retrieval can also search raw conversation history
        let chat_orchestrator = Arc::new(ChatOrchestrator::new(
            inference_engine.clone(),
            document_engine.clone(),
            memory_engine.clone(),
            model_manager.clone(),
            chat_db.clone(),
        ));

        // Background service placeholders
        let performance = Arc::new(mark5_performance::PerformanceManager::new(
            self.project_root.to_str().unwrap()
        ));
        let vision = Arc::new(mark5_vision::VisionManager::new(
            self.project_root.to_str().unwrap()
        ));
        let tools = Arc::new(mark5_tools::ToolManager::new().await);
        let model_downloads = Arc::new(ModelDownloadManager::new(
            self.config.paths.models_dir.clone(),
        ));

        let frontend_dir = self.project_root.join("frontend/dist");
        let mut api_port = crate::portable::find_available_port(8080);
        if api_port == self.config.inference.server_port {
            api_port = crate::portable::find_available_port(self.config.inference.server_port + 1);
        }

        let mut router = create_router(
            model_manager.clone(),
            inference_engine.clone(),
            event_bus.clone(),
            chat_db,
            document_engine,
            memory_engine,
            chat_orchestrator,
            model_downloads,
            self.config.paths.models_dir.clone(),
            performance,
            vision,
            tools,
            frontend_dir.to_str().unwrap(),
        );
        router = router.layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        );

        Ok((event_bus, model_manager, inference_engine, router, api_port))
    }
}
