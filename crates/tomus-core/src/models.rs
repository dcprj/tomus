//! Entidades de domínio e contratos de dados do Tomus v2.0.
//!
//! Porte do `src/tomus/core/models.py` para Rust, com serde
//! (serialização/deserialização) e aliases PT/EN para retrocompatibilidade
//! (ex.: ``manual_review`` <-> ``revisao_manual``).

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Tipos documentais fechados do Tomus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentType {
    Livro,
    Revista,
    /// Alias de compatibilidade: emitia "Revista Científica" anteriormente.
    RevistaCientifica,
    Artigo,
    TeseDissertacao,
    Outros,
}

impl DocumentType {
    /// Valor canônico em português (usado no manifest e nos nomes de arquivo).
    pub fn as_str(self) -> &'static str {
        match self {
            DocumentType::Livro => "Livro",
            DocumentType::Revista => "Revista",
            DocumentType::RevistaCientifica => "Revista",
            DocumentType::Artigo => "Artigo",
            DocumentType::TeseDissertacao => "Tese_Dissertacao",
            DocumentType::Outros => "Outros",
        }
    }

    /// Converte uma string (pode ser legacy "Revista Científica") para
    /// ``DocumentType``, aplicando mapeamento retrocompatível.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        let t = s.trim().to_lowercase();
        match t.as_str() {
            "livro" => Some(DocumentType::Livro),
            "revista" | "revista científica" | "revista cientifica" | "periodico" | "periódico" => {
                Some(DocumentType::Revista)
            }
            "artigo" => Some(DocumentType::Artigo),
            "tese" | "dissertação" | "tcc" | "monografia" | "tese_dissertacao" => {
                Some(DocumentType::TeseDissertacao)
            }
            "outros" => Some(DocumentType::Outros),
            _ => None,
        }
    }
}

impl std::fmt::Display for DocumentType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Status de processamento de um arquivo no manifesto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessStatus {
    Organized,
    ManualReview,
    DuplicateSkipped,
    /// DUPLICATE é um alias semântico de DuplicateSkipped; nunca gravado sozinho.
    Duplicate,
    Obsolete,
    IgnoredNonPdf,
    Error,
}

impl ProcessStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ProcessStatus::Organized => "organized",
            ProcessStatus::ManualReview => "manual_review",
            ProcessStatus::DuplicateSkipped => "duplicate_skipped",
            ProcessStatus::Duplicate => "duplicate_skipped",
            ProcessStatus::Obsolete => "obsolete",
            ProcessStatus::IgnoredNonPdf => "ignored_non_pdf",
            ProcessStatus::Error => "error",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        let t = s.trim().to_lowercase();
        match t.as_str() {
            "organized" => Some(ProcessStatus::Organized),
            "manual_review" | "revisao_manual" | "revisão manual" => {
                Some(ProcessStatus::ManualReview)
            }
            "duplicate_skipped" | "duplicate" => Some(ProcessStatus::DuplicateSkipped),
            "obsolete" => Some(ProcessStatus::Obsolete),
            "ignored_non_pdf" => Some(ProcessStatus::IgnoredNonPdf),
            "error" => Some(ProcessStatus::Error),
            _ => None,
        }
    }
}

impl std::fmt::Display for ProcessStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Operação de sistema de arquivos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileOperation {
    Copy,
    Move,
}

impl FileOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            FileOperation::Copy => "copy",
            FileOperation::Move => "move",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "copy" => Some(FileOperation::Copy),
            "move" => Some(FileOperation::Move),
            _ => None,
        }
    }
}

/// Resultado da leitura local do PDF (Stage 1 e Stage 2).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedDocument {
    pub source_path: String,
    pub sha256: String,
    pub file_size_bytes: u64,
    pub total_pages: u32,
    pub used_ocr: bool,
    pub native_metadata: serde_json::Value,
    pub sampled_text: String,
    pub texto_nativo: String,
    pub cip_text: String,
    pub detected_doi: Option<String>,
    pub detected_isbn: Option<String>,
}

impl ExtractedDocument {
    pub fn new(source_path: &Path, sha256: &str, file_size_bytes: u64, total_pages: u32) -> Self {
        Self {
            source_path: source_path.to_string_lossy().to_string(),
            sha256: sha256.to_string(),
            file_size_bytes,
            total_pages,
            used_ocr: false,
            native_metadata: serde_json::Value::Null,
            sampled_text: String::new(),
            texto_nativo: String::new(),
            cip_text: String::new(),
            detected_doi: None,
            detected_isbn: None,
        }
    }
}

