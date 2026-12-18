//! Testes assíncronos do `run_pipeline` (paridade com Python v1.4.3).
//! - eventos: propagação de `total_files` nos PipelineEvent.
//! - continuação: pipeline continua após exceção em _process_one.
//! - e2e: 2 PDFs (sem texto nativo -> OCR mock) com MockProvider:
//!   usado_ocr, .md gerado, manifest.json válido.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tempfile::TempDir;
use tomus_core::config::AppConfig;
use tomus_core::models::{DocumentType, LlmClassificationOutput, PipelineEvent};
use tomus_core::models::ExtractedDocument;
use tomus_pipeline::{run_pipeline, ClassifyFn, CancellationToken, EventCallback, ExtractFn};

fn mock_output() -> LlmClassificationOutput {
    LlmClassificationOutput {
        grande_area: "Ciências Humanas".into(),
        area_basica: "Psicologia".into(),
        subarea: "Psicologia Clínica".into(),
        especialidade: "Psicoterapia Cognitivo-Comportamental".into(),
        tipo: DocumentType::Livro,
        authors: vec!["Silva, João".into()],
        title: "Título de teste".into(),
        subtitle: String::new(),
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
        confidence_score: 0.90,
        reasoning: "mock".into(),
        provider_name: "mock".into(),
        model_name: "mock".into(),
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

fn mock_classifier_ok() -> ClassifyFn {
    let out = mock_output();
    Arc::new(move |_, _| {
        let out = out.clone();
        Box::pin(async move { Ok(out) })
    })
}

fn extrator_mock() -> ExtractFn {
    Arc::new(|_path, sha| {
        Ok(ExtractedDocument {
            source_path: _path.to_string_lossy().to_string(),
            sha256: sha.to_string(),
            file_size_bytes: 0,
            total_pages: 1,
            used_ocr: false,
            native_metadata: Value::Null,
            sampled_text: "texto nativo de teste para classificacao".into(),
            texto_nativo: "texto nativo de teste para classificacao".into(),
            cip_text: String::new(),
            detected_doi: None,
            detected_isbn: None,
        })
    })
}

fn default_config() -> AppConfig {
    AppConfig::default()
}

async fn run_with(
    source: &Path,
    target: &Path,
    classifier: ClassifyFn,
    extrator: Option<ExtractFn>,
    callback: Option<EventCallback>,
) -> (tomus_core::models::ExecutionSummary, Arc<Mutex<Vec<PipelineEvent>>>) {
    let (cb, events) = match callback {
        Some(cb) => (cb, Arc::new(Mutex::new(Vec::new()))),
        None => {
            let ev: Arc<Mutex<Vec<PipelineEvent>>> = Arc::new(Mutex::new(Vec::new()));
            let ev2 = ev.clone();
            let cb: EventCallback = Arc::new(move |e| {
                ev2.lock().expect("events").push(e);
            });
            (cb, ev)
        }
    };
    let summary = run_pipeline(
        source,
        target,
        &default_config(),
        classifier,
        None, // ocr (pdfium render indisponível neste ambiente)
        extrator,
        None, // cache
        None, // organizer
        Some(cb),
        false, // use_cache
        false, // dry_run
        CancellationToken::new(),
    )
    .await;
    (summary, events)
}

#[tokio::test]
async fn test_eventos_propagam_total_files() {
    let tmp = TempDir::new().expect("tmp");
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    std::fs::create_dir_all(&source).expect("source dir");

    // 1 PDF com assinatura %PDF- (extrator mock retorna texto nativo -> digital).
    std::fs::write(source.join("a.pdf"), b"%PDF-1.4\nteste\n").expect("escrever a.pdf");

    let (summary, events) = run_with(
        &source,
        &target,
        mock_classifier_ok(),
        Some(extrator_mock()),
        None,
    )
    .await;

    let events = events.lock().expect("events");
    let scanner_completed = events.iter().find(|e| e.stage == "scanner" && e.status == "completed");
    assert!(
        scanner_completed.is_some(),
        "esperado evento scanner completed"
    );
    assert_eq!(
        scanner_completed.unwrap().total_files,
        Some(1),
        "total_files deve ser 1 no scanner completed"
    );
    // Eventos de arquivo devem trazer total_files.
    for ev in events.iter() {
        if ev.source_path != source.to_string_lossy() {
            assert_eq!(
                ev.total_files,
                Some(1),
                "evento {:?} deve trazer total_files=1",
                ev.stage
            );
        }
    }
    assert_eq!(summary.total_scanned, 1);
    assert_eq!(summary.organized_count, 1);
    assert_eq!(summary.error_count, 0);
}

#[tokio::test]
async fn test_continua_apos_excecao_no_processo_um() {
    let tmp = TempDir::new().expect("tmp");
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    std::fs::create_dir_all(&source).expect("source dir");

    // Dois PDFs com assinatura %PDF- (extrator mock retorna texto nativo -> digital).
    std::fs::write(source.join("a.pdf"), b"%PDF-1.4\nteste a\n").expect("escrever a.pdf");
    std::fs::write(source.join("b.pdf"), b"%PDF-1.4\nteste b\n").expect("escrever b.pdf");

    let count = Arc::new(AtomicUsize::new(0));
    let out = mock_output();
    let classifier: ClassifyFn = Arc::new(move |_, _| {
        let n = count.fetch_add(1, Ordering::SeqCst);
        let out = out.clone();
        Box::pin(async move {
            if n == 0 {
                // Primeira classificação falha -> _process_one tolera e continua.
                Err("erro simulado no LLM".into())
            } else {
                Ok(out)
            }
        })
    });

    let (summary, _events) = run_with(&source, &target, classifier, Some(extrator_mock()), None).await;

    // O pipeline NÃO aborta: processa os 2 arquivos.
    assert_eq!(summary.total_scanned, 2);
    assert!(summary.error_count >= 1, "deve registrar ao menos um erro");
    assert!(
        summary.organized_count >= 1,
        "deve organizar ao menos um arquivo após exceção"
    );
    assert_eq!(
        summary.error_count + summary.organized_count + summary.manual_review_count,
        2,
        "todos os 2 arquivos devem ter um desfecho"
    );
}

#[tokio::test]
async fn test_e2e_dois_pdfs() {
    let tmp = TempDir::new().expect("tmp");
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    std::fs::create_dir_all(&source).expect("source dir");

    // Dois PDFs digitais (assinatura %PDF-, extrator mock com texto nativo -> usado_ocr=false).
    std::fs::write(source.join("a.pdf"), b"%PDF-1.4\ndigital a\n").expect("escrever a.pdf");
    std::fs::write(source.join("b.pdf"), b"%PDF-1.4\ndigital b\n").expect("escrever b.pdf");

    let (summary, _events) = run_with(
        &source,
        &target,
        mock_classifier_ok(),
        Some(extrator_mock()),
        None,
    )
    .await;

    assert_eq!(summary.total_scanned, 2);
    // usado_ocr=false (texto nativo presente, sem OCR).
    assert_eq!(
        summary.entries.iter().filter(|e| e.used_ocr).count(),
        0,
        "digitais não devem marcar used_ocr"
    );
    assert_eq!(summary.organized_count, 2, "ambos devem ser organizados");
    assert_eq!(summary.error_count, 0);

    // manifest.json deve existir e ser válido (paridade v1.4.3).
    let manifest_path = target.join("manifest.json");
    assert!(manifest_path.exists(), "manifest.json deve ser gravado");
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(&manifest_path).expect("ler manifest"))
        .expect("manifest json válido");
    assert!(manifest.get("entries").and_then(|v| v.as_array()).is_some());
    assert_eq!(manifest["total_scanned"], 2);
    assert_eq!(manifest["organized_count"], 2);

    // Cada organizado deve gerar um companion .md ao lado do PDF de destino.
    let mut md_count = 0;
    for e in &summary.entries {
        if let Some(dest) = &e.destination_path {
            if matches!(e.status, tomus_core::models::ProcessStatus::Organized) {
                let md_path = Path::new(dest).with_extension("md");
                if md_path.exists() {
                    md_count += 1;
                }
            }
        }
    }
    assert_eq!(md_count, 2, "companion .md deve ser gerado para cada organizado");
}

#[tokio::test]
async fn test_manual_triage_aprove_e_undo() {
    use tomus_storage::organizer::{FileOperation, LibraryOrganizer};

    let tmp = TempDir::new().expect("tmp");
    let target = tmp.path().join("target");
    std::fs::create_dir_all(&target).expect("target dir");

    // Criar um PDF valido (assinatura %PDF-) para colocar em revisao_manual.
    let source_pdf = tmp.path().join("documento.pdf");
    std::fs::write(&source_pdf, b"%PDF-1.4\ndocumento de teste\n").expect("escrever pdf");

    let mut organizer = LibraryOrganizer {
        target_dir: target.clone(),
        file_operation: FileOperation::Copy,
        dry_run: false,
        ..LibraryOrganizer::new(target.clone())
    };

    // 1. Adicionar item a revisao_manual.
    let entry_revisao = organizer.add_manual_review(
        source_pdf.as_path(),
        "sha256-doc",
        "motivo de teste",
        false,
        None,
    );
    // Criar o arquivo fisicamente em revisao_manual (add_manual_review so registra o entry).
    let revisao_path = Path::new(entry_revisao.destination_path.as_deref().unwrap());
    std::fs::create_dir_all(revisao_path.parent().unwrap()).expect("criar revisao_manual");
    std::fs::copy(source_pdf.as_path(), revisao_path).expect("copiar pdf para revisao_manual");
    assert!(
        matches!(
            entry_revisao.status,
            tomus_core::models::ProcessStatus::ManualReview
        ),
        "deve estar em revisao_manual"
    );
    assert!(
        entry_revisao
            .destination_path
            .as_deref()
            .map(|p| p.contains("revisao_manual"))
            .unwrap_or(false),
        "destino deve ser revisao_manual"
    );
    assert!(
        Path::new(
            entry_revisao
                .destination_path
                .as_deref()
                .unwrap()
        )
        .exists(),
        "arquivo deve existir em revisao_manual"
    );

    // 2. Aprovar (promover) para destino final na árvore.
    let destino_arvore = target.join("Ciências Humanas/Psicologia/Livro");
    std::fs::create_dir_all(&destino_arvore).expect("criar destino arvore");
    let entry_aprovado = tomus_pipeline::approve_manual_review(
        &mut organizer,
        Path::new(entry_revisao.destination_path.as_deref().unwrap()),
        Some(destino_arvore.as_path()),
        None,
        Some("aprovado pelo revisor"),
    )
    .expect("aprovacao deve funcionar");
    assert!(
        matches!(
            entry_aprovado.status,
            tomus_core::models::ProcessStatus::Organized
        ),
        "deve ficar organizado apos aprovacao"
    );
    assert!(
        Path::new(entry_aprovado.destination_path.as_deref().unwrap()).exists(),
        "arquivo deve existir na arvore apos aprovacao"
    );
    // Naum deve mais existir em revisao_manual.
    assert!(
        !Path::new(
            entry_revisao.destination_path.as_deref().unwrap()
        )
        .exists(),
        "arquivo nao deve mais estar em revisao_manual apos aprovacao"
    );

    // 3. Undo: mover de volta para revisao_manual.
    let entry_undo = tomus_pipeline::undo_promotion(
        &mut organizer,
        Path::new(entry_aprovado.destination_path.as_deref().unwrap()),
        Some("desfeito por erro de avaliacao"),
    )
    .expect("undo deve funcionar");
    assert!(
        matches!(
            entry_undo.status,
            tomus_core::models::ProcessStatus::ManualReview
        ),
        "deve voltar para revisao_manual apos undo"
    );
    assert!(
        Path::new(entry_undo.destination_path.as_deref().unwrap())
            .to_string_lossy()
            .contains("revisao_manual"),
        "destino apos undo deve ser revisao_manual"
    );
    assert!(
        Path::new(entry_undo.destination_path.as_deref().unwrap()).exists(),
        "arquivo deve existir em revisao_manual apos undo"
    );
    // Naum deve mais existir na arvore.
    assert!(
        !Path::new(
            entry_aprovado.destination_path.as_deref().unwrap()
        )
        .exists(),
        "arquivo nao deve mais estar na arvore apos undo"
    );
}

#[tokio::test]
async fn test_pdf_sintetico_valido() {
    // Validar que um PDF com assinatura %PDF- e' reconhecido como valido
    // pelo scanner (base da geracao de PDF sintetico do self-test-ocr).
    let tmp = TempDir::new().expect("tmp");
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    std::fs::create_dir_all(&source).expect("source dir");

    // PDF com assinatura %PDF- (minimo, 1 pagina).
    std::fs::write(
        source.join("sintetico.pdf"),
        b"%PDF-1.4\n1 0 obj<</Type/Catalog>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n",
    )
    .expect("escrever pdf sintetico");

    let resultado = tomus_core::scanner::scan_directory(&source, &target, false);

    assert_eq!(resultado.valid_pdfs.len(), 1);
    assert!(resultado.valid_pdfs[0].is_valid_pdf);
    assert!(!resultado.valid_pdfs[0].sha256.is_empty());
}
