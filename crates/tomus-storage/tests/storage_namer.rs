#![allow(clippy::all)]

use std::path::Path;

use serde::Deserialize;
use tomus_storage::namer;

#[derive(Debug, Deserialize)]
struct Fixture {
    r#fn: String,
    entrada: serde_json::Value,
    saida: serde_json::Value,
}

fn load_fixtures() -> Vec<Fixture> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string());
    let path = std::path::Path::new(&manifest_dir)
        .join("../..")
        .join("tests")
        .join("golden")
        .join("storage_namer.json");
    let data = std::fs::read_to_string(&path).expect("fixture storage_namer.json");
    serde_json::from_str(&data).expect("parse storage_namer.json")
}

fn run_case(f: &Fixture) -> String {
    match f.r#fn.as_str() {
        "_sanitize" => {
            let value: String = f.entrada.get("value").and_then(|v| v.as_str()).unwrap_or("").to_string();
            namer::_sanitize(&value)
        }
        "_strip_trailing_punct" => {
            let text: String = f.entrada.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
            namer::_strip_trailing_punct(&text)
        }
        "_strip_redundant_bilingual" => {
            let text: String = f.entrada.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
            namer::_strip_redundant_bilingual(&text)
        }
        "_truncate_word_boundary" => {
            let text: String = f.entrada.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let max_bytes: usize = f.entrada.get("max_bytes").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            namer::_truncate_word_boundary(&text, max_bytes)
        }
        "format_academic_filename" => {
            let authors: Vec<String> = f.entrada.get("authors")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let title: String = f.entrada.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let subtitle: String = f.entrada.get("subtitle").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let year: Option<i64> = f.entrada.get("year").and_then(|v| v.as_i64());
            let ext: String = f.entrada.get("ext").and_then(|v| v.as_str()).unwrap_or(".pdf").to_string();
            let dest_dir: Option<&Path> = f.entrada.get("dest_dir")
                .and_then(|v| v.as_str())
                .map(|s| Path::new(s));
            let max_full_path_chars: Option<usize> =
                f.entrada.get("max_full_path_chars").and_then(|v| v.as_u64()).map(|v| v as usize);
            namer::format_academic_filename(
                &authors, &title, &subtitle, year, &ext, dest_dir, max_full_path_chars,
            )
        }
        "format_periodical_filename" => {
            let journal: String = f.entrada.get("journal").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let title: String = f.entrada.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let subtitle: String = f.entrada.get("subtitle").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let year: Option<i64> = f.entrada.get("year").and_then(|v| v.as_i64());
            let month: Option<u32> = f.entrada.get("month").and_then(|v| v.as_u64()).map(|v| v as u32);
            let month_end: Option<u32> =
                f.entrada.get("month_end").and_then(|v| v.as_u64()).map(|v| v as u32);
            let year_end: Option<i64> = f.entrada.get("year_end").and_then(|v| v.as_i64());
            let volume: Option<&str> = f.entrada.get("volume").and_then(|v| v.as_str());
            let volume_label: Option<&str> = f.entrada.get("volume_label").and_then(|v| v.as_str());
            let number: Option<&str> = f.entrada.get("number").and_then(|v| v.as_str());
            let issue_designation: Option<&str> =
                f.entrada.get("issue_designation").and_then(|v| v.as_str());
            let supplement: Option<&str> = f.entrada.get("supplement").and_then(|v| v.as_str());
            let ext: String = f.entrada.get("ext").and_then(|v| v.as_str()).unwrap_or(".pdf").to_string();
            let dest_dir: Option<&Path> =
                f.entrada.get("dest_dir").and_then(|v| v.as_str()).map(|s| Path::new(s));
            let max_full_path_chars: Option<usize> =
                f.entrada.get("max_full_path_chars").and_then(|v| v.as_u64()).map(|v| v as usize);
            let sha: Option<&str> = f.entrada.get("sha").and_then(|v| v.as_str());
            namer::format_periodical_filename(
                &journal, &title, &subtitle, year, month, month_end, year_end,
                volume, volume_label, number, issue_designation, supplement,
                &ext, dest_dir, max_full_path_chars, sha,
            )
        }
        other => panic!("função não mapeada no teste: {}", other),
    }
}

fn expected(f: &Fixture) -> String {
    f.saida.as_str().unwrap_or("").to_string()
}

#[test]
fn golden_namer_cases() {
    let fixtures = load_fixtures();
    let mut falhas = 0usize;
    for f in &fixtures {
        let obtido = run_case(f);
        let esperado = expected(f);
        if obtido != esperado {
            falhas += 1;
            eprintln!(
                "FALHA [{}] entrada={:?}\n  esperado: {:?}\n  obtido:   {:?}",
                f.r#fn, f.entrada, esperado, obtido
            );
        }
    }
    assert_eq!(
        falhas, 0,
        "{} de {} fixtures do namer falharam",
        falhas, fixtures.len()
    );
}
