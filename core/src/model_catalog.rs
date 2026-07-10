use anyhow::Result;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use mark5_ai::model::ModelManager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogModel {
    pub id: String,
    pub name: String,
    pub description: String,
    pub size_label: String,
    pub filename: String,
    pub url: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadStatus {
    pub id: String,
    pub status: String,
    pub progress: f32,
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub error: Option<String>,
}

pub struct ModelDownloadManager {
    models_dir: PathBuf,
    jobs: Mutex<HashMap<String, DownloadStatus>>,
}

impl ModelDownloadManager {
    pub fn new(models_dir: PathBuf) -> Self {
        Self {
            models_dir,
            jobs: Mutex::new(HashMap::new()),
        }
    }

    pub fn catalog(&self) -> Vec<CatalogModel> {
        crate::models_catalog_data::catalog_entries()
    }

    pub fn get_status(&self, id: &str) -> Option<DownloadStatus> {
        self.jobs.lock().get(id).cloned()
    }

    pub fn all_statuses(&self) -> Vec<DownloadStatus> {
        self.jobs.lock().values().cloned().collect()
    }

    pub fn is_installed(&self, filename: &str) -> bool {
        self.models_dir.join(filename).exists()
    }

    pub fn start_download(
        self: Arc<Self>,
        entry: CatalogModel,
        model_manager: Arc<ModelManager>,
        models_dir: PathBuf,
    ) {
        let id = entry.id.clone();
        {
            let mut jobs = self.jobs.lock();
            jobs.insert(
                id.clone(),
                DownloadStatus {
                    id: id.clone(),
                    status: "downloading".to_string(),
                    progress: 0.0,
                    bytes_downloaded: 0,
                    total_bytes: None,
                    error: None,
                },
            );
        }

        let dest = self.models_dir.join(&entry.filename);
        let partial = self.models_dir.join(format!("{}.partial", entry.filename));
        let url = entry.url.clone();
        let mgr = self.clone();

        tokio::spawn(async move {
            let result = download_file(&url, &partial, &dest, |downloaded, total| {
                let progress = if let Some(t) = total {
                    if t > 0 {
                        (downloaded as f32 / t as f32) * 100.0
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                let mut jobs = mgr.jobs.lock();
                if let Some(job) = jobs.get_mut(&id) {
                    if job.status == "cancelled" {
                        return false;
                    }
                    job.bytes_downloaded = downloaded;
                    job.total_bytes = total;
                    job.progress = progress;
                    true
                } else {
                    false
                }
            })
            .await;

            let download_ok = {
                let mut jobs = mgr.jobs.lock();
                let job = jobs.entry(id.clone()).or_insert(DownloadStatus {
                    id: id.clone(),
                    status: "idle".to_string(),
                    progress: 0.0,
                    bytes_downloaded: 0,
                    total_bytes: None,
                    error: None,
                });

                match result {
                    Ok(_) => {
                        job.status = "complete".to_string();
                        job.progress = 100.0;
                        true
                    }
                    Err(e) => {
                        let is_cancel = e.to_string().contains("Download cancelled");
                        if is_cancel {
                            job.status = "cancelled".to_string();
                        } else {
                            job.status = "error".to_string();
                            job.error = Some(e.to_string());
                        }
                        let _ = std::fs::remove_file(&partial);
                        if is_cancel {
                            jobs.remove(&id);
                        }
                        false
                    }
                }
            };

            if download_ok {
                let _ = model_manager.scan_models(&models_dir).await;
            }
        });
    }

    pub fn cancel_download(&self, id: &str) {
        let mut jobs = self.jobs.lock();
        if let Some(job) = jobs.get_mut(id) {
            job.status = "cancelled".to_string();
        }
    }

    pub async fn delete_model(&self, id: &str, model_manager: Arc<ModelManager>) -> Result<()> {
        if let Some(entry) = self.catalog().into_iter().find(|m| m.id == id) {
            let dest = self.models_dir.join(&entry.filename);
            let partial = self.models_dir.join(format!("{}.partial", entry.filename));
            
            // Unload if active
            if let Some(active) = model_manager.get_active_model() {
                if active.name == entry.name {
                    model_manager.deactivate_model();
                }
            }

            if dest.exists() {
                std::fs::remove_file(dest)?;
            }
            if partial.exists() {
                std::fs::remove_file(partial)?;
            }
            
            // Remove from jobs
            {
                let mut jobs = self.jobs.lock();
                jobs.remove(id);
            }
            
            let _ = model_manager.scan_models(&self.models_dir).await;
            Ok(())
        } else {
            Err(anyhow::anyhow!("Model not found in catalog"))
        }
    }
}

async fn download_file<F>(
    url: &str,
    partial: &PathBuf,
    dest: &PathBuf,
    mut on_progress: F,
) -> Result<()>
where
    F: FnMut(u64, Option<u64>) -> bool + Send,
{
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let client = reqwest::Client::new();
    let mut resume_from = 0u64;
    if partial.exists() {
        resume_from = std::fs::metadata(partial)?.len();
    }

    let mut request = client.get(url);
    if resume_from > 0 {
        request = request.header("Range", format!("bytes={resume_from}-"));
    }

    let response = request.send().await?;
    if !response.status().is_success() && response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        anyhow::bail!("Download failed: HTTP {}", response.status());
    }

    let total = response
        .content_length()
        .map(|t| t + resume_from)
        .or_else(|| {
            response
                .headers()
                .get(reqwest::header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.split('/').nth(1))
                .and_then(|s| s.parse().ok())
        });

    use std::io::Write;
    let mut file = if resume_from > 0 {
        std::fs::OpenOptions::new().append(true).open(partial)?
    } else {
        std::fs::File::create(partial)?
    };

    let mut downloaded = resume_from;
    if !on_progress(downloaded, total) {
        anyhow::bail!("Download cancelled");
    }

    let mut stream = response.bytes_stream();
    use futures::StreamExt;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk)?;
        downloaded += chunk.len() as u64;
        if !on_progress(downloaded, total) {
            anyhow::bail!("Download cancelled");
        }
    }
    drop(file);

    if dest.exists() {
        std::fs::remove_file(dest)?;
    }
    std::fs::rename(partial, dest)?;
    Ok(())
}
