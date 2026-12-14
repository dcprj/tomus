use crate::periodicals::*;
use crate::prompts::*;
use crate::taxonomy::*;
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











// ---------------------------------------------------------------------------
// Golden Fixtures (tests/golden/*.json) — gerados do Python v1.4.3
// ---------------------------------------------------------------------------

fn golden_fixtures(name: &str) -> Vec<serde_json::Value> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("tests/golden")
        .join(format!("{}.json", name));
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("Fixture nao encontrada: {:?}", path));
    serde_json::from_str(&content)
        .unwrap_or_else(|_| panic!("JSON invalido no fixture: {:?}", path))
}

#[test]
fn golden_taxonomy() {
    let fixtures = golden_fixtures("taxonomy");
    let mut n = 0;
    for fix in &fixtures {
        let fn_name = fix["fn"].as_str().unwrap_or_default();
        let entrada = &fix["entrada"];
        let saida = &fix["saida"];
        match fn_name {
            "validate_or_repair_pair" => {
                let ga = entrada["grande_area"].as_str().unwrap_or("");
                let ab = entrada["area_basica"].as_str().unwrap_or("");
                let result = validate_or_repair_pair(ga, ab);
                match saida {
                    serde_json::Value::Array(arr) => {
                        let expected: Vec<String> = arr
                            .iter()
                            .map(|v| v.as_str().unwrap_or("").to_string())
                            .collect();
                        assert_eq!(
                            result,
                            Some((expected[0].clone(), expected[1].clone())),
                            "validate_or_repair_pair({:?}, {:?})",
                            ga,
                            ab
                        );
                    }
                    serde_json::Value::Null => {
                        assert_eq!(result, None, "validate_or_repair_pair({:?}, {:?})", ga, ab);
                    }
                    _ => panic!("formato inesperado em taxonomy.json"),
                }
            }
            "canon_label" => {
                let label = entrada["label"].as_str().unwrap_or("");
                assert_eq!(
                    canon_label(label),
                    saida.as_str().unwrap_or(""),
                    "canon_label({:?})",
                    label
                );
            }
            other => panic!("fn desconhecida em taxonomy.json: {}", other),
        }
        n += 1;
    }
    assert!(n > 0, "nenhum fixture de taxonomy executado");
}

#[test]
fn golden_periodicals() {
    let fixtures = golden_fixtures("periodicals");
    let mut n = 0;
    for fix in &fixtures {
        let fn_name = fix["fn"].as_str().unwrap_or_default();
        let entrada = &fix["entrada"];
        let saida = &fix["saida"];
        match fn_name {
            "canonical_journal" => {
                let name = entrada["name"].as_str().unwrap_or("");
                let result = canonical_journal(name);
                if saida.is_null() {
                    assert_eq!(result, None, "canonical_journal({:?})", name);
                } else {
                    assert_eq!(
                        result.as_deref(),
                        saida.as_str(),
                        "canonical_journal({:?})",
                        name
                    );
                }
            }
            "parse_roman" => {
                let value = entrada["value"].as_str().unwrap_or("");
                let result = parse_roman(value);
                if saida.is_null() {
                    assert_eq!(result, None, "parse_roman({:?})", value);
                } else {
                    assert_eq!(
                        result,
                        saida.as_u64().map(|v| v as u32),
                        "parse_roman({:?})",
                        value
                    );
                }
            }
            "parse_issue" => {
                let value = entrada["value"].as_str().unwrap_or("");
                let result = parse_issue(value);
                let expected = saida.as_object().expect("parse_issue saida objeto");
                assert_eq!(
                    result.kind,
                    expected["kind"].as_str().unwrap_or(""),
                    "parse_issue({:?}) kind",
                    value
                );
                assert_eq!(
                    result.value,
                    expected["value"].as_str().unwrap_or(""),
                    "parse_issue({:?}) value",
                    value
                );
            }
            "parse_date" => {
                let value = entrada["value"].as_str().unwrap_or("");
                let result = parse_date(value);
                let expected = saida.as_object().expect("parse_date saida objeto");
                assert_eq!(
                    result.year,
                    expected["year"].as_u64().map(|v| v as u32),
                    "parse_date({:?}) year",
                    value
                );
                assert_eq!(
                    result.month,
                    expected["month"].as_u64().map(|v| v as u32),
                    "parse_date({:?}) month",
                    value
                );
                assert_eq!(
                    result.raw,
                    expected["raw"].as_str().unwrap_or(""),
                    "parse_date({:?}) raw",
                    value
                );
            }
            "supplement_label" => {
                let value = entrada["value"].as_str().unwrap_or("");
                let result = supplement_label(value);
                if saida.is_null() {
                    assert_eq!(result, None, "supplement_label({:?})", value);
                } else {
                    assert_eq!(
                        result.as_deref(),
                        saida.as_str(),
                        "supplement_label({:?})",
                        value
                    );
                }
            }
            "is_redundant_issue_designation" => {
                let designation = entrada["designation"].as_str().unwrap_or("");
                let number = entrada["number"].as_str().unwrap_or("");
                assert_eq!(
                    is_redundant_issue_designation(designation, number),
                    saida.as_bool().unwrap_or(false),
                    "is_redundant_issue_designation({:?}, {:?})",
                    designation,
                    number
                );
            }
            "format_display_name" => {
                let name = entrada["name"].as_str().unwrap_or("");
                let year = entrada["year"].as_i64();
                let month = entrada["month"].as_i64();
                let result = format_display_name(
                    name,
                    year,
                    month,
                    None,
                    None,
                    None,
                    None,
                );
                assert_eq!(
                    result,
                    saida.as_str().unwrap_or(""),
                    "format_display_name({:?})",
                    name
                );
            }
            other => panic!("fn desconhecida em periodicals.json: {}", other),
        }
        n += 1;
    }
    assert!(n > 0, "nenhum fixture de periodicals executado");
}

