use anyhow::Result;
use core_lib::boot::BootManager;
use std::env;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::Notify;

// ─── ANSI Colors for Terminal Output ─────────────────────────────────────
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const GREEN: &str = "\x1b[32m";
const CYAN: &str = "\x1b[36m";
const RED: &str = "\x1b[31m";
const RESET: &str = "\x1b[0m";

macro_rules! status {
    ("ok", $msg:expr) => {
        println!("  {}✓{}  {}{}{}", GREEN, RESET, BOLD, $msg, RESET)
    };
    ("running", $msg:expr) => {
        println!("  {}⟳{}  {}{}{}", CYAN, RESET, DIM, $msg, RESET)
    };
    ("error", $msg:expr) => {
        eprintln!("  {}✗{}  {}", RED, RESET, $msg)
    };
    ("success", $msg:expr) => {
        println!("  {}✓{}  {}", GREEN, RESET, $msg)
    };
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    let skip_browser = args.contains(&"--no-browser".to_string()) || args.contains(&"--skip-browser".to_string());

    println!();
    status!("running", "Starting RIGEL — MK-I Portable Launcher...");

    // Step 1: Resolve Paths
    status!("running", "[1/8] Resolving application root from executable...");
    let project_root = mark5_system::path_manager::app_root().clone();
    status!("success", format!("Application root resolved: {:?}", project_root));

    // Step 2: Create folders
    status!("running", "[2/8] Creating required writable directories...");
    if let Err(e) = mark5_system::path_manager::ensure_directories() {
        status!("error", format!("Failed to create directories: {}\n\n\
                                  Suggested Fix: Ensure you have write permission on the drive or folder.", e));
        return Err(e);
    }
    status!("success", "Writable directories verified/created.");

    // Step 3: Validate permissions
    status!("running", "[3/8] Validating write/delete permissions...");
    if let Err(e) = mark5_system::path_manager::validate_permissions() {
        status!("error", format!("Startup permission validation failed:\n{}", e));
        return Err(e);
    }
    status!("success", "Read/write permissions validated successfully.");

    // Step 4: Initialize databases (validation check)
    status!("running", "[4/8] Validating SQLite database accessibility and WAL/SHM support...");
    if let Err(e) = mark5_system::path_manager::validate_sqlite_databases() {
        status!("error", format!("SQLite database accessibility validation failed:\n{}", e));
        return Err(e);
    }
    status!("success", "SQLite database accessibility validated.");

    // Run startup self-test diagnostics
    status!("running", "[4.5/8] Running startup diagnostics (binaries & ports)...");
    if let Err(e) = run_startup_self_test(&project_root) {
        status!("error", format!("Startup diagnostics self-test failed:\n{}", e));
        return Err(e);
    }
    status!("success", "Startup self-test completed successfully.");

    let boot_manager = BootManager::new(project_root.clone());
    let server_ready = Arc::new(Notify::new());
    let server_ready_clone = server_ready.clone();
    let is_running = Arc::new(AtomicBool::new(true));
    let is_running_clone = is_running.clone();

    // Spawn heartbeat logger
    let heartbeat_running = is_running.clone();
    tokio::spawn(async move {
        let start_time = std::time::Instant::now();
        while heartbeat_running.load(Ordering::Relaxed) {
            tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;
            if !heartbeat_running.load(Ordering::Relaxed) {
                break;
            }
            let elapsed = start_time.elapsed().as_secs();
            tracing::info!(
                "Heartbeat: Backend is healthy. Uptime: {}s.",
                elapsed
            );
        }
    });

    // Spawn boot in background so we can show progress updates
    let boot_handle = tokio::spawn(async move {
        match boot_manager.boot().await {
            Ok((_, _, _, router, api_port)) => {
                println!("  \x1b[36m⟳\x1b[0m  \x1b[2m[7/8] Starting Axum web server on port {}...\x1b[0m", api_port);
                let addr = format!("127.0.0.1:{api_port}");
                let listener = tokio::net::TcpListener::bind(&addr).await?;

                let url = format!("http://{addr}");
                
                status!("success", format!("Server ready at {}", url));
                server_ready_clone.notify_one();

                // Open browser automatically if not skipped
                if !skip_browser {
                    tokio::spawn(async move {
                        println!("  \x1b[36m⟳\x1b[0m  \x1b[2m[8/8] Launching frontend user interface in browser...\x1b[0m");
                        tokio::time::sleep(tokio::time::Duration::from_millis(600)).await;
                        let _ = webbrowser::open(&url);
                    });
                }

                axum::serve(listener, router).await?;
                is_running_clone.store(false, Ordering::Relaxed);
                Ok::<_, anyhow::Error>(())
            }
            Err(e) => {
                status!("error", format!("Boot failed: {}", e));
                is_running_clone.store(false, Ordering::Relaxed);
                Err(e)
            }
        }
    });

    // Wait for server to be ready (simple loop — bash script provides the rich UI)
    loop {
        tokio::select! {
            _ = server_ready.notified() => {
                break;
            }
            _ = tokio::time::sleep(tokio::time::Duration::from_millis(200)) => {
                if !is_running.load(Ordering::Relaxed) {
                    break;
                }
            }
        }
    }

    // Wait for the boot handle to complete
    match boot_handle.await {
        Ok(Ok(())) => {
            status!("ok", "RIGEL — MK-I shut down gracefully");
        }
        Ok(Err(e)) => {
            status!("error", format!("RIGEL — MK-I exited with error: {}", e));
            return Err(e);
        }
        Err(e) => {
            status!("error", format!("RIGEL — MK-I task panicked: {}", e));
            return Err(anyhow::anyhow!("{}", e));
        }
    }

    Ok(())
}

fn run_startup_self_test(project_root: &std::path::Path) -> Result<()> {
    // 1. App Root validation
    if !project_root.exists() {
        return Err(anyhow::anyhow!("Application root directory does not exist: {:?}", project_root));
    }
    
    // 2. Port availability check
    let test_port = core_lib::portable::find_available_port(8080);
    if test_port == 0 {
        return Err(anyhow::anyhow!("Port binding test failed: no available ports found starting at 8080. Check firewall or local process locks."));
    }

    // 3. Runtime binaries validation
    let server_bin = match mark5_ai::llama_paths::resolve_llama_server() {
        Some(path) => path,
        None => {
            return Err(anyhow::anyhow!(
                "Required runtime binary 'llama-server' (or llama-server.exe) is missing!\n\
                 Please place it in 'runtime/bin/' or run scripts/stage_runtime.sh to set it up."
            ));
        }
    };
    if !server_bin.exists() {
        return Err(anyhow::anyhow!("Staged llama-server path resolved but binary file is missing at: {:?}", server_bin));
    }
    
    // On Unix, check that the binary is executable
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = std::fs::metadata(&server_bin)?;
        let mode = metadata.mode();
        if mode & 0o111 == 0 {
            return Err(anyhow::anyhow!(
                "llama-server binary at {:?} is not executable.\n\
                 Suggested Fix: run 'chmod +x {:?}' to restore execution permissions.",
                server_bin, server_bin
            ));
        }
    }

    Ok(())
}
