//! Backend OCR real via `oar-ocr` (PP-OCRv6 + ONNX Runtime, zero OpenCV)
//!
//! Fase 0 spike (integracao real):
//! - Usa o crate `oar-ocr` (Apache-2.0), que implementa a pipeline completa
//!   DBNet (deteccao) + CRNN (reconhecimento) + CTC decode + dicionario PP-OCR
//!   sobre ONNX Runtime via `ort`.
//! - Modelos PP-OCRv6 (mesma familia do RapidOCR usado no Python v1.4.3).
//! - Pre/pos-processamento 100% Rust (`image`/`imageproc`), sem OpenCV.
//
//! ## Resolucao de modelos (offline-first)
//!
//! Os modelos PP-OCRv6 sao empacotados no bundle do app (PR #71) e tambem
//! mantidos em `~/.oar/` (cache de desenvolvimento do `oar-ocr`). O engine
//! resolve o diretorio de modelos nesta ordem, documentada aqui:
//!
//!  1. **Diretorio de recursos do app Tauri** (injetado via
//!     [`OnnxOcrEngine::with_models_dir`], ex.: `resource_dir/Resources/ppocr`);
//!  2. **`~/.oar/`** (caminho de desenvolvimento);
//!  3. **Fallback**: preset `pp_ocrv6` + auto-download (comportamento atual,
//!     preservado quando nenhum dos dois acima tem os tres arquivos).
//!
//! Quando os tres arquivos existem, o OCR e construído com
//! `OAROCRBuilder::new(det, rec, dict)` usando `ModelSource::Path`. Pela
//! Regra 1 de `oar_ocr_core::core::download::resolve_path`, um caminho que
//! ja existe em disco e retornado as-is — sem hash e **sem tentativa de
//! download** — o que garante o comportamento offline-first.

use anyhow::{Context, Result};
use image::DynamicImage;
use std::path::{Path, PathBuf};
use tracing::{debug, info};

use super::{OcrBox, OcrEngine};

/// Tamanho do modelo PP-OCRv6 a usar
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PpOcrSize {
    /// Modelo pequeno/rapido (menor peso, boa qualidade para texto impresso)
    Small,
}

/// Nomes dos arquivos do modelo PP-OCRv6 (small), iguais aos empacotados no
/// bundle (`resources/ppocr/`) e aos mantidos em `~/.oar/`.
const DET_MODEL: &str = "pp-ocrv6_small_det.onnx";
const REC_MODEL: &str = "pp-ocrv6_small_rec.onnx";
const DICT_FILE: &str = "ppocrv6_dict.txt";

/// Engine OCR real baseado em `oar-ocr` + PP-OCRv6
pub struct OnnxOcrEngine {
    inner: Option<oar_ocr::oarocr::OAROCR>,
    size: PpOcrSize,
    /// Diretorio contendo os modelos PP-OCRv6 (ex.: resource dir do app
    /// Tauri). Quando `None`, o engine recai em `~/.oar/` e, por fim, no
    /// preset com auto-download.
    models_dir: Option<PathBuf>,
}

impl OnnxOcrEngine {
    /// Cria novo engine. Sem modelos customizados: recai em `~/.oar/` e,
    /// por fim, no preset com auto-download (comportamento atual).
    pub fn new() -> Result<Self> {
        Ok(Self {
            inner: None,
            size: PpOcrSize::Small,
            models_dir: None,
        })
    }

    /// Cria engine com tamanho de modelo customizado
    pub fn with_size(size: PpOcrSize) -> Result<Self> {
        Ok(Self {
            inner: None,
            size,
            models_dir: None,
        })
    }

