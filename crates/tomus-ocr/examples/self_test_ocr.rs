//! Self-test real do OCR equivalente a `--self-test-ocr` do Python (FEAT-QA-03)
//!
//! Gera uma imagem sintetica com o texto "TOMUS OCR SMOKE CHECK 2026"
//! e verifica se o motor PP-OCRv6 reconhece "TOMUS" e "2026" com `used_ocr = true`.

use ab_glyph::{FontRef, PxScale};
use anyhow::Result;
use image::{DynamicImage, Rgb, RgbImage};
use imageproc::drawing::draw_text_mut;
use tomus_ocr::{create_onnx_processor, OcrConfig};

fn main() -> Result<()> {
    println!("=== TOMUS OCR SMOKE TEST (Fase 0 - PP-OCRv6 real) ===");

    // 1. Gerar imagem sintetica: fundo branco, texto preto grande
    let mut img = RgbImage::from_fn(1200, 400, |_, _| Rgb([255u8, 255, 255]));

    // Fonte embutida (DejaVu Sans) via ab_glyph
    let font_data: &[u8] = include_bytes!("../../../assets/DejaVuSans.ttf");
    let font = FontRef::try_from_slice(font_data).expect("fonte embutida invalida");

    let text = "TOMUS OCR SMOKE CHECK 2026";
    let scale: PxScale = 64.0.into();
    let color = Rgb([0u8, 0, 0]);

    // Centralizar texto aproximado
    let text_width = (text.len() as f32 * 38.0) as i32;
    let x = (img.width() as i32 - text_width) / 2;
    let y = (img.height() as i32 - 64) / 2;

    draw_text_mut(&mut img, color, x, y, scale, &font, text);

    let img_path = std::env::temp_dir().join("tomus_smoke_test.png");
    img.save(&img_path)?;
    println!("Imagem de teste gerada: {}", img_path.display());

    // 2. Inicializar engine OCR real (baixa modelos PP-OCRv6 no primeiro uso)
    println!("Inicializando PP-OCRv6 (download de modelos no 1o uso)...");
    let mut processor = create_onnx_processor(OcrConfig::default())?;
    processor.initialize()?;
    println!("Engine ativa: {}", processor.engine_name());

    // 3. Reconhecer texto diretamente na imagem
    let dyn_image = DynamicImage::ImageRgb8(img);
    let boxes = processor.recognize_image(&dyn_image)?;

    println!("\n--- Resultados do OCR ---");
    println!("Caixas detectadas: {}", boxes.len());
    let mut full_text = String::new();
    for (i, b) in boxes.iter().enumerate() {
        println!(
            "  [{}]: '{}' (conf: {:.2}, {}x{} @ {},{})",
            i, b.text, b.confidence, b.width, b.height, b.x, b.y
        );
        if !full_text.is_empty() {
            full_text.push(' ');
        }
        full_text.push_str(&b.text);
    }

    // 4. Verificar reconhecimento
    let found_tomus = full_text.to_uppercase().contains("TOMUS");
    let found_2026 = full_text.contains("2026");

    println!("\n--- Verificacao do Smoke Check ---");
    println!("Texto completo: '{}'", full_text);
    println!("Contem 'TOMUS': {}", if found_tomus { "OK" } else { "FALHOU" });
    println!("Contem '2026': {}", if found_2026 { "OK" } else { "FALHOU" });

    let success = found_tomus && found_2026;
    println!(
        "\n{}",
        if success {
            "SMOKE CHECK PASSOU - used_ocr = true (FEAT-QA-03 validado)"
        } else {
            "SMOKE CHECK FALHOU - texto esperado nao reconhecido"
        }
    );

    std::process::exit(if success { 0 } else { 1 });
}