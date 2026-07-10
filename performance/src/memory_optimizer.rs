use crate::hardware_profiler::SystemProfile;

pub struct MemoryOptimizer;

impl MemoryOptimizer {
    pub fn new() -> Self {
        Self {}
    }

    pub fn optimize(&self, profile: &SystemProfile) -> usize {
        let mem = profile.total_memory_mb;
        
        // Return max KV cache size in MB based on memory
        if mem <= 8192 {
            512 // 512MB KV cache
        } else if mem <= 16384 {
            1024 // 1GB KV cache
        } else {
            2048 // 2GB KV cache
        }
    }
}
