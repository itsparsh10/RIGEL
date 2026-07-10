use anyhow::Result;

const SUMMARY_INTERVAL: usize = 15; // Generate summary every ~15 messages

/// Determine whether a new session summary should be generated based on message count.
/// Generates summaries at intervals (15, 30, 45...) and also on the first few messages
/// if the conversation is long enough.
pub fn should_generate_summary(message_count: usize) -> bool {
    if message_count < 3 {
        return false;
    }
    // Generate at every SUMMARY_INTERVAL boundary
    if message_count % SUMMARY_INTERVAL == 0 {
        return true;
    }
    // Also generate early summaries for onboarding
    if message_count == 5 || message_count == 10 {
        return true;
    }
    false
}

/// Determine whether a session-end summary should be triggered.
/// This fires when a session has at least a few messages and is ending
/// (user switching to a new chat). The caller passes the count of messages
/// that were in the completed session.
pub fn should_summarize_on_end(message_count: usize) -> bool {
    // Summarize only if the session had meaningful conversation (at least 3 exchanges)
    message_count >= 6
}

/// Generate a concise session summary from conversation messages using heuristic
/// keyword extraction and key-point identification.
///
/// This is the **fallback** when an LLM is not available. It extracts:
/// - Main topics discussed
/// - User preferences or personal info mentioned
/// - Action items or tasks
/// - Technical terms (coding languages, tools, etc.)
pub fn generate_session_summary(messages: &[String]) -> Result<String> {
    if messages.is_empty() {
        return Ok("Empty conversation".to_string());
    }

    let mut topics: Vec<String> = Vec::new();
    let mut user_prefs: Vec<String> = Vec::new();
    let mut tech_terms: Vec<String> = Vec::new();
    let mut action_items: Vec<String> = Vec::new();

    let interest_keywords = [
        "like", "love", "enjoy", "prefer", "favourite", "favorite", "interested",
    ];
    let tech_keywords = [
        "rust", "python", "javascript", "typescript", "react", "node", "docker",
        "kubernetes", "sql", "database", "api", "frontend", "backend", "fullstack",
        "machine learning", "ai", "llm", "gpt", "neural", "algorithm", "code",
        "programming", "function", "class", "component", "server", "client",
    ];
    let action_keywords = [
        "need to", "going to", "plan to", "should", "must", "will", "want to",
        "build", "create", "implement", "fix", "debug", "research", "learn",
    ];
    let personal_signals = [
        "my name", "i am", "i'm", "i work", "i live", "my dog", "my cat",
        "my wife", "my husband", "my son", "my daughter", "my startup",
        "my project", "my company", "i study",
    ];

    for msg in messages {
        let lower = msg.to_lowercase();

        // Detect topics — count significant word frequencies
        for kw in &tech_keywords {
            if lower.contains(kw) && !tech_terms.iter().any(|t| t.contains(kw)) {
                tech_terms.push(kw.to_string());
            }
        }

        // Track preferences
        if lower.contains("i ") || lower.contains("my ") {
            for signal in &personal_signals {
                if lower.contains(signal) && msg.len() > 20 {
                    // Extract the relevant sentence
                    if let Some(sentence) = extract_relevant_sentence(msg, signal) {
                        if !user_prefs.iter().any(|p| p.contains(&sentence[..sentence.len().min(20)])) {
                            user_prefs.push(sentence);
                        }
                    }
                    break;
                }
            }

            for kw in &interest_keywords {
                if lower.contains(kw) {
                    if let Some(sentence) = extract_sentence_around(msg, kw) {
                        if !user_prefs.contains(&sentence) {
                            user_prefs.push(sentence);
                        }
                    }
                    break;
                }
            }
        }

        // Track action items
        for kw in &action_keywords {
            if lower.contains(kw) {
                if let Some(sentence) = extract_sentence_around(msg, kw) {
                    if !action_items.contains(&sentence) {
                        action_items.push(sentence);
                    }
                }
                break;
            }
        }

        // Detect main topics (longest sentences)
        for sentence in msg.split(|c: char| c == '.' || c == '!' || c == '?') {
            let trimmed = sentence.trim();
            if trimmed.len() > 30 && !topics.contains(&trimmed.to_string()) {
                topics.push(trimmed.to_string());
            }
        }
    }

    // Build summary parts
    let mut parts: Vec<String> = Vec::new();

    // Conversation scope
    let message_count = messages.len();
    parts.push(format!("Conversation with {} messages.", message_count));

    // Tech topics
    if !tech_terms.is_empty() {
        let tech_str = if tech_terms.len() <= 3 {
            tech_terms.join(", ")
        } else {
            format!("{} topics including {}", tech_terms.len(), tech_terms[..3].join(", "))
        };
        parts.push(format!("Technical topics: {}.", tech_str));
    }

    // User preferences
    if !user_prefs.is_empty() {
        let prefs = user_prefs.iter().take(3).cloned().collect::<Vec<_>>().join("; ");
        parts.push(format!("User mentioned: {}.", prefs));
    }

    // Action items
    if !action_items.is_empty() {
        let actions = action_items.iter().take(2).cloned().collect::<Vec<_>>().join("; ");
        parts.push(format!("Action items: {}.", actions));
    }

    // Main topic summary (first few key sentences)
    if !topics.is_empty() {
        let key_sentences: Vec<&str> = topics.iter()
            .filter(|t| t.len() > 40)
            .take(2)
            .map(|s| s.as_str())
            .collect();
        if !key_sentences.is_empty() {
            parts.push(format!("Key topics: {}", key_sentences.join(" ")));
        }
    }

    if parts.len() == 1 {
        // If we couldn't extract much, give a basic summary
        if let Some(first_long) = messages.iter().find(|m| m.len() > 50) {
            parts.push(format!("Main discussion: {}", truncate(first_long, 120)));
        }
    }

    Ok(parts.join(" "))
}

