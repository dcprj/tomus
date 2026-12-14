//! Normalização de domínio para fascículos de revista.
//!
//! Porte do `src/tomus/core/periodicals.py` para Rust.

use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::HashMap;

/// Meses em português (nomes completos e abreviações).
static MONTHS_PT: Lazy<HashMap<&'static str, u32>> = Lazy::new(|| {
    [
        ("janeiro", 1), ("fevereiro", 2), ("março", 3), ("abril", 4),
        ("maio", 5), ("junho", 6), ("julho", 7), ("agosto", 8),
        ("setembro", 9), ("outubro", 10), ("novembro", 11), ("dezembro", 12),
        ("jan", 1), ("fev", 2), ("mar", 3), ("abr", 4), ("mai", 5), ("jun", 6),
        ("jul", 7), ("ago", 8), ("set", 9), ("out", 10), ("nov", 11), ("dez", 12),
    ]
    .into_iter()
    .collect()
});

/// Meses em inglês (nomes completos e abreviações).
static MONTHS_EN: Lazy<HashMap<&'static str, u32>> = Lazy::new(|| {
    [
        ("january", 1), ("february", 2), ("march", 3), ("april", 4),
        ("may", 5), ("june", 6), ("july", 7), ("august", 8),
        ("september", 9), ("october", 10), ("november", 11), ("december", 12),
        ("jan", 1), ("feb", 2), ("mar", 3), ("apr", 4), ("may", 5), ("jun", 6),
        ("jul", 7), ("aug", 8), ("sep", 9), ("oct", 10), ("nov", 11), ("dec", 12),
    ]
    .into_iter()
    .collect()
});

static YEAR_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\b(19|20)\d{2}\b").expect("regex ano inválida"));

static MONTH_NUM_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\b(0?[1-9]|1[0-2])[./-](19|20)\d{2}\b").expect("regex mês numérico inválida")
});

static MONTH_NAME_RE: Lazy<Regex> = Lazy::new(|| {
    let mut months: Vec<&&str> = MONTHS_PT.keys().chain(MONTHS_EN.keys()).collect();
    months.sort_by_key(|m| std::cmp::Reverse(m.len()));
    let pattern = months
        .iter()
        .map(|m| regex::escape(m))
        .collect::<Vec<_>>()
        .join("|");
    Regex::new(&format!(r"(?i)\b({})\b", pattern)).expect("regex mês nome inválida")
});

/// Resultado de `parse_date`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DateParse {
    pub year: Option<u32>,
    pub month: Option<u32>,
    pub raw: String,
}

/// Extrair mês e ano de data PT/EN.
///
/// Retorna `year`, `month` (1-12 ou `None`) e `raw`. Nunca promove um
/// componente isolado de `07/1986` a número de fascículo.
pub fn parse_date(value: &str) -> DateParse {
    let text = value.trim().to_string();
    let mut result = DateParse {
        year: None,
        month: None,
        raw: text.clone(),
    };
    if text.is_empty() {
        return result;
    }

    // Ano explícito.
    if let Some(m) = YEAR_RE.find(&text) {
        if let Ok(y) = m.as_str().parse::<u32>() {
            result.year = Some(y);
        }
    }

    // Mês numérico no contexto MM/AAAA ou M/AAAA.
    if let Some(caps) = MONTH_NUM_RE.captures(&text) {
        if let Some(month) = caps.get(1).and_then(|m| m.as_str().parse::<u32>().ok()) {
            result.month = Some(month);
        }
        if result.year.is_none() {
            if let Some(year) = caps.get(2).and_then(|m| m.as_str().parse::<u32>().ok()) {
                result.year = Some(year);
            }
        }
        return result;
    }

    // Mês por extenso (PT ou EN).
    if let Some(caps) = MONTH_NAME_RE.captures(&text) {
        if let Some(name) = caps.get(1) {
            let key = name.as_str().to_lowercase();
            if let Some(&m) = MONTHS_PT.get(key.as_str()) {
                result.month = Some(m);
            } else if let Some(&m) = MONTHS_EN.get(key.as_str()) {
                result.month = Some(m);
            }
        }
    }

    result
}


/// Aliases verificados para periódicos.
pub const JOURNAL_ALIASES: &[(&str, &str)] = &[
    ("micro sistemas", "Micro Sistemas"),
    ("microsistemas", "Micro Sistemas"),
];