#[test]
fn golden_identifiers() {
    let fixtures = golden_fixtures("identifiers");
    let mut n = 0;
    for fix in &fixtures {
        let fn_name = fix["fn"].as_str().unwrap_or_default();
        let entrada = &fix["entrada"];
        let saida = &fix["saida"];
        match fn_name {
            "extract_doi" => {
                let text = entrada["text"].as_str().unwrap_or("");
                let result = tomus_pdf::identifiers::extract_doi(text);
                if saida.is_null() {
                    assert_eq!(result, None, "extract_doi({:?})", text);
                } else {
                    assert_eq!(
                        result.as_deref(),
                        saida.as_str(),
                        "extract_doi({:?})",
                        text
                    );
                }
            }
            "extract_isbn" => {
                let text = entrada["text"].as_str().unwrap_or("");
                let result = tomus_pdf::identifiers::extract_isbn(text);
                if saida.is_null() {
                    assert_eq!(result, None, "extract_isbn({:?})", text);
                } else {
                    assert_eq!(
                        result.as_deref(),
                        saida.as_str(),
                        "extract_isbn({:?})",
                        text
                    );
                }
            }
            "normalize_isbn" => {
                let raw = entrada["raw"].as_str().unwrap_or("");
                let result = tomus_pdf::identifiers::normalize_isbn(raw);
                if saida.is_null() {
                    assert_eq!(result, None, "normalize_isbn({:?})", raw);
                } else {
                    assert_eq!(
                        result.as_deref(),
                        saida.as_str(),
                        "normalize_isbn({:?})",
                        raw
                    );
                }
            }
            "normalize_issn" => {
                let raw = entrada["raw"].as_str().unwrap_or("");
                let result = tomus_pdf::identifiers::normalize_issn(raw);
                if saida.is_null() {
                    assert_eq!(result, None, "normalize_issn({:?})", raw);
                } else {
                    assert_eq!(
                        result.as_deref(),
                        saida.as_str(),
                        "normalize_issn({:?})",
                        raw
                    );
                }
            }
            "normalize_doi" => {
                let raw = entrada["raw"].as_str().unwrap_or("");
                let result = tomus_pdf::identifiers::normalize_doi(raw);
                if saida.is_null() {
                    assert_eq!(result, None, "normalize_doi({:?})", raw);
                } else {
                    assert_eq!(
                        result.as_deref(),
                        saida.as_str(),
                        "normalize_doi({:?})",
                        raw
                    );
                }
            }
            "detect_cip_page" => {
                let text = entrada["text"].as_str().unwrap_or("");
                assert_eq!(
                    tomus_pdf::identifiers::detect_cip_page(text),
                    saida.as_str().unwrap_or(""),
                    "detect_cip_page({:?})",
                    text
                );
            }
            "isbn_blacklisted" => {
                let isbn = entrada["isbn"].as_str().unwrap_or("");
                assert_eq!(
                    tomus_pdf::identifiers::is_isbn_blacklisted(isbn),
                    saida.as_bool().unwrap_or(false),
                    "isbn_blacklisted({:?})",
                    isbn
                );
            }
            "doi_blacklisted" => {
                let doi = entrada["doi"].as_str().unwrap_or("");
                assert_eq!(
                    tomus_pdf::identifiers::is_doi_blacklisted(doi),
                    saida.as_bool().unwrap_or(false),
                    "doi_blacklisted({:?})",
                    doi
                );
            }
            other => panic!("fn desconhecida em identifiers.json: {}", other),
        }
        n += 1;
    }
    assert!(n > 0, "nenhum fixture de identifiers executado");
}

