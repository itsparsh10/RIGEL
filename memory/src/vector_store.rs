
use mark5_storage::memory_db::{Memory, SessionSummary};

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    let dot_product: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot_product / (norm_a * norm_b)
    }
}

pub struct ScoredItem {
    pub content: String,
    pub score: f32,
}

pub fn search_memories(
    memories: &[Memory],
    summaries: &[SessionSummary],
    query_embedding: &[f32],
    threshold: f32,
) -> Vec<ScoredItem> {
    let mut results = Vec::new();

    for memory in memories {
        if let Some(emb) = &memory.embedding {
            let score = cosine_similarity(query_embedding, emb);
            if score >= threshold {
                results.push(ScoredItem {
                    content: memory.content.clone(),
                    score,
                });
            }
        }
    }

    for summary in summaries {
        if let Some(emb) = &summary.embedding {
            let score = cosine_similarity(query_embedding, emb);
            if score >= threshold {
                results.push(ScoredItem {
                    content: summary.summary.clone(),
                    score,
                });
            }
        }
    }

    results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    results
}
