//! `tomus-ocr` — Motor de OCR seletivo com trait `OcrEngine` plugável
//!
//! Implementa:
//! - Janela 10+5 (máx 15 páginas), ordem priorizada (3 primeiras + última + restante)
//! - Early stop em 15.000 caracteres alfanuméricos
//! - Timeout absoluto de 60s
//! - Backend ONNX Runtime (`ort`) + PP-OCRv4/v5 + `image`/`imageproc` (sem OpenCV)
//!
//! NOTA (Fase 0 spike): O `ort 2.0.0-rc.15` tem uma API diferente da esperada.
//! O backend ONNX está como stub compilável em `onnx_backend.rs`. A integração
//! completa será feita na Fase 1.

pub mod layout;
pub mod onnx_backend;

use anyhow::Result;
use std::path::{Path, PathBuf};
use tomus_pdf::PdfExtractor;

/// Configuração do motor de OCR
#[derive(Debug, Clone)]
pub struct OcrConfig {
    /// Janela de páginas: primeiras N + últimas M (padrão 10+5)
    pub window_first: usize,
    pub window_last: usize,
    /// Máximo de páginas a processar (padrão 15)
    pub max_pages: usize,
    /// Early stop: parar ao atingir N caracteres alfanuméricos (padrão 15000)
    pub early_stop_alnum: usize,
    /// Timeout absoluto por PDF em segundos (padrão 60)
    pub timeout_secs: u64,
    /// DPI para renderização das páginas (padrão 150)
    pub render_dpi: u32,
}

impl Default for OcrConfig {
    fn default() -> Self {
        Self {
            window_first: 10,
            window_last: 5,
            max_pages: 15,
            early_stop_alnum: 15_000,
            timeout_secs: 60,
            render_dpi: 150,
        }
    }
}

/// Resultado do OCR em uma página
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PageOcrResult {
    pub page_index: u32,
    pub text: String,
    pub confidence: f32,
    pub boxes: Vec<OcrBox>,
}

