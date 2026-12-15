//! Provedor Gemini via REST direto com reqwest.
//! Porte de `src/tomus/core/llm.py` (GeminiProvider) para Rust.
//! M3: camada de rede real com reqwest (rustls-tls) e structured output JSON.

use reqwest::Client;
use serde_json::Value;
use tomus_core::models::LlmClassificationOutput;

/// Erros da camada LLM.
#[derive(Debug, Clone, PartialEq)]
pub enum LlmError {
    /// Falha HTTP com status e corpo.
    Http { status: u16, body: String },
    /// Erro de rede/transport/timeout.
    Transport(String),
    /// Erro de parsing/serialização JSON.
    Parse(String),
    /// Provedor retornou resposta inválida/vazia.
    InvalidResponse(String),
    /// Classificação falhou (falha estruturada _classificar_falha).
    Classify(crate::failure::_FailureDecision),
}

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LlmError::Http { status, body } => write!(f, "HTTP {status}: {body}"),
            LlmError::Transport(msg) => write!(f, "transport error: {msg}"),
            LlmError::Parse(msg) => write!(f, "parse error: {msg}"),
            LlmError::InvalidResponse(msg) => write!(f, "invalid response: {msg}"),
            LlmError::Classify(dec) => write!(
                f,
                "classify failure: {} (status={:?}, retry_after={:?})",
                dec.motivo, dec.status, dec.retry_after
            ),
        }
    }
}

impl std::error::Error for LlmError {}

/// Cliente Gemini.
pub struct GeminiProvider {
    client: Client,
    api_key: String,
    model: String,
    base_url: String,
}

impl GeminiProvider {
    /// Cria um novo provedor Gemini.
    pub fn new(client: Client, api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            client,
            api_key: api_key.into(),
            model: model.into(),
            base_url: "https://generativelanguage.googleapis.com/v1beta".to_string(),
        }
    }

    /// Sobrescreve a URL base (útil para testes com WireMock).
    pub fn com_base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into();
        self
    }

    /// Classifica um documento via Gemini structured output JSON.
    pub async fn classify(
        &self,
        sampled_text: &str,
        system_prompt: &str,
    ) -> Result<LlmClassificationOutput, LlmError> {
        let url = format!("{}/models/{}:generateContent", self.base_url, self.model);

        let request_body = serde_json::json!({
            "contents": [
                {
                    "parts": [
                        {"text": system_prompt},
                        {"text": sampled_text}
                    ]
                }
            ],
            "generationConfig": {
                "responseMimeType": "application/json",
                "responseSchema": {
                    "type": "OBJECT",
                    "properties": {
                        "grande_area": {"type": "STRING"},
                        "area_basica": {"type": "STRING"},
                        "subarea": {"type": "STRING"},
                        "especialidade": {"type": "STRING"},
                        "tipo": {"type": "STRING"},
                        "authors": {"type": "ARRAY", "items": {"type": "STRING"}},
                        "title": {"type": "STRING"},
                        "subtitle": {"type": "STRING"},
                        "year": {"type": "INTEGER"},
                        "publisher": {"type": "STRING"},
                        "city": {"type": "STRING"},
                        "edicao": {"type": "STRING"},
                        "journal_name": {"type": "STRING"},
                        "volume": {"type": "STRING"},
                        "numero": {"type": "STRING"},
                        "pages": {"type": "STRING"},
                        "doi": {"type": "STRING"},
                        "isbn": {"type": "STRING"},
                        "confidence_score": {"type": "NUMBER"},
                        "reasoning": {"type": "STRING"}
                    }
                }
            }
        });

        let response = self
            .client
            .post(&url)
            .query(&[("key", &self.api_key)])
            .json(&request_body)
            .send()
            .await
            .map_err(|e| LlmError::Transport(e.to_string()))?;

        let status_code = response.status();
        let status = status_code.as_u16();
        let body = response.text().await.map_err(|e| LlmError::Transport(e.to_string()))?;

        if !status_code.is_success() {
            // Classificar a falha HTTP estruturalmente.
            if let Some(dec) = crate::failure::_classificar_falha(status as i32, &body) {
                return Err(LlmError::Classify(dec));
            }
            return Err(LlmError::Http { status, body });
        }

        let response_json: Value = serde_json::from_str(&body)
            .map_err(|e| LlmError::Parse(e.to_string()))?;

        // Extrair o texto JSON da resposta do Gemini (candidates[0].content.parts[0].text).
        let text = response_json
            .get("candidates")
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(|p| p.as_array())
            .and_then(|arr| arr.first())
            .and_then(|p| p.get("text"))
            .and_then(|t| t.as_str())
            .ok_or_else(|| LlmError::InvalidResponse(body.clone()))?;

        let classification_value = crate::parsing::_parse_classification_json(text)
            .map_err(|e| LlmError::Parse(e.to_string()))?;

        // Converter Value para LlmClassificationOutput.
        let output = value_to_classification(classification_value)?;

        Ok(output)
    }
}

