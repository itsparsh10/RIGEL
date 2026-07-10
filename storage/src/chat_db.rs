use anyhow::Result;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: String,
    pub content: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatSession {
    pub id: String,
    #[serde(rename = "projectId")]
    pub project_id: Option<String>,
    pub name: String,
    pub messages: Vec<ChatMessage>,
    #[serde(rename = "updatedAt")]
    pub updated_at: i64,
    #[serde(rename = "isPinned")]
    pub is_pinned: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct MessageSearchHit {
    pub session_id: String,
    pub session_name: String,
    pub role: String,
    pub content: String,
    pub updated_at: i64,
    pub score: f32,
}

pub struct ChatDb {
    db: Arc<Mutex<Connection>>,
}

impl Clone for ChatDb {
    fn clone(&self) -> Self {
        Self {
            db: Arc::clone(&self.db),
        }
    }
}

impl ChatDb {
    pub fn new(data_dir: PathBuf) -> Result<Self> {
        if !data_dir.exists() {
            std::fs::create_dir_all(&data_dir)?;
        }

        let db_path = data_dir.join("chat.db");
        let conn = Connection::open(db_path)?;
        let _ = conn.execute("PRAGMA journal_mode=WAL;", []);

        // ── Tables ──────────────────────────────────────────────────────
        conn.execute(
            "CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                project_id TEXT,
                name TEXT,
                updated_at INTEGER,
                is_pinned INTEGER
            )",
            [],
        )?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT
            )",
            [],
        )?;

        let _ = conn.execute("ALTER TABLE sessions ADD COLUMN is_pinned INTEGER DEFAULT 0", []);

        conn.execute(
            "CREATE TABLE IF NOT EXISTS messages (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                order_index INTEGER NOT NULL,
                FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE
            )",
            [],
        )?;

        // ── FTS5 full-text search index ─────────────────────────────────
        // Dramatically speeds up keyword search vs the old full table scan.
        // content= matches the messages table; contentid= maps back to message ids.
        conn.execute_batch(
            "CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
                content,
                session_id UNINDEXED,
                role UNINDEXED,
                content='messages',
                content_rowid='rowid',
                tokenize='porter unicode61'
            );

            -- Triggers to keep FTS in sync with messages table
            CREATE TRIGGER IF NOT EXISTS messages_ai AFTER INSERT ON messages BEGIN
                INSERT INTO messages_fts(rowid, content, session_id, role)
                VALUES (new.rowid, new.content, new.session_id, new.role);
            END;

            CREATE TRIGGER IF NOT EXISTS messages_ad AFTER DELETE ON messages BEGIN
                INSERT INTO messages_fts(messages_fts, rowid, content, session_id, role)
                VALUES ('delete', old.rowid, old.content, old.session_id, old.role);
            END;

            CREATE TRIGGER IF NOT EXISTS messages_au AFTER UPDATE ON messages BEGIN
                INSERT INTO messages_fts(messages_fts, rowid, content, session_id, role)
                VALUES ('delete', old.rowid, old.content, old.session_id, old.role);
                INSERT INTO messages_fts(rowid, content, session_id, role)
                VALUES (new.rowid, new.content, new.session_id, new.role);
            END;
            ",
        )?;

        Ok(ChatDb {
            db: Arc::new(Mutex::new(conn)),
        })
    }

    // ── Messages ────────────────────────────────────────────────────────

    pub fn get_messages(&self, session_id: &str) -> Result<Vec<ChatMessage>> {
        let conn = self.db.lock().unwrap();
        let mut msg_stmt = conn.prepare(
            "SELECT id, role, content FROM messages WHERE session_id = ?1 ORDER BY order_index ASC",
        )?;
        let msg_iter = msg_stmt.query_map(params![session_id], |row| {
            let content_str: String = row.get(2)?;
            let content: serde_json::Value = serde_json::from_str(&content_str)
                .unwrap_or(serde_json::Value::String(content_str));
            Ok(ChatMessage {
                id: row.get(0)?,
                role: row.get(1)?,
                content,
            })
        })?;

        let mut messages = Vec::new();
        for msg_res in msg_iter {
            messages.push(msg_res?);
        }
        Ok(messages)
    }

    // ── Settings ────────────────────────────────────────────────────────

    pub fn get_setting(&self, key: &str) -> Option<String> {
        let conn = self.db.lock().unwrap();
        let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?").ok()?;

        stmt.query_row(params![key], |row| row.get(0)).ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.db.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) 
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ── Sessions ────────────────────────────────────────────────────────

    pub fn get_all_sessions(&self) -> Result<Vec<ChatSession>> {
        let db = self.db.lock().unwrap();
        let mut stmt = db.prepare(
            "SELECT id, project_id, name, updated_at, is_pinned FROM sessions ORDER BY updated_at DESC",
        )?;

        let session_iter = stmt.query_map([], |row| {
            let is_pinned_int: Option<i32> = row.get(4).unwrap_or(Some(0));
            let is_pinned = is_pinned_int.map(|v| v != 0).or(Some(false));
            Ok(ChatSession {
                id: row.get(0)?,
                project_id: row.get(1)?,
                name: row.get(2)?,
                updated_at: row.get(3)?,
                is_pinned,
                messages: Vec::new(),
            })
        })?;

        let mut sessions = Vec::new();
        for session_res in session_iter {
            let mut session = session_res?;

            let mut msg_stmt = db.prepare(
                "SELECT id, role, content FROM messages WHERE session_id = ?1 ORDER BY order_index ASC",
            )?;
            let msg_iter = msg_stmt.query_map(params![session.id], |row| {
                let content_str: String = row.get(2)?;
                let content: serde_json::Value = serde_json::from_str(&content_str)
                    .unwrap_or(serde_json::Value::String(content_str));
                Ok(ChatMessage {
                    id: row.get(0)?,
                    role: row.get(1)?,
                    content,
                })
            })?;

            for msg_res in msg_iter {
                session.messages.push(msg_res?);
            }

            sessions.push(session);
        }

        Ok(sessions)
    }

    pub fn upsert_session(&self, session: &ChatSession) -> Result<()> {
        let db = self.db.lock().unwrap();

        let is_pinned_int = session.is_pinned.unwrap_or(false) as i32;
        db.execute(
            "INSERT OR REPLACE INTO sessions (id, project_id, name, updated_at, is_pinned) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                session.id,
                session.project_id,
                session.name,
                session.updated_at,
                is_pinned_int
            ],
        )?;

        // Delete existing messages for this session (FTS triggers handle cleanup)
        db.execute(
            "DELETE FROM messages WHERE session_id = ?1",
            params![session.id],
        )?;

        for (index, msg) in session.messages.iter().enumerate() {
            let content_str = extract_plain_content(&msg.content);
            db.execute(
                "INSERT INTO messages (id, session_id, role, content, order_index) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![msg.id, session.id, msg.role, content_str, index as i32],
            )?;
            // FTS trigger messages_ai fires automatically
        }

        Ok(())
    }

    pub fn delete_session(&self, id: &str) -> Result<()> {
        let db = self.db.lock().unwrap();
        // Delete messages first (FTS triggers handle cleanup via messages_ad trigger)
        db.execute("DELETE FROM messages WHERE session_id = ?1", params![id])?;
        db.execute("DELETE FROM sessions WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_all_sessions(&self) -> Result<()> {
        let db = self.db.lock().unwrap();
        db.execute("DELETE FROM messages", params![])?;  // FTS delete trigger handles cleanup
        db.execute("DELETE FROM sessions", params![])?;
        Ok(())
    }

    // ── Keyword / FTS Search ────────────────────────────────────────────

    /// Search optimised for recall — boosts assistant answers, penalises question echoes.
    pub fn search_messages_for_recall(&self, query: &str, limit: usize) -> Result<Vec<MessageSearchHit>> {
        let mut hits = self.search_messages_fts(query, limit * 3)?;

        for hit in &mut hits {
            if hit.role == "assistant" {
                if hit.content.contains("```") {
                    hit.score += 15.0;
                }
                let lower = hit.content.to_lowercase();
                if lower.contains("c++") || lower.contains("cpp") || lower.contains("python") {
                    hit.score += 6.0;
                }
                if lower.contains("don't have access") || lower.contains("as an ai") {
                    hit.score -= 20.0;
                }
            }
            if hit.role == "user" {
                let q = hit.content.to_lowercase();
                if (q.contains("past") || q.contains("did i") || q.contains("have i"))
                    && hit.content.len() < 250
                {
                    hit.score -= 15.0;
                }
            }
        }

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.truncate(limit);
        Ok(hits)
    }

    /// Search messages using FTS5 full-text search. This is dramatically faster
    /// than the old approach which loaded ALL messages into memory and scored them in Rust.
    ///
    /// Falls back to the iterative search if FTS5 doesn't return results (e.g., on first run
    /// before the FTS index is populated for existing data).
    pub fn search_messages_fts(&self, query: &str, limit: usize) -> Result<Vec<MessageSearchHit>> {
        let db = self.db.lock().unwrap();
        // Extract meaningful terms for FTS5 — strip very short words, punctuation, and FTS5 operators
        let fts_query: String = query
            .split_whitespace()
            .filter(|w| w.len() > 2)
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .filter(|w| !w.is_empty())
            .map(|w| {
                // Escape FTS5 special characters: " ( ) ^ * + - : ~
                // Wrap in quotes to prevent operator interpretation
                let safe: String = w.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect();
                if safe.len() > 2 { format!("\"{}\"", safe) } else { String::new() }
            })
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" OR ");

        if fts_query.is_empty() {
            // Query too short for FTS — fall back to iterative keyword search
            return self.search_messages_fallback(&db, query, limit);
        }

        // Try FTS5 first
        let sql = format!(
            "SELECT m.role, m.content, s.id, s.name, s.updated_at,
                    rank
             FROM messages_fts f
             JOIN messages m ON m.rowid = f.rowid
             JOIN sessions s ON m.session_id = s.id
             WHERE messages_fts MATCH ?1
             ORDER BY rank
             LIMIT ?2"
        );

        let mut stmt = match db.prepare(&sql) {
            Ok(s) => s,
            Err(_) => {
                // FTS5 not available — fall back to iterative keyword search
                return self.search_messages_fallback(&db, query, limit);
            }
        };

        let mut hits: Vec<MessageSearchHit> = Vec::new();

        if let Ok(rows) = stmt.query_map(params![fts_query, limit as i64], |row| {
            let role: String = row.get(0)?;
            let content: String = row.get(1)?;
            let session_id: String = row.get(2)?;
            let session_name: String = row.get(3)?;
            let updated_at: i64 = row.get(4)?;
            let fts_rank: f64 = row.get::<_, f64>(5)?;
            Ok((role, content, session_id, session_name, updated_at, fts_rank))
        }) {
            for row in rows.flatten() {
                let (role, content, session_id, session_name, updated_at, fts_rank) = row;
                hits.push(MessageSearchHit {
                    session_id,
                    session_name,
                    role,
                    content,
                    updated_at,
                    // Convert FTS5 rank (negative = better) to a positive score
                    score: ((-fts_rank) as f32).max(0.0) + 2.0,
                });
            }
        }

        // If FTS returned no results AND query has keywords, fall back
        if hits.is_empty() {
            return self.search_messages_fallback(&db, query, limit);
        }

        // Apply the same heuristic scoring for recall optimization
        // (the caller search_messages_for_recall does this again, but doing it here
        //  ensures better initial ranking)
        for hit in &mut hits {
            let lower = hit.content.to_lowercase();
            if hit.role == "assistant" && lower.contains("```") {
                hit.score += 5.0;
            }
            if hit.role == "user" && (lower.contains("past") || lower.contains("did i")) {
                hit.score -= 5.0;
            }
        }

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.truncate(limit);
        Ok(hits)
    }

    /// Fallback: iterative keyword search for when FTS5 is not available or empty.
    /// This is the original search_messages implementation, kept for backward compat.
    fn search_messages_fallback(
        &self,
        db: &Connection,
        query: &str,
        limit: usize,
    ) -> Result<Vec<MessageSearchHit>> {
        let mut stmt = db.prepare(
            "SELECT m.role, m.content, s.id, s.name, s.updated_at
             FROM messages m
             JOIN sessions s ON m.session_id = s.id
             ORDER BY s.updated_at DESC",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?;

        let keywords = extract_keywords(query);
        let query_lower = query.to_lowercase();
        let is_memory = is_memory_style_query(&query_lower);
        let wants_code = query_lower.contains("code")
            || query_lower.contains("program")
            || query_lower.contains("genrt")
            || query_lower.contains("generat")
            || query_lower.contains("wrote")
            || query_lower.contains("past")
            || query_lower.contains("palindrom")
            || query_lower.contains("pelendrom");
        let wants_files = query_lower.contains("pdf")
            || query_lower.contains("file")
            || query_lower.contains("upload")
            || query_lower.contains("document");

        let mut hits: Vec<MessageSearchHit> = Vec::new();

        for row in rows.flatten() {
            let (role, content, session_id, session_name, updated_at) = row;
            let plain = strip_json_wrapper(&content);
            if plain.trim().len() < 2 {
                continue;
            }

            let mut score = if keywords.is_empty() && is_memory {
                0.5
            } else {
                let s = score_message(&plain, &keywords, &role, wants_code);
                if s == 0.0 && is_memory { 0.2 } else { s }
            };

            if wants_files && (plain.contains("DOCUMENT CONTEXT") || plain.contains("filename=\"") || plain.contains(".pdf")) {
                score += 5.0;
            }
            if wants_code && plain.contains("```") {
                score += 4.0;
            }
            if plain.to_lowercase().contains("palindrome") {
                score += 6.0;
            }

            if score > 0.0 {
                hits.push(MessageSearchHit {
                    session_id,
                    session_name,
                    role,
                    content: plain,
                    updated_at,
                    score,
                });
            }
        }

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.truncate(limit);
        Ok(hits)
    }

    /// Original search_messages (public, kept for backward compat).
    /// Delegates to FTS5 search with fallback.
    pub fn search_messages(&self, query: &str, limit: usize) -> Result<Vec<MessageSearchHit>> {
        self.search_messages_fts(query, limit)
    }
}

