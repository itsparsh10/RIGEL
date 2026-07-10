use crate::hardware_profiler::SystemProfile;

pub struct ModelSelector;

impl ModelSelector {
    pub fn new() -> Self {
        Self {}
    }

    pub fn select(&self, profile: &SystemProfile) -> String {
        let mem = profile.total_memory_mb;
        
        if mem <= 8192 {
            "Qwen 3B".to_string()
        } else if mem <= 16384 {
            "Qwen 7B".to_string()
        } else {
            "Qwen 14B".to_string()
        }
    }
}
