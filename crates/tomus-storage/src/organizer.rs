//! Materialização, duplicatas/, obsoletos/, revisao_manual/, promocao.
//! Porte de `src/tomus/storage/organizer.py` (classe LibraryOrganizer) para Rust.
//! Parte de I/O deixada para o Milestone 3.

use std::path::PathBuf;

/// Diretórios especiais.
pub const REVISAO_DIR: &str = "revisao_manual";
pub const DUPLICATAS_DIR: &str = "duplicatas";
pub const OBSOLETOS_DIR: &str = "obsoletos";

/// Materializador de diretórios e controle de deduplicação/obsolescência.
pub struct LibraryOrganizer {
    _target_dir: PathBuf,
}

impl LibraryOrganizer {
    pub fn new(_target_dir: PathBuf) -> Self {
        Self {
            _target_dir: PathBuf::new(),
        }
    }
}
