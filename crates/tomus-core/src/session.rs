//! Persistência de sessão para retomada (porte de `core/session.py`).
//!
//! Salva o estado de uma execução em `.tomus_session.json` (permissão 0600)
//! para que uma interrupção possa ser retomada. Leitura tolerante: arquivo
//! ausente ou corrompido retorna `None`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Nome do arquivo de sessão.
pub const SESSION_FILE: &str = ".tomus_session.json";

/// Estado de uma execução do Tomus, serializável em JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionState {
    pub source_dir: String,
    pub target_dir: String,
    #[serde(default = "default_true")]
    pub recursive: bool,
    #[serde(default)]
    pub move_: bool, // `move` é palavra reservada em Rust
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default = "default_provider")]
    pub provider: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default = "default_confidence_min")]
    pub confidence_min: f32,
    #[serde(default = "default_workers")]
    pub workers: i32,
    #[serde(default)]
    pub no_cache: bool,
    #[serde(default)]
    pub created_at: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_provider() -> String {
    "gemini".to_string()
}

fn default_confidence_min() -> f32 {
    0.70
}

fn default_workers() -> i32 {
    1
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            source_dir: String::new(),
            target_dir: String::new(),
            recursive: true,
            move_: false,
            dry_run: false,
            provider: "gemini".to_string(),
            model: None,
            confidence_min: 0.70,
            workers: 1,
            no_cache: false,
            created_at: None,
        }
    }
}

impl SessionState {
    /// Instanciar com os diretórios obrigatórios e o resto no padrão.
    pub fn new(source_dir: impl Into<String>, target_dir: impl Into<String>) -> Self {
        Self {
            source_dir: source_dir.into(),
            target_dir: target_dir.into(),
            created_at: Some(now_iso8601()),
            ..Self::default()
        }
    }
}

/// Timestamp ISO-8601 UTC (paridade `datetime.now(UTC).isoformat()`).
fn now_iso8601() -> String {
    // Formato simples sem dependência externa: YYYY-MM-DDTHH:MM:SS+00:00
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, hh, mm, ss) = epoch_to_utc_pub(now);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00",
        y, m, d, hh, mm, ss
    )
}

/// Converter epoch segundos → (ano, mês, dia, hora, min, seg) UTC.
pub fn epoch_to_utc_pub(epoch: u64) -> (i64, u32, u32, u32, u32, u32) {
    let dias = (epoch / 86_400) as i64;
    let segs_no_dia = epoch % 86_400;
    let hh = (segs_no_dia / 3600) as u32;
    let mm = ((segs_no_dia % 3600) / 60) as u32;
    let ss = (segs_no_dia % 60) as u32;

    // Algoritmo de Howard Hinnant (civil_from_days)
    let z = dias + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32; // [1, 12]
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, hh, mm, ss)
}

/// Caminho padrão do arquivo de sessão.
pub fn default_session_path() -> PathBuf {
    PathBuf::from(SESSION_FILE)
}

/// Salvar o estado da sessão em arquivo JSON (permissão 0600).
pub fn save_session(state: &SessionState, path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path, json)?;
    super::file_security::set_restrictive_file_permissions(path);
    Ok(())
}

/// Carregar o estado da sessão. `None` se ausente ou corrompido.
pub fn load_session(path: &Path) -> Option<SessionState> {
    if !path.exists() {
        return None;
    }
    let content = std::fs::read_to_string(path).ok()?;
    match serde_json::from_str::<SessionState>(&content) {
        Ok(state) => Some(state),
        Err(e) => {
            tracing::warn!("sessão corrompida em {}: {}", path.display(), e);
            None
        }
    }
}

/// Remover o arquivo de sessão, tolerante à ausência.
pub fn clear_session(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => tracing::warn!("falha ao remover sessão {}: {}", path.display(), e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(SESSION_FILE);
        let state = SessionState::new("/origem", "/destino");

        save_session(&state, &path).unwrap();
        let loaded = load_session(&path).expect("sessão deve carregar");

        assert_eq!(loaded.source_dir, "/origem");
        assert_eq!(loaded.target_dir, "/destino");
        assert!(loaded.recursive); // default True
        assert!(!loaded.move_);
        assert_eq!(loaded.provider, "gemini");
        assert_eq!(loaded.confidence_min, 0.70);
        assert!(loaded.created_at.is_some());
    }

    #[test]
    #[cfg(unix)]
    fn test_permissao_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(SESSION_FILE);
        save_session(&SessionState::new("/a", "/b"), &path).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn test_arquivo_ausente_retorna_none() {
        let dir = TempDir::new().unwrap();
        assert!(load_session(&dir.path().join("inexistente.json")).is_none());
    }

    #[test]
    fn test_arquivo_corrompido_retorna_none() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(SESSION_FILE);
        std::fs::write(&path, "{ nao eh json valido").unwrap();
        assert!(load_session(&path).is_none());
    }

    #[test]
    fn test_clear_tolerante() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(SESSION_FILE);
        // Não deve lançar erro se inexistente
        clear_session(&path);
        std::fs::write(&path, "{}").unwrap();
        clear_session(&path);
        assert!(!path.exists());
    }

    #[test]
    fn test_created_at_formato_iso() {
        let state = SessionState::new("/x", "/y");
        let ts = state.created_at.unwrap();
        // YYYY-MM-DDTHH:MM:SS+00:00
        assert_eq!(ts.len(), 25);
        assert!(ts.contains('T'));
        assert!(ts.ends_with("+00:00"));
    }
}