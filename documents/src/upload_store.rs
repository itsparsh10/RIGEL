use anyhow::Result;
use std::path::{Path, PathBuf};

pub struct UploadStore {
    uploads_dir: PathBuf,
}

impl UploadStore {
    pub fn new(uploads_dir: PathBuf) -> Self {
        Self { uploads_dir }
    }

    pub fn save_file(&self, id: &str, filename: &str, content: &[u8]) -> Result<PathBuf> {
        std::fs::create_dir_all(&self.uploads_dir)?;
        let safe_name = sanitize_filename(filename);
        let stored_name = format!("{}_{}", id, safe_name);
        let path = self.uploads_dir.join(&stored_name);
        std::fs::write(&path, content)?;
        Ok(path)
    }

    pub fn delete_file(&self, stored_path: &str) -> Result<()> {
        let path = Path::new(stored_path);
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn clear_all(&self) -> Result<()> {
        if self.uploads_dir.exists() {
            std::fs::remove_dir_all(&self.uploads_dir)?;
            std::fs::create_dir_all(&self.uploads_dir)?;
        }
        Ok(())
    }

    pub fn uploads_dir(&self) -> &Path {
        &self.uploads_dir
    }
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
            c
        } else {
            '_'
        })
        .collect()
}

pub fn file_type_from_name(filename: &str) -> String {
    Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("unknown")
        .to_lowercase()
}

pub fn format_file_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}
