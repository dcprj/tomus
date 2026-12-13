//! Extração nativa de PDF via `pdfium-render` + `pdfium-bundled`
//!
//! Implementa:
//! - Extração de metadados
//! - Contagem de páginas
//! - Extração de texto com janela 10+5 (primeiras 10 + últimas 5, sem duplicar)

use anyhow::{Context, Result};
use pdfium_bundled::{bind_pdfium_silent, pdfium_render::prelude::*};
use std::path::Path;

/// Cria instância do Pdfium usando biblioteca embarcada (bundled, auto-download via pdfium-bundled).
fn create_pdfium() -> Result<Pdfium> {
    // pdfium-bundled auto-downloads the PDFium binary on first call
    Ok(bind_pdfium_silent()?)
}

/// Extrai metadados do PDF
pub fn extract_metadata(path: &Path) -> Result<super::PdfMetadata> {
    let pdfium = create_pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .context("Failed to load PDF file")?;

    let page_count = document.pages().len();
    let file_size = std::fs::metadata(path)?.len();

    // Extract document metadata - pdfium-render 0.9 API
    let metadata = document.metadata();
    
    let get_meta = |tag_type: PdfDocumentMetadataTagType| -> Option<String> {
        metadata.get(tag_type).map(|t| t.value().to_string())
    };

    Ok(super::PdfMetadata {
        title: get_meta(PdfDocumentMetadataTagType::Title),
        author: get_meta(PdfDocumentMetadataTagType::Author),
        subject: get_meta(PdfDocumentMetadataTagType::Subject),
        creator: get_meta(PdfDocumentMetadataTagType::Creator),
        producer: get_meta(PdfDocumentMetadataTagType::Producer),
        creation_date: get_meta(PdfDocumentMetadataTagType::CreationDate),
        modification_date: get_meta(PdfDocumentMetadataTagType::ModificationDate),
        page_count: page_count as u32,
        file_size,
        is_linearized: false, // is_linearized() not available in 0.9
        pdf_version: format!("{:?}", document.version()),
    })
}

/// Conta o número total de páginas
pub fn count_pages(path: &Path) -> Result<u32> {
    let pdfium = create_pdfium()?;
    let document = pdfium.load_pdf_from_file(path, None)?;
    Ok(document.pages().len() as u32)
}

/// Extrai texto usando a janela 10+5:
/// - Primeiras 10 páginas
/// - Últimas 5 páginas
/// - Sem duplicar páginas em PDFs com ≤ 15 páginas
pub fn extract_text_window(path: &Path) -> Result<String> {
    let pdfium = create_pdfium()?;
    let document = pdfium.load_pdf_from_file(path, None)?;
    let page_count = document.pages().len(); // i32 in 0.9

    if page_count == 0 {
        return Ok(String::new());
    }

    // Determina quais páginas extrair
    let pages_to_extract: Vec<i32> = if page_count <= 15 {
        // PDF curto: extrai todas as páginas (sem duplicar)
        (0..page_count).collect()
    } else {
        // PDF longo: primeiras 10 + últimas 5
        let mut pages = Vec::with_capacity(15);
        pages.extend(0..10);
        pages.extend((page_count - 5)..page_count);
        pages
    };

    let mut extracted_text = String::new();

    for page_idx in pages_to_extract {
        let page = document.pages().get(page_idx).context(format!("Failed to get page {}", page_idx))?;
        let text = page.text().context(format!("Failed to extract text from page {}", page_idx))?;
        let text_str = text.to_string();

        if !text_str.trim().is_empty() {
            if !extracted_text.is_empty() {
                extracted_text.push_str("\n\n--- PAGE BREAK ---\n\n");
            }
            extracted_text.push_str(&format!("[PAGE {}]\n", page_idx + 1));
            extracted_text.push_str(&text_str);
        }
    }

    Ok(extracted_text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    // Testes de integração reais precisariam de arquivos PDF de teste
    // Por enquanto, testes de compilação apenas
}