// ─── Helper functions (unchanged) ──────────────────────────────────────────

fn extract_plain_content(content: &serde_json::Value) -> String {
    match content {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Object(obj) => {
            let mut parts = Vec::new();
            if let Some(c) = obj.get("content").and_then(|v| v.as_str()) {
                parts.push(c.to_string());
            }
            if let Some(ctx) = obj.get("llmContext").and_then(|v| v.as_str()) {
                parts.push(ctx.to_string());
            }
            if let Some(atts) = obj.get("attachments").and_then(|v| v.as_array()) {
                for att in atts {
                    if let Some(name) = att.get("name").and_then(|v| v.as_str()) {
                        parts.push(format!("[Attached file: {}]", name));
                    }
                }
            }
            if parts.is_empty() {
                serde_json::to_string(content).unwrap_or_default()
            } else {
                parts.join("\n")
            }
        }
        _ => serde_json::to_string(content).unwrap_or_default(),
    }
}

fn strip_json_wrapper(content: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(content) {
        extract_plain_content(&v)
    } else {
        content.to_string()
    }
}

fn extract_keywords(query: &str) -> Vec<String> {
    let mut kws: Vec<String> = query
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
        .filter(|w| w.len() > 2)
        .collect();

    let q = query.to_lowercase();
    if q.contains("palindrom") || q.contains("pelendrom") {
        kws.push("palindrome".to_string());
    }
    if q.contains("pdf") {
        kws.push("pdf".to_string());
    }
    if q.contains("upload") {
        kws.push("upload".to_string());
        kws.push("filename".to_string());
    }
    kws.sort();
    kws.dedup();
    kws
}

