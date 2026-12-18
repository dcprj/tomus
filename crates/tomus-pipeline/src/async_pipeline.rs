//! Pipeline assíncrono de 5 estágios do Tomus v2.0 (Rust).
//!
//! Porte de `src/tomus/core/pipeline.py` (run_pipeline + _process_one + _emit)
//! para Tokio, com:
//! - PipelineEvent com paridade de eventos do _emit (inicio, arquivo, progresso, erro, fim — total_files).
//! - run_pipeline async: scanner -> cache -> extrato nativo (janela 10+5) -> OCR seletivo -> LLM -> organizer.
//! - spawn_blocking para PDF/OCR (nunca bloqueia o runtime tokio); semáforo OCR (padrão 1); CancellationToken cooperativo.
//! - Regra ouro: nunca segurar lock durante rede ou OCR.
//! - _process_one tolerante a erro: falha de um arquivo não aborta o lote.
//! - Métricas de fim: ExecutionSummary + FileManifestEntry (serde, paridade manifest.json v1.4.3).

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tokio::sync::Semaphore;
use tomus_core::cache::CacheEntry;
use tomus_pdf::identifiers::{extract_doi, extract_isbn};
use tomus_core::models::{
    ExecutionSummary, ExtractedDocument, FileManifestEntry, LlmClassificationOutput,
    PipelineEvent, ProcessStatus,
};
use tomus_core::scanner::{scan_directory, ScannedFile};
use tomus_core::taxonomy::get_taxonomy_version;
use tomus_ocr::OcrProcessor;
use tomus_pdf::PdfExtractor;
use tomus_storage::organizer::{LibraryOrganizer, FileOperation};
use crate::{
    apply_canonical_normalization, apply_enrichment_rules, classification_to_dict, organizer_filename,
};

/// Tipo de função de classificação assíncrona (injetável: provedor real ou mock).
/// Recebe (sampled_text, cip_text) e retorna LlmClassificationOutput.
pub type ClassifyFn = Arc<
    dyn Fn(&str, &str)
        -> Pin<Box<dyn Future<Output = Result<LlmClassificationOutput, String>> + Send + 'static>>
        + Send
        + Sync,
>;

/// Callback de evento de pipeline (paridade com EventCallback do Python).
pub type EventCallback = Arc<dyn Fn(PipelineEvent) + Send + Sync>;

/// Função de extração nativa de PDF (injetável; padrão usa `tomus-pdf`/pdfium).
/// Recebe (caminho_pdf, sha256) e retorna o `ExtractedDocument`.
pub type ExtractFn = Arc<
    dyn Fn(&Path, &str) -> anyhow::Result<ExtractedDocument> + Send + Sync,
>;

/// Cancellation token cooperativo (Arc<AtomicBool>).
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    inner: Arc<AtomicBool>,
}

impl CancellationToken {
    pub fn new() -> Self {
        Self { inner: Arc::new(AtomicBool::new(false)) }
    }
    pub fn is_set(&self) -> bool {
        self.inner.load(Ordering::SeqCst)
    }
    pub fn cancel(&self) {
        self.inner.store(true, Ordering::SeqCst);
    }
}

/// Contexto compartilhado entre workers (protege organizer + cache).
/// O lock é curto e nunca abrange rede/OCR (regra ouro).
struct PipelineCtx {
    organizer: Mutex<LibraryOrganizer>,
    cache: Mutex<Option<tomus_core::cache::FileCache>>,
    completed_count: Mutex<usize>,
    ocr_semaphore: Semaphore,
}

impl PipelineCtx {
    fn new(
        organizer: LibraryOrganizer,
        ocr_concurrency: usize,
        cache: Option<tomus_core::cache::FileCache>,
    ) -> Self {
        Self {
            organizer: Mutex::new(organizer),
            cache: Mutex::new(cache),
            completed_count: Mutex::new(0),
            ocr_semaphore: Semaphore::new(ocr_concurrency.max(1)),
        }
    }
}

