#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Greeting,
    GeneralChat,
    MemoryRecall,
    DocumentQuestion,
    Coding,
}

/// Detect the user's intent from their message.
/// MemoryRecall detection is broad — it catches natural ways users ask about past conversations
/// without needing to explicitly say "remember" or "earlier".
pub fn detect_intent(message: &str) -> Intent {
    let lower = message.to_lowercase().trim().to_string();

    // ── Greetings (exact starts-with, fast path) ──────────────────────────
    if lower.starts_with("hi")
        || lower.starts_with("hello")
        || lower.starts_with("hey")
        || lower.starts_with("good morning")
        || lower.starts_with("good evening")
        || lower.starts_with("good afternoon")
        || lower.starts_with("howdy")
        || lower.starts_with("sup")
        || lower == "yo"
        || lower.starts_with("yo ")
        || lower == "hi"
        || lower == "hello"
        || lower == "hey"
        || lower == "hey there"
    {
        return Intent::Greeting;
    }

    // ── Memory Recall (implicit + explicit) ───────────────────────────────
    // Explicit recall signals
    if lower.contains("remember")
        || lower.contains("recall")
        || lower.contains("recollect")
        || lower.contains("earlier")
        || lower.contains("previously")
        || lower.contains("before")
        || lower.contains("yesterday")
        || lower.contains("last time")
        || lower.contains("previous")
        || lower.contains("you mentioned")
        || lower.contains("you said")
        || lower.contains("you told")
        || lower.contains("i mentioned")
        || lower.contains("i said")
        || lower.contains("i told")
        || lower.contains("i previously")
        || lower.contains("i earlier")
        || lower.contains("we discussed")
        || lower.contains("we talked about")
        || lower.contains("we spoke about")
        || lower.contains("we were talking")
        || lower.contains("going back to")
        || lower.contains("coming back to")
        || lower.contains("as i said")
    {
        return Intent::MemoryRecall;
    }

    // Implicit recall — questions about past content
    if lower.starts_with("what was")
        || lower.starts_with("what were")
        || lower.starts_with("what did")
        || lower.starts_with("what's the name")
        || lower.starts_with("what is the name")
        || lower.starts_with("who was")
        || lower.starts_with("who did")
        || lower.starts_with("where was")
        || lower.starts_with("where did")
    {
        return Intent::MemoryRecall;
    }

    // Personal references that strongly imply memory recall
    if (lower.contains("my ") && lower.len() < 100)
        && (lower.contains("name")
            || lower.contains("dog")
            || lower.contains("cat")
            || lower.contains("pet")
            || lower.contains("project")
            || lower.contains("startup")
            || lower.contains("company")
            || lower.contains("job")
            || lower.contains("work")
            || lower.contains("favorite")
            || lower.contains("favourite")
            || lower.contains("car")
            || lower.contains("wife")
            || lower.contains("husband")
            || lower.contains("girlfriend")
            || lower.contains("boyfriend")
            || lower.contains("partner")
            || lower.contains("son")
            || lower.contains("daughter")
            || lower.contains("child")
            || lower.contains("parent")
            || lower.contains("hobby")
            || lower.contains("interest"))
    {
        return Intent::MemoryRecall;
    }

    // Questions that refer back to context
    if (lower.contains("what about") || lower.contains("how about") || lower.contains("tell me more about"))
        && lower.len() < 80
    {
        return Intent::MemoryRecall;
    }

    // ── Document Questions ───────────────────────────────────────────────
    if lower.contains("document")
        || lower.contains("pdf")
        || lower.contains("file")
        || lower.contains("uploaded")
        || lower.contains("attachment")
        || lower.contains("the document")
        || lower.contains("the file")
        || lower.contains("the pdf")
        || lower.contains("upload")
    {
        return Intent::DocumentQuestion;
    }

    // ── Coding ───────────────────────────────────────────────────────────
    if lower.contains("code")
        || lower.contains("function")
        || lower.contains("rust")
        || lower.contains("python")
        || lower.contains("javascript")
        || lower.contains("typescript")
        || lower.contains("write a")
        || lower.contains("implement")
        || lower.contains("algorithm")
        || lower.contains("debug")
        || lower.contains("compile")
        || lower.contains("syntax")
        || lower.contains("programming")
        || lower.contains("script")
    {
        return Intent::Coding;
    }

    // ── General Chat (catch-all) ─────────────────────────────────────────
    Intent::GeneralChat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_greetings() {
        assert_eq!(detect_intent("hi"), Intent::Greeting);
        assert_eq!(detect_intent("Hi there!"), Intent::Greeting);
        assert_eq!(detect_intent("hey"), Intent::Greeting);
    }

    #[test]
    fn test_explicit_memory_recall() {
        assert_eq!(detect_intent("what did I say yesterday?"), Intent::MemoryRecall);
        assert_eq!(detect_intent("you mentioned my project earlier"), Intent::MemoryRecall);
        assert_eq!(detect_intent("we discussed this before"), Intent::MemoryRecall);
        assert_eq!(detect_intent("remember what I said about Rust?"), Intent::MemoryRecall);
    }

    #[test]
    fn test_implicit_memory_recall() {
        assert_eq!(detect_intent("what was the name of my dog?"), Intent::MemoryRecall);
        assert_eq!(detect_intent("what did I ask you last time?"), Intent::MemoryRecall);
        assert_eq!(detect_intent("my project"), Intent::MemoryRecall);
        assert_eq!(detect_intent("tell me more about my startup"), Intent::MemoryRecall);
    }

    #[test]
    fn test_personal_reference_memory() {
        assert_eq!(detect_intent("my name"), Intent::MemoryRecall);
        assert_eq!(detect_intent("my dog's name"), Intent::MemoryRecall);
        assert_eq!(detect_intent("what was my project called?"), Intent::MemoryRecall);
    }

    #[test]
    fn test_document_questions() {
        assert_eq!(detect_intent("what's in the PDF I uploaded?"), Intent::DocumentQuestion);
        assert_eq!(detect_intent("tell me about the document"), Intent::DocumentQuestion);
    }

    #[test]
    fn test_coding() {
        assert_eq!(detect_intent("write a Rust function"), Intent::Coding);
        assert_eq!(detect_intent("how to implement a linked list?"), Intent::Coding);
    }

    #[test]
    fn test_general_chat() {
        assert_eq!(detect_intent("how's the weather?"), Intent::GeneralChat);
        assert_eq!(detect_intent("tell me a joke"), Intent::GeneralChat);
        assert_eq!(detect_intent("what is the capital of France?"), Intent::GeneralChat);
    }

    #[test]
    fn test_short_greeting_not_memory() {
        // "hi" should be a greeting, not memory recall
        assert_eq!(detect_intent("hi"), Intent::Greeting);
        assert_eq!(detect_intent("hello"), Intent::Greeting);
    }
}
