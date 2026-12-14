//! `tomus-llm` — Camada LLM do Tomus v2.0 (Rust).
//!
//! Módulos:
//! - `failure`: classificação estruturada de falhas HTTP (_FailureDecision,
//!   _pacific_midnight_deadline, _retry_after_segundos, _extrair_details_api_error,
//!   _classificar_falha).
//! - `cooldown`: estado compartilhado de cooldown por par (_PoolCooldownState,
//!   _deduplicar_chaves).
//! - `parsing`: parsing de saída estruturada (_strip_markdown_json,
//!   _parse_classification_json, _alphanumeric_count).
//! - `sanitize`: redação de segredos (_sanitize_error_message,
//!   humanize_error_message).
//! - `dispatcher`: FallbackLLMDispatcher com Clock/Sleeper injetáveis.
//! - `gemini`: REST direto Gemini via reqwest.
//! - `openai_compat`: base compartilhada NVIDIA/DeepSeek/Groq (8k TPM).
//! - `claude`: Anthropic Messages API.
//! - `key_validator`: validação sintática + live-check assíncrono.
//! - `enrichers`: OpenAlex (DOI/título/API key) + Google Books (ISBN/título).

pub mod failure;
pub mod cooldown;
pub mod parsing;
pub mod sanitize;
pub mod dispatcher;
pub mod gemini;
pub mod openai_compat;
pub mod claude;
pub mod key_validator;
pub mod enrichers;

// Re-exportar tipos públicos usados pelos provedores e dispatcher.
pub use dispatcher::{ClassifyFn, ClassifyOutcome, DurmidorFalso, RelogioFalso};
pub use gemini::LlmError;

#[cfg(test)]
mod tests;
