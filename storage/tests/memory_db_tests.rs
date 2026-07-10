
use mark5_storage::memory_db::MemoryDb;
use std::path::PathBuf;
use tempfile::tempdir;

#[test]
fn test_create_memory_db() {
    let dir = tempdir().unwrap();
    let db = MemoryDb::new(PathBuf::from(dir.path()));
    assert!(db.is_ok());
}

#[test]
fn test_add_and_retrieve_memory() {
    let dir = tempdir().unwrap();
    let db = MemoryDb::new(PathBuf::from(dir.path())).unwrap();

    let id = db.add_memory("Test memory".to_string(), Some(vec![0.1, 0.2, 0.3])).unwrap();
    assert!(!id.is_empty());

    let memories = db.get_all_memories().unwrap();
    assert_eq!(memories.len(), 1);
    assert_eq!(memories[0].content, "Test memory");
}

#[test]
fn test_add_and_retrieve_session_summary() {
    let dir = tempdir().unwrap();
    let db = MemoryDb::new(PathBuf::from(dir.path())).unwrap();

    let id = db.add_session_summary(
        "test-session".to_string(),
        "Test summary".to_string(),
        Some(vec![0.4, 0.5, 0.6])
    ).unwrap();
    assert!(!id.is_empty());

    let summaries = db.get_all_summaries().unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].summary, "Test summary");
    assert_eq!(summaries[0].session_id, "test-session");
}

#[test]
fn test_delete_all_memories() {
    let dir = tempdir().unwrap();
    let db = MemoryDb::new(PathBuf::from(dir.path())).unwrap();

    db.add_memory("Test 1".to_string(), None).unwrap();
    db.add_session_summary("s1".to_string(), "Sum 1".to_string(), None).unwrap();

    assert_eq!(db.get_all_memories().unwrap().len(), 1);
    assert_eq!(db.get_all_summaries().unwrap().len(), 1);

    db.delete_all_memories().unwrap();

    assert_eq!(db.get_all_memories().unwrap().len(), 0);
    assert_eq!(db.get_all_summaries().unwrap().len(), 0);
}
