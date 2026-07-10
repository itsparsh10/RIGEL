
use anyhow::{Result, anyhow};
use rusqlite::{params, Connection};
use std::path::PathBuf;
use chrono::{DateTime, Utc};
use serde::{Serialize, Deserialize};
use parking_lot::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub id: String,
    pub content: String,
    pub embedding: Option<Vec<f32>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: String,
    pub session_id: String,
    pub summary: String,
    pub embedding: Option<Vec<f32>>,
    pub created_at: DateTime<Utc>,
}

pub struct MemoryDb {
    conn: Mutex<Connection>,
}

impl MemoryDb {
    pub fn new(data_dir: PathBuf) -> Result<Self> {
        let db_path = data_dir.join("memory.db");
        let conn = Connection::open(db_path)?;
        let _ = conn.execute("PRAGMA journal_mode=WAL;", []);
        Self::initialize_tables(&conn)?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn initialize_tables(conn: &Connection) -> Result<()> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS memories (
                id TEXT PRIMARY KEY,
                content TEXT NOT NULL,
                embedding BLOB,
                importance REAL NOT NULL DEFAULT 0.5,
                embedding_model TEXT DEFAULT 'fastembed',
                embedding_version TEXT DEFAULT '1',
                embedding_dimension INTEGER DEFAULT 0,
                source TEXT DEFAULT 'pattern',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
            [],
        )?;

        // Add columns for existing databases (safe to call multiple times)
        let _ = conn.execute("ALTER TABLE memories ADD COLUMN importance REAL NOT NULL DEFAULT 0.5", []);
        let _ = conn.execute("ALTER TABLE memories ADD COLUMN embedding_model TEXT DEFAULT 'fastembed'", []);
        let _ = conn.execute("ALTER TABLE memories ADD COLUMN embedding_version TEXT DEFAULT '1'", []);
        let _ = conn.execute("ALTER TABLE memories ADD COLUMN embedding_dimension INTEGER DEFAULT 0", []);
        let _ = conn.execute("ALTER TABLE memories ADD COLUMN source TEXT DEFAULT 'pattern'", []);

        conn.execute(
            "CREATE TABLE IF NOT EXISTS session_summaries (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                summary TEXT NOT NULL,
                embedding BLOB,
                created_at TEXT NOT NULL
            )",
            [],
        )?;

        Ok(())
    }

    pub fn add_memory(&self, content: String, embedding: Option<Vec<f32>>) -> Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now();
        let conn = self.conn.lock();
        let embedding_dim = embedding.as_ref().map(|e| e.len() as i64).unwrap_or(0);
        
        conn.execute(
            "INSERT INTO memories (id, content, embedding, importance, embedding_dimension, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                content,
                embedding.map(|e| bincode::serialize(&e).unwrap()),
                0.5, // default importance (caller should update if needed)
                embedding_dim,
                now.to_rfc3339(),
                now.to_rfc3339(),
            ],
        )?;

        Ok(id)
    }

    pub fn add_memory_with_importance(
        &self,
        content: String,
        embedding: Option<Vec<f32>>,
        importance: f32,
        source: &str,
    ) -> Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now();
        let conn = self.conn.lock();
        let embedding_dim = embedding.as_ref().map(|e| e.len() as i64).unwrap_or(0);
        
        conn.execute(
            "INSERT INTO memories (id, content, embedding, importance, embedding_dimension, source, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                content,
                embedding.map(|e| bincode::serialize(&e).unwrap()),
                importance,
                embedding_dim,
                source,
                now.to_rfc3339(),
                now.to_rfc3339(),
            ],
        )?;

        Ok(id)
    }

    pub fn update_memory_importance(&self, id: &str, importance: f32) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE memories SET importance = ?1 WHERE id = ?2",
            params![importance, id],
        )?;
        Ok(())
    }

    pub fn get_all_memories(&self) -> Result<Vec<Memory>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare("SELECT id, content, embedding, created_at, updated_at FROM memories ORDER BY created_at DESC")?;
        
        let memories = stmt.query_map([], |row| {
            let embedding_blob: Option<Vec<u8>> = row.get(2)?;
            let embedding = embedding_blob.map(|b| bincode::deserialize(&b).unwrap());
            let created_at_str: String = row.get(3)?;
            let updated_at_str: String = row.get(4)?;
            
            let created_at = DateTime::parse_from_rfc3339(&created_at_str)
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(
                    3,
                    rusqlite::types::Type::Text,
                    Box::new(e)
                ))?
                .with_timezone(&Utc);
            let updated_at = DateTime::parse_from_rfc3339(&updated_at_str)
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(
                    4,
                    rusqlite::types::Type::Text,
                    Box::new(e)
                ))?
                .with_timezone(&Utc);
            
            Ok(Memory {
                id: row.get(0)?,
                content: row.get(1)?,
                embedding,
                created_at,
                updated_at,
            })
        })?;

        memories.collect::<Result<Vec<_>, _>>().map_err(|e| anyhow!(e))
    }

    pub fn add_session_summary(&self, session_id: String, summary: String, embedding: Option<Vec<f32>>) -> Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now();
        let conn = self.conn.lock();
        
        conn.execute(
            "INSERT INTO session_summaries (id, session_id, summary, embedding, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                session_id,
                summary,
                embedding.map(|e| bincode::serialize(&e).unwrap()),
                now.to_rfc3339(),
            ],
        )?;

        Ok(id)
    }

    pub fn get_all_summaries(&self) -> Result<Vec<SessionSummary>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare("SELECT id, session_id, summary, embedding, created_at FROM session_summaries ORDER BY created_at DESC")?;
        
        let summaries = stmt.query_map([], |row| {
            let embedding_blob: Option<Vec<u8>> = row.get(3)?;
            let embedding = embedding_blob.map(|b| bincode::deserialize(&b).unwrap());
            let created_at_str: String = row.get(4)?;
            
            let created_at = DateTime::parse_from_rfc3339(&created_at_str)
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(
                    4,
                    rusqlite::types::Type::Text,
                    Box::new(e)
                ))?
                .with_timezone(&Utc);
            
            Ok(SessionSummary {
                id: row.get(0)?,
                session_id: row.get(1)?,
                summary: row.get(2)?,
                embedding,
                created_at,
            })
        })?;

        summaries.collect::<Result<Vec<_>, _>>().map_err(|e| anyhow!(e))
    }

    pub fn delete_all_memories(&self) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM memories", [])?;
        conn.execute("DELETE FROM session_summaries", [])?;
        Ok(())
    }

    pub fn update_memory(&self, id: &str, content: String, embedding: Option<Vec<f32>>) -> Result<()> {
        let now = Utc::now();
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE memories SET content = ?1, embedding = ?2, updated_at = ?3 WHERE id = ?4",
            params![
                content,
                embedding.map(|e| bincode::serialize(&e).unwrap()),
                now.to_rfc3339(),
                id,
            ],
        )?;
        Ok(())
    }

    pub fn delete_memory(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM memories WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn delete_summary(&self, id: &str) -> Result<()> {
        let conn = self.conn.lock();
        conn.execute("DELETE FROM session_summaries WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_memory_count(&self) -> Result<usize> {
        let conn = self.conn.lock();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM memories", [], |row| row.get(0))?;
        Ok(count as usize)
    }

    pub fn get_summary_count(&self) -> Result<usize> {
        let conn = self.conn.lock();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM session_summaries", [], |row| row.get(0))?;
        Ok(count as usize)
    }
}
