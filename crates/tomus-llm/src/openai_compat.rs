//! Base compartilhada NVIDIA/DeepSeek/Groq com cadenciamento 8k TPM.
//! Porte de `src/tomus/core/llm.py` para Rust.
//! M3: camada de rede real com reqwest (rustls-tls).

use reqwest::Client;
use serde_json::Value;
use tomus_core::models::LlmClassificationOutput;

use crate::gemini::{LlmError, value_to_classification};

/// Provedor compatível com OpenAI (NVIDIA NIM, DeepSeek, Groq).
///
/// Aplica cadenciamento de 8k TPM (tokens por minuto) para não exceder a
/// cota dos provedores compatíveis com OpenAI.
pub struct OpenAICompatProvider {
    client: Client,
    api_key: String,
    model: String,
    base_url: String,
    /// Contador simples de tokens por minuto (rastreamento aproximado).
    tpm_counter: std::sync::Mutex<TpmCounter>,
}

/// Contador de TPM (tokens por minuto).
struct TpmCounter {
    tokens_esta_minuto: u64,
    inicio_minuto: std::time::Instant,
}

impl Default for TpmCounter {
    fn default() -> Self {
        Self {
            tokens_esta_minuto: 0,
            inicio_minuto: std::time::Instant::now(),
        }
    }
}

impl Clone for TpmCounter {
    fn clone(&self) -> Self {
        Self {
            tokens_esta_minuto: self.tokens_esta_minuto,
            inicio_minuto: std::time::Instant::now(),
        }
    }
}

impl OpenAICompatProvider {
    /// Cria um novo provedor OpenAI-compat.
    pub fn new(
        client: Client,
        api_key: impl Into<String>,
        model: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Self {
        Self {
            client,
            api_key: api_key.into(),
            model: model.into(),
            base_url: base_url.into(),
            tpm_counter: std::sync::Mutex::new(TpmCounter::default()),
        }
    }

    /// Classifica um documento via OpenAI-compat chat/completions com JSON response format.
    pub async fn classify(
        &self,
        sampled_text: &str,
        system_prompt: &str,
    ) -> Result<LlmClassificationOutput, LlmError> {
        // Verificar cadenciamento TPM (8k tokens/minuto).
        self.check_tpm_budget()?;

        let url = format!("{}/chat/completions", self.base_url);

        let request_body = serde_json::json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": sampled_text}
            ],
            "response_format": {"type": "json_object"},
            "temperature": 0.0,
            "max_tokens": 4096
        });

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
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

        // Extrair o texto da resposta (choices[0].message.content).
        let text = response_json
            .get("choices")
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|t| t.as_str())
            .ok_or_else(|| LlmError::InvalidResponse(body.clone()))?;

        // Atualizar contador TPM (aproximação: chars / 4 ≈ tokens).
        let estimated_tokens = (text.len() as u64) / 4;
        self.update_tpm_counter(estimated_tokens);

        let classification_value =
            crate::parsing::_parse_classification_json(text)
                .map_err(|e| LlmError::Parse(e.to_string()))?;

        let output = value_to_classification(classification_value)?;

        Ok(output)
    }

    /// Verificar se há orçamento TPM disponível (8k tokens/minuto).
    fn check_tpm_budget(&self) -> Result<(), LlmError> {
        let mut counter = self.tpm_counter.lock().unwrap();
        let agora = std::time::Instant::now();
        if agora.duration_since(counter.inicio_minuto).as_secs() >= 60 {
            // Novo minuto: resetar contador.
            counter.inicio_minuto = agora;
            counter.tokens_esta_minuto = 0;
        }
        if counter.tokens_esta_minuto >= 8000 {
            return Err(LlmError::Transport(
                "TPM budget excedido (8k tokens/minuto)".to_string(),
            ));
        }
        Ok(())
    }

    /// Atualizar contador TPM após uma chamada.
    fn update_tpm_counter(&self, tokens: u64) {
        let mut counter = self.tpm_counter.lock().unwrap();
        counter.tokens_esta_minuto = counter.tokens_esta_minuto.saturating_add(tokens);
    }
}

impl Default for OpenAICompatProvider {
    fn default() -> Self {
        Self::new(
            reqwest::Client::new(),
            "",
            "",
            "https://api.openai.com/v1",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tpm_counter_reset_after_minute() {
        let provider = OpenAICompatProvider::new(
            reqwest::Client::new(),
            "test",
            "test",
            "http://localhost",
        );
        // Preencher o contador.
        {
            let mut c = provider.tpm_counter.lock().unwrap();
            c.tokens_esta_minuto = 8000;
        }
        // Deve falhar com TPM excedido.
        assert!(provider.check_tpm_budget().is_err());
        // Avançar o início do minuto para simular passagem de tempo.
        {
            let mut c = provider.tpm_counter.lock().unwrap();
            c.inicio_minuto = std::time::Instant::now() - std::time::Duration::from_secs(61);
        }
        // Agora deve passar.
        assert!(provider.check_tpm_budget().is_ok());
    }
}
