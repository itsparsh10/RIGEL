//! Curated downloadable models for RIGEL — MK-I (pen-drive friendly).

use crate::model_catalog::CatalogModel;

pub fn catalog_entries() -> Vec<CatalogModel> {
    vec![

        // ── 300 MB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "smollm2-360m".to_string(),
            name: "SmolLM2 360M Instruct".to_string(),
            description: "Starter sample model. Proves the system works. Fast but limited context. Cannot be deleted.".to_string(),
            size_label: "~300 MB".to_string(),
            filename: "SmolLM2-360M-Instruct-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/bartowski/SmolLM2-360M-Instruct-GGUF/resolve/main/SmolLM2-360M-Instruct-Q4_K_M.gguf".to_string(),
            tags: vec!["Starter".to_string(), "Sample".to_string(), "Fast".to_string()],
        },
        // ── 320 MB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "h2o-danube3-500m".to_string(),
            name: "H2O Danube3 500M Chat".to_string(),
            description: "Purpose-built chatbot for basic hardware. Very light and fast.".to_string(),
            size_label: "~320 MB".to_string(),
            filename: "H2O-Danube3-500M-Chat-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/bartowski/h2o-danube3-500m-chat-GGUF/resolve/main/h2o-danube3-500m-chat-Q4_K_M.gguf".to_string(),
            tags: vec!["Chat".to_string(), "Light".to_string()],
        },
        // ── 350 MB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "qwen-0.5b-instruct".to_string(),
            name: "Qwen2.5 0.5B Instruct".to_string(),
            description: "Ultra-fast. Good for basic chat. Weak on long memory recall.".to_string(),
            size_label: "~350 MB".to_string(),
            filename: "Qwen2.5-0.5B-Instruct-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf".to_string(),
            tags: vec!["Fast".to_string(), "Light".to_string()],
        },
        // ── 469 MB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "qwen-0.5b-coder".to_string(),
            name: "Qwen2.5 Coder 0.5B".to_string(),
            description: "Fast code snippets only. Extremely light coding assistant.".to_string(),
            size_label: "~469 MB".to_string(),
            filename: "Qwen2.5-Coder-0.5B-Instruct-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/Qwen/Qwen2.5-Coder-0.5B-Instruct-GGUF/resolve/main/qwen2.5-coder-0.5b-instruct-q4_k_m.gguf".to_string(),
            tags: vec!["Code".to_string(), "Fast".to_string()],
        },
        // ── 770 MB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "llama-3.2-1b".to_string(),
            name: "Llama 3.2 1B Instruct".to_string(),
            description: "Meta edge model. 128k context. Excellent for basic chat and RAG.".to_string(),
            size_label: "~770 MB".to_string(),
            filename: "Llama-3.2-1B-Instruct-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/bartowski/Llama-3.2-1B-Instruct-GGUF/resolve/main/Llama-3.2-1B-Instruct-Q4_K_M.gguf".to_string(),
            tags: vec!["Meta".to_string(), "RAG".to_string(), "Chat".to_string()],
        },
        // ── 1.0 GB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "qwen-1.5b-coder".to_string(),
            name: "Qwen2.5 Coder 1.5B Instruct".to_string(),
            description: "Exceptional coding assistant: programming reasoning, multi-language coding. Top 1.5B pick.".to_string(),
            size_label: "~1.0 GB".to_string(),
            filename: "qwen2.5-coder-1.5b-instruct-q4_k_m.gguf".to_string(),
            url: "https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/resolve/main/qwen2.5-coder-1.5b-instruct-q4_k_m.gguf".to_string(),
            tags: vec!["Recommended".to_string(), "Chat".to_string(), "Code".to_string()],
        },
        CatalogModel {
            id: "qwen-1.5b-instruct".to_string(),
            name: "Qwen2.5 1.5B Instruct".to_string(),
            description: "Best memory + chat balance. Recommended for RIGEL — MK-I recall.".to_string(),
            size_label: "~1.0 GB".to_string(),
            filename: "Qwen2.5-1.5B-Instruct-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf".to_string(),
            tags: vec!["Recommended".to_string(), "Memory".to_string(), "Best".to_string()],
        },
        // ── 1.6 GB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "gemma-2-2b".to_string(),
            name: "Gemma 2 2B Instruct".to_string(),
            description: "Feels smarter than size suggests. High quality daily chat model.".to_string(),
            size_label: "~1.6 GB".to_string(),
            filename: "gemma-2-2b-it-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/bartowski/gemma-2-2b-it-GGUF/resolve/main/gemma-2-2b-it-Q4_K_M.gguf".to_string(),
            tags: vec!["Recommended".to_string(), "Google".to_string(), "Chat".to_string()],
        },
        // ── 1.9 GB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "qwen-3b-instruct".to_string(),
            name: "Qwen2.5 3B Instruct".to_string(),
            description: "Very capable mid-sized model. Good balance of speed and logic.".to_string(),
            size_label: "~1.9 GB".to_string(),
            filename: "Qwen2.5-3B-Instruct-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/Qwen/Qwen2.5-3B-Instruct-GGUF/resolve/main/qwen2.5-3b-instruct-q4_k_m.gguf".to_string(),
            tags: vec!["Chat".to_string(), "Logic".to_string()],
        },
        // ── 2.0 GB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "llama-3.2-3b".to_string(),
            name: "Llama 3.2 3B Instruct".to_string(),
            description: "Meta edge model. Amazing conversational capabilities and reasoning.".to_string(),
            size_label: "~2.0 GB".to_string(),
            filename: "Llama-3.2-3B-Instruct-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/bartowski/Llama-3.2-3B-Instruct-GGUF/resolve/main/Llama-3.2-3B-Instruct-Q4_K_M.gguf".to_string(),
            tags: vec!["Recommended".to_string(), "Meta".to_string(), "Chat".to_string()],
        },
        // ── 2.2 GB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "phi-3.5-mini".to_string(),
            name: "Phi-3.5 Mini Instruct".to_string(),
            description: "Microsoft 3.8B. Strong logic and coding. Needs 8 GB+ RAM.".to_string(),
            size_label: "~2.2 GB".to_string(),
            filename: "Phi-3.5-mini-instruct-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/bartowski/Phi-3.5-mini-instruct-GGUF/resolve/main/Phi-3.5-mini-instruct-Q4_K_M.gguf".to_string(),
            tags: vec!["Code".to_string(), "Reasoning".to_string()],
        },
        // ── 2.8 GB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "minicpm3-4b".to_string(),
            name: "MiniCPM3 4B Instruct".to_string(),
            description: "Outperforms many 7B models. Excellent bilingual capabilities.".to_string(),
            size_label: "~2.8 GB".to_string(),
            filename: "minicpm3-4b-q4_k_m.gguf".to_string(),
            url: "https://huggingface.co/openbmb/MiniCPM3-4B-GGUF/resolve/main/minicpm3-4b-q4_k_m.gguf".to_string(),
            tags: vec!["Chat".to_string(), "Bilingual".to_string()],
        },
        // ── 4.7 GB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "llama-3.1-8b".to_string(),
            name: "Llama 3.1 8B Instruct".to_string(),
            description: "Meta standard 8B parameter model. Highly robust instruction solver.".to_string(),
            size_label: "~4.7 GB".to_string(),
            filename: "Meta-Llama-3.1-8B-Instruct-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/bartowski/Meta-Llama-3.1-8B-Instruct-GGUF/resolve/main/Meta-Llama-3.1-8B-Instruct-Q4_K_M.gguf".to_string(),
            tags: vec!["Meta".to_string(), "Standard".to_string()],
        },
        // ── 5.4 GB ────────────────────────────────────────────────────────
        CatalogModel {
            id: "gemma-2-9b".to_string(),
            name: "Gemma 2 9B Instruct".to_string(),
            description: "Google's best 9B model. Extremely analytical reasoning. High resource requirement.".to_string(),
            size_label: "~5.4 GB".to_string(),
            filename: "gemma-2-9b-it-Q4_K_M.gguf".to_string(),
            url: "https://huggingface.co/bartowski/gemma-2-9b-it-GGUF/resolve/main/gemma-2-9b-it-Q4_K_M.gguf".to_string(),
            tags: vec!["Google".to_string(), "Analytical".to_string()],
        },
    ]
}
