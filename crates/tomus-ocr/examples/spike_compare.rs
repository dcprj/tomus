//! Comparativo tomus-ocr (Rust/PP-OCRv6) vs RapidOCR (Python) em PDFs escaneados.
//!
//! Processa as primeiras paginas via pipeline real: render pdfium -> OCR.
//! Metricas: tempo por pagina, chars extraidos, qualidade textual, pico RSS.

use anyhow::Result;
use std::time::Instant;
use tomus_ocr::{create_onnx_processor, OcrConfig};

/// Pico de RSS do processo em MB.
///
/// Unix: `getrusage(RUSAGE_SELF).ru_maxrss`. Windows: placeholder 0.0
/// (métrica via psapi entra na Fase 2).
#[cfg(unix)]
fn peak_rss_mb() -> f64 {
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut usage);
        usage
    };
    usage.ru_maxrss as f64 / (1024.0 * 1024.0)
}

#[cfg(windows)]
fn peak_rss_mb() -> f64 {
    0.0
}

#[cfg(not(any(unix, windows)))]
fn peak_rss_mb() -> f64 {
    0.0
}

fn process_pdf(pdf_path: &str, max_pages: u32) -> Result<()> {
    println!("\n=== tomus-ocr (Rust/PP-OCRv6) ===");
    println!("PDF: {} (max {} paginas)", pdf_path, max_pages);

    let t_init = Instant::now();
    let mut processor = create_onnx_processor(OcrConfig::default())?;
    processor.initialize()?;
    let init_ms = t_init.elapsed().as_millis();
    println!("Inicializacao: {} ms", init_ms);

    let t0 = Instant::now();
    let result = processor.process_pdf(std::path::Path::new(pdf_path))?;
    let elapsed = t0.elapsed();

    println!(
        "Tempo total: {:.2}s ({:.0} ms/pagina)",
        elapsed.as_secs_f64(),
        elapsed.as_millis() as f64 / result.pages_processed.max(1) as f64
    );
    println!(
        "Total chars reconhecidos: {} (used_ocr={}, {} paginas)",
        result.alnum_count, result.used_ocr, result.pages_processed
    );

    // Primeiras paginas para avaliacao qualitativa
    for page in result.pages.iter().take(3) {
        println!(
            "--- pag {} (primeiros 200 chars) ---",
            page.page_index + 1
        );
        let preview: String = page.text.chars().take(200).collect();
        println!("{}", preview);
    }

    // Texto completo concatenado (primeiros 800 chars) para comparacao lado a lado
    println!("\n--- texto completo (800 chars) ---");
    let full: String = result.full_text.chars().take(800).collect();
    println!("{}", full);

    println!("\nPico RSS: {:.0} MB", peak_rss_mb());

    Ok(())
}

fn main() -> Result<()> {
    process_pdf("/tmp/tomus_test/scan_small.pdf", 6)?;
    process_pdf("/tmp/tomus_test/scan_big.pdf", 15)?;
    Ok(())
}