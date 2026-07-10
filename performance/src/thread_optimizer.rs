use crate::hardware_profiler::SystemProfile;

pub struct ThreadOptimizer;

impl ThreadOptimizer {
    pub fn new() -> Self {
        Self {}
    }

    pub fn optimize(&self, profile: &SystemProfile) -> usize {
        let cores = profile.cpu_cores;
        if cores <= 2 {
            1
        } else if cores <= 4 {
            cores - 1
        } else {
            // Leave 2 threads for UI/OS
            cores - 2
        }
    }
}
