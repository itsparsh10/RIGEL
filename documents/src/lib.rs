pub mod api;
pub mod chunker;
pub mod document_manager;
pub mod embedding_manager;
pub mod embedding_model;
pub mod file_parser;
pub mod metadata;
pub mod processing_tracker;
pub mod upload_store;
pub mod vector_store;
pub mod cache;
pub mod metadata_filter;
pub mod query_embedder;
pub mod reranker;
pub mod similarity_search;
pub mod retrieval_manager;

use anyhow::Result;
use std::path::PathBuf;
use std::sync::Arc;

pub struct DocumentEngine {
    pub document_manager: Arc<document_manager::DocumentManager>,
    pub retrieval_manager: Arc<retrieval_manager::RetrievalManager>,
}

impl DocumentEngine {
    pub fn new(data_dir: PathBuf, uploads_dir: PathBuf) -> Result<Self> {
        let doc_manager = Arc::new(document_manager::DocumentManager::new(data_dir, uploads_dir)?);
        let model = doc_manager.get_embedding_manager().get_model();
        let store = doc_manager.get_embedding_manager().get_store();
        
        let retrieval_mgr = Arc::new(retrieval_manager::RetrievalManager::new(model, store));
        
        Ok(Self {
            document_manager: doc_manager,
            retrieval_manager: retrieval_mgr,
        })
    }

    pub fn get_model(&self) -> Arc<embedding_model::LocalEmbeddingModel> {
        self.document_manager.get_embedding_manager().get_model()
    }

    pub fn get_store(&self) -> Arc<vector_store::VectorStore> {
        self.document_manager.get_embedding_manager().get_store()
    }
}
