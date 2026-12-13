//! Teste de extração e renderização de PDF usando tomus-pdf

use anyhow::Result;
use std::path::Path;
use tomus_pdf::{PdfExtractor, RenderConfig};

fn main() -> Result<()> {
    let pdf_path = Path::new("/tmp/tomus_test/test.pdf");
    
    if !pdf_path.exists() {
        eprintln!("PDF de teste não encontrado em: {}", pdf_path.display());
        eprintln!("Execute: curl -L -o /tmp/tomus_test/test.pdf 'https://www.adobe.com/support/products/enterprise/knowledgecenter/media/c4611_sample_explain.pdf'");
        std::process::exit(1);
    }

    println!("=== Teste tomus-pdf ===");
    println!("PDF: {}", pdf_path.display());
    println!("Tamanho do arquivo: {} bytes", std::fs::metadata(pdf_path)?.len());

    let extractor = PdfExtractor::new()?;

    // 1. Metadados
    println!("\n--- Metadados ---");
    let metadata = extractor.extract_metadata(pdf_path)?;
    println!("Título: {:?}", metadata.title);
    println!("Autor: {:?}", metadata.author);
    println!("Assunto: {:?}", metadata.subject);
    println!("Criador: {:?}", metadata.creator);
    println!("Produtor: {:?}", metadata.producer);
    println!("Data de criação: {:?}", metadata.creation_date);
    println!("Data de modificação: {:?}", metadata.modification_date);
    println!("Páginas: {}", metadata.page_count);
    println!("Tamanho do arquivo: {}", metadata.file_size);
    println!("Linearizado: {}", metadata.is_linearized);
    println!("Versão PDF: {}", metadata.pdf_version);

    // 2. Contagem de páginas
    println!("\n--- Contagem de páginas ---");
    let page_count = extractor.count_pages(pdf_path)?;
    println!("Total de páginas: {}", page_count);

    // 3. Extração de texto (janela 10+5)
    println!("\n--- Extração de texto (janela 10+5) ---");
    let start = std::time::Instant::now();
    let text = extractor.extract_text_window(pdf_path)?;
    let elapsed = start.elapsed();
    println!("Tempo de extração: {:.2?}", elapsed);
    println!("Caracteres extraídos: {}", text.len());
    println!("Primeiros 500 chars:\n{}", &text[..text.len().min(500)]);

    // 4. Renderização de página
    println!("\n--- Renderização de página (150 DPI) ---");
    let output_dir = Path::new("/tmp/tomus_test/output");
    std::fs::create_dir_all(output_dir)?;
    
    let render_config = RenderConfig::default();
    
    for page_idx in 0..page_count.min(3) {
        let output_path = output_dir.join(format!("page_{}.png", page_idx + 1));
        let start = std::time::Instant::now();
        extractor.render_page_to_png(pdf_path, page_idx, render_config.dpi, &output_path)?;
        let elapsed = start.elapsed();
        println!("Página {} renderizada em {:.2?} -> {}", page_idx + 1, elapsed, output_path.display());
    }

    // 5. Verificar tamanho da libpdfium
    println!("\n--- Informações da libpdfium ---");
    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(|| std::env::temp_dir())
        .join("pdfium-bundled")
        .join("pdfium-8066");
    let lib_path = cache_dir.join("libpdfium.dylib");
    if lib_path.exists() {
        let size = std::fs::metadata(&lib_path)?.len();
        println!("libpdfium.dylib: {} ({} MB)", lib_path.display(), size as f64 / 1_048_576.0);
    } else {
        println!("libpdfium.dylib não encontrada em: {}", lib_path.display());
    }

    println!("\n✅ Teste tomus-pdf concluído com sucesso!");
    Ok(())
}