/// Emite um evento de pipeline, se houver callback. Nunca propaga erros do callback.
#[allow(clippy::too_many_arguments)]
fn emit_event(
    callback: &Option<EventCallback>,
    stage: &str,
    source_path: &Path,
    status: &str,
    message: impl Into<String>,
    total_files: Option<usize>,
    completed_files: Option<usize>,
    sha256: Option<&str>,
    classification: Option<&Value>,
    destination_path: Option<&Path>,
) {
    let Some(cb) = callback else { return };
    let message = message.into();
    let ev = PipelineEvent {
        stage: stage.to_string(),
        source_path: source_path.to_string_lossy().to_string(),
        destination_path: destination_path.map(|p| p.to_string_lossy().to_string()),
        sha256: sha256.map(|s| s.to_string()),
        status: status.to_string(),
        message,
        total_files: total_files.map(|n| n as i64),
        completed_files: completed_files.map(|n| n as i64),
        classification: classification.cloned(),
        timestamp: chrono::Utc::now().to_rfc3339(),
    };
    // O callback do usuário não deve derrubar o pipeline.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || cb(ev)));
}

/// Incrementa o contador de concluídos e retorna o valor.
fn completed_inc(ctx: &PipelineCtx) -> usize {
    let mut n = ctx.completed_count.lock().expect("completed_count lock");
    *n += 1;
    *n
}

/// Emitir evento terminal de progresso (com completed_files e total_files).
#[allow(clippy::too_many_arguments)]
fn emit_terminal(
    ctx: &PipelineCtx,
    callback: &Option<EventCallback>,
    stage: &str,
    source_path: &Path,
    status: &str,
    message: impl Into<String>,
    sha256: &str,
    total_files: usize,
    classification: Option<&Value>,
    destination_path: Option<&Path>,
) {
    let comp = completed_inc(ctx);
    let message = message.into();
    emit_event(
        callback,
        stage,
        source_path,
        status,
        message,
        Some(total_files),
        Some(comp),
        Some(sha256),
        classification,
        destination_path,
    );
}

// ---------------------------------------------------------------------------
// run_pipeline (estágio 1: scanner + orquestração)
// ---------------------------------------------------------------------------