    /// Injeta o diretorio de modelos PP-OCRv6 (ex.: resource dir do app
    /// Tauri). Tem precedencia sobre `~/.oar/` na resolucao.
    pub fn with_models_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.models_dir = Some(dir.into());
        self
    }

    /// Retorna o diretorio de modelos injetado, se houver.
    pub fn models_dir(&self) -> Option<&Path> {
        self.models_dir.as_deref()
    }

    /// Inicializa carregando a pipeline PP-OCRv6
    pub fn initialize(&mut self) -> Result<()> {
        if self.inner.is_some() {
            return Ok(());
        }

        info!("Inicializando ONNX OCR Engine (PP-OCRv6 via oar-ocr)...");

        let size = match self.size {
            PpOcrSize::Small => oar_ocr::oarocr::PpOcrV6Size::Small,
        };

        // Ordem de resolucao do diretorio de modelos (documentada acima):
        //   (a) diretorio de recursos do app Tauri (injetado);
        //   (b) ~/.oar/ (caminho de desenvolvimento);
        //   (c) fallback: preset pp_ocrv6 + auto-download (comportamento atual).
        let models_dir = self.resolve_models_dir();

        if let Some(dir) = &models_dir {
            let det = dir.join(DET_MODEL);
            let rec = dir.join(REC_MODEL);
            let dict = dir.join(DICT_FILE);
            if det.is_file() && rec.is_file() && dict.is_file() {
                info!(
                    "Usando modelos PP-OCRv6 locais do bundle em {}",
                    dir.display()
                );
                let ocr = oar_ocr::oarocr::OAROCRBuilder::new(det, rec, dict)
                    .build()
                    .context("Falha ao construir pipeline PP-OCRv6 a partir de modelos locais")?;
                self.inner = Some(ocr);
                info!(
                    "ONNX OCR Engine inicializado (PP-OCRv6, small, modelos locais)"
                );
                return Ok(());
            }
            info!(
                "Diretorio de modelos injetado nao contem os 3 arquivos PP-OCRv6; recaindo"
            );
        }

        // Nenhum diretorio com modelos locais: comportamento atual
        // (preset pp_ocrv6 + auto-download via feature `auto-download`).
        info!(
            "Nenhum modelo PP-OCRv6 local encontrado; usando preset com auto-download"
        );
        let ocr = oar_ocr::oarocr::OAROCRBuilder::pp_ocrv6(size)
            .build()
            .context("Falha ao construir pipeline PP-OCRv6 (oar-ocr)")?;

        self.inner = Some(ocr);
        info!("ONNX OCR Engine inicializado (PP-OCRv6, small, preset/auto-download)");
        Ok(())
    }

    /// Resolve o diretorio de modelos na ordem de precedencia documentada.
    /// Retorna `Some(dir)` apenas quando o diretorio contem os 3 arquivos
    /// PP-OCRv6; caso contrario `None` (ativa o fallback de auto-download).
    pub(crate) fn resolve_models_dir(&self) -> Option<PathBuf> {
        // (a) Diretorio de recursos do app Tauri (injetado).
        if let Some(dir) = self.models_dir.as_deref() {
            if Self::models_complete(dir) {
                return Some(dir.to_path_buf());
            }
        }
        // (b) ~/.oar/ (caminho de desenvolvimento).
        if let Some(home) = dirs::home_dir() {
            let dev = home.join(".oar");
            if Self::models_complete(&dev) {
                return Some(dev);
            }
        }
        None
    }

    /// Verifica se o diretorio contem os 3 arquivos necessarios do PP-OCRv6.
    /// Exposto para que o lado Tauri possa decidir se habilita o OCR apenas
    /// quando o bundle de modelos esta presente (offline-first, sem download).
    pub fn models_complete(dir: &Path) -> bool {
        dir.join(DET_MODEL).is_file()
            && dir.join(REC_MODEL).is_file()
            && dir.join(DICT_FILE).is_file()
    }

    /// Verifica se o engine esta pronto para inferencia
    pub fn is_ready(&self) -> bool {
        self.inner.is_some()
    }
}

impl Default for OnnxOcrEngine {
    fn default() -> Self {
        Self::new().expect("Failed to create OnnxOcrEngine")
    }
}

impl OcrEngine for OnnxOcrEngine {
    fn name(&self) -> &'static str {
        "onnx-ppocr-v6"
    }

    fn initialize(&mut self) -> Result<()> {
        self.initialize()
    }

    fn recognize(&self, image: &DynamicImage) -> Result<Vec<OcrBox>> {
        let ocr = self
            .inner
            .as_ref()
            .context("Engine nao inicializado - chame initialize() antes de recognize()")?;

        // oar-ocr espera RgbImage
        let rgb: image::RgbImage = image.to_rgb8();
        let results = ocr
            .predict(vec![rgb])
            .context("Falha na inferencia PP-OCRv6")?;

        let mut boxes = Vec::new();

        for page in &results {
            for region in &page.text_regions {
                // BoundingBox (pontos): extrai min/max via metodos do oar-ocr
                let bbox = &region.bounding_box;
                let x = bbox.x_min().round().max(0.0) as u32;
                let y = bbox.y_min().round().max(0.0) as u32;
                let x2 = bbox.x_max().round().max(0.0) as u32;
                let y2 = bbox.y_max().round().max(0.0) as u32;

                if let Some(text) = &region.text {
                    if text.trim().is_empty() {
                        continue;
                    }

                    boxes.push(OcrBox {
                        text: text.to_string(),
                        confidence: region.confidence.unwrap_or(0.0),
                        x,
                        y,
                        width: x2.saturating_sub(x),
                        height: y2.saturating_sub(y),
                    });
                }
            }
        }

        debug!("PP-OCRv6 reconheceu {} regioes de texto", boxes.len());
        Ok(boxes)
    }

    fn is_available(&self) -> bool {
        self.inner.is_some()
    }
}

