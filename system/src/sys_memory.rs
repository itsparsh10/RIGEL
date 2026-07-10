
use sysinfo::System;

pub struct MemoryManager {
    total_memory_bytes: u64,
    _reserve_bytes: u64,
    ai_budget_bytes: u64,
}

impl MemoryManager {
    pub fn new(reserve_gb: f32) -> Self {
        let mut sys = System::new_all();
        sys.refresh_memory();
        let total_memory_bytes = sys.total_memory();
        let reserve_bytes = (reserve_gb * 1024.0 * 1024.0 * 1024.0) as u64;
        let ai_budget_bytes = total_memory_bytes.saturating_sub(reserve_bytes);

        MemoryManager {
            total_memory_bytes,
            _reserve_bytes: reserve_bytes,
            ai_budget_bytes,
        }
    }

    pub fn get_total_memory(&self) -> u64 {
        self.total_memory_bytes
    }

    pub fn get_ai_budget(&self) -> u64 {
        self.ai_budget_bytes
    }

    pub fn get_available_memory(&self) -> u64 {
        let mut sys = System::new_all();
        sys.refresh_memory();
        sys.available_memory()
    }

    pub fn can_load_model(&self, _estimated_size_bytes: u64) -> bool {
        true
    }
}
