//! Base compartilhada NVIDIA/DeepSeek/Groq com cadenciamento 8k TPM.
//! Porte de `src/tomus/core/llm.py` para Rust.

use reqwest::Client;

/// Provedor compatível com OpenAI.
pub struct OpenAICompatProvider {
    _client: Client,
}

impl OpenAICompatProvider {
    pub fn new(_client: Client) -> Self {
        Self { _client }
    }
}
