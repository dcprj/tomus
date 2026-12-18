//! AppSec A-03: validação de caminhos (_is_safe_path) para o bridge Tauri.
//!
//! Porte do `src/tomus/gui/bridge.py` (_is_safe_path) para Rust.
//! Bloqueia:
//! - dotfiles e pastas ocultas (componentes começando com '.')
//! - pastas protegidas (.ssh, .gnupg, .aws, .bashrc, etc.)
//! - raízes do sistema POSIX (/etc, /var, /usr, /bin, /sbin, /boot, /root)
//! - raízes do sistema Windows (C:\Windows, C:\Program Files, ...)
//! - caminhos UNC (\\servidor\compartilhamento)
//! - travessias com '..'
//! - symlinks em cada componente do caminho

use std::path::{Path, PathBuf};

// Pastas de usuário consideradas seguras para operações de arquivo.
const USER_SAFE_DIRS: &[&str] = &[
    "Documents", "Desktop", "Downloads", "Movies", "Pictures",
];

// Nomes de pastas/arquivos sensíveis que devem ser bloqueados.
const PROTECTED_NAMES: &[&str] = &[
    ".ssh", ".gnupg", ".aws", ".bashrc", ".bash_profile", ".zshrc",
    ".config", ".local/share", ".cache",
];

// Raízes do sistema POSIX que nunca devem ser expostas.
const SYSTEM_ROOTS_POSIX: &[&str] = &[
    "/etc", "/var", "/usr", "/bin", "/sbin", "/boot", "/root",
];

// Raízes do sistema Windows que nunca devem ser expostas.
const SYSTEM_ROOTS_WINDOWS: &[&str] = &[
    r"C:\Windows",
    r"C:\Program Files",
    r"C:\Program Files (x86)",
    r"C:\ProgramData",
    r"C:\boot",
];

/// Detectar se o caminho parece ser um caminho do Windows.
/// Reconhece drive letter (`C:\...`) e caminhos UNC (`\\servidor\compartilhamento`).
fn is_windows_path(value: &str) -> bool {
    let s = value;
    if s.starts_with(r"\\") || s.starts_with("//") {
        return true;
    }
    let bytes = s.as_bytes();
    if bytes.len() >= 2 {
        let c0 = bytes[0];
        let is_letter = c0.is_ascii_alphabetic();
        if is_letter && bytes[1] == b':' {
            return true;
        }
    }
    false
}

