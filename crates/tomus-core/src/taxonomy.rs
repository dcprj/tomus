//! Taxonomia CAPES/CNPq para o Tomus v2.0.
//!
//! Carrega o catálogo a partir de `resources/taxonomy_capes.json` embutido via
//! `include_str!` (sem dependência de sistema de arquivos em tempo de execução).
//! Implementa validação e reparo dos 4 níveis taxonômicos:
//! grande_area, area_basica, subarea, especialidade.
//!
//! Porte do `src/tomus/core/taxonomy.py` para Rust.

use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const TAXONOMY_JSON: &str = include_str!("../resources/taxonomy_capes.json");

/// Versão do catálogo CAPES/CNPq.
pub const TAXONOMY_VERSION: &str = "capes-cnpq-v1";

// ---------------------------------------------------------------------------
// Estruturas internas (deserialização do JSON)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct TaxonomyRaw {
    #[allow(dead_code)]
    version: String,
    areas: BTreeMap<String, Vec<String>>,
    #[allow(dead_code)]
    subareas: Option<BTreeMap<String, Vec<String>>>,
}

/// Cache em nível de módulo dos índices derivados da taxonomia.
/// Construídos uma única vez e reutilizados.
struct TaxonomyIndex {
    /// grande_area dobrada -> canônico
    grande_por_dobra: HashMap<String, String>,
    /// area_basica dobrada -> (grande_area canônico, area_basica canônico)
    basica_por_dobra: HashMap<String, (String, String)>,
    /// area_basica -> grande_area mãe
    area_to_grande: HashMap<String, String>,
    /// subárea controlada -> conjunto de Áreas Básicas proprietárias (reparo nível 4 — reservado)
    #[allow(dead_code)]
    subarea_owners: HashMap<String, BTreeSet<String>>,
}

static TAXONOMY_INDEX: once_cell::sync::Lazy<TaxonomyIndex> =
    once_cell::sync::Lazy::new(|| {
        let raw: TaxonomyRaw = serde_json::from_str(TAXONOMY_JSON)
            .expect("taxonomy_capes.json inválido");
        let mut grande_por_dobra = HashMap::new();
        let mut basica_por_dobra = HashMap::new();
        let mut area_to_grande = HashMap::new();
        let mut subarea_owners: HashMap<String, BTreeSet<String>> = HashMap::new();

        for (grande_area, basicas) in &raw.areas {
            grande_por_dobra.insert(fold_tax(grande_area), grande_area.clone());
            for area_basica in basicas {
                basica_por_dobra.insert(
                    fold_tax(area_basica),
                    (grande_area.clone(), area_basica.clone()),
                );
                area_to_grande.insert(area_basica.clone(), grande_area.clone());
            }
        }
        if let Some(subareas) = &raw.subareas {
            for (area_basica, lista) in subareas {
                for subarea in lista {
                    if subarea != "Geral" {
                        subarea_owners
                            .entry(subarea.clone())
                            .or_default()
                            .insert(area_basica.clone());
                    }
                }
            }
        }

        TaxonomyIndex {
            grande_por_dobra,
            basica_por_dobra,
            area_to_grande,
            subarea_owners,
        }
    });

// ---------------------------------------------------------------------------
// Normalização de texto (fold)
// ---------------------------------------------------------------------------

/// Mapeamento de caracteres acentuados para suas versões base.
fn accent_map(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'A' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'E' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'I' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'O' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'U' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        'ý' | 'ÿ' | 'Ý' => 'y',
        _ => c,
    }
}

/// Normalizar string para comparação taxonômica (sem acentos, minúsculas).
fn fold_tax(value: &str) -> String {
    let lowered: String = value.chars().flat_map(|c| c.to_lowercase()).collect();
    let no_accents: String = lowered.chars().map(accent_map).collect();
    let cleaned: String = no_accents
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' { c } else { ' ' })
        .collect();
    cleaned
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

/// Alias para compatibilidade com o código existente.
fn _fold_tax(value: &str) -> String {
    fold_tax(value)
}

// ---------------------------------------------------------------------------
// API pública
// ---------------------------------------------------------------------------

/// Retornar a versão do catálogo CAPES/CNPq.
pub fn get_taxonomy_version() -> &'static str {
    TAXONOMY_VERSION
}

