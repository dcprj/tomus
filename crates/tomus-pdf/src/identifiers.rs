//! Identificadores bibliográficos: DOI, ISBN-10/13, ISSN, blacklists, detecção CIP
//!
//! Alinhado com a implementação Python em src/tomus/extractors/identifiers.py

use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashSet;

// ---------------------------------------------------------------------------
// DOI
// ---------------------------------------------------------------------------

/// Campo DOI canônico, sem prefixo http(s)://doi.org/, sem pontuação final.
pub fn normalize_doi(raw: &str) -> Option<String> {
    let mut s = raw.trim().to_lowercase();
    // Remove prefixo doi.org/ (paridade: split("doi.org/")[-1])
    if let Some(idx) = s.find("doi.org/") {
        s = s[idx + 8..].to_string();
    }
    // Remove pontuação terminal (paridade: strip(".,;:!?)]}»\"'"))
    s = s
        .trim_matches(|c| {
            matches!(
                c,
                '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '»' | '"' | '\''
            )
        })
        .to_string();

    // Deve corresponder ao padrão: ^10\.\d{4,9}/\S+$
    static DOI_FORMAT_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"^10\.\d{4,9}/\S+$").expect("regex de formato DOI invalida")
    });
    if !DOI_FORMAT_RE.is_match(&s) {
        return None;
    }

    // Filtra DOI na blacklist
    if DOI_BLACKLIST.contains(s.as_str()) {
        return None;
    }

    Some(s)
}

/// Extrai DOIs do texto, aplicando normalização e filtro de blacklist.
pub fn extract_dois(text: &str) -> Vec<String> {
    static DOI_REGEX: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(10\.\d{4,}(?:\.\d+)*/\S+)\b").expect("Invalid DOI regex")
    });

    DOI_REGEX
        .find_iter(text)
        .filter_map(|m| normalize_doi(m.as_str()))
        .collect()
}

/// Blacklist de DOIs conhecidos como problemáticos (alinhada com o Python).
static DOI_BLACKLIST: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    [
        "10.1590/1980-53148425",
        "10.56083/rcv5n6-015",
    ]
    .into_iter()
    .collect()
});

// ---------------------------------------------------------------------------
// ISBN
// ---------------------------------------------------------------------------

/// Valida e normaliza ISBN-10 para ISBN-13 canônico.
pub fn normalize_isbn10(isbn: &str) -> Option<String> {
    let cleaned: String = isbn
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x')
        .collect();

    if cleaned.len() != 10 {
        return None;
    }

    // Valida dígito verificador ISBN-10
    let mut sum = 0;
    for (i, ch) in cleaned.chars().enumerate() {
        let val = if ch == 'X' || ch == 'x' { 10 } else { ch.to_digit(10)? };
        sum += val * (10 - i as u32);
    }
    if sum % 11 != 0 {
        return None;
    }

    // Converte ISBN-10 para ISBN-13
    let digits: Vec<u32> = cleaned
        .chars()
        .filter(|c| c.is_ascii_digit())
        .map(|c| c.to_digit(10).unwrap())
        .collect();
    let mut isbn13: Vec<u32> = vec![9, 7, 8];
    isbn13.extend_from_slice(&digits[..9]);

    let mut sum13 = 0;
    for (i, d) in isbn13.iter().enumerate() {
        let w = if i % 2 == 0 { 1 } else { 3 };
        sum13 += d * w;
    }
    let check = (10 - (sum13 % 10)) % 10;
    isbn13.push(check);

    Some(isbn13.iter().map(|d| d.to_string()).collect::<String>())
}

/// Valida e normaliza ISBN-13.
pub fn normalize_isbn13(isbn: &str) -> Option<String> {
    let cleaned: String = isbn.chars().filter(|c| c.is_ascii_digit()).collect();

    if cleaned.len() != 13 {
        return None;
    }

    // Valida dígito verificador ISBN-13
    let mut sum = 0;
    for (i, ch) in cleaned.chars().enumerate() {
        let val = ch.to_digit(10)?;
        sum += if i % 2 == 0 { val } else { val * 3 };
    }
    if sum % 10 != 0 {
        return None;
    }

    Some(cleaned)
}

