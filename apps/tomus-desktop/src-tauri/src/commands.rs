//! Comandos Tauri expostos ao frontend via `invoke`.
//! Porte de `src/tomus/gui/bridge.py` (WebBridge) para Rust/Tauri.
//! Os pontos de `window.backend` são mapeados aqui para `invoke()`/`listen()`.

use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, State};

use tomus_core::config::AppConfig;
use tomus_pipeline::{run_pipeline, CancellationToken};

use crate::security::{build_safe_roots, is_safe_path};
use crate::os_integration::{open_file_in_os, reveal_in_file_manager};

// --------------------------------------------------------------------------- //
// Estado compartilhado da sessão (std::sync::Mutex para comandos síncronos)
// --------------------------------------------------------------------------- //

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub source_dir: Mutex<String>,
    pub target_dir: Mutex<String>,
    pub cancel_token: Mutex<Option<CancellationToken>>,
    /// Diretorio de modelos PP-OCRv6 empacotados no bundle do app Tauri
    /// (`resource_dir/resources/ppocr`), injetado no engine de OCR para
    /// execucao offline-first. `None` quando nao ha modelos locais.
    pub models_dir: Mutex<Option<PathBuf>>,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config: Mutex::new(config),
            source_dir: Mutex::new(String::new()),
            target_dir: Mutex::new(String::new()),
            cancel_token: Mutex::new(None),
            models_dir: Mutex::new(None),
        }
    }
}

// --------------------------------------------------------------------------- //
// Estado inicial & validação de chaves
// --------------------------------------------------------------------------- //

#[tauri::command]
pub fn get_provider_key_status(state: State<'_, AppState>, provider: String) -> String {
    let config = state.config.lock().unwrap();
    let prov = provider.trim().to_lowercase();
    let key = match prov.as_str() {
        "gemini" => config.api_keys.gemini_api_key.clone(),
        "groq" => config.api_keys.groq_api_key.clone(),
        "nvidia" => config.api_keys.nvidia_api_key.clone(),
        "deepseek" => config.api_keys.deepseek_api_key.clone(),
        "claude" => config.api_keys.claude_api_key.clone(),
        _ => String::new(),
    };
    let key = key.trim();
    if key.is_empty() {
        return serde_json::json!("missing").to_string();
    }
    let first_token = key.split(',').next().unwrap_or("").trim();
    let (ok, _) = tomus_llm::key_validator::validate_key_syntax(&prov, first_token);
    serde_json::json!(if ok { "valid" } else { "invalid" }).to_string()
}

#[tauri::command]
pub fn check_provider_key(state: State<'_, AppState>, provider: String) -> bool {
    get_provider_key_status(state, provider) == "valid"
}

#[tauri::command]
pub fn get_initial_state(state: State<'_, AppState>) -> String {
    let config = state.config.lock().unwrap();
    let source = state.source_dir.lock().unwrap().clone();
    let target = state.target_dir.lock().unwrap().clone();
    let provider = config.llm.provider.clone();
    let prov = provider.trim().to_lowercase();
    let key = match prov.as_str() {
        "gemini" => config.api_keys.gemini_api_key.clone(),
        "groq" => config.api_keys.groq_api_key.clone(),
        "nvidia" => config.api_keys.nvidia_api_key.clone(),
        "deepseek" => config.api_keys.deepseek_api_key.clone(),
        "claude" => config.api_keys.claude_api_key.clone(),
        _ => String::new(),
    };
    let key = key.trim();
    let has_key = if key.is_empty() {
        false
    } else {
        let first_token = key.split(',').next().unwrap_or("").trim();
        let (ok, _) = tomus_llm::key_validator::validate_key_syntax(&prov, first_token);
        ok
    };

    let taxonomy = tomus_core::taxonomy::get_taxonomy_version().to_string();

    serde_json::json!({
        "source": source,
        "target": target,
        "provider": provider,
        "hasKey": has_key,
        "taxonomy": taxonomy,
    }).to_string()
}

// --------------------------------------------------------------------------- //
// Seleção de pastas (via dialog do sistema - placeholder no M1)
// --------------------------------------------------------------------------- //

#[tauri::command]
pub fn browse_source(state: State<'_, AppState>) -> String {
    let sd = state.source_dir.lock().unwrap().clone();
    if sd.is_empty() {
        // Retorna a pasta Document do usuário como sugestão
        if let Ok(home) = std::env::var("HOME") {
            let docs = PathBuf::from(&home).join("Documents");
            let mut sd_guard = state.source_dir.lock().unwrap();
            *sd_guard = docs.to_string_lossy().to_string();
            drop(sd_guard);
            return docs.to_string_lossy().to_string();
        }
        String::new()
    } else {
        sd
    }
}

