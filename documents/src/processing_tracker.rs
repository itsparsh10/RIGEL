use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq)]
pub enum ProcessingStatus {
    Processing,
    Ready,
    Error(String),
}

#[derive(Clone)]
pub struct ProcessingTracker {
    statuses: Arc<Mutex<HashMap<String, ProcessingStatus>>>,
}

impl ProcessingTracker {
    pub fn new() -> Self {
        Self {
            statuses: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn set(&self, doc_id: &str, status: ProcessingStatus) {
        if let Ok(mut map) = self.statuses.lock() {
            map.insert(doc_id.to_string(), status);
        }
    }

    pub fn get(&self, doc_id: &str) -> Option<ProcessingStatus> {
        self.statuses
            .lock()
            .ok()
            .and_then(|map| map.get(doc_id).cloned())
    }

    pub fn remove(&self, doc_id: &str) {
        if let Ok(mut map) = self.statuses.lock() {
            map.remove(doc_id);
        }
    }
}
