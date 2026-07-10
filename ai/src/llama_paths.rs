use std::path::PathBuf;
use mark5_system::path_manager;

/// Resolve llama-server binary: production `runtime/bin/` first, then dev build tree.
pub fn resolve_llama_server() -> Option<PathBuf> {
    let root = path_manager::app_root();
    let candidates = [
        root.join("runtime").join("bin").join(llama_server_name()),
        root.join("runtime")
            .join("llama.cpp")
            .join("build")
            .join("bin")
            .join(llama_server_name()),
    ];
    candidates.into_iter().find(|p| p.exists())
}

#[cfg(windows)]
fn llama_server_name() -> &'static str {
    "llama-server.exe"
}

#[cfg(not(windows))]
fn llama_server_name() -> &'static str {
    "llama-server"
}
