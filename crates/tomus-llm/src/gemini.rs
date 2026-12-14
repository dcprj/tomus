//! Provedor Gemini via REST direto com reqwest.
//! Porte de `src/tomus/core/llm.py` (GeminiProvider) para Rust.
//! M2: stub puro (sem rede). A camada de rede fica para o M3.

use reqwest::Client;

/// Cliente Gemini.
pub struct GeminiProvider {
    _client: Client,
}

impl GeminiProvider {
    pub fn new(_client: Client) -> Self {
        Self { _client }
    }
}
