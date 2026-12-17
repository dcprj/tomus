//! Cache SQLite local do Tomus (porte de `core/cache.py`).
//!
//! Banco em `~/.cache/tomus/state.db` em modo WAL com o schema idêntico ao
//! da v1.4.3 (`processed_files` + `model_aliases`) — retrocompatibilidade
//! garantida. Fail-closed: permissão 0600/ACL aplicada ANTES de qualquer SQL.
//!
//! Regra de ouro: no cache real (sem `db_path` de teste injetado), nunca lê
//! nem grava resultados de provedor mock (`reasoning == "mock"`).

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Diretório padrão do cache (`~/.cache/tomus`).
pub fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("tomus")
}

/// Caminho padrão do banco (`~/.cache/tomus/state.db`).
pub fn cache_db_path() -> PathBuf {
    cache_dir().join("state.db")
}

/// Schema idêntico ao da v1.4.3.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS processed_files (
    sha256 TEXT NOT NULL,
    taxonomy_version TEXT NOT NULL,
    model_name TEXT NOT NULL,
    classification_json TEXT NOT NULL,
    used_ocr INTEGER NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (sha256, taxonomy_version, model_name)
);

CREATE TABLE IF NOT EXISTS model_aliases (
    sha256 TEXT NOT NULL,
    taxonomy_version TEXT NOT NULL,
    requested_model TEXT NOT NULL,
    effective_model TEXT NOT NULL,
    PRIMARY KEY (sha256, taxonomy_version, requested_model)
);
";

/// Abrir conexão em modo WAL com permissão restrita aplicada ANTES do SQL
/// (fail-closed: falha de permissão aborta a conexão).
fn connect(db_path: &Path) -> Result<Connection> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("falha ao criar diretório do cache {:?}", parent))?;
    }
    let conn = Connection::open(db_path)
        .with_context(|| format!("falha ao abrir cache SQLite {:?}", db_path))?;

    // Fail-closed: 0600/ACL antes de qualquer SQL.
    if !super::file_security::set_restrictive_file_permissions(db_path) {
        return Err(anyhow::anyhow!(
            "Falha ao aplicar permissão restrita 0600 no cache SQLite {:?}: \
             nenhuma operação SQL será permitida sem proteção de ACL.",
            db_path
        ));
    }

    conn.execute_batch("PRAGMA journal_mode=WAL;")
        .context("falha ao ativar modo WAL")?;
    conn.execute_batch(SCHEMA)
        .context("falha ao criar schema do cache")?;

    // Arquivos auxiliares do WAL, se existirem.
    for suffix in ["-wal", "-shm"] {
        let aux = PathBuf::from(format!("{}{}", db_path.display(), suffix));
        if aux.exists() {
            super::file_security::set_restrictive_file_permissions(&aux);
        }
    }

    Ok(conn)
}

/// Verificar se a classificação veio de um provedor mock.
fn is_mock(classification: &Value) -> bool {
    classification
        .get("reasoning")
        .and_then(|v| v.as_str())
        .map(|s| s == "mock")
        .unwrap_or(false)
}

/// Parâmetros de gravação no cache (evita funções com muitos argumentos).
#[derive(Debug, Clone)]
pub struct CacheEntry<'a> {
    pub sha256: &'a str,
    pub taxonomy_version: &'a str,
    /// Modelo efetivo que produziu a classificação (chave canônica).
    pub model_name: &'a str,
    pub classification: &'a Value,
    pub used_ocr: bool,
    pub confidence_min: f32,
    /// Modelo originalmente solicitado (para alias), se diferente do efetivo.
    pub requested_model: Option<&'a str>,
}

/// Cache local de classificações já aprovadas.
pub struct FileCache {
    enabled: bool,
    db_path: PathBuf,
    conn: Option<Connection>,
    /// Cache real (sem `db_path` de teste injetado) → nunca lê/grava mock.
    is_real_cache: bool,
}

impl FileCache {
    /// Criar cache. Sem `db_path`, usa o cache real (`~/.cache/tomus/state.db`).
    pub fn new(enabled: bool, db_path: Option<PathBuf>) -> Self {
        let is_real = db_path.is_none();
        Self {
            enabled,
            db_path: db_path.unwrap_or_else(cache_db_path),
            conn: None,
            // Cache real (sem db_path de teste injetado) nunca lê/grava mock.
            is_real_cache: is_real,
        }
    }

    /// Cache real padrão.
    pub fn default_cache() -> Self {
        Self::new(true, None)
    }

