use serde::{Deserialize, Serialize};
use sysinfo::System;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemProfile {
    pub total_memory_mb: u64,
    pub free_memory_mb: u64,
    pub cpu_cores: usize,
    pub os_name: String,
    pub is_apple_silicon: bool,
}

pub struct HardwareProfiler;

impl HardwareProfiler {
    pub fn new() -> Self {
        Self {}
    }

    pub fn profile(&self) -> SystemProfile {
        let mut sys = System::new_all();
        sys.refresh_all();

        let total_memory_mb = sys.total_memory() / (1024 * 1024);
        let free_memory_mb = sys.free_memory() / (1024 * 1024);
        let cpu_cores = sys.physical_core_count().unwrap_or(4);
        let os_name = System::name().unwrap_or_else(|| "Unknown".to_string());
        
        // Very basic Apple Silicon check
        let is_apple_silicon = os_name == "Darwin" && std::env::consts::ARCH == "aarch64";

        SystemProfile {
            total_memory_mb,
            free_memory_mb,
            cpu_cores,
            os_name,
            is_apple_silicon,
        }
    }
}
