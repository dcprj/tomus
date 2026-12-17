//! Ponto de entrada da aplicação Tauri v2 do Tomus.
//! Substitui PySide6 + PyInstaller. O frontend (ui/) roda na WebView do SO
//! e se comunica com o backend Rust via `invoke`/`listen` (tauri).
//! O motor de pipeline (tomus-core, tomus-pdf, tomus-ocr, tomus-llm,
//! tomus-pipeline, tomus-storage) é usado diretamente via dependências do workspace.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tomus_core::config::AppConfig;

mod commands;
mod os_integration;
mod security;

fn main() {
    tauri::Builder::default()
        .manage(crate::commands::AppState::new(AppConfig::default()))
        .invoke_handler(tauri::generate_handler![
            // Estado inicial & validação de chaves
            commands::get_provider_key_status,
            commands::check_provider_key,
            commands::get_initial_state,
            // Seleção de pastas
            commands::browse_source,
            commands::browse_target,
            // Pipeline
            commands::start_organize,
            commands::cancel_pipeline,
            // Ações de arquivo
            commands::open_pdf,
            commands::validate_provider_key,
            commands::reveal_path,
            commands::copy_to_clipboard,
            commands::open_external_url,
            // Triagem manual
            commands::approve_manual_triage,
            commands::undo_manual_triage,
            // Revisão manual
            commands::list_manual_review_items,
            commands::promote_from_manual_review,
            // Auditoria
            commands::audit_library,
            commands::recolocar_na_fila,
            commands::confirmar_integridade,
            // Preferências & cache
            commands::open_preferences,
            commands::open_cache_dialog,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar a aplicação Tauri");
}
