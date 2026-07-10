
#[cfg(test)]
mod tests {
    use core_lib::intent_detector::{detect_intent, Intent};

    #[test]
    fn test_detect_greeting() {
        assert_eq!(detect_intent("hi"), Intent::Greeting);
        assert_eq!(detect_intent("hello there!"), Intent::Greeting);
        assert_eq!(detect_intent("hey"), Intent::Greeting);
        assert_eq!(detect_intent("good morning"), Intent::Greeting);
    }

    #[test]
    fn test_detect_memory_recall() {
        assert_eq!(detect_intent("what's my dog's name?"), Intent::MemoryRecall);
        assert_eq!(detect_intent("remember what I said yesterday?"), Intent::MemoryRecall);
    }

    #[test]
    fn test_detect_document_question() {
        assert_eq!(detect_intent("what's in the PDF I uploaded?"), Intent::DocumentQuestion);
        assert_eq!(detect_intent("tell me about the document"), Intent::DocumentQuestion);
    }

    #[test]
    fn test_detect_coding() {
        assert_eq!(detect_intent("write a Rust function to add two numbers"), Intent::Coding);
        assert_eq!(detect_intent("how to implement a linked list in Python"), Intent::Coding);
    }

    #[test]
    fn test_detect_general_chat() {
        assert_eq!(detect_intent("how's the weather?"), Intent::GeneralChat);
        assert_eq!(detect_intent("tell me a joke"), Intent::GeneralChat);
    }
}
