use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkResult {
    pub cpu_score: u64,
    pub disk_speed: u64,
}

pub struct BenchmarkEngine {
    cache_path: PathBuf,
}

impl BenchmarkEngine {
    pub fn new(app_dir: &str) -> Self {
        let path = PathBuf::from(app_dir).join("cache").join("benchmark.json");
        Self { cache_path: path }
    }

    pub fn run_or_load(&self) -> BenchmarkResult {
        if self.cache_path.exists() {
            if let Ok(content) = fs::read_to_string(&self.cache_path) {
                if let Ok(result) = serde_json::from_str(&content) {
                    tracing::info!("Loaded cached benchmark: {:?}", result);
                    return result;
                }
            }
        }

        tracing::info!("Running system benchmark for the first time...");
        
        let start = Instant::now();
        // Simulate CPU intensive task
        let mut _sum = 0;
        for i in 0..10_000_000 {
            _sum += i % 3;
        }
        let elapsed = start.elapsed().as_millis() as u64;
        
        // Lower elapsed means better score, normalize to a score
        let cpu_score = 10000 / std::cmp::max(1, elapsed);
        let disk_speed = 500; // Simulated disk speed in MB/s
        
        let result = BenchmarkResult {
            cpu_score,
            disk_speed,
        };

        if let Ok(json) = serde_json::to_string(&result) {
            let _ = fs::write(&self.cache_path, json);
        }

        result
    }

    pub fn reset(&self) {
        let _ = fs::remove_file(&self.cache_path);
    }
}
