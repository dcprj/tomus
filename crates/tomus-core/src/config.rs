//! Configuração do Tomus v2.0 com precedência:
//!   1. init_settings (flags passadas diretamente ao construtor)
//!   2. ENV (variáveis de ambiente)
//!   3. ./tomus.toml (local)
//!   4. ~/.config/tomus/config.toml (global)
//!
//! Porte do `src/tomus/core/config.py` para Rust.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Caminho global do arquivo de configuração do usuário.
pub const GLOBAL_CONFIG_PATH: &str = "~/.config/tomus/config.toml";
/// Nome do arquivo de configuração local no diretório corrente.
pub const LOCAL_CONFIG_FILENAME: &str = "tomus.toml";
/// Permissão restrita para o arquivo de configuração gerado (apenas o dono lê/escreve).
pub const CONFIG_FILE_MODE: u32 = 0o600;

/// Seção [general] do config.toml.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub recursive: bool,
    pub file_operation: String,
    pub confidence_min: f64,
    pub workers: u32,
    pub use_cache: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            recursive: true,
            file_operation: "copy".to_string(),
            confidence_min: 0.70,
            workers: 1,
            use_cache: true,
        }
    }
}

/// Seção [llm] do config.toml.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub provider: String,
    pub fallback_chain: Vec<String>,
    pub model: String,
    pub providers: toml::Value,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: "gemini".to_string(),
            fallback_chain: vec!["nvidia".to_string(), "claude".to_string(), "deepseek".to_string(), "groq".to_string()],
            model: "gemini-3.5-flash".to_string(),
            providers: toml::Value::Table(Default::default()),
        }
    }
}

/// Seção [api_keys] do config.toml.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeysConfig {
    pub gemini_api_key: String,
    pub google_books_api_key: String,
    pub openalex_polite_email: String,
    pub openalex_api_key: String,
    pub nvidia_api_key: String,
    pub deepseek_api_key: String,
    pub claude_api_key: String,
    pub groq_api_key: String,
}

impl Default for ApiKeysConfig {
    fn default() -> Self {
        Self {
            gemini_api_key: String::new(),
            google_books_api_key: String::new(),
            openalex_polite_email: String::new(),
            openalex_api_key: String::new(),
            nvidia_api_key: String::new(),
            deepseek_api_key: String::new(),
            claude_api_key: String::new(),
            groq_api_key: String::new(),
        }
    }
}

/// Configuração principal do Tomus.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub general: GeneralConfig,
    pub llm: LlmConfig,
    pub api_keys: ApiKeysConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            llm: LlmConfig::default(),
            api_keys: ApiKeysConfig::default(),
        }
    }
}

impl AppConfig {
    /// Criar config com valores padrão (sem ler arquivos de disco).
    pub fn new() -> Self {
        Self::default()
    }

    /// Carregar configuração aplicando precedência:
    /// init > ENV > ./tomus.toml > ~/.config/tomus/config.toml.
    /// (Implementação simplificada para o spike; a leitura real de TOML
    ///  pode ser adicionada quando houver arquivos reais.)
    pub fn load() -> Self {
        // Em produção, aqui leríamos os arquivos TOML aplicando precedência.
        // Por enquanto, retornamos os defaults (equivalente a init_settings vazios).
        Self::default()
    }

    /// Resolver a chave do Gemini a partir do ambiente na ordem canônica:
    /// TOMUS_GEMINI_API_KEY > BIBLIOTEC_GEMINI_API_KEY > GEMINI_API_KEY.
    pub fn resolve_gemini_api_key() -> String {
        for env_var in &[
            "TOMUS_GEMINI_API_KEY",
            "BIBLIOTEC_GEMINI_API_KEY",
            "GEMINI_API_KEY",
        ] {
            if let Ok(val) = std::env::var(env_var) {
                if !val.is_empty() {
                    return val;
                }
            }
        }
        String::new()
    }

    /// Mascarar uma chave de API para exibição segura.
    pub fn mask_key(value: &str) -> String {
        if value.is_empty() {
            return String::new();
        }
        if value.len() <= 4 {
            return "****".to_string();
        }
        format!("****{}", &value[value.len() - 4..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.general.recursive, true);
        assert_eq!(cfg.general.file_operation, "copy");
        assert_eq!(cfg.general.confidence_min, 0.70);
        assert_eq!(cfg.general.workers, 1);
        assert_eq!(cfg.general.use_cache, true);
        assert_eq!(cfg.llm.provider, "gemini");
        assert_eq!(cfg.llm.model, "gemini-3.5-flash");
    }

    #[test]
    fn test_resolve_gemini_api_key_env() {
        std::env::set_var("TOMUS_GEMINI_API_KEY", "chave-teste-12345");
        assert_eq!(AppConfig::resolve_gemini_api_key(), "chave-teste-12345");
        std::env::remove_var("TOMUS_GEMINI_API_KEY");
    }

    #[test]
    fn test_mask_key() {
        assert_eq!(AppConfig::mask_key(""), "");
        assert_eq!(AppConfig::mask_key("abc"), "****");
        assert_eq!(AppConfig::mask_key("abcdefgh1234"), "****1234");
    }
}