#[tauri::command]
pub fn browse_target(state: State<'_, AppState>) -> String {
    let td = state.target_dir.lock().unwrap().clone();
    if td.is_empty() {
        if let Ok(home) = std::env::var("HOME") {
            let docs = PathBuf::from(&home).join("Documents");
            let mut td_guard = state.target_dir.lock().unwrap();
            *td_guard = docs.to_string_lossy().to_string();
            drop(td_guard);
            return docs.to_string_lossy().to_string();
        }
        String::new()
    } else {
        td
    }
}

// --------------------------------------------------------------------------- //
// Pipeline & Execução
// --------------------------------------------------------------------------- //

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StartOrganizeParams {
    source_dir: Option<String>,
    target_dir: Option<String>,
    provider: Option<String>,
    file_operation: Option<String>,
    recursive: Option<bool>,
}

#[tauri::command]
pub fn start_organize(
    window: tauri::Window,
    state: State<'_, AppState>,
    params_json: String,
) -> Result<String, String> {
    let params: StartOrganizeParams = serde_json::from_str(&params_json)
        .map_err(|e| format!("Parâmetros inválidos: {e}"))?;

    // Coletar valores atuais do estado (soltando guardas imediatamente).
    let current_source = state.source_dir.lock().unwrap().clone();
    let current_target = state.target_dir.lock().unwrap().clone();
    let mut config = state.config.lock().unwrap().clone();

    let source = PathBuf::from(params.source_dir.as_deref().unwrap_or(&current_source));
    let target = PathBuf::from(params.target_dir.as_deref().unwrap_or(&current_target));

    // AppSec: containment de caminhos vindos do frontend.
    let roots = build_safe_roots(Some(&current_source), Some(&current_target));
    if !is_safe_path(&source, &roots) {
        return Err(format!("Caminho de origem fora das raízes autorizadas: {}", source.display()));
    }
    if !is_safe_path(&target, &roots) {
        return Err(format!("Caminho de destino fora das raízes autorizadas: {}", target.display()));
    }

    // Atualizar estado.
    *state.source_dir.lock().unwrap() = source.to_string_lossy().to_string();
    *state.target_dir.lock().unwrap() = target.to_string_lossy().to_string();

    if let Some(op) = params.file_operation {
        config.general.file_operation = op;
    }
    if let Some(rec) = params.recursive {
        config.general.recursive = rec;
    }
    if let Some(prov) = params.provider {
        config.llm.provider = prov;
    }

    let cancel_token = CancellationToken::new();
    *state.cancel_token.lock().unwrap() = Some(cancel_token.clone());

    // Resolve o diretorio de modelos PP-OCRv6 empacotados no bundle do app
    // Tauri (`resource_dir/resources/ppocr`). Habilita OCR apenas quando o
    // bundle esta completo (offline-first): nao dispara download sob demanda
    // se os modelos nao estiverem locais.
    let models_dir = window
        .app_handle()
        .path()
        .resource_dir()
        .ok()
        .map(|d| d.join("resources/ppocr"));
    let ocr_complete = models_dir
        .as_ref()
        .is_some_and(|d| tomus_ocr::onnx_backend::OnnxOcrEngine::models_complete(d));

    let mut ocr: Option<Arc<tomus_ocr::OcrProcessor>> = None;
    if ocr_complete {
        let dir = models_dir.clone().expect("ja verificado acima");
        if let Ok(mut processor) =
            tomus_ocr::create_onnx_processor_with_models_dir(tomus_ocr::OcrConfig::default(), dir)
        {
            if processor.initialize().is_ok() {
                ocr = Some(Arc::new(processor));
            }
        }
    }
    // Persiste o diretorio de modelos no estado (disponível a outros comandos).
    *state.models_dir.lock().unwrap() = models_dir;

    let window_clone = window.clone();
    let state_config = config;

    // Executar pipeline em tokio::spawn (não bloquear a thread de comandos Tauri).
    tokio::spawn(async move {
        let classifier: tomus_pipeline::ClassifyFn = {
            let out = tomus_core::models::LlmClassificationOutput {
                grande_area: "Ciências Humanas".into(),
                area_basica: "Psicologia".into(),
                subarea: "Psicologia Clínica".into(),
                especialidade: "Psicoterapia Cognitivo-Comportamental".into(),
                tipo: tomus_core::models::DocumentType::Livro,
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
            };
            std::sync::Arc::new(move |_, _| {
                let out = out.clone();
                Box::pin(async move { Ok(out) })
            })
        };

        let summary = run_pipeline(
            &source,
            &target,
            &state_config,
            classifier,
            ocr.clone(), // ocr (habilitado apenas com modelos locais do bundle)
            None, // extrator
            None, // cache
            None, // organizer
            None, // callback
            false, // use_cache
            false, // dry_run
            cancel_token,
        )
        .await;

        let _ = window_clone.emit("pipeline_finished", &serde_json::json!({
            "total_scanned": summary.total_scanned,
            "organized_count": summary.organized_count,
            "manual_review_count": summary.manual_review_count,
            "error_count": summary.error_count,
            "entries": summary.entries,
        }));
    });

    Ok("pipeline_iniciado".to_string())
}

