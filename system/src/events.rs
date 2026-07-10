
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ServiceName {
    Inference,
    Context,
    Telemetry,
    PluginManager,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelState {
    Unloaded,
    Loading,
    Ready,
    Active,
    Idle,
    Evicting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Event {
    ServiceStarted { name: ServiceName },
    ServiceStopped { name: ServiceName },
    ServiceCrashed { name: ServiceName, error: String },
    ModelLoaded { model_id: String },
    ModelUnloaded { model_id: String },
    ModelStateChanged { model_id: String, state: ModelState },
    InferenceStarted { model_id: String },
    InferenceStopped { model_id: String },
    InferenceToken { token: String },
    ChatMessageReceived { message: String },
    HealthCheck { healthy: bool },
    SystemShutdown,
}

pub struct EventBus {
    tx: broadcast::Sender<Event>,
}

impl EventBus {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(1024);
        EventBus { tx }
    }

    pub fn publish(&self, event: Event) {
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}
