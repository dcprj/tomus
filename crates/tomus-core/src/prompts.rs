//! Prompt de sistema e payload contextual do classificador LLM.
//!
//! Porte do `src/tomus/core/prompts.py` para Rust.

use std::collections::HashSet;

/// Tamanho máximo do texto amostrado enviado ao classificador (em caracteres).
pub const MAX_SAMPLED_TEXT_CHARS: usize = 15_000;

/// Valores genéricos de título que reduzem a confiança quando não há autor.
pub const GENERIC_TITLES: &[&str] = &[
    "sem título", "sem titulo", "untitled", "unknown", "desconhecido",
    "documento", "pdf", "artigo", "livro", "slide",
];

/// Prefixos genéricos de exportação de escritório que reduzem a confiança.
pub const GENERIC_TITLE_PREFIXES: &[&str] = &[
    "microsoft powerpoint -",
    "microsoft word -",
];

/// Sufixos de autor pessoal.
const SURNAME_SUFFIXES: &[&str] = &[
    "filho", "junior", "jr", "neto", "sobrinho", "segundo",
];

/// Autores desconhecidos.
const UNKNOWN_AUTHORS: &[&str] = &[
    "autor desconhecido", "desconhecido", "anonimo", "anônimo", "unknown", "n/a",
];

/// Dobre texto para comparação (sem acentos, minúsculas).
fn fold_author_text(value: &str) -> String {
    let text: String = value.chars().flat_map(|c| c.to_lowercase()).collect();
    let decomposed: String = text.chars().map(super::text_utils::accent_map_char).collect();
    let cleaned: String = decomposed.chars().map(|c| if c.is_ascii_alphanumeric() || c == ' ' { c } else { ' ' }).collect();
    cleaned.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Identificar se o nome de autor representa uma instituição/órgão.
pub fn is_institutional_author(raw: &str) -> bool {
    let cleaned: String = raw.replace('\u{00a0}', " ")
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
        .trim_matches(|c| c == ' ' || c == '.' || c == ';')
        .to_string();
    if cleaned.is_empty() {
        return false;
    }
    let folded = fold_author_text(&cleaned);
    let institutional_aliases: &[(&str, &str)] = &[
        ("cfp", "Conselho Federal de Psicologia"),
        ("conselho federal de psicologia", "Conselho Federal de Psicologia"),
        ("apa", "American Psychiatric Association"),
        ("apa american psychiatric association", "American Psychiatric Association"),
        ("american psychiatric association", "American Psychiatric Association"),
        ("associacao americana de psiquiatria", "American Psychiatric Association"),
        ("oms", "Organização Mundial da Saúde"),
        ("who", "Organização Mundial da Saúde"),
        ("world health organization", "Organização Mundial da Saúde"),
        ("organizacao mundial da saude", "Organização Mundial da Saúde"),
    ];
    for (k, _v) in institutional_aliases {
        if folded == *k {
            return true;
        }
    }
    let institutional_re = [
        "conselho", "associa", "association", "organiza", "organization",
        "minist", "secretaria", "universidade", "university", "instituto",
        "institute", "fundacao", "fundação", "foundation", "sociedade",
        "society", "federa", "comissao", "comissão", "comite", "comitê",
        "governo", "forum", "fórum", "centro", "world health", "unesco",
        "unicef", "brasil", "crp", "cfp", "oms", "who",
    ];
    for pat in institutional_re {
        if folded.contains(pat) {
            if cleaned.contains(',') && cleaned.split(',').next().unwrap_or("").split_whitespace().count() == 1
                && !folded.starts_with("brasil")
            {
                return false;
            }
            return true;
        }
    }
    false
}

/// Normalizar nome de autor (pessoal ou institucional).
pub fn normalize_author_name(raw: &str) -> String {
    let cleaned: String = raw.replace('\u{00a0}', " ")
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
        .trim_matches(|c| c == ' ' || c == '.' || c == ';')
        .to_string();
    let folded = fold_author_text(&cleaned);
    if cleaned.is_empty() || UNKNOWN_AUTHORS.iter().any(|&u| u == folded) {
        return "Autor Desconhecido".to_string();
    }

    let institutional_aliases: &[(&str, &str)] = &[
        ("cfp", "Conselho Federal de Psicologia"),
        ("conselho federal de psicologia", "Conselho Federal de Psicologia"),
        ("apa", "American Psychiatric Association"),
        ("apa american psychiatric association", "American Psychiatric Association"),
        ("american psychiatric association", "American Psychiatric Association"),
        ("associacao americana de psiquiatria", "American Psychiatric Association"),
        ("oms", "Organização Mundial da Saúde"),
        ("who", "Organização Mundial da Saúde"),
        ("world health organization", "Organização Mundial da Saúde"),
        ("organizacao mundial da saude", "Organização Mundial da Saúde"),
    ];
    for (k, v) in institutional_aliases {
        if folded == *k {
            return v.to_string();
        }
    }

    if is_institutional_author(&cleaned) {
        let re = regex::Regex::new(r"^(Brasil)\s*[,.]\s*").unwrap();
        return re.replace_all(&cleaned, "$1. ").to_string();
    }

    if cleaned.contains(',') {
        let parts: Vec<&str> = cleaned.splitn(2, ',').collect();
        return format!("{}, {}", parts[0].trim(), parts.get(1).unwrap_or(&"").trim()).trim_matches(|c| c == ' ' || c == ',').to_string();
    }

    let parts: Vec<&str> = cleaned.split_whitespace().collect();
    if parts.len() == 1 {
        return parts[0].to_string();
    }

    let mut cut = parts.len() - 1;
    if SURNAME_SUFFIXES.iter().any(|s| *s == fold_author_text(parts.last().copied().unwrap_or("")).as_str()) && parts.len() > 2 {
        cut -= 1;
    }
    let surname: String = parts[cut..].join(" ");
    let given: String = parts[..cut].join(" ");
    format!("{}, {}", surname, given)
}

/// Normalizar e deduplicar lista de autores.
pub fn normalize_authors(authors: &[String]) -> Vec<String> {
    if authors.is_empty() {
        return Vec::new();
    }
    let mut result: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for raw in authors {
        let norm = normalize_author_name(raw);
        if norm.is_empty() {
            continue;
        }
        let key = fold_author_text(&norm);
        if !seen.contains(&key) {
            seen.insert(key);
            result.push(norm);
        }
    }
    result
}

/// Extrair chave canônica do sobrenome do primeiro autor.
pub fn extract_first_author_key(authors: &[String]) -> String {
    if authors.is_empty() {
        return String::new();
    }
    let norm = normalize_author_name(&authors[0]);
    if norm == "Autor Desconhecido" {
        return String::new();
    }
    if is_institutional_author(&norm) {
        return fold_author_text(&norm);
    }
    let surname = if norm.contains(',') {
        norm.split(',').next().unwrap_or(&norm).trim()
    } else {
        norm.trim()
    };
    let surname = re_replace_de_da_do(surname);
    fold_author_text(&surname).replace(' ', "")
}

/// Remover prefixos "de/da/do/dos/das" do sobrenome.
fn re_replace_de_da_do(s: &str) -> String {
    let prefixes = ["de ", "da ", "do ", "dos ", "das "];
    let s = s.trim();
    for p in prefixes {
        if let Some(rest) = s.strip_prefix(p) {
            return rest.to_string();
        }
    }
    s.to_string()
}

/// Sanitizar pistas de caminho de arquivo contra prompt injection.
pub fn sanitize_path_hint(value: &str, max_len: usize) -> String {
    let mut clean = value.to_string();
    clean = clean.replace("```", " ").replace("###", " ");
    clean = clean.replace("<<", " ").replace(">>", " ");
    clean = clean.replace("{{", " ").replace("}}", " ");
    clean = clean.replace("<|", " ").replace("|>", " ");
    clean = clean.replace("---", " ").replace("...", " ");
    let injection_tokens = [
        "ignore previous", "ignore anterior", "sobreescrever", "overwrite",
        "system:", "user:", "assistant:", "instrução:", "instruction:",
        "prompt:", "esqueça", "forget", "disregard", "desconsidere",
        "jailbreak", "dan ", "developer mode", "modo desenvolvedor",
    ];
    let mut lowered = clean.to_lowercase();
    for token in injection_tokens {
        lowered = lowered.replace(token, " ");
    }
    clean = lowered;
    clean = clean.replace(&['\r', '\n'][..], " ");
    for c in '\x00'..='\x1f' {
        clean = clean.replace(c, " ");
    }
    clean = clean.replace('\x7f', " ");
    clean.split_whitespace().collect::<Vec<&str>>().join(" ").chars().take(max_len).collect()
}

/// Truncar sampled_text priorizando a integralidade de cip_text.
pub fn truncate_sampled_text(sampled_text: &str, cip_text: &str) -> String {
    if sampled_text.len() <= MAX_SAMPLED_TEXT_CHARS {
        return sampled_text.to_string();
    }
    let reserve = cip_text.chars().count();
    let budget = MAX_SAMPLED_TEXT_CHARS.saturating_sub(reserve);
    if budget == 0 {
        return cip_text.chars().take(MAX_SAMPLED_TEXT_CHARS).collect();
    }
    // Python fatia por caractere (não byte): parity com sampled_text[:budget]
    let head: String = sampled_text.chars().take(budget).collect();
    format!("{}\n...{}", head, cip_text)
}

/// Estrutura de metadados externos (do enriquecimento).
#[derive(Debug, Clone)]
pub struct ExternalMetadata {
    pub source: String,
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

/// Verificar se um título é genérico/vazio sem autor identificável.
pub fn is_generic_title(title: &str) -> bool {
    if title.trim().is_empty() {
        return true;
    }
    let lowered = title.trim().to_lowercase();
    if GENERIC_TITLES.iter().any(|&t| t == lowered) {
        return true;
    }
    GENERIC_TITLE_PREFIXES.iter().any(|p| lowered.starts_with(p))
}

/// Formatar lista de autores para composição do nome de arquivo.
pub fn format_authors_for_filename(authors: &[String]) -> String {
    if authors.is_empty() {
        return "Autor Desconhecido".to_string();
    }
    if authors.len() == 1 {
        return authors[0].trim().to_string();
    }
    if authors.len() == 2 {
        let sobrenomes: Vec<String> = authors
            .iter()
            .filter(|a| !a.trim().is_empty())
            .filter_map(|a| a.split(',').next().map(|s| s.trim().to_string()))
            .collect();
        let sobrenomes: Vec<String> = sobrenomes.into_iter().filter(|s| !s.is_empty()).collect();
        if sobrenomes.len() == 2 {
            return format!("{}; {}", sobrenomes[0], sobrenomes[1]);
        }
        if sobrenomes.len() == 1 {
            return sobrenomes[0].clone();
        }
        return "Autor Desconhecido".to_string();
    }
    let primeiro_sobrenome = authors[0]
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if primeiro_sobrenome.is_empty() {
        return "Autor Desconhecido".to_string();
    }
    format!("{} et al.", primeiro_sobrenome)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_author_name_pessoal() {
        assert_eq!(normalize_author_name("Donald Woods Winnicott"), "Winnicott, Donald Woods");
        assert_eq!(normalize_author_name("Winnicott, Donald Woods"), "Winnicott, Donald Woods");
    }

    #[test]
    fn test_normalize_author_name_institucional() {
        assert_eq!(normalize_author_name("CFP"), "Conselho Federal de Psicologia");
        assert_eq!(normalize_author_name("conselho federal de psicologia"), "Conselho Federal de Psicologia");
        assert_eq!(normalize_author_name("APA"), "American Psychiatric Association");
        assert_eq!(normalize_author_name("OMS"), "Organização Mundial da Saúde");
        assert_eq!(normalize_author_name("WHO"), "Organização Mundial da Saúde");
    }

    #[test]
    fn test_normalize_author_name_desconhecido() {
        assert_eq!(normalize_author_name("Autor Desconhecido"), "Autor Desconhecido");
        assert_eq!(normalize_author_name("desconhecido"), "Autor Desconhecido");
        assert_eq!(normalize_author_name("anonimo"), "Autor Desconhecido");
        assert_eq!(normalize_author_name(""), "Autor Desconhecido");
    }

    #[test]
    fn test_normalize_authors() {
        let autores = vec!["Winnicott, Donald Woods".to_string(), "Lacan, Jacques".to_string()];
        let resultado = normalize_authors(&autores);
        assert_eq!(resultado, vec!["Winnicott, Donald Woods", "Lacan, Jacques"]);

        let autores = vec!["Donald Woods Winnicott".to_string(), "Jacques Lacan".to_string()];
        let resultado = normalize_authors(&autores);
        assert_eq!(resultado, vec!["Winnicott, Donald Woods", "Lacan, Jacques"]);

        assert_eq!(normalize_authors(&[]), Vec::<String>::new());
        assert_eq!(normalize_authors(&Vec::<String>::new()), Vec::<String>::new());
    }

    #[test]
    fn test_extract_first_author_key() {
        assert_eq!(extract_first_author_key(&["Winnicott, Donald Woods".to_string()]), "winnicott");
        assert_eq!(extract_first_author_key(&["Lacan, Jacques".to_string()]), "lacan");
        assert_eq!(extract_first_author_key(&["CFP".to_string()]), "conselho federal de psicologia");
        assert_eq!(extract_first_author_key(&[]), "");
    }

    #[test]
    fn test_is_institutional_author() {
        assert!(is_institutional_author("CFP"));
        assert!(is_institutional_author("Associação Americana de Psiquiatria"));
        assert!(!is_institutional_author("Silva, João"));
        assert!(!is_institutional_author("Winnicott, Donald Woods"));
    }

    #[test]
    fn test_is_generic_title() {
        assert!(is_generic_title("sem título"));
        assert!(is_generic_title("Sem Título"));
        assert!(is_generic_title("untitled"));
        assert!(!is_generic_title("O festim dos corvos"));
        assert!(!is_generic_title("Micro Sistemas - 1986-07"));
        assert!(is_generic_title(""));
    }

    #[test]
    fn test_format_authors_for_filename() {
        assert_eq!(format_authors_for_filename(&[]), "Autor Desconhecido");
        assert_eq!(format_authors_for_filename(&["Winnicott, Donald Woods".to_string()]), "Winnicott, Donald Woods");
        assert_eq!(
            format_authors_for_filename(&["Winnicott, Donald Woods".to_string(), "Lacan, Jacques".to_string()]),
            "Winnicott; Lacan"
        );
        assert_eq!(
            format_authors_for_filename(&["Autor Um".to_string(), "Autor Dois".to_string(), "Autor Tres".to_string()]),
            "Autor Um et al."
        );
    }

    #[test]
    fn test_sanitize_path_hint() {
        assert_eq!(sanitize_path_hint("caminho normal.pdf", 100), "caminho normal.pdf");
        assert_eq!(sanitize_path_hint("caminho\ncom quebra.pdf", 100), "caminho com quebra.pdf");
    }

    #[test]
    fn test_truncate_sampled_text() {
        let texto = "texto curto";
        assert_eq!(truncate_sampled_text(texto, ""), "texto curto");
        let longo = "x".repeat(20000);
        let cip = "CIP: exemplo";
        let resultado = truncate_sampled_text(&longo, cip);
        // Parity com Python: sampled_text[:budget] + "\n..." + cip (pode exceder MAX em <=4 chars)
        assert!(resultado.len() <= MAX_SAMPLED_TEXT_CHARS + 4);
        assert!(resultado.ends_with("CIP: exemplo"));
        assert!(resultado.starts_with('x'));
    }
}
