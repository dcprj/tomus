//! Abstração multiplataforma de integração com o sistema operacional para o bridge Tauri.
//! Porte do `src/tomus/gui/os_integration.py` para Rust.
//! Suporta macOS (darwin), Windows (win32) e Linux.

use std::path::Path;

/// Abrir um arquivo no aplicativo padrão do SO.
/// * macOS: `open <path>`
/// * Windows: `start <path>` (via shell)
/// * Linux: `xdg-open <path>`
pub fn open_file_in_os(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("Arquivo não encontrado: {}", path.display()));
    }

    if cfg!(target_os = "macos") {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Falha ao executar 'open': {e}"))?;
    } else if cfg!(target_os = "windows") {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", path.to_string_lossy().as_ref()])
            .spawn()
            .map_err(|e| format!("Falha ao executar 'start': {e}"))?;
    } else {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Falha ao executar 'xdg-open': {e}"))?;
    }
    Ok(())
}

/// Revelar (selecionar) um arquivo na pasta do gerenciador de arquivos.
/// * macOS: `open -R <path>` (Finder)
/// * Windows: `explorer /select, <path>` (fallback; ideal seria Shell API SHOpenFolderAndSelectItems)
/// * Linux: `xdg-open <path.parent>`
pub fn reveal_in_file_manager(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("Arquivo não encontrado: {}", path.display()));
    }

    if cfg!(target_os = "macos") {
        std::process::Command::new("open")
            .args(["-R", path.to_string_lossy().as_ref()])
            .spawn()
            .map_err(|e| format!("Falha ao executar 'open -R': {e}"))?;
    } else if cfg!(target_os = "windows") {
        let target = if path.is_dir() {
            path.to_path_buf()
        } else {
            path.parent().unwrap_or(path).to_path_buf()
        };
        std::process::Command::new("explorer")
            .args(["/select,", target.to_string_lossy().as_ref()])
            .spawn()
            .map_err(|e| format!("Falha ao executar 'explorer': {e}"))?;
    } else {
        let parent = path.parent().unwrap_or(path);
        std::process::Command::new("xdg-open")
            .arg(parent)
            .spawn()
            .map_err(|e| format!("Falha ao executar 'xdg-open': {e}"))?;
    }
    Ok(())
}


