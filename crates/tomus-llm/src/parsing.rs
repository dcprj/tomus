//! Parsing de saída estruturada.
//! Porte de `src/tomus/core/llm.py` (_strip_markdown_json,
//! _parse_classification_json, _alphanumeric_count).

/// Remover marcação markdown de blocos JSON.
pub fn _strip_markdown_json(texto: &str) -> String {
    let mut texto = texto.trim().to_string();
    if texto.starts_with("```") {
        texto = texto.split('\n').nth(1).unwrap_or(&texto).to_string();
    }
    if texto.ends_with("```") {
        texto = texto.rsplit('\n').next().unwrap_or(&texto).to_string();
    }
    texto = texto.trim().to_string();
    if texto.starts_with("json") {
        texto.strip_prefix("json").unwrap_or(&texto).trim().to_string()
    } else {
        texto
    }
}

/// Parsar classificação JSON estruturada.
pub fn _parse_classification_json(conteudo: &str) -> serde_json::Result<serde_json::Value> {
    let json_texto = _strip_markdown_json(conteudo);
    serde_json::from_str::<serde_json::Value>(&json_texto)
}

/// Contar caracteres alfanuméricos.
pub fn _alphanumeric_count(texto: &str) -> usize {
    texto.chars().filter(|ch| ch.is_alphanumeric()).count()
}
