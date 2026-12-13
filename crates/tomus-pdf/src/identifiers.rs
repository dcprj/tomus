//! Identificadores bibliográficos: DOI, ISBN-10/13, ISSN, blacklists, detecção CIP

use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashSet;

/// Extrai DOIs do texto
pub fn extract_dois(text: &str) -> Vec<String> {
    static DOI_REGEX: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(10\.\d{4,}(?:\.\d+)*/\S+)\b").expect("Invalid DOI regex")
    });

    DOI_REGEX
        .find_iter(text)
        .map(|m| m.as_str().trim_end_matches('.').to_string())
        .collect()
}

/// Valida e normaliza ISBN-10
pub fn normalize_isbn10(isbn: &str) -> Option<String> {
    let cleaned: String = isbn.chars().filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x').collect();
    if cleaned.len() != 10 {
        return None;
    }

    // Validate checksum
    let mut sum = 0;
    for (i, ch) in cleaned.chars().enumerate() {
        let val = if ch == 'X' || ch == 'x' { 10 } else { ch.to_digit(10)? };
        sum += val * (10 - i as u32);
    }
    if sum % 11 != 0 {
        return None;
    }

    Some(cleaned.to_uppercase())
}

/// Valida e normaliza ISBN-13
pub fn normalize_isbn13(isbn: &str) -> Option<String> {
    let cleaned: String = isbn.chars().filter(|c| c.is_ascii_digit()).collect();
    if cleaned.len() != 13 {
        return None;
    }

    // Validate checksum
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

/// Extrai ISBNs (10 e 13) do texto
pub fn extract_isbns(text: &str) -> Vec<String> {
    static ISBN_REGEX: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(?:ISBN[-\s:]?\s*)?(?:97[89][-\s:]?)?\d{1,5}[-\s:]?\d{1,7}[-\s:]?\d{1,6}[-\s:]?[\dXx]\b").expect("Invalid ISBN regex")
    });

    let mut isbns = Vec::new();
    for m in ISBN_REGEX.find_iter(text) {
        let candidate = m.as_str();
        if let Some(norm) = normalize_isbn13(candidate) {
            isbns.push(norm);
        } else if let Some(norm) = normalize_isbn10(candidate) {
            isbns.push(norm);
        }
    }
    isbns
}

/// Valida e normaliza ISSN
pub fn normalize_issn(issn: &str) -> Option<String> {
    let cleaned: String = issn.chars().filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x').collect();
    if cleaned.len() != 8 {
        return None;
    }

    // Validate checksum
    let mut sum = 0;
    for (i, ch) in cleaned.chars().enumerate() {
        let val = if ch == 'X' || ch == 'x' { 10 } else { ch.to_digit(10)? };
        sum += val * (8 - i as u32);
    }
    if sum % 11 != 0 {
        return None;
    }

    Some(format!("{}-{}", &cleaned[..4], &cleaned[4..]).to_uppercase())
}

/// Extrai ISSNs do texto
pub fn extract_issns(text: &str) -> Vec<String> {
    static ISSN_REGEX: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"(?i)\b(?:ISSN[-\s:]?\s*)?\d{4}[-\s:]?\d{3}[\dXx]\b").expect("Invalid ISSN regex")
    });

    ISSN_REGEX
        .find_iter(text)
        .filter_map(|m| normalize_issn(m.as_str()))
        .collect()
}

/// Blacklist de ISBNs/ISSNs conhecidos como problemáticos (ex: placeholders)
static ISBN_BLACKLIST: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    [
        "0000000000",
        "0000000000000",
        "1111111111",
        "1111111111111",
        "9999999999",
        "9999999999999",
        "1234567890",
        "1234567890123",
        "00000000",
        "11111111",
        "99999999",
        "9780000000000",
    ].into_iter().collect()
});

static ISSN_BLACKLIST: Lazy<HashSet<&'static str>> = Lazy::new(|| {
    ["0000-0000", "1111-1111", "9999-9999"].into_iter().collect()
});

/// Verifica se um ISBN está na blacklist
pub fn is_isbn_blacklisted(isbn: &str) -> bool {
    ISBN_BLACKLIST.contains(isbn)
}

/// Verifica se um ISSN está na blacklist
pub fn is_issn_blacklisted(issn: &str) -> bool {
    ISSN_BLACKLIST.contains(issn)
}

/// Detecta se o PDF tem ficha catalográfica (CIP - Cataloging in Publication)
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

/// Resultado da extração de identificadores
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
        assert_eq!(normalize_isbn10("0-306-40615-2"), Some("0306406152".to_string()));
        assert_eq!(normalize_isbn10("0306406152"), Some("0306406152".to_string()));
        // Exemplo classico com digito verificador X: 1-234-56789-X
        assert_eq!(normalize_isbn10("1-234-56789-X"), Some("123456789X".to_string()));
    }

    #[test]
    fn test_normalize_isbn10_invalid() {
        assert_eq!(normalize_isbn10("0-306-40615-3"), None); // wrong checksum
        assert_eq!(normalize_isbn10("123"), None); // too short
    }

    #[test]
    fn test_normalize_isbn13_valid() {
        assert_eq!(normalize_isbn13("978-0-306-40615-7"), Some("9780306406157".to_string()));
        assert_eq!(normalize_isbn13("9780306406157"), Some("9780306406157".to_string()));
    }

    #[test]
    fn test_normalize_isbn13_invalid() {
        assert_eq!(normalize_isbn13("978-0-306-40615-8"), None); // wrong checksum
        assert_eq!(normalize_isbn13("123"), None);
    }

    #[test]
    fn test_normalize_issn_valid() {
        assert_eq!(normalize_issn("1234-5679"), Some("1234-5679".to_string()));
        assert_eq!(normalize_issn("12345679"), Some("1234-5679".to_string()));
        // Exemplo valido com digito verificador X: 7000-000X (soma = 66, divisivel por 11)
        assert_eq!(normalize_issn("7000-000X"), Some("7000-000X".to_string()));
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
        assert!(isbns.contains(&"0306406152".to_string()));
    }

    #[test]
    fn test_isbn_blacklist() {
        assert!(is_isbn_blacklisted("0000000000"));
        assert!(is_isbn_blacklisted("9780000000000"));
        assert!(!is_isbn_blacklisted("9780306406157"));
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
        assert_eq!(ids.issns, vec!["1234-5679"]);
        assert!(ids.has_cip);
    }
}