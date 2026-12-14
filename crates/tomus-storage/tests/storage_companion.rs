#![allow(clippy::all)]

use std::path::Path;

use serde::Deserialize;
use tomus_storage::companion;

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
        .join("storage_companion.json");
    let data = std::fs::read_to_string(&path).expect("fixture storage_companion.json");
    serde_json::from_str(&data).expect("parse storage_companion.json")
}

fn source_path() -> &'static Path {
    Path::new("/tmp/source/documento.pdf")
}

fn dest_path() -> &'static Path {
    Path::new("/tmp/target/Livro/Outros/documento - 2020.pdf")
}

fn run_case(f: &Fixture) -> String {
    let sha = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    match f.r#fn.as_str() {
        "generate_companion_markdown" => {
            let used_ocr = f
                .entrada
                .get("used_ocr")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let usuario = f
                .entrada
                .get("usuario_responsavel")
                .and_then(|v| v.as_str());
            let cls = f
                .entrada
                .get("classification")
                .cloned()
                .unwrap_or_default();
            companion::generate_companion_markdown(
                dest_path(),
                source_path(),
                sha,
                &cls,
                used_ocr,
                usuario,
                None,
            )
        }
        "format_abnt_reference" => {
            let cls = f
                .entrada
                .get("classification")
                .cloned()
                .unwrap_or_default();
            companion::format_abnt_reference(&cls)
        }
        "format_abnt_authors" => {
            let authors: Vec<String> = f
                .entrada
                .get("authors")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            companion::format_abnt_authors(&authors)
        }
        "format_abnt_author" => {
            let author: String = f
                .entrada
                .get("author")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            companion::format_abnt_author(&author)
        }
        "_sobrenome_maiusculo" => {
            let autor: String = f
                .entrada
                .get("autor")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            companion::_sobrenome_maiusculo(&autor)
        }
        "_auditoria_bloco" => {
            let status_atual: String = f
                .entrada
                .get("status_atual")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let transicoes = f
                .entrada
                .get("transicoes")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let usuario = f
                .entrada
                .get("usuario_responsavel")
                .and_then(|v| v.as_str());
            let data = f
                .entrada
                .get("data_ultima_alteracao")
                .and_then(|v| v.as_str());
            companion::_auditoria_bloco(
                &status_atual,
                Some(&transicoes),
                usuario,
                data,
            )
            .join("\n")
        }
        "generate_manual_review_companion_markdown" => {
            let motivo: String = f
                .entrada
                .get("motivo")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let classificacao = f.entrada.get("classificacao");
            let usuario = f
                .entrada
                .get("usuario_responsavel")
                .and_then(|v| v.as_str());
            companion::generate_manual_review_companion_markdown(
                dest_path(),
                source_path(),
                sha,
                &motivo,
                classificacao,
                usuario,
            )
        }
        "generate_duplicate_companion_markdown" => {
            let match_layer: String = f
                .entrada
                .get("match_layer")
                .and_then(|v| v.as_str())
                .unwrap_or("L1_SHA256")
                .to_string();
            companion::generate_duplicate_companion_markdown(
                source_path(),
                dest_path(),
                sha,
                &match_layer,
                Some(Path::new("/tmp/target")),
            )
        }
        "generate_obsolete_companion_markdown" => {
            let match_layer: String = f
                .entrada
                .get("match_layer")
                .and_then(|v| v.as_str())
                .unwrap_or("L2_IDENTIFIER")
                .to_string();
            let obsolete_info = f.entrada.get("obsolete_info");
            let canonical_info = f.entrada.get("canonical_info");
            let replaced_existing = f
                .entrada
                .get("replaced_existing")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            companion::generate_obsolete_companion_markdown(
                source_path(),
                dest_path(),
                sha,
                &match_layer,
                obsolete_info,
                canonical_info,
                replaced_existing,
                Some(Path::new("/tmp/target")),
            )
        }
        other => panic!("função não mapeada no teste: {}", other),
    }
}

fn expected(f: &Fixture) -> String {
    match &f.saida {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(arr) => arr.iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<&str>>()
            .join("\n"),
        _ => f.saida.to_string(),
    }
}

/// Normalizar timestamps para permitir comparacao deterministica.
/// O Python gera datas fixas no momento da exportacao; o Rust gera Local::now().
/// Substituir todas as ocorrencias de data/hora por placeholders fixos.
fn normalizar_datas(s: &str) -> String {
    let re_data_hora = regex::Regex::new(r"\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}").unwrap();
    let re_data_hora_pt = regex::Regex::new(r"\d{2}/\d{2}/\d{4} à[s]? \d{2}:\d{2}:\d{2}").unwrap();
    let s = re_data_hora.replace_all(s, "DATA_HORA").to_string();
    let s = re_data_hora_pt.replace_all(&s, "DATA_HORA").to_string();
    s
}

#[test]
fn golden_companion_cases() {
    let fixtures = load_fixtures();
    let mut falhas = 0usize;
    for f in &fixtures {
        let obtido = normalizar_datas(&run_case(f));
        let esperado = normalizar_datas(&expected(f));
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
        "{} de {} fixtures do companion falharam",
        falhas, fixtures.len()
    );
}