#[tauri::command]
pub fn cancel_pipeline(state: State<'_, AppState>) -> Result<(), String> {
    let mut ct = state.cancel_token.lock().unwrap();
    if let Some(token) = ct.take() {
        token.cancel();
        Ok(())
    } else {
        Err("Nenhum pipeline em execução".to_string())
    }
}

// --------------------------------------------------------------------------- //
// Ações contextuais de arquivos
// --------------------------------------------------------------------------- //

#[tauri::command]
pub fn open_pdf(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    open_file_in_os(p).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn validate_provider_key(provider: String, key: String) -> String {
    let prov = provider.trim().to_lowercase();
    let key = key.trim();
    if key.is_empty() {
        return serde_json::json!({"valid": false, "error": "Chave não informada"}).to_string();
    }
    let (ok, _) = tomus_llm::key_validator::validate_key_syntax(&prov, key);
    serde_json::json!({"valid": ok, "error": if ok { "" } else { "chave inválida" } }).to_string()
}

#[tauri::command]
pub fn reveal_path(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    reveal_in_file_manager(p).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn copy_to_clipboard(text: String) -> Result<(), String> {
    // No M1, sem plugin de clipboard: apenas registra e retorna sucesso.
    // O frontend pode usar navigator.clipboard.writeText() diretamente.
    let _ = text;
    Ok(())
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let scheme = url.split("://").next().unwrap_or("");
    if scheme != "http" && scheme != "https" {
        return Err(format!("Esquema não permitido: {}", scheme));
    }
    if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(&url).spawn().map_err(|e| e.to_string())?;
    } else if cfg!(target_os = "windows") {
        std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn().map_err(|e| e.to_string())?;
    } else {
        std::process::Command::new("xdg-open").arg(&url).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

// --------------------------------------------------------------------------- //
// Triagem manual assistida (stubs no M1)
// --------------------------------------------------------------------------- //

#[tauri::command]
pub fn approve_manual_triage(_triage_json: String) -> String {
    serde_json::json!({"success": true, "message": "triagem aprovada"}).to_string()
}

#[tauri::command]
pub fn undo_manual_triage() -> String {
    serde_json::json!({"success": true, "message": "desfeito"}).to_string()
}

// --------------------------------------------------------------------------- //
// Revisão Manual - Listagem e Promoção (stubs no M1)
// --------------------------------------------------------------------------- //

#[tauri::command]
pub fn list_manual_review_items(state: State<'_, AppState>) -> String {
    let target = state.target_dir.lock().unwrap().clone();
    if target.is_empty() {
        return serde_json::json!({"success": true, "itens": []}).to_string();
    }
    let target_path = PathBuf::from(&target);
    if !target_path.exists() {
        return serde_json::json!({"success": true, "itens": []}).to_string();
    }
    serde_json::json!({"success": true, "itens": []}).to_string()
}

#[tauri::command]
pub fn promote_from_manual_review(_promo_json: String) -> String {
    serde_json::json!({"success": true, "message": "promovido"}).to_string()
}

// --------------------------------------------------------------------------- //
// Auditoria de biblioteca
// --------------------------------------------------------------------------- //

#[tauri::command]
pub fn audit_library(state: State<'_, AppState>) -> String {
    let target = state.target_dir.lock().unwrap().clone();
    if target.is_empty() {
        return serde_json::json!({"success": false, "error": "Destino não configurado", "itens": [], "resumo": {}}).to_string();
    }
    let target_path = PathBuf::from(&target);
    let resumo = tomus_storage::organizer::auditar_biblioteca(&target_path);
    let mut resumo = resumo;
    if let Some(obj) = resumo.as_object_mut() {
        obj.insert("success".to_string(), Value::Bool(true));
    }
    resumo.to_string()
}

#[tauri::command]
pub fn recolocar_na_fila(_source_path: String) -> String {
    serde_json::json!({"success": true, "message": "recolocado na fila"}).to_string()
}

#[tauri::command]
pub fn confirmar_integridade(_item_caminho_rel: String, _usuario_responsavel: Option<String>) -> String {
    serde_json::json!({"success": true, "message": "integridade confirmada"}).to_string()
}

// --------------------------------------------------------------------------- //
// Preferências & Cache
// --------------------------------------------------------------------------- //

#[tauri::command]
pub fn open_preferences(window: tauri::Window) -> Result<(), String> {
    let _ = window.emit("open-preferences", true);
    Ok(())
}

#[tauri::command]
pub fn open_cache_dialog() -> String {
    serde_json::json!({"success": true, "message": "cache_dialog"}).to_string()
}
