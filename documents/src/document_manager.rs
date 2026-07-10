use anyhow::Result;
use std::sync::Arc;
use crate::embedding_manager::EmbeddingManager;
use crate::file_parser::FileParser;
use crate::metadata::DocumentMetadata;
use crate::processing_tracker::{ProcessingStatus, ProcessingTracker};
use crate::upload_store::{file_type_from_name, UploadStore};
use std::path::PathBuf;

pub struct DocumentManager {
    embedding_manager: Arc<EmbeddingManager>,
    tracker: ProcessingTracker,
    upload_store: UploadStore,
}

impl DocumentManager {
    pub fn new(data_dir: PathBuf, uploads_dir: PathBuf) -> Result<Self> {
        let embedding_manager = EmbeddingManager::new(data_dir)?;

        Ok(Self {
            embedding_manager: Arc::new(embedding_manager),
            tracker: ProcessingTracker::new(),
            upload_store: UploadStore::new(uploads_dir),
        })
    }

    pub fn tracker(&self) -> ProcessingTracker {
        self.tracker.clone()
    }

    pub fn upload_store(&self) -> &UploadStore {
        &self.upload_store
    }

    pub fn process_upload_sync(&self, filename: &str, content: &[u8]) -> Result<String> {
        let doc_id = self.start_upload_async(filename.to_string(), content.to_vec());
        for _ in 0..600 {
            match self.get_processing_status(&doc_id) {
                ProcessingStatus::Ready => return Ok(doc_id),
                ProcessingStatus::Error(e) => return Err(anyhow::anyhow!(e)),
                _ => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        Err(anyhow::anyhow!("Upload processing timed out"))
    }

    pub fn register_file_only(&self, filename: &str, content: &[u8]) -> Result<String> {
        let doc_id = uuid::Uuid::new_v4().to_string();
        let stored_path = self
            .upload_store
            .save_file(&doc_id, filename, content)?
            .to_string_lossy()
            .to_string();

        let metadata = DocumentMetadata {
            filename: filename.to_string(),
            created_at: chrono::Utc::now().to_rfc3339(),
            project_id: "uploads".to_string(),
            file_type: file_type_from_name(filename),
            file_size: content.len(),
            stored_path,
        };

        self.embedding_manager
            .register_file_metadata(&doc_id, &metadata)?;
        Ok(doc_id)
    }

    pub fn start_upload_async(&self, filename: String, content: Vec<u8>) -> String {
        let doc_id = uuid::Uuid::new_v4().to_string();
        self.tracker
            .set(&doc_id, ProcessingStatus::Processing);

        let manager = self.embedding_manager.clone();
        let tracker = self.tracker.clone();
        let upload_store = self.upload_store.uploads_dir().to_path_buf();
        let id = doc_id.clone();
        let fname = filename.clone();
        let file_size = content.len();

        let stored_path = match UploadStore::new(upload_store.clone()).save_file(&id, &fname, &content) {
            Ok(p) => p.to_string_lossy().to_string(),
            Err(e) => {
                tracing::error!("Failed to save upload {}: {}", fname, e);
                tracker.set(&id, ProcessingStatus::Error(e.to_string()));
                return id;
            }
        };

        // Use tokio::spawn for document processing so it integrates properly
        // with the async runtime. The sync CPU-bound work (parsing, chunking,
        // embedding) is wrapped in spawn_blocking to avoid blocking the
        // async event loop.
        //
        // Note: std::thread::spawn was used previously, which worked but
        // didn't integrate with tokio's cooperative scheduling.
        let rt = tokio::runtime::Handle::try_current();
        if let Ok(handle) = rt {
            handle.spawn_blocking(move || {
                let upload_store = UploadStore::new(upload_store);
                let result = (|| {
                    let text = FileParser::parse_content(&fname, &content)?;
                    let metadata = DocumentMetadata {
                        filename: fname.clone(),
                        created_at: chrono::Utc::now().to_rfc3339(),
                        project_id: "default".to_string(),
                        file_type: file_type_from_name(&fname),
                        file_size,
                        stored_path: stored_path.clone(),
                    };
                    manager.process_document(&id, &metadata, &text)?;
                    Ok::<(), anyhow::Error>(())
                })();

                match result {
                    Ok(_) => tracker.set(&id, ProcessingStatus::Ready),
                    Err(e) => {
                        tracing::error!("Async document processing failed for {}: {}", fname, e);
                        let _ = upload_store.delete_file(&stored_path);
                        tracker.set(&id, ProcessingStatus::Error(e.to_string()));
                    }
                }
            });
        } else {
            // Fallback: if no tokio runtime is available, use std::thread
            std::thread::spawn(move || {
                let upload_store = UploadStore::new(upload_store);
                let result = (|| {
                    let text = FileParser::parse_content(&fname, &content)?;
                    let metadata = DocumentMetadata {
                        filename: fname.clone(),
                        created_at: chrono::Utc::now().to_rfc3339(),
                        project_id: "default".to_string(),
                        file_type: file_type_from_name(&fname),
                        file_size,
                        stored_path: stored_path.clone(),
                    };
                    manager.process_document(&id, &metadata, &text)?;
                    Ok::<(), anyhow::Error>(())
                })();

                match result {
                    Ok(_) => tracker.set(&id, ProcessingStatus::Ready),
                    Err(e) => {
                        tracing::error!("Async document processing failed for {}: {}", fname, e);
                        let _ = upload_store.delete_file(&stored_path);
                        tracker.set(&id, ProcessingStatus::Error(e.to_string()));
                    }
                }
            });
        }

        doc_id
    }

    pub fn get_processing_status(&self, doc_id: &str) -> ProcessingStatus {
        if let Some(status) = self.tracker.get(doc_id) {
            return status;
        }
        if self
            .embedding_manager
            .get_store()
            .document_exists(doc_id)
            .unwrap_or(false)
        {
            ProcessingStatus::Ready
        } else {
            ProcessingStatus::Error("Document not found".to_string())
        }
    }

    pub fn get_document_text(&self, doc_id: &str) -> Result<String> {
        self.embedding_manager.get_store().get_document_text(doc_id)
    }

    pub fn clear_all(&self) -> Result<()> {
        self.embedding_manager.get_store().clear_all_documents()?;
        self.upload_store.clear_all()?;
        Ok(())
    }

    pub fn get_embedding_manager(&self) -> Arc<EmbeddingManager> {
        self.embedding_manager.clone()
    }

    pub fn delete_document(&self, doc_id: &str) -> Result<()> {
        if let Ok(Some(path)) = self.embedding_manager.get_store().get_stored_path(doc_id) {
            let _ = self.upload_store.delete_file(&path);
        }
        self.embedding_manager.delete_document(doc_id)
    }
}
