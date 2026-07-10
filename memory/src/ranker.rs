
use crate::vector_store::ScoredItem;

pub fn rank_items(items: Vec<ScoredItem>, max_count: usize) -> Vec<ScoredItem> {
    let mut sorted = items;
    sorted.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    sorted.truncate(max_count);
    sorted
}
