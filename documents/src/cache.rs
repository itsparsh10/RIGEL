use crate::similarity_search::ScoredResult;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Bounded LRU-like cache for search results.
/// Automatically evicts the oldest entries when the cache exceeds MAX_ENTRIES.
/// Prevents unbounded memory growth while keeping hot queries fast.
const MAX_ENTRIES: usize = 100;

pub struct Cache {
    store: Arc<Mutex<HashMap<String, CacheEntry>>>,
}

#[derive(Clone)]
struct CacheEntry {
    results: Vec<ScoredResult>,
    /// Monotonically increasing insertion order for FIFO eviction
    insert_order: u64,
}

impl Cache {
    pub fn new() -> Self {
        Self {
            store: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn get(&self, query: &str) -> Option<Vec<ScoredResult>> {
        let store = self.store.lock().unwrap();
        store.get(query).map(|e| e.results.clone())
    }

    pub fn set(&self, query: &str, results: Vec<ScoredResult>) {
        let mut store = self.store.lock().unwrap();
        // Evict oldest entry if at capacity
        if store.len() >= MAX_ENTRIES && !store.contains_key(query) {
            if let Some(oldest_key) = store
                .iter()
                .min_by_key(|(_, entry)| entry.insert_order)
                .map(|(k, _)| k.clone())
            {
                store.remove(&oldest_key);
            }
        }
        let insert_order = store.len() as u64;
        store.insert(query.to_string(), CacheEntry { results, insert_order });
    }

    pub fn clear(&self) {
        let mut store = self.store.lock().unwrap();
        store.clear();
    }
}
