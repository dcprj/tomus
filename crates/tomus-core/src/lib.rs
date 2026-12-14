//! `tomus-core` — Núcleo de domínio do Tomus v2.0 (Rust).
//!
//! Módulos puros (sem dependência de rede ou sistema de arquivos, exceto
//! `scanner` que lê arquivos de PDF):
//! - `models`: contratos de dados (DocumentType, ProcessStatus, FileManifestEntry, etc.)
//! - `config`: configuração com precedência init > ENV > ./tomus.toml > ~/.config/tomus/config.toml
//! - `taxonomy`: taxonomia CAPES/CNPq via `include_str!` + reparo 4 níveis
//! - `text_utils`: normalização de acentos TeX/dvips
//! - `periodicals`: periódicos, algarismos romanos, fascículos, datas PT/EN
//! - `prompts`: prompts de sistema, normalização de autores, sanitização de caminhos
//! - `scanner`: varredura de diretório, SHA-256 streaming, assinatura %PDF-

pub mod cache;
pub mod config;
pub mod file_security;
pub mod logging;
pub mod models;
pub mod periodicals;
pub mod prompts;
pub mod scanner;
pub mod session;
pub mod taxonomy;
pub mod text_utils;

#[cfg(test)]
mod tests;
