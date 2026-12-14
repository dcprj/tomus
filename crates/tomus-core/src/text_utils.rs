//! Utilitários de normalização de texto.
//!
//! Porte de `src/tomus/core/text_utils.py` para Rust.
//!
//! `normalize_tex_accents` converte marcações de acento típicas de PDFs
//! gerados por dvips/LaTeX Type1 (acentos espacadores precedentes e ligaduras
//! tipográficas Unicode) em caracteres Unicode compostos, preservando caminhos
//! de arquivo (ex.: `~/path`) e fórmulas (ex.: `x^2`).

/// Mapear um caractere acentuado para sua versão base (sem acento).
pub fn accent_map_char(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => 'y',
        _ => c,
    }
}

// Mapas de composição (espaçador + letra → composto), espelhando o Python.
const ACUTE_MAP: &[(char, &str)] = &[
    ('a', "á"), ('e', "é"), ('i', "í"), ('o', "ó"), ('u', "ú"), ('y', "ý"),
    ('A', "Á"), ('E', "É"), ('I', "Í"), ('O', "Ó"), ('U', "Ú"), ('Y', "Ý"),
];

const CIRCUMFLEX_MAP: &[(char, &str)] = &[
    ('a', "â"), ('e', "ê"), ('i', "î"), ('o', "ô"), ('u', "û"),
    ('A', "Â"), ('E', "Ê"), ('I', "Î"), ('O', "Ô"), ('U', "Û"),
];

const TILDE_MAP: &[(char, &str)] = &[
    ('a', "ã"), ('o', "õ"), ('n', "ñ"),
    ('A', "Ã"), ('O', "Õ"), ('N', "Ñ"),
];

const DIAERESIS_MAP: &[(char, &str)] = &[
    ('a', "ä"), ('e', "ë"), ('i', "ï"), ('o', "ö"), ('u', "ü"), ('y', "ÿ"),
    ('A', "Ä"), ('E', "Ë"), ('I', "Ï"), ('O', "Ö"), ('U', "Ü"), ('Y', "Ÿ"),
];

const GRAVE_MAP: &[(char, &str)] = &[
    ('a', "à"), ('e', "è"), ('i', "ì"), ('o', "ò"), ('u', "ù"),
    ('A', "À"), ('E', "È"), ('I', "Ì"), ('O', "Ò"), ('U', "Ù"),
];

fn map_lookup(map: &'static [(char, &str)], c: char) -> Option<&'static str> {
    map.iter().find(|(k, _)| *k == c).map(|(_, v)| *v)
}

/// Normalizar acentos espacadores e ligaduras de texto LaTeX/dvips/PDF Type1.
///
/// - Expande ligaduras tipográficas Unicode (`ﬀ`..`ﬄ`).
/// - Compõe acentos espacadores precedentes (cedilha, til, agudo, circunflexo,
///   trema, crase) em caracteres Unicode compostos, preservando `~/path` e
///   fórmulas como `x^2`.
pub fn normalize_tex_accents(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }

    let mut out = String::with_capacity(text.len());

    // 1. Ligaduras tipográficas Unicode.
    let expanded: String = text
        .chars()
        .map(|c| match c {
            '\u{fb00}' => "ff".to_string(),
            '\u{fb01}' => "fi".to_string(),
            '\u{fb02}' => "fl".to_string(),
            '\u{fb03}' => "ffi".to_string(),
            '\u{fb04}' => "ffl".to_string(),
            _ => c.to_string(),
        })
        .collect();

    let chars: Vec<char> = expanded.chars().collect();
    let mut i = 0;
    let n = chars.len();

    while i < n {
        let c = chars[i];

        match c {
            // 2. Cedilha: `¸` seguido (opcionalmente por espaço) de c/C.
            '\u{00b8}' => {
                if let Some(letter) = next_letter(&chars, i) {
                    let ch = chars[letter];
                    if ch == 'c' || ch == 'C' {
                        out.push(if ch == 'c' { 'ç' } else { 'Ç' });
                        i = letter + 1;
                        continue;
                    }
                }
            }
            // 3a. Til pequeno: `˜` seguido (opcionalmente por espaço) de a/A/o/O/n/N.
            '\u{02dc}' => {
                if let Some(letter) = next_letter(&chars, i) {
                    let ch = chars[letter];
                    if let Some(mapped) = map_lookup(TILDE_MAP, ch) {
                        out.push_str(mapped);
                        i = letter + 1;
                        continue;
                    }
                }
            }
            // 3b. Til ASCII `~` ENTRE letras: (?<=[A-Za-z])~([aAoOnN])
            '~' => {
                let prev_letter = i > 0 && chars[i - 1].is_ascii_alphabetic();
                if prev_letter {
                    if let Some(ch) = chars.get(i + 1).copied() {
                        if let Some(mapped) = map_lookup(TILDE_MAP, ch) {
                            out.push_str(mapped);
                            i += 2;
                            continue;
                        }
                    }
                }
            }
            // 4. Agudo: `´` ou `ˊ` seguido de vogal (y incluída) ou `ı`.
            '\u{00b4}' | '\u{02ca}' => {
                if let Some(letter) = next_letter(&chars, i) {
                    let ch = chars[letter];
                    if ch == '\u{0131}' {
                        out.push('í');
                        i = letter + 1;
                        continue;
                    }
                    if let Some(mapped) = map_lookup(ACUTE_MAP, ch) {
                        out.push_str(mapped);
                        i = letter + 1;
                        continue;
                    }
                }
            }
            // 5a. Circunflexo pequeno: `ˆ` seguido de vogal.
            '\u{02c6}' => {
                if let Some(letter) = next_letter(&chars, i) {
                    let ch = chars[letter];
                    if let Some(mapped) = map_lookup(CIRCUMFLEX_MAP, ch) {
                        out.push_str(mapped);
                        i = letter + 1;
                        continue;
                    }
                }
            }
            // 5b. Circunflexo ASCII `^` ENTRE letras: (?<=[A-Za-z])\^([aAeEiIoOuU])(?=[A-Za-z])
            '^' => {
                let prev_letter = i > 0 && chars[i - 1].is_ascii_alphabetic();
                let next = chars.get(i + 1).copied();
                let after_next_letter = next
                    .and_then(|_c| chars.get(i + 2).copied())
                    .map(|c| c.is_ascii_alphabetic())
                    .unwrap_or(false);
                if prev_letter {
                    if let (Some(ch), true) = (next, after_next_letter) {
                        if let Some(mapped) = map_lookup(CIRCUMFLEX_MAP, ch) {
                            out.push_str(mapped);
                            i += 2;
                            continue;
                        }
                    }
                }
            }
            // 6. Trema: `¨` seguido de vogal (y incluída).
            '\u{00a8}' => {
                if let Some(letter) = next_letter(&chars, i) {
                    let ch = chars[letter];
                    if let Some(mapped) = map_lookup(DIAERESIS_MAP, ch) {
                        out.push_str(mapped);
                        i = letter + 1;
                        continue;
                    }
                }
            }
            // 7. Crase: `` ` `` seguido de vogal.
            '\u{02cb}' => {
                if let Some(letter) = next_letter(&chars, i) {
                    let ch = chars[letter];
                    if let Some(mapped) = map_lookup(GRAVE_MAP, ch) {
                        out.push_str(mapped);
                        i = letter + 1;
                        continue;
                    }
                }
            }
            _ => {}
        }

        out.push(c);
        i += 1;
    }

    out
}

