//! Utilitários de normalização de texto.
//!
//! Porte do `src/tomus/core/text_utils.py` para Rust.

/// Mapear um caractere acentuado para sua versão base (sem acento).
pub fn accent_map_char(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'A' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'E' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'I' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'O' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'U' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        'ý' | 'ÿ' | 'Ý' => 'y',
        _ => c,
    }
}

/// Normalizar acentos espacadores e ligaduras de texto LaTeX/dvips/PDF Type1.
pub fn normalize_tex_accents(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }

    let mut text = text.to_string();

    // 1. Ligaduras tipográficas Unicode.
    for (lig, repl) in [
        ('\u{fb00}', "ff"),
        ('\u{fb01}', "fi"),
        ('\u{fb02}', "fl"),
        ('\u{fb03}', "ffi"),
        ('\u{fb04}', "ffl"),
    ] {
        text = text.replace(lig, repl);
    }

    // 2. Cedilha: \u{00b8} seguido (opcionalmente por espaço espurio) de c/C.
    text = replace_char_pair(&text, '\u{00b8}', |c| if c == 'c' { "ç".to_string() } else { "Ç".to_string() });

    // 3. Til: \u{02dc} e '~' entre letras.
    text = replace_char_pair(&text, '\u{02dc}', tilde_map);
    text = replace_char_pair(&text, '~', tilde_map);

    // 4. Agudo (inclui i sem ponto \u{0131} -> í).
    text = replace_char_pair(&text, '\u{00b4}', |c| {
        if c == '\u{0131}' { "í".to_string() } else { acute_map(c) }
    });
    text = replace_char_pair(&text, '\u{02ca}', acute_map);

    // 5. Circunflexo: \u{02c6} e '^' entre letras (não mexe em x^2 nem ~/path).
    text = replace_char_pair(&text, '\u{02c6}', circumflex_map);
    text = replace_circumflex_caret(&text);

    // 6. Trema.
    text = replace_char_pair(&text, '\u{00a8}', diaeresis_map);

    // 7. Crase.
    text = replace_char_pair(&text, '\u{02cb}', grave_map);

    text
}

