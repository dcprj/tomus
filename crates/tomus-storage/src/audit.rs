//! Auditoria read-only (stub mínimo).
//! Porte de `LibraryOrganizer::auditar_biblioteca` e relacionados para Rust.

use std::path::Path;

/// Resultado de auditoria de um único PDF.
#[derive(Debug)]
pub struct PdfAuditResult {
    pub caminho: String,
    pub nome: String,
    pub problemas: Vec<String>,
    pub acao_sugerida: String,
}

/// Inspecionar um único PDF e retornar diagnóstico de integridade (read-only).
pub fn _auditar_um_pdf(_pdf_path: &Path) -> PdfAuditResult {
    PdfAuditResult {
        caminho: String::new(),
        nome: String::new(),
        problemas: Vec::new(),
        acao_sugerida: String::new(),
    }
}

/// Inspecionar toda a biblioteca organizada (read-only).
pub fn auditar_biblioteca(_target_dir: Option<&Path>) -> serde_json::Value {
    serde_json::json!({"erro": "stub", "itens": [], "resumo": {}})
}