/// Retornar a lista de Grandes Áreas oficiais.
pub fn get_grandes_areas() -> Vec<String> {
    let areas: BTreeSet<String> = TAXONOMY_INDEX
        .grande_por_dobra
        .values()
        .cloned()
        .collect();
    areas.into_iter().collect()
}

/// Retornar as Áreas Básicas de uma Grande Área específica.
pub fn get_areas_basicas(grande_area: &str) -> Vec<String> {
    let mut result: Vec<String> = TAXONOMY_INDEX
        .basica_por_dobra
        .iter()
        .filter_map(|(_fold, (ga, ab))| {
            if ga == grande_area {
                Some(ab.clone())
            } else {
                None
            }
        })
        .collect();
    result.sort();
    result
}

/// Retornar as Subáreas controladas de uma Área Básica, se houver.
pub fn get_subareas(_area_basica: &str) -> Vec<String> {
    // O JSON atual não tem subareas detalhadas por área básica.
    Vec::new()
}

/// Validar ou reparar o par (grande_area, area_basica).
/// Tabela de aliases de Áreas Básicas (rótulo dobrado → rótulo canônico).
/// Paridade exata com `AREA_BASICA_ALIASES` do Python.
static AREA_BASICA_ALIASES: &[(&str, &str)] = &[
    ("ciencia da computacao", "Computação"),
    ("ciencias da computacao", "Computação"),
];

pub fn validate_or_repair_pair(
    grande_area: &str,
    area_basica: &str,
) -> Option<(String, String)> {
    let index = &TAXONOMY_INDEX;
    let ga_fold = _fold_tax(grande_area);
    let ab_fold = _fold_tax(area_basica);

    // Resolver o canônico da Área Básica: direto no catálogo ou por alias.
    let ab_canonical: Option<String> = if let Some((_, ab)) = index.basica_por_dobra.get(&ab_fold) {
        Some(ab.clone())
    } else if let Some((_, canonical)) = AREA_BASICA_ALIASES.iter().find(|(k, _)| *k == ab_fold.as_str()) {
        Some(canonical.to_string())
    } else {
        None
    };

    ab_canonical.as_ref()?;
    let ab_canonical = ab_canonical.unwrap();

    let mother_ga = index.area_to_grande.get(&ab_canonical);
    let ga_canonical = index.grande_por_dobra.get(&ga_fold);

    match (ga_canonical, mother_ga) {
        (Some(gc), Some(mg)) => {
            if gc == mg {
                Some((gc.clone(), ab_canonical))
            } else {
                Some((mg.clone(), ab_canonical))
            }
        }
        (None, Some(mg)) => Some((mg.clone(), ab_canonical)),
        _ => None,
    }
}

/// Reparar os quatro níveis taxonômicos.
pub fn repair_taxonomy_levels(
    grande_area: &str,
    area_basica: &str,
    subarea: &str,
    especialidade: &str,
) -> Option<(String, String, String, String)> {
    if let Some((ga, ab)) = validate_or_repair_pair(grande_area, area_basica) {
        return Some((
            ga,
            ab,
            if subarea.is_empty() {
                "Geral".to_string()
            } else {
                subarea.to_string()
            },
            if especialidade.is_empty() {
                "Geral".to_string()
            } else {
                especialidade.to_string()
            },
        ));
    }

    let index = &TAXONOMY_INDEX;
    let ab_fold = _fold_tax(area_basica);
    let sub_fold = _fold_tax(subarea);

    // area_basica é na verdade uma Grande Área oficial (rótulo deslocado)?
    let mother_ga = index.grande_por_dobra.get(&ab_fold)?;
    if sub_fold.is_empty() {
        return None;
    }

    // A subarea corresponde a uma Área Básica oficial dessa Grande Área?
    if let Some((sub_ga, sub_ab_canonical)) = index.basica_por_dobra.get(&sub_fold) {
        if sub_ga != mother_ga {
            return None;
        }
        let esp = especialidade.trim();
        let esp_fold = _fold_tax(esp);
        let esp_não_vazia = !esp.is_empty()
            && ![
                "geral",
                "nao especificada",
                "nao especificado",
                "none",
                "null",
                "",
            ].contains(&esp_fold.as_str());
        if esp_não_vazia {
            return Some((
                mother_ga.clone(),
                sub_ab_canonical.clone(),
                esp.to_string(),
                "Geral".to_string(),
            ));
        } else {
            return Some((
                mother_ga.clone(),
                sub_ab_canonical.clone(),
                "Geral".to_string(),
                "Geral".to_string(),
            ));
        }
    }

    None
}

