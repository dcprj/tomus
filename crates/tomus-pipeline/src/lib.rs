//! Funções puras do pipeline de 5 estágios do Tomus v2.0 (Rust).
//!
//! Porte de `src/tomus/core/pipeline.py` para Rust.
//! Funções puras (sem rede, sem I/O):
//! - `classification_to_dict`
//! - `apply_canonical_normalization`
//! - `organizer_filename` (usa `tomus-storage::namer`)
//! - `apply_enrichment_rules` (regra de bloqueio BUG-ENRICH-01)

use serde_json::Value;
use std::path::Path;

use tomus_core::models::LlmClassificationOutput;
use tomus_core::periodicals::canonical_journal;
use tomus_core::prompts::{extract_first_author_key, normalize_authors};
use tomus_core::taxonomy::normalize_and_resolve_taxonomy;
use tomus_core::text_utils::normalize_tex_accents;
use tomus_storage::namer::{format_academic_filename, format_periodical_filename};

// Pipeline assíncrono (run_pipeline + process_one + emit) — rede/IO via spawn_blocking.
pub mod async_pipeline;
pub use async_pipeline::{
    approve_manual_review, extract_native, run_pipeline, undo_promotion, ClassifyFn,
    CancellationToken, EventCallback, ExtractFn,
};

// ---------------------------------------------------------------------------
// Normalização de identificadores (equivalente a tomus.extractors.identifiers
// normalize_doi / normalize_isbn do Python)
// ---------------------------------------------------------------------------

/// DOI blacklist (paridade com tomus.extractors.identifiers.DOI_BLACKLIST).
const DOI_BLACKLIST: &[&str] = &["10.1590/1980-53148425", "10.56083/rcv5n6-015"];
const ISBN_BLACKLIST: &[&str] = &[];

/// Normalizar DOI para forma canônica (minúsculo, sem prefixo http).
///
/// Espelhado de tomus.extractors.identifiers.normalize_doi do Python:
/// extrai ``10\.\d{4,9}/\S+`` em minúsculas, remove prefixo
/// ``doi.org/`` e pontuação terminal, e filtra DOI_BLACKLIST.
/// Retorna None quando inválido ou listrado.
fn normalize_doi_str(doi: &str) -> Option<String> {
    if doi.is_empty() {
        return None;
    }
    let mut s = doi.trim().to_lowercase();
    if s.contains("doi.org/") {
        s = s.split("doi.org/").last().unwrap_or(s.as_str()).to_string();
    }
    s = s.trim_matches(|c| ".,;:!?)]}»\"'".contains(c)).to_string();
    if !regex::Regex::new(r"^10\.\d{4,9}/\S+$")
        .unwrap()
        .is_match(&s)
        || DOI_BLACKLIST.contains(&s.as_str())
    {
        return None;
    }
    Some(s)
}

/// Normalizar ISBN para ISBN-13 canônico.
///
/// Espelhado de tomus.extractors.identifiers.normalize_isbn do Python:
/// remove caracteres fora de [0-9Xx], valida com stdnum.isbn.is_valid,
/// converte ISBN-10 para ISBN-13 via to_isbn13, filtra ISBN_BLACKLIST.
/// Retorna None quando inválido ou listrado.
fn normalize_isbn_str(isbn: &str) -> Option<String> {
    if isbn.is_empty() {
        return None;
    }
    let s: String = isbn.chars().filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x').collect();
    if s.is_empty() {
        return None;
    }
    // Validar ISBN-10 ou ISBN-13
    if s.len() == 10 {
        if !validate_isbn10(&s) {
            return None;
        }
        // Converter ISBN-10 para ISBN-13
        let s13 = to_isbn13(&s);
        if ISBN_BLACKLIST.contains(&s13.as_str()) {
            return None;
        }
        if is_trivial_isbn_body(&s13) {
            return None;
        }
        Some(s13)
    } else if s.len() == 13 {
        if !validate_isbn13(&s) {
            return None;
        }
        if ISBN_BLACKLIST.contains(&s.as_str()) {
            return None;
        }
        if is_trivial_isbn_body(&s) {
            return None;
        }
        Some(s)
    } else {
        None
    }
}

/// Validar ISBN-10.
fn validate_isbn10(s: &str) -> bool {
    if s.len() != 10 {
        return false;
    }
    let mut sum = 0u32;
    for (i, c) in s.chars().enumerate() {
        let digit = if c == 'X' || c == 'x' {
            10
        } else {
            c.to_digit(10).unwrap_or(0)
        };
        sum += digit * (10 - i as u32);
    }
    sum.is_multiple_of(11)
}

