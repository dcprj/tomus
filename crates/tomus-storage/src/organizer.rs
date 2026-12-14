//! Materialização, duplicatas/, obsoletos/, revisao_manual/, promocao.
//! Porte de `src/tomus/storage/organizer.py` (classe LibraryOrganizer) para Rust.
//! M3: I/O real (move/copy + dry-run) implementado aqui.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use tomus_core::models::{FileManifestEntry, ProcessStatus};

use crate::index::LibraryIndex;
use crate::namer::{MAX_BYTES, WIN_SAFE_FULL_PATH_CHARS};

/// Diretórios especiais.
pub const REVISAO_DIR: &str = "revisao_manual";
pub const DUPLICATAS_DIR: &str = "duplicatas";
pub const OBSOLETOS_DIR: &str = "obsoletos";

/// Nome do arquivo de manifesto e relatório.
pub const MANIFEST_FILENAME: &str = "manifest.json";
pub const RELATORIO_FILENAME: &str = "relatorio_revisao.md";

/// Sufixo de colisão.
pub const COLLISION_SUFFIX: &str = " (2)";

/// Materializador de diretórios e controle de deduplicação/obsolescência.
pub struct LibraryOrganizer {
    pub target_dir: PathBuf,
    pub file_operation: FileOperation,
    pub dry_run: bool,
    pub entries: Vec<FileManifestEntry>,
    pub _organized_count: i64,
    pub _manual_review_count: i64,
    pub _duplicate_skipped_count: i64,
    pub _obsolete_count: i64,
    pub _ignored_non_pdf_count: i64,
    pub _error_count: i64,
    pub _planned_destinations: HashMap<PathBuf, String>,
    pub index: LibraryIndex,
}

/// Operação de sistema de arquivos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOperation {
    Copy,
    Move,
}

impl Default for FileOperation {
    fn default() -> Self {
        FileOperation::Copy
    }
}

impl LibraryOrganizer {
    pub fn new(target_dir: PathBuf) -> Self {
        Self {
            target_dir,
            file_operation: FileOperation::Copy,
            dry_run: false,
            entries: Vec::new(),
            _organized_count: 0,
            _manual_review_count: 0,
            _duplicate_skipped_count: 0,
            _obsolete_count: 0,
            _ignored_non_pdf_count: 0,
            _error_count: 0,
            _planned_destinations: HashMap::new(),
            index: LibraryIndex::new(),
        }
    }

    /// Copiar/mover o arquivo para o destino (ou apenas simular no dry-run).
    ///
    /// AppSec A-02: validar source_path (exists/is_file) e _is_within antes
    /// de copiar/mover.
    pub fn _materialize(
        &mut self,
        source_path: &Path,
        destination_path: &Path,
        sha256: &str,
        status: ProcessStatus,
        forcar_copia: bool,
    ) -> bool {
        let _ = sha256;
        let _ = status;
        if self.dry_run {
            return true;
        }

        // AppSec A-02: source_path deve existir e ser um arquivo regular.
        if !source_path.exists() || !source_path.is_file() {
            panic!(
                "Arquivo de origem não encontrado ou não é um arquivo: {:?}",
                source_path
            );
        }

        // AppSec A-02: destino deve estar dentro de target_dir.
        if !_is_within(destination_path, &self.target_dir) {
            panic!(
                "Caminho de destino fora do diretório alvo bloqueado: {:?}",
                destination_path
            );
        }

        if let Some(parent) = destination_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        if _destinations_equal(source_path, destination_path) {
            return true;
        }

        let _ = fs::copy(source_path, destination_path).expect("falha ao copiar arquivo");
        if self.file_operation == FileOperation::Move && !forcar_copia {
            let _ = std::fs::remove_file(source_path);
        }
        true
    }

    /// Copiar ou mover um arquivo para `duplicatas/` ou `obsoletos/`.
    pub fn _archive_to_special_dir(
        &mut self,
        source_path: &Path,
        subdir_name: &str,
        desired_name: &str,
        sha256: &str,
    ) -> PathBuf {
        let special_dir = self.target_dir.join(subdir_name);

        let mut desired_name = desired_name.to_string();
        if cfg!(target_os = "windows") {
            if special_dir.join(&desired_name).to_string_lossy().len() > WIN_SAFE_FULL_PATH_CHARS
                || desired_name.as_bytes().len() > MAX_BYTES
            {
                let (shortened, _) = self._shorten_name_for_win(
                    &special_dir,
                    &desired_name,
                    source_path,
                    Some(sha256),
                );
                desired_name = shortened;
            }
        }

        let (resolved_name, _) = self._resolve_collision(
            &special_dir,
            &desired_name,
            source_path,
            sha256,
        );
        let dest_path = special_dir.join(&resolved_name);
        self._planned_destinations.insert(dest_path.clone(), sha256.to_string());

        if !self.dry_run {
            let _ = fs::create_dir_all(&special_dir);
            if !_destinations_equal(source_path, &dest_path) {
                let _ = fs::copy(source_path, &dest_path).expect("falha ao copiar arquivo");
                if self.file_operation == FileOperation::Move {
                    let _ = std::fs::remove_file(source_path);
                }
            }
        }
        dest_path
    }

    /// Resolver colisão de nome no destino (disco + execuções em dry-run).
    pub fn _resolve_collision(
        &mut self,
        dest_dir: &Path,
        filename: &str,
        src_path: &Path,
        src_sha256: &str,
    ) -> (String, String) {
        let _ = src_path;
        let dest_path = dest_dir.join(filename);
        let src_hash = src_sha256;

        // Se já planejado com mesmo SHA → skip
        if let Some(planned_hash) = self._planned_destinations.get(&dest_path) {
            if planned_hash == src_hash {
                return (filename.to_string(), ProcessStatus::DuplicateSkipped.as_str().to_string());
            }
        }

        if !dest_path.exists() {
            return (filename.to_string(), String::new());
        }

        // Se existe, verificar SHA
        let dst_hash = _compute_sha256(&dest_path);
        if !dst_hash.is_empty() && dst_hash == src_hash {
            return (filename.to_string(), ProcessStatus::DuplicateSkipped.as_str().to_string());
        }

        let stem = Path::new(filename).file_stem().unwrap_or_default().to_string_lossy().to_string();
        let suffix = Path::new(filename)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();

        // Para seriais (chamador passa serial_mode via sufixo), tentar -h<hash> primeiro.
        // Neste ponto serial_mode não é usado; deixado para futura expansão.

        let mut counter = 2;
        loop {
            let candidate = format!("{} ({}){}", stem, counter, suffix);
            let candidate_path = dest_dir.join(&candidate);
            let planned_has = self._planned_destinations.contains_key(&candidate_path);
            if !candidate_path.exists() && !planned_has {
                return (candidate, String::new());
            }
            if planned_has {
                if let Some(ph) = self._planned_destinations.get(&candidate_path) {
                    if ph == src_hash {
                        return (candidate, ProcessStatus::DuplicateSkipped.as_str().to_string());
                    }
                }
            }
            if candidate_path.exists() {
                let ch = _compute_sha256(&candidate_path);
                if !ch.is_empty() && ch == src_hash {
                    return (candidate, ProcessStatus::DuplicateSkipped.as_str().to_string());
                }
            }
            counter += 1;
            if counter > 99 {
                return (format!("{} ({}){}", stem, counter, suffix), String::new());
            }
        }
    }

    /// Encurtar o stem do nome para respeitar WIN_SAFE_FULL_PATH_CHARS e MAX_BYTES no Windows.
    pub fn _shorten_name_for_win(
        &mut self,
        _dest_dir: &Path,
        filename: &str,
        _src_path: &Path,
        src_hash: Option<&str>,
    ) -> (String, String) {
        let stem = Path::new(filename).file_stem().unwrap_or_default().to_string_lossy().to_string();
        let suffix = Path::new(filename)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let sha_suffix = src_hash.map(|s| format!("_{}", &s[..6.min(s.len())])).unwrap_or_default();

        let mut base_stem = stem.trim_end_matches(|c: char| matches!(c, ' ' | ',' | ';' | ':' | '-' | '–' | '—' | '/' | '|' | '(' | '[')).to_string();
        let mut candidato = format!("{}{}{}", base_stem, sha_suffix, suffix);

        while candidato.as_bytes().len() > MAX_BYTES
            || Path::new(filename).parent().unwrap_or(Path::new("")).join(&candidato).to_string_lossy().len() > WIN_SAFE_FULL_PATH_CHARS
        {
            if base_stem.len() <= 5 {
                candidato = format!("file{}{}", sha_suffix, suffix);
                break;
            }
            base_stem.pop();
            candidato = format!("{}{}{}", base_stem, sha_suffix, suffix);
        }

        let candidate_path = Path::new(filename).parent().unwrap_or(Path::new("")).join(&candidato);
        let planned_has = self._planned_destinations.contains_key(&candidate_path);
        if !candidate_path.exists() && !planned_has {
            return (candidato, String::new());
        }
        if planned_has {
            if let Some(ph) = self._planned_destinations.get(&candidate_path) {
                if ph == src_hash.unwrap_or("") {
                    return (candidato, ProcessStatus::DuplicateSkipped.as_str().to_string());
                }
            }
        }
        if candidate_path.exists() {
            let ch = _compute_sha256(&candidate_path);
            if !ch.is_empty() && ch == src_hash.unwrap_or("") {
                return (candidato, ProcessStatus::DuplicateSkipped.as_str().to_string());
            }
        }
        (candidato, String::new())
    }
}

/// Verificar se `child` está estritamente contido dentro de `parent`.
pub fn _is_within(child: &Path, parent: &Path) -> bool {
    child.starts_with(parent)
}

/// Verificar se dois caminhos apontam para o mesmo arquivo.
pub fn _destinations_equal(src: &Path, dst: &Path) -> bool {
    src == dst
}

/// Calcular SHA-256 de um arquivo.
pub fn _compute_sha256(path: &Path) -> String {
    use std::io::Read;
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    if let Ok(mut fh) = fs::File::open(path) {
        let mut buffer = [0u8; 64 * 1024];
        loop {
            match fh.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => h.update(&buffer[..n]),
                Err(_) => break,
            }
        }
    }
    format!("{:x}", h.finalize())
}
