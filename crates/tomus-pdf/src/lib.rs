//! `tomus-pdf` — Extração nativa de PDF, renderização de páginas e identificadores
//!
//! Este crate fornece:
//! - Extração de metadados, contagem de páginas e texto (janela 10+5) via `pdfium-render`
//! - Renderização de páginas para bitmap/PNG a 150 DPI (redução automática para 120 DPI se > 4000 px)
//! - Identificadores: DOI, ISBN-10/13, ISSN, blacklists, detecção CIP

pub mod native;
pub mod render;
pub mod identifiers;

use anyhow::Result;
use std::path::Path;

/// Estrutura principal para extração de PDF
pub struct PdfExtractor {
    // pdfium document handle will be stored here
}

impl PdfExtractor {
    /// Cria um novo extrator
    pub fn new() -> Result<Self> {
        // pdfium-render initializes the library on first use
        Ok(Self {})
    }

    /// Extrai metadados básicos do PDF
    pub fn extract_metadata(&self, path: &Path) -> Result<PdfMetadata> {
        native::extract_metadata(path)
    }

    /// Extrai texto usando a janela 10+5 (primeiras 10 + últimas 5 páginas, sem duplicar em PDFs curtos)
    pub fn extract_text_window(&self, path: &Path) -> Result<String> {
        native::extract_text_window(path)
    }

    /// Conta o número total de páginas
    pub fn count_pages(&self, path: &Path) -> Result<u32> {
        native::count_pages(path)
    }

    /// Renderiza uma página específica para PNG
    pub fn render_page_to_png(&self, path: &Path, page_index: u32, dpi: u32, output_path: &Path) -> Result<()> {
        render::render_page_to_png(path, page_index, dpi, output_path)
    }
}

impl Default for PdfExtractor {
    fn default() -> Self {
        Self::new().expect("Failed to initialize PdfExtractor")
    }
}

/// Metadados extraídos do PDF
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PdfMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub creator: Option<String>,
    pub producer: Option<String>,
    pub creation_date: Option<String>,
    pub modification_date: Option<String>,
    pub page_count: u32,
    pub file_size: u64,
    pub is_linearized: bool,
    pub pdf_version: String,
}

/// Configuração de renderização
#[derive(Debug, Clone, Copy)]
pub struct RenderConfig {
    pub dpi: u32,
    pub max_dimension: u32,
}

impl Default for RenderConfig {
    fn default() -> Self {
        Self {
            dpi: 150,
            max_dimension: 4000,
        }
    }
}

impl RenderConfig {
    /// Calcula o DPI efetivo baseado na dimensão máxima
    pub fn effective_dpi(&self, page_width_pt: f32, page_height_pt: f32) -> u32 {
        let max_pt = page_width_pt.max(page_height_pt);
        let max_px_at_dpi = (max_pt / 72.0) * self.dpi as f32;
        if max_px_at_dpi > self.max_dimension as f32 {
            // Reduz para 120 DPI se exceder 4000 px
            120
        } else {
            self.dpi
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_render_config_effective_dpi() {
        let config = RenderConfig::default();

        // Página A4 (595 x 842 pts) a 150 DPI = 1240 x 1754 px — OK
        assert_eq!(config.effective_dpi(595.0, 842.0), 150);

        // Página muito grande que excede 4000 px a 150 DPI
        // 4000 px / 150 DPI * 72 = 1920 pts
        assert_eq!(config.effective_dpi(2000.0, 2000.0), 120);
    }
}