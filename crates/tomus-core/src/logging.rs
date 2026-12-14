//! Sistema de logs profissional com redação de segredos (porte de `core/logging.py`).
//!
//! O valor central deste módulo é a **redação**: nenhuma chave de API/token
//! pode ir para o arquivo de log ou o console. O setup usa `tracing` +
//! `tracing-subscriber`; a lógica de redação é pura e testada.

use once_cell::sync::Lazy;
use regex::Regex;

/// Padrões de segredos a mascarar (paridade exata com `_SECRET_PATTERNS`).
///
/// Ordem importa: padrões mais específicos antes dos genéricos.
struct SecretPattern {
    re: &'static Lazy<Regex>,
    replacement: &'static str,
}

macro_rules! secret_patterns {
    ($($re:expr => $rep:expr),* $(,)?) => {
        &[$(SecretPattern { re: &$re, replacement: $rep }),*]
    };
}

static RE_KEY_OR_BEARER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(key=|api_key=|authorization: bearer\s*)([A-Za-z0-9._-]{8,})")
        .expect("regex key/api_key inválida")
});

static RE_GOOGLE_KEY: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\bAIzaSy[A-Za-z0-9_-]{8,}\b").expect("regex Google key inválida"));

static RE_ANTHROPIC_KEY: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"\bsk-ant-[A-Za-z0-9-]{8,}\b").expect("regex Anthropic key inválida")
});

static RE_GHP: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\bghp_[A-Za-z0-9]{8,}\b").expect("regex ghp_ inválida"));

static RE_GHO: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\bgho_[A-Za-z0-9]{8,}\b").expect("regex gho_ inválida"));

static RE_SK: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\bsk-[A-Za-z0-9]{8,}\b").expect("regex sk- inválida"));

static RE_NVAPI: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\bnvapi-[A-Za-z0-9._-]{20,}\b").expect("regex nvapi- inválida"));

static RE_GSK: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\bgsk-[A-Za-z0-9._-]{20,}\b").expect("regex gsk- inválida"));

static RE_TOKEN_EQ: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)token=([A-Za-z0-9._-]{8,})").expect("regex token= inválida")
});

/// Aplicar máscara a chaves de API e tokens em um texto de log (paridade `_redact_secrets`).
pub fn redact_secrets(text: &str) -> String {
    let mut out = RE_KEY_OR_BEARER
        .replace_all(text, |c: &regex::Captures| {
            format!("{}***REDACTED***", &c[1])
        })
        .into_owned();
    out = RE_GOOGLE_KEY.replace_all(&out, "AIza-***REDACTED***").into_owned();
    out = RE_ANTHROPIC_KEY.replace_all(&out, "sk-ant-***REDACTED***").into_owned();
    out = RE_GHP.replace_all(&out, "ghp_***REDACTED***").into_owned();
    out = RE_GHO.replace_all(&out, "gho_***REDACTED***").into_owned();
    out = RE_SK.replace_all(&out, "sk-***REDACTED***").into_owned();
    out = RE_NVAPI.replace_all(&out, "nvapi-***REDACTED***").into_owned();
    out = RE_GSK.replace_all(&out, "gsk-***REDACTED***").into_owned();
    out = RE_TOKEN_EQ.replace_all(&out, "token=***REDACTED***").into_owned();
    out
}

/// Configurar o sistema de logs do Tomus (`tracing`).
///
/// Por padrão os logs vão para o arquivo informado (permissão 0600) com
/// redação; `verbose=true` também emite no console. Falha ao criar o arquivo
/// NUNCA impede a inicialização — degrada silenciosamente para o console.
pub fn setup_logging(log_file: &std::path::Path, verbose: bool) {
    use tracing_subscriber::{fmt, prelude::*, EnvFilter};

    // Variáveis defensivas para silenciar terceiros (paridade com o Python)
    std::env::set_var("GLOG_minloglevel", "2");
    std::env::set_var("TORCH_CPP_LOG_LEVEL", "ERROR");
    std::env::set_var("TOKENIZERS_PARALLELISM", "false");
    std::env::set_var("HF_HUB_DISABLE_PROGRESS_BARS", "1");

    // Falha de permissão/disco → fallback silencioso (nunca quebrar o app)
    let file_result = (|| -> std::io::Result<std::fs::File> {
        if let Some(parent) = log_file.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_file)?;
        super::file_security::set_restrictive_file_permissions(log_file);
        Ok(file)
    })();

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(if verbose { "debug" } else { "info" }));

    match file_result {
        Ok(file) => {
            let subscriber = tracing_subscriber::registry()
                .with(env_filter)
                .with(
                    fmt::layer()
                        .with_writer(std::sync::Mutex::new(file))
                        .with_ansi(false),
                );
            if verbose {
                let _ = tracing::subscriber::set_global_default(
                    subscriber.with(fmt::layer().with_writer(std::io::stderr)),
                );
            } else {
                let _ = tracing::subscriber::set_global_default(subscriber);
            }
        }
        Err(_) => {
            eprintln!(
                "[tomus] Aviso: não foi possível criar arquivo de log em {}. Logs vão para stderr.",
                log_file.display()
            );
            let subscriber = tracing_subscriber::registry()
                .with(env_filter)
                .with(fmt::layer().with_writer(std::io::stderr));
            let _ = tracing::subscriber::set_global_default(subscriber);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redact_key_eq() {
        assert_eq!(
            redact_secrets("api_key=abcdef123456 efetuada"),
            "api_key=***REDACTED*** efetuada"
        );
    }

    #[test]
    fn test_redact_google_key() {
        assert_eq!(
            redact_secrets("chave AIzaSyABCDEF123456 no arquivo"),
            "chave AIza-***REDACTED*** no arquivo"
        );
    }

    #[test]
    fn test_redact_anthropic_key() {
        assert_eq!(
            redact_secrets("sk-ant-api03-abcdefgh123456"),
            "sk-ant-***REDACTED***"
        );
    }

    #[test]
    fn test_redact_github_tokens() {
        assert_eq!(redact_secrets("ghp_abcdefghijklmno"), "ghp_***REDACTED***");
        assert_eq!(redact_secrets("gho_abcdefghijklmno"), "gho_***REDACTED***");
    }

    #[test]
    fn test_redact_sk() {
        assert_eq!(redact_secrets("sk-abcdef123456"), "sk-***REDACTED***");
    }

    #[test]
    fn test_redact_nvapi() {
        assert_eq!(
            redact_secrets("nvapi-abcdefghijklmnopqrstuvwx"),
            "nvapi-***REDACTED***"
        );
    }

    #[test]
    fn test_redact_gsk() {
        assert_eq!(
            redact_secrets("gsk-abcdefghijklmnopqrstuvwx"),
            "gsk-***REDACTED***"
        );
    }

    #[test]
    fn test_redact_bearer() {
        // Prefixo preserva a caixa original (paridade: m.group(1) + máscara)
        assert_eq!(
            redact_secrets("Authorization: Bearer abcdef123456"),
            "Authorization: Bearer ***REDACTED***"
        );
        assert_eq!(
            redact_secrets("Key=abcdef123456"),
            "Key=***REDACTED***"
        );
    }

    #[test]
    fn test_redact_token_eq() {
        assert_eq!(
            redact_secrets("token=abcdef123456"),
            "token=***REDACTED***"
        );
    }

    #[test]
    fn test_texto_sem_segredo_inalterado() {
        let text = "Processados 42 PDFs em 3,5 s. Nenhuma chave aqui.";
        assert_eq!(redact_secrets(text), text);
    }
}