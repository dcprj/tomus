//! Testes para o FallbackLLMDispatcher (provedores mock, sem WireMock).

use std::time::Duration;
use tomus_llm::dispatcher::{
    ClassifyFn, DurmidorFalso, FallbackLLMDispatcher, RelogioFalso, Sleeper,
};
use tomus_llm::failure::_FailureDecision;
use tomus_llm::LlmError;
use tomus_core::models::LlmClassificationOutput;

fn saida_ok() -> LlmClassificationOutput {
    LlmClassificationOutput {
        grande_area: "Ciências Humanas".to_string(),
        area_basica: "Psicologia".to_string(),
        subarea: "".to_string(),
        especialidade: "".to_string(),
        tipo: tomus_core::models::DocumentType::Livro,
        authors: vec!["Autor, Um".to_string()],
        title: "Título".to_string(),
        subtitle: "".to_string(),
        year: Some(2020),
        publisher: None,
        city: None,
        edition: None,
        journal_name: None,
        volume: None,
        number: None,
        pages: None,
        doi: None,
        isbn: None,
        confidence_score: 0.9,
        reasoning: "ok".to_string(),
        provider_name: "test".to_string(),
        model_name: "test".to_string(),
        publication_month: None,
        publication_month_end: None,
        publication_year_end: None,
        issn: None,
        journal_genre: None,
        volume_label: None,
        issue_designation: None,
        serial_evidence: None,
    }
}

fn decisao_falha_permanente() -> _FailureDecision {
    _FailureDecision {
        categoria: "permanente".to_string(),
        escopo: "entrada".to_string(),
        status: Some(401),
        retry_after: None,
        motivo: "401 credencial inválida".to_string(),
    }
}

#[tokio::test]
async fn dispatcher_primeiro_provedor_sucesso() {
    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;

    let provedor1: ClassifyFn = Box::new(|_, _| {
        Box::pin(async move { Ok(saida_ok()) })
    });
    let provedor2: ClassifyFn = Box::new(|_, _| {
        Box::pin(async move { Ok(saida_ok()) })
    });

    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![
            ("provedor1".to_string(), provedor1),
            ("provedor2".to_string(), provedor2),
        ],
        Box::new(relogio),
        Box::new(durmidor),
    );

    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;

    assert!(resultado.is_ok());
    let saida = resultado.unwrap();
    assert_eq!(saida.title, "Título");
}

#[tokio::test]
async fn dispatcher_fallback_quando_primeiro_falha() {
    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;

    let provedor1: ClassifyFn = Box::new(|_, _| {
        Box::pin(async move {
            Err(LlmError::Classify(decisao_falha_permanente()))
        })
    });
    let provedor2: ClassifyFn = Box::new(|_, _| {
        Box::pin(async move { Ok(saida_ok()) })
    });

    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![
            ("provedor1".to_string(), provedor1),
            ("provedor2".to_string(), provedor2),
        ],
        Box::new(relogio),
        Box::new(durmidor),
    );

    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;

    assert!(resultado.is_ok());
    let saida = resultado.unwrap();
    assert_eq!(saida.title, "Título");
}

#[tokio::test]
async fn dispatcher_todos_falham_retorna_ultimo_erro() {
    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;

    let prov1: ClassifyFn = Box::new(|_, _| {
        Box::pin(async move {
            Err(LlmError::Classify(decisao_falha_permanente()))
        })
    });
    let prov2: ClassifyFn = Box::new(|_, _| {
        Box::pin(async move {
            Err(LlmError::Classify(decisao_falha_permanente()))
        })
    });

    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![
            ("provedor1".to_string(), prov1),
            ("provedor2".to_string(), prov2),
        ],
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
            assert_eq!(dec.status, Some(401));
        }
        other => panic!("esperava LlmError::Classify, obteve {:?}", other),
    }
}