/// Validar ISBN-13.
fn validate_isbn13(s: &str) -> bool {
    if s.len() != 13 {
        return false;
    }
    let mut sum = 0u32;
    for (i, c) in s.chars().enumerate() {
        let digit = c.to_digit(10).unwrap_or(0);
        if i % 2 == 0 {
            sum += digit;
        } else {
            sum += digit * 3;
        }
    }
    sum.is_multiple_of(10)
}

/// Converter ISBN-10 para ISBN-13.
fn to_isbn13(s10: &str) -> String {
    if s10.len() != 10 {
        return s10.to_string();
    }
    let mut s13 = String::with_capacity(13);
    s13.push_str("978");
    s13.push_str(&s10[..9]);
    // Calcular dígito verificador ISBN-13
    let mut sum = 0u32;
    for (i, c) in s13.chars().enumerate() {
        let digit = c.to_digit(10).unwrap_or(0);
        if i % 2 == 0 {
            sum += digit;
        } else {
            sum += digit * 3;
        }
    }
    let check_digit = (10 - sum % 10) % 10;
    s13.push_str(&check_digit.to_string());
    s13
}

/// Verificar se o corpo do ISBN-13 é trivial (dígito repetido).
fn is_trivial_isbn_body(s13: &str) -> bool {
    let digits: Vec<char> = s13.chars().collect();
    if digits.len() != 13 {
        return false;
    }
    // Verificar se todos os dígitos são iguais (exceto possivelmente o primeiro 978)
    let first = digits[0];
    if digits.iter().all(|&c| c == first) {
        return true;
    }
    // Verificar sequências conhecidas de ISBN trivial
    matches!(s13, "9780000000000" | "9781111111111" | "9782222222222" | "9783333333333" | "9784444444444" | "9785555555555" | "9786666666666" | "9787777777777" | "9788888888888" | "9789999999999")
}

// ---------------------------------------------------------------------------
// _classification_to_dict -> classification_to_dict
// ---------------------------------------------------------------------------

/// Converter um `LlmClassificationOutput` para `serde_json::Value`, espelhando
/// `_classification_to_dict` do Python (incluindo normalização de DOI/ISBN e
/// campos seriais PR #14).
pub fn classification_to_dict(result: &LlmClassificationOutput) -> Value {
    let subarea = result.subarea.trim();
    let subarea = if subarea.is_empty() { "Geral" } else { subarea };
    let especialidade = result.especialidade.trim();
    let especialidade = if especialidade.is_empty() { "Geral" } else { especialidade };
    let tipo_str = result.tipo.as_str();

    let mut d: serde_json::Map<String, Value> = serde_json::Map::new();
    d.insert("grande_area".to_string(), Value::String(result.grande_area.clone()));
    d.insert("area_basica".to_string(), Value::String(result.area_basica.clone()));
    d.insert("subarea".to_string(), Value::String(subarea.to_string()));
    d.insert("especialidade".to_string(), Value::String(especialidade.to_string()));
    d.insert("tipo".to_string(), Value::String(tipo_str.to_string()));
    d.insert(
        "authors".to_string(),
        Value::Array(
            result
                .authors
                .iter()
                .map(|a| Value::String(a.clone()))
                .collect(),
        ),
    );
    d.insert("title".to_string(), Value::String(result.title.clone()));
    d.insert("subtitle".to_string(), Value::String(result.subtitle.clone()));
    d.insert(
        "year".to_string(),
        result.year.map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "publisher".to_string(),
        result.publisher.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "city".to_string(),
        result.city.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "edition".to_string(),
        result.edition.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "journal_name".to_string(),
        result.journal_name.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "volume".to_string(),
        result.volume.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "number".to_string(),
        result.number.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "pages".to_string(),
        result.pages.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "doi".to_string(),
        result.doi.as_deref().and_then(|d| normalize_doi_str(d).map(Value::String)).unwrap_or(Value::Null),
    );
    d.insert(
        "isbn".to_string(),
        result.isbn.as_deref().and_then(|i| normalize_isbn_str(i).map(Value::String)).unwrap_or(Value::Null),
    );
    d.insert(
        "confidence_score".to_string(),
        Value::from(result.confidence_score),
    );
    d.insert("reasoning".to_string(), Value::String(result.reasoning.clone()));
    d.insert(
        "provider_name".to_string(),
        Value::String(result.provider_name.clone()),
    );
    d.insert(
        "model_name".to_string(),
        Value::String(result.model_name.clone()),
    );

    // --- Campos seriais (PR #14) ---
    d.insert(
        "periodico".to_string(),
        result.journal_name.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "publication_month".to_string(),
        result.publication_month.map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "publication_month_end".to_string(),
        result.publication_month_end.map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "publication_year_end".to_string(),
        result.publication_year_end.map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "issn".to_string(),
        result.issn.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "journal_genre".to_string(),
        result.journal_genre.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "volume_label".to_string(),
        result.volume_label.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "issue_designation".to_string(),
        result.issue_designation.as_deref().map(Value::from).unwrap_or(Value::Null),
    );
    d.insert(
        "serial_evidence".to_string(),
        result.serial_evidence.as_deref().map(Value::from).unwrap_or(Value::Null),
    );

    // Periódico canônico para roteamento/índice.
    if (tipo_str == "Revista" || tipo_str == "Revista Científica")
        && result.journal_name.is_some()
    {
        let canonical = canonical_journal(result.journal_name.as_deref().unwrap_or(""));
        d.insert(
            "_journal_canonical".to_string(),
            Value::String(canonical.unwrap_or_default()),
        );
    }

    Value::Object(d)
}

