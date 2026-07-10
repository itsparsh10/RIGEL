use std::path::PathBuf;
use std::sync::OnceLock;
use std::fs;
use anyhow::{Result, Context};
use rusqlite::Connection;

static APP_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Resolves the absolute application root from the running executable's path.
pub fn app_root() -> &'static PathBuf {
    APP_ROOT.get_or_init(|| {
        if let Ok(exe_path) = std::env::current_exe() {
            if let Ok(canonical_exe) = exe_path.canonicalize() {
                let mut current = canonical_exe.parent();
                while let Some(path) = current {
                    // Check if this directory looks like the application root.
                    if path.join("config").exists() || path.join("runtime").exists() {
                        return path.to_path_buf();
                    }
                    current = path.parent();
                }
                if let Some(parent) = canonical_exe.parent() {
                    return parent.to_path_buf();
                }
            }
            if let Some(parent) = exe_path.parent() {
                return parent.to_path_buf();
            }
        }
        // Fallback to current directory if executable location cannot be determined
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    })
}

pub fn data_dir() -> PathBuf {
    app_root().join("data")
}

pub fn cache_dir() -> PathBuf {
    app_root().join("cache")
}

pub fn logs_dir() -> PathBuf {
    app_root().join("logs")
}

pub fn models_dir() -> PathBuf {
    app_root().join("models")
}

pub fn runtime_dir() -> PathBuf {
    app_root().join("runtime")
}

pub fn config_dir() -> PathBuf {
    app_root().join("config")
}

pub fn temp_dir() -> PathBuf {
    cache_dir().join("temp")
}

/// Automatically creates all required writable directories if they do not exist.
pub fn ensure_directories() -> Result<()> {
    let dirs = [
        data_dir(),
        logs_dir(),
        cache_dir(),
        temp_dir(),
        models_dir(),
    ];
    for dir in &dirs {
        if !dir.exists() {
            fs::create_dir_all(dir)
                .with_context(|| format!("Failed to create directory: {:?}", dir))?;
        }
    }
    Ok(())
}

/// Verifies that each writable directory is read-write accessible by creating and deleting a temporary file.
pub fn validate_permissions() -> Result<()> {
    let dirs = [
        ("data", data_dir()),
        ("logs", logs_dir()),
        ("cache", cache_dir()),
        ("temp", temp_dir()),
        ("models", models_dir()),
    ];

    for (name, dir) in &dirs {
        let test_file = dir.join(format!(".write_test_{}", uuid::Uuid::new_v4()));
        
        // Try to write to it
        if let Err(e) = fs::write(&test_file, "write_test") {
            let error_reason = format!(
                "Directory '{}' ({:?}) is not writable.\n\
                 Error details: {}\n\n\
                 Possible causes:\n\
                 1. The application is running from a read-only USB drive or external SSD.\n\
                 2. The folder does not have write permissions for the current user.\n\
                 3. The filesystem is mounted as read-only.\n\n\
                 Suggested Fix:\n\
                 Copy the entire 'RIGEL — MK-I' folder to a writable local directory, such as your Desktop or Documents folder, and run it from there.",
                name, dir, e
            );
            return Err(anyhow::anyhow!(error_reason));
        }

        // Try to delete it
        if let Err(e) = fs::remove_file(&test_file) {
            let error_reason = format!(
                "Directory '{}' ({:?}) cannot delete files.\n\
                 Error details: {}\n\n\
                 Suggested Fix:\n\
                 Ensure the application has full read/write permissions on the workspace folder or move the 'RIGEL — MK-I' folder to your Desktop/Documents directory.",
                name, dir, e
            );
            return Err(anyhow::anyhow!(error_reason));
        }
    }
    Ok(())
}

/// Validates SQLite database accessibility, including write-ahead log (WAL) and shared memory (SHM) files.
pub fn validate_sqlite_databases() -> Result<()> {
    let db_files = [
        ("memory.db", data_dir().join("memory.db")),
        ("chat.db", data_dir().join("chat.db")),
        ("embeddings.db", data_dir().join("embeddings.db")),
    ];

    for (name, path) in &db_files {
        // Attempt to open/create connection to the database
        let conn = Connection::open(&path)
            .map_err(|e| anyhow::anyhow!(
                "Failed to open/create SQLite database '{}' at {:?}.\n\
                 Error: {}\n\n\
                 Suggested Fix:\n\
                 Ensure the directory has write permissions and the file is not locked by another process.",
                name, path, e
            ))?;

        // Enable WAL mode (creates -wal and -shm files)
        let mut journal_mode: String = conn.query_row("PRAGMA journal_mode=WAL;", [], |row| row.get(0))
            .unwrap_or_else(|_| "DELETE".to_string());

        if journal_mode.to_uppercase() != "WAL" {
            // WAL mode might fail on exFAT/FAT32 USB drives due to lack of shared memory mapping support.
            // Fall back to standard DELETE mode.
            journal_mode = conn.query_row("PRAGMA journal_mode=DELETE;", [], |row| row.get(0))
                .map_err(|e| anyhow::anyhow!(
                    "Failed to set fallback DELETE journal mode for database '{}'.\n\
                     Error: {}",
                    name, e
                ))?;
            tracing::warn!(
                "WAL mode is not supported by the filesystem for database '{}'. Falling back to DELETE mode (Current: {}).",
                name, journal_mode
            );
        }

        // Perform test write transaction
        conn.execute("CREATE TABLE IF NOT EXISTS _write_test (id INTEGER PRIMARY KEY);", [])
            .map_err(|e| anyhow::anyhow!(
                "Failed to execute table creation on database '{}'.\n\
                 Error: {}\n\n\
                 Suggested Fix:\n\
                 Verify file permissions and ensure no other application is locking the database.",
                name, e
            ))?;

        conn.execute("INSERT INTO _write_test DEFAULT VALUES;", [])
            .map_err(|e| anyhow::anyhow!(
                "Failed to execute test insert on database '{}'.\n\
                 Error: {}\n\n\
                 Suggested Fix:\n\
                 The database file might have moved or the storage might be write-protected.",
                name, e
            ))?;

        conn.execute("DROP TABLE _write_test;", [])
            .map_err(|e| anyhow::anyhow!(
                "Failed to drop test table on database '{}'.\n\
                 Error: {}",
                name, e
            ))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_root_resolution() {
        let root = app_root();
        assert!(root.exists());
    }

    #[test]
    fn test_ensure_directories() {
        let res = ensure_directories();
        assert!(res.is_ok());
        
        assert!(data_dir().exists());
        assert!(logs_dir().exists());
        assert!(cache_dir().exists());
        assert!(temp_dir().exists());
        assert!(models_dir().exists());
    }

    #[test]
    fn test_validate_permissions() {
        let res = validate_permissions();
        assert!(res.is_ok());
    }
}
