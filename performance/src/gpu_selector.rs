use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum GpuBackend {
    Metal,
    Cuda,
    Vulkan,
    Cpu,
}

pub struct GpuSelector;

impl GpuSelector {
    pub fn new() -> Self {
        Self {}
    }

    pub fn select(&self, os_name: &str, is_apple_silicon: bool, force_cpu: bool) -> GpuBackend {
        if force_cpu {
            return GpuBackend::Cpu;
        }

        if is_apple_silicon || os_name == "Darwin" {
            GpuBackend::Metal
        } else if os_name == "Windows" {
            // Very naive fallback, in a real scenario we might probe vulkan/cuda via FFI or sys-commands
            GpuBackend::Vulkan 
        } else if os_name == "Linux" {
            GpuBackend::Cuda // Fallback guess for Linux, real scenario probe nvidia-smi
        } else {
            GpuBackend::Cpu
        }
    }
}