/// Converter um `serde_json::Value` em `LlmClassificationOutput`.
pub fn value_to_classification(value: Value) -> Result<LlmClassificationOutput, LlmError> {
    let get_str = |v: &Value, key: &str| -> Option<String> {
        v.get(key).and_then(|x| x.as_str()).map(|s| s.to_string())
    };
    let get_i64 = |v: &Value, key: &str| -> Option<i64> {
        v.get(key).and_then(|x| x.as_i64())
    };
    let get_f64 = |v: &Value, key: &str| -> f64 {
        v.get(key).and_then(|x| x.as_f64()).unwrap_or(0.0)
    };
    let get_str_array = |v: &Value, key: &str| -> Vec<String> {
        v.get(key)
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    };

    let tipo_str = get_str(&value, "tipo").unwrap_or_else(|| "Outros".to_string());
    let tipo = match tipo_str.to_lowercase().as_str() {
        "livro" => tomus_core::models::DocumentType::Livro,
        "revista" | "revista científica" | "revista cientifica" | "periodico" | "periódico" => {
            tomus_core::models::DocumentType::Revista
        }
        "artigo" => tomus_core::models::DocumentType::Artigo,
        "tese" | "dissertação" | "tcc" | "monografia" | "tese_dissertacao" => {
            tomus_core::models::DocumentType::TeseDissertacao
        }
        _ => tomus_core::models::DocumentType::Outros,
    };

    Ok(LlmClassificationOutput {
        grande_area: get_str(&value, "grande_area").unwrap_or_default(),
        area_basica: get_str(&value, "area_basica").unwrap_or_default(),
        subarea: get_str(&value, "subarea").unwrap_or_default(),
        especialidade: get_str(&value, "especialidade").unwrap_or_default(),
        tipo,
        authors: get_str_array(&value, "authors"),
        title: get_str(&value, "title").unwrap_or_default(),
        subtitle: get_str(&value, "subtitle").unwrap_or_default(),
        year: get_i64(&value, "year"),
        publisher: get_str(&value, "publisher"),
        city: get_str(&value, "city"),
        edition: get_str(&value, "edicao"),
        journal_name: get_str(&value, "journal_name"),
        volume: get_str(&value, "volume"),
        number: get_str(&value, "numero"),
        pages: get_str(&value, "pages"),
        doi: get_str(&value, "doi"),
        isbn: get_str(&value, "isbn"),
        confidence_score: get_f64(&value, "confidence_score"),
        reasoning: get_str(&value, "reasoning").unwrap_or_default(),
        provider_name: get_str(&value, "provider_name").unwrap_or_default(),
        model_name: get_str(&value, "model_name").unwrap_or_default(),
        publication_month: get_i64(&value, "publication_month"),
        publication_month_end: get_i64(&value, "publication_month_end"),
        publication_year_end: get_i64(&value, "publication_year_end"),
        issn: get_str(&value, "issn"),
        journal_genre: get_str(&value, "journal_genre"),
        volume_label: get_str(&value, "volume_label"),
        issue_designation: get_str(&value, "issue_designation"),
        serial_evidence: get_str(&value, "serial_evidence"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_value_to_classification_minimal() {
        let json = serde_json::json!({
            "grande_area": "Ciências Humanas",
            "area_basica": "Psicologia",
            "tipo": "Livro",
            "authors": ["Silva, João"],
            "title": "Memória",
            "confidence_score": 0.95,
            "reasoning": "ok"
        });
        let out = value_to_classification(json).unwrap();
        assert_eq!(out.grande_area, "Ciências Humanas");
        assert_eq!(out.area_basica, "Psicologia");
        assert_eq!(out.tipo, tomus_core::models::DocumentType::Livro);
        assert_eq!(out.authors, vec!["Silva, João"]);
        assert_eq!(out.title, "Memória");
        assert!((out.confidence_score - 0.95).abs() < f64::EPSILON);
        assert_eq!(out.reasoning, "ok");
    }

    #[test]
    fn test_value_to_classification_defaults() {
        let json = serde_json::json!({});
        let out = value_to_classification(json).unwrap();
        assert_eq!(out.grande_area, "");
        assert_eq!(out.tipo, tomus_core::models::DocumentType::Outros);
        assert_eq!(out.confidence_score, 0.0);
    }
}