/// Índice da próxima letra após o acento, pulando espaços em branco espúrios.
/// Equivale ao `\s*` das regex do Python (após o marcador de acento).
fn next_letter(chars: &[char], accent_idx: usize) -> Option<usize> {
    let mut j = accent_idx + 1;
    while j < chars.len() && chars[j].is_whitespace() {
        j += 1;
    }
    if j < chars.len() {
        Some(j)
    } else {
        None
    }
}

/// Alias para compatibilidade com chamadas existentes.
pub fn normalize(text: &str) -> String {
    normalize_tex_accents(text)
}

/// Normalizar texto para comparação (minúsculas, sem acento, pontuação → espaço).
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
    fn test_pass_through_acentuado() {
        // Texto já composto passa inalterado (paridade com Python).
        assert_eq!(normalize_tex_accents("café"), "café");
        assert_eq!(normalize_tex_accents("ação"), "ação");
        assert_eq!(normalize_tex_accents("coração"), "coração");
        assert_eq!(normalize_tex_accents("você"), "você");
        assert_eq!(normalize_tex_accents("pão"), "pão");
        assert_eq!(normalize_tex_accents("mãe"), "mãe");
        assert_eq!(normalize_tex_accents("avô"), "avô");
        assert_eq!(normalize_tex_accents("aperfeiçoar"), "aperfeiçoar");
        assert_eq!(normalize_tex_accents("Österreich"), "Österreich");
    }

    #[test]
    fn test_ligaduras() {
        assert_eq!(normalize_tex_accents("\u{fb00}"), "ff");
        assert_eq!(normalize_tex_accents("\u{fb01}"), "fi");
        assert_eq!(normalize_tex_accents("\u{fb02}"), "fl");
        assert_eq!(normalize_tex_accents("\u{fb03}"), "ffi");
        assert_eq!(normalize_tex_accents("\u{fb04}"), "ffl");
        assert_eq!(normalize_tex_accents("\u{fb02}oresta"), "floresta");
        assert_eq!(normalize_tex_accents("\u{fb01}le"), "file");
    }

    #[test]
    fn test_cedilha() {
        assert_eq!(normalize_tex_accents("\u{00b8}c"), "ç");
        assert_eq!(normalize_tex_accents("\u{00b8} C"), "Ç");
    }

    #[test]
    fn test_til() {
        assert_eq!(normalize_tex_accents("\u{02dc}a"), "ã");
        assert_eq!(normalize_tex_accents("c~o"), "cõ");
        assert_eq!(normalize_tex_accents("a~n"), "añ");
        // Preserva caminhos: ~ no início não é entre letras
        assert_eq!(normalize_tex_accents("~/path"), "~/path");
    }

    #[test]
    fn test_agudo() {
        assert_eq!(normalize_tex_accents("\u{00b4}a"), "á");
        assert_eq!(normalize_tex_accents("\u{02ca}e"), "é");
        assert_eq!(normalize_tex_accents("\u{00b4}\u{0131}"), "í");
        // `ı` sozinho NÃO é composto (paridade Python: RE exige acento antes)
        assert_eq!(normalize_tex_accents("\u{0131}"), "\u{0131}");
    }

    #[test]
    fn test_circunflexo() {
        assert_eq!(normalize_tex_accents("\u{02c6}o"), "ô");
        assert_eq!(normalize_tex_accents("a^e"), "a^e"); // lookahead exige letra apos vogal
        assert_eq!(normalize_tex_accents("a^eb"), "aêb");
        // Preserva fórmulas e caminhos
        assert_eq!(normalize_tex_accents("x^2"), "x^2");
        assert_eq!(normalize_tex_accents("~/path"), "~/path");
    }

    #[test]
    fn test_trema() {
        assert_eq!(normalize_tex_accents("\u{00a8}u"), "ü");
    }

    #[test]
    fn test_crase() {
        assert_eq!(normalize_tex_accents("\u{02cb}a"), "à");
    }

    #[test]
    fn test_vazio() {
        assert_eq!(normalize_tex_accents(""), "");
    }
}