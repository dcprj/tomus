//! Materialização, duplicatas/, obsoletos/, revisao_manual/, promocao.
//! Porte de `src/tomus/storage/organizer.py` (classe LibraryOrganizer) para Rust.
//! M3: I/O real (move/copy + dry-run) implementado aqui.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use tomus_core::models::{ExecutionSummary, FileManifestEntry, ProcessStatus};
use tomus_core::periodicals::canonical_journal;

use crate::companion::generate_companion_markdown;
use crate::index::LibraryIndex;
use crate::namer::{MAX_BYTES, WIN_SAFE_FULL_PATH_CHARS};

#[allow(unused_imports)]
use serde_json::{json, Map, Value};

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

    /// Classificar destino e materializar obra, duplicata ou edição obsoleta.
    pub fn add_organized(
        &mut self,
        source_path: &Path,
        grande_area: &str,
        area_basica: &str,
        subarea: &str,
        especialidade: &str,
        tipo: &str,
        filename: &str,
        sha256: &str,
        used_ocr: bool,
        classification: Option<&Value>,
    ) -> FileManifestEntry {
        let _ = (grande_area, especialidade);
        let tipo_eh_revista = tipo == "Revista" || tipo == "Revista Científica";

        // Determinar dest_dir
        let subarea_clean = if subarea.is_empty() { "Geral" } else { subarea };
        let dest_dir: PathBuf = if tipo_eh_revista {
            let journal_name = classification
                .and_then(|c| c.get("periodico").or_else(|| c.get("journal_name")))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let journal_canonical = canonical_journal(journal_name).unwrap_or_default();
            if journal_canonical.is_empty() {
                // Periódico não identificável -> revisão manual
                return self.add_manual_review(
                    source_path,
                    sha256,
                    "Periódico não identificado para fascículo de revista",
                    used_ocr,
                    classification,
                );
            }
            self.target_dir
                .join(area_basica)
                .join(subarea_clean)
                .join("Revista")
                .join(&journal_canonical)
        } else {
            self.target_dir
                .join(area_basica)
                .join(subarea_clean)
                .join(tipo)
        };

        // Verificação de caminho profundo no Windows
        if cfg!(target_os = "windows") {
            if dest_dir.to_string_lossy().len() > WIN_SAFE_FULL_PATH_CHARS - 40 {
                return self.add_manual_review(
                    source_path,
                    sha256,
                    &format!(
                        "Caminho de destino excessivamente profundo no Windows ({} chars > {})",
                        dest_dir.to_string_lossy().len(),
                        WIN_SAFE_FULL_PATH_CHARS - 40
                    ),
                    used_ocr,
                    classification,
                );
            }
        }

        let planned_dest = dest_dir.join(filename);

        // Enriquecer classificação
        let mut cls_enriched = serde_json::Map::new();
        if let Some(c) = classification {
            if let Some(obj) = c.as_object() {
                for (k, v) in obj {
                    cls_enriched.insert(k.clone(), v.clone());
                }
            }
        }
        cls_enriched.insert("grande_area".to_string(), Value::String(grande_area.to_string()));
        cls_enriched.insert("area_basica".to_string(), Value::String(area_basica.to_string()));
        cls_enriched.insert("subarea".to_string(), Value::String(subarea_clean.to_string()));
        cls_enriched.insert("especialidade".to_string(), Value::String(especialidade.to_string()));
        cls_enriched.insert("tipo".to_string(), Value::String(tipo.to_string()));
        cls_enriched.insert(
            "arquivo_origem".to_string(),
            Value::String(
                source_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
            ),
        );
        let cls_enriched = Value::Object(cls_enriched);

        // Construir registro para o índice
        let rec = crate::index::Record::build_record(
            sha256,
            &cls_enriched,
            &planned_dest,
            &planned_dest,
            None,
            true,
        );

        let (verdict, _match_layer, _matched_canon, winner) = self.index.check(&rec);

        // Resolver colisão de nome
        let (nome_final, _colisao_status) = self._resolve_collision(
            &dest_dir,
            filename,
            source_path,
            sha256,
        );
        let destination_path = dest_dir.join(&nome_final);

        if verdict == "DUPLICATE" {
            self._duplicate_skipped_count += 1;
            let dup_dest_path = self._archive_to_special_dir(
                source_path,
                DUPLICATAS_DIR,
                filename,
                sha256,
            );
            let entry = FileManifestEntry {
                source_path: source_path.to_string_lossy().to_string(),
                destination_path: Some(dup_dest_path.to_string_lossy().to_string()),
                sha256: sha256.to_string(),
                status: ProcessStatus::DuplicateSkipped,
                used_ocr,
                texto_extraido: false,
                classification: Some(cls_enriched),
                error_message: None,
            };
            self.entries.push(entry.clone());
            return entry;
        }

        if verdict == "OBSOLETE" && winner.as_deref() == Some("can") {
            self._obsolete_count += 1;
            let obs_dest_path = self._archive_to_special_dir(
                source_path,
                OBSOLETOS_DIR,
                filename,
                sha256,
            );
            let entry = FileManifestEntry {
                source_path: source_path.to_string_lossy().to_string(),
                destination_path: Some(obs_dest_path.to_string_lossy().to_string()),
                sha256: sha256.to_string(),
                status: ProcessStatus::Obsolete,
                used_ocr,
                texto_extraido: false,
                classification: Some(cls_enriched),
                error_message: None,
            };
            self.entries.push(entry.clone());
            return entry;
        }

        // CANONICAL (ou OBSOLETE com winner == "inc" tratado como canônico novo)
        self._planned_destinations.insert(destination_path.clone(), sha256.to_string());
        self._organized_count += 1;
        self._materialize(source_path, &destination_path, sha256, ProcessStatus::Organized, false);

        // Gerar companion .md
        if let Some(cls) = classification {
            let dest_path_for_md = destination_path.with_extension("md");
            let md_content = generate_companion_markdown(
                &dest_path_for_md,
                source_path,
                sha256,
                cls,
                used_ocr,
                Some("local"),
                None,
            );
            let _ = fs::write(&dest_path_for_md, md_content);
        }

        self.index.register_canonical(rec);

        let entry = FileManifestEntry {
            source_path: source_path.to_string_lossy().to_string(),
            destination_path: Some(destination_path.to_string_lossy().to_string()),
            sha256: sha256.to_string(),
            status: ProcessStatus::Organized,
            used_ocr,
            texto_extraido: false,
            classification: Some(cls_enriched),
            error_message: None,
        };
        self.entries.push(entry.clone());
        entry
    }

    /// Registrar arquivo enviado para revisao_manual preservando o nome original.
    pub fn add_manual_review(
        &mut self,
        source_path: &Path,
        sha256: &str,
        reason: &str,
        used_ocr: bool,
        classification: Option<&Value>,
    ) -> FileManifestEntry {
        let _ = (reason, used_ocr, classification);
        let revisao_dir = self.target_dir.join(REVISAO_DIR);
        let nome_final = source_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let destination_path = revisao_dir.join(&nome_final);
        self._planned_destinations
            .insert(destination_path.clone(), sha256.to_string());
        let entry = FileManifestEntry {
            source_path: source_path.to_string_lossy().to_string(),
            destination_path: Some(destination_path.to_string_lossy().to_string()),
            sha256: sha256.to_string(),
            status: ProcessStatus::ManualReview,
            used_ocr,
            texto_extraido: false,
            classification: classification.cloned(),
            error_message: Some(reason.to_string()),
        };
        self.entries.push(entry.clone());
        self._manual_review_count += 1;
        entry
    }

    /// Registrar um erro (arquivo corrompido etc.) em revisao_manual.
    pub fn add_error(
        &mut self,
        source_path: &Path,
        sha256: &str,
        error_message: &str,
        used_ocr: bool,
    ) -> FileManifestEntry {
        let _ = used_ocr;
        let revisao_dir = self.target_dir.join(REVISAO_DIR);
        let nome_final = source_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let destination_path = revisao_dir.join(&nome_final);
        self._planned_destinations
            .insert(destination_path.clone(), sha256.to_string());
        let entry = FileManifestEntry {
            source_path: source_path.to_string_lossy().to_string(),
            destination_path: Some(destination_path.to_string_lossy().to_string()),
            sha256: sha256.to_string(),
            status: ProcessStatus::Error,
            used_ocr,
            texto_extraido: false,
            classification: None,
            error_message: Some(error_message.to_string()),
        };
        self.entries.push(entry.clone());
        self._error_count += 1;
        entry
    }

    /// Montar o resumo de execução.
    pub fn build_summary(&self, total_scanned: i64) -> ExecutionSummary {
        let manual_review_ratio = if total_scanned > 0 {
            self._manual_review_count as f64 / total_scanned as f64
        } else {
            0.0
        };
        ExecutionSummary {
            total_scanned,
            organized_count: self._organized_count,
            manual_review_count: self._manual_review_count,
            duplicate_skipped_count: self._duplicate_skipped_count,
            obsolete_count: self._obsolete_count,
            ignored_non_pdf_count: self._ignored_non_pdf_count,
            error_count: self._error_count,
            manual_review_ratio,
            exceeded_manual_review_ceiling: manual_review_ratio > 0.20,
            entries: self.entries.clone(),
        }
    }

    /// Gravar manifest.json no diretório de destino.
    pub fn write_manifest(&self, summary: &ExecutionSummary) -> std::io::Result<PathBuf> {
        let manifest_path = self.target_dir.join(MANIFEST_FILENAME);
        let payload = serde_json::json!({
            "generated_at": Utc::now().to_rfc3339(),
            "total_scanned": summary.total_scanned,
            "organized_count": summary.organized_count,
            "manual_review_count": summary.manual_review_count,
            "duplicate_skipped_count": summary.duplicate_skipped_count,
            "obsolete_count": summary.obsolete_count,
            "ignored_non_pdf_count": summary.ignored_non_pdf_count,
            "error_count": summary.error_count,
            "manual_review_ratio": (summary.manual_review_ratio * 10000.0).round() / 10000.0,
            "exceeded_manual_review_ceiling": summary.exceeded_manual_review_ceiling,
            "entries": summary.entries,
        });
        std::fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&payload).unwrap(),
        )?;
        Ok(manifest_path)
    }

    /// Gravar revisao_manual/relatorio_revisao.md com as pendências.
    pub fn write_relatorio_revisao(&self, summary: &ExecutionSummary) -> std::io::Result<PathBuf> {
        let relatorio_dir = self.target_dir.join(REVISAO_DIR);
        let relatorio_path = relatorio_dir.join(RELATORIO_FILENAME);
        std::fs::create_dir_all(&relatorio_dir)?;

        let pendentes: Vec<&FileManifestEntry> = summary
            .entries
            .iter()
            .filter(|e| {
                matches!(
                    e.status,
                    ProcessStatus::ManualReview | ProcessStatus::Error
                )
            })
            .collect();

        let mut lines: Vec<String> = Vec::new();
        lines.push("# Relatório de Revisão Manual".to_string());
        lines.push(String::new());
        lines.push(format!(
            "Gerado em: {}",
            Utc::now().to_rfc3339()
        ));
        lines.push(format!(
            "Total de arquivos pendentes: {}",
            pendentes.len()
        ));
        if summary.exceeded_manual_review_ceiling {
            lines.push(format!(
                "⚠️  ATENÇÃO: taxa de revisão manual ({:.1}%) excede o teto de 20%.",
                summary.manual_review_ratio * 100.0
            ));
        }
        lines.push(String::new());

        if pendentes.is_empty() {
            lines.push("Nenhum arquivo requer revisão manual.".to_string());
            lines.push(String::new());
        } else {
            lines.push("## Arquivos para revisão".to_string());
            lines.push(String::new());
            for entry in pendentes {
                let motivo = entry
                    .error_message
                    .as_deref()
                    .unwrap_or("confiança abaixo do limiar");
                lines.push(format!(
                    "- `{}` → `{}`",
                    entry.source_path,
                    entry.destination_path.as_deref().unwrap_or("")
                ));
                lines.push(format!("  - Status: {}", entry.status.as_str()));
                lines.push(format!("  - Motivo: {}", motivo));
                lines.push(String::new());
            }
        }

        let ignorados: Vec<&FileManifestEntry> = summary
            .entries
            .iter()
            .filter(|e| matches!(e.status, ProcessStatus::IgnoredNonPdf))
            .collect();
        if !ignorados.is_empty() {
            lines.push("## Arquivos Não-PDF e Atalhos Ignorados".to_string());
            lines.push(format!(
                "Total de itens ignorados na varredura: {}",
                ignorados.len()
            ));
            lines.push(String::new());
            for entry in ignorados {
                let motivo = entry
                    .error_message
                    .as_deref()
                    .unwrap_or("Não-PDF ignorado");
                lines.push(format!("- `{}`", entry.source_path));
                lines.push(format!("  - Diagnóstico: {}", motivo));
                lines.push(String::new());
            }
        }

        std::fs::write(&relatorio_path, lines.join("\n"))?;
        Ok(relatorio_path)
    }

    /// Montar o resumo e gravar manifest.json e relatório de revisão.
    pub fn finalize(&self, total_scanned: i64) -> ExecutionSummary {
        let summary = self.build_summary(total_scanned);
        let _ = self.write_manifest(&summary);
        let _ = self.write_relatorio_revisao(&summary);
        summary
    }

    /// Promover um item de revisao_manual para a arvore definitiva.
    pub fn promote_from_manual_review(
        &mut self,
        source_path: &Path,
        destino_arvore: Option<&Path>,
        classificacao: Option<&serde_json::Value>,
        motivo_promocao: Option<&str>,
    ) -> Result<FileManifestEntry, String> {
        let _ = (destino_arvore, classificacao, motivo_promocao);
        let revisao_dir = self.target_dir.join(REVISAO_DIR);
        let nome_final = source_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let _revisao_pdf = revisao_dir.join(&nome_final);
        if !_revisao_pdf.exists() {
            return Err(format!(
                "Item não encontrado em revisao_manual: {}",
                nome_final
            ));
        }
        let destination_path = destino_arvore.unwrap_or(&revisao_dir).join(&nome_final);
        if let Some(parent) = destination_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // Copiar/mover o arquivo de revisao_manual para o destino final na arvore.
        if !_destinations_equal(source_path, &destination_path) {
            let _ = std::fs::copy(source_path, &destination_path).expect("falha ao copiar arquivo promovido");
            if self.file_operation == FileOperation::Move {
                let _ = std::fs::remove_file(source_path);
            }
        }
        self._planned_destinations
            .insert(destination_path.clone(), String::new());
        let entry = FileManifestEntry {
            source_path: source_path.to_string_lossy().to_string(),
            destination_path: Some(destination_path.to_string_lossy().to_string()),
            sha256: String::new(),
            status: ProcessStatus::Organized,
            used_ocr: false,
            texto_extraido: false,
            classification: classificacao.cloned(),
            error_message: None,
        };
        self.entries.push(entry.clone());
        self._organized_count += 1;
        // Remover de revisao_manual (ja copiado acima; remover original).
        if self.file_operation == FileOperation::Copy {
            let _ = std::fs::remove_file(&_revisao_pdf);
        }
        let revisao_md = revisao_dir.join(format!("{}.md", nome_final.trim_end_matches(".pdf")));
        let _ = std::fs::remove_file(&revisao_md);
        Ok(entry)
    }

    /// Desfazer uma promocao: mover um item organizado de volta para revisao_manual.
    /// `destination_path` deve apontar para um arquivo ja organizado na arvore.
    pub fn undo_promotion(
        &mut self,
        destination_path: &Path,
        motivo: Option<&str>,
    ) -> Result<FileManifestEntry, String> {
        if !destination_path.exists() {
            return Err(format!(
                "Item organizado nao encontrado: {}",
                destination_path.display()
            ));
        }
        let nome_final = destination_path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let revisao_dir = self.target_dir.join(REVISAO_DIR);
        let _revisao_pdf = revisao_dir.join(&nome_final);
        let _ = std::fs::create_dir_all(&revisao_dir);

        // Mover arquivo de volta para revisao_manual (resolver colisao de nome).
        let (resolved_name, _) = self._resolve_collision(
            &revisao_dir,
            &nome_final,
            destination_path,
            "",
        );
        let destino_final = revisao_dir.join(&resolved_name);
        if !_destinations_equal(destination_path, &destino_final) {
            let _ = std::fs::rename(destination_path, &destino_final);
        }

        // Remover .md companheiro da arvore, se existir.
        let companheiro_md = destination_path.with_extension("md");
        if companheiro_md.exists() {
            let companheiro_revisao = revisao_dir.join(format!(
                "{}.md",
                resolvido_stem(&resolved_name)
            ));
            let _ = std::fs::rename(&companheiro_md, &companheiro_revisao);
        }

        // Localizar e atualizar o entry correspondente.
        let destino_str = destination_path.to_string_lossy();
        let entry_idx = self
            .entries
            .iter()
            .position(|e| e.destination_path.as_deref() == Some(destino_str.as_ref()));
        let mut entry = match entry_idx {
            Some(i) => self.entries.remove(i),
            None => {
                return Err(format!(
                    "Nenhum entry encontrado para destination: {}",
                    destination_path.display()
                ));
            }
        };
        entry.status = ProcessStatus::ManualReview;
        entry.destination_path = Some(destino_final.to_string_lossy().to_string());
        entry.error_message = motivo.map(|m| m.to_string());
        entry.used_ocr = false;
        entry.texto_extraido = false;
        self.entries.push(entry.clone());
        self._organized_count = self._organized_count.saturating_sub(1);
        self._manual_review_count += 1;
        Ok(entry)
    }
}

