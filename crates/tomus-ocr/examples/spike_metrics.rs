//! Metricas do Spike 2 (tomus-ocr / PP-OCRv6)
//!
//! Mede tempo por inferencia, quantidade de iteracoes e pico de RSS
//! em uma imagem sintetica. Resultado em formato legivel para o relatorio.

use ab_glyph::{FontRef, PxScale};
use anyhow::Result;
use image::{DynamicImage, Rgb, RgbImage};
use imageproc::drawing::draw_text_mut;
use std::time::Instant;
use tomus_ocr::{create_onnx_processor, OcrConfig};

/// Pico de RSS do processo em MB.
///
/// macOS/Linux: `getrusage(RUSAGE_SELF).ru_maxrss` (bytes em Unix).
/// Windows: `K32GetProcessMemoryInfo` (WorkingSetSize) via janelas Win32 —
/// nesta fase retorna 0.0 com aviso (métrica alternativa na Fase 2).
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
    // Placeholder: métrica de RAM no Windows entra via psapi na Fase 2.
    0.0
}

#[cfg(not(any(unix, windows)))]
fn peak_rss_mb() -> f64 {
    0.0
}

fn main() -> Result<()> {
    println!("=== TOMUS OCR SPIKE METRICS (PP-OCRv6 small) ===");

    // Imagem sintetica
    let mut img = RgbImage::from_fn(1200, 400, |_, _| Rgb([255u8, 255, 255]));
    let font_data: &[u8] = include_bytes!("../../../assets/DejaVuSans.ttf");
    let font = FontRef::try_from_slice(font_data).expect("fonte invalida");
    let text = "TOMUS OCR SMOKE CHECK 2026";
    let text_width = (text.len() as f32 * 38.0) as i32;
    let scale: PxScale = 64.0.into();
    let (w, h) = (img.width() as i32, img.height() as i32);
    draw_text_mut(
        &mut img,
        Rgb([0u8, 0, 0]),
        (w - text_width) / 2,
        (h - 64) / 2,
        scale,
        &font,
        text,
    );

    // Init
    let t0 = Instant::now();
    let mut processor = create_onnx_processor(OcrConfig::default())?;
    processor.initialize()?;
    let init_ms = t0.elapsed().as_millis();
    println!("Inicializacao (build da sessao ONNX): {} ms", init_ms);

    let dyn_image = DynamicImage::ImageRgb8(img.clone());

    // Warm-up
    let _ = processor.recognize_image(&dyn_image)?;

    // N iteracoes para media
    let n = 5;
    let mut tempos: Vec<u128> = Vec::with_capacity(n);
    for i in 0..n {
        let t = Instant::now();
        let boxes = processor.recognize_image(&dyn_image)?;
        let ms = t.elapsed().as_millis();
        tempos.push(ms);
        println!("Iteracao {}: {} ms ({} regioes)", i + 1, ms, boxes.len());
    }

    let media = tempos.iter().sum::<u128>() as f64 / n as f64;
    println!("\n--- Metricas ---");
    println!("Tempo medio por pagina: {:.1} ms", media);
    println!("Pico de RSS: {:.1} MB", peak_rss_mb());

    // Tamanho dos modelos
    let oar_dir = dirs::home_dir().unwrap().join(".oar");
    let mut total_mb = 0.0;
    for name in [
        "pp-ocrv6_small_det.onnx",
        "pp-ocrv6_small_rec.onnx",
        "ppocrv6_dict.txt",
    ] {
        let p = oar_dir.join(name);
        if let Ok(meta) = std::fs::metadata(&p) {
            let mb = meta.len() as f64 / (1024.0 * 1024.0);
            total_mb += mb;
            println!("Modelo {}: {:.1} MB", name, mb);
        }
    }
    println!("Peso total modelos (onnx + dict): {:.1} MB", total_mb);

    // Tamanho do onnxruntime
    let ort_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("libonnxruntime.dylib")))
        .filter(|p| p.exists());
    if let Some(p) = ort_path {
        if let Ok(meta) = std::fs::metadata(&p) {
            println!("onnxruntime.dylib: {:.1} MB", meta.len() as f64 / (1024.0 * 1024.0));
        }
    }

    Ok(())
}