/// Normalizar sinônimos e aplicar regras determinísticas de desambiguação.
pub fn normalize_and_resolve_taxonomy(
    classification: &serde_json::Value,
    first_author_key: &str,
) -> serde_json::Value {
    let grande_area = classification
        .get("grande_area")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let area_basica = classification
        .get("area_basica")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let (grande_area, area_basica) = match validate_or_repair_pair(&grande_area, &area_basica) {
        Some((ga, ab)) => (ga, ab),
        None => (grande_area, area_basica),
    };

    let raw_subarea = classification.get("subarea").and_then(|v| v.as_str()).unwrap_or("");
    let raw_especialidade = classification.get("especialidade").and_then(|v| v.as_str()).unwrap_or("");
    let mut subarea = canon_label(raw_subarea);
    let especialidade = canon_label(raw_especialidade);

    let mut grande_area = grande_area;
    let mut area_basica = area_basica;

    // 1. Alinhamento interdisciplinar entre Grandes Áreas/Áreas Básicas.
    let cross_area: &[(&str, (&str, &str))] = &[
        ("Psicologia Jurídica", ("Ciências Humanas", "Psicologia")),
        ("Neuropsicologia", ("Ciências Humanas", "Psicologia")),
        ("Neurociências", ("Ciências da Saúde", "Medicina")),
    ];
    if let Some((ga, ab)) = cross_area.iter().find(|(sub, _)| *sub == subarea.as_str()) {
        if !(subarea == "Neurociências" && area_basica == "Psicologia") {
            grande_area = ga.to_string();
            area_basica = ab.1.to_string();
        }
    }

    let titulo = classification
        .get("titulo")
        .or(classification.get("title"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if area_basica == "Medicina" && subarea == "Neurociências"
        && !_fold_tax(titulo).contains("neuro")
        && [_fold_tax("anatomia"), _fold_tax("anatomia humana")]
            .iter()
            .any(|f| *f == _fold_tax(raw_subarea))
    {
        subarea = "Geral".to_string();
    }

    if area_basica == "Fisiologia" && subarea == "Neurociências" {
        grande_area = "Ciências da Saúde".to_string();
        area_basica = "Medicina".to_string();
    }

    // 3. Âncora determinística por autor canônico (apenas em subáreas amplas).
    let author_key = if first_author_key.is_empty() {
        _extract_surname_key(classification.get("authors"))
    } else {
        first_author_key.to_string()
    };
    let author_anchors: &[(&str, &str)] = &[
        ("freud", "Psicanálise"),
        ("lacan", "Psicanálise"),
        ("winnicott", "Psicanálise"),
        ("klein", "Psicanálise"),
        ("bion", "Psicanálise"),
        ("ferenczi", "Psicanálise"),
        ("laplanche", "Psicanálise"),
        ("zimerman", "Psicanálise"),
        ("roudinesco", "Psicanálise"),
        ("chemama", "Psicanálise"),
        ("nasio", "Psicanálise"),
        ("dolto", "Psicanálise"),
        ("fink", "Psicanálise"),
        ("etchegoyen", "Psicanálise"),
        ("jung", "Psicologia Analítica"),
        ("hillman", "Psicologia Analítica"),
        ("franz", "Psicologia Analítica"),
    ];
    if area_basica == "Psicologia" || area_basica == "Medicina" {
        if let Some((_, sub)) = author_anchors.iter().find(|(k, _)| *k == author_key.as_str()) {
            if specificity_rank(&subarea) <= 1 {
                grande_area = "Ciências Humanas".to_string();
                area_basica = "Psicologia".to_string();
                subarea = sub.to_string();
            }
        }
    }

    serde_json::json!({
        "grande_area": grande_area,
        "area_basica": area_basica,
        "subarea": subarea,
        "especialidade": especialidade,
    })
}

/// Interface de compatibilidade para normalização e reparo taxonômico.
pub fn normalize_and_repair_taxonomy(
    grande_area: Option<&str>,
    area_basica: Option<&str>,
    especialidade: Option<&str>,
    authors: Option<&[String]>,
    subarea: Option<&str>,
) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    map.insert(
        "grande_area".to_string(),
        serde_json::Value::String(grande_area.unwrap_or("").to_string()),
    );
    map.insert(
        "area_basica".to_string(),
        serde_json::Value::String(area_basica.unwrap_or("").to_string()),
    );
    map.insert(
        "subarea".to_string(),
        serde_json::Value::String(subarea.unwrap_or("").to_string()),
    );
    map.insert(
        "especialidade".to_string(),
        serde_json::Value::String(especialidade.unwrap_or("").to_string()),
    );
    map.insert(
        "authors".to_string(),
        serde_json::Value::Array(
            authors
                .unwrap_or(&Vec::new())
                .iter()
                .map(|a| serde_json::Value::String(a.clone()))
                .collect(),
        ),
    );
    normalize_and_resolve_taxonomy(&serde_json::Value::Object(map), "")
}

/// Validar ou reparar o par (subarea, especialidade).
pub fn validate_or_repair_subarea_especialidade(
    subarea: &str,
    especialidade: &str,
) -> Option<(String, String)> {
    let subarea = subarea.trim();
    let especialidade = especialidade.trim();

    if subarea.is_empty() && especialidade.is_empty() {
        return None;
    }

    let subarea = if subarea.is_empty() {
        "Não especificada".to_string()
    } else {
        subarea.to_string()
    };
    let especialidade = if especialidade.is_empty() {
        "Não especificada".to_string()
    } else {
        especialidade.to_string()
    };

    Some((subarea, especialidade))
}

/// Converter um rótulo de subárea/especialidade usando a tabela de sinônimos.
pub fn canon_label(label: &str) -> String {
    let raw = label.trim();
    let folded = _fold_tax(raw);
    if folded.is_empty()
        || [
            "nao especificada",
            "nao especificado",
            "none",
            "null",
            "geral",
        ]
        .iter()
        .any(|f| *f == folded)
    {
        return "Geral".to_string();
    }
    let synonyms: &[(&str, &str)] = &[
        ("psicanalise", "Psicanálise"),
        ("teoria psicanalitica", "Psicanálise"),
        ("psicologia psicanalitica", "Psicanálise"),
        ("clinica psicanalitica", "Psicanálise"),
        ("psicanalise lacaniana", "Psicanálise"),
        ("psicologia analitica", "Psicologia Analítica"),
        ("psicologia junguiana", "Psicologia Analítica"),
        ("avaliacao psicologica", "Avaliação Psicológica"),
        ("psicodiagnostico", "Avaliação Psicológica"),
        ("psicometria", "Avaliação Psicológica"),
        ("neuropsicologia", "Neuropsicologia"),
        ("avaliacao neuropsicologica", "Neuropsicologia"),
        ("psicologia hospitalar", "Psicologia Hospitalar e da Saúde"),
        ("psicologia hospitalar e da saude", "Psicologia Hospitalar e da Saúde"),
        ("psicologia da saude", "Psicologia Hospitalar e da Saúde"),
        ("psicossomatica", "Psicologia Hospitalar e da Saúde"),
        ("psicologia juridica", "Psicologia Jurídica"),
        ("psicologia forense", "Psicologia Jurídica"),
        ("psicologia social", "Psicologia Social"),
        ("psicologia social comunitaria", "Psicologia Social"),
        ("psicologia e politicas publicas", "Psicologia Social"),
        (
            "psicologia organizacional e do trabalho",
            "Psicologia Organizacional e do Trabalho",
        ),
        (
            "psicologia do trabalho e organizacional",
            "Psicologia Organizacional e do Trabalho",
        ),
        (
            "psicologia do trabalho e das organizacoes",
            "Psicologia Organizacional e do Trabalho",
        ),
        ("psicologia do trabalho", "Psicologia Organizacional e do Trabalho"),
        ("psicologia escolar", "Psicologia Escolar e Educacional"),
        ("psicologia educacional", "Psicologia Escolar e Educacional"),
        (
            "psicologia escolar e educacional",
            "Psicologia Escolar e Educacional",
        ),
        (
            "psicologia do ensino e da aprendizagem",
            "Psicologia Escolar e Educacional",
        ),
        ("psicologia do desenvolvimento", "Psicologia do Desenvolvimento"),
        (
            "psicologia do desenvolvimento humano",
            "Psicologia do Desenvolvimento",
        ),
        ("psicologia infantil", "Psicologia do Desenvolvimento"),
        ("psicologia cognitiva", "Psicologia Cognitiva"),
        (
            "psicologia experimental",
            "Psicologia Experimental e Análise do Comportamento",
        ),
        (
            "analise do comportamento",
            "Psicologia Experimental e Análise do Comportamento",
        ),
        (
            "psicologia experimental e analise do comportamento",
            "Psicologia Experimental e Análise do Comportamento",
        ),
        ("psicobiologia", "Psicobiologia e Psicofarmacologia"),
        (
            "psicobiologia e psicofarmacologia",
            "Psicobiologia e Psicofarmacologia",
        ),
        ("psicologia fisiologica", "Psicobiologia e Psicofarmacologia"),
        ("psicofarmacologia", "Psicobiologia e Psicofarmacologia"),
        ("psicologia da personalidade", "Psicologia da Personalidade"),
        (
            "fundamentos e historia da psicologia",
            "Fundamentos e História da Psicologia",
        ),
        ("historia da psicologia", "Fundamentos e História da Psicologia"),
        (
            "metodologia de pesquisa em psicologia",
            "Fundamentos e História da Psicologia",
        ),
        ("psicologia do esporte", "Psicologia do Esporte"),
        ("psicologia do transito", "Psicologia do Trânsito"),
        ("psicologia geral", "Geral"),
        (
            "tratamento e prevencao psicologica",
            "Psicologia Clínica",
        ),
        ("psicologia clinica", "Psicologia Clínica"),
        ("neurociencias", "Neurociências"),
        ("neurociencia", "Neurociências"),
        ("neurofisiologia", "Neurociências"),
        ("neuroanatomia", "Neurociências"),
        ("anatomia humana", "Neurociências"),
        ("anatomia", "Neurociências"),
        ("psiquiatria", "Psiquiatria"),
        ("neurologia", "Neurologia"),
        ("pediatria", "Pediatria"),
        ("farmacologia", "Farmacologia"),
        ("clinica medica", "Clínica Médica"),
        ("psicologia medica", "Psiquiatria"),
    ];
    for (k, v) in synonyms {
        if folded == *k {
            return v.to_string();
        }
    }
    raw.to_string()
}

/// Extrair chave do sobrenome do primeiro autor para comparação com âncoras.
fn _extract_surname_key(authors: Option<&serde_json::Value>) -> String {
    let authors = match authors {
        Some(serde_json::Value::Array(arr)) => arr,
        _ => return String::new(),
    };
    let first = authors.first().and_then(|v| v.as_str()).unwrap_or("");
    let first = first.trim();
    if first.is_empty() {
        return String::new();
    }
    let surname = if first.contains(',') {
        first.split(',').next().unwrap_or(first).trim()
    } else {
        first.split_whitespace().last().unwrap_or("")
    };
    _fold_tax(surname).replace(' ', "")
}

/// Rank de especificidade para subáreas.
fn specificity_rank(subarea: &str) -> i32 {
    match subarea {
        "Geral" => 0,
        "Psicologia Clínica" | "Psicologia Social" | "Fundamentos e História da Psicologia" | "Psicologia Cognitiva" => 1,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        use serde_json::json;
        let input = json!({
            "grande_area": "Ciências Humanas",
            "area_basica": "Psicologia",
            "subarea": "Psicanálise",
            "especialidade": "",
            "authors": ["American Psychiatric Association"]
        });
        let res = normalize_and_resolve_taxonomy(&input, "");
        assert_eq!(res.get("grande_area").and_then(|v| v.as_str()), Some("Ciências Humanas"));
        assert_eq!(res.get("area_basica").and_then(|v| v.as_str()), Some("Psicologia"));
        assert_eq!(res.get("subarea").and_then(|v| v.as_str()), Some("Psicanálise"));
    }

    #[test]
    fn test_fold_tax_basico() {
        assert_eq!(_fold_tax("Ciências Humanas"), "ciencias humanas");
        assert_eq!(_fold_tax("Psicologia"), "psicologia");
        assert_eq!(_fold_tax("ciencia da computacao"), "ciencia da computacao");
        assert_eq!(_fold_tax("ciencias da computacao"), "ciencias da computacao");
    }
}