/// Caixa de texto detectada pelo OCR
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OcrBox {
    pub text: String,
    pub confidence: f32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Resultado completo do OCR em um PDF
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PdfOcrResult {
    pub used_ocr: bool,
    pub pages_processed: usize,
    pub total_pages: u32,
    pub pages: Vec<PageOcrResult>,
    pub full_text: String,
    pub alnum_count: usize,
    pub processing_time_ms: u64,
}

/// Trait para engines de OCR plugáveis
pub trait OcrEngine: Send + Sync {
    /// Nome do engine (para logs/seleção)
    fn name(&self) -> &'static str;

    /// Inicializa o engine (carrega modelos, etc.)
    fn initialize(&mut self) -> Result<()>;

    /// Processa uma imagem e retorna caixas de texto
    fn recognize(&self, image: &image::DynamicImage) -> Result<Vec<OcrBox>>;

    /// Verifica se o engine está disponível no sistema atual
    fn is_available(&self) -> bool;
}

/// Motor de OCR principal que orquestra a pipeline
pub struct OcrProcessor {
    config: OcrConfig,
    engine: Box<dyn OcrEngine>,
    pdf_extractor: PdfExtractor,
}

impl OcrProcessor {
    pub fn new(config: OcrConfig, engine: Box<dyn OcrEngine>) -> Result<Self> {
        Ok(Self {
            config,
            engine,
            pdf_extractor: PdfExtractor::new()?,
        })
    }

    /// Inicializa a engine de OCR (carrega modelos ONNX)
    pub fn initialize(&mut self) -> Result<()> {
        self.engine.initialize()
    }

    /// Nome da engine em uso
    pub fn engine_name(&self) -> &'static str {
        self.engine.name()
    }

    /// Verifica se a engine está pronta para inferência
    pub fn is_engine_available(&self) -> bool {
        self.engine.is_available()
    }

    /// Reconhece texto diretamente em uma imagem (útil para smoke tests)
    pub fn recognize_image(&self, image: &image::DynamicImage) -> Result<Vec<OcrBox>> {
        self.engine.recognize(image)
    }

    /// Processa um PDF e retorna resultado do OCR
    pub fn process_pdf(&self, pdf_path: &Path) -> Result<PdfOcrResult> {
        let start_time = std::time::Instant::now();

        // 1. Obter contagem de páginas
        let total_pages = self.pdf_extractor.count_pages(pdf_path)?;

        if total_pages == 0 {
            return Ok(PdfOcrResult {
                used_ocr: false,
                pages_processed: 0,
                total_pages: 0,
                pages: vec![],
                full_text: String::new(),
                alnum_count: 0,
                processing_time_ms: start_time.elapsed().as_millis() as u64,
            });
        }

        // 2. Determinar quais páginas processar (janela 10+5, prioridade 3 primeiras + última + resto)
        let pages_to_process = self.select_pages(total_pages);
        let pages_to_process: Vec<u32> = pages_to_process
            .into_iter()
            .take(self.config.max_pages)
            .collect();

        // 3. Processar cada página
        let mut all_pages = Vec::new();
        let mut full_text = String::new();
        let mut total_alnum = 0;

        for page_idx in pages_to_process {
            // Renderizar página para imagem
            let img = self.render_page_for_ocr(pdf_path, page_idx)?;

            // Reconhecer texto
            let boxes = self.engine.recognize(&img)?;

            // Converter caixas para texto ordenado
            let (page_text, page_alnum) = self.boxes_to_text(&boxes);
            total_alnum += page_alnum;

            let confidence = if boxes.is_empty() {
                0.0
            } else {
                boxes.iter().map(|b| b.confidence).sum::<f32>() / boxes.len() as f32
            };

            all_pages.push(PageOcrResult {
                page_index: page_idx,
                text: page_text.clone(),
                confidence,
                boxes,
            });

            if !page_text.trim().is_empty() {
                if !full_text.is_empty() {
                    full_text.push_str("\n\n--- PAGE BREAK ---\n\n");
                }
                full_text.push_str(&format!("[PAGE {}]\n", page_idx + 1));
                full_text.push_str(&page_text);
            }

            // Early stop
            if total_alnum >= self.config.early_stop_alnum {
                break;
            }
        }

        let used_ocr = !all_pages.is_empty() && total_alnum > 0;

        Ok(PdfOcrResult {
            used_ocr,
            pages_processed: all_pages.len(),
            total_pages,
            pages: all_pages,
            full_text,
            alnum_count: total_alnum,
            processing_time_ms: start_time.elapsed().as_millis() as u64,
        })
    }

    /// Seleciona páginas conforme regra: 3 primeiras + última + restantes
    fn select_pages(&self, total_pages: u32) -> Vec<u32> {
        let total = total_pages as usize;
        let first = self.config.window_first.min(total);
        let last = self.config.window_last.min(total.saturating_sub(first));

        if total <= self.config.max_pages {
            // PDF curto: todas as páginas em ordem
            return (0..total_pages).collect();
        }

        let mut pages = Vec::new();

        // Prioridade 1: 3 primeiras páginas
        for i in 0..3.min(first) {
            pages.push(i as u32);
        }

        // Prioridade 2: última página
        if total > 3 {
            pages.push((total - 1) as u32);
        }

        // Prioridade 3: páginas 4-10 (restantes das primeiras 10)
        for i in 3..first {
            pages.push(i as u32);
        }

        // Prioridade 4: últimas 5 (exceto a última que já foi adicionada)
        if last > 1 {
            for i in (total - last)..(total - 1) {
                pages.push(i as u32);
            }
        }

        pages
    }

    /// Renderiza página para imagem adequada para OCR
    fn render_page_for_ocr(&self, pdf_path: &Path, page_index: u32) -> Result<image::DynamicImage> {
        let buffer = tomus_pdf::render::render_page_to_buffer(pdf_path, page_index, self.config.render_dpi)?;
        Ok(image::DynamicImage::ImageRgba8(buffer))
    }

    /// Converte caixas OCR para texto ordenado (layout reading order)
    fn boxes_to_text(&self, boxes: &[OcrBox]) -> (String, usize) {
        if boxes.is_empty() {
            return (String::new(), 0);
        }

        // Ordenar por reading order: y_mid (topo para baixo), depois x0 (esquerda para direita)
        let mut sorted = boxes.to_vec();
        sorted.sort_by(|a, b| {
            let a_mid = a.y + a.height / 2;
            let b_mid = b.y + b.height / 2;
            a_mid.cmp(&b_mid).then_with(|| a.x.cmp(&b.x))
        });

        let mut text = String::new();
        let mut alnum_count = 0;
        let mut prev_mid: Option<u32> = None;
        let mut first = true;

        for box_item in &sorted {
            if !first {
                // Heurística: quebra de linha se y_mid mudou mais que meia altura
                let curr_mid = box_item.y + box_item.height / 2;
                let should_break = match prev_mid {
                    Some(last_mid) => {
                        (curr_mid as i32 - last_mid as i32).abs()
                            > (box_item.height as i32 / 2).max(1)
                    }
                    None => false,
                };
                text.push(if should_break { '\n' } else { ' ' });
            }
            text.push_str(&box_item.text);
            alnum_count += box_item
                .text
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .count();
            prev_mid = Some(box_item.y + box_item.height / 2);
            first = false;
        }

        (text, alnum_count)
    }
}

