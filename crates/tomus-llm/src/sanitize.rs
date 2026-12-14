//! Redação de segredos em mensagens de erro.
//! Porte de `src/tomus/core/llm.py` (_sanitize_error_message,
//! humanize_error_message).

/// Mascarar uma chave de API para exibição segura (equivalente a `mask_key`).
fn mask_key(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    if value.len() <= 4 {
        return "****".to_string();
    }
    format!("****{}", &value[value.len() - 4..])
}

/// Redigir segredos de uma mensagem de erro.
pub fn _sanitize_error_message(msg: &str) -> String {
    use regex::Regex;

    let mut text = msg.to_string();
    // Chaves Google / Anthropic / GitHub e sk- genérico (8+ chars).
    text = Regex::new(r"AIzaSy[A-Za-z0-9_-]{8,}").unwrap().replace_all(&text, "AIza-***REDACTED***").to_string();
    text = Regex::new(r"sk-ant-[A-Za-z0-9-]{8,}").unwrap().replace_all(&text, "sk-ant-***REDACTED***").to_string();
    text = Regex::new(r"ghp_[A-Za-z0-9]{8,}").unwrap().replace_all(&text, "ghp-***REDACTED***").to_string();
    text = Regex::new(r"gho_[A-Za-z0-9]{8,}").unwrap().replace_all(&text, "gho-***REDACTED***").to_string();
    text = Regex::new(r"sk-[A-Za-z0-9]{8,}").unwrap().replace_all(&text, "sk-***REDACTED***").to_string();
    text = Regex::new(r"nvapi-[A-Za-z0-9._-]{20,}").unwrap().replace_all(&text, "nvapi-***REDACTED***").to_string();
    text = Regex::new(r"gsk-[A-Za-z0-9._-]{20,}").unwrap().replace_all(&text, "gsk-***REDACTED***").to_string();
    text = Regex::new(r"gsh_[A-Za-z0-9._-]{20,}").unwrap().replace_all(&text, "gsh-***REDACTED***").to_string();

    // Tokens genéricos longos (20+ chars) que não foram cobertos acima.
    let re_generico = Regex::new(r"[A-Za-z0-9._-]{20,}").unwrap();
    for m in re_generico.find_iter(msg) {
        let grupo = m.as_str();
        let mascarado = mask_key(grupo);
        if mascarado != grupo {
            text = text.replace(grupo, &mascarado);
        }
    }
    text
}

/// Tornar mensagem de erro legível para humanos, com redação.
pub fn humanize_error_message(msg: &str) -> String {
    let clean = _sanitize_error_message(msg);
    let lower = clean.to_lowercase();

    let mut prov = "";
    if lower.contains("deepseek") {
        prov = "DeepSeek";
    } else if lower.contains("groq") {
        prov = "Groq";
    } else if lower.contains("nvidia") || lower.contains("nvapi") {
        prov = "NVIDIA";
    } else if lower.contains("claude") || lower.contains("anthropic") {
        prov = "Claude";
    } else if lower.contains("gemini") || lower.contains("google") {
        prov = "Gemini";
    }

    let prov_str = if prov.is_empty() {
        String::new()
    } else {
        format!(" no provedor {prov}")
    };

    if lower.contains("401") || lower.contains("unauthorized") || lower.contains("não autorizada") {
        return format!("Chave de API não autorizada ou expirada{prov_str}. Por favor, verifique suas credenciais na tela de Preferências.");
    }
    if lower.contains("429") || lower.contains("resource_exhausted") || lower.contains("quota") || lower.contains("rate limit") {
        return format!("Cota de requisições por minuto ou limite diário excedido{prov_str}.");
    }
    if lower.contains("503") || lower.contains("502") || lower.contains("504") || lower.contains("529") || lower.contains("service unavailable") {
        return format!("Instabilidade temporária nos servidores{prov_str}. Tente novamente mais tarde.");
    }
    if lower.contains("timeout") || lower.contains("timed out") || lower.contains("tempo limite") {
        if prov.is_empty() {
            return "Tempo limite de resposta esgotado ao consultar o provedor.".to_string();
        }
        return format!("Tempo limite de resposta esgotado ao consultar o provedor {prov}.");
    }

    clean
}
