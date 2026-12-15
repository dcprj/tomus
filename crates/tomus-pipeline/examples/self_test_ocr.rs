//! Auto-teste headless de OCR (equivalente a `--self-test-ocr` do Python).
//!
//! Gera um PDF sintetico 100% imagem (sem texto nativo) com o texto
//! "TOMUS OCR SMOKE CHECK 2026", renderizado como imagem, e verifica que o
//! OCR reconhece "TOMUS" e "2026" com `used_ocr = true`.
//!
//! Uso:
//!   cargo run -p tomus-pipeline --example self_test_ocr          # autogerado
//!   cargo run -p tomus-pipeline --example self_test_ocr <pdf>    # PDF existente

use std::path::Path;
use tomus_ocr::OcrConfig;
use tomus_pdf::PdfExtractor;

const TEXTO_SMOKE: &str = "TOMUS OCR SMOKE CHECK 2026";

/// Desenha texto em uma imagem RGB usando uma fonte bitmap 5x7 simples.
fn desenhar_texto_5x7(
    largura: u32,
    altura: u32,
    texto: &str,
    margin_x: u32,
    margin_y: u32,
) -> image::RgbImage {
    let mut img = image::RgbImage::from_pixel(largura, altura, image::Rgb([255, 255, 255]));

    // Fonte bitmap 5x7 (maiusculos, espaco, digitos).
    let fonte: &[(&str, &[u8; 7])] = &[
        (" ", &[0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000]),
        ("T", &[0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100]),
        ("O", &[0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
        ("M", &[0b10001, 0b11011, 0b10101, 0b10001, 0b10001, 0b10001, 0b10001]),
        ("U", &[0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
        ("S", &[0b01110, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110]),
        ("C", &[0b01110, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01110]),
        ("K", &[0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001]),
        ("E", &[0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111]),
        ("H", &[0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001]),
        ("A", &[0b00100, 0b01010, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001]),
        ("0", &[0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110]),
        ("1", &[0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110]),
        ("2", &[0b01110, 0b00001, 0b00001, 0b01110, 0b10000, 0b10000, 0b11111]),
        ("6", &[0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110]),
        ("4", &[0b00100, 0b01100, 0b10100, 0b10010, 0b11111, 0b00100, 0b00100]),
        ("3", &[0b01110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b01110]),
    ];

    let mut x = margin_x;
    for ch in texto.chars() {
        if let Some((_, bits)) = fonte.iter().find(|(c, _)| c.chars().next() == Some(ch)) {
            for (y, linha) in bits.iter().enumerate() {
                for bit in 0..5 {
                    if linha & (1 << (4 - bit)) != 0 {
                        let px = x + bit;
                        let py = margin_y + y as u32;
                        if px < largura && py < altura {
                            img.put_pixel(px, py, image::Rgb([0, 0, 0]));
                        }
                    }
                }
            }
            x += 7; // avanço entre caracteres
        }
    }
    img
}

/// Gera um PDF minimo (100% imagem, sem texto nativo) contendo `texto`
/// renderizado como imagem (dados RGB raw, sem filtro de compressao).
fn gerar_pdf_sintetico(texto: &str, caminho: &Path) -> anyhow::Result<()> {
    let scale = 4u32;
    let char_w = 7u32;
    let char_h = 7u32;
    let margem = 20u32 * scale;
    let largura = (texto.len() as u32 * char_w + 2) * scale + margem * 2;
    let altura = char_h * scale + margem * 2;

    let img = desenhar_texto_5x7(largura, altura, texto, margem, margem);

    // Dados RGB raw (sem compressao) para o XObject de imagem do PDF.
    let mut buf_rgb = Vec::with_capacity((largura * altura * 3) as usize);
    for pixel in img.pixels() {
        let [r, g, b] = pixel.0;
        buf_rgb.push(r);
        buf_rgb.push(g);
        buf_rgb.push(b);
    }

    let largura_pt = 612.0;
    let altura_pt = 792.0;
    let img_w = largura as f64 / 72.0;
    let img_h = altura as f64 / 72.0;
    let x0 = (largura_pt - img_w) / 2.0;
    let y0 = (altura_pt - img_h) / 2.0;

    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n");

    // Objeto 1: Catalog
    let off1 = pdf.len();
    pdf.extend_from_slice(b"1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n");
    // Objeto 2: Pages
    let off2 = pdf.len();
    pdf.extend_from_slice(b"2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n");
    // Objeto 3: Page
    let off3 = pdf.len();
    pdf.extend_from_slice(
        format!(
            "3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 {} {}]/Resources<</XObject<</Im1 4 0 R>>>>/Contents 5 0 R>>endobj\n",
            largura_pt, altura_pt
        )
        .as_bytes(),
    );
    // Objeto 4: Image XObject (dados RGB raw, sem filtro de compressao)
    let off4 = pdf.len();
    pdf.extend_from_slice(
        format!(
            "4 0 obj<</Type/XObject/Subtype/Image/Width {}/Height {}/ColorSpace/DeviceRGB/BitsPerComponent 8/Length {}>>stream\n",
            largura, altura, buf_rgb.len()
        )
        .as_bytes(),
    );
    pdf.extend_from_slice(&buf_rgb);
    pdf.extend_from_slice(b"\nendstream endobj\n");
    // Objeto 5: Content stream (desenhar a imagem na pagina)
    let conteudo = format!(
        "q {} 0 0 {} {} {} cm /Im1 Do Q\n",
        img_w, img_h, x0, y0
    );
    let off5 = pdf.len();
    pdf.extend_from_slice(
        format!("5 0 obj<</Length {}>>stream\n{}endstream endobj\n", conteudo.len(), conteudo).as_bytes(),
    );

    // xref
    let off_xref = pdf.len();
    pdf.extend_from_slice(b"xref 0 6\n");
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    pdf.extend_from_slice(format!("{:010} 00000 n \n", off1).as_bytes());
    pdf.extend_from_slice(format!("{:010} 00000 n \n", off2).as_bytes());
    pdf.extend_from_slice(format!("{:010} 00000 n \n", off3).as_bytes());
    pdf.extend_from_slice(format!("{:010} 00000 n \n", off4).as_bytes());
    pdf.extend_from_slice(format!("{:010} 00000 n \n", off5).as_bytes());
    pdf.extend_from_slice(b"trailer<</Size 6/Root 1 0 R>>\n");
    pdf.extend_from_slice(format!("startxref\n{}\n%%EOF\n", off_xref).as_bytes());

    std::fs::write(caminho, &pdf)?;
    Ok(())
}

/// Executa o auto-teste de OCR.
fn run_self_test_ocr(pdf_path: Option<&Path>) -> i32 {
    let tmp_dir = tempfile::TempDir::new().unwrap();
    let caminho = match pdf_path {
        Some(p) => p.to_path_buf(),
        None => {
            let c = tmp_dir.path().join("smoke_check.pdf");
            gerar_pdf_sintetico(TEXTO_SMOKE, &c).expect("gerar PDF sintetico");
            c
        }
    };

    // Extrair informacoes do PDF.
    let extractor = match PdfExtractor::new() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("FALHA: nao foi possivel inicializar o extrator de PDF: {e}");
            return 1;
        }
    };
    let total_pages = match extractor.count_pages(&caminho) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("FALHA: nao foi possivel contar paginas: {e}");
            return 1;
        }
    };
    println!("INFO: PDF tem {} pagina(s)", total_pages);

    if total_pages == 0 {
        eprintln!("FALHA: PDF sem paginas");
        return 1;
    }

    // Rodar OCR.
    let config = OcrConfig::default();
    let mut engine = tomus_ocr::create_onnx_processor(config).expect("criar OCR processor");
    if let Err(e) = engine.initialize() {
        eprintln!("FALHA: nao foi possivel inicializar o OCR: {e}");
        return 1;
    }

    let resultado = match engine.process_pdf(&caminho) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("FALHA: OCR retornou erro: {e}");
            return 1;
        }
    };

    println!("INFO: OCR used_ocr={}, pages_processed={}, alnum_count={}", resultado.used_ocr, resultado.pages_processed, resultado.alnum_count);

    if !resultado.used_ocr {
        eprintln!("FALHA: used_ocr deveria ser true");
        return 1;
    }

    let texto = &resultado.full_text;
    let upper = texto.to_uppercase();
    println!("INFO: texto OCR extraido: {:?}", texto);

    let tem_tomus = upper.contains("TOMUS");
    let tem_2026 = upper.contains("2026");

    if !tem_tomus || !tem_2026 {
        eprintln!(
            "FALHA: OCR nao reconheceu TOMUS/2026 (tem_tomus={}, tem_2026={})",
            tem_tomus, tem_2026
        );
        return 1;
    }

    println!("OK: self-test OCR passou (TOMUS/2026 reconhecido, used_ocr=true)");
    0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pdf = args.get(1).map(Path::new);
    std::process::exit(run_self_test_ocr(pdf));
}