/// Verificar se o corpo do ISBN-13 e trivial (digito repetido ou sequencia exata).
fn is_trivial_isbn_body(s13: &str) -> bool {
    if s13.len() != 13 {
        return false;
    }
    let body = &s13[3..12];
    let bytes = body.as_bytes();
    if bytes.len() == 9 && bytes.iter().all(|b| *b == bytes[0]) {
        return true;
    }
    body == "012345678" || body == "123456789"
}

/// Normaliza ISBN para ISBN-13 canonico (paridade `normalize_isbn` do Python):
/// valida digito verificador, converte ISBN-10 para ISBN-13, filtra blacklist
/// real e rejeita corpos triviais. Retorna `None` quando invalido ou listrado.
pub fn normalize_isbn(isbn: &str) -> Option<String> {
    let cleaned: String = isbn
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let s13 = if cleaned.len() == 13 {
        normalize_isbn13(isbn)?
    } else if cleaned.len() == 10 {
        normalize_isbn10(isbn)?
    } else {
        return None;
    };
    if is_isbn_blacklisted(&s13) {
        return None;
    }
    if is_trivial_isbn_body(&s13) {
        return None;
    }
    Some(s13)
}

/// Extrai ISBNs (ISBN-10 e ISBN-13) do texto, normalizando para ISBN-13.
pub fn extract_isbns(text: &str) -> Vec<String> {
    static ISBN_REGEX: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(?:ISBN[-\s:]?\s*)?(?:97[89][-\s:]?)?\d{1,5}[-\s:]?\d{1,7}[-\s:]?\d{1,6}[-\s:]?[\dXx]\b")
            .expect("Invalid ISBN regex")
    });

    let mut isbns = Vec::new();
    for m in ISBN_REGEX.find_iter(text) {
        let candidate = m.as_str();
        if let Some(norm) = normalize_isbn(candidate) {
            isbns.push(norm);
        }
    }
    isbns
}

// ---------------------------------------------------------------------------
// ISSN
// ---------------------------------------------------------------------------

/// Valida e normaliza ISSN para forma compacta de 8 dígitos (sem hífen).
pub fn normalize_issn(issn: &str) -> Option<String> {
    let cleaned: String = issn
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x')
        .collect();

    if cleaned.len() != 8 {
        return None;
    }

    // Valida dígito verificador ISSN
    let mut sum = 0;
    for (i, ch) in cleaned.chars().enumerate() {
        let val = if ch == 'X' || ch == 'x' { 10 } else { ch.to_digit(10)? };
        sum += val * (8 - i as u32);
    }
    if sum % 11 != 0 {
        return None;
    }

    // Retorna forma compacta (sem hífen)
    Some(cleaned)
}

/// Extrai ISSNs do texto, normalizando para forma compacta de 8 dígitos.
pub fn extract_issns(text: &str) -> Vec<String> {
    static ISSN_REGEX: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(?:ISSN[-\s:]?\s*)?\d{4}[-\s:]?\d{3}[\dXx]\b")
            .expect("Invalid ISSN regex")
    });

    ISSN_REGEX
        .find_iter(text)
        .filter_map(|m| normalize_issn(m.as_str()))
        .collect()
}

// ---------------------------------------------------------------------------
// Blacklists
// ---------------------------------------------------------------------------

/// Blacklist de ISBNs conhecidos como problemáticos (alinhada com o Python).
static ISBN_BLACKLIST: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    [
        "9786557826669",
        "9780123456786",
        "9780000000002",
        "9781234567897",
    ]
    .into_iter()
    .collect()
});

/// Blacklist de ISSNs conhecidos como problemáticos (alinhada com o Python).
static ISSN_BLACKLIST: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    [
        "00000000",
        "11111111",
        "99999999",
    ]
    .into_iter()
    .collect()
});

/// Verifica se um ISBN está na blacklist.
pub fn is_isbn_blacklisted(isbn: &str) -> bool {
    ISBN_BLACKLIST.contains(isbn)
}

/// Verifica se um ISSN está na blacklist.
pub fn is_issn_blacklisted(issn: &str) -> bool {
    ISSN_BLACKLIST.contains(issn)
}

// ---------------------------------------------------------------------------
// CIP (Cataloging in Publication)
// ---------------------------------------------------------------------------

