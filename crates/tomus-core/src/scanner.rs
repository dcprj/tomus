//! Scanner de diretório de origem do Tomus v2.0.
//!
//! Porte do `src/tomus/core/scanner.py` para Rust.

use std::path::{Path, PathBuf};

/// Assinatura binária PDF nos primeiros bytes
pub const PDF_SIGNATURE: &[u8] = b"%PDF-";
/// Quantidade de bytes lidos para verificar a assinatura
pub const PDF_SIGNATURE_BYTES: usize = 1024;
/// Tamanho do bloco para leitura do SHA-256 (64 KB)
pub const HASH_BLOCK_SIZE: usize = 64 * 1024;

/// Resultado da varredura de um único arquivo.
#[derive(Debug, Clone)]
pub struct ScannedFile {
    pub path: PathBuf,
    pub sha256: String,
    pub file_size_bytes: u64,
    pub is_valid_pdf: bool,
    pub is_hidden: bool,
    pub is_ignored_non_pdf: bool,
}

/// Resultado completo da varredura do diretório de origem.
#[derive(Debug, Clone)]
pub struct ScanResult {
    pub source_dir: PathBuf,
    pub target_dir: PathBuf,
    pub valid_pdfs: Vec<ScannedFile>,
    pub ignored_non_pdf: Vec<ScannedFile>,
    pub errors: Vec<String>,
}

/// Verificar se um arquivo ou diretório é oculto (começa com ponto).
fn is_hidden(path: &Path, source_dir: Option<&Path>) -> bool {
    if let Some(source_dir) = source_dir {
        if let Ok(partes) = path.strip_prefix(source_dir) {
            return partes.iter().any(|p| p.to_string_lossy().starts_with('.'));
        }
    }
    path.iter().any(|p| p.to_string_lossy().starts_with('.'))
}

/// Calcular SHA-256 do arquivo em blocos de 64 KB.
fn compute_sha256(path: &Path) -> String {
    use std::io::Read;
    use sha2::{Sha256, Digest};
    let mut h = Sha256::new();
    if let Ok(mut fh) = std::fs::File::open(path) {
        let mut buffer = [0u8; HASH_BLOCK_SIZE];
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

/// Validar a assinatura %PDF- nos primeiros 1024 bytes do arquivo.
fn validate_pdf_signature(path: &Path) -> bool {
    use std::io::Read;
    if let Ok(mut fh) = std::fs::File::open(path) {
        let mut header = [0u8; PDF_SIGNATURE_BYTES];
        if let Ok(n) = fh.read(&mut header) {
            return &header[..n.min(5)] == PDF_SIGNATURE;
        }
    }
    false
}

/// Ler o arquivo PDF uma única vez e retornar (sha256, tamanho, is_valid_pdf).
fn scan_pdf_once(path: &Path) -> (String, u64, bool) {
    use std::io::Read;
    use sha2::{Sha256, Digest};
    let mut h = Sha256::new();
    let mut header = [0u8; PDF_SIGNATURE_BYTES];
    let mut file_size: u64 = 0;
    if let Ok(mut fh) = std::fs::File::open(path) {
        if let Ok(n) = fh.read(&mut header) {
            file_size = n as u64;
            h.update(&header[..n]);
        }
        let mut buffer = [0u8; HASH_BLOCK_SIZE];
        loop {
            match fh.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    h.update(&buffer[..n]);
                    file_size += n as u64;
                }
                Err(_) => break,
            }
        }
    }
    let sha256 = format!("{:x}", h.finalize());
    let is_valid = header.get(..5) == Some(PDF_SIGNATURE.as_ref());
    (sha256, file_size, is_valid)
}

/// Verificar se path está contido dentro de parent (subárvore).
fn is_within(path: &Path, parent: &Path) -> bool {
    path.starts_with(parent)
}

/// Varredura do diretório de origem.
pub fn scan_directory(
    source_dir: &Path,
    target_dir: &Path,
    recursive: bool,
) -> ScanResult {
    let source_dir = source_dir.canonicalize().unwrap_or_else(|_| source_dir.to_path_buf());
    let target_dir = target_dir.canonicalize().unwrap_or_else(|_| target_dir.to_path_buf());

    if source_dir == target_dir {
        panic!("source_dir e target_dir não podem ser o mesmo diretório");
    }

    if !source_dir.exists() {
        panic!("Diretório de origem não encontrado: {:?}", source_dir);
    }

    let mut valid_pdfs: Vec<ScannedFile> = Vec::new();
    let mut ignored_non_pdf: Vec<ScannedFile> = Vec::new();
    let mut errors: Vec<String> = Vec::new();

    let entries: Vec<PathBuf> = if recursive {
        collect_recursive(&source_dir)
    } else {
        if let Ok(read_dir) = std::fs::read_dir(&source_dir) {
            read_dir.filter_map(|e| e.ok()).map(|e| e.path()).collect()
        } else {
            Vec::new()
        }
    };

    for entry in entries {
        if is_hidden(&entry, Some(&source_dir)) {
            continue;
        }
        if target_dir != source_dir && is_within(&entry, &target_dir) {
            continue;
        }
        if !entry.is_file() {
            continue;
        }
        if entry.extension().map_or(true, |ext| ext.to_ascii_lowercase() != "pdf") {
            if let Ok(metadata) = entry.metadata() {
                ignored_non_pdf.push(ScannedFile {
                    path: entry.clone(),
                    sha256: String::new(),
                    file_size_bytes: metadata.len(),
                    is_valid_pdf: false,
                    is_hidden: is_hidden(&entry, Some(&source_dir)),
                    is_ignored_non_pdf: true,
                });
            }
            continue;
        }
        match scan_pdf_once(&entry) {
            (sha256, file_size, is_valid_pdf) => {
                valid_pdfs.push(ScannedFile {
                    path: entry.clone(),
                    sha256,
                    file_size_bytes: file_size,
                    is_valid_pdf,
                    is_hidden: false,
                    is_ignored_non_pdf: false,
                });
            }
        }
    }

    ScanResult {
        source_dir,
        target_dir,
        valid_pdfs,
        ignored_non_pdf,
        errors,
    }
}

/// Coletar arquivos recursivamente de um diretório.
fn collect_recursive(dir: &Path) -> Vec<PathBuf> {
    let mut result = Vec::new();
    if let Ok(read_dir) = std::fs::read_dir(dir) {
        for entry in read_dir.flat_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_dir() {
                result.extend(collect_recursive(&path));
            } else {
                result.push(path);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_hidden() {
        let source = Path::new("/src");
        assert!(is_hidden(&Path::new("/src/.hidden.pdf"), Some(source)));
        assert!(!is_hidden(&Path::new("/src/visivel.pdf"), Some(source)));
    }

    #[test]
    fn test_scan_pdf_once_nao_pdf() {
        use std::io::Write;
        let tmp = std::env::temp_dir().join("test_not_pdf.pdf");
        {
            let mut f = std::fs::File::create(&tmp).unwrap();
            f.write_all(b"isto nao e um pdf").unwrap();
        }
        let (sha256, size, is_valid) = scan_pdf_once(&tmp);
        assert!(!is_valid);
        assert!(!sha256.is_empty());
        assert!(size > 0);
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn test_scan_directory_rejeita_mesmo_dir() {
        let tmp = std::env::temp_dir().join("test_scan_dir");
        std::fs::create_dir_all(&tmp).unwrap();
        let resultado = std::panic::catch_unwind(|| {
            scan_directory(&tmp, &tmp, true);
        });
        assert!(resultado.is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
