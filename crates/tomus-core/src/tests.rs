use crate::taxonomy::*;
use crate::periodicals::*;
use crate::text_utils::*;

#[test]
fn test_taxonomy_version() {
    assert_eq!(get_taxonomy_version(), "capes-cnpq-v1");
}

#[test]
fn test_get_grandes_areas() {
    let areas = get_grandes_areas();
    assert!(!areas.is_empty());
    assert!(areas.contains(&"Ciências Humanas".to_string()));
    assert!(areas.contains(&"Ciências Exatas e da Terra".to_string()));
}

#[test]
fn test_validate_or_repair_pair_consistente() {
    assert_eq!(
        validate_or_repair_pair("Ciências Humanas", "Psicologia"),
        Some(("Ciências Humanas".to_string(), "Psicologia".to_string()))
    );
    assert_eq!(
        validate_or_repair_pair("Engenharias", "Engenharia Civil"),
        Some(("Engenharias".to_string(), "Engenharia Civil".to_string()))
    );
}

#[test]
fn test_validate_or_repair_pair_repara_grande_area() {
    assert_eq!(
        validate_or_repair_pair("Ciências Exatas e da Terra", "Psicologia"),
        Some(("Ciências Humanas".to_string(), "Psicologia".to_string()))
    );
}

#[test]
fn test_validate_or_repair_pair_ambos_invalidos_retorna_none() {
    assert_eq!(
        validate_or_repair_pair("Não Existe", "Também Não Existe"),
        None
    );
}

#[test]
fn test_canon_label() {
    assert_eq!(canon_label("psicanálise"), "Psicanálise");
    assert_eq!(canon_label("psicanalise"), "Psicanálise");
    assert_eq!(canon_label("teoria psicanalítica"), "Psicanálise");
    assert_eq!(canon_label("psicologia clínica"), "Psicologia Clínica");
    assert_eq!(canon_label("avaliação psicológica"), "Avaliação Psicológica");
    assert_eq!(canon_label("Geral"), "Geral");
    assert_eq!(canon_label(""), "Geral");
    assert_eq!(canon_label("neuropsicologia"), "Neuropsicologia");
    assert_eq!(canon_label("psicologia jurídica"), "Psicologia Jurídica");
}

#[test]
fn test_repair_taxonomy_levels_ficcao_letras_literatura() {
    let reparado = repair_taxonomy_levels("Ciências Humanas", "Letras", "Literatura", "");
    assert_eq!(
        reparado,
        Some((
            "Letras".to_string(),
            "Literatura".to_string(),
            "Geral".to_string(),
            "Geral".to_string()
        ))
    );
}

#[test]
fn test_repair_taxonomy_levels_promove_especialidade() {
    let reparado = repair_taxonomy_levels("Ciências Humanas", "Letras", "Literatura", "Teoria Literária");
    assert_eq!(
        reparado,
        Some((
            "Letras".to_string(),
            "Literatura".to_string(),
            "Teoria Literária".to_string(),
            "Geral".to_string()
        ))
    );
}

#[test]
fn test_repair_taxonomy_levels_par_valido() {
    let reparado = repair_taxonomy_levels("Ciências Humanas", "Psicologia", "Psicanálise", "");
    assert_eq!(
        reparado,
        Some((
            "Ciências Humanas".to_string(),
            "Psicologia".to_string(),
            "Psicanálise".to_string(),
            "Geral".to_string()
        ))
    );
}

#[test]
fn test_normalize_and_resolve_taxonomy() {
    let mut map = serde_json::Map::new();
    map.insert("grande_area".to_string(), serde_json::json!("Ciências Humanas"));
    map.insert("area_basica".to_string(), serde_json::json!("Psicologia"));
    map.insert("subarea".to_string(), serde_json::json!("Psicanálise"));
    map.insert("especialidade".to_string(), serde_json::json!(""));
    map.insert("authors".to_string(), serde_json::json!(["American Psychiatric Association"]));
    let res = normalize_and_resolve_taxonomy(&serde_json::Value::Object(map), "");
    assert_eq!(res.get("grande_area").and_then(|v| v.as_str()), Some("Ciências Humanas"));
    assert_eq!(res.get("area_basica").and_then(|v| v.as_str()), Some("Psicologia"));
    assert_eq!(res.get("subarea").and_then(|v| v.as_str()), Some("Psicanálise"));
}

#[test]
fn test_fold_tax_basico() {
    assert_eq!(fold_author_text("Ciências Humanas"), "ciencias humanas");
    assert_eq!(fold_author_text("Psicologia"), "psicologia");
    assert_eq!(fold_author_text("ciencia da computacao"), "ciencia da computacao");
    assert_eq!(fold_author_text("ciencias da computacao"), "ciencias da computacao");
}

#[test]
fn test_canonical_journal_alias() {
    assert_eq!(canonical_journal("micro sistemas"), Some("Micro Sistemas".to_string()));
    assert_eq!(canonical_journal("MICRO SISTEMAS"), Some("Micro Sistemas".to_string()));
    assert_eq!(canonical_journal("microsistemas"), Some("Micro Sistemas".to_string()));
    assert_eq!(canonical_journal("Revista de Tecnologia"), Some("Revista de Tecnologia".to_string()));
    assert_eq!(canonical_journal(""), None);
    assert_eq!(canonical_journal("   "), None);
}

#[test]
fn test_journal_sort_key() {
    assert_eq!(journal_sort_key("Micro Sistemas"), "micro sistemas");
    assert_eq!(journal_sort_key("micro sistemas"), "micro sistemas");
}

