use regex::Regex;
use once_cell::sync::Lazy;

static NAME_PATTERNS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        // "my name is X", "I'm called X"
        (Regex::new(r"(?i)my\s+name\s+is\s+(\w+(?:\s+\w+)?)").unwrap(), "user_name"),
        (Regex::new(r"(?i)i'm\s+called\s+(\w+(?:\s+\w+)?)").unwrap(), "user_name"),
        (Regex::new(r"(?i)i\s+go\s+by\s+(\w+(?:\s+\w+)?)").unwrap(), "user_name"),
        // "I am X" at start of message
        (Regex::new(r"(?i)^i\s+am\s+(\w+(?:\s+\w+)?)").unwrap(), "user_name"),
        (Regex::new(r"(?i)^i'm\s+(\w+(?:\s+\w+)?)").unwrap(), "user_name"),
    ]
});

static PREFERENCE_PATTERNS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        (Regex::new(r"(?i)i\s+(?:really\s+)?(?:like|love|enjoy|prefer|adore)\s+(\w+(?:\s+\w+)?)").unwrap(), "preference"),
        (Regex::new(r"(?i)my\s+favou?rite\s+(\w+)\s+is\s+(\w+(?:\s+\w+)?)").unwrap(), "favorite"),
        (Regex::new(r"(?i)i'm\s+a\s+fan\s+of\s+(\w+(?:\s+\w+)?)").unwrap(), "preference"),
        (Regex::new(r"(?i)(\w+(?:\s+\w+)?)\s+is\s+my\s+favou?rite").unwrap(), "favorite"),
    ]
});

static PROJECT_PATTERNS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        (Regex::new(r"(?i)i'm\s+(?:building|working\s+on|developing|creating|making)\s+(?:a\s+|an\s+)?(\w+(?:\s+\w+)?)").unwrap(), "project"),
        (Regex::new(r"(?i)my\s+(\w+)\s+project\s+is\s+(\w+(?:\s+\w+)?)").unwrap(), "project_name"),
        (Regex::new(r"(?i)i\s+(?:just\s+)?started\s+(?:a\s+|an\s+)?(\w+(?:\s+\w+)?)").unwrap(), "project"),
    ]
});

static PET_PATTERNS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        (Regex::new(r"(?i)my\s+(?:dog|cat|bird|fish|hamster|pet|puppy|kitten)(?:'s)?\s+(?:name\s+is|called|is)\s+(\w+)").unwrap(), "pet"),
        (Regex::new(r"(?i)i\s+have\s+(?:a|an)\s+(?:dog|cat|bird|fish|hamster|pet)\s+(?:named|called)\s+(\w+)").unwrap(), "pet"),
    ]
});

static JOB_PATTERNS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        (Regex::new(r"(?i)i\s+work\s+as\s+(?:a\s+|an\s+)?(\w+(?:\s+\w+)?)").unwrap(), "job"),
        (Regex::new(r"(?i)my\s+job\s+is\s+(?:a\s+|an\s+)?(\w+(?:\s+\w+)?)").unwrap(), "job"),
        (Regex::new(r"(?i)i\s+work\s+at\s+(\w+(?:\s+\w+)?)").unwrap(), "company"),
    ]
});

static LOCATION_PATTERNS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        (Regex::new(r"(?i)i\s+(?:live\s+in|am\s+from|was\s+born\s+in)\s+(\w+(?:\s+\w+)?)").unwrap(), "location"),
        (Regex::new(r"(?i)i'm\s+based\s+in\s+(\w+(?:\s+\w+)?)").unwrap(), "location"),
    ]
});

static INTEREST_PATTERNS: Lazy<Vec<(Regex, &'static str)>> = Lazy::new(|| {
    vec![
        (Regex::new(r"(?i)i'm\s+(?:interested\s+in|into|learning|studying)\s+(\w+(?:\s+\w+)?)").unwrap(), "interest"),
        (Regex::new(r"(?i)i\s+study\s+(\w+(?:\s+\w+)?)\s+(?:at|in)\s+(\w+(?:\s+\w+)?)").unwrap(), "education"),
    ]
});

