fn main() {
    tauri_build::build();

    // Copiar binários nativos e modelos PP-OCR para o diretório de recursos do bundle,
    // quando disponíveis no ambiente de build.
    use std::fs;
    use std::path::PathBuf;

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_else(|_| "target".to_string()));
    let resources_dir = out_dir.join("resources");
    let _ = fs::create_dir_all(&resources_dir);

    // libpdfium: tentar copiar do cache do sistema ou do diretório resources do src-tauri
    let pdfium_candidates = [
        PathBuf::from(std::env::var("HOME").unwrap_or_default())
            .join(".cache/pdfium-bundled/libpdfium-8179.dylib"),
        PathBuf::from(std::env::var("HOME").unwrap_or_default())
            .join(".cache/pdfium-bundled/pdfium-8066/libpdfium.dylib"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/libpdfium.dylib"),
    ];

    for candidate in &pdfium_candidates {
        if candidate.exists() {
            let dest = resources_dir.join("libpdfium.dylib");
            let _ = fs::copy(candidate, &dest);
            println!("cargo:info=Copiado libpdfium de {:?} para {:?}", candidate, dest);
            break;
        }
    }

    // Modelos PP-OCRv6: copiar do ~/.oar/ (baixo pelo oar-ocr no primeiro uso),
    // para empacotamento offline sem download em producao.
    let ppocr_candidates = [
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".oar/models"),
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".oar"),
        PathBuf::from(std::env::var("HOME").unwrap_or_default())
            .join(".cache/oar-ocr/models"),
        PathBuf::from(std::env::var("HOME").unwrap_or_default())
            .join(".cache/rapidocr/models"),
    ];

    let ppocr_dest = resources_dir.join("ppocr");
    let _ = fs::create_dir_all(&ppocr_dest);

    for candidate in &ppocr_candidates {
        if candidate.exists() {
            if let Ok(entries) = fs::read_dir(candidate) {
                for entry in entries {
                    let entry = entry.unwrap();
                    let path = entry.path();
                    if path.extension().map(|e| e == "onnx").unwrap_or(false) {
                        let dest = ppocr_dest.join(path.file_name().unwrap());
                        let _ = fs::copy(&path, &dest);
                        println!(
                            "cargo:info=Copiado modelo PP-OCR {:?} para {:?}",
                            path,
                            dest
                        );
                    }
                }
            }
            break;
        }
    }
}