/// Normalizar texto para comparação (sem acento, minúsculas, pontuação removida).
fn fold_text(value: &str) -> String {
    let text: String = value.chars().flat_map(|c| c.to_lowercase()).collect();
    let decomposed: String = text.chars().map(super::text_utils::accent_map_char).collect();
    let cleaned: String = decomposed
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' { c } else { ' ' })
        .collect();
    cleaned.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Retornar a grafia canônica de um periódico, aplicando aliases verificados.
pub fn canonical_journal(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return None;
    }
    let cleaned = name.split_whitespace().collect::<Vec<&str>>().join(" ");
    let folded = fold_text(&cleaned);
    if folded.is_empty() {
        return None;
    }
    for (k, v) in JOURNAL_ALIASES {
        if folded == *k {
            return Some(v.to_string());
        }
    }
    Some(cleaned)
}

/// Chave comparativa para agrupamento por periódico.
pub fn journal_sort_key(name: &str) -> String {
    canonical_journal(name).map(|c| fold_text(&c)).unwrap_or_default()
}

/// Algarismo romano estrito.
const ROMAN_DIGITS: &[(&str, u32)] = &[
    ("M", 1000), ("CM", 900), ("D", 500), ("CD", 400),
    ("C", 100), ("XC", 90), ("L", 50), ("XL", 40),
    ("X", 10), ("IX", 9), ("V", 5), ("IV", 4), ("I", 1),
];

/// Verificar se é numeral romano canônico.
fn is_canonical_roman(s: &str) -> bool {
    let s = s.to_uppercase();
    if s.is_empty() {
        return false;
    }
    for c in s.chars() {
        if !matches!(c, 'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M') {
            return false;
        }
    }
    for c in ['V', 'L', 'D'] {
        if s.matches(c).count() > 1 {
            return false;
        }
    }
    true
}

/// Converter numeral romano estrito para decimal.
pub fn parse_roman(value: &str) -> Option<u32> {
    let s = value.trim();
    if s.is_empty() {
        return None;
    }
    let s = s.to_uppercase();
    if !is_canonical_roman(&s) {
        return None;
    }
    let mut total = 0;
    let mut prev = 0;
    for ch in s.chars().rev() {
        let val = ROMAN_DIGITS.iter().find(|(k, _)| k == &ch.to_string()).map(|(_, v)| *v).unwrap_or(0);
        if val < prev {
            total -= val;
        } else {
            total += val;
        }
        prev = val;
    }
    if total == 0 { None } else { Some(total) }
}

/// Resultado do parse de número de fascículo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueParse {
    pub kind: String,
    pub value: String,
    pub label: String,
    pub primary: String,
}

fn strip_leading_zeros(num: &str) -> String {
    let s = num.trim_start_matches('0');
    if s.is_empty() { "0".to_string() } else { s.to_string() }
}

/// Preencher com zeros a esquerda (paridade `zfill` do Python).
fn pad_left(value: &str, width: usize, pad: char) -> String {
    if value.len() >= width {
        value.to_string()
    } else {
        let mut out: String = std::iter::repeat_n(pad, width - value.len()).collect();
        out.push_str(value);
        out
    }
}

static ISSUE_DOUBLE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(0*[1-9]\d*)\s*/\s*(0*[1-9]\d*)$").expect("regex de fasciculo duplo invalida")
});

static ISSUE_ALPHA_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(0*[1-9]\d*)([A-Za-z])$").expect("regex de fasciculo alfanumerico invalida")
});

static ISSUE_SIMPLE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(0*[1-9]\d*|0)$").expect("regex de fasciculo simples invalida")
});

/// Parse de número de fascículo (paridade exata com o Python).
///
/// Gramática estrita: `simple`, `double` (nn/nn), `alpha` (nnA), `zero` (0).
/// Qualquer outra forma reverte para `raw` sem parsear.
pub fn parse_issue(value: &str) -> IssueParse {
    let raw = value.trim();
    if raw.is_empty() {
        return IssueParse {
            kind: "raw".to_string(),
            value: String::new(),
            label: String::new(),
            primary: String::new(),
        };
    }

    // Duplo: 52/53
    if let Some(caps) = ISSUE_DOUBLE_RE.captures(raw) {
        let first = strip_leading_zeros(&caps[1]);
        let second = strip_leading_zeros(&caps[2]);
        return IssueParse {
            kind: "double".to_string(),
            value: format!("{}-{}", first, second),
            label: format!("n{}-{}", pad_left(&first, 4, '0'), pad_left(&second, 4, '0')),
            primary: first,
        };
    }

    // Alfanumérico: 52A
    if let Some(caps) = ISSUE_ALPHA_RE.captures(raw) {
        let num = strip_leading_zeros(&caps[1]);
        let letter = caps[2].to_uppercase();
        return IssueParse {
            kind: "alpha".to_string(),
            value: format!("{}{}", num, letter),
            label: format!("n{}{}", pad_left(&num, 4, '0'), letter),
            primary: num,
        };
    }

    // Simples
    if ISSUE_SIMPLE_RE.is_match(raw) {
        let num = strip_leading_zeros(raw);
        return IssueParse {
            kind: if num == "0" { "zero" } else { "simple" }.to_string(),
            value: num.clone(),
            label: format!("n{}", pad_left(&num, 4, '0')),
            primary: num,
        };
    }

    // Gramática não reconhecida: reverter ao bruto.
    IssueParse {
        kind: "raw".to_string(),
        value: raw.to_string(),
        label: raw.to_string(),
        primary: raw.to_string(),
    }
}

