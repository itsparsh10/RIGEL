// Temporary test program for model manager
use mark5_system::events::EventBus;
use mark5_ai::model::ModelManager;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let models_dir = mark5_system::path_manager::models_dir();

    println!("Scanning models from: {:?}", models_dir);

    let event_bus = Arc::new(EventBus::new());
    let model_manager = ModelManager::new(event_bus.clone());

    model_manager.scan_models(&models_dir).await?;

    let models = model_manager.list_models();
    println!("\nFound {} models:", models.len());
    for model in models {
        println!("  ID: {}, Name: {}, State: {:?}", model.id, model.name, model.state);
    }

    Ok(())
}