#[test]
fn test_parse_roman() {
    assert_eq!(parse_roman("V"), Some(5));
    assert_eq!(parse_roman("VIII"), Some(8));
    assert_eq!(parse_roman("X"), Some(10));
    assert_eq!(parse_roman(""), None);
    assert_eq!(parse_roman("ABCD"), None);
    assert_eq!(parse_roman("VV"), None);
}

#[test]
fn test_parse_issue_simples() {
    let r = parse_issue("58");
    assert_eq!(r.kind, "simple");
    assert_eq!(r.value, "58");
    assert_eq!(r.label, "n0058");
    assert_eq!(r.primary, "58");
}

#[test]
fn test_parse_issue_duplo() {
    let r = parse_issue("52/53");
    assert_eq!(r.kind, "double");
    assert_eq!(r.value, "52-53");
    assert_eq!(r.label, "n0052-0053");
    assert_eq!(r.primary, "52");
}

#[test]
fn test_parse_issue_alfanumerico() {
    let r = parse_issue("52A");
    assert_eq!(r.kind, "alpha");
    assert_eq!(r.value, "52A");
    assert_eq!(r.label, "n0052A");
    assert_eq!(r.primary, "52");
}

#[test]
fn test_parse_issue_zero() {
    let r = parse_issue("0");
    assert_eq!(r.kind, "zero");
    assert_eq!(r.value, "0");
    assert_eq!(r.label, "n0000");
    assert_eq!(r.primary, "0");
}

#[test]
fn test_parse_date_mes_pt() {
    let r = parse_date("julho de 1986");
    assert_eq!(r.year, Some(1986));
    assert_eq!(r.month, Some(7));
}

#[test]
fn test_parse_date_mes_en() {
    let r = parse_date("July 1986");
    assert_eq!(r.year, Some(1986));
    assert_eq!(r.month, Some(7));
}

#[test]
fn test_parse_date_mes_numerico() {
    let r = parse_date("07/1986");
    assert_eq!(r.year, Some(1986));
    assert_eq!(r.month, Some(7));
}

#[test]
fn test_supplement_label() {
    assert_eq!(supplement_label("supl-01"), Some("supl-01".to_string()));
    assert_eq!(supplement_label("supl. 01"), Some("supl-01".to_string()));
    assert_eq!(supplement_label("suplemento"), Some("supl-00".to_string()));
    assert_eq!(supplement_label(""), None);
}

#[test]
fn test_is_redundant_issue_designation() {
    assert!(is_redundant_issue_designation("N° 109", "109"));
    assert!(is_redundant_issue_designation("Nº 110", "110"));
    assert!(is_redundant_issue_designation("n. 109", "109"));
    assert!(!is_redundant_issue_designation("Edição Especial", "109"));
    assert!(!is_redundant_issue_designation("Suplemento", "109"));
    assert!(!is_redundant_issue_designation("N° 0", "109"));
    assert!(!is_redundant_issue_designation("N° 109", ""));
}

#[test]
fn test_format_display_name() {
    let nome = format_display_name("Micro Sistemas", Some(1986), Some(7), None, None, None, None);
    assert_eq!(nome, "Micro Sistemas - 1986-07");

    let nome = format_display_name(
        "Micro Sistemas", Some(1986), Some(7), Some("5"), None, Some("58"), Some("supl-01"),
    );
    assert!(nome.contains("v005"));
    assert!(nome.contains("n0058"));
    assert!(nome.contains("supl-01"));
}

#[test]
fn test_normalize_tex_accents_vazio() {
    assert_eq!(normalize_tex_accents(""), "");
}

#[test]
fn test_normalize_tex_accents_ligaduras() {
    assert_eq!(normalize_tex_accents("\u{fb00}"), "ff");
    assert_eq!(normalize_tex_accents("\u{fb01}"), "fi");
    assert_eq!(normalize_tex_accents("\u{fb02}"), "fl");
    assert_eq!(normalize_tex_accents("\u{fb03}"), "ffi");
    assert_eq!(normalize_tex_accents("\u{fb04}"), "ffl");
}

#[test]
fn test_normalize_tex_accents_cedilha() {
    assert_eq!(normalize_tex_accents("\u{00b8}c"), "ç");
    assert_eq!(normalize_tex_accents("\u{00b8} C"), "Ç");
}

#[test]
fn test_normalize_tex_accents_til() {
    assert_eq!(normalize_tex_accents("\u{02dca}"), "ã");
    assert_eq!(normalize_tex_accents("~o"), "õ");
    assert_eq!(normalize_tex_accents("~n"), "ñ");
}

#[test]
fn test_normalize_tex_accents_agudo() {
    assert_eq!(normalize_tex_accents("\u{00b4}a"), "á");
    assert_eq!(normalize_tex_accents("\u{02ca}e"), "é");
    assert_eq!(normalize_tex_accents("\u{0131}"), "í");
}

#[test]
fn test_normalize_tex_accents_circunflexo() {
    assert_eq!(normalize_tex_accents("\u{02c6}o"), "ô");
    assert_eq!(normalize_tex_accents("a^e"), "âe");
    assert_eq!(normalize_tex_accents("x^2"), "x^2");
    assert_eq!(normalize_tex_accents("~/path"), "~/path");
}

#[test]
fn test_normalize_tex_accents_trema() {
    assert_eq!(normalize_tex_accents("\u{00a8}u"), "ü");
}

#[test]
fn test_normalize_tex_accents_crase() {
    assert_eq!(normalize_tex_accents("\u{02cb}a"), "à");
}

#[test]
fn test_normalize_tex_accents_texto_sem_acento() {
    assert_eq!(normalize_tex_accents("texto sem acento"), "texto sem acento");
}
