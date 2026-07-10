use crate::hardware_profiler::SystemProfile;

pub struct QuantizationSelector;

impl QuantizationSelector {
    pub fn new() -> Self {
        Self {}
    }

    pub fn select(&self, profile: &SystemProfile) -> String {
        let mem = profile.total_memory_mb;
        
        if mem <= 8192 {
            "Q4_K_M".to_string()
        } else if mem <= 16384 {
            "Q4_K_M".to_string()
        } else {
            "Q5_K_M".to_string()
        }
    }
}