fn extract_relevant_sentence(text: &str, signal: &str) -> Option<String> {
    for sentence in text.split(|c: char| c == '.' || c == '!' || c == '?') {
        if sentence.to_lowercase().contains(signal) && sentence.len() > 10 {
            return Some(sentence.trim().to_string());
        }
    }
    None
}

fn extract_sentence_around(text: &str, keyword: &str) -> Option<String> {
    let lower = text.to_lowercase();
    if let Some(idx) = lower.find(keyword) {
        // Find the sentence boundaries
        let start = text[..idx].rfind(|c: char| c == '.' || c == '!' || c == '?')
            .map(|i| i + 1)
            .unwrap_or(0);
        let end = text[idx..].find(|c: char| c == '.' || c == '!' || c == '?')
            .map(|i| idx + i + 1)
            .unwrap_or(text.len());
        let sentence = text[start..end].trim();
        if !sentence.is_empty() {
            return Some(sentence.to_string());
        }
    }
    None
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_generate_summary() {
        assert!(!should_generate_summary(2));
        assert!(should_generate_summary(5));
        assert!(should_generate_summary(15));
        assert!(should_generate_summary(30));
        assert!(!should_generate_summary(16));
    }

    #[test]
    fn test_should_summarize_on_end() {
        assert!(!should_summarize_on_end(0));
        assert!(!should_summarize_on_end(1));
        assert!(!should_summarize_on_end(3)); // Minimum 6 messages
        assert!(!should_summarize_on_end(5));
        assert!(should_summarize_on_end(6));
        assert!(should_summarize_on_end(10));
    }

    #[test]
    fn test_generate_summary_with_tech_topics() {
        let msgs = vec![
            "I'm building a Rust API server".to_string(),
            "I need to implement authentication".to_string(),
            "My dog's name is Buster".to_string(),
        ];
        let summary = generate_session_summary(&msgs).unwrap();
        assert!(summary.contains("Rust"));
        assert!(summary.len() > 20);
    }
}