// ---------------------------------------------------------------------------
// _apply_canonical_normalization -> apply_canonical_normalization
// ---------------------------------------------------------------------------

/// Tipos de documento considerados artigo (OpenAlex) para regras de bloqueio de merge.
const _ARTICLE_DOCUMENT_TYPES: &[&str] = &[
    "article", "journal-article", "editorial", "letter", "erratum", "paratext", "review",
];

/// Aplicar normalização de autores, identificadores e taxonomia controlada,
/// espelhando `_apply_canonical_normalization` do Python.
///
/// Recebe a classificação já convertida em `Value` (saída de
/// `classification_to_dict`) e a muta in-place.
pub fn apply_canonical_normalization(classification: &mut Value) {
    // Extrair dados necessários antes do empréstimo mutável (normalize_and_resolve_taxonomy
    // pega &Value imutável).
    let _tipo_str = classification
        .get("tipo")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let authors: Vec<String> = classification
        .get("authors")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let authors_norm = normalize_authors(&authors);
    let first_author_key = extract_first_author_key(&authors_norm);

    // Chamar normalize_and_resolve_taxonomy com uma cópia imutável.
    let classification_immutable = classification.clone();
    let resolved = normalize_and_resolve_taxonomy(&classification_immutable, &first_author_key);

    let obj = classification.as_object_mut().expect("classification deve ser objeto");

    // Autores normalizados.
    if !authors_norm.is_empty() {
        obj.insert(
            "authors".to_string(),
            Value::Array(
                authors_norm
                    .iter()
                    .map(|a| Value::String(a.clone()))
                    .collect(),
            ),
        );
    }

    // Revista: não usar 'Autor Desconhecido' como prefixo/autor.
    if matches!(
        obj.get("tipo").and_then(|v| v.as_str()),
        Some("Revista") | Some("Revista Científica")
    ) {
        obj.insert("authors".to_string(), Value::Array(Vec::new()));
    }

    // [BUG-TXT-01] Normalizar acentos TeX nos campos de texto.
    for field in ["title", "subtitle", "publisher", "journal_name"] {
        if let Some(v) = obj.get(field).and_then(|v| v.as_str()) {
            if !v.is_empty() {
                obj.insert(field.to_string(), Value::String(normalize_tex_accents(v)));
            }
        }
    }

    if let Some(ga) = resolved.get("grande_area").and_then(|v| v.as_str()) {
        if !ga.is_empty() {
            obj.insert("grande_area".to_string(), Value::String(ga.to_string()));
        }
    }
    if let Some(ab) = resolved.get("area_basica").and_then(|v| v.as_str()) {
        if !ab.is_empty() {
            obj.insert("area_basica".to_string(), Value::String(ab.to_string()));
        }
    }
    if let Some(sa) = resolved.get("subarea").and_then(|v| v.as_str()) {
        if !sa.is_empty() {
            obj.insert("subarea".to_string(), Value::String(sa.to_string()));
        }
    }
    if let Some(es) = resolved.get("especialidade").and_then(|v| v.as_str()) {
        if !es.is_empty() {
            obj.insert("especialidade".to_string(), Value::String(es.to_string()));
        }
    }

    if let Some(d) = obj.get("doi").and_then(|v| v.as_str()) {
        if let Some(dn) = normalize_doi_str(d) {
            obj.insert("doi".to_string(), Value::String(dn));
        }
    }
    if let Some(i) = obj.get("isbn").and_then(|v| v.as_str()) {
        if !i.is_empty() {
            if let Some(n) = normalize_isbn_str(i) {
                obj.insert("isbn".to_string(), Value::String(n));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// BUG-ENRICH-01: regras de bloqueio de merge de metadados externos
// ---------------------------------------------------------------------------

/// Resultado da aplicação das regras de bloqueio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnrichmentVerdict {
    /// Enriquecimento integrado normalmente.
    Integrated,
    /// Enriquecimento descartado (manter classificação local).
    Rejected,
}

/// Aplicar regras de coerência de metadados externos (BUG-ENRICH-01).
///
/// Regras:
/// 1. Busca textual (text_search): validar coerência entre o título da
///    classificação e o título do metadado externo. Se divergir, pular TODO
///    o merge externo.
/// 2. Regras por tipo documental antes de herdarmos campos:
///    - Livro: block journal, number; se OpenAlex + article, block volume,
///      pages, doi; aceitar DOI em Livro apenas se doc.detected_doi existir OU
///      document_type_hint for monográfico com match validado.
///    - Tese/Dissertacao, Outros: se OpenAlex + text_search + article, block
///      journal, number.
///    - Revista: não herdar DOI/ISBN/autor/journal de artigo externo
///      (block journal, number, doi, isbn).
///
/// Retorna o veredito e (opcionalmente) a classificação com campos
/// herdados aplicados.
pub fn apply_enrichment_rules(
    classification: &mut Value,
    external_metadata: Option<&tomus_core::models::ExternalMetadata>,
    doc_detected_doi: Option<&str>,
    _doc_detected_isbn: Option<&str>,
    doc_tipo: &str,
) -> EnrichmentVerdict {
    let obj = classification.as_object_mut().expect("classification deve ser objeto");

    let ext = match external_metadata {
        Some(e) => e,
        None => return EnrichmentVerdict::Integrated,
    };

    let match_origin = ext.match_origin.as_str();
    let ext_title = ext.title.trim();
    let ext_source = ext.source.as_str();
    let ext_doc_type = ext.document_type_hint.as_deref().unwrap_or("").trim().to_lowercase();

    // --- Regra 1: busca textual, validar coerência de título ---
    if match_origin == "text_search" && !ext_title.is_empty() {
        if let Some(class_title) = obj.get("title").and_then(|v| v.as_str()) {
            let q = class_title.trim();
            let a = ext_title.trim();
            let len_ratio = q.len().min(a.len()) as f64 / (1.0_f64.max(q.len().max(a.len()) as f64));

            // Sem rapidfuzz (não é dependência do workspace): comparar títulos
            // normalizados em lowercase (igualdade ou subconjunto), espelhando
            // o branch `else` do Python.
            let qn = q.to_lowercase();
            let an = a.to_lowercase();
            let sort_ok = qn == an || qn.contains(&an) || an.contains(&qn);

            if len_ratio < 0.45 || !sort_ok {
                // Pular TODO o merge externo.
                return EnrichmentVerdict::Rejected;
            }
        }
    }

    let mut block_journal = false;
    let mut block_number = false;
    let mut block_volume = false;
    let mut block_pages = false;
    let mut block_doi = false;
    let mut block_isbn = false;

    // --- Regra 2: regras por tipo documental ---
    match doc_tipo {
        "Livro" => {
            block_journal = true;
            block_number = true;
            if ext_source == "openalex"
                && _ARTICLE_DOCUMENT_TYPES.contains(&ext_doc_type.as_str())
            {
                block_volume = true;
                block_pages = true;
                block_doi = true;
            }
            // Aceitar DOI em Livro apenas se doc.detected_doi existir OU
            // document_type_hint for monográfico com match validado.
            let monografico = matches!(
                ext_doc_type.as_str(),
                "book" | "monograph" | "edited-book" | "book-chapter"
            );
            if doc_detected_doi.is_none()
                && !(monografico && match_origin != "text_search")
            {
                block_doi = true;
            }
        }
        "Tese_Dissertacao" | "Outros" => {
            if ext_source == "openalex"
                && match_origin == "text_search"
                && _ARTICLE_DOCUMENT_TYPES.contains(&ext_doc_type.as_str())
            {
                block_journal = true;
                block_number = true;
            }
        }
        "Revista" | "Revista Científica" => {
            block_journal = true;
            block_number = true;
            block_doi = true;
            block_isbn = true;
        }
        _ => {}
    }

    // Aplicar blocos: herdar campos apenas se não bloqueados.
    if !block_journal {
        if obj.get("publisher").is_none() {
            if let Some(p) = ext.publisher.as_deref() {
                obj.insert("publisher".to_string(), Value::String(p.to_string()));
            }
        }
        if obj.get("city").is_none() {
            if let Some(c) = ext.city.as_deref() {
                obj.insert("city".to_string(), Value::String(c.to_string()));
            }
        }
        if obj.get("edition").is_none() {
            if let Some(e) = ext.edition.as_deref() {
                obj.insert("edition".to_string(), Value::String(e.to_string()));
            }
        }
        if !block_journal && obj.get("journal_name").is_none() {
            if let Some(j) = ext.journal_name.as_deref() {
                obj.insert(
                    "journal_name".to_string(),
                    Value::String(j.to_string()),
                );
            }
        }
        if !block_volume && obj.get("volume").is_none() {
            if let Some(v) = ext.volume.as_deref() {
                obj.insert("volume".to_string(), Value::String(v.to_string()));
            }
        }
        if !block_number && obj.get("number").is_none() {
            if let Some(n) = ext.number.as_deref() {
                obj.insert("number".to_string(), Value::String(n.to_string()));
            }
        }
        if !block_pages && obj.get("pages").is_none() {
            if let Some(p) = ext.pages.as_deref() {
                obj.insert("pages".to_string(), Value::String(p.to_string()));
            }
        }
        if !block_doi && obj.get("doi").is_none() {
            if let Some(d) = ext.doi.as_deref() {
                if let Some(dn) = normalize_doi_str(d) {
                    obj.insert("doi".to_string(), Value::String(dn));
                }
            }
        }
        if !block_isbn && obj.get("isbn").is_none() {
            if let Some(i) = ext.isbn.as_deref() {
                if let Some(n) = normalize_isbn_str(i) {
                    obj.insert("isbn".to_string(), Value::String(n));
                }
            }
        }
    }

    EnrichmentVerdict::Integrated
}

// ---------------------------------------------------------------------------
// _organizer_filename -> organizer_filename
// ---------------------------------------------------------------------------

/// Montar o nome de arquivo a partir da classificação, espelhando
/// `_organizer_filename` do Python.
///
/// Para revistas usa `format_periodical_filename` (sem autor, sem subtítulo
/// de capa). Para livros usa `format_academic_filename`.
pub fn organizer_filename(
    classification: &Value,
    dest_dir: Option<&Path>,
) -> String {
    let tipo = classification.get("tipo").and_then(|v| v.as_str()).unwrap_or("");
    let authors: Vec<String> = classification
        .get("authors")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let title = classification.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let subtitle = classification.get("subtitle").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let year = classification.get("year").and_then(|v| v.as_i64());

    if tipo == "Revista" || tipo == "Revista Científica" {
        // Revista: usar nomeador dedicado de periódico (sem autor, sem subtítulo de capa).
        let journal = classification
            .get("periodico")
            .or_else(|| classification.get("journal_name"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let volume = classification.get("volume").and_then(|v| v.as_str());
        let volume_label = classification.get("volume_label").and_then(|v| v.as_str());
        let number = classification
            .get("number")
            .or_else(|| classification.get("numero"))
            .and_then(|v| v.as_str());
        let issue_designation = classification.get("issue_designation").and_then(|v| v.as_str());
        let supplement = classification.get("supplement").and_then(|v| v.as_str());
        let sha = classification.get("sha256").and_then(|v| v.as_str());

        return format_periodical_filename(
            &journal,
            &title,
            &subtitle,
            year,
            classification
                .get("publication_month")
                .and_then(|v| v.as_u64())
                .map(|v| v as u32),
            classification
                .get("publication_month_end")
                .and_then(|v| v.as_u64())
                .map(|v| v as u32),
            classification.get("publication_year_end").and_then(|v| v.as_i64()),
            volume,
            volume_label,
            number,
            issue_designation,
            supplement,
            ".pdf",
            dest_dir,
            None, // max_full_path_chars
            sha,
        );
    }

    format_academic_filename(
        &authors,
        &title,
        &subtitle,
        year,
        ".pdf",
        dest_dir,
        None,
    )
}
