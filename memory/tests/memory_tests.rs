
#[cfg(test)]
mod tests {
    use mark5_memory::vector_store::{cosine_similarity, search_memories};
    use mark5_storage::memory_db::{Memory, SessionSummary};
    use chrono::Utc;

    #[test]
    fn test_cosine_similarity() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        let c = vec![0.0, 1.0, 0.0];

        assert!((cosine_similarity(&a, &b) - 1.0).abs() < 0.001);
        assert!((cosine_similarity(&a, &c) - 0.0).abs() < 0.001);
    }

    #[test]
    fn test_search_memories() {
        let memory = Memory {
            id: "test-1".to_string(),
            content: "My dog's name is Max".to_string(),
            embedding: Some(vec![0.8, 0.6, 0.0]),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let summary = SessionSummary {
            id: "sum-1".to_string(),
            session_id: "session-1".to_string(),
            summary: "We talked about Rust programming".to_string(),
            embedding: Some(vec![0.0, 0.0, 1.0]),
            created_at: Utc::now(),
        };

        let query_embedding = vec![0.8, 0.6, 0.0];
        let results = search_memories(&[memory], &[summary], &query_embedding, 0.5);

        assert_eq!(results.len(), 1);
        assert!(results[0].content.contains("Max"));
    }
}