/// Extrair o stem (sem extensao) de um nome de arquivo.
fn resolvido_stem(nome: &str) -> String {
    Path::new(nome)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}

/// Normaliza um caminho lexicalmente, resolvendo Component::CurDir (.) e
/// Component::ParentDir (..) sem acessar o sistema de arquivos.
/// Isso evita travessias de diretório (path traversal) como
/// /app/data/area/../../etc/passwd, que escapam do diretório alvo.
fn normalizar_caminho(caminho: &Path) -> PathBuf {
    let mut resultado = PathBuf::new();
    for componente in caminho.components() {
        match componente {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                resultado.pop();
            }
            componente => {
                resultado.push(componente);
            }
        }
    }
    resultado
}

/// Verificar se `child` está estritamente contido dentro de `parent`.
/// Normaliza ambos os caminhos lexicalmente antes de comparar, para evitar
/// travessias de diretório (path traversal) via componentes ".." e ".".
pub fn _is_within(child: &Path, parent: &Path) -> bool {
    let child_normalizado = normalizar_caminho(child);
    let parent_normalizado = normalizar_caminho(parent);
    child_normalizado.starts_with(parent_normalizado)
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

/// Auditoria read-only da biblioteca organizada.
pub fn auditar_biblioteca(target_dir: &Path) -> serde_json::Value {
    let _ = target_dir;
    serde_json::json!({
        "target_dir": target_dir.to_string_lossy(),
        "resumo": {"total_pdf": 0, "ok": 0, "com_problemas": 0, "por_tipo": {}},
        "itens": []
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_within_bloqueia_travessia_diretorio() {
        // Caminho com ".." que escapa do diretório alvo
        let child = Path::new("/app/data/area/../../etc/passwd");
        let parent = Path::new("/app/data");
        assert!(
            !_is_within(child, parent),
            "caminho com travessia de diretório não deve estar dentro do alvo"
        );
    }

    #[test]
    fn test_is_within_permite_caminho_legitimo() {
        // Caminho legítimo dentro do diretório alvo
        let child = Path::new("/app/data/area/subarea/arquivo.pdf");
        let parent = Path::new("/app/data");
        assert!(
            _is_within(child, parent),
            "caminho legítimo deve estar dentro do alvo"
        );
    }

    #[test]
    fn test_is_within_iguala_exatamente() {
        let child = Path::new("/app/data");
        let parent = Path::new("/app/data");
        assert!(_is_within(child, parent), "caminho igual ao alvo deve estar dentro");
    }
}