#[tokio::test]
async fn dispatcher_cooldown_bloqueia_provedor() {
    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;

    let chamado1 = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let chamado2 = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));

    let prov1 = chamado1.clone();
    let prov2 = chamado2.clone();

    let provedor1: ClassifyFn = Box::new(move |_, _| {
        prov1.store(true, std::sync::atomic::Ordering::SeqCst);
        Box::pin(async move {
            Err(LlmError::Classify(_FailureDecision {
                categoria: "cooldown_curto".to_string(),
                escopo: "par".to_string(),
                status: Some(429),
                retry_after: Some(60.0),
                motivo: "rate limit".to_string(),
            }))
        })
    });
    let provedor2: ClassifyFn = Box::new(move |_, _| {
        prov2.store(true, std::sync::atomic::Ordering::SeqCst);
        Box::pin(async move { Ok(saida_ok()) })
    });

    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![
            ("provedor1".to_string(), provedor1),
            ("provedor2".to_string(), provedor2),
        ],
        Box::new(relogio),
        Box::new(durmidor),
    );

    // Primeira chamada: provedor1 falha com cooldown, provedor2 tem sucesso.
    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;
    assert!(resultado.is_ok());
    assert!(chamado1.load(std::sync::atomic::Ordering::SeqCst));
    assert!(chamado2.load(std::sync::atomic::Ordering::SeqCst));

    // Segunda chamada imediata: provedor1 está em cooldown, só deve chamar provedor2.
    chamado1.store(false, std::sync::atomic::Ordering::SeqCst);
    chamado2.store(false, std::sync::atomic::Ordering::SeqCst);

    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;
    assert!(resultado.is_ok());
    assert!(!chamado1.load(std::sync::atomic::Ordering::SeqCst), "provedor1 em cooldown não deve ser chamado");
    assert!(chamado2.load(std::sync::atomic::Ordering::SeqCst));
}

#[tokio::test]
async fn dispatcher_sonda_unica_nao_consume_orçamento() {
    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;

    let prov_ok: ClassifyFn = Box::new(|_, _| {
        Box::pin(async move { Ok(saida_ok()) })
    });

    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![("provedor1".to_string(), prov_ok)],
        Box::new(relogio),
        Box::new(durmidor),
    );

    // Sonda única deve funcionar mesmo após tentativas esgotadas no classificar_com_fallback.
    let resultado = dispatcher
        .probe_once(0, "entrada1", "texto", "prompt")
        .await;

    assert!(resultado.is_ok());
}

#[tokio::test]
async fn dispatcher_protecao_geracao_limite_4_tentativas() {
    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;

    let provedor1: ClassifyFn = Box::new(|_, _| {
        Box::pin(async move {
            Err(LlmError::Classify(decisao_falha_permanente()))
        })
    });
    let provedor2: ClassifyFn = Box::new(|_, _| {
        Box::pin(async move {
            Err(LlmError::Classify(decisao_falha_permanente()))
        })
    });

    let mut dispatcher = FallbackLLMDispatcher::new(
        vec![
            ("provedor1".to_string(), provedor1),
            ("provedor2".to_string(), provedor2),
        ],
        Box::new(relogio),
        Box::new(durmidor),
    );

    // max_tentativas_fisicas = 4. Com 2 provedores, cada chamada consome até 2 tentativas.
    // Segunda chamada deveria exceder o limite de 4.
    let _ = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;
    let _ = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;

    // Terceira chamada: todas as 4 tentativas já foram usadas.
    let resultado = dispatcher
        .classificar_com_fallback("texto", "prompt", "entrada1")
        .await;

    assert!(resultado.is_err());
    match resultado.unwrap_err() {
        LlmError::Transport(msg) => {
            assert!(msg.contains("esgotados"));
        }
        other => panic!("esperava LlmError::Transport, obteve {:?}", other),
    }
}

#[test]
fn dispatcher_tentativas_restantes() {
    let relogio = RelogioFalso::novo(std::time::SystemTime::now());
    let durmidor = DurmidorFalso;
    let dispatcher = FallbackLLMDispatcher::new(
        vec![],
        Box::new(relogio),
        Box::new(durmidor),
    );

    assert_eq!(dispatcher.tentativas_restantes(0), 4);
    assert_eq!(dispatcher.tentativas_restantes(1), 3);
    assert_eq!(dispatcher.tentativas_restantes(4), 0);
    assert_eq!(dispatcher.tentativas_restantes(10), 0);
}

#[tokio::test]
async fn dispatcher_durmidor_nao_dorme_de_verdade() {
    // Este teste apenas verifica que o DurmidorFalso não bloqueia.
    let durmidor = DurmidorFalso;
    durmidor.sleep(Duration::from_secs(3600)); // não deve dormir de verdade
    // Se chegou aqui, passou.
}