static ISSUE_PREFIX_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:n[°º]?\.?|no\.?|numero\.?|#)\s*").expect("regex de prefixo inválida")
});

/// Remover prefixo de número de fascículo (n., n°, nº, no., numero, #).
fn strip_issue_prefix(value: &str) -> String {
    let v = value.trim();
    ISSUE_PREFIX_RE.replace(v, "").trim().to_string()
}

/// Verificar se a designação é redundante com o número do fascículo.
pub fn is_redundant_issue_designation(designation: &str, number: &str) -> bool {
    if number.trim().is_empty() {
        return false;
    }
    let number_parsed = parse_issue(number);
    let number_value = &number_parsed.value;
    if number_value.is_empty() || number_value == "0" {
        return false;
    }
    if designation.trim().is_empty() {
        return false;
    }
    let cleaned = strip_issue_prefix(designation);
    if cleaned.is_empty() {
        return false;
    }
    let designation_parsed = parse_issue(&cleaned);
    let designation_kind = &designation_parsed.kind;
    let designation_value = &designation_parsed.value;
    if designation_kind != "simple" && designation_kind != "alpha" && designation_kind != "double" {
        return false;
    }
    if designation_value == "0" {
        return false;
    }
    designation_value == number_value
}

/// Normalizar rótulo de suplemento.
pub fn supplement_label(value: &str) -> Option<String> {
    if value.trim().is_empty() {
        return None;
    }
    let s = value.trim().to_lowercase();
    // Regex do Python: r"supl\.?\s*-?\s*(\d+)" — mantem digitos como no original
    static SUPL_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"supl\.?\s*-?\s*(\d+)").expect("regex de suplemento invalida")
    });
    if let Some(caps) = SUPL_RE.captures(&s) {
        return Some(format!("supl-{}", &caps[1]));
    }
    if s == "suplemento" || s == "supl" || s == "supl." {
        return Some("supl-00".to_string());
    }
    None
}

/// Remover zeros à esquerda, preservando '0' quando expresso.
fn _zero_pad(value: &str, width: usize) -> String {
    if value.chars().all(|c| c.is_ascii_digit()) {
        pad_left(value, width, '0')
    } else {
        value.to_string()
    }
}

/// Formatar nome de exibição do fascículo.
pub fn format_display_name(
    journal: &str,
    year: Option<i64>,
    month: Option<i64>,
    volume: Option<&str>,
    volume_label: Option<&str>,
    issue: Option<&str>,
    designation: Option<&str>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.push(journal.to_string());

    match (year, month) {
        (Some(y), Some(m)) => parts.push(format!("{:04}-{:02}", y, m)),
        (Some(y), None) => parts.push(format!("{:04}", y)),
        _ => parts.push("s.d.".to_string()),
    }

    if let Some(vol) = volume {
        let vol_str = _zero_pad(vol, 3);
        let label = volume_label.unwrap_or("volume");
        if label != "volume" {
            parts.push(format!("v{} [{}]", vol_str, label));
        } else {
            parts.push(format!("v{}", vol_str));
        }
    }
    if let Some(iss) = issue {
        parts.push(format!("n{}", _zero_pad(iss, 4)));
    }
    if let Some(des) = designation {
        parts.push(des.to_string());
    }

    parts.join(" - ")
}