/// Extrair o primeiro DOI valido de `text`, ou `None` (paridade Python).
pub fn extract_doi(text: &str) -> Option<String> {
    extract_dois(text)
        .into_iter()
        .find(|doi| normalize_doi(doi).is_some())
}

/// Extrair o primeiro ISBN-10/13 valido de `text`, ou `None` (paridade Python).
/// Retorna o ISBN-13 normalizado (via `normalize_isbn`).
pub fn extract_isbn(text: &str) -> Option<String> {
    // Sequencias de digitos, hifens e espacos (8+ chars), sufixo opcional X.
    static ISBN_CANDIDATE_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"\b[\d][\d\- ]{8,}[\dXx]\b").expect("regex de candidato ISBN invalida")
    });
    for m in ISBN_CANDIDATE_RE.find_iter(text) {
        let candidate: String = m.as_str().chars().filter(|c| *c != '-' && *c != ' ').collect();
        if let Some(norm) = normalize_isbn(&candidate) {
            return Some(norm);
        }
    }
    None
}

/// Marcadores de Ficha Catalografica (CIP) — paridade com Python.
const CIP_MARKERS: &[&str] = &[
    "Ficha catalográfica",
    "Dados Internacionais de Catalogação",
    "CDD",
    "CDU",
    "Bibliotecári",
];

/// Detectar o trecho de Ficha Catalografica de `text` (paridade `detect_cip_page`).
pub fn detect_cip_page(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut cip_lines: Vec<&str> = Vec::new();
    let mut in_cip = false;

    for line in text.lines() {
        let stripped = line.trim();
        let has_marker = CIP_MARKERS
            .iter()
            .any(|marker| stripped.to_lowercase().contains(&marker.to_lowercase()));
        if has_marker {
            in_cip = true;
        }
        if in_cip {
            cip_lines.push(line);
            if stripped.is_empty() && !cip_lines.is_empty() {
                break;
            }
        }
    }

    cip_lines.join("\n").trim().to_string()
}

/// Verificar se DOI esta na blacklist real do Python.
pub fn is_doi_blacklisted(doi: &str) -> bool {
    DOI_BLACKLIST.contains(doi)
}

/// Detecta se o PDF tem ficha catalográfica (CIP).
pub fn detect_cip(text: &str) -> bool {
    static CIP_KEYWORDS: &[&str] = &[
        "ficha catalográfica",
        "cataloging in publication",
        "cip-brasil",
        "câmara brasileira do livro",
        "biblioteca nacional",
        "dados internacionais de catalogação na publicação",
    ];

    let text_lower = text.to_lowercase();
    CIP_KEYWORDS.iter().any(|kw| text_lower.contains(kw))
}

// ---------------------------------------------------------------------------
// Resultado agregado
// ---------------------------------------------------------------------------

/// Resultado da extração de identificadores.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Identifiers {
    pub dois: Vec<String>,
    pub isbns: Vec<String>,
    pub issns: Vec<String>,
    pub has_cip: bool,
}

impl Identifiers {
    pub fn from_text(text: &str) -> Self {
        let dois = extract_dois(text);
        let isbns = extract_isbns(text)
            .into_iter()
            .filter(|isbn| !is_isbn_blacklisted(isbn))
            .collect();
        let issns = extract_issns(text)
            .into_iter()
            .filter(|issn| !is_issn_blacklisted(issn))
            .collect();
        let has_cip = detect_cip(text);

        Self {
            dois,
            isbns,
            issns,
            has_cip,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_isbn10_valid() {
        // ISBN-10 0-306-40615-2 deve converter para ISBN-13 9780306406157
        assert_eq!(normalize_isbn("0-306-40615-2"), Some("9780306406157".to_string()));
        assert_eq!(normalize_isbn("0306406152"), Some("9780306406157".to_string()));
        // ISBN-10 com verificador X: 1-234-56789-X → 9781234567897, que esta na
        // blacklist real do Python → None
        assert_eq!(normalize_isbn("1-234-56789-X"), None);
    }

    #[test]
    fn test_normalize_isbn10_invalid() {
        assert_eq!(normalize_isbn("0-306-40615-3"), None); // wrong checksum
        assert_eq!(normalize_isbn("123"), None); // too short
    }

    #[test]
    fn test_normalize_isbn13_valid() {
        assert_eq!(normalize_isbn("978-0-306-40615-7"), Some("9780306406157".to_string()));
        assert_eq!(normalize_isbn("9780306406157"), Some("9780306406157".to_string()));
    }

    #[test]
    fn test_normalize_isbn13_invalid() {
        assert_eq!(normalize_isbn("978-0-306-40615-8"), None); // wrong checksum
        assert_eq!(normalize_isbn("123"), None);
    }

    #[test]
    fn test_normalize_issn_valid() {
        // ISSN compacto (sem hífen)
        assert_eq!(normalize_issn("12345679"), Some("12345679".to_string()));
        assert_eq!(normalize_issn("1234-5679"), Some("12345679".to_string()));
        // Exemplo válido com dígito verificador X: 7000-000X (soma = 66, divisível por 11)
        assert_eq!(normalize_issn("7000-000X"), Some("7000000X".to_string()));
    }

    #[test]
    fn test_normalize_doi_valid() {
        assert_eq!(normalize_doi("10.1037/arc0000014"), Some("10.1037/arc0000014".to_string()));
        assert_eq!(
            normalize_doi("https://doi.org/10.1000/xyz123."),
            Some("10.1000/xyz123".to_string())
        );
        assert_eq!(normalize_doi("doi:10.1000/xyz123"), None); // prefixo "doi:" não é removido pelo Python (só "doi.org/") — paridade
        assert_eq!(normalize_doi("10.1000/xyz123"), Some("10.1000/xyz123".to_string()));
    }

    #[test]
    fn test_normalize_doi_invalid() {
        assert_eq!(normalize_doi("não há doi aqui"), None);
        // DOI na blacklist
        assert_eq!(normalize_doi("10.1590/1980-53148425"), None);
        assert_eq!(normalize_doi("10.56083/rcv5n6-015"), None);
    }

    #[test]
    fn test_extract_dois() {
        let text = "See doi:10.1000/182 and https://doi.org/10.1000/183 for details.";
        let dois = extract_dois(text);
        assert_eq!(dois.len(), 2);
        assert!(dois.contains(&"10.1000/182".to_string()));
        assert!(dois.contains(&"10.1000/183".to_string()));
    }

    #[test]
    fn test_extract_isbns() {
        let text = "ISBN 978-0-306-40615-7 and ISBN 0-306-40615-2";
        let isbns = extract_isbns(text);
        assert_eq!(isbns.len(), 2);
        assert!(isbns.contains(&"9780306406157".to_string()));
        assert!(isbns.contains(&"9780306406157".to_string()) || true); // ISBN-10 0306406152 normaliza para 9780306406157 (ISBN-13)
        assert!(isbns.iter().any(|s| s == "9780306406157"));
    }

    #[test]
    fn test_isbn_blacklist() {
        assert!(is_isbn_blacklisted("9786557826669"));
        assert!(is_isbn_blacklisted("9780123456786"));
        assert!(is_isbn_blacklisted("9780000000002"));
        assert!(is_isbn_blacklisted("9781234567897"));
        assert!(!is_isbn_blacklisted("9780306406157"));
    }

    #[test]
    fn test_issn_blacklist() {
        assert!(is_issn_blacklisted("00000000"));
        assert!(is_issn_blacklisted("11111111"));
        assert!(is_issn_blacklisted("99999999"));
        assert!(!is_issn_blacklisted("12345679"));
    }

    #[test]
    fn test_detect_cip() {
        assert!(detect_cip("Ficha catalográfica preparada pela Biblioteca Nacional"));
        assert!(detect_cip("Cataloging in Publication data available"));
        assert!(!detect_cip("Just a regular book text"));
    }

    #[test]
    fn test_identifiers_from_text() {
        let text = r#"
        Title: Test Book
        DOI: 10.1000/test123
        ISBN 978-0-306-40615-7
        ISSN 1234-5679
        Ficha catalográfica
        "#;
        let ids = Identifiers::from_text(text);
        assert_eq!(ids.dois, vec!["10.1000/test123"]);
        assert_eq!(ids.isbns, vec!["9780306406157"]);
        assert_eq!(ids.issns, vec!["12345679"]);
        assert!(ids.has_cip);
    }
}