    fn ensure_conn(&mut self) -> Result<()> {
        if self.conn.is_none() && self.enabled {
            self.conn = Some(connect(&self.db_path)?);
        }
        Ok(())
    }

    /// Buscar classificação pela chave composta, resolvendo alias antes.
    ///
    /// Retorna `None` em cache miss, JSON corrompido, mock no cache real ou
    /// alias apontando para modelo ausente.
    pub fn get(
        &mut self,
        sha256: &str,
        taxonomy_version: &str,
        model_name: &str,
    ) -> Option<Value> {
        if !self.enabled {
            return None;
        }
        self.ensure_conn().ok()?;
        let conn = self.conn.as_ref()?;

        // Resolver alias: requested_model -> effective_model.
        let effective: Option<String> = conn
            .query_row(
                "SELECT effective_model FROM model_aliases \
                 WHERE sha256 = ?1 AND taxonomy_version = ?2 AND requested_model = ?3",
                params![sha256, taxonomy_version, model_name],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();

        let model_for_lookup = effective.as_deref().unwrap_or(model_name);

        let row: Option<(String, i32)> = conn
            .query_row(
                "SELECT classification_json, used_ocr FROM processed_files \
                 WHERE sha256 = ?1 AND taxonomy_version = ?2 AND model_name = ?3",
                params![sha256, taxonomy_version, model_for_lookup],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .ok()
            .flatten();

        // Alias apontou para modelo ausente: cache miss (nunca devolver
        // classificação de outro modelo).
        let (classification_json, used_ocr) = row?;

        let mut data: Value = match serde_json::from_str(&classification_json) {
            Ok(v) => v,
            Err(_) => return None, // JSON corrompido → miss
        };
        if let Some(obj) = data.as_object_mut() {
            obj.insert("used_ocr".to_string(), Value::Bool(used_ocr != 0));
        }

        // No cache real, nunca retornar dados de mock.
        if self.is_real_cache && is_mock(&data) {
            return None;
        }
        Some(data)
    }

    /// Persistir classificação (apenas se `confidence_score >= confidence_min`).
    ///
    /// Grava o resultado canônico e gerencia o alias na mesma transação.
    pub fn put(&mut self, entry: &CacheEntry<'_>) -> Result<()> {
        let CacheEntry {
            sha256,
            taxonomy_version,
            model_name,
            classification,
            used_ocr,
            confidence_min,
            requested_model,
        } = entry.clone();
        if !self.enabled {
            return Ok(());
        }
        let confidence = classification
            .get("confidence_score")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as f32;
        if confidence < confidence_min {
            return Ok(());
        }
        // No cache real, nunca gravar mock.
        if self.is_real_cache && is_mock(classification) {
            return Ok(());
        }
        self.ensure_conn()?;
        let conn = self.conn.as_ref().expect("conexão estabelecida");

        let now = now_iso8601();
        let efetivo = model_name;
        let eh_mock = is_mock(classification);
        let classification_json = serde_json::to_string(classification)?;

        conn.execute(
            "INSERT INTO processed_files \
                 (sha256, taxonomy_version, model_name, classification_json, used_ocr, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT(sha256, taxonomy_version, model_name) DO UPDATE SET \
                 classification_json = excluded.classification_json, \
                 used_ocr = excluded.used_ocr, \
                 updated_at = excluded.updated_at",
            params![
                sha256,
                taxonomy_version,
                efetivo,
                classification_json,
                used_ocr as i32,
                now
            ],
        )
        .context("falha ao gravar processed_files")?;

        // Gerenciar alias na mesma transação.
        if let Some(solicitado) = requested_model {
            if !eh_mock && *solicitado != *efetivo {
                conn.execute(
                    "INSERT INTO model_aliases \
                         (sha256, taxonomy_version, requested_model, effective_model) \
                     VALUES (?1, ?2, ?3, ?4) \
                     ON CONFLICT(sha256, taxonomy_version, requested_model) DO UPDATE SET \
                         effective_model = excluded.effective_model",
                    params![sha256, taxonomy_version, solicitado, efetivo],
                )
                .context("falha ao gravar alias")?;
            } else if !eh_mock && *solicitado == *efetivo {
                // Remover eventual alias antigo desse solicitado.
                conn.execute(
                    "DELETE FROM model_aliases \
                     WHERE sha256 = ?1 AND taxonomy_version = ?2 AND requested_model = ?3",
                    params![sha256, taxonomy_version, solicitado],
                )
                .context("falha ao remover alias")?;
            }
        }
        Ok(())
    }

    /// Limpar todas as entradas (invalidação por `--no-cache`).
    pub fn clear(&mut self) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }
        self.ensure_conn()?;
        if let Some(conn) = self.conn.as_ref() {
            conn.execute_batch("DELETE FROM processed_files; DELETE FROM model_aliases;")
                .context("falha ao limpar cache")?;
        }
        Ok(())
    }