/// Substituir um caractere de acento espacador seguido de um caractere alvo.
fn replace_char_pair<F>(text: &str, accent: char, mapper: F) -> String
where
    F: Fn(char) -> String,
{
    let mut result = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == accent {
            if let Some(&next) = chars.get(i + 1) {
                if next.is_ascii_alphabetic() {
                    result.push_str(&mapper(next));
                    i += 2;
                    continue;
                }
            }
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

/// Substituir '^' entre duas letras (circunflexo), preservando fórmulas
/// como x^2 e caminhos como ~/path.
fn replace_circumflex_caret(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '^' {
            let prev = chars.get(i.wrapping_sub(1));
            let next = chars.get(i + 1);
            if prev.map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
                && next.map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
            {
                let key = next.unwrap().to_string();
                if let Some(mapped) = CIRCUMFLEX_MAP.iter().find(|(k, _)| *k == key).map(|(_, v)| *v) {
                    result.push_str(mapped);
                    i += 2;
                    continue;
                }
            }
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

/// Alias para compatibilidade com chamadas existentes.
pub fn normalize(text: &str) -> String {
    normalize_tex_accents(text)
}

const ACUTE_MAP: &[(&str, &str)] = &[
    ("a", "á"), ("e", "é"), ("i", "í"), ("o", "ó"), ("u", "ú"), ("y", "ý"),
    ("A", "Á"), ("E", "É"), ("I", "Í"), ("O", "Ó"), ("U", "Ú"), ("Y", "Ý"),
    ("\u{0131}", "í"),
];

const CIRCUMFLEX_MAP: &[(&str, &str)] = &[
    ("a", "â"), ("e", "ê"), ("i", "î"), ("o", "ô"), ("u", "û"),
    ("A", "Â"), ("E", "Ê"), ("I", "Î"), ("O", "Ô"), ("U", "Û"),
];

const TILDE_MAP: &[(&str, &str)] = &[
    ("a", "ã"), ("o", "õ"), ("n", "ñ"),
    ("A", "Ã"), ("O", "Õ"), ("N", "Ñ"),
];

const DIAERESIS_MAP: &[(&str, &str)] = &[
    ("a", "ä"), ("e", "ë"), ("i", "ï"), ("o", "ö"), ("u", "ü"), ("y", "ÿ"),
    ("A", "Ä"), ("E", "Ë"), ("I", "Ï"), ("O", "Ö"), ("U", "Ü"), ("Y", "Ÿ"),
];

const GRAVE_MAP: &[(&str, &str)] = &[
    ("a", "à"), ("e", "è"), ("i", "ì"), ("o", "ò"), ("u", "ù"),
    ("A", "À"), ("E", "È"), ("I", "Ì"), ("O", "Ò"), ("U", "Ù"),
];

fn acute_map(c: char) -> String {
    ACUTE_MAP.iter().find(|(k, _)| k.to_string() == c.to_string()).map(|(_, v)| v.to_string()).unwrap_or_else(|| c.to_string())
}

fn circumflex_map(c: char) -> String {
    CIRCUMFLEX_MAP.iter().find(|(k, _)| k.to_string() == c.to_string()).map(|(_, v)| v.to_string()).unwrap_or_else(|| c.to_string())
}

fn tilde_map(c: char) -> String {
    TILDE_MAP.iter().find(|(k, _)| k.to_string() == c.to_string()).map(|(_, v)| v.to_string()).unwrap_or_else(|| c.to_string())
}

fn diaeresis_map(c: char) -> String {
    DIAERESIS_MAP.iter().find(|(k, _)| k.to_string() == c.to_string()).map(|(_, v)| v.to_string()).unwrap_or_else(|| c.to_string())
}

fn grave_map(c: char) -> String {
    GRAVE_MAP.iter().find(|(k, _)| k.to_string() == c.to_string()).map(|(_, v)| v.to_string()).unwrap_or_else(|| c.to_string())
}

pub fn fold_author_text(value: &str) -> String {
    let text: String = value.chars().flat_map(|c| c.to_lowercase()).collect();
    let decomposed: String = text.chars().map(accent_map_char).collect();
    let cleaned: String = decomposed
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' { c } else { ' ' })
        .collect();
    cleaned.split_whitespace().collect::<Vec<&str>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_tex_accents_vazio() {
        assert_eq!(normalize_tex_accents(""), "");
    }

    #[test]
    fn test_normalize_tex_accents_ligaduras() {
        assert_eq!(normalize_tex_accents("\u{fb00}"), "ff");
        assert_eq!(normalize_tex_accents("\u{fb01}"), "fi");
        assert_eq!(normalize_tex_accents("\u{fb02}"), "fl");
        assert_eq!(normalize_tex_accents("\u{fb03}"), "ffi");
        assert_eq!(normalize_tex_accents("\u{fb04}"), "ffl");
    }

    #[test]
    fn test_normalize_tex_accents_cedilha() {
        assert_eq!(normalize_tex_accents("\u{00b8}c"), "ç");
        assert_eq!(normalize_tex_accents("\u{00b8} C"), "Ç");
    }

    #[test]
    fn test_normalize_tex_accents_til() {
        assert_eq!(normalize_tex_accents("\u{02dca}"), "ã");
        assert_eq!(normalize_tex_accents("~o"), "õ");
        assert_eq!(normalize_tex_accents("~n"), "ñ");
    }

    #[test]
    fn test_normalize_tex_accents_agudo() {
        assert_eq!(normalize_tex_accents("\u{00b4}a"), "á");
        assert_eq!(normalize_tex_accents("\u{02ca}e"), "é");
        assert_eq!(normalize_tex_accents("\u{0131}"), "í");
    }

    #[test]
    fn test_normalize_tex_accents_circunflexo() {
        assert_eq!(normalize_tex_accents("\u{02c6}o"), "ô");
        assert_eq!(normalize_tex_accents("a^e"), "âe");
        assert_eq!(normalize_tex_accents("x^2"), "x^2");
        assert_eq!(normalize_tex_accents("~/path"), "~/path");
    }

    #[test]
    fn test_normalize_tex_accents_trema() {
        assert_eq!(normalize_tex_accents("\u{00a8}u"), "ü");
    }

    #[test]
    fn test_normalize_tex_accents_crase() {
        assert_eq!(normalize_tex_accents("\u{02cb}a"), "à");
    }

    #[test]
    fn test_normalize_tex_accents_texto_sem_acento() {
        assert_eq!(normalize_tex_accents("texto sem acento"), "texto sem acento");
    }
}