/// Verificar se um caminho do Windows é seguro (mesmo em não-Windows).
/// Usa análise de componentes para evitar depender do SO atual.
fn is_safe_windows_path(p_path: &Path, allowed_roots: &[PathBuf]) -> bool {
    let s = p_path.to_string_lossy();

    // Caminhos UNC são sempre bloqueados.
    if s.starts_with(r"\\") || s.starts_with("//") {
        return false;
    }

    // Verificar containment nas raízes permitidas.
    for root in allowed_roots {
        let root_str = root.to_string_lossy();
        if root_str.is_empty() {
            continue;
        }
        if let Ok(rel) = p_path.strip_prefix(root) {
            // Dentro de uma raiz permitida; verificar componentes protegidos.
            let mut blocked = false;
            for part in rel.iter() {
                let part_str = part.to_string_lossy();
                if part_str.starts_with('.')
                    || PROTECTED_NAMES.iter().any(|&pn| part_str == pn)
                {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                return false;
            }
            // Bloquear symlinks (AppSec A-03).
            if p_path.is_symlink() {
                return false;
            }
            // Verificar symlinks em cada componente relativo.
            let mut check = root.clone();
            for part in rel.iter() {
                check = check.join(part);
                if check.is_symlink() {
                    return false;
                }
            }
            return true;
        }
    }

    // Se não está em nenhuma raiz permitida, verificar raízes do sistema Windows.
    for sys_root in SYSTEM_ROOTS_WINDOWS {
        let sys_path = PathBuf::from(sys_root);
        if p_path.strip_prefix(&sys_path).is_ok() {
            return false;
        }
    }

    false
}

/// Verificar se o caminho resolvido está dentro de raízes permitidas.
/// Porte de `_is_safe_path` do Python (src/tomus/gui/bridge.py).
pub fn is_safe_path(p: &Path, allowed_roots: &[PathBuf]) -> bool {
    let s = p.to_string_lossy();

    // Caminhos do Windows são analisados com lógica Windows (funciona em qualquer SO).
    if is_windows_path(&s) {
        return is_safe_windows_path(p, allowed_roots);
    }

    let resolved = match p.canonicalize() {
        Ok(r) => r,
        Err(_) => {
            // Se não existe, tenta resolver sem strict.
            match p.to_path_buf().canonicalize() {
                Ok(r) => r,
                Err(_) => p.to_path_buf(),
            }
        }
    };

    // Verificar containment nas raízes permitidas.
    for root in allowed_roots {
        let root_str = root.to_string_lossy();
        if root_str.is_empty() {
            continue;
        }
        let root_resolved = match root.canonicalize() {
            Ok(r) => r,
            Err(_) => root.to_path_buf(),
        };
        if let Ok(rel) = resolved.strip_prefix(&root_resolved) {
            // Caminho está dentro de uma raiz permitida.
            let mut blocked = false;
            for part in rel.iter() {
                let part_str = part.to_string_lossy();
                if part_str.starts_with('.')
                    || PROTECTED_NAMES.iter().any(|&pn| part_str == pn)
                {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                return false;
            }

            // Bloquear symlinks: o caminho em si e qualquer componente
            // intermediário relativo à raiz.
            if p.is_symlink() {
                return false;
            }
            let mut check = root_resolved.clone();
            let rel_parts: Vec<_> = rel.iter().collect();
            for part in rel_parts.iter() {
                check = check.join(part);
                if check.is_symlink() {
                    return false;
                }
            }
            return true;
        }
    }

    // Se não está em nenhuma raiz permitida, verificar raízes do sistema POSIX.
    for sys_root in SYSTEM_ROOTS_POSIX {
        let sys_path = PathBuf::from(sys_root);
        let sys_resolved = match sys_path.canonicalize() {
            Ok(r) => r,
            Err(_) => sys_path,
        };
        if resolved.strip_prefix(&sys_resolved).is_ok() {
            return false;
        }
    }

    false
}

/// Construir raízes permitidas a partir de source_dir, target_dir e pastas de usuário seguras.
pub fn build_safe_roots(source_dir: Option<&str>, target_dir: Option<&str>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();

    if let Some(d) = source_dir {
        if !d.trim().is_empty() {
            roots.push(PathBuf::from(d));
        }
    }
    if let Some(d) = target_dir {
        if !d.trim().is_empty() {
            roots.push(PathBuf::from(d));
        }
    }

    let home = match std::env::var("HOME") {
        Ok(h) => PathBuf::from(h),
        #[cfg(target_os = "windows")]
        Ok(_) => {
            if let Ok(profile) = std::env::var("USERPROFILE") {
                PathBuf::from(profile)
            } else {
                PathBuf::from(".")
            }
        }
        #[cfg(not(target_os = "windows"))]
        Err(_) => PathBuf::from("."),
    };

    for dir in USER_SAFE_DIRS {
        roots.push(home.join(dir));
    }

    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> PathBuf {
        std::env::var("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("/tmp"))
    }

    #[test]
    fn test_safe_user_dir() {
        let roots = build_safe_roots(None, None);
        let docs = home().join("Documents");
        assert!(is_safe_path(&docs, &roots), "Documents deve ser seguro");
    }

    #[test]
    fn test_block_dotfile() {
        let roots = build_safe_roots(None, None);
        let dotfile = home().join("Documents").join(".hidden");
        assert!(!is_safe_path(&dotfile, &roots), "dotfile deve ser bloqueado");
    }

    #[test]
    fn test_block_ssh() {
        let roots = build_safe_roots(None, None);
        let ssh = home().join(".ssh");
        assert!(!is_safe_path(&ssh, &roots), ".ssh deve ser bloqueado");
    }

    #[test]
    fn test_block_system_root() {
        let roots = build_safe_roots(None, None);
        let etc = PathBuf::from("/etc");
        assert!(!is_safe_path(&etc, &roots), "/etc deve ser bloqueado");
    }

    #[test]
    fn test_block_unc() {
        let roots = build_safe_roots(None, None);
        let unc = PathBuf::from(r"\\servidor\compartilhamento");
        assert!(!is_safe_path(&unc, &roots), "UNC deve ser bloqueado");
    }

    #[test]
    fn test_windows_system_root() {
        let roots = build_safe_roots(None, None);
        let win = PathBuf::from(r"C:\Windows\System32");
        assert!(!is_safe_path(&win, &roots), r"C:\Windows deve ser bloqueado");
    }

    #[test]
    #[cfg(target_os = "windows")]
    fn test_windows_safe_dir() {
        let roots = build_safe_roots(None, None);
        let docs = PathBuf::from(r"C:\Users\usuario\Documents");
        assert!(is_safe_windows_path(&docs, &roots), "Documents do Windows deve ser seguro");
    }

    #[test]
    fn test_traversal_blocked() {
        let roots = build_safe_roots(None, None);
        // Caminho claramente fora de todas as raízes permitidas
        let outside = PathBuf::from("/tmp/fora_das_raizes_permitidas");
        assert!(!is_safe_path(&outside, &roots), "caminho fora das raízes deve ser bloqueado");
    }
}
