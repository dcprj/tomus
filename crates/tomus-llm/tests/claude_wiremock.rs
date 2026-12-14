//! Testes WireMock para o provedor Claude/Anthropic.

use wiremock::{Mock, MockServer, ResponseTemplate};
use wiremock::matchers::{method, path};

use tomus_llm::claude::ClaudeProvider;
use reqwest::Client;

#[tokio::test]
async fn claude_classify_ok() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/messages"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "msg_123",
            "type": "message",
            "role": "assistant",
            "content": [{
                "type": "text",
                "text": "{\"grande_area\": \"Ciências Humanas\", \"area_basica\": \"Psicologia\", \"tipo\": \"Livro\", \"authors\": [\"Winnicott, Donald Woods\"], \"title\": \"O processo de conhecer\", \"subtitle\": \"em avaliação psicológica\", \"year\": 1971, \"confidence_score\": 0.92, \"reasoning\": \"Clássico de Winnicott\"}"
            }],
            "model": "claude-3-5-sonnet",
            "stop_reason": "end_turn"
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = ClaudeProvider::new(client, "sk-ant-fakekey1234567890", "claude-3-5-sonnet")
        .com_base_url(server.uri());

    let resultado = provider
        .classify(
            "Texto de Winnicott sobre desenvolvimento afetivo.",
            "Classifique o documento.",
        )
        .await;

    assert!(resultado.is_ok(), "classificação deve ter sucesso: {:?}", resultado.err());
    let saida = resultado.unwrap();
    assert_eq!(saida.grande_area, "Ciências Humanas");
    assert_eq!(saida.area_basica, "Psicologia");
    assert_eq!(saida.tipo, tomus_core::models::DocumentType::Livro);
    assert_eq!(saida.authors, vec!["Winnicott, Donald Woods"]);
    assert_eq!(saida.title, "O processo de conhecer");
    assert_eq!(saida.subtitle, "em avaliação psicológica");
    assert_eq!(saida.year, Some(1971));
    assert!((saida.confidence_score - 0.92).abs() < f64::EPSILON);
    assert_eq!(saida.reasoning, "Clássico de Winnicott");
}

#[tokio::test]
async fn claude_classify_403_permanente() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/messages"))
        .respond_with(ResponseTemplate::new(403).set_body_json(serde_json::json!({
            "type": "error",
            "error": {
                "type": "authentication_error",
                "message": "Invalid API key."
            }
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = ClaudeProvider::new(client, "sk-ant-invalida", "claude-3-5-sonnet")
        .com_base_url(server.uri());

    let resultado = provider
        .classify("texto", "prompt")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        tomus_llm::LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "permanente");
            assert_eq!(dec.escopo, "entrada");
            assert_eq!(dec.status, Some(403));
        }
        other => panic!("esperava LlmError::Classify, obteve {:?}", other),
    }
}
