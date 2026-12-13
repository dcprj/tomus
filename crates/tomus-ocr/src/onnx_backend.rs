//! Backend ONNX Runtime para OCR (PP-OCRv4/v5) via `ort` crate
//!
//! Zero dependência de OpenCV - usa `image`/`imageproc` para pré-processamento
//!
//! NOTA (Fase 0 spike): O `ort 2.0.0-rc.15` tem uma API diferente da esperada
//! neste código. O backend ONNX está como stub compilável; a integração
//! completa com modelos ONNX será feita na Fase 1 quando os modelos PP-OCR
//! estiverem disponíveis e a API do `ort` estiver estabilizada.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use tracing::{debug, info, warn};

use super::{OcrBox, OcrEngine};

/// Diretório padrão para modelos ONNX
fn default_models_dir() -> PathBuf {
    if cfg!(debug_assertions) {
        PathBuf::from("models")
    } else {
        PathBuf::from(".").join("tomus").join("models")
    }
}

/// URLs dos modelos PP-OCRv4 (públicos, Apache-2.0 compatível)
const PP_OCR_V4_DET_URL: &str = "https://github.com/ultralytics/assets/releases/download/v0.0.0/ppocr_v4_det.onnx";
const PP_OCR_V4_REC_URL: &str = "https://github.com/ultralytics/assets/releases/download/v0.0.0/ppocr_v4_rec.onnx";
const PP_OCR_V4_CLS_URL: &str = "https://github.com/ultralytics/assets/releases/download/v0.0.0/ppocr_v4_cls.onnx";

/// Nomes dos arquivos de modelo locais
const DET_MODEL_NAME: &str = "ppocr_v4_det.onnx";
const REC_MODEL_NAME: &str = "ppocr_v4_rec.onnx";
const CLS_MODEL_NAME: &str = "ppocr_v4_cls.onnx";

/// Engine OCR baseado em ONNX Runtime + PP-OCR
pub struct OnnxOcrEngine {
    models_dir: PathBuf,
    initialized: bool,
}

impl OnnxOcrEngine {
    /// Cria novo engine (modelos serão carregados sob demanda ou via download)
    pub fn new() -> Result<Self> {
        let models_dir = default_models_dir();
        std::fs::create_dir_all(&models_dir)?;

        Ok(Self {
            models_dir,
            initialized: false,
        })
    }

    /// Cria engine com diretório de modelos customizado
    pub fn with_models_dir(models_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&models_dir)?;
        Ok(Self {
            models_dir,
            initialized: false,
        })
    }

    /// Inicializa carregando os modelos (lazy loading)
    pub fn initialize(&mut self) -> Result<()> {
        if self.initialized {
            return Ok(());
        }

        info!("Inicializando ONNX OCR Engine (PP-OCRv4)...");

        let det_path = self.models_dir.join(DET_MODEL_NAME);
        let rec_path = self.models_dir.join(REC_MODEL_NAME);
        let cls_path = self.models_dir.join(CLS_MODEL_NAME);

        let det_exists = det_path.exists();
        let rec_exists = rec_path.exists();
        let cls_exists = cls_path.exists();

        info!(
            "Modelos ONNX: det={}, rec={}, cls={} em {}",
            det_exists,
            rec_exists,
            cls_exists,
            self.models_dir.display()
        );

        if !det_exists || !rec_exists {
            warn!("Modelos ONNX não encontrados. O OCR estará indisponível até que os modelos sejam baixados.");
            info!(
                "Baixe os modelos de: {}, {}",
                PP_OCR_V4_DET_URL, PP_OCR_V4_REC_URL
            );
        }

        self.initialized = true;
        info!("ONNX OCR Engine inicializado (stub - modelos não carregados)");
        Ok(())
    }

    /// Verifica se modelos estão disponíveis localmente
    pub fn check_models_available(models_dir: &Path) -> (bool, bool, bool) {
        let det = models_dir.join(DET_MODEL_NAME).exists();
        let rec = models_dir.join(REC_MODEL_NAME).exists();
        let cls = models_dir.join(CLS_MODEL_NAME).exists();
        (det, rec, cls)
    }
}

impl OcrEngine for OnnxOcrEngine {
    fn name(&self) -> &'static str {
        "onnx-ppocr-v4-stub"
    }

    fn initialize(&mut self) -> Result<()> {
        self.initialize()
    }

    fn recognize(&self, _image: &image::DynamicImage) -> Result<Vec<OcrBox>> {
        warn!("ONNX OCR Engine está em modo stub - nenhum modelo carregado");
        Ok(vec![])
    }

    fn is_available(&self) -> bool {
        self.initialized
    }
}