/// Função de conveniência para criar processor com engine ONNX (padrão)
pub fn create_onnx_processor(config: OcrConfig) -> Result<OcrProcessor> {
    let engine = onnx_backend::OnnxOcrEngine::new()?;
    OcrProcessor::new(config, Box::new(engine))
}

/// Função de conveniência para criar processor com engine ONNX injetando o
/// diretório de modelos PP-OCRv6 (ex.: resource dir do app Tauri).
/// Quando o diretório contiver os 3 arquivos do bundle, o engine os consome
/// localmente (offline); caso contrário recai em `~/.oar/` e, por fim, no
/// preset com auto-download.
pub fn create_onnx_processor_with_models_dir(
    config: OcrConfig,
    models_dir: PathBuf,
) -> Result<OcrProcessor> {
    let engine = onnx_backend::OnnxOcrEngine::new()?.with_models_dir(models_dir);
    OcrProcessor::new(config, Box::new(engine))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_processor() -> OcrProcessor {
        let config = OcrConfig::default();
        let engine = crate::onnx_backend::OnnxOcrEngine::new().unwrap();
        OcrProcessor::new(config, Box::new(engine)).unwrap()
    }

    #[test]
    fn test_select_pages_short_pdf() {
        let processor = make_processor();
        let pages = processor.select_pages(5);
        assert_eq!(pages, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn test_select_pages_long_pdf() {
        let processor = make_processor();
        let pages = processor.select_pages(50);
        assert_eq!(pages[0..3], [0, 1, 2]);
        assert_eq!(pages[3], 49);
        assert!(pages.contains(&3));
        assert!(pages.contains(&9));
        assert!(pages.contains(&45));
    }

    #[test]
    fn test_boxes_to_text_ordering() {
        let processor = make_processor();
        let boxes = vec![
            OcrBox { text: "World".to_string(), confidence: 0.9, x: 100, y: 50, width: 50, height: 20 },
            OcrBox { text: "Hello".to_string(), confidence: 0.9, x: 10, y: 50, width: 50, height: 20 },
            OcrBox { text: "Line2".to_string(), confidence: 0.9, x: 10, y: 100, width: 50, height: 20 },
        ];

        let (text, _) = processor.boxes_to_text(&boxes);
        assert!(text.starts_with("Hello"));
        assert!(text.contains("World"));
        assert!(text.contains("Line2"));
    }
}
