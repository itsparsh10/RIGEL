use crate::hardware_profiler::SystemProfile;

pub struct CacheOptimizer;

impl CacheOptimizer {
    pub fn new() -> Self {
        Self {}
    }

    pub fn optimize(&self, profile: &SystemProfile) -> bool {
        let mem = profile.total_memory_mb;
        
        // Disable aggressive caching if memory is very low
        if mem <= 4096 {
            false
        } else {
            true
        }
    }
}
