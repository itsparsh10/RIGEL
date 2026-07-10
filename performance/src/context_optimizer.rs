use crate::hardware_profiler::SystemProfile;

pub struct ContextOptimizer;

impl ContextOptimizer {
    pub fn new() -> Self {
        Self {}
    }

    pub fn optimize(&self, profile: &SystemProfile) -> usize {
        let mem = profile.total_memory_mb;
        
        if mem <= 8192 {
            4096 // 8GB RAM -> 4K context
        } else if mem <= 16384 {
            8192 // 16GB RAM -> 8K context
        } else {
            16384 // >16GB RAM -> 16K context
        }
    }
}
