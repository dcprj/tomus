//! Validação sintática de chaves de API.
//! Porte de `src/tomus/core/key_validator.py` para Rust.

use std::collections::HashMap;
use once_cell::sync::Lazy as OnceLazy;
use regex::Regex;

/// Regras estritas de validação sintática por campo.
pub static KEY_VALIDATION_RULES: OnceLazy<HashMap<&'static str, Rule>> = OnceLazy::new(|| {
    let mut m: HashMap<&'static str, Rule> = HashMap::new();
    m.insert(
        "gemini_api_key",
        Rule {
            min_len: 8,
            prefix: Prefix::Multi(&["AIzaSy", "AQ."]),
            prefix_optional: false,
            email: false,
            label: "Google Gemini (começa com 'AIzaSy' ou 'AQ.')",
        },
    );
    m.insert(
        "groq_api_key",
        Rule {
            min_len: 8,
            prefix: Prefix::Single("gsk_"),
            prefix_optional: false,
            email: false,
            label: "Groq Cloud (deve começar com 'gsk_')",
        },
    );
    m.insert(
        "nvidia_api_key",
        Rule {
            min_len: 8,
            prefix: Prefix::Single("nvapi-"),
            prefix_optional: false,
            email: false,
            label: "NVIDIA NIM (deve começar com 'nvapi-')",
        },
    );
    m.insert(
        "deepseek_api_key",
        Rule {
            min_len: 8,
            prefix: Prefix::Single("sk-"),
            prefix_optional: false,
            email: false,
            label: "DeepSeek (deve começar com 'sk-')",
        },
    );
    m.insert(
        "claude_api_key",
        Rule {
            min_len: 8,
            prefix: Prefix::Single("sk-ant-"),
            prefix_optional: false,
            email: false,
            label: "Anthropic Claude (deve começar com 'sk-ant-')",
        },
    );
    m.insert(
        "google_books_api_key",
        Rule {
            min_len: 8,
            prefix: Prefix::Multi(&["AIzaSy", "AQ."]),
            prefix_optional: false,
            email: false,
            label: "Google Books (começa com 'AIzaSy' ou 'AQ.')",
        },
    );
    m.insert(
        "openalex_polite_email",
        Rule {
            min_len: 5,
            prefix: Prefix::Single(""),
            prefix_optional: true,
            email: true,
            label: "OpenAlex (e-mail institucional)",
        },
    );
    m.insert(
        "openalex_api_key",
        Rule {
            min_len: 8,
            prefix: Prefix::Single(""),
            prefix_optional: true,
            email: false,
            label: "OpenAlex (chave de API)",
        },
    );
    m
});

/// Regra de validação para um campo.
#[derive(Debug, Clone)]
pub struct Rule {
    pub min_len: usize,
    pub prefix: Prefix<'static>,
    pub prefix_optional: bool,
    pub email: bool,
    pub label: &'static str,
}

/// Prefixo permitido.
#[derive(Debug, Clone)]
pub enum Prefix<'a> {
    Single(&'a str),
    Multi(&'static [&'static str]),
}

// Regex de e-mail (equivalente ao Python).
static _EMAIL_REGEX: OnceLazy<Regex> = OnceLazy::new(|| {
    Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").unwrap()
});

/// Normalizar o nome do provedor/campo para a chave de regras.
pub fn _normalize_field_name(field_or_provider: &str) -> String {
    if field_or_provider.is_empty() {
        return String::new();
    }
    let f = field_or_provider.trim().to_lowercase();

    if f.contains("gemini") || f.contains("google_genai") {
        return "gemini_api_key".to_string();
    }
    if f.contains("groq") {
        return "groq_api_key".to_string();
    }
    if f.contains("claude") || f.contains("anthropic") {
        return "claude_api_key".to_string();
    }
    if f.contains("deepseek") {
        return "deepseek_api_key".to_string();
    }
    if f.contains("nvidia") || f.contains("nim") {
        return "nvidia_api_key".to_string();
    }
    if f.contains("books") {
        return "google_books_api_key".to_string();
    }
    if f.contains("openalex_api_key") {
        return "openalex_api_key".to_string();
    }
    if f.contains("openalex") {
        return "openalex_polite_email".to_string();
    }

    if !f.ends_with("_key") && !f.ends_with("_email") {
        return format!("{f}_api_key");
    }
    f
}

/// Validar sintaticamente uma única chave de API.
/// Retorna (valido: bool, mensagem_erro: String).
pub fn validate_key_syntax(field_or_provider: &str, key_token: &str) -> (bool, String) {
    let key_token = key_token.trim();
    if key_token.is_empty() {
        return (true, String::new());
    }

    let field_name = _normalize_field_name(field_or_provider);
    let rule = match KEY_VALIDATION_RULES.get(field_name.as_str()) {
        Some(r) => r.clone(),
        None => return (true, String::new()),
    };

    if rule.email {
        if !_EMAIL_REGEX.is_match(key_token) {
            return (false, "E-mail inválido".to_string());
        }
        return (true, String::new());
    }

    match rule.prefix {
        Prefix::Multi(prefixes) => {
            if !rule.prefix_optional
                && !prefixes.iter().any(|p| key_token.starts_with(p))
            {
                let esperado: String = prefixes.iter().map(|p| format!("'{p}'")).collect::<Vec<_>>().join(" ou ");
                return (
                    false,
                    format!("Formato inválido: deve começar com {esperado}"),
                );
            }
        }
        Prefix::Single(prefixo) => {
            if !rule.prefix_optional && !prefixo.is_empty() && !key_token.starts_with(prefixo) {
                return (
                    false,
                    format!("Formato inválido: deve começar com '{prefixo}'"),
                );
            }
        }
    }

    if rule.min_len > 0 && key_token.len() < rule.min_len {
        return (false, format!("Mínimo de {} caracteres", rule.min_len));
    }

    (true, String::new())
}

/// Validar sintaticamente uma chave ou conjunto de chaves separadas por vírgula.
/// Retorna (valido: bool, mensagem_erro: String).
pub fn validate_key_format(field_or_provider: &str, valor: &str) -> (bool, String) {
    let valor = valor.trim();
    if valor.is_empty() {
        return (true, String::new());
    }

    let tokens: Vec<&str> = valor
        .split(',')
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.is_empty() {
        return (true, String::new());
    }

    for (idx, token) in tokens.iter().enumerate() {
        let (ok, err) = validate_key_syntax(field_or_provider, token);
        if !ok {
            let prefix_info = if tokens.len() > 1 {
                format!("Chave {}: ", idx + 1)
            } else {
                String::new()
            };
            return (false, format!("{prefix_info}{err}"));
        }
    }

    (true, String::new())
}
