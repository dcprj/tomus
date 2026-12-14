//! Testes WireMock para o provedor OpenAI-compat (NVIDIA/DeepSeek/Groq).

use wiremock::{Mock, MockServer, ResponseTemplate};
use wiremock::matchers::{method, path};

use tomus_llm::openai_compat::OpenAICompatProvider;
use reqwest::Client;

#[tokio::test]
async fn openai_compat_classify_ok() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "chatcmpl-123",
            "object": "chat.completion",
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "{\"grande_area\": \"Ciências Exatas\", \"area_basica\": \"Ciência da Computação\", \"tipo\": \"Artigo\", \"authors\": [\"Santos, Maria\"], \"title\": \"Sistemas Operacionais\", \"subtitle\": \"Introdução\", \"year\": 1986, \"confidence_score\": 0.88, \"reasoning\": \"Artigo sobre SO\"}"
                }
            }]
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = OpenAICompatProvider::new(
        client,
        "nvapi-fakekey1234567890",
        "nvidia/llama-3.1",
        server.uri(),
    );

    let resultado = provider
        .classify(
            "Texto sobre sistemas operacionais.",
            "Classifique o documento.",
        )
        .await;

    assert!(resultado.is_ok(), "classificação deve ter sucesso: {:?}", resultado.err());
    let saida = resultado.unwrap();
    assert_eq!(saida.grande_area, "Ciências Exatas");
    assert_eq!(saida.area_basica, "Ciência da Computação");
    assert_eq!(saida.tipo, tomus_core::models::DocumentType::Artigo);
    assert_eq!(saida.authors, vec!["Santos, Maria"]);
    assert_eq!(saida.title, "Sistemas Operacionais");
    assert_eq!(saida.year, Some(1986));
    assert!((saida.confidence_score - 0.88).abs() < f64::EPSILON);
}

#[tokio::test]
async fn openai_compat_classify_401_permanente() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(401).set_body_json(serde_json::json!({
            "error": {
                "message": "Incorrect API key provided.",
                "type": "invalid_request_error"
            }
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = OpenAICompatProvider::new(
        client,
        "nvapi-invalida",
        "modelo",
        server.uri(),
    );

    let resultado = provider
        .classify("texto", "prompt")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        tomus_llm::LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "permanente");
            assert_eq!(dec.escopo, "entrada");
            assert_eq!(dec.status, Some(401));
        }
        other => panic!("esperava LlmError::Classify, obteve {:?}", other),
    }
}

#[tokio::test]
async fn openai_compat_classify_429_rpm() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(429).set_body_json(serde_json::json!({
            "error": {
                "message": "Rate limit reached for requests per minute.",
                "type": "rate_limit_error"
            }
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = OpenAICompatProvider::new(
        client,
        "nvapi-fakekey1234567890",
        "modelo",
        server.uri(),
    );

    let resultado = provider
        .classify("texto", "prompt")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        tomus_llm::LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "transitorio");
            assert_eq!(dec.escopo, "par");
            assert_eq!(dec.status, Some(429));
        }
        other => panic!("esperava LlmError::Classify, obteve {:?}", other),
    }
}
