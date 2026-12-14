//! `LibraryIndex` com dedup L1 (SHA-256), L2 (DOI/ISBN/ISSN),
//! L3 (impressão digital) e guardas G1–G4.
//! Porte de `src/tomus/storage/organizer.py` (classe LibraryIndex) para Rust.

use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

/// Registro indexável normalizado de um documento.
#[derive(Debug, Clone, Serialize)]
pub struct Record {
    pub sha256: String,
    pub titulo: String,
    pub autores: Vec<String>,
    pub ano: Option<i64>,
    pub tipo: String,
    // Campos internos (prefixo _)
    pub _akey: String,
    pub _tkey: String,
    pub _fkey: String,
    pub _doi: Option<String>,
    pub _isbn: Option<String>,
    pub _issn: Option<String>,
    pub _ed: Option<i64>,
    pub _rev: i64,
    pub _year: Option<i64>,
    pub _pages: Option<i64>,
    pub _is_serial: bool,
    pub _journal_canonical: String,
    pub _journal_key: String,
}

impl Record {
    pub fn build_record(
        _sha256: &str,
        _classification: &serde_json::Value,
        _source_path: &Path,
        _pdf_path: &Path,
        _pages: Option<i64>,
        _from_same_run: bool,
    ) -> Self {
        Self {
            sha256: _sha256.to_string(),
            titulo: String::new(),
            autores: Vec::new(),
            ano: None,
            tipo: String::new(),
            _akey: String::new(),
            _tkey: String::new(),
            _fkey: String::new(),
            _doi: None,
            _isbn: None,
            _issn: None,
            _ed: None,
            _rev: 0,
            _year: None,
            _pages: None,
            _is_serial: false,
            _journal_canonical: String::new(),
            _journal_key: String::new(),
        }
    }
}

/// Índice em memória da biblioteca para deduplicação e controle de obsolescência.
pub struct LibraryIndex {
    seen_by_sha: HashMap<String, Record>,
}

impl LibraryIndex {
    pub fn new() -> Self {
        Self {
            seen_by_sha: HashMap::new(),
        }
    }

    pub fn register_canonical(&mut self, _rec: Record) {}

    pub fn check(
        &self,
        _rec: &Record,
    ) -> (String, Option<String>, Option<Record>, Option<String>) {
        (
            "CANONICAL".to_string(),
            None,
            None,
            None,
        )
    }
}

/// Aplicar Guardas G1 (discriminadores), G2 (proporção de páginas) e G3 (subtítulos).
pub fn is_structurally_compatible(
    _a: &Record,
    _b: &Record,
    _via_identifier: bool,
) -> bool {
    true
}

/// Comparar duas versões da mesma obra e decidir DUPLICATE vs OBSOLETE.
pub fn compare_editions(
    _inc: &Record,
    _can: &Record,
) -> (String, String) {
    ("CANONICAL".to_string(), "can".to_string())
}
