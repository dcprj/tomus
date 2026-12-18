//! Anthropic Messages API.
//! Porte de `src/tomus/core/llm.py` (ClaudeProvider) para Rust.
//! M3: camada de rede real com reqwest (rustls-tls).

use reqwest::Client;
use serde_json::Value;
use tomus_core::models::LlmClassificationOutput;

use crate::gemini::{LlmError, value_to_classification};

/// Cliente Claude/Anthropic.
pub struct ClaudeProvider {
    client: Client,
    api_key: String,
    model: String,
    base_url: String,
}

impl ClaudeProvider {
    /// Cria um novo provedor Claude.
    pub fn new(
        client: Client,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        Self {
            client,
            api_key: api_key.into(),
            model: model.into(),
            base_url: "https://api.anthropic.com/v1".to_string(),
        }
    }

    /// Sobrescreve a URL base (útil para testes com WireMock).
    pub fn com_base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into();
        self
    }

    /// Classifica um documento via Anthropic Messages API.
    pub async fn classify(
        &self,
        sampled_text: &str,
        system_prompt: &str,
    ) -> Result<LlmClassificationOutput, LlmError> {
        let url = format!("{}/messages", self.base_url);

        let request_body = serde_json::json!({
            "model": self.model,
            "max_tokens": 4096,
            "system": system_prompt,
            "messages": [
                {"role": "user", "content": sampled_text}
            ],
            "temperature": 0.0
        });

        let response = self
            .client
            .post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await
            .map_err(|e| LlmError::Transport(e.to_string()))?;

        let status_code = response.status();
        let status = status_code.as_u16();
        let body = response.text().await.map_err(|e| LlmError::Transport(e.to_string()))?;

        if !status_code.is_success() {
            if let Some(dec) = crate::failure::_classificar_falha(status as i32, &body) {
                return Err(LlmError::Classify(dec));
            }
            return Err(LlmError::Http { status, body });
        }

        let response_json: Value = serde_json::from_str(&body)
            .map_err(|e| LlmError::Parse(e.to_string()))?;

        // Extrair o texto da resposta (content[0].text).
        let text = response_json
            .get("content")
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|c| c.get("text"))
            .and_then(|t| t.as_str())
            .ok_or_else(|| LlmError::InvalidResponse(body.clone()))?;

        let classification_value =
            crate::parsing::_parse_classification_json(text)
                .map_err(|e| LlmError::Parse(e.to_string()))?;

        let output = value_to_classification(classification_value)?;

        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claude_provider_creation() {
        let client = reqwest::Client::new();
        let provider = ClaudeProvider::new(client, "sk-ant-test1234567890", "claude-3-5-sonnet");
        assert_eq!(provider.api_key, "sk-ant-test1234567890");
        assert_eq!(provider.model, "claude-3-5-sonnet");
        assert_eq!(provider.base_url, "https://api.anthropic.com/v1");
    }
}
