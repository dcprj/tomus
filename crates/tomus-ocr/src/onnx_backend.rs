//! Backend OCR real via `oar-ocr` (PP-OCRv6 + ONNX Runtime, zero OpenCV)
//!
//! Fase 0 spike (integracao real):
//! - Usa o crate `oar-ocr` (Apache-2.0), que implementa a pipeline completa
//!   DBNet (deteccao) + CRNN (reconhecimento) + CTC decode + dicionario PP-OCR
//!   sobre ONNX Runtime via `ort`.
//! - Modelos PP-OCRv6 (mesma familia do RapidOCR usado no Python v1.4.3),
//!   baixados automaticamente no primeiro uso (feature `auto-download`).
//! - Pre/pos-processamento 100% Rust (`image`/`imageproc`), sem OpenCV.

use anyhow::{Context, Result};
use image::DynamicImage;
use std::path::Path;
use tracing::{debug, info};

use super::{OcrBox, OcrEngine};

/// Tamanho do modelo PP-OCRv6 a usar
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PpOcrSize {
    /// Modelo pequeno/rapido (menor peso, boa qualidade para texto impresso)
    Small,
}

/// Engine OCR real baseado em `oar-ocr` + PP-OCRv6
pub struct OnnxOcrEngine {
    inner: Option<oar_ocr::oarocr::OAROCR>,
    size: PpOcrSize,
}

impl OnnxOcrEngine {
    /// Cria novo engine. Os modelos sao baixados no primeiro uso
    /// (feature `auto-download` do `oar-ocr`).
    pub fn new() -> Result<Self> {
        Ok(Self {
            inner: None,
            size: PpOcrSize::Small,
        })
    }

    /// Cria engine com tamanho de modelo customizado
    pub fn with_size(size: PpOcrSize) -> Result<Self> {
        Ok(Self { inner: None, size })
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

        // Sem modelos customizados: o preset resolve os caminhos registrados
        // e baixa via feature `auto-download` quando necessario.
        let ocr = oar_ocr::oarocr::OAROCRBuilder::pp_ocrv6(size)
            .build()
            .context("Falha ao construir pipeline PP-OCRv6 (oar-ocr)")?;

        self.inner = Some(ocr);
        info!("ONNX OCR Engine inicializado (PP-OCRv6, small)");
        Ok(())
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
}