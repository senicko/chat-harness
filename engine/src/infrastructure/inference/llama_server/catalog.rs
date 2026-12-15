/// A model the server downloads from Hugging Face.
pub(super) struct Entry {
    /// The name saved chats use.
    pub name: &'static str,
    /// The Hugging Face repository and quantization the server downloads.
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
        name: "EmbeddingGemma 2",
        reference: "ggml-org/embeddinggemma-2-GGUF:Q8_0",
        size: 309855456,
    },
    vectors: "embeddinggemma-2-q8_0",
};

pub(super) const CATALOG: [Entry; 22] = [
    Entry {
        name: "Qwen2.5 0.5B Instruct",
        reference: "Qwen/Qwen2.5-0.5B-Instruct-GGUF:Q4_K_M",
        size: 491400032,
    },
    Entry {
        name: "Qwen2.5 1.5B Instruct",
        reference: "Qwen/Qwen2.5-1.5B-Instruct-GGUF:Q4_K_M",
        size: 1117320736,
    },
    Entry {
        name: "Qwen2.5 3B Instruct",
        reference: "Qwen/Qwen2.5-3B-Instruct-GGUF:Q4_K_M",
        size: 2104932768,
    },
    Entry {
        name: "Qwen2.5 7B Instruct",
        reference: "bartowski/Qwen2.5-7B-Instruct-GGUF:Q4_K_M",
        size: 4683074240,
    },
    Entry {
        name: "Qwen2.5 Coder 0.5B Instruct",
        reference: "Qwen/Qwen2.5-Coder-0.5B-Instruct-GGUF:Q4_K_M",
        size: 491400064,
    },
    Entry {
        name: "Qwen2.5 Coder 1.5B Instruct",
        reference: "Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF:Q4_K_M",
        size: 1117320768,
    },
    Entry {
        name: "Qwen2.5 Coder 3B Instruct",
        reference: "Qwen/Qwen2.5-Coder-3B-Instruct-GGUF:Q4_K_M",
        size: 2104932800,
    },
    Entry {
        name: "Qwen2.5 Coder 7B Instruct",
        reference: "Qwen/Qwen2.5-Coder-7B-Instruct-GGUF:Q4_K_M",
        size: 4683073664,
    },
    Entry {
        name: "SmolLM2 1.7B Instruct",
        reference: "HuggingFaceTB/SmolLM2-1.7B-Instruct-GGUF:Q4_K_M",
        size: 1055609536,
    },
    Entry {
        name: "Qwen3.5 4B",
        reference: "lmstudio-community/Qwen3.5-4B-GGUF:Q4_K_M",
        size: 2707513696,
    },
    Entry {
        name: "Qwen3.5 9B",
        reference: "lmstudio-community/Qwen3.5-9B-GGUF:Q4_K_M",
        size: 5627044256,
    },
    Entry {
        name: "Qwen3.8 27B",
        reference: "lmstudio-community/Qwen3.8-27B-GGUF:Q4_K_M",
        size: 16810714336,
    },
    Entry {
        name: "Qwen3.6 35B A3B",
        reference: "lmstudio-community/Qwen3.6-35B-A3B-GGUF:Q4_K_M",
        size: 21166757728,
    },
    Entry {
        name: "Gemma 4 E2B",
        reference: "google/gemma-4-E2B-it-qat-q4_0-gguf:IT",
        size: 3349516256,
    },
    Entry {
        name: "Gemma 4 E4B",
        reference: "google/gemma-4-E4B-it-qat-q4_0-gguf:IT",
        size: 5154941280,
    },
    Entry {
        name: "Gemma 4 12B",
        reference: "google/gemma-4-12B-it-qat-q4_0-gguf:Q4_0",
        size: 6975879296,
    },
    Entry {
        name: "Gemma 4 26B A4B",
        reference: "google/gemma-4-26B-A4B-it-qat-q4_0-gguf:IT",
        size: 14439363584,
    },
    Entry {
        name: "Gemma 4 31B",
        reference: "google/gemma-4-31B-it-qat-q4_0-gguf:IT",
        size: 17651001568,
    },
    Entry {
        name: "Bielik 1.5B v3.0 Instruct",
        reference: "speakleash/Bielik-1.5B-v3.0-Instruct-GGUF:Q8_0",
        size: 1699568288,
    },
    Entry {
        name: "Bielik 4.5B v3.0 Instruct",
        reference: "speakleash/Bielik-4.5B-v3.0-Instruct-GGUF:Q8_0",
        size: 5061215424,
    },
    Entry {
        name: "Bielik Minitron 7B v3.0 Instruct",
        reference: "speakleash/Bielik-Minitron-7B-v3.0-Instruct-GGUF:Q4_K_M",
        size: 4501556256,
    },
    Entry {
        name: "Bielik 11B v3.0 Instruct",
        reference: "speakleash/Bielik-11B-v3.0-Instruct-GGUF:Q4_K_M",
        size: 6724051584,
    },
];
