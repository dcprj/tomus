//! Renderização de páginas PDF para bitmap/PNG via `pdfium-render`
//!
//! Implementa:
//! - Renderização a 150 DPI padrão
//! - Redução automática para 120 DPI quando a maior dimensão exceder 4000 px
//! - Saída em PNG

use anyhow::{Context, Result};
use image::{ImageBuffer, Rgba};
use pdfium_bundled::{bind_pdfium_silent, pdfium_render::prelude::*};
use std::path::Path;

/// Renderiza uma página específica para PNG
pub fn render_page_to_png(path: &Path, page_index: u32, dpi: u32, output_path: &Path) -> Result<()> {
    let pdfium = bind_pdfium_silent()?;
    let document = pdfium.load_pdf_from_file(path, None)?;

    let page = document
        .pages()
        .get(page_index as i32)
        .context(format!("Page index {} out of bounds", page_index))?;

    // Get page dimensions in points (1/72 inch)
    let page_width_pt = page.width().value;
    let page_height_pt = page.height().value;

    // Calculate effective DPI (auto-reduce to 120 if dimension > 4000px)
    let max_dimension_px = 4000;
    let max_pt = page_width_pt.max(page_height_pt);
    let max_px_at_dpi = (max_pt / 72.0) * dpi as f32;
    let effective_dpi = if max_px_at_dpi > max_dimension_px as f32 {
        120
    } else {
        dpi
    };

    // Calculate render dimensions
    let scale = effective_dpi as f32 / 72.0;
    let width_px = (page_width_pt * scale).ceil() as i32;
    let height_px = (page_height_pt * scale).ceil() as i32;

    // Render page to bitmap
    let config = PdfRenderConfig::new()
        .set_target_width(width_px)
        .set_target_height(height_px);

    let bitmap = page
        .render_with_config(&config)
        .context("Failed to render page")?;

    // Convert bitmap to image buffer using as_rgba_bytes
    let rgba_bytes = bitmap.as_rgba_bytes();
    let width = bitmap.width() as u32;
    let height = bitmap.height() as u32;

    let img_buffer = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, rgba_bytes)
        .context("Failed to create image buffer from bitmap")?;

    // Save as PNG
    img_buffer.save(output_path).context("Failed to save PNG")?;

    Ok(())
}

/// Renderiza uma página e retorna o buffer de imagem em memória
pub fn render_page_to_buffer(path: &Path, page_index: u32, dpi: u32) -> Result<ImageBuffer<Rgba<u8>, Vec<u8>>> {
    let pdfium = bind_pdfium_silent()?;
    let document = pdfium.load_pdf_from_file(path, None)?;

    let page = document
        .pages()
        .get(page_index as i32)
        .context(format!("Page index {} out of bounds", page_index))?;

    let page_width_pt = page.width().value;
    let page_height_pt = page.height().value;

    let max_dimension_px = 4000;
    let max_pt = page_width_pt.max(page_height_pt);
    let max_px_at_dpi = (max_pt / 72.0) * dpi as f32;
    let effective_dpi = if max_px_at_dpi > max_dimension_px as f32 {
        120
    } else {
        dpi
    };

    let scale = effective_dpi as f32 / 72.0;
    let width_px = (page_width_pt * scale).ceil() as i32;
    let height_px = (page_height_pt * scale).ceil() as i32;

    let config = PdfRenderConfig::new()
        .set_target_width(width_px)
        .set_target_height(height_px);

    let bitmap = page
        .render_with_config(&config)
        .context("Failed to render page")?;

    let rgba_bytes = bitmap.as_rgba_bytes();
    let width = bitmap.width() as u32;
    let height = bitmap.height() as u32;

    let img_buffer = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, rgba_bytes)
        .context("Failed to create image buffer from bitmap")?;

    Ok(img_buffer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    // Testes de integração reais precisariam de arquivos PDF de teste
}