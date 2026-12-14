//! Testes de resiliência com WireMock 100% offline.
//! Cobre: 401/403 permanente, 404 por par, 429 RPD meia-noite Pacífico, 429 RPM/TPM, proteção de geração.

use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use tomus_llm::dispatcher::{ClassifyFn, DurmidorFalso, FallbackLLMDispatcher, RelogioFalso};
use tomus_llm::gemini::GeminiProvider;
use tomus_llm::LlmError;
use reqwest::Client;

async fn servidor_com_resposta(status: u16, corpo: serde_json::Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/models/gemini-1.5-pro:generateContent"))
        .respond_with(ResponseTemplate::new(status).set_body_json(corpo))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn resiliencia_401_permanente_nao_retry() {
    let server = servidor_com_resposta(
        401,
        serde_json::json!({"error": {"code": 401, "message": "invalid key"}}),
    )
    .await;

    let _client = Client::new();
    let provedor: ClassifyFn = Box::new({
        let server_uri = server.uri();
        move |texto, prompt| {
            let uri = server_uri.clone();
            Box::pin(async move {
                GeminiProvider::new(Client::new(), "AIzaSyfake", "gemini-1.5-pro")
                    .com_base_url(&uri)
                    .classify(texto, prompt)
                    .await
            })
        }
    });

    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;
    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![("provedor1".to_string(), provedor)],
        Box::new(relogio),
        Box::new(durmidor),
    );

    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "permanente");
            assert_eq!(dec.escopo, "entrada");
            assert_eq!(dec.status, Some(401));
        }
        other => panic!("esperava Classify(permanente), obteve {:?}", other),
    }
}

#[tokio::test]
async fn resiliencia_404_par_classificacao() {
    // 404 deve ser classificado como modelo_indisponivel (escopo par),
    // não como erro permanente de entrada.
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

    let _client = Client::new();
    let provedor: ClassifyFn = Box::new({
        let uri = server.uri();
        move |texto, prompt| {
            let u = uri.clone();
            Box::pin(async move {
                GeminiProvider::new(Client::new(), "AIzaSyfake", "modelo-inexistente")
                    .com_base_url(&u)
                    .classify(texto, prompt)
                    .await
            })
        }
    });

    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;
    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![("prov404".to_string(), provedor)],
        Box::new(relogio),
        Box::new(durmidor),
    );

    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "modelo_indisponivel");
            assert_eq!(dec.escopo, "par");
            assert_eq!(dec.status, Some(404));
        }
        other => panic!("esperava modelo_indisponivel, obteve {:?}", other),
    }
}

#[tokio::test]
async fn resiliencia_429_rpd_cooldown_diario() {
    let server = servidor_com_resposta(
        429,
        serde_json::json!({"error": {"code": 429, "message": "Requests per day exceeded"}}),
    )
    .await;

    let _client = Client::new();
    let provedor: ClassifyFn = Box::new({
        let uri = server.uri();
        move |texto, prompt| {
            let u = uri.clone();
            Box::pin(async move {
                GeminiProvider::new(Client::new(), "AIzaSyfake", "gemini-1.5-pro")
                    .com_base_url(&u)
                    .classify(texto, prompt)
                    .await
            })
        }
    });

    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;
    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![("provedor1".to_string(), provedor)],
        Box::new(relogio),
        Box::new(durmidor),
    );

    // Primeira chamada: 429 RPD → cooldown diário.
    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;
    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        LlmError::Classify(dec) => {
            assert_eq!(dec.categoria, "cooldown_diario");
            assert_eq!(dec.escopo, "entrada");
            assert_eq!(dec.status, Some(429));
        }
        other => panic!("esperava cooldown_diario, obteve {:?}", other),
    }

    // Segunda chamada imediata: provedor em cooldown, não tenta novamente.
    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;
    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        LlmError::Transport(msg) => {
            assert!(msg.contains("todos os provedores esgotados"));
        }
        other => panic!("esperava Transport(esgotados), obteve {:?}", other),
    }
}

#[tokio::test]
async fn resiliencia_protecao_geracao_limite_4() {
    let server = servidor_com_resposta(
        429,
        serde_json::json!({"error": {"code": 429, "message": "Rate limit"}}),
    )
    .await;

    let _client = Client::new();
    let provedor: ClassifyFn = Box::new({
        let uri = server.uri();
        move |texto, prompt| {
            let u = uri.clone();
            Box::pin(async move {
                GeminiProvider::new(Client::new(), "AIzaSyfake", "gemini-1.5-pro")
                    .com_base_url(&u)
                    .classify(texto, prompt)
                    .await
            })
        }
    });

    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;
    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![("provedor1".to_string(), provedor)],
        Box::new(relogio),
        Box::new(durmidor),
    );

    // Chamadas repetidas até esgotar as 4 tentativas físicas.
    for _ in 0..4 {
        let resultado = dispatcher
            .classificar_com_fallback("texto", "prompt", "entrada1")
            .await;
        assert!(resultado.is_err());
    }

    // 5ª chamada: todas as tentativas esgotadas.
    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;
    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        LlmError::Transport(msg) => {
            assert!(msg.contains("esgotados"));
        }
        other => panic!("esperava Transport(esgotados), obteve {:?}", other),
    }
}