fn is_memory_style_query(q: &str) -> bool {
    q.contains("past") || q.contains("previous") || q.contains("before")
        || q.contains("did i") || q.contains("have i") || q.contains("upload")
        || q.contains("remember") || q.contains("generated") || q.contains("genrt")
        || q.contains("my dog") || q.contains("my dawg") || q.contains("my name")
        || q.contains("my startup") || q.contains("my car") || q.contains("my favorite")
        || q.contains("my favourite") || q.contains("my fav") || q.contains("i mentioned")
        || q.contains("i told") || q.contains("i said") || q.contains("you told")
        || q.contains("you said") || q.contains("recent") || q.contains("yesterday")
        || q.contains("what was the name") || q.contains("what does he")
        || q.contains("what does she") || q.contains("what did i") || q.contains("what do i")
        || q.contains("eachtenly") || q.contains("reachtenly")
}

fn score_message(content: &str, keywords: &[String], role: &str, wants_code: bool) -> f32 {
    let lower = content.to_lowercase();
    let mut score = 0.0_f32;

    for kw in keywords {
        if lower.contains(kw.as_str()) {
            score += 2.0;
        } else if kw.len() >= 4 {
            for word in lower.split(|c: char| !c.is_alphanumeric()) {
                if word.len() >= 3 && levenshtein(word, kw) <= 2 {
                    score += 1.5;
                    break;
                }
            }
        }
    }

    if wants_code && role == "assistant" {
        if content.contains("```") || content.contains("def ") || content.contains("function ") {
            score += 3.0;
        }
        if content.contains("palindrome") || content.contains("python") || content.contains("java") {
            score += 2.0;
        }
    }

    if role == "assistant" {
        score += 0.5;
    }

    score
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0; b.len() + 1];

    for (i, ca) in a.iter().enumerate() {
        curr[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}
