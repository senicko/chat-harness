/// A model the server downloads from Hugging Face.
pub(super) struct Entry {
    /// The Hugging Face repository and quantization the server downloads. Saved chats use it as
    /// the model ID.
    pub reference: &'static str,
    /// The download size in bytes.
    pub size: u64,
}

/// A model that turns text into vectors.
pub(super) struct EmbeddingEntry {
    pub download: Entry,
    /// The model name stored with each vector.
    pub vectors: &'static str,
}

pub(super) const EMBEDDING: EmbeddingEntry = EmbeddingEntry {
    download: Entry {
        reference: "ggml-org/embeddinggemma-2-GGUF:Q8_0",
        size: 309855456,
    },
    vectors: "embeddinggemma-2-q8_0",
};

pub(super) const CATALOG: [Entry; 22] = [
    Entry {
        reference: "Qwen/Qwen2.5-0.5B-Instruct-GGUF:Q4_K_M",
        size: 491400032,
    },
    Entry {
        reference: "Qwen/Qwen2.5-1.5B-Instruct-GGUF:Q4_K_M",
        size: 1117320736,
    },
    Entry {
        reference: "Qwen/Qwen2.5-3B-Instruct-GGUF:Q4_K_M",
        size: 2104932768,
    },
    Entry {
        reference: "bartowski/Qwen2.5-7B-Instruct-GGUF:Q4_K_M",
        size: 4683074240,
    },
    Entry {
        reference: "Qwen/Qwen2.5-Coder-0.5B-Instruct-GGUF:Q4_K_M",
        size: 491400064,
    },
    Entry {
        reference: "Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF:Q4_K_M",
        size: 1117320768,
    },
    Entry {
        reference: "Qwen/Qwen2.5-Coder-3B-Instruct-GGUF:Q4_K_M",
        size: 2104932800,
    },
    Entry {
        reference: "Qwen/Qwen2.5-Coder-7B-Instruct-GGUF:Q4_K_M",
        size: 4683073664,
    },
    Entry {
        reference: "HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF:Q4_K_M",
        size: 1055609536,
    },
    Entry {
        reference: "lmstudio-community/Qwen3.5-4B-GGUF:Q4_K_M",
        size: 2707513696,
    },
    Entry {
        reference: "lmstudio-community/Qwen3.5-9B-GGUF:Q4_K_M",
        size: 5627044256,
    },
    Entry {
        reference: "lmstudio-community/Qwen3.8-27B-GGUF:Q4_K_M",
        size: 16810714336,
    },
    Entry {
        reference: "lmstudio-community/Qwen3.6-35B-A3B-GGUF:Q4_K_M",
        size: 21166757728,
    },
    Entry {
        reference: "google/gemma-4-E2B-it-qat-q4_0-gguf:IT",
        size: 3349516256,
    },
    Entry {
        reference: "google/gemma-4-E4B-it-qat-q4_0-gguf:IT",
        size: 5154941280,
    },
    Entry {
        reference: "google/gemma-4-12B-it-qat-q4_0-gguf:Q4_0",
        size: 6975879296,
    },
    Entry {
        reference: "google/gemma-4-26B-A4B-it-qat-q4_0-gguf:IT",
        size: 14439363584,
    },
    Entry {
        reference: "google/gemma-4-31B-it-qat-q4_0-gguf:IT",
        size: 17651001568,
    },
    Entry {
        reference: "speakleash/Bielik-1.5B-v3.0-Instruct-GGUF:Q8_0",
        size: 1699568288,
    },
    Entry {
        reference: "speakleash/Bielik-4.5B-v3.0-Instruct-GGUF:Q8_0",
        size: 5061215424,
    },
    Entry {
        reference: "speakleash/Bielik-Minitron-7B-v3.0-Instruct-GGUF:Q4_K_M",
        size: 4501556256,
    },
    Entry {
        reference: "speakleash/Bielik-11B-v3.0-Instruct-GGUF:Q4_K_M",
        size: 6724051584,
    },
];
