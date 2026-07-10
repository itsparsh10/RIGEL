use mark5_system::config::InferenceConfig;
use mark5_system::events::{Event, EventBus, ModelState};
use crate::llama_paths::resolve_llama_server;
use crate::model::ModelManager;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Instant;
use tokio::sync::Mutex;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: Value,
}

#[derive(Debug, Serialize)]
struct LlamaChatRequest {
    messages: Vec<ChatMessage>,
    stream: bool,
    n_predict: u32,
    temperature: f32,
    top_p: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    repeat_penalty: Option<f32>,
}

fn chat_params() -> (u32, f32, f32, f32) {
    (2048, 0.65, 0.9, 1.18)
}

#[derive(Debug, Deserialize)]
struct LlamaChatResponse {
    choices: Vec<LlamaChoice>,
}

#[derive(Debug, Deserialize)]
struct LlamaChoice {
    message: LlamaMessage,
}

#[derive(Debug, Deserialize)]
struct LlamaMessage {
    content: String,
}

pub struct InferenceEngine {
    config: InferenceConfig,
    model_manager: Arc<ModelManager>,
    event_bus: Arc<EventBus>,
    server_process: Arc<Mutex<Option<tokio::process::Child>>>,
    reqwest_client: reqwest::Client,
    server_port: AtomicU16,
}

impl InferenceEngine {
    pub fn new(
        config: InferenceConfig,
        model_manager: Arc<ModelManager>,
        event_bus: Arc<EventBus>,
    ) -> Self {
        let server_port = AtomicU16::new(config.server_port);
        InferenceEngine {
            config,
            model_manager,
            event_bus,
            server_process: Arc::new(Mutex::new(None)),
            reqwest_client: reqwest::Client::new(),
            server_port,
        }
    }

    fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.server_port.load(Ordering::Relaxed))
    }

    async fn health_check(&self) -> Result<()> {
        let url = format!("{}/health", self.base_url());
        let resp = self
            .reqwest_client
            .get(&url)
            .timeout(std::time::Duration::from_secs(2))
            .send()
            .await
            .context("llama-server health check failed")?;
        if resp.status().is_success() {
            Ok(())
        } else {
            Err(anyhow::anyhow!("llama-server unhealthy: {}", resp.status()))
        }
    }

    /// Kill orphaned llama-server processes left on our port from a previous run.
    fn kill_stale_port_listeners(port: u16) {
        #[cfg(unix)]
        {
            let output = std::process::Command::new("lsof")
                .args(["-ti", &format!(":{port}")])
                .output()
                .or_else(|_| {
                    std::process::Command::new("/usr/sbin/lsof")
                        .args(["-ti", &format!(":{port}")])
                        .output()
                });

            let Ok(output) = output else {
                tracing::error!("Failed to execute lsof/usr/sbin/lsof to find processes on port {}", port);
                return;
            };

            let pids = String::from_utf8_lossy(&output.stdout);
            for pid in pids.lines().map(str::trim).filter(|s| !s.is_empty()) {
                tracing::warn!("Killing stale process {} on port {}", pid, port);
                let _ = std::process::Command::new("kill")
                    .args(["-9", pid])
                    .status()
                    .or_else(|_| {
                        std::process::Command::new("/bin/kill")
                            .args(["-9", pid])
                            .status()
                    });
            }
        }
    }

    pub async fn load_model_by_name(&self, model_name: &str) -> Result<()> {
        let models = self.model_manager.list_models();

        let model = models
            .iter()
            .find(|m| m.name == model_name)
            .context("Model not found")?;

        self.load_model(&model.id).await
    }

    pub async fn load_model(&self, model_id: &str) -> Result<()> {
        let model = self.model_manager.get_model(model_id).context("Model not found")?;

        let current_port = self.server_port.load(Ordering::Relaxed);
        if model.state == ModelState::Ready || model.state == ModelState::Active {
            if self.health_check().await.is_ok() {
                tracing::info!("llama-server already running on port {}", current_port);
                return Ok(());
            }
            tracing::warn!("Model marked active but llama-server is down — restarting");
        }

        self.model_manager.update_model_state(model_id, ModelState::Loading);
        let start_time = Instant::now();

        let mut guard = self.server_process.lock().await;
        if let Some(mut child) = guard.take() {
            let _ = child.kill().await;
        }
        drop(guard);

        Self::kill_stale_port_listeners(current_port);

        // Wait up to 500ms using TcpListener to make sure the port has been released
        let mut port = current_port;
        let mut released = false;
        for _ in 0..10 {
            if std::net::TcpListener::bind(format!("127.0.0.1:{}", port)).is_ok() {
                released = true;
                break;
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
        }

        if !released {
            // Find an alternative free port
            if let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:0") {
                if let Ok(addr) = listener.local_addr() {
                    port = addr.port();
                    tracing::info!("Port {} is busy or in TIME_WAIT. Falling back to dynamic port {}.", current_port, port);
                }
            }
        }

        self.server_port.store(port, Ordering::Relaxed);

        let app_root = mark5_system::path_manager::app_root();
        let llama_server_bin = match resolve_llama_server() {
            Some(path) => path,
            None => {
                self.model_manager
                    .update_model_state(model_id, ModelState::Unloaded);
                return Err(anyhow::anyhow!(
                    "llama-server not found. Run scripts/stage_runtime.sh or scripts/build_release.sh"
                ));
            }
        };

        // Get the directory containing llama-server to set library search path
        let llama_server_dir = llama_server_bin.parent().unwrap_or(app_root);

        let port_str = port.to_string();
        let mut cmd = Command::new(&llama_server_bin);
        
        // IMPORTANT: Keep working directory as project root (not llama_server_dir)
        // so relative paths in config (e.g. model path) resolve correctly.
        // The directory is used only for library loading, not as CWD.
        
        // Set library path on macOS to find bundled .dylib files.
        // DYLD_FALLBACK_LIBRARY_PATH is safer than DYLD_LIBRARY_PATH because
        // it only applies as a fallback (SIP may strip DYLD_LIBRARY_PATH).
        #[cfg(target_os = "macos")]
        {
            cmd.env("DYLD_FALLBACK_LIBRARY_PATH", llama_server_dir);
        }
        
        // Use SO_REUSEADDR socket option to avoid TIME_WAIT issues
        // by pre-binding the port before llama-server does
        let _reuse_socket = std::net::TcpListener::bind(format!("127.0.0.1:{}", port))
            .ok()
            .and_then(|l| l.set_nonblocking(true).ok().map(|_| l));
        
        // Drop the socket immediately so llama-server can bind
        drop(_reuse_socket);
        
        let mut child = cmd
            .arg("-m")
            .arg(&model.path)
            .arg("-c")
            .arg(self.config.context_size.to_string())
            .arg("-ngl")
            .arg(self.config.num_gpu_layers.to_string())
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(&port_str)
            .spawn()
            .context("Failed to start llama-server")?;

        let mut healthy = false;
        // Try up to 120 times × 200ms = 24 seconds total
        for attempt in 0..120 {
            tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
            if self.health_check().await.is_ok() {
                healthy = true;
                break;
            }
            // Check if the child process is still alive
            match child.try_wait() {
                Ok(Some(status)) => {
                    tracing::error!(
                        "llama-server exited prematurely with status {} on attempt {}",
                        status, attempt + 1
                    );
                    break;
                }
                Ok(None) => {
                    // Still running, keep waiting
                    tracing::debug!("Waiting for llama-server (attempt {})", attempt + 1);
                }
                Err(e) => {
                    tracing::warn!("Error checking llama-server process: {}", e);
                }
            }
        }

        if !healthy {
            let _ = child.kill().await;
            // Wait briefly for the process to die
            let _ = child.wait().await;
            self.model_manager.update_model_state(model_id, ModelState::Unloaded);
            
            // Check if port is actually in use by another process
            let port_in_use = std::net::TcpListener::bind(format!("127.0.0.1:{}", port)).is_err();
            let reason = if port_in_use {
                format!("port {} is already in use by another process. Run: lsof -ti :{} | xargs kill -9", port, port)
            } else {
                format!("llama-server crashed or failed to bind to port {}. Check the logs above for details.", port)
            };
            
            return Err(anyhow::anyhow!(
                "Failed to start model '{}': {}",
                model.name,
                reason
            ));
        }

        let mut guard = self.server_process.lock().await;
        *guard = Some(child);
        drop(guard);

        let load_time_ms = start_time.elapsed().as_millis() as u64;

        self.model_manager.set_model_load_time(model_id, load_time_ms);
        self.model_manager.set_active_model(model_id);
        self.event_bus.publish(Event::ModelLoaded {
            model_id: model_id.to_string(),
        });

        tracing::info!(
            "llama-server ready on port {} ({})",
            port,
            model.name
        );

        Ok(())
    }

    pub async fn chat(&self, messages: Vec<ChatMessage>) -> Result<String> {
        self.health_check().await?;

        let (n_predict, temperature, top_p, repeat_penalty) = chat_params();
        let req = LlamaChatRequest {
            messages,
            stream: false,
            n_predict,
            temperature,
            top_p,
            repeat_penalty: Some(repeat_penalty),
        };

        let url = format!("{}/v1/chat/completions", self.base_url());
        let response = self
            .reqwest_client
            .post(&url)
            .json(&req)
            .send()
            .await
            .context("Failed to send chat request to llama-server")?;

        if !response.status().is_success() {
            let err_text = response.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!("llama-server error: {}", err_text));
        }

        let resp: LlamaChatResponse = response
            .json()
            .await
            .context("Failed to parse llama-server response")?;

        if let Some(choice) = resp.choices.first() {
            Ok(choice.message.content.clone())
        } else {
            Err(anyhow::anyhow!("No completion choices returned"))
        }
    }

    pub async fn chat_stream(&self, messages: Vec<ChatMessage>) -> Result<reqwest::Response> {
        self.health_check().await?;

        let (n_predict, temperature, top_p, repeat_penalty) = chat_params();
        let req = LlamaChatRequest {
            messages,
            stream: true,
            n_predict,
            temperature,
            top_p,
            repeat_penalty: Some(repeat_penalty),
        };

        let url = format!("{}/v1/chat/completions", self.base_url());
        let response = self
            .reqwest_client
            .post(&url)
            .json(&req)
            .send()
            .await
            .context("Failed to send chat stream request to llama-server")?;

        if !response.status().is_success() {
            let err_text = response.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!("llama-server error: {}", err_text));
        }

        Ok(response)
    }

    pub async fn unload_model(&self, model_id: &str) -> Result<()> {
        let mut guard = self.server_process.lock().await;
        if let Some(mut child) = guard.take() {
            let _ = child.kill().await;
        }
        drop(guard);

        let current_port = self.server_port.load(Ordering::Relaxed);
        Self::kill_stale_port_listeners(current_port);

        self.model_manager.update_model_state(model_id, ModelState::Evicting);
        self.model_manager.update_model_state(model_id, ModelState::Unloaded);
        self.event_bus.publish(Event::ModelUnloaded {
            model_id: model_id.to_string(),
        });
        Ok(())
    }
}

impl Drop for InferenceEngine {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.server_process.try_lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.start_kill();
            }
        }
    }
}
