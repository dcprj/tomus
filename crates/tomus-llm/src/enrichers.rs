//! Enriquecedores OpenAlex e Google Books (funções puras, sem rede).
//! Porte de `src/tomus/core/enrichers.py` para Rust.
//!
//! ## Paridade do fuzzy matching
//! O Python usa `rapidfuzz.fuzz.token_sort_ratio`. O crate Rust `rapidfuzz`
//! (0.5) ainda não expõe essa função, então ela é implementada aqui com o
//! algoritmo idêntico: dividir em tokens, ordenar, juntar e aplicar o
//! **ratio Indel** (`(len_max - dist_indel) / len_max`), que é o ratio
//! base do rapidfuzz (não é Levenshtein nem difflib).

use std::collections::HashSet;
use std::sync::LazyLock;
use tomus_core::models::ExternalMetadata;

/// Distância Indel (Levenshtein sem substituição) — base do ratio rapidfuzz.
fn indel_distance(a: &[char], b: &[char]) -> usize {
    let (len_a, len_b) = (a.len(), b.len());
    if len_a == 0 {
        return len_b;
    }
    if len_b == 0 {
        return len_a;
    }
    let mut prev_row: Vec<usize> = (0..=len_b).collect();
    let mut curr_row = vec![0usize; len_b + 1];
    for i in 1..=len_a {
        curr_row[0] = i;
        for j in 1..=len_b {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 2 };
            curr_row[j] = (prev_row[j] + 1) // deleção
                .min(curr_row[j - 1] + 1) // inserção
                .min(prev_row[j - 1] + cost); // match/substituição-cara
        }
        std::mem::swap(&mut prev_row, &mut curr_row);
    }
    prev_row[len_b]
}

/// Ratio Indel em escala 0–100 (paridade `rapidfuzz.fuzz.ratio`).
///
/// Fórmula do rapidfuzz: `(len_a + len_b - dist_indel) / (len_a + len_b)`.
/// (NÃO é `(max_len - dist)/max_len` — essa variante divergiria ~15 pontos
/// em strings de tamanhos muito diferentes; flagrado por fixture real.)
fn indel_ratio(a: &str, b: &str) -> f64 {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let total = a_chars.len() + b_chars.len();
    if total == 0 {
        return 100.0;
    }
    let dist = indel_distance(&a_chars, &b_chars);
    (1.0 - dist as f64 / total as f64) * 100.0
}

/// `token_sort_ratio` fiel ao rapidfuzz: tokens ordenados + ratio Indel.
pub fn token_sort_ratio(a: &str, b: &str) -> f64 {
    let sort_tokens = |s: &str| -> String {
        let mut t: Vec<&str> = s.split_whitespace().collect();
        t.sort_unstable();
        t.join(" ")
    };
    indel_ratio(&sort_tokens(a), &sort_tokens(b))
}

/// Réplica obsoleta (difflib) — mantida apenas para referência histórica.
/// Divergia do rapidfuzz em até +9 pontos; NÃO usar em código de produção.
#[allow(dead_code)]
fn sequence_matcher_ratio(a: &str, b: &str) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let len_a = a_chars.len();
    let len_b = b_chars.len();

    // DP para longest common substring (bloco comum contíguo)
    let mut max_block = 0usize;
    let mut dp = vec![0usize; len_b + 1];
    for i in 1..=len_a {
        let mut prev = 0usize;
        for j in 1..=len_b {
            let temp = dp[j];
            if a_chars[i - 1] == b_chars[j - 1] {
                dp[j] = prev + 1;
                if dp[j] > max_block {
                    max_block = dp[j];
                }
            } else {
                dp[j] = 0;
            }
            prev = temp;
        }
    }

    let total = len_a + len_b;
    if total == 0 {
        1.0
    } else {
        (2.0 * max_block as f64) / total as f64
    }
}

/// Limiar de similaridade para buscas por título/autor (Item 16).
pub const _SIMILARITY_THRESHOLD: f64 = 88.0;

/// Similaridade mínima de título para aceitar doi/isbn retornado por busca textual.
pub const _TITLE_SIMILARITY_MIN_FOR_ID: f64 = 0.65;

/// Stopwords para busca textual.
pub static _TEXT_SEARCH_STOPWORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    [
        "a", "o", "os", "as", "um", "uma", "uns", "umas", "de", "do", "da", "dos",
        "das", "e", "em", "no", "na", "nos", "nas", "por", "para", "com", "sem",
        "sobre", "entre", "que", "ou", "mas", "se", "como", "mais", "menos",
        "the", "an", "and", "or", "of", "in", "on", "at", "to", "for",
        "with", "by", "from",
    ]
    .into_iter()
    .collect()
});

/// Rótulos estruturais genéricos.
pub static _TEXT_SEARCH_STRUCTURAL_LABELS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    [
        "capitulo", "sumario", "prefacio", "introducao", "apresentacao",
        "indice", "anexo", "capa", "ebook", "livro",
    ]
    .into_iter()
    .collect()
});

/// Remover acentos via NFKD (decompõe e descarta marcas combinantes).
pub fn _strip_accents(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    // Mapeamento manual de acentos comuns (equivalente ao NFKD sem acento).
    let mapeado: String = text
        .chars()
        .map(tomus_core::text_utils::accent_map_char)
        .collect();
    mapeado
}

/// Normalizar título para comparação (sem acentos, minúsculas, alfanumérico/espaços).
pub fn _normalize_title_for_match(title: &str) -> String {
    if title.is_empty() {
        return String::new();
    }
    let stripped = _strip_accents(title);
    let lowered = stripped.to_lowercase();
    let alnum: String = lowered
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' { c } else { ' ' })
        .collect();
    let colapsado: String = alnum
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ");
    colapsado
}

/// Extrair sobrenomes de uma lista de autores.
pub fn _author_surnames(authors: &[String]) -> HashSet<String> {
    let mut surnames: HashSet<String> = HashSet::new();
    for author in authors {
        let raw = author.trim();
        if raw.is_empty() {
            continue;
        }
        let surname_part = if raw.contains(',') {
            raw.split(',').next().unwrap_or(raw).trim()
        } else {
            raw.split_whitespace().last().unwrap_or("")
        };
        let surname = _strip_accents(surname_part).to_lowercase();
        if !surname.is_empty() {
            surnames.insert(surname);
        }
    }
    surnames
}

/// Validar se um título é adequado para busca textual na OpenAlex/Google Books.
pub fn _is_valid_text_search_title(title: &str) -> bool {
    if title.trim().is_empty() {
        return false;
    }
    let normalized = _normalize_title_for_match(title);
    if normalized.is_empty() {
        return false;
    }
    let alnum_count = normalized.chars().filter(|ch| ch.is_ascii_alphanumeric()).count();
    if alnum_count < 12 {
        return false;
    }
    let tokens: Vec<&str> = normalized
        .split_whitespace()
        .filter(|t| !t.is_empty() && !_TEXT_SEARCH_STOPWORDS.contains(*t))
        .collect();
    if tokens.len() < 2 {
        return false;
    }
    if _TEXT_SEARCH_STRUCTURAL_LABELS.contains(normalized.trim().to_lowercase().as_str()) {
        return false;
    }
    true
}

/// Calcular métrica composta de correspondência de título/autor.
pub fn _compute_text_match_score(
    query_title: &str,
    api_title: &str,
    query_author: Option<&str>,
    api_authors: Option<&[String]>,
) -> (bool, f64) {
    let q = _normalize_title_for_match(query_title);
    let a = _normalize_title_for_match(api_title);
    if q.is_empty() || a.is_empty() {
        return (false, 0.0);
    }

    let len_ratio = q.len().min(a.len()) as f64 / (1.0_f64.max(q.len().max(a.len()) as f64));
    if len_ratio < 0.45 {
        return (false, 0.0);
    }

    // Paridade EXATA com rapidfuzz.fuzz.token_sort_ratio do Python:
    // mesmo algoritmo Indel sobre tokens ordenados (ver docs do módulo).
    let sort_score = token_sort_ratio(&q, &a);

    let q_set: HashSet<&str> = q.split_whitespace().collect();
    let a_set: HashSet<&str> = a.split_whitespace().collect();
    let intersecao = q_set.intersection(&a_set).count();
    let uniao = q_set.union(&a_set).count();
    let set_score = if uniao > 0 { intersecao as f64 / uniao as f64 * 100.0 } else { 0.0 };

    let mut author_match: Option<bool> = None;
    if let (Some(qa), Some(aa)) = (query_author, api_authors) {
        let query_surnames = _author_surnames(&[qa.to_string()]);
        let api_surnames = _author_surnames(aa);
        author_match = Some(!query_surnames.is_disjoint(&api_surnames));
    }

    let accepted = (sort_score >= 86.0
        && !(author_match == Some(false) && sort_score < 92.0))
        || (set_score >= 92.0 && len_ratio >= 0.65 && author_match == Some(true));

    let score: f64 = (sort_score / 100.0_f64).clamp(0.0_f64, 1.0_f64);
    (accepted, score)
}

/// Retornar True para erros transitórios (429, 5xx ou falha de transporte/timeout).
pub fn _is_enricher_retryable(status_code: Option<i32>, is_timeout_or_transport: bool) -> bool {
    if is_timeout_or_transport {
        return true;
    }
    matches!(
        status_code,
        Some(429) | Some(500) | Some(501) | Some(502) | Some(503) | Some(504)
    )
}

/// Enriquecer via OpenAPI por DOI (requer openalex_api_key).
pub fn enricher_openalex_by_doi(doi: &str, api_key: &str) -> Option<ExternalMetadata> {
    let _ = (doi, api_key);
    None
}

/// Enriquecer via OpenAPI por título (requer openalex_api_key).
pub fn enricher_openalex_by_title(title: &str, api_key: &str) -> Option<ExternalMetadata> {
    let _ = (title, api_key);
    None
}

/// Enriquecer via Google Books por ISBN (requer google_books_api_key).
pub fn enricher_google_books_by_isbn(isbn: &str, api_key: &str) -> Option<ExternalMetadata> {
    let _ = (isbn, api_key);
    None
}

/// Enriquecer via Google Books por título/autor (requer google_books_api_key).
pub fn enricher_google_books_by_title_author(
    title: &str,
    author: &str,
    api_key: &str,
) -> Option<ExternalMetadata> {
    let _ = (title, author, api_key);
    None
}