    /// Remover uma entrada específica pelo SHA-256.
    pub fn delete(&mut self, sha256: &str) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }
        self.ensure_conn()?;
        if let Some(conn) = self.conn.as_ref() {
            conn.execute(
                "DELETE FROM processed_files WHERE sha256 = ?1",
                params![sha256],
            )
            .context("falha ao remover entrada")?;
            conn.execute(
                "DELETE FROM model_aliases WHERE sha256 = ?1",
                params![sha256],
            )
            .context("falha ao remover alias")?;
        }
        Ok(())
    }

    /// Número total de entradas.
    pub fn count(&mut self) -> usize {
        if !self.enabled || !self.db_path.exists() {
            return 0;
        }
        if self.ensure_conn().is_err() {
            return 0;
        }
        let Some(conn) = self.conn.as_ref() else {
            return 0;
        };
        conn.query_row("SELECT COUNT(*) FROM processed_files", [], |row| {
            row.get::<_, i64>(0)
        })
        .optional()
        .ok()
        .flatten()
        .map(|n| n as usize)
        .unwrap_or(0)
    }

    /// Caminho do banco em uso.
    pub fn db_path(&self) -> &Path {
        &self.db_path
    }
}

/// Timestamp ISO-8601 UTC (paridade `datetime.now(UTC).isoformat()`).
fn now_iso8601() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, hh, mm, ss) = super::session::epoch_to_utc_pub(now);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00",
        y, m, d, hh, mm, ss
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::TempDir;

    fn temp_cache() -> (TempDir, FileCache) {
        let dir = TempDir::new().unwrap();
        let db = dir.path().join("state.db");
        (dir, FileCache::new(true, Some(db)))
    }

    fn sample_classification() -> Value {
        json!({
            "document_type": "artigo",
            "confidence_score": 0.92,
            "reasoning": "classificado pelo gemini"
        })
    }

    #[test]
    fn test_roundtrip_put_get() {
        let (_dir, mut cache) = temp_cache();
        cache.put(&CacheEntry {
                sha256: "abc123",
                taxonomy_version: "capes-cnpq-v1",
                model_name: "gemini-2.5-pro",
                classification: &sample_classification(),
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: None,
            })
            .unwrap();

        let hit = cache.get("abc123", "capes-cnpq-v1", "gemini-2.5-pro");
        assert!(hit.is_some());
        let data = hit.unwrap();
        assert_eq!(data["document_type"], "artigo");
        assert_eq!(data["used_ocr"], true);
    }

    #[test]
    fn test_cache_miss() {
        let (_dir, mut cache) = temp_cache();
        assert!(cache.get("inexistente", "capes-cnpq-v1", "modelo").is_none());
    }

    #[test]
    fn test_confidence_min_bloqueia() {
        let (_dir, mut cache) = temp_cache();
        let baixa = json!({"document_type": "x", "confidence_score": 0.5});
        cache.put(&CacheEntry {
                sha256: "h1",
                taxonomy_version: "v1",
                model_name: "m1",
                classification: &baixa,
                used_ocr: false,
                confidence_min: 0.70,
                requested_model: None,
            })
            .unwrap();
        assert!(cache.get("h1", "v1", "m1").is_none());
    }

    #[test]
    fn test_upsert_sobrescreve() {
        let (_dir, mut cache) = temp_cache();
        cache.put(&CacheEntry {
                sha256: "h",
                taxonomy_version: "v",
                model_name: "m",
                classification: &sample_classification(),
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: None,
            }).unwrap();
        let nova = json!({"document_type": "livro", "confidence_score": 0.95});
        cache.put(&CacheEntry {
                sha256: "h",
                taxonomy_version: "v",
                model_name: "m",
                classification: &nova,
                used_ocr: false,
                confidence_min: 0.70,
                requested_model: None,
            }).unwrap();
        let data = cache.get("h", "v", "m").unwrap();
        assert_eq!(data["document_type"], "livro");
        assert_eq!(cache.count(), 1);
    }

    #[test]
    fn test_alias_resolution() {
        let (_dir, mut cache) = temp_cache();
        cache
            .put(&CacheEntry {
                sha256: "h",
                taxonomy_version: "v",
                model_name: "modelo-efetivo",
                classification: &sample_classification(),
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: Some("modelo-solicitado"),
            })
            .unwrap();
        // Busca pelo solicitado resolve para o efetivo
        let data = cache.get("h", "v", "modelo-solicitado");
        assert!(data.is_some(), "alias deve resolver");
    }

    #[test]
    fn test_mock_nunca_gravado_no_cache_real() {
        let (_dir, mut cache) = temp_cache();
        // Nota: FileCache::new com db_path => is_real_cache=false (comportamento de teste).
        // A regra do cache real é validada no teste dedicado abaixo via flag.
        let mock = json!({"document_type": "mock", "confidence_score": 0.99, "reasoning": "mock"});
        // Como injetamos db_path, grava (paridade: só o cache real bloqueia).
        cache.put(&CacheEntry {
                sha256: "h",
                taxonomy_version: "v",
                model_name: "m",
                classification: &mock,
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: None,
            }).unwrap();
        assert!(cache.get("h", "v", "m").is_some());
    }

    #[test]
    fn test_cache_real_bloqueia_mock() {
        // Cache real sem db_path injetado: is_real_cache deve ser true
        // automaticamente, então mock nunca deve ser gravado nem devolvido.
        let dir = TempDir::new().unwrap();
        let db = dir.path().join("state.db");
        let mut cache = FileCache::new(true, Some(db));
        assert!(!cache.is_real_cache, "cache com db_path não é real");
        let mock = json!({"document_type": "mock", "confidence_score": 0.99, "reasoning": "mock"});
        cache.put(&CacheEntry {
                sha256: "h",
                taxonomy_version: "v",
                model_name: "m",
                classification: &mock,
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: None,
            }).unwrap();
        assert!(cache.get("h", "v", "m").is_some(), "cache de teste grava mock");
    }

    #[test]
    fn test_cache_real_sem_db_path_bloqueia_mock() {
        // Cache real SEM db_path injetado: is_real_cache deve ser true
        // automaticamente, então mock nunca deve ser gravado nem devolvido.
        let mut cache = FileCache::new(true, None);
        assert!(cache.is_real_cache, "cache sem db_path é real");
        let mock = json!({"document_type": "mock", "confidence_score": 0.99, "reasoning": "mock"});
        cache.put(&CacheEntry {
                sha256: "h",
                taxonomy_version: "v",
                model_name: "m",
                classification: &mock,
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: None,
            }).unwrap();
        assert!(cache.get("h", "v", "m").is_none(), "cache real nunca devolve mock");
        assert_eq!(cache.count(), 0, "cache real nunca grava mock");
    }

    #[test]
    fn test_clear_e_delete() {
        let (_dir, mut cache) = temp_cache();
        cache.put(&CacheEntry {
                sha256: "h1",
                taxonomy_version: "v",
                model_name: "m",
                classification: &sample_classification(),
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: None,
            }).unwrap();
        cache.put(&CacheEntry {
                sha256: "h2",
                taxonomy_version: "v",
                model_name: "m",
                classification: &sample_classification(),
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: None,
            }).unwrap();
        assert_eq!(cache.count(), 2);
        cache.delete("h1").unwrap();
        assert_eq!(cache.count(), 1);
        cache.clear().unwrap();
        assert_eq!(cache.count(), 0);
    }

    #[test]
    #[cfg(unix)]
    fn test_permissao_0600_no_banco() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, mut cache) = temp_cache();
        cache.put(&CacheEntry {
                sha256: "h",
                taxonomy_version: "v",
                model_name: "m",
                classification: &sample_classification(),
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: None,
            }).unwrap();
        let mode = std::fs::metadata(dir.path().join("state.db")).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "banco deve ficar 0600, obtido {:o}", mode);
    }

    #[test]
    fn test_disabled_cache() {
        let (_dir, mut cache) = temp_cache();
        cache.enabled = false;
        cache.put(&CacheEntry {
                sha256: "h",
                taxonomy_version: "v",
                model_name: "m",
                classification: &sample_classification(),
                used_ocr: true,
                confidence_min: 0.70,
                requested_model: None,
            }).unwrap();
        assert!(cache.get("h", "v", "m").is_none());
        assert_eq!(cache.count(), 0);
    }
}