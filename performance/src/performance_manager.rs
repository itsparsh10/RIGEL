use serde::{Deserialize, Serialize};

use crate::benchmark::{BenchmarkEngine, BenchmarkResult};
use crate::cache_optimizer::CacheOptimizer;
use crate::context_optimizer::ContextOptimizer;
use crate::gpu_selector::{GpuBackend, GpuSelector};
use crate::hardware_profiler::{HardwareProfiler, SystemProfile};
use crate::memory_optimizer::MemoryOptimizer;
use crate::model_selector::ModelSelector;
use crate::quantization_selector::QuantizationSelector;
use crate::thread_optimizer::ThreadOptimizer;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeConfiguration {
    pub threads: usize,
    pub context_window: usize,
    pub gpu_backend: GpuBackend,
    pub model_name: String,
    pub quantization: String,
    pub kv_cache_mb: usize,
    pub cache_enabled: bool,
    pub system_profile: SystemProfile,
    pub benchmark: BenchmarkResult,
}

pub struct PerformanceManager {
    hardware_profiler: HardwareProfiler,
    thread_optimizer: ThreadOptimizer,
    context_optimizer: ContextOptimizer,
    gpu_selector: GpuSelector,
    model_selector: ModelSelector,
    quantization_selector: QuantizationSelector,
    memory_optimizer: MemoryOptimizer,
    cache_optimizer: CacheOptimizer,
    benchmark_engine: BenchmarkEngine,
}

impl PerformanceManager {
    pub fn new(app_dir: &str) -> Self {
        Self {
            hardware_profiler: HardwareProfiler::new(),
            thread_optimizer: ThreadOptimizer::new(),
            context_optimizer: ContextOptimizer::new(),
            gpu_selector: GpuSelector::new(),
            model_selector: ModelSelector::new(),
            quantization_selector: QuantizationSelector::new(),
            memory_optimizer: MemoryOptimizer::new(),
            cache_optimizer: CacheOptimizer::new(),
            benchmark_engine: BenchmarkEngine::new(app_dir),
        }
    }

    pub fn generate_config(&self, force_cpu: bool) -> RuntimeConfiguration {
        let profile = self.hardware_profiler.profile();
        let benchmark = self.benchmark_engine.run_or_load();

        RuntimeConfiguration {
            threads: self.thread_optimizer.optimize(&profile),
            context_window: self.context_optimizer.optimize(&profile),
            gpu_backend: self.gpu_selector.select(&profile.os_name, profile.is_apple_silicon, force_cpu),
            model_name: self.model_selector.select(&profile),
            quantization: self.quantization_selector.select(&profile),
            kv_cache_mb: self.memory_optimizer.optimize(&profile),
            cache_enabled: self.cache_optimizer.optimize(&profile),
            system_profile: profile,
            benchmark,
        }
    }

    pub fn run_benchmark(&self) -> BenchmarkResult {
        self.benchmark_engine.reset();
        self.benchmark_engine.run_or_load()
    }

    pub fn reset_benchmark(&self) {
        self.benchmark_engine.reset();
    }

    pub fn get_current_stats(&self) -> PerformanceStats {
        let mut sys = sysinfo::System::new_all();
        sys.refresh_all();
        std::thread::sleep(std::time::Duration::from_millis(100)); // To get accurate CPU
        sys.refresh_cpu_usage();

        let cpu_usage = sys.global_cpu_info().cpu_usage();
        let total_memory_usage = sys.used_memory();

        // ── Temperature Querying ──────────────────────────────────────────
        let mut temp_val = None;
        let components = sysinfo::Components::new_with_refreshed_list();
        for component in &components {
            let label = component.label().to_lowercase();
            if label.contains("cpu") || label.contains("core") || label.contains("package") || label.contains("soc") || label.contains("temp") {
                temp_val = Some(component.temperature());
                break;
            }
        }
        if temp_val.is_none() && !components.is_empty() {
            temp_val = Some(components[0].temperature());
        }
        let temperature_c = temp_val.unwrap_or(45.0); // Fallback to a mock 45.0 if no sensors are reported (e.g. VMs)

        // ── GPU Detection ─────────────────────────────────────────────────
        let gpu_type = detect_gpu_name();

        PerformanceStats {
            cpu_usage,
            total_memory_usage,
            temperature_c,
            gpu_type,
            os_name: sysinfo::System::name().unwrap_or_else(|| "Unknown".to_string()),
            total_memory: sys.total_memory(),
        }
    }
}

fn detect_gpu_name() -> String {
    #[cfg(target_os = "macos")]
    {
        if std::env::consts::ARCH == "aarch64" {
            "Apple Silicon GPU (Metal)".to_string()
        } else {
            "Intel Graphics (Metal)".to_string()
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("wmic")
            .args(["path", "win32_VideoController", "get", "name"])
            .output()
        {
            let names = String::from_utf8_lossy(&output.stdout);
            let name_lines: Vec<String> = names.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case("Name"))
                .collect();
            if !name_lines.is_empty() {
                return name_lines.join(", ");
            }
        }
        "Windows Display Adapter".to_string()
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(output) = std::process::Command::new("lspci").output() {
            let lspci_out = String::from_utf8_lossy(&output.stdout);
            for line in lspci_out.lines() {
                if line.contains("VGA compatible controller") || line.contains("3D controller") {
                    if let Some(idx) = line.find(':') {
                        return line[idx + 1..].trim().to_string();
                    }
                    return line.to_string();
                }
            }
        }
        "Linux Standard GPU".to_string()
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        "Standard GPU".to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceStats {
    pub cpu_usage: f32,
    pub total_memory_usage: u64,
    pub temperature_c: f32,
    pub gpu_type: String,
    pub os_name: String,
    pub total_memory: u64,
}
