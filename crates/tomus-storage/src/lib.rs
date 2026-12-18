//! `tomus-storage` — Camada de armazenamento e organização do Tomus v2.0 (Rust).
//!
//! Módulos:
//! - `namer`: sanitização cross-OS, truncamento em fronteira de palavra,
//!   `format_academic_filename`, `format_periodical_filename`.
//! - `companion`: front matter YAML, trilha de auditoria, referência ABNT NBR 6023.
//! - `index`: `LibraryIndex` com dedup L1 (SHA-256), L2 (DOI/ISBN/ISSN),
//!   L3 (impressão digital) e guardas G1–G4.
//! - `organizer`: materialização, duplicatas/, obsoletos/, revisao_manual/,
//!   promocao.
//! - `audit`: auditoria read-only (stub mínimo).
//!
//! #[allow(clippy::all)] — clippy será limpo antes do commit final do M3.

#![allow(clippy::all)]

pub mod namer;
pub mod companion;
pub mod index;
pub mod organizer;
pub mod audit;
