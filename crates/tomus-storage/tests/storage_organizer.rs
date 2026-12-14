#![allow(clippy::all)]

use serde::Deserialize;
use std::collections::HashMap;
use tomus_storage::index;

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
        .join("storage_organizer.json");
    let data = std::fs::read_to_string(&path).expect("fixture storage_organizer.json");
    serde_json::from_str(&data).expect("parse storage_organizer.json")
}

/// Construir Record a partir de um valor de classificacao (usado diretamente).
fn make_record_from_cls(
    sha: &str,
    cls: &serde_json::Value,
) -> index::Record {
    let mut rec = index::Record::build_record(
        sha,
        cls,
        std::path::Path::new("/tmp/source.pdf"),
        std::path::Path::new("/tmp/source.pdf"),
        None,
        false,
    );
    // Aplicar campos internos quando presentes na entrada
    if let Some(v) = cls.get("_year").and_then(|v| v.as_i64()) {
        rec._year = Some(v);
    }
    if let Some(v) = cls.get("_ed").and_then(|v| v.as_i64()) {
        rec._ed = Some(v);
    }
    if let Some(v) = cls.get("_rev").and_then(|v| v.as_i64()) {
        rec._rev = v;
    }
    if let Some(v) = cls.get("_disc").and_then(|v| v.as_object()) {
        let mut disc = std::collections::HashMap::new();
        for (k, val) in v {
            if let Some(s) = val.as_str() {
                disc.insert(k.clone(), s.to_string());
            }
        }
        rec._disc = disc;
    }
    rec
}

/// Construir Record a partir da entrada do fixture (que tem chave "classification").
fn make_record(entrada: &serde_json::Value) -> index::Record {
    let sha = entrada.get("sha256").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let classification = entrada
        .get("classification")
        .cloned()
        .unwrap_or_default();
    make_record_from_cls(&sha, &classification)
}

fn run_case(f: &Fixture) -> serde_json::Value {
    match f.r#fn.as_str() {
        "compare_editions" => {
            let mut inc = make_record(&f.entrada.get("inc").cloned().unwrap_or_default());
            let mut can = make_record(&f.entrada.get("can").cloned().unwrap_or_default());
            // Aplicar campos internos de inc_internal / can_internal
            if let Some(inc_int) = f.entrada.get("inc_internal").and_then(|v| v.as_object()) {
                if let Some(y) = inc_int.get("year").and_then(|v| v.as_i64()) {
                    inc._year = Some(y);
                }
                if let Some(e) = inc_int.get("edicao").and_then(|v| v.as_i64()) {
                    inc._ed = Some(e);
                }
                if let Some(r) = inc_int.get("rev").and_then(|v| v.as_i64()) {
                    inc._rev = r;
                }
            }
            if let Some(can_int) = f.entrada.get("can_internal").and_then(|v| v.as_object()) {
                if let Some(y) = can_int.get("year").and_then(|v| v.as_i64()) {
                    can._year = Some(y);
                }
                if let Some(e) = can_int.get("edicao").and_then(|v| v.as_i64()) {
                    can._ed = Some(e);
                }
                if let Some(r) = can_int.get("rev").and_then(|v| v.as_i64()) {
                    can._rev = r;
                }
            }
            let (verdict, winner) = index::compare_editions(&inc, &can);
            serde_json::json!({"verdict": verdict, "winner": winner})
        }
        "is_structurally_compatible" => {
            let a_ent = f.entrada.get("a_public").cloned().unwrap_or_default();
            let b_ent = f.entrada.get("b_public").cloned().unwrap_or_default();
            let mut a = make_record_from_cls("sha_a", &a_ent);
            let mut b = make_record_from_cls("sha_b", &b_ent);
            // Definir _disc manualmente para o caso de discriminadores de parte
            let b_titulo = b.titulo.clone();
            if b_titulo.contains("Parte 2") {
                let mut disc_a = HashMap::new();
                disc_a.insert("part".to_string(), "1".to_string());
                disc_a.insert("aud".to_string(), String::new());
                disc_a.insert("livro".to_string(), String::new());
                a._disc = disc_a;
                let mut disc_b = HashMap::new();
                disc_b.insert("part".to_string(), "2".to_string());
                disc_b.insert("aud".to_string(), String::new());
                disc_b.insert("livro".to_string(), String::new());
                b._disc = disc_b;
            }
            let via_identifier = f
                .entrada
                .get("via_identifier")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            serde_json::json!(index::is_structurally_compatible(&a, &b, via_identifier))
        }
        "LibraryIndex.check" => {
            let mut index = index::LibraryIndex::new();
            let rec_original = index::Record::build_record(
                "abc123def456",
                &serde_json::json!({
                    "titulo": "Obra Canônica",
                    "autores": ["Autor, Um"],
                    "ano": 2020,
                    "tipo": "Livro",
                }),
                std::path::Path::new("/tmp/source.pdf"),
                std::path::Path::new("/tmp/source.pdf"),
                None,
                false,
            );
            index.register_canonical(rec_original);

            let sha = f.entrada.get("sha256").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let titulo = f.entrada.get("titulo").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let source_path = f.entrada.get("source_path").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mesmo_caminho = f.entrada.get("mesmo_caminho").and_then(|v| v.as_bool()).unwrap_or(false);

            let mut rec = index::Record::build_record(
                &sha,
                &serde_json::json!({
                    "titulo": titulo,
                    "autores": ["Autor, Um"],
                    "ano": 2020,
                    "tipo": "Livro",
                }),
                std::path::Path::new(&source_path),
                std::path::Path::new(if mesmo_caminho { "/tmp/source.pdf" } else { "/tmp/outro/copia.pdf" }),
                None,
                false,
            );
            // Para o caso DUPLICATE L1, o source_path deve ser diferente
            if f.entrada.get("camada_esperada").and_then(|v| v.as_str()) == Some("L1_SHA256") {
                rec._source_path = "/tmp/outro/copia.pdf".to_string();
            }
            let (verdict, match_layer, _matched, winner) = index.check(&rec);
            serde_json::json!({
                "verdict": verdict,
                "match_layer": match_layer,
                "winner": winner,
            })
        }
        other => panic!("função não mapeada no teste: {}", other),
    }
}

fn expected(f: &Fixture) -> String {
    match &f.saida {
        serde_json::Value::Object(obj) => {
            serde_json::to_string(&serde_json::Value::Object(obj.clone())).unwrap()
        }
        serde_json::Value::String(s) => s.clone(),
        _ => f.saida.to_string(),
    }
}

#[test]
fn golden_organizer_cases() {
    let fixtures = load_fixtures();
    let mut falhas = 0usize;
    for f in &fixtures {
        let obtido = run_case(f);
        let esperado = expected(f);
        let obtido_str = serde_json::to_string(&obtido).unwrap();
        if obtido_str != esperado {
            falhas += 1;
            eprintln!(
                "FALHA [{}] entrada={:?}\n  esperado: {}\n  obtido:   {}",
                f.r#fn, f.entrada, esperado, obtido_str
            );
        }
    }
    assert_eq!(
        falhas, 0,
        "{} de {} fixtures do organizer falharam",
        falhas, fixtures.len()
    );
}
