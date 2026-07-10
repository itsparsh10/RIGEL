use anyhow::Result;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use super::metadata::{Chunk, Document, DocumentMetadata, Embedding};
use crate::metadata_filter::MetadataFilter;

pub struct VectorStore {
    conn: Arc<Mutex<Connection>>,
}

impl VectorStore {
    pub fn new(data_dir: PathBuf) -> Result<Self> {
        if !data_dir.exists() {
            std::fs::create_dir_all(&data_dir)?;
        }
        
        let db_path = data_dir.join("embeddings.db");
        let conn = Connection::open(db_path)?;
        
        let _ = conn.execute("PRAGMA journal_mode=WAL;", []);
        conn.execute("PRAGMA foreign_keys = ON;", [])?;
        
        Self::create_tables(&conn)?;
        Self::create_indexes(&conn)?;
        Self::migrate(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn create_tables(conn: &Connection) -> Result<()> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS embedding_documents (
                id TEXT PRIMARY KEY,
                filename TEXT NOT NULL,
                project_id TEXT NOT NULL,
                created_at TEXT NOT NULL
            )",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS embedding_chunks (
                id TEXT PRIMARY KEY,
                document_id TEXT NOT NULL,
                chunk_number INTEGER NOT NULL,
                page_number INTEGER,
                text TEXT NOT NULL,
                FOREIGN KEY (document_id) REFERENCES embedding_documents(id) ON DELETE CASCADE
            )",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS embeddings (
                chunk_id TEXT PRIMARY KEY,
                vector TEXT NOT NULL,
                FOREIGN KEY (chunk_id) REFERENCES embedding_chunks(id) ON DELETE CASCADE
            )",
            [],
        )?;

        Ok(())
    }

    /// Create performance indexes on frequently queried columns.
    /// Without these, every search does a full table scan on embeddings,
    /// chunks, and documents — which is catastrophically slow for >100 chunks.
    fn create_indexes(conn: &Connection) -> Result<()> {
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_chunks_document_id ON embedding_chunks(document_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_embeddings_chunk_id ON embeddings(chunk_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_documents_project_id ON embedding_documents(project_id)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_documents_filename ON embedding_documents(filename)",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_documents_created_at ON embedding_documents(created_at)",
            [],
        )?;
        Ok(())
    }

    fn migrate(conn: &Connection) -> Result<()> {
        let _ = conn.execute("ALTER TABLE embedding_documents ADD COLUMN file_type TEXT DEFAULT ''", []);
        let _ = conn.execute("ALTER TABLE embedding_documents ADD COLUMN file_size INTEGER DEFAULT 0", []);
        let _ = conn.execute("ALTER TABLE embedding_documents ADD COLUMN stored_path TEXT DEFAULT ''", []);
        Ok(())
    }

    pub fn save_document(&self, doc: &Document) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO embedding_documents (id, filename, project_id, created_at, file_type, file_size, stored_path) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                doc.id,
                doc.metadata.filename,
                doc.metadata.project_id,
                doc.metadata.created_at,
                doc.metadata.file_type,
                doc.metadata.file_size as i64,
                doc.metadata.stored_path,
            ],
        )?;
        Ok(())
    }

    pub fn save_chunk(&self, chunk: &Chunk) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO embedding_chunks (id, document_id, chunk_number, page_number, text) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                chunk.id,
                chunk.document_id,
                chunk.metadata.chunk_number,
                chunk.metadata.page_number,
                chunk.text,
            ],
        )?;
        Ok(())
    }

    pub fn save_embedding(&self, embedding: &Embedding) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        // Use bincode for fast binary serialization instead of JSON.
        // JSON serialization of 384-dim f32 vectors produces ~8KB per vector
        // vs ~1.5KB for bincode — and parsing is ~10x faster.
        let vector_blob = bincode::serialize(&embedding.vector)?;
        conn.execute(
            "INSERT INTO embeddings (chunk_id, vector) VALUES (?1, ?2)",
            params![
                embedding.chunk_id,
                vector_blob,
            ],
        )?;
        Ok(())
    }

    pub fn get_documents(&self) -> Result<Vec<Document>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, filename, project_id, created_at, file_type, file_size, stored_path FROM embedding_documents ORDER BY created_at DESC"
        )?;
        
        let docs = stmt.query_map([], |row| {
            Ok(Document {
                id: row.get(0)?,
                metadata: DocumentMetadata {
                    filename: row.get(1)?,
                    project_id: row.get(2)?,
                    created_at: row.get(3)?,
                    file_type: row.get::<_, String>(4).unwrap_or_default(),
                    file_size: row.get::<_, i64>(5).unwrap_or(0) as usize,
                    stored_path: row.get::<_, String>(6).unwrap_or_default(),
                },
            })
        })?
        .filter_map(Result::ok)
        .collect();

        Ok(docs)
    }

    pub fn get_stored_path(&self, doc_id: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT stored_path FROM embedding_documents WHERE id = ?1")?;
        let mut rows = stmt.query(params![doc_id])?;
        if let Some(row) = rows.next()? {
            let path: String = row.get(0)?;
            if path.is_empty() { Ok(None) } else { Ok(Some(path)) }
        } else {
            Ok(None)
        }
    }

    pub fn delete_document(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        // foreign keys cascade will delete chunks and embeddings
        conn.execute("DELETE FROM embedding_documents WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_all_documents(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM embedding_documents", params![])?;
        conn.execute("DELETE FROM embedding_chunks", params![])?;
        conn.execute("DELETE FROM embeddings", params![])?;
        Ok(())
    }

    pub fn get_counts(&self) -> Result<(usize, usize)> {
        let conn = self.conn.lock().unwrap();
        let docs: usize = conn.query_row("SELECT COUNT(*) FROM embedding_documents", [], |row| row.get(0))?;
        let embeddings: usize = conn.query_row("SELECT COUNT(*) FROM embeddings", [], |row| row.get(0))?;
        Ok((docs, embeddings))
    }

    pub fn document_exists(&self, doc_id: &str) -> Result<bool> {
        let conn = self.conn.lock().unwrap();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM embedding_documents WHERE id = ?1",
            params![doc_id],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn get_document_filename(&self, doc_id: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT filename FROM embedding_documents WHERE id = ?1")?;
        let mut rows = stmt.query(params![doc_id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    pub fn find_document_id_by_filename(&self, filename: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id FROM embedding_documents WHERE filename = ?1 ORDER BY created_at DESC LIMIT 1",
        )?;
        let mut rows = stmt.query(params![filename])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    pub fn get_document_text(&self, doc_id: &str) -> Result<String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT text FROM embedding_chunks WHERE document_id = ?1 ORDER BY chunk_number ASC",
        )?;
        let chunks = stmt
            .query_map(params![doc_id], |row| row.get::<_, String>(0))?
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        Ok(chunks.join("\n\n"))
    }
}

pub struct SearchResult {
    pub chunk_id: String,
    pub document_id: String,
    pub text: String,
    pub vector: Vec<f32>,
    pub filename: String,
    pub project_id: String,
}

impl VectorStore {
    /// Get ALL embeddings with metadata (full scan — use get_filtered_embeddings instead for queries).
    pub fn get_all_embeddings_with_metadata(&self) -> Result<Vec<SearchResult>> {
        self.get_filtered_embeddings(None, 0)
    }

    /// Fetch embeddings with optional SQL-level filter and row limit.
    /// Pushes MetadataFilter conditions into the SQL WHERE clause so the database
    /// does the heavy lifting instead of loading everything into Rust memory.
    pub fn get_filtered_embeddings(
        &self,
        filter: Option<&MetadataFilter>,
        max_rows: usize,
    ) -> Result<Vec<SearchResult>> {
        let conn = self.conn.lock().unwrap();

        let mut sql = String::from(
            "SELECT e.chunk_id, c.document_id, c.text, e.vector, d.filename, d.project_id
             FROM embeddings e
             JOIN embedding_chunks c ON e.chunk_id = c.id
             JOIN embedding_documents d ON c.document_id = d.id"
        );

        // Build WHERE clause from filter — pushes filtering to SQLite instead of in-memory
        let mut where_clauses: Vec<String> = Vec::new();
        let mut param_values: Vec<String> = Vec::new();

        if let Some(f) = filter {
            if let Some(ref did) = f.document_id {
                where_clauses.push(format!("c.document_id = ?{}", param_values.len() + 1));
                param_values.push(did.clone());
            }
            if let Some(ref pid) = f.project_id {
                where_clauses.push(format!("d.project_id = ?{}", param_values.len() + 1));
                param_values.push(pid.clone());
            }
            if let Some(ref fnme) = f.filename {
                where_clauses.push(format!("d.filename = ?{}", param_values.len() + 1));
                param_values.push(fnme.clone());
            }
            if let Some(ref ftype) = f.file_type {
                where_clauses.push(format!("d.filename LIKE ?{}", param_values.len() + 1));
                param_values.push(format!("%{}", ftype));
            }
        }

        if !where_clauses.is_empty() {
            sql.push_str(&format!(" WHERE {}", where_clauses.join(" AND ")));
        }

        // Add ORDER BY to ensure deterministic results
        sql.push_str(" ORDER BY c.chunk_number ASC");

        if max_rows > 0 {
            sql.push_str(&format!(" LIMIT {}", max_rows));
        }

        let mut stmt = conn.prepare(&sql)?;

        // Collect all rows into Vec first to avoid closure-type incompatibility
        // between the empty-params and non-empty-params paths.
        let mut all_results: Vec<SearchResult> = Vec::new();

        if param_values.is_empty() {
            let rows = stmt.query_map([], map_search_result)?;
            for row in rows.flatten() {
                all_results.push(row);
            }
        } else {
            let params_refs: Vec<&dyn rusqlite::types::ToSql> = param_values
                .iter()
                .map(|v| v as &dyn rusqlite::types::ToSql)
                .collect();
            let rows = stmt.query_map(params_refs.as_slice(), map_search_result)?;
            for row in rows.flatten() {
                all_results.push(row);
            }
        }

        Ok(all_results)
    }
}

/// Helper to map a SQL row to a SearchResult (shared between query variants).
/// Map a SQL row to a SearchResult with backward-compatible vector deserialization.
///
/// Starting with bincode format (faster), but falls back to JSON for existing
/// databases that were created before the bincode migration.
fn map_search_result(row: &rusqlite::Row<'_>) -> rusqlite::Result<SearchResult> {
    let vector_blob: Vec<u8> = row.get(3)?;
    let vector: Vec<f32> = bincode::deserialize(&vector_blob)
        .or_else(|_| serde_json::from_slice(&vector_blob))
        .unwrap_or_default();

    Ok(SearchResult {
        chunk_id: row.get(0)?,
        document_id: row.get(1)?,
        text: row.get(2)?,
        vector,
        filename: row.get(4)?,
        project_id: row.get(5)?,
    })
}
