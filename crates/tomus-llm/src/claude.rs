//! Anthropic Messages API.
//! Porte de `src/tomus/core/llm.py` (ClaudeProvider) para Rust.

use reqwest::Client;

/// Cliente Claude/Anthropic.
pub struct ClaudeProvider {
    _client: Client,
}

impl ClaudeProvider {
    pub fn new(_client: Client) -> Self {
        Self { _client }
    }
}