/// Extract personal facts from a user message using pattern matching.
/// Returns a list of extracted fact strings.
/// This is the **fallback** when an LLM is not available for extraction.
pub fn extract_potential_facts(user_message: &str, _assistant_message: &str) -> Vec<String> {
    let mut facts = Vec::new();

    // Only extract from user messages that contain personal info signals
    let lower = user_message.to_lowercase();
    if !lower.contains("my ")
        && !(lower.contains(" i ") || lower.starts_with("i "))
        && !lower.contains("i'm")
        && !lower.contains("i am")
    {
        return facts;
    }

    // Name patterns
    for (re, _kind) in NAME_PATTERNS.iter() {
        if let Some(caps) = re.captures(user_message) {
            if let Some(name) = caps.get(1) {
                let fact = format!("User's name is {}", name.as_str().trim());
                if !facts.contains(&fact) {
                    facts.push(fact);
                }
            }
        }
    }

    // Pet patterns
    for (re, _kind) in PET_PATTERNS.iter() {
        if let Some(caps) = re.captures(user_message) {
            if let Some(pet_name) = caps.get(1) {
                let pet_type = caps.get(0).map_or("pet", |m| {
                    let text = m.as_str().to_lowercase();
                    if text.contains("dog") { "dog" }
                    else if text.contains("cat") { "cat" }
                    else if text.contains("bird") { "bird" }
                    else { "pet" }
                });
                let fact = format!("User has a {} named {}", pet_type, pet_name.as_str());
                facts.push(fact);
            }
        }
    }

    // Preference patterns
    for (re, _kind) in PREFERENCE_PATTERNS.iter() {
        if let Some(caps) = re.captures(user_message) {
            if let Some(pref) = caps.get(1) {
                let fact = format!("User likes {}", pref.as_str().trim());
                if !facts.contains(&fact) {
                    facts.push(fact);
                }
            }
        }
    }

    // Project patterns
    for (re, _kind) in PROJECT_PATTERNS.iter() {
        if let Some(caps) = re.captures(user_message) {
            if let Some(proj) = caps.get(1) {
                let proj_text = proj.as_str().trim();
                if proj_text.len() > 2 {
                    let fact = format!("User is working on {}", proj_text);
                    facts.push(fact);
                }
            }
        }
    }

    // Job patterns
    for (re, _kind) in JOB_PATTERNS.iter() {
        if let Some(caps) = re.captures(user_message) {
            if let Some(job) = caps.get(1) {
                let fact = format!("User works as {}", job.as_str().trim());
                if !facts.contains(&fact) {
                    facts.push(fact);
                }
            }
        }
    }

    // Location patterns
    for (re, _kind) in LOCATION_PATTERNS.iter() {
        if let Some(caps) = re.captures(user_message) {
            if let Some(loc) = caps.get(1) {
                let fact = format!("User is from {}", loc.as_str().trim());
                facts.push(fact);
            }
        }
    }

    // Interest patterns
    for (re, _kind) in INTEREST_PATTERNS.iter() {
        if let Some(caps) = re.captures(user_message) {
            if let Some(interest) = caps.get(1) {
                let fact = format!("User is interested in {}", interest.as_str().trim());
                if !facts.contains(&fact) {
                    facts.push(fact);
                }
            }
        }
    }

    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_name() {
        let facts = extract_potential_facts("My name is Sparsh", "Hello Sparsh!");
        assert!(facts.iter().any(|f| f.contains("Sparsh")));
    }

    #[test]
    fn test_extract_i_am_name() {
        let facts = extract_potential_facts("I am Sparsh and I need help", "Hi!");
        assert!(facts.iter().any(|f| f.contains("Sparsh")));
    }

    #[test]
    fn test_extract_pet() {
        let facts = extract_potential_facts("My dog's name is Buster", "I love dogs!");
        assert!(facts.iter().any(|f| f.contains("Buster")));
    }

    #[test]
    fn test_extract_preference() {
        let facts = extract_potential_facts("I really like pizza", "Pizza is great!");
        assert!(facts.iter().any(|f| f.contains("pizza")));
    }

    #[test]
    fn test_extract_project() {
        let facts = extract_potential_facts("I'm building a chat app", "Nice!");
        assert!(facts.iter().any(|f| f.contains("chat")));
    }

    #[test]
    fn test_no_false_positives() {
        let facts = extract_potential_facts("What is the weather like today?", "It's sunny!");
        assert!(facts.is_empty());
    }
}