/// Verifica disponibilidade dos modelos (para logs/diagnostico)
pub fn check_models_available(models_dir: &Path) -> (bool, bool, bool) {
    (
        models_dir.join("text_detection.onnx").exists(),
        models_dir.join("text_recognition.onnx").exists(),
        models_dir.join("character_dict.txt").exists(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn home_oar_models() -> (PathBuf, PathBuf, PathBuf) {
        let home = dirs::home_dir().expect("diretorio home nao encontrado");
        let oar = home.join(".oar");
        (
            oar.join(DET_MODEL),
            oar.join(REC_MODEL),
            oar.join(DICT_FILE),
        )
    }

    /// Copia os 3 modelos reais de `~/.oar/` para `dir`.
    fn copy_real_models_into(dir: &Path) {
        let (det, rec, dict) = home_oar_models();
        fs::copy(&det, dir.join(DET_MODEL)).expect("falha ao copiar modelo de deteccao");
        fs::copy(&rec, dir.join(REC_MODEL)).expect("falha ao copiar modelo de reconhecimento");
        fs::copy(&dict, dir.join(DICT_FILE)).expect("falha ao copiar dicionario");
    }

    #[test]
    fn test_engine_creation() {
        let engine = OnnxOcrEngine::new();
        assert!(engine.is_ok());
        let engine = engine.unwrap();
        assert!(!engine.is_available()); // ainda nao inicializado
    }

    #[test]
    fn test_engine_with_size() {
        let engine = OnnxOcrEngine::with_size(PpOcrSize::Small);
        assert!(engine.is_ok());
    }

    #[test]
    fn test_resolve_models_dir_escolhe_bundle_local() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        copy_real_models_into(tmp.path());
        let engine = OnnxOcrEngine::new().unwrap().with_models_dir(tmp.path());
        assert_eq!(
            engine.resolve_models_dir(),
            Some(tmp.path().to_path_buf()),
            "o diretorio local com os 3 arquivos deve vencer sobre ~/.oar/"
        );
    }

    #[test]
    fn test_resolve_models_dir_fallback_para_oar() {
        let tmp = tempfile::TempDir::new().expect("tempdir vazio"); // sem modelos
        let engine = OnnxOcrEngine::new().unwrap().with_models_dir(tmp.path());
        let home = dirs::home_dir().expect("diretorio home nao encontrado");
        assert_eq!(
            engine.resolve_models_dir(),
            Some(home.join(".oar")),
            "sem modelos no primario, deve recair em ~/.oar/"
        );
    }

    #[test]
    fn test_resolve_models_dir_sem_dir_injetado_recai_oar() {
        let engine = OnnxOcrEngine::new().unwrap(); // models_dir = None
        let home = dirs::home_dir().expect("diretorio home nao encontrado");
        assert_eq!(
            engine.resolve_models_dir(),
            Some(home.join(".oar")),
            "sem diretorio injetado, deve recair em ~/.oar/"
        );
    }

    #[test]
    fn test_initialize_usa_modelos_locais_do_bundle() {
        let tmp = tempfile::TempDir::new().expect("tempdir");
        copy_real_models_into(tmp.path());
        let mut engine = OnnxOcrEngine::new().unwrap().with_models_dir(tmp.path());
        assert!(engine.initialize().is_ok(), "inicializacao com modelos locais deve sucessoar");
        assert!(engine.is_available(), "engine deve ficar disponivel com modelos locais");
    }

    #[test]
    fn test_initialize_fallback_quando_primario_sem_modelos() {
        let tmp = tempfile::TempDir::new().expect("tempdir vazio");
        let mut engine = OnnxOcrEngine::new().unwrap().with_models_dir(tmp.path());
        assert!(engine.initialize().is_ok(), "fallback deve sucessoar");
        assert!(engine.is_available(), "engine deve ficar disponivel via fallback");
    }

    #[test]
    fn test_initialize_fallback_sem_modelos_dir() {
        let mut engine = OnnxOcrEngine::new().unwrap(); // models_dir = None
        assert!(engine.initialize().is_ok(), "fallback sem dir deve sucessoar");
        assert!(engine.is_available(), "engine deve ficar disponivel via fallback");
    }
}