/// Metadados recuperados e validados de provedores externos (OpenAlex / Google Books).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalMetadata {
    pub source: String, // "openalex" | "google_books"
    pub title: String,
    pub subtitle: String,
    pub authors: Vec<String>,
    pub publication_year: Option<i64>,
    pub publisher: Option<String>,
    pub city: Option<String>,
    pub edition: Option<String>,
    pub journal_name: Option<String>,
    pub volume: Option<String>,
    pub number: Option<String>,
    pub pages: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub document_type_hint: Option<String>,
    pub concepts: Vec<String>,
    pub match_score: f64,
    pub match_origin: String,
    // Campos opcionais para fascículos de revista (PR #14).
    pub publication_month: Option<i64>,
    pub publication_month_end: Option<i64>,
    pub publication_year_end: Option<i64>,
    pub issn: Option<String>,
    pub journal_genre: Option<String>,
    pub volume_label: Option<String>,
    pub issue_designation: Option<String>,
    pub serial_evidence: Option<String>,
}

impl Default for ExternalMetadata {
    fn default() -> Self {
        Self {
            source: String::new(),
            title: String::new(),
            subtitle: String::new(),
            authors: Vec::new(),
            publication_year: None,
            publisher: None,
            city: None,
            edition: None,
            journal_name: None,
            volume: None,
            number: None,
            pages: None,
            doi: None,
            isbn: None,
            document_type_hint: None,
            concepts: Vec::new(),
            match_score: 0.0,
            match_origin: "text_search".to_string(),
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
}

/// Conclusão de classificação do LLM validada contra a tabela CAPES/CNPq.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmClassificationOutput {
    pub grande_area: String,
    pub area_basica: String,
    pub subarea: String,
    pub especialidade: String,
    pub tipo: DocumentType,
    pub authors: Vec<String>,
    pub title: String,
    pub subtitle: String,
    pub year: Option<i64>,
    pub publisher: Option<String>,
    pub city: Option<String>,
    pub edition: Option<String>,
    pub journal_name: Option<String>,
    pub volume: Option<String>,
    pub number: Option<String>,
    pub pages: Option<String>,
    pub doi: Option<String>,
    pub isbn: Option<String>,
    pub confidence_score: f64,
    pub reasoning: String,
    pub provider_name: String,
    pub model_name: String,
    // Campos opcionais para fascículos de revista (PR #14).
    pub publication_month: Option<i64>,
    pub publication_month_end: Option<i64>,
    pub publication_year_end: Option<i64>,
    pub issn: Option<String>,
    pub journal_genre: Option<String>,
    pub volume_label: Option<String>,
    pub issue_designation: Option<String>,
    pub serial_evidence: Option<String>,
}

/// Registro individual auditável gravado em manifest.json (Stage 5).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileManifestEntry {
    pub source_path: String,
    pub destination_path: Option<String>,
    pub sha256: String,
    pub status: ProcessStatus,
    pub used_ocr: bool,
    pub texto_extraido: bool,
    pub classification: Option<serde_json::Value>,
    pub error_message: Option<String>,
}

/// Envelope raiz gravado em manifest.json e exibido ao final da CLI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionSummary {
    pub total_scanned: i64,
    pub organized_count: i64,
    pub manual_review_count: i64,
    pub duplicate_skipped_count: i64,
    pub obsolete_count: i64,
    pub ignored_non_pdf_count: i64,
    pub error_count: i64,
    pub manual_review_ratio: f64,
    pub exceeded_manual_review_ceiling: bool,
    pub entries: Vec<FileManifestEntry>,
}

impl Default for ExecutionSummary {
    fn default() -> Self {
        Self {
            total_scanned: 0,
            organized_count: 0,
            manual_review_count: 0,
            duplicate_skipped_count: 0,
            obsolete_count: 0,
            ignored_non_pdf_count: 0,
            error_count: 0,
            manual_review_ratio: 0.0,
            exceeded_manual_review_ceiling: false,
            entries: Vec::new(),
        }
    }
}

/// Evento emitido pelo orquestrador para atualizar a interface (CLI/futura GUI).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineEvent {
    pub stage: String,
    pub source_path: String,
    pub destination_path: Option<String>,
    pub sha256: Option<String>,
    pub status: String,
    pub message: String,
    pub total_files: Option<i64>,
    pub completed_files: Option<i64>,
    pub classification: Option<serde_json::Value>,
    pub timestamp: String,
}

impl PipelineEvent {
    pub fn new(
        stage: &str,
        source_path: &str,
        sha256: Option<&str>,
        status: &str,
        message: &str,
    ) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_else(|_| "0".to_string());
        Self {
            stage: stage.to_string(),
            source_path: source_path.to_string(),
            destination_path: None,
            sha256: sha256.map(|s| s.to_string()),
            status: status.to_string(),
            message: message.to_string(),
            total_files: None,
            completed_files: None,
            classification: None,
            timestamp,
        }
    }
}
