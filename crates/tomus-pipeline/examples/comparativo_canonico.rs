//! Comparativo canonico: Python v1.4.3 vs Rust v2.0 (Fase 4 M3, Parte 3).
//!
//! Roda o run_pipeline Rust com MockProvider sobre os 10 PDFs de
//! ~/pdfs_para_testes/pdfs_teste/ e imprime resultados para comparacao com
//! o equivalente Python (tools/comparativo_canonico.py).
//!
//! NOTA: o extrato nativo usa `extrator_mock` (texto fixo) porque o
//! pdfium-bundled 8066 esta quebrado neste ambiente (simbolo
//! FPDF_StructElement_GetRawType ausente). Portanto used_ocr sempre sera
//! false aqui, enquanto o Python detecta os 2 escaneados com used_ocr=true.
//! A classificacao (MockProvider) e deterministica e igual em ambos.

use std::path::Path;
use std::sync::Arc;
use tomus_core::config::AppConfig;
use tomus_pipeline::{run_pipeline, ClassifyFn, CancellationToken, ExtractFn};
use tomus_core::models::{DocumentType, LlmClassificationOutput, ExtractedDocument};

const PDFS_TESTE: &str = "/Users/dario/pdfs_para_testes/pdfs_teste";

fn mock_output() -> LlmClassificationOutput {
    LlmClassificationOutput {
        grande_area: "Ciências Humanas".into(),
        area_basica: "Psicologia".into(),
        subarea: "Psicologia Clínica".into(),
        especialidade: "Psicoterapia Cognitivo-Comportamental".into(),
        tipo: DocumentType::Livro,
        authors: vec!["Silva, João".into()],
        title: "Título de teste".into(),
        subtitle: String::new(),
        year: Some(2020),
        publisher: None,
        city: None,
        edition: None,
        journal_name: None,
        volume: None,
        number: None,
        pages: None,
        doi: None,
        isbn: None,
        confidence_score: 0.90,
        reasoning: "mock".into(),
        provider_name: "mock".into(),
        model_name: "mock".into(),
        publication_month: None,
        publication_month_end: None,
        publication_year_end: None,
        issn: None,
        journal_genre: None,
        volume_label: None,
        issue_designation: None,
        serial_evidence: None,
    }
}

fn mock_classifier() -> ClassifyFn {
    let out = mock_output();
    Arc::new(move |_, _| {
        let out = out.clone();
        Box::pin(async move { Ok(out) })
    })
}

fn extrator_mock() -> ExtractFn {
    Arc::new(|_path, sha| {
        Ok(ExtractedDocument {
            source_path: _path.to_string_lossy().to_string(),
            sha256: sha.to_string(),
            file_size_bytes: 0,
            total_pages: 1,
            used_ocr: false,
            native_metadata: serde_json::Value::Null,
            sampled_text: "texto nativo de teste para classificacao".into(),
            texto_nativo: "texto nativo de teste para classificacao".into(),
            cip_text: String::new(),
            detected_doi: None,
            detected_isbn: None,
        })
    })
}

#[tokio::main]
async fn main() {
    use std::fs;
    use tempfile::TempDir;

    let tmp = TempDir::new().expect("tmp");
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    fs::create_dir_all(&source).expect("source dir");

    for entrada in fs::read_dir(PDFS_TESTE).expect("ler pdfs_teste") {
        let entrada = entrada.expect("entrada");
        let path = entrada.path();
        if path.extension().and_then(|e| e.to_str()) == Some("pdf") {
            fs::copy(&path, source.join(path.file_name().unwrap())).expect("copiar pdf");
        }
    }

    let summary = run_pipeline(
        &source,
        &target,
        &AppConfig::default(),
        mock_classifier(),
        None, // ocr (pdfium indisponível)
        Some(extrator_mock()),
        None, // cache
        None, // organizer
        None, // callback
        false, // use_cache
        false, // dry_run
        CancellationToken::new(),
    )
    .await;

    println!("=== Resultado Rust v2.0 ===");
    println!("total_scanned={} organized={} manual_review={} error={}",
        summary.total_scanned, summary.organized_count, summary.manual_review_count, summary.error_count);

    for e in &summary.entries {
        let cls = e.classification.as_ref().and_then(|v| v.as_object());
        let tipo = cls.and_then(|o| o.get("tipo")).and_then(|v| v.as_str()).unwrap_or("");
        let title = cls.and_then(|o| o.get("title")).and_then(|v| v.as_str()).unwrap_or("");
        println!(
            "  {}: status={:?} used_ocr={} tipo={:?} title={:?} dest={:?}",
            Path::new(&e.source_path).file_name().unwrap().to_string_lossy(),
            e.status,
            e.used_ocr,
            tipo,
            title,
            e.destination_path.as_deref(),
        );
    }

    let manifest_path = target.join("manifest.json");
    if manifest_path.exists() {
        let manifest: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&manifest_path).expect("ler manifest"))
                .expect("manifest json");
        println!(
            "manifest: total_scanned={} organized_count={}",
            manifest["total_scanned"], manifest["organized_count"]
        );
    }

    // Manifest para comparacao externa.
    let out = tmp.path().join("comparativo_rust.json");
    let relatorio = serde_json::json!({
        "total_scanned": summary.total_scanned,
        "organized_count": summary.organized_count,
        "manual_review_count": summary.manual_review_count,
        "error_count": summary.error_count,
        "entries": summary.entries,
    });
    fs::write(&out, serde_json::to_string_pretty(&relatorio).unwrap()).expect("gravar relatorio");
    println!("Relatorio gravado em: {}", out.display());
}