/// Formatar nome ordenável (data primeiro, depois volume e número numéricos).
pub fn format_sortable_name(
    journal: &str,
    year: Option<i64>,
    month: Option<i64>,
    volume: Option<&str>,
    issue: Option<&str>,
    designation: Option<&str>,
) -> String {
    let journal_part = journal;
    let date_part = match (year, month) {
        (Some(y), Some(m)) => format!("{:04}-{:02}", y, m),
        (Some(y), None) => format!("{:04}", y),
        _ => "9999-99".to_string(),
    };
    let vol_part = if let Some(v) = volume {
        if v.chars().all(|c| c.is_ascii_digit()) {
            format!("v{}", pad_left(&v.parse::<u32>().unwrap_or(0).to_string(), 3, '0'))
        } else {
            "v999".to_string()
        }
    } else {
        "v999".to_string()
    };
    let iss_part = if let Some(iss) = issue {
        if iss.chars().all(|c| c.is_ascii_digit()) {
            format!("n{}", pad_left(&iss.parse::<u32>().unwrap_or(0).to_string(), 4, '0'))
        } else {
            "n9999".to_string()
        }
    } else {
        "n9999".to_string()
    };
    let des_part = designation.unwrap_or("");
    if des_part.is_empty() {
        format!("{} - {} - {} - {}", journal_part, date_part, vol_part, iss_part)
    } else {
        format!("{} - {} - {} - {} - {}", journal_part, date_part, vol_part, iss_part, des_part)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_canonical_journal_alias() {
        assert_eq!(canonical_journal("micro sistemas"), Some("Micro Sistemas".to_string()));
        assert_eq!(canonical_journal("MICRO SISTEMAS"), Some("Micro Sistemas".to_string()));
        assert_eq!(canonical_journal("microsistemas"), Some("Micro Sistemas".to_string()));
        assert_eq!(canonical_journal("Revista de Tecnologia"), Some("Revista de Tecnologia".to_string()));
        assert_eq!(canonical_journal(""), None);
        assert_eq!(canonical_journal("   "), None);
    }

    #[test]
    fn test_journal_sort_key() {
        assert_eq!(journal_sort_key("Micro Sistemas"), "micro sistemas");
        assert_eq!(journal_sort_key("micro sistemas"), "micro sistemas");
    }

    #[test]
    fn test_parse_roman() {
        assert_eq!(parse_roman("V"), Some(5));
        assert_eq!(parse_roman("VIII"), Some(8));
        assert_eq!(parse_roman("X"), Some(10));
        assert_eq!(parse_roman(""), None);
        assert_eq!(parse_roman("ABCD"), None);
        assert_eq!(parse_roman("VV"), None);
    }

    #[test]
    fn test_parse_issue_simples() {
        let r = parse_issue("58");
        assert_eq!(r.kind, "simple");
        assert_eq!(r.value, "58");
        assert_eq!(r.label, "n0058");
        assert_eq!(r.primary, "58");
    }

    #[test]
    fn test_parse_issue_duplo() {
        let r = parse_issue("52/53");
        assert_eq!(r.kind, "double");
        assert_eq!(r.value, "52-53");
        assert_eq!(r.label, "n0052-0053");
        assert_eq!(r.primary, "52");
    }

    #[test]
    fn test_parse_issue_alfanumerico() {
        let r = parse_issue("52A");
        assert_eq!(r.kind, "alpha");
        assert_eq!(r.value, "52A");
        assert_eq!(r.label, "n0052A");
        assert_eq!(r.primary, "52");
    }

    #[test]
    fn test_parse_issue_zero() {
        let r = parse_issue("0");
        assert_eq!(r.kind, "zero");
        assert_eq!(r.value, "0");
        assert_eq!(r.label, "n0000");
        assert_eq!(r.primary, "0");
    }

    #[test]
    fn test_supplement_label() {
        assert_eq!(supplement_label("supl-01"), Some("supl-01".to_string()));
        assert_eq!(supplement_label("supl. 01"), Some("supl-01".to_string()));
        assert_eq!(supplement_label("suplemento"), Some("supl-00".to_string()));
        assert_eq!(supplement_label(""), None);
    }

    #[test]
    fn test_is_redundant_issue_designation() {
        assert!(is_redundant_issue_designation("N° 109", "109"));
        assert!(is_redundant_issue_designation("Nº 110", "110"));
        assert!(is_redundant_issue_designation("n. 109", "109"));
        assert!(!is_redundant_issue_designation("Edição Especial", "109"));
        assert!(!is_redundant_issue_designation("Suplemento", "109"));
        assert!(!is_redundant_issue_designation("N° 0", "109"));
        assert!(!is_redundant_issue_designation("N° 109", ""));
    }

    #[test]
    fn test_format_display_name() {
        let nome = format_display_name("Micro Sistemas", Some(1986), Some(7), None, None, None, None);
        assert_eq!(nome, "Micro Sistemas - 1986-07");

        let nome = format_display_name(
            "Micro Sistemas", Some(1986), Some(7), Some("5"), None, Some("58"), Some("supl-01"),
        );
        assert!(nome.contains("v005"));
        assert!(nome.contains("n0058"));
        assert!(nome.contains("supl-01"));
    }
}