/// Executa o pipeline completo de 5 estágios de forma assíncrona.
///
/// Parâmetros:
/// - `source`, `target`: diretórios de origem e destino.
/// - `config`: configuração (confidence_min, workers, file_operation, use_cache).
/// - `classifier`: função assíncrona de classificação LLM (injetável; teste usa MockProvider).
/// - `ocr`: processador OCR opcional (obrigatório para PDFs escaneados).
/// - `cache`: cache opcional de classificações.
/// - `organizador`: organizer opcional (criado se ausente).
/// - `callback`: callback de eventos (PipelineEvent).
/// - `use_cache`, `dry_run`: flags de operação.
/// - `cancel`: CancellationToken cooperativo.
/// - `extrator`: função de extração nativa opcional (padrão usa tomus-pdf/pdfium;
///   injetável em testes para não depender de pdfium).
#[allow(clippy::too_many_arguments)]
pub async fn run_pipeline(
    source: &Path,
    target: &Path,
    config: &tomus_core::config::AppConfig,
    classifier: ClassifyFn,
    ocr: Option<Arc<OcrProcessor>>,
    extrator: Option<ExtractFn>,
    mut cache: Option<tomus_core::cache::FileCache>,
    mut organizer: Option<LibraryOrganizer>,
    callback: Option<EventCallback>,
    use_cache: bool,
    dry_run: bool,
    cancel: CancellationToken,
) -> ExecutionSummary {
    let emit = &callback;
    let source = source.to_path_buf();
    let target = target.to_path_buf();

    let taxonomy_version = get_taxonomy_version();
    let model_name = config.llm.model.clone();
    let workers = config.general.workers.max(1) as usize;
    let ocr_concurrency = 1; // semáforo OCR padrão 1 (regra: serializar OCR)

    let file_op = match config.general.file_operation.as_str() {
        "move" => FileOperation::Move,
        _ => FileOperation::Copy,
    };

    if organizer.is_none() {
        organizer = Some(LibraryOrganizer {
            target_dir: target.clone(),
            file_operation: file_op,
            dry_run,
            ..LibraryOrganizer::new(target.clone())
        });
    }
    // Ajustar file_operation/dry_run quando o organizer já vem injetado.
    let mut organizer = organizer.expect("organizer");
    organizer.file_operation = file_op;
    organizer.dry_run = dry_run;

    if cache.is_none() && use_cache {
        cache = Some(tomus_core::cache::FileCache::new(true, None));
    }

    let ctx = Arc::new(PipelineCtx::new(organizer, ocr_concurrency, cache.take()));

    // --- Estágio 1: Scanner (síncrono, bloqueia pouco; rodar em spawn_blocking) ---
    emit_event(
        emit,
        "scanner",
        &source,
        "started",
        "Varredura do diretório de origem",
        None,
        None,
        None,
        None,
        None,
    );
    let scan_result = {
        let source = source.clone();
        let target = target.clone();
        let recursive = config.general.recursive;
        tokio::task::spawn_blocking(move || scan_directory(&source, &target, recursive))
            .await
            .expect("scan_directory panicou")
    };

    for ignored in &scan_result.ignored_non_pdf {
        emit_event(
            emit,
            "scanner",
            ignored.path.as_path(),
            ProcessStatus::IgnoredNonPdf.as_str(),
            "Não é um PDF válido",
            None,
            None,
            None,
            None,
            None,
        );
    }

    let valid_pdfs = scan_result.valid_pdfs;
    let total_files = valid_pdfs.len();
    emit_event(
        emit,
        "scanner",
        &source,
        "completed",
        format!(
            "{total_files} PDF(s) válido(s), {} ignorado(s)",
            scan_result.ignored_non_pdf.len()
        ),
        Some(total_files),
        None,
        None,
        None,
        None,
    );

    if valid_pdfs.is_empty() {
        let o = ctx.organizer.lock().expect("organizer lock");
        let summary = o.finalize(scan_result.ignored_non_pdf.len() as i64);
        drop(o);
        emit_event(
            emit,
            "pipeline",
            &target,
            "completed",
            format!(
                "{} organizado(s), {} revisão manual",
                summary.organized_count, summary.manual_review_count
            ),
            Some(total_files),
            None,
            None,
            None,
            None,
        );
        return summary;
    }

    // --- Estágios 2-5: processar cada PDF ---
    if workers > 1 {
        // Paralelismo limitado: processar em chunks para não saturar o semáforo OCR.
        let mut remaining: Vec<ScannedFile> = valid_pdfs;
        while !remaining.is_empty() {
            if cancel.is_set() {
                break;
            }
            let chunk: Vec<_> = remaining.drain(..workers.min(remaining.len())).collect();
            let handles: Vec<_> = chunk
                .into_iter()
                .map(|scanned| {
                    process_one(
                        scanned,
                        config,
                        &target,
                        classifier.clone(),
                        ocr.clone(),
                        extrator.clone(),
                        ctx.clone(),
                        emit.clone(),
                        cancel.clone(),
                        total_files,
                        taxonomy_version,
                        &model_name,
                    )
                })
                .collect();
            for h in handles {
                let _ = h.await;
                if cancel.is_set() {
                    break;
                }
            }
        }
    } else {
        for scanned in valid_pdfs {
            if cancel.is_set() {
                break;
            }
            let _ = process_one(
                scanned,
                config,
                &target,
                classifier.clone(),
                ocr.clone(),
                extrator.clone(),
                ctx.clone(),
                emit.clone(),
                cancel.clone(),
                total_files,
                taxonomy_version,
                &model_name,
            )
            .await;
        }
    }

    // Erros de varredura (sem caminho de arquivo).
    for err in &scan_result.errors {
        let mut o = ctx.organizer.lock().expect("organizer lock");
        o.entries.push(FileManifestEntry {
            source_path: String::new(),
            destination_path: None,
            sha256: String::new(),
            status: ProcessStatus::Error,
            used_ocr: false,
            texto_extraido: false,
            classification: None,
            error_message: Some(err.clone()),
        });
        o._error_count += 1;
        drop(o);
    }

    let o = ctx.organizer.lock().expect("organizer lock");
    let summary = o.finalize(total_files as i64);
    drop(o);
    emit_event(
        emit,
        "pipeline",
        &target,
        "completed",
        format!(
            "{} organizado(s), {} revisão manual",
            summary.organized_count, summary.manual_review_count
        ),
        Some(total_files),
        None,
        None,
        None,
        None,
    );
    summary
}

/// Processar um único PDF através dos 5 estágios (tolerante a erro).
#[allow(clippy::too_many_arguments)]
async fn process_one(
    scanned: ScannedFile,
    config: &tomus_core::config::AppConfig,
    target: &Path,
    classifier: ClassifyFn,
    ocr: Option<Arc<OcrProcessor>>,
    extrator: Option<ExtractFn>,
    ctx: Arc<PipelineCtx>,
    emit: Option<EventCallback>,
    cancel: CancellationToken,
    total_files: usize,
    taxonomy_version: &str,
    model_name: &str,
) {
    let source_path = scanned.path.clone();
    let sha256 = scanned.sha256.clone();

    let emit_local = |stage: &str, status: &str, message: &str,
                      classification: Option<&Value>,
                      destination_path: Option<&Path>| {
        emit_terminal(
            &ctx,
            &emit,
            stage,
            source_path.as_path(),
            status,
            message,
            &sha256,
            total_files,
            classification,
            destination_path,
        );
    };

    emit_event(
        &emit,
        "scanner",
        source_path.as_path(),
        "started",
        "Iniciando processamento",
        Some(total_files),
        None,
        Some(&sha256),
        None,
        None,
    );

    if cancel.is_set() {
        return;
    }

    if !scanned.is_valid_pdf {
        let mut o = ctx.organizer.lock().expect("organizer lock");
        let entry = o.add_error(
            source_path.as_path(),
            &sha256,
            "Assinatura %PDF- ausente ou arquivo corrompido",
            false,
        );
        drop(o);
        emit_local(
            "pipeline",
            "error",
            "PDF inválido -> revisao_manual",
            None,
            entry.destination_path.as_deref().map(Path::new),
        );
        return;
    }

    // --- Cache hit (lock curto, sem rede/OCR) ---
    if let Some(ref mut cache) = ctx.cache.lock().expect("cache lock").as_mut() {
        if let Some(cached) =
            cache.get(sha256.as_str(), taxonomy_version, config.llm.model.as_str())
        {
            drop(ctx.cache.lock().expect("cache lock"));
            let cached_subarea = cached
                .get("subarea")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let is_empty_subarea = matches!(
                cached_subarea.to_lowercase().as_str(),
                "não especificada" | "nao especificada" | "none" | "null" | ""
            );
            if !is_empty_subarea {
                emit_event(
                    &emit,
                    "cache",
                    source_path.as_path(),
                    "hit",
                    "Reutilizando classificação em cache",
                    Some(total_files),
                    None,
                    Some(&sha256),
                    Some(&cached),
                    None,
                );
                let mut classification = cached.clone();
                // usado_ocr do cache
                let used_ocr = classification
                    .get("used_ocr")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let confidence = classification
                    .get("confidence_score")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);

                if confidence >= config.general.confidence_min {
                    apply_canonical_normalization(&mut classification);
                    let subarea_clean = classification
                        .get("subarea")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Geral")
                        .trim();
                    let subarea_clean = if subarea_clean.is_empty() {
                        "Geral"
                    } else {
                        subarea_clean
                    };
                    let tipo_cache = classification
                        .get("tipo")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Outros");

                    if tipo_cache == "Revista" || tipo_cache == "Revista Científica" {
                        let jc = classification
                            .get("_journal_canonical")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                            .unwrap_or_default();
                        if jc.is_empty() {
                            // Periódico não identificável no cache hit -> revisão manual.
                            let mut o = ctx.organizer.lock().expect("organizer lock");
                            let entry = o.add_manual_review(
                                source_path.as_path(),
                                &sha256,
                                "Periódico não identificável no cache hit",
                                used_ocr,
                                Some(&classification),
                            );
                            drop(o);
                            emit_local(
                                "pipeline",
                                "manual_review",
                                "Periódico não identificável no cache hit",
                                Some(&classification),
                                entry.destination_path.as_deref().map(Path::new),
                            );
                            return;
                        }
                        let dest_dir = target
                            .join(classification.get("area_basica").and_then(|v| v.as_str()).unwrap_or(""))
                            .join(subarea_clean)
                            .join("Revista")
                            .join(&jc);
                        let filename = organizer_filename(&classification, Some(&dest_dir));
                        let mut o = ctx.organizer.lock().expect("organizer lock");
                        let entry = o.add_organized(
                            source_path.as_path(),
                            classification.get("grande_area").and_then(|v| v.as_str()).unwrap_or(""),
                            classification.get("area_basica").and_then(|v| v.as_str()).unwrap_or(""),
                            subarea_clean,
                            classification.get("especialidade").and_then(|v| v.as_str()).unwrap_or("Geral"),
                            tipo_cache,
                            &filename,
                            &sha256,
                            used_ocr,
                            Some(&classification),
                        );
                        drop(o);
                        emit_local(
                            "pipeline",
                            entry.status.as_str(),
                            "Cache hit aprovado",
                            Some(&classification),
                            entry.destination_path.as_deref().map(Path::new),
                        );
                        return;
                    } else {
                        let dest_dir = target
                            .join(classification.get("area_basica").and_then(|v| v.as_str()).unwrap_or(""))
                            .join(subarea_clean)
                            .join(tipo_cache);
                        let filename = organizer_filename(&classification, Some(&dest_dir));
                        let mut o = ctx.organizer.lock().expect("organizer lock");
                        let entry = o.add_organized(
                            source_path.as_path(),
                            classification.get("grande_area").and_then(|v| v.as_str()).unwrap_or(""),
                            classification.get("area_basica").and_then(|v| v.as_str()).unwrap_or(""),
                            subarea_clean,
                            classification.get("especialidade").and_then(|v| v.as_str()).unwrap_or("Geral"),
                            tipo_cache,
                            &filename,
                            &sha256,
                            used_ocr,
                            Some(&classification),
                        );
                        drop(o);
                        emit_local(
                            "pipeline",
                            entry.status.as_str(),
                            "Cache hit aprovado",
                            Some(&classification),
                            entry.destination_path.as_deref().map(Path::new),
                        );
                        return;
                    }
                } else {
                    let mut o = ctx.organizer.lock().expect("organizer lock");
                    let entry = o.add_manual_review(
                        source_path.as_path(),
                        &sha256,
                        &format!("Cache hit abaixo do limiar ({confidence:.2})"),
                        used_ocr,
                        Some(&classification),
                    );
                    drop(o);
                    emit_local(
                        "pipeline",
                        "manual_review",
                        "Cache hit abaixo do limiar",
                        Some(&classification),
                        entry.destination_path.as_deref().map(Path::new),
                    );
                    return;
                }
            }
        }
    }

    // --- Estágio 2: Extração nativa (spawn_blocking, nunca bloquear runtime) ---
    emit_event(
        &emit,
        "extractor",
        source_path.as_path(),
        "started",
        "Extraindo conteúdo do PDF",
        Some(total_files),
        None,
        Some(&sha256),
        None,
        None,
    );

    let doc_result = {
        let path = source_path.clone();
        let sha = sha256.clone();
        let extrator = extrator.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(e) = &extrator {
                e(&path, &sha)
            } else {
                extract_native(&path, &sha)
            }
        })
        .await
        .unwrap_or_else(|_| Err(anyhow::anyhow!("extração panicou")))
    };

    let mut doc = match doc_result {
        Ok(d) => d,
        Err(exc) => {
            emit_event(
                &emit,
                "extractor",
                source_path.as_path(),
                "error",
                format!("Falha na extração: {exc}"),
                Some(total_files),
                None,
                Some(&sha256),
                None,
                None,
            );
            let mut o = ctx.organizer.lock().expect("organizer lock");
            let entry = o.add_error(
                source_path.as_path(),
                &sha256,
                &format!("Extração falhou: {exc}"),
                false,
            );
            drop(o);
            emit_terminal(
                &ctx,
                &emit,
                "organizer",
                source_path.as_path(),
                "error",
                format!("Extração falhou: {exc}"),
                &sha256,
                total_files,
                None,
                entry.destination_path.as_deref().map(Path::new),
            );
            return;
        }
    };

    emit_event(
        &emit,
        "extractor",
        source_path.as_path(),
        "completed",
        format!(
            "Texto extraído ({} chars, OCR={})",
            doc.sampled_text.len(),
            doc.used_ocr
        ),
        Some(total_files),
        None,
        Some(&sha256),
        None,
        None,
    );

    // Decisão digital vs escaneado: texto nativo presente -> digital; vazio -> escaneado.
    let texto_extraido = !doc.texto_nativo.trim().is_empty();
    let mut used_ocr = doc.used_ocr;

    let cip_text = doc.cip_text.clone();
    let mut sampled_text = doc.sampled_text.clone();

    if !texto_extraido && doc.total_pages > 0 {
        // PDF escaneado: OCR seletivo via spawn_blocking (semáforo OCR=1).
        if cancel.is_set() {
            return;
        }
        let ocr = match ocr.clone() {
            Some(o) => o,
            None => {
                emit_event(
                    &emit,
                    "extractor",
                    source_path.as_path(),
                    "error",
                    "PDF escaneado sem motor de OCR disponível",
                    Some(total_files),
                    None,
                    Some(&sha256),
                    None,
                    None,
                );
                let mut o = ctx.organizer.lock().expect("organizer lock");
                let entry = o.add_error(
                    source_path.as_path(),
                    &sha256,
                    "PDF escaneado sem motor de OCR disponível",
                    false,
                );
                drop(o);
                emit_terminal(
                    &ctx,
                    &emit,
                    "organizer",
                    source_path.as_path(),
                    "error",
                    "PDF escaneado sem motor de OCR disponível",
                    &sha256,
                    total_files,
                    None,
                    entry.destination_path.as_deref().map(Path::new),
                );
                return;
            }
        };
        // Permissão do semáforo OCR (regra ouro: não segurar lock durante OCR).
        let _permit = ctx.ocr_semaphore.acquire().await.expect("semáforo OCR fechado");
        if cancel.is_set() {
            return;
        }
        let ocr_result = {
            let path = source_path.clone();
            let proc = Arc::clone(&ocr);
            tokio::task::spawn_blocking(move || proc.process_pdf(&path))
                .await
                .unwrap_or_else(|_| Err(anyhow::anyhow!("OCR panicou")))
        };
        match ocr_result {
            Ok(ocr_res) => {
                if !ocr_res.full_text.trim().is_empty() {
                    sampled_text = ocr_res.full_text.clone();
                    doc.texto_nativo = ocr_res.full_text.clone();
                }
                doc.used_ocr = ocr_res.used_ocr;
                used_ocr = ocr_res.used_ocr;
                emit_event(
                    &emit,
                    "extractor",
                    source_path.as_path(),
                    "completed",
                    format!(
                        "OCR concluído ({} chars, páginas={}, alnum={})",
                        ocr_res.full_text.len(),
                        ocr_res.pages_processed,
                        ocr_res.alnum_count
                    ),
                    Some(total_files),
                    None,
                    Some(&sha256),
                    None,
                    None,
                );
            }
            Err(exc) => {
                emit_event(
                    &emit,
                    "extractor",
                    source_path.as_path(),
                    "error",
                    format!("Falha no OCR: {exc}"),
                    Some(total_files),
                    None,
                    Some(&sha256),
                    None,
                    None,
                );
                let mut o = ctx.organizer.lock().expect("organizer lock");
                let entry = o.add_error(
                    source_path.as_path(),
                    &sha256,
                    &format!("OCR falhou: {exc}"),
                    used_ocr,
                );
                drop(o);
                emit_terminal(
                    &ctx,
                    &emit,
                    "organizer",
                    source_path.as_path(),
                    "error",
                    format!("OCR falhou: {exc}"),
                    &sha256,
                    total_files,
                    None,
                    entry.destination_path.as_deref().map(Path::new),
                );
                return;
            }
        }
    }

    if cancel.is_set() {
        return;
    }

    // --- Estágio 3: Enriquecimento acadêmico (puro, sem rede nesta fase) ---
    emit_event(
        &emit,
        "enricher",
        source_path.as_path(),
        "started",
        "Enriquecendo metadados externos",
        Some(total_files),
        None,
        Some(&sha256),
        None,
        None,
    );
    // Enriquecimento de rede não implementado neste milestone; metadados externos vazios.
    let external_metadata: Option<tomus_core::models::ExternalMetadata> = None;
    emit_event(
        &emit,
        "enricher",
        source_path.as_path(),
        "completed",
        "0 metadado(s) externo(s)",
        Some(total_files),
        None,
        Some(&sha256),
        None,
        None,
    );

    // --- Estágio 4: Classificação LLM (rede; fora de qualquer lock) ---
    emit_event(
        &emit,
        "llm",
        source_path.as_path(),
        "started",
        "Classificando via LLM",
        Some(total_files),
        None,
        Some(&sha256),
        None,
        None,
    );

    let result = if cancel.is_set() {
        return;
    } else {
        classifier(&sampled_text, &cip_text).await
    };

    let result = match result {
        Ok(r) => r,
        Err(exc) => {
            emit_event(
                &emit,
                "llm",
                source_path.as_path(),
                "error",
                format!("Falha na classificação LLM: {exc}"),
                Some(total_files),
                None,
                Some(&sha256),
                None,
                None,
            );
            let mut o = ctx.organizer.lock().expect("organizer lock");
            let entry = o.add_error(
                source_path.as_path(),
                &sha256,
                &format!("LLM falhou: {exc}"),
                used_ocr,
            );
            drop(o);
            emit_terminal(
                &ctx,
                &emit,
                "organizer",
                source_path.as_path(),
                "error",
                format!("LLM falhou: {exc}"),
                &sha256,
                total_files,
                None,
                entry.destination_path.as_deref().map(Path::new),
            );
            return;
        }
    };

    let mut classification = classification_to_dict(&result);
    classification["paginas_pdf"] = Value::from(doc.total_pages as i64);

    // [BUG-ENRICH-01] Para fascículos de Revista, preencher periodico/journal_name com o title quando não houver periódico.
    let is_rev = matches!(
        classification.get("tipo").and_then(|v| v.as_str()),
        Some("Revista") | Some("Revista Científica")
    );
    if is_rev {
        let tem_periodico = classification.get("periodico").is_some()
            || classification.get("journal_name").is_some();
        if !tem_periodico {
            let title_opt = classification
                .get("title")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            if let Some(title) = title_opt {
                if !title.is_empty() {
                    let obj = classification
                        .as_object_mut()
                        .expect("classification deve ser objeto");
                    obj.insert(
                        "periodico".to_string(),
                        Value::String(title.clone()),
                    );
                    obj.insert(
                        "journal_name".to_string(),
                        Value::String(title),
                    );
                }
            }
        }
    }
    // Nunca injetar DOI/ISBN detectados em conteúdo de Revista (evitar contaminação).
    if !is_rev {
        if classification.get("doi").is_none() {
            if let Some(d) = &doc.detected_doi {
                classification
    .as_object_mut()
    .expect("classification deve ser objeto")
    .insert("doi".to_string(), Value::String(d.clone()));
            }
        }
        if classification.get("isbn").is_none() {
            if let Some(i) = &doc.detected_isbn {
                classification
    .as_object_mut()
    .expect("classification deve ser objeto")
    .insert("isbn".to_string(), Value::String(i.clone()));
            }
        }
    }

    // Regras de bloqueio de merge de metadados externos (BUG-ENRICH-01).
    let _verdict = apply_enrichment_rules(
        &mut classification,
        external_metadata.as_ref(),
        doc.detected_doi.as_deref(),
        doc.detected_isbn.as_deref(),
        result.tipo.as_str(),
    );

    classification = apply_canonical_normalization_value(classification);

    let confidence = result.confidence_score;
    emit_event(
        &emit,
        "llm",
        source_path.as_path(),
        "completed",
        format!("confidence={confidence:.2} tipo={}", result.tipo.as_str()),
        Some(total_files),
        None,
        Some(&sha256),
        Some(&classification),
        None,
    );

    // --- Estágio 5: Materialização + cache (lock curto, sem rede/OCR) ---
    if confidence >= config.general.confidence_min {
        let subarea_clean = classification
            .get("subarea")
            .and_then(|v| v.as_str())
            .unwrap_or("Geral")
            .trim();
        let subarea_clean = if subarea_clean.is_empty() { "Geral" } else { subarea_clean };
        let tipo_stage5 = result.tipo.as_str();

        let filename = if tipo_stage5 == "Revista" || tipo_stage5 == "Revista Científica" {
            let jc = classification
                .get("_journal_canonical")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    classification
                        .get("periodico")
                        .or_else(|| classification.get("journal_name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string()
                });
            if jc.is_empty() {
                let mut o = ctx.organizer.lock().expect("organizer lock");
                let entry = o.add_manual_review(
                    source_path.as_path(),
                    &sha256,
                    "Periódico não identificável no Estágio 5",
                    used_ocr,
                    Some(&classification),
                );
                drop(o);
                emit_terminal(
                    &ctx,
                    &emit,
                    "organizer",
                    source_path.as_path(),
                    "manual_review",
                    "Periódico não identificável no Estágio 5",
                    &sha256,
                    total_files,
                    Some(&classification),
                    entry.destination_path.as_deref().map(Path::new),
                );
                return;
            }
            let dest_dir = target
                .join(classification.get("area_basica").and_then(|v| v.as_str()).unwrap_or(""))
                .join(subarea_clean)
                .join("Revista")
                .join(&jc);
            organizer_filename(&classification, Some(&dest_dir))
        } else {
            let dest_dir = target
                .join(classification.get("area_basica").and_then(|v| v.as_str()).unwrap_or(""))
                .join(subarea_clean)
                .join(tipo_stage5);
            organizer_filename(&classification, Some(&dest_dir))
        };

        let effective_model = if result.model_name.is_empty() {
            model_name.to_string()
        } else {
            result.model_name.clone()
        };

        let mut o = ctx.organizer.lock().expect("organizer lock");
        let entry = o.add_organized(
            source_path.as_path(),
            classification.get("grande_area").and_then(|v| v.as_str()).unwrap_or(&result.grande_area),
            classification.get("area_basica").and_then(|v| v.as_str()).unwrap_or(&result.area_basica),
            subarea_clean,
            classification.get("especialidade").and_then(|v| v.as_str()).unwrap_or(&result.especialidade),
            result.tipo.as_str(),
            &filename,
            &sha256,
            used_ocr,
            Some(&classification),
        );
        // Gravar cache apenas se confiança >= mínimo (mesma regra do Python).
        if let Some(ref mut c) = ctx.cache.lock().expect("cache lock").as_mut() {
            let _ = c.put(&CacheEntry {
                sha256: sha256.as_str(),
                taxonomy_version,
                model_name: &effective_model,
                classification: &classification,
                used_ocr,
                confidence_min: config.general.confidence_min as f32,
                requested_model: Some(model_name),
            });
        }
        drop(o);
        emit_terminal(
            &ctx,
            &emit,
            "organizer",
            source_path.as_path(),
            entry.status.as_str(),
            format!("Arquivo organizado: {filename}"),
            &sha256,
            total_files,
            Some(&classification),
            entry.destination_path.as_deref().map(Path::new),
        );
    } else {
        let reason = result.reasoning.clone();
        let mut o = ctx.organizer.lock().expect("organizer lock");
        let entry = o.add_manual_review(
            source_path.as_path(),
            &sha256,
            &if reason.is_empty() {
                format!("Confiança {confidence:.2} abaixo do limiar")
            } else {
                reason
            },
            used_ocr,
            Some(&classification),
        );
        drop(o);
        emit_terminal(
            &ctx,
            &emit,
            "organizer",
            source_path.as_path(),
            "manual_review",
            "Enviado para revisao_manual",
            &sha256,
            total_files,
            Some(&classification),
            entry.destination_path.as_deref().map(Path::new),
        );
    }
}

