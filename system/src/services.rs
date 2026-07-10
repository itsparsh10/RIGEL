use crate::events::{Event, EventBus, ServiceName};
use anyhow::Result;
use std::sync::Arc;
use tokio::sync::Mutex;
use async_trait::async_trait;

#[async_trait]
pub trait Service: Send + Sync {
    fn name(&self) -> ServiceName;
    async fn start(&self) -> Result<()>;
    async fn stop(&self) -> Result<()>;
    async fn is_running(&self) -> bool;
}

pub struct ServiceManager {
    services: Arc<Mutex<Vec<Arc<dyn Service>>>>,
    event_bus: Arc<EventBus>,
}

impl ServiceManager {
    pub fn new(event_bus: Arc<EventBus>) -> Self {
        ServiceManager {
            services: Arc::new(Mutex::new(Vec::new())),
            event_bus,
        }
    }

    pub async fn register_service(&self, service: Arc<dyn Service>) {
        self.services.lock().await.push(service);
    }

    pub async fn start_all(&self) -> Result<()> {
        let services = self.services.lock().await.clone();
        for service in services {
            match service.start().await {
                Ok(_) => {
                    self.event_bus.publish(Event::ServiceStarted { name: service.name() });
                }
                Err(e) => {
                    self.event_bus.publish(Event::ServiceCrashed {
                        name: service.name(),
                        error: e.to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    pub async fn stop_all(&self) -> Result<()> {
        let services = self.services.lock().await.clone();
        for service in services {
            if service.is_running().await {
                match service.stop().await {
                    Ok(_) => {
                        self.event_bus.publish(Event::ServiceStopped { name: service.name() });
                    }
                    Err(e) => {
                        tracing::error!("Failed to stop service {:?}: {}", service.name(), e);
                    }
                }
            }
        }
        Ok(())
    }

    pub async fn monitor_services(&self) {
        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            let services = self.services.lock().await.clone();
            for service in services {
                if !service.is_running().await {
                    tracing::warn!("Service {:?} is not running, attempting to restart", service.name());
                    if let Err(e) = service.start().await {
                        self.event_bus.publish(Event::ServiceCrashed {
                            name: service.name(),
                            error: e.to_string(),
                        });
                    } else {
                        self.event_bus.publish(Event::ServiceStarted { name: service.name() });
                    }
                }
            }
        }
    }
}
