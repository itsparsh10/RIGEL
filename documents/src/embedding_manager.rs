use anyhow::Result;
use std::sync::Arc;
use crate::embedding_model::LocalEmbeddingModel;
use crate::vector_store::VectorStore;
use crate::metadata::{Chunk, ChunkMetadata, Document, DocumentMetadata, Embedding};
use crate::chunker::Chunker;
use std::path::PathBuf;

pub struct EmbeddingManager {
    model: Arc<LocalEmbeddingModel>,
    store: Arc<VectorStore>,
}

impl EmbeddingManager {
    pub fn new(data_dir: PathBuf) -> Result<Self> {
        let store = VectorStore::new(data_dir)?;
        let model = LocalEmbeddingModel::new()?;

        Ok(Self {
            model: Arc::new(model),
            store: Arc::new(store),
        })
    }

    pub fn get_model(&self) -> Arc<LocalEmbeddingModel> {
        self.model.clone()
    }

    pub fn get_store(&self) -> Arc<VectorStore> {
        self.store.clone()
    }

    pub fn process_document(&self, doc_id: &str, metadata: &DocumentMetadata, text: &str) -> Result<()> {
        let doc = crate::metadata::Document {
            id: doc_id.to_string(),
            metadata: metadata.clone(),
        };
        self.store.save_document(&doc)?;

        // 2. Chunk text
        // Roughly 500 tokens -> ~2000 chars, with 200 overlap
        let chunk_texts = Chunker::chunk_text(text, 2000, 200);
        let total_chunks = chunk_texts.len();

        if total_chunks == 0 {
            return Ok(());
        }

        // 3. Generate ALL embeddings in ONE BATCH call instead of one at a time.
        //    This is the #1 performance optimization: fastembed's embed_batch() is
        //    dramatically faster than n sequential embed_single() calls because
        //    the model weights stay in cache and inference is parallelized.
        let chunk_texts_clone: Vec<String> = chunk_texts.clone();
        let vectors = self.model.embed_batch(chunk_texts_clone)?;

        // 4. Save chunks and their pre-computed embeddings
        for (i, (c_text, vector)) in chunk_texts.into_iter().zip(vectors.into_iter()).enumerate() {
            let chunk_id = format!("{}_{}", doc_id, i);
            let chunk = Chunk {
                id: chunk_id.clone(),
                document_id: doc_id.to_string(),
                text: c_text,
                metadata: ChunkMetadata {
                    chunk_number: i,
                    page_number: None, // Could be extracted if PDF parsed pages
                },
            };
            self.store.save_chunk(&chunk)?;

            // Save embedding (vector already computed in batch above)
            let embedding = Embedding {
                chunk_id,
                vector,
            };
            self.store.save_embedding(&embedding)?;
        }

        Ok(())
    }

    pub fn get_documents(&self) -> Result<Vec<Document>> {
        self.store.get_documents()
    }

    pub fn delete_document(&self, doc_id: &str) -> Result<()> {
        self.store.delete_document(doc_id)
    }

    pub fn register_file_metadata(&self, doc_id: &str, metadata: &DocumentMetadata) -> Result<()> {
        let doc = Document {
            id: doc_id.to_string(),
            metadata: metadata.clone(),
        };
        self.store.save_document(&doc)
    }
}