/// Aprovar um item de revisao_manual: move para o destino final na árvore.
/// Espelha a lógica de aprovação de triagem manual do pipeline Python.
pub fn approve_manual_review(
    organizer: &mut tomus_storage::organizer::LibraryOrganizer,
    source_path: &Path,
    destino_arvore: Option<&Path>,
    classificacao: Option<&serde_json::Value>,
    motivo_promocao: Option<&str>,
) -> Result<tomus_core::models::FileManifestEntry, String> {
    organizer.promote_from_manual_review(
        source_path,
        destino_arvore,
        classificacao,
        motivo_promocao,
    )
}

/// Desfazer uma promocao: mover um item organizado de volta para revisao_manual.
pub fn undo_promotion(
    organizer: &mut tomus_storage::organizer::LibraryOrganizer,
    destination_path: &Path,
    motivo: Option<&str>,
) -> Result<tomus_core::models::FileManifestEntry, String> {
    organizer.undo_promotion(destination_path, motivo)
}

/// Extração nativa síncrona (executada em spawn_blocking).
pub fn extract_native(path: &Path, sha256: &str) -> anyhow::Result<ExtractedDocument> {
    let extractor = PdfExtractor::new()?;
    let total_pages = extractor.count_pages(path)?;
    let texto_nativo = extractor.extract_text_window(path).unwrap_or_default();

    let metadata = extractor
        .extract_metadata(path)
        .unwrap_or(tomus_pdf::PdfMetadata {
            title: None,
            author: None,
            subject: None,
            creator: None,
            producer: None,
            creation_date: None,
            modification_date: None,
            page_count: 0,
            file_size: 0,
            is_linearized: false,
            pdf_version: String::new(),
        });
    let detected_doi = extract_doi(&texto_nativo);
    let detected_isbn = extract_isbn(&texto_nativo);

    Ok(ExtractedDocument {
        source_path: path.to_string_lossy().to_string(),
        sha256: sha256.to_string(),
        file_size_bytes: std::fs::metadata(path)?.len(),
        total_pages,
        used_ocr: false,
        native_metadata: serde_json::to_value(&metadata).unwrap_or(Value::Null),
        sampled_text: texto_nativo.clone(),
        texto_nativo,
        cip_text: metadata.title.clone().unwrap_or_default(),
        detected_doi,
        detected_isbn,
    })
}

/// Envolve `apply_canonical_normalization` (que muta `&mut Value`) retornando o Value.
fn apply_canonical_normalization_value(mut v: Value) -> Value {
    apply_canonical_normalization(&mut v);
    v
}