#[test]
fn golden_text_utils() {
    let fixtures = golden_fixtures("text_utils");
    let mut n = 0;
    for fix in &fixtures {
        let fn_name = fix["fn"].as_str().unwrap_or_default();
        let entrada = &fix["entrada"];
        let saida = &fix["saida"];
        match fn_name {
            "normalize_tex_accents" => {
                let text = entrada["text"].as_str().unwrap_or("");
                assert_eq!(
                    normalize_tex_accents(text),
                    saida.as_str().unwrap_or(""),
                    "normalize_tex_accents({:?})",
                    text
                );
            }
            other => panic!("fn desconhecida em text_utils.json: {}", other),
        }
        n += 1;
    }
    assert!(n > 0, "nenhum fixture de text_utils executado");
}

#[test]
fn golden_prompts() {
    let fixtures = golden_fixtures("prompts");
    let mut n = 0;
    for fix in &fixtures {
        let fn_name = fix["fn"].as_str().unwrap_or_default();
        let entrada = &fix["entrada"];
        let saida = &fix["saida"];
        match fn_name {
            "normalize_author_name" => {
                let name = entrada["name"].as_str().unwrap_or("");
                if saida.is_null() {
                    assert_eq!(normalize_author_name(name), name, "normalize_author_name({:?}) None", name);
                } else {
                    assert_eq!(
                        normalize_author_name(name),
                        saida.as_str().unwrap_or(""),
                        "normalize_author_name({:?})",
                        name
                    );
                }
            }
            "normalize_authors" => {
                let authors: Vec<String> = entrada["authors"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|v| v.as_str().unwrap_or("").to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                let result = normalize_authors(&authors);
                let expected: Vec<String> = saida
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|v| v.as_str().unwrap_or("").to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                assert_eq!(result, expected, "normalize_authors({:?})", authors);
            }
            "extract_first_author_key" => {
                let authors: Vec<String> = entrada["authors"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|v| v.as_str().unwrap_or("").to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                assert_eq!(
                    extract_first_author_key(&authors),
                    saida.as_str().unwrap_or(""),
                    "extract_first_author_key({:?})",
                    authors
                );
            }
            "is_institutional_author" => {
                let name = entrada["name"].as_str().unwrap_or("");
                assert_eq!(
                    is_institutional_author(name),
                    saida.as_bool().unwrap_or(false),
                    "is_institutional_author({:?})",
                    name
                );
            }
            "is_generic_title" => {
                let title = entrada["title"].as_str().unwrap_or("");
                assert_eq!(
                    is_generic_title(title),
                    saida.as_bool().unwrap_or(false),
                    "is_generic_title({:?})",
                    title
                );
            }
            other => panic!("fn desconhecida em prompts.json: {}", other),
        }
        n += 1;
    }
    assert!(n > 0, "nenhum fixture de prompts executado");
}
