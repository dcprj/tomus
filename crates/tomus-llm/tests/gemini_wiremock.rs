//! Testes WireMock para o provedor Gemini (100% offline, sem rede real).

use wiremock::{Mock, MockServer, ResponseTemplate};
use wiremock::matchers::{method, path};

use tomus_llm::gemini::GeminiProvider;
use reqwest::Client;

#[tokio::test]
async fn gemini_classify_ok_structured_output() {
    // Inicia o servidor WireMock em uma porta aleatória.
    let server = MockServer::start().await;

    // Registra o mock: POST para /models/gemini-1.5-pro:generateContent responde 200 com JSON.
    Mock::given(method("POST"))
        .and(path("/models/gemini-1.5-pro:generateContent"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "text": "{\"grande_area\": \"Ciências Humanas\", \"area_basica\": \"Psicologia\", \"tipo\": \"Livro\", \"authors\": [\"Silva, João\"], \"title\": \"Memória\", \"subtitle\": \"Teoria\", \"year\": 2020, \"confidence_score\": 0.95, \"reasoning\": \"Classificação baseada no conteúdo\"}"
                    }]
                }
            }]
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = GeminiProvider::new(client, "AIzaSyfakekey1234567890", "gemini-1.5-pro")
        .com_base_url(server.uri());

    let resultado = provider
        .classify(
            "Texto de exemplo sobre memória e psicologia cognitiva.",
            "Classifique o documento em grande_area, area_basica, tipo, autores, título, ano e confiança.",
        )
        .await;

    assert!(resultado.is_ok(), "classificação deve ter sucesso: {:?}", resultado.err());
    let saida = resultado.unwrap();
    assert_eq!(saida.grande_area, "Ciências Humanas");
    assert_eq!(saida.area_basica, "Psicologia");
    assert_eq!(saida.tipo, tomus_core::models::DocumentType::Livro);
    assert_eq!(saida.authors, vec!["Silva, João"]);
    assert_eq!(saida.title, "Memória");
    assert_eq!(saida.subtitle, "Teoria");
    assert_eq!(saida.year, Some(2020));
    assert!((saida.confidence_score - 0.95).abs() < f64::EPSILON);
    assert_eq!(saida.reasoning, "Classificação baseada no conteúdo");
}

#[tokio::test]
async fn gemini_classify_401_permanente() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/models/gemini-1.5-pro:generateContent"))
        .respond_with(ResponseTemplate::new(401).set_body_json(serde_json::json!({
            "error": {
                "code": 401,
                "message": "Request had invalid authentication credentials."
            }
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = GeminiProvider::new(client, "AIzaSyinvalida", "gemini-1.5-pro")
        .com_base_url(server.uri());

    let resultado = provider
        .classify("texto qualquer", "prompt qualquer")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        tomus_llm::LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "permanente");
            assert_eq!(dec.escopo, "entrada");
            assert_eq!(dec.status, Some(401));
            assert!(dec.retry_after.is_none());
        }
        other => panic!("esperava LlmError::Classify, obteve {:?}", other),
    }
}

#[tokio::test]
async fn gemini_classify_404_par() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/models/gemini-1.5-pro:generateContent"))
        .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
            "error": {
                "code": 404,
                "message": "Model not found."
            }
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = GeminiProvider::new(client, "AIzaSyfakekey1234567890", "modelo-inexistente")
        .com_base_url(server.uri());

    let resultado = provider
        .classify("texto qualquer", "prompt qualquer")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        tomus_llm::LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "modelo_indisponivel");
            assert_eq!(dec.escopo, "par");
            assert_eq!(dec.status, Some(404));
        }
        other => panic!("esperava LlmError::Classify, obteve {:?}", other),
    }
}

#[tokio::test]
async fn gemini_classify_429_rpd() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/models/gemini-1.5-pro:generateContent"))
        .respond_with(ResponseTemplate::new(429).set_body_json(serde_json::json!({
            "error": {
                "code": 429,
                "message": "Quota exceeded for quota metric 'Requests per day'."
            }
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = GeminiProvider::new(client, "AIzaSyfakekey1234567890", "gemini-1.5-pro")
        .com_base_url(server.uri());

    let resultado = provider
        .classify("texto qualquer", "prompt qualquer")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        tomus_llm::LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "cooldown_diario");
            assert_eq!(dec.escopo, "entrada");
            assert_eq!(dec.status, Some(429));
            assert!(dec.retry_after.is_some());
            assert!(dec.retry_after.unwrap() > 0.0);
        }
        other => panic!("esperava LlmError::Classify, obteve {:?}", other),
    }
}

#[tokio::test]
async fn gemini_classify_503_transitorio() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/models/gemini-1.5-pro:generateContent"))
        .respond_with(ResponseTemplate::new(503).set_body_json(serde_json::json!({
            "error": {
                "code": 503,
                "message": "The service is currently unavailable."
            }
        })))
        .mount(&server)
        .await;

    let client = Client::new();
    let provider = GeminiProvider::new(client, "AIzaSyfakekey1234567890", "gemini-1.5-pro")
        .com_base_url(server.uri());

    let resultado = provider
        .classify("texto qualquer", "prompt qualquer")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        tomus_llm::LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "transitorio");
            assert_eq!(dec.escopo, "par");
            assert_eq!(dec.status, Some(503));
        }
        other => panic!("esperava LlmError::Classify, obteve {:?}", other),
    }
}
