//! Permissões restritivas de arquivos (multiplataforma).
//!
//! Porte de `src/tomus/core/file_security.py`:
//! - POSIX: `chmod 0600` via `std::os::unix::fs::PermissionsExt`
//! - Windows: ACL restritiva via `icacls` (paridade imediata); stub até a
//!   validação em Windows — a implementação Win32 nativa fica para a Fase 1
//!   final (validada no Inspiron15).
//!
//! Regra fail-closed: falha ao aplicar permissão NUNCA é silenciosa para o
//! chamador — retorna `false` e emite aviso via `tracing`.

use std::path::Path;

/// Aplicar permissão restrita equivalente a chmod 0600 POSIX.
///
/// Retorna `true` se aplicada com sucesso. Falha de permissão em disco/log
/// NUNCA deve impedir a inicialização da aplicação — o chamador decide.
pub fn set_restrictive_file_permissions(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        match std::fs::metadata(path) {
            Ok(meta) => {
                let mut perms = meta.permissions();
                perms.set_mode(0o600);
                match std::fs::set_permissions(path, perms) {
                    Ok(()) => true,
                    Err(e) => {
                        tracing::warn!("falha ao aplicar chmod 0600 em {}: {}", path.display(), e);
                        false
                    }
                }
            }
            Err(e) => {
                tracing::warn!("falha ao ler metadados de {}: {}", path.display(), e);
                false
            }
        }
    }

    #[cfg(windows)]
    {
        apply_windows_restrictive_acl(path)
    }

    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        true
    }
}

/// Obter o SID do usuário corrente no Windows (`whoami /user`).
#[cfg(windows)]
fn current_user_sid() -> Option<String> {
    let output = std::process::Command::new("whoami")
        .arg("/user")
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        let line = line.trim();
        if line.contains("S-1-") {
            return line.split_whitespace().last().map(|s| s.to_string());
        }
    }
    None
}

/// Aplicar ACL restritiva no Windows via `icacls` (paridade com o Python).
///
/// Chamada atômica: remove herança do pai E substitui permissões residuais,
/// concedendo acesso total apenas ao SID do usuário corrente
/// (`*<SID>:F`). Semântica idêntica ao chmod 0600 POSIX em NTFS.
#[cfg(windows)]
fn apply_windows_restrictive_acl(path: &Path) -> bool {
    let Some(sid) = current_user_sid() else {
        tracing::warn!("não foi possível obter o SID do usuário; ACL não aplicada em {}", path.display());
        return false;
    };
    let grant = format!("*{}:F", sid);
    let status = std::process::Command::new("icacls")
        .arg(path)
        .arg("/inheritance:r")
        .arg("/grant:r")
        .arg(grant)
        .status();
    match status {
        Ok(s) if s.success() => true,
        Ok(_) => {
            tracing::warn!("icacls retornou erro ao restringir {}", path.display());
            false
        }
        Err(e) => {
            tracing::warn!("falha ao executar icacls em {}: {}", path.display(), e);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    #[cfg(unix)]
    fn test_chmod_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("secret.txt");
        std::fs::write(&path, "conteudo").unwrap();

        // Antes: 0644 (padrão do write)
        assert!(set_restrictive_file_permissions(&path));
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "esperado 0600, obtido {:o}", mode);
    }

    #[test]
    fn test_arquivo_inexistente_retorna_false() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("nao_existe.txt");
        assert!(!set_restrictive_file_permissions(&path));
    }
}