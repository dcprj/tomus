//! `LibraryIndex` com dedup L1 (SHA-256), L2 (DOI/ISBN/ISSN),
//! L3 (impressão digital) e guardas G1–G4.
//! Porte de `src/tomus/storage/organizer.py` (classe LibraryIndex + funcoes puras)
//! para Rust.

use std::collections::HashMap;
use std::path::Path;

use tomus_core::periodicals::canonical_journal;
use tomus_core::prompts::extract_first_author_key;

/// Limite de proporção de páginas (Guarda G2).
pub const MIN_PAGE_RATIO: f64 = 0.25;

/// Registro indexável normalizado de um documento.
#[derive(Debug, Clone, Default)]
pub struct Record {
    pub sha256: String,
    pub titulo: String,
    pub subtitulo: String,
    pub autores: Vec<String>,
    pub ano: Option<i64>,
    pub edicao: Option<String>,
    pub tipo: String,
    // Campos internos (prefixo _)
    pub _source_path: String,
    pub _pdf_path: String,
    pub _md_path: String,
    pub _akey: String,
    pub _tkey: String,
    pub _fkey: String,
    pub _sub_tokens: std::collections::HashSet<String>,
    pub _weak: bool,
    pub _disc: HashMap<String, String>,
    pub _base_wkey: String,
    pub _full_wkey: String,
    pub _isbn: Option<String>,
    pub _doi: Option<String>,
    pub _issn: Option<String>,
    pub _ed: Option<i64>,
    pub _rev: i64,
    pub _year: Option<i64>,
    pub _pages: Option<i64>,
    pub _from_same_run: bool,
    pub _is_serial: bool,
    pub _journal: String,
    pub _journal_canonical: String,
    pub _journal_key: String,
    pub _publication_month: Option<i64>,
    pub _publication_month_end: Option<i64>,
    pub _publication_year_end: Option<i64>,
    pub _issue_designation: Option<String>,
    pub _supplement: Option<String>,
    pub _serial_evidence: Option<String>,
    pub _natureza_editorial: Option<String>,
    pub _volume_label: Option<String>,
}

impl Record {
    pub fn build_record(
        sha256: &str,
        classification: &serde_json::Value,
        source_path: &Path,
        pdf_path: &Path,
        pages: Option<i64>,
        from_same_run: bool,
    ) -> Self {
        let cls = classification;
        let authors: Vec<String> = cls
            .get("autores")
            .or_else(|| cls.get("authors"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        let title: String = cls
            .get("titulo")
            .or_else(|| cls.get("title"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let subtitle: String = cls
            .get("subtitulo")
            .or_else(|| cls.get("subtitle"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let orig_filename: String = cls
            .get("arquivo_origem")
            .or_else(|| cls.get("source_filename"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                source_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string()
            });

        let edition_raw = cls
            .get("edicao")
            .or_else(|| cls.get("edition"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let year_raw = cls
            .get("ano")
            .or_else(|| cls.get("year"))
            .and_then(|v| v.as_i64());
        let tipo: String = cls
            .get("tipo")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let volume_field = cls
            .get("volume_label")
            .or_else(|| cls.get("volume"))
            .and_then(|v| v.as_str());
        let number_field = cls
            .get("numero")
            .or_else(|| cls.get("number"))
            .and_then(|v| v.as_str());

        let issn = normalize_issn_opt(cls.get("issn"));
        let _is_serial = (tipo == "Revista" || tipo == "Revista Científica") || issn.is_some();
        let year = _parse_year_opt(year_raw);

        // Campos seriais (PR #14).
        let journal_name: String = cls
            .get("periodico")
            .or_else(|| cls.get("journal_name"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let journal_canonical = canonical_journal(&journal_name).unwrap_or_default();
        let journal_key = fold_text_for_sort(&journal_name);

        let publication_month = cls.get("mes").or_else(|| cls.get("publication_month")).and_then(|v| v.as_i64());
        let publication_month_end = cls.get("mes_final").or_else(|| cls.get("publication_month_end")).and_then(|v| v.as_i64());
        let publication_year_end = cls.get("ano_final").or_else(|| cls.get("publication_year_end")).and_then(|v| v.as_i64());
        let issue_designation = cls.get("designacao_fasciculo").or_else(|| cls.get("issue_designation")).and_then(|v| v.as_str().map(|s| s.to_string()));
        let supplement = cls.get("suplemento").or_else(|| cls.get("supplement")).and_then(|v| v.as_str().map(|s| s.to_string()));
        let serial_evidence = cls.get("evidencia_serial").or_else(|| cls.get("serial_evidence")).and_then(|v| v.as_str().map(|s| s.to_string()));
        let natureza_editorial = cls.get("natureza_editorial").or_else(|| cls.get("journal_genre")).and_then(|v| v.as_str().map(|s| s.to_string()));
        let volume_label = cls.get("rotulo_volume").or_else(|| cls.get("volume_label")).and_then(|v| v.as_str().map(|s| s.to_string()));

        let akey = extract_first_author_key(&authors);
        let (tkey, fkey, sub_tokens, is_weak) = _build_title_fingerprint(&title, &subtitle);
        let _weak = if akey.is_empty() && tkey.split_whitespace().count() < 3 {
            true
        } else {
            is_weak
        };
        let disc = _extract_discriminators(
            &title,
            &subtitle,
            &orig_filename,
            volume_field,
            number_field,
            &tipo,
            year,
            _is_serial,
        );
        let ed_num = _parse_edition_opt(edition_raw.as_deref(), &title, &subtitle, &orig_filename);

        let _isbn = normalize_isbn_opt(cls.get("isbn"));
        let _doi = normalize_doi_opt(cls.get("doi"));

        Self {
            sha256: sha256.to_string(),
            titulo: title,
            subtitulo: subtitle,
            autores: authors,
            ano: year,
            edicao: edition_raw,
            tipo,
            _source_path: source_path.to_string_lossy().to_string(),
            _pdf_path: pdf_path.to_string_lossy().to_string(),
            _md_path: pdf_path.with_extension("md").to_string_lossy().to_string(),
            _akey: akey.clone(),
            _tkey: tkey.clone(),
            _fkey: fkey.clone(),
            _sub_tokens: sub_tokens,
            _weak: _weak,
            _disc: disc,
            _base_wkey: format!("{}|{}", akey, tkey),
            _full_wkey: format!("{}|{}", akey, fkey),
            _isbn,
            _doi,
            _issn: issn,
            _ed: ed_num.0,
            _rev: ed_num.1,
            _year: year,
            _pages: pages,
            _from_same_run: from_same_run,
            _is_serial,
            _journal: journal_name,
            _journal_canonical: journal_canonical,
            _journal_key: journal_key,
            _publication_month: publication_month,
            _publication_month_end: publication_month_end,
            _publication_year_end: publication_year_end,
            _issue_designation: issue_designation,
            _supplement: supplement,
            _serial_evidence: serial_evidence,
            _natureza_editorial: natureza_editorial,
            _volume_label: volume_label,
        }
    }
}

/// Índice em memória da biblioteca para deduplicação e controle de obsolescência.
pub struct LibraryIndex {
    pub seen_by_sha: HashMap<String, Record>,
    pub canon_by_sha: HashMap<String, Record>,
    pub by_doi: HashMap<String, Vec<Record>>,
    pub by_isbn: HashMap<String, Vec<Record>>,
    pub by_issn: HashMap<String, Vec<Record>>,
    pub by_journal: HashMap<String, Vec<Record>>,
    pub by_work: HashMap<String, Vec<Record>>,
}

impl LibraryIndex {
    pub fn new() -> Self {
        Self {
            seen_by_sha: HashMap::new(),
            canon_by_sha: HashMap::new(),
            by_doi: HashMap::new(),
            by_isbn: HashMap::new(),
            by_issn: HashMap::new(),
            by_journal: HashMap::new(),
            by_work: HashMap::new(),
        }
    }

    pub fn register_canonical(&mut self, rec: Record) {
        let sha = rec.sha256.clone();
        self.seen_by_sha.insert(sha.clone(), rec.clone());
        self.canon_by_sha.insert(sha, rec.clone());
        if let Some(doi) = &rec._doi {
            self.by_doi.entry(doi.clone()).or_default().push(rec.clone());
        }
        if let Some(isbn) = &rec._isbn {
            self.by_isbn.entry(isbn.clone()).or_default().push(rec.clone());
        }
        if let Some(issn) = &rec._issn {
            self.by_issn.entry(issn.clone()).or_default().push(rec.clone());
        }
        if !rec._journal_key.is_empty() {
            self.by_journal
                .entry(rec._journal_key.clone())
                .or_default()
                .push(rec.clone());
        }
        if !rec._weak {
            self.by_work
                .entry(rec._base_wkey.clone())
                .or_default()
                .push(rec.clone());
            if rec._full_wkey != rec._base_wkey {
                self.by_work
                    .entry(rec._full_wkey.clone())
                    .or_default()
                    .push(rec.clone());
            }
        }
    }

    /// Avaliar um documento entrante contra o índice nas 3 camadas.
    /// Retorna (verdict, match_layer, matched_canon, winner).
    pub fn check(
        &self,
        rec: &Record,
    ) -> (String, Option<String>, Option<Record>, Option<String>) {
        let sha = &rec.sha256;
        if let Some(matched) = self.seen_by_sha.get(sha) {
            let src_raw = &rec._source_path;
            let dst_raw = &matched._pdf_path;
            if !(src_raw.is_empty() || dst_raw.is_empty() || src_raw == dst_raw) {
                return (
                    "DUPLICATE".to_string(),
                    Some("L1_SHA256".to_string()),
                    Some(matched.clone()),
                    Some("can".to_string()),
                );
            }
            return ("CANONICAL".to_string(), None, None, None);
        }

        // Camada 2: DOI / ISBN / ISSN
        if let Some(doi) = &rec._doi {
            if let Some(cands) = self.by_doi.get(doi) {
                for cand in cands {
                    if is_structurally_compatible(rec, cand, true) {
                        return (
                            "DUPLICATE".to_string(),
                            Some("L2_DOI".to_string()),
                            Some(cand.clone()),
                            Some("can".to_string()),
                        );
                    }
                }
            }
        }
        if let Some(isbn) = &rec._isbn {
            if let Some(cands) = self.by_isbn.get(isbn) {
                for cand in cands {
                    if is_structurally_compatible(rec, cand, true) {
                        return (
                            "DUPLICATE".to_string(),
                            Some("L2_ISBN".to_string()),
                            Some(cand.clone()),
                            Some("can".to_string()),
                        );
                    }
                }
            }
        }
        if let Some(issn) = &rec._issn {
            if let Some(cands) = self.by_issn.get(issn) {
                for cand in cands {
                    if is_structurally_compatible(rec, cand, true) && _issn_issue_compatible(rec, cand) {
                        return (
                            "DUPLICATE".to_string(),
                            Some("L2_ISSN".to_string()),
                            Some(cand.clone()),
                            Some("can".to_string()),
                        );
                    }
                }
            }
        }

        // Camada 3: Impressão digital bibliográfica
        if !rec._weak {
            let mut candidates: Vec<&Record> = Vec::new();
            if let Some(cands) = self.by_work.get(&rec._base_wkey) {
                candidates.extend(cands);
            }
            if rec._full_wkey != rec._base_wkey {
                if let Some(cands) = self.by_work.get(&rec._full_wkey) {
                    for cand in cands {
                        if !candidates.iter().any(|c| c._tkey == cand._tkey) {
                            candidates.push(cand);
                        }
                    }
                }
            }
            for cand in candidates {
                if is_structurally_compatible(rec, cand, false) {
                    if (rec.tipo == "Revista" || rec.tipo == "Revista Científica"
                        || cand.tipo == "Revista" || cand.tipo == "Revista Científica")
                        && !_journal_serial_compatible(rec, cand)
                    {
                        continue;
                    }
                    return (
                        "DUPLICATE".to_string(),
                        Some("L3_FINGERPRINT".to_string()),
                        Some(cand.clone()),
                        Some("can".to_string()),
                    );
                }
            }
        }

        // Camada 3b: índice por periódico (para registros fracos/_weak)
        if rec.tipo == "Revista" || rec.tipo == "Revista Científica" {
            let jkey = &rec._journal_key;
            if !jkey.is_empty() {
                if let Some(cands) = self.by_journal.get(jkey) {
                    for cand in cands {
                        if cand.sha256 == rec.sha256 {
                            continue;
                        }
                        if rec._issn.is_some()
                            && cand._issn.is_some()
                            && rec._issn != cand._issn
                        {
                            continue;
                        }
                        if is_structurally_compatible(rec, cand, false)
                            && _journal_serial_compatible(rec, cand)
                        {
                            return (
                                "DUPLICATE".to_string(),
                                Some("L3_FINGERPRINT".to_string()),
                                Some(cand.clone()),
                                Some("can".to_string()),
                            );
                        }
                    }
                }
            }
        }

        ("CANONICAL".to_string(), None, None, None)
    }
}

/// Normalizar ISSN opcional.
fn normalize_issn_opt(v: Option<&serde_json::Value>) -> Option<String> {
    v.and_then(|v| v.as_str())
        .map(|s| normalize_issn_str(s))
}

/// Normalizar DOI opcional.
fn normalize_doi_opt(v: Option<&serde_json::Value>) -> Option<String> {
    v.and_then(|v| v.as_str()).map(|s| normalize_doi_str(s))
}

/// Normalizar ISBN opcional.
fn normalize_isbn_opt(v: Option<&serde_json::Value>) -> Option<String> {
    v.and_then(|v| v.as_str()).map(|s| normalize_isbn_str(s))
}

/// Converter ISSN para forma normalizada (remove traços, upper).
fn normalize_issn_str(s: &str) -> String {
    let s = s.replace('-', "").replace(' ', "");
    if s.is_empty() {
        String::new()
    } else {
        s.to_uppercase()
    }
}

/// Converter DOI para forma normalizada (lowercase, sem prefixo http).
fn normalize_doi_str(s: &str) -> String {
    let s = s.trim().to_lowercase();
    let s = s.strip_prefix("https://doi.org/").unwrap_or(&s);
    let s = s.strip_prefix("http://doi.org/").unwrap_or(s);
    let s = s.strip_prefix("doi:").unwrap_or(s);
    s.to_string()
}

/// Converter ISBN para forma normalizada (ISBN-13).
fn normalize_isbn_str(s: &str) -> String {
    let s = s.replace('-', "").replace(' ', "");
    if s.is_empty() {
        String::new()
    } else {
        s
    }
}

/// Texto dobrado para comparação (sem acento, minusculas).
fn fold_text_for_sort(value: &str) -> String {
    let text: String = value.chars().flat_map(|c| c.to_lowercase()).collect();
    let decomposed: String = text
        .chars()
        .map(tomus_core::text_utils::accent_map_char)
        .collect();
    let cleaned: String = decomposed
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == ' ' { c } else { ' ' })
        .collect();
    cleaned.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Extrair ano de um valor opcional.
fn _parse_year_opt(y: Option<i64>) -> Option<i64> {
    y.and_then(|y| {
        let s = y.to_string();
        let re = regex::Regex::new(r"\b(1[5-9]\d\d|20[0-2]\d)\b").ok()?;
        re.captures(&s)
            .and_then(|c| c.get(1).map(|m| m.as_str().parse::<i64>().ok()))
            .flatten()
    })
}

/// Extrair (edicao, rev) de uma string de edicao.
fn _parse_edition_opt(
    ed_str: Option<&str>,
    title: &str,
    subtitle: &str,
    orig_filename: &str,
) -> (Option<i64>, i64) {
    let combined = fold_text_for_sort(&format!("{} {} {}", title, subtitle, orig_filename));
    let rev = if combined.contains("dsm 5 tr")
        || combined.contains("texto revisado")
        || combined.contains(" rev ")
    {
        1
    } else {
        0
    };
    if let Some(ed) = ed_str {
        let f_ed = fold_text_for_sort(ed);
        if f_ed != "nao especificada" && f_ed != "none" && f_ed != "null" && !f_ed.is_empty() {
            if let Some(caps) = regex::Regex::new(r"\b(\d{1,2})\b")
                .ok()
                .and_then(|r| r.captures(&f_ed))
            {
                if let Some(m) = caps.get(1) {
                    if let Ok(n) = m.as_str().parse::<i64>() {
                        if 1 <= n && n <= 50 {
                            return (Some(n), rev);
                        }
                    }
                }
            }
        }
    }
    let m_orig = regex::Regex::new(r"\b(\d{1,2})\s*(?:a|o)?\s*ed(?:icao)?\b")
        .ok()
        .and_then(|r| r.captures(orig_filename));
    if let Some(caps) = m_orig {
        if let Some(m) = caps.get(1) {
            if let Ok(n) = m.as_str().parse::<i64>() {
                if 1 <= n && n <= 50 {
                    return (Some(n), rev);
                }
            }
        }
    }
    if fold_text_for_sort(&format!("{} {}", title, subtitle)).contains("dsm 5") {
        return (Some(5), rev);
    }
    (None, rev)
}

/// Impressão digital do título.
fn _build_title_fingerprint(
    title: &str,
    subtitle: &str,
) -> (String, String, std::collections::HashSet<String>, bool) {
    let synthetic = std::collections::HashSet::from([
        "titulo de teste", "titulo teste", "livro de teste", "livro teste",
        "obra de teste", "obra teste",
    ]);
    let folded_title = fold_text_for_sort(title);
    if synthetic.contains(folded_title.as_str()) {
        return (folded_title.clone(), folded_title, std::collections::HashSet::new(), true);
    }

    let _disc_re = regex::Regex::new(r"\b(vol|volume|tomo|parte|livro|book|caderno|modulo|seminario|seminar)\b").unwrap();
    let _series_prefix_re = regex::Regex::new(r"^(obras?\s+completas?|obras?\s+psicologicas?\s+completas?|obras?\s+escolhidas?|o\s+seminario|el\s+seminario|seminario|colecao\s+os\s+pensadores)\b").unwrap();

    let t_clean = _disc_re.replace_all(&folded_title, " ").to_string();
    let t_clean = _series_prefix_re.replace_all(&t_clean, " ").to_string();
    let stopwords: std::collections::HashSet<&str> = std::collections::HashSet::from([
        "a","o","as","os","um","uma","uns","umas","de","da","do","das","dos","d","e","em","no","na","nos","nas","num","numa","para","pra","por","pelo","pela","pelos","pelas","com","sem","sobre","entre","ao","aos","à","às","the","of","and","in","on","for","to","an","la","le","les","el","los","las","del","des","du","un","une","und","der","die","das","ein","eine","y"
    ]);
    let t_tokens: Vec<String> = t_clean
        .split_whitespace()
        .filter(|t| !stopwords.contains(*t) && !regex::Regex::new(r"(1[5-9]|20)\d\d").unwrap().is_match(t))
        .map(|s| s.to_string())
        .collect();

    let s_clean = _disc_re.replace_all(&fold_text_for_sort(subtitle), " ").to_string();
    let s_clean = _series_prefix_re.replace_all(&s_clean, " ").to_string();
    let s_tokens: Vec<String> = s_clean
        .split_whitespace()
        .filter(|t| !stopwords.contains(*t) && !regex::Regex::new(r"(1[5-9]|20)\d\d").unwrap().is_match(t))
        .map(|s| s.to_string())
        .collect();

    let (t_tokens, s_tokens) = if t_tokens.is_empty() && !s_tokens.is_empty() {
        (s_tokens.clone(), Vec::new())
    } else {
        (t_tokens, s_tokens)
    };

    let mut full_tokens = t_tokens.clone();
    for t in &s_tokens {
        if !t_tokens.contains(t) {
            full_tokens.push(t.clone());
        }
    }
    let generic_subtitle: std::collections::HashSet<&str> = std::collections::HashSet::from([
        "obras","escolhidas","obras","completas","edicao","revista","ampliada","atualizada",
        "introducao","estudo","estudos","teoria","pratica","aplicacoes","volume","vol","livro","parte",
    ]);
    let sub_distinct: std::collections::HashSet<String> = s_tokens
        .iter()
        .filter(|t| !t_tokens.contains(t) && !generic_subtitle.contains(t.as_str()))
        .cloned()
        .collect();

    let main_key = t_tokens.join(" ");
    let full_key = full_tokens.join(" ");
    let is_weak = t_tokens.is_empty() || (t_tokens.len() == 1 && t_tokens[0].len() < 5);
    (main_key, full_key, sub_distinct, is_weak)
}

/// Extrair discriminadores estruturais (Guarda G1).
fn _extract_discriminators(
    title: &str,
    subtitle: &str,
    orig_filename: &str,
    volume_field: Option<&str>,
    number_field: Option<&str>,
    tipo: &str,
    _year: Option<i64>,
    is_serial: bool,
) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let _disc_re = regex::Regex::new(r"\b(vol|volume|tomo|parte|livro|book|caderno|modulo|seminario|seminar)\s*[:.-]?\s*0*(\d{1,3}|[ivxl]{1,6})\b").unwrap();
    let roman: std::collections::HashMap<&str, i64> = std::collections::HashMap::from([
        ("i",1),("ii",2),("iii",3),("iv",4),("v",5),("vi",6),("vii",7),("viii",8),
        ("ix",9),("x",10),("xi",11),("xii",12),("xiii",13),("xiv",14),("xv",15),
        ("xvi",16),("xvii",17),("xviii",18),("xix",19),("xx",20),("xxi",21),
        ("xxii",22),("xxiii",23),("xxiv",24),("xxv",25),("xxvi",26),("xxvii",27),
    ]);
    let audience: std::collections::HashMap<&str, &str> = std::collections::HashMap::from([
        ("paciente","paciente"),("pacientes","paciente"),("cliente","paciente"),("clientes","paciente"),
        ("terapeuta","terapeuta"),("terapeutas","terapeuta"),("clinico","terapeuta"),
        ("aluno","aluno"),("estudante","aluno"),("professor","professor"),
        ("exercicios","exercicios"),("workbook","exercicios"),
        ("instrutor","professor"),("facilitador","professor"),("cuidador","cuidador"),
    ]);

    for text in [title, subtitle] {
        let folded = fold_text_for_sort(text);
        for caps in _disc_re.captures_iter(&folded) {
            let kind = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            let val = caps.get(2).map(|m| m.as_str()).unwrap_or("");
            let kind = match kind {
                "vol"|"volume"|"tomo"|"v" => "vol",
                "parte"|"part"|"pt"|"caderno"|"modulo" => "part",
                "livro"|"book" => "livro",
                "seminario"|"seminar" => "livro",
                _ => kind,
            };
            let num_val = if val.chars().all(|c| c.is_ascii_digit()) {
                val.parse::<i64>().unwrap_or(0)
            } else {
                *roman.get(val).unwrap_or(&0)
            };
            if num_val > 0 && num_val <= 60 {
                out.entry(kind.to_string()).or_insert_with(|| num_val.to_string());
            }
        }
        for tok in folded.split_whitespace() {
            if let Some(&v) = audience.get(tok) {
                out.entry("aud".to_string()).or_insert_with(|| v.to_string());
            }
        }
    }

    // Volume de volume_field
    if let Some(vf) = volume_field {
        let vf_folded = fold_text_for_sort(vf);
        if let Some(caps) = regex::Regex::new(r"\b(\d{1,2})\b").ok().and_then(|r| r.captures(&vf_folded)) {
            if let Some(m) = caps.get(1) {
                if let Ok(n_int) = m.as_str().parse::<i64>() {
                    let ctx = fold_text_for_sort(&format!("{} {} {}", title, subtitle, orig_filename));
                    if n_int >= 1 && n_int <= 4
                        || ctx.contains("vol") || ctx.contains("volume") || ctx.contains("tomo")
                        || ctx.contains("seminario") || ctx.contains("obras completas") || ctx.contains("oc ")
                    {
                        out.entry("vol".to_string()).or_insert_with(|| n_int.to_string());
                    }
                }
            }
        } else if let Some(&rn) = roman.get(vf_folded.as_str()) {
            out.entry("vol".to_string()).or_insert_with(|| rn.to_string());
        }
    }

    // Issue
    let mut issue_val: Option<String> = None;
    if let Some(nf) = number_field {
        let nf_folded = fold_text_for_sort(nf);
        if let Some(caps) = regex::Regex::new(r"\b(\d{1,4})\b").ok().and_then(|r| r.captures(&nf_folded)) {
            if let Some(m) = caps.get(1) {
                if let Ok(n_int) = m.as_str().parse::<i64>() {
                    if !(1900..=2099).contains(&n_int) {
                        issue_val = Some(n_int.to_string());
                    }
                }
            }
        }
    }
    if issue_val.is_none() {
        for text in [title, subtitle, orig_filename] {
            let folded = fold_text_for_sort(text);
            if let Some(caps) = regex::Regex::new(r"\b(n\.|no\.|num|numero|nro|issue|iss\.|fasc|fasciculo|ed\.|edicao)\s*[:.-]?\s*0*(\d{1,4})\b").ok().and_then(|r| r.captures(&folded)) {
                let disc_word = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                if disc_word == "ed." || disc_word == "edicao" {
                    if !is_serial && tipo != "Revista Científica" {
                        continue;
                    }
                }
                let val = caps.get(2).map(|m| m.as_str()).unwrap_or("");
                if let Ok(n_int) = val.parse::<i64>() {
                    if !(1900..=2099).contains(&n_int) {
                        issue_val = Some(n_int.to_string());
                        break;
                    }
                }
            }
        }
    }
    if let Some(iv) = issue_val {
        out.insert("issue".to_string(), iv);
    }

    // Numero isolado no fim do título/filename para periódicos
    if is_serial || tipo == "Revista Científica" {
        for text in [title, orig_filename] {
            let folded = fold_text_for_sort(text);
            if let Some(caps) = regex::Regex::new(r"(?:#|n(?:o|\.)?\s*)?0*(\d{1,4})\s*$").ok().and_then(|r| r.captures(&folded)) {
                if let Some(m) = caps.get(1) {
                    if let Ok(n_int) = m.as_str().parse::<i64>() {
                        if !(1900..=2099).contains(&n_int) {
                            out.entry("issue".to_string()).or_insert_with(|| n_int.to_string());
                            break;
                        }
                    }
                }
            }
        }
    }

    // period_m
    if is_serial || tipo == "Revista Científica" {
        for text in [title, subtitle, orig_filename] {
            let folded = fold_text_for_sort(text);
            let period_re = regex::Regex::new(r"\b(jan|fev|mar|abr|mai|jun|jul|ago|set|out|nov|dez|january|february|march|april|may|june|july|august|september|october|november|december|\d{1,2}/\d{4})\b").unwrap();
            if let Some(caps) = period_re.captures(&folded) {
                let tok = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                if tok.contains('/') {
                    out.entry("period_m".to_string()).or_insert_with(|| tok.to_string());
                } else {
                    let mes_map: std::collections::HashMap<&str, &str> = std::collections::HashMap::from([
                        ("jan","01"),("fev","02"),("mar","03"),("abr","04"),("mai","05"),("jun","06"),
                        ("jul","07"),("ago","08"),("set","09"),("out","10"),("nov","11"),("dez","12"),
                        ("january","01"),("february","02"),("march","03"),("april","04"),("may","05"),("june","06"),
                        ("july","07"),("august","08"),("september","09"),("october","10"),("november","11"),("december","12"),
                    ]);
                    if let Some(&m) = mes_map.get(tok) {
                        out.entry("period_m".to_string()).or_insert_with(|| m.to_string());
                    }
                }
                break;
            }
        }
    }

    // Orig filename discriminators
    let orig_stem = std::path::Path::new(orig_filename)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let orig_stem = regex::Regex::new(r"\(\d+\)$")
        .unwrap()
        .replace_all(&orig_stem, "")
        .to_string();
    let folded_orig = fold_text_for_sort(&orig_stem);
    let f_orig = _FILENAME_NOISE_RE.replace_all(&folded_orig, " ");
    for caps in _disc_re.captures_iter(&f_orig) {
        let kind = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let val = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        let kind = match kind {
            "vol"|"volume"|"tomo"|"v" => "vol",
            "parte"|"part"|"pt"|"caderno"|"modulo" => "part",
            "livro"|"book" => "livro",
            _ => kind,
        };
        let num_val = if val.chars().all(|c| c.is_ascii_digit()) {
            val.parse::<i64>().unwrap_or(0)
        } else {
            *roman.get(val).unwrap_or(&0)
        };
        if num_val > 0 && num_val <= 40 {
            if kind == "livro" && f_orig.contains("colecao") && !f_orig.contains("seminario") {
                continue;
            }
            out.entry(kind.to_string()).or_insert_with(|| num_val.to_string());
        } else if let Some(&rn) = roman.get(val) {
            out.entry(kind.to_string()).or_insert_with(|| rn.to_string());
        }
    }
    for tok in f_orig.split_whitespace() {
        if let Some(&v) = audience.get(tok) {
            out.entry("aud".to_string()).or_insert_with(|| v.to_string());
        }
    }
    out
}

static _FILENAME_NOISE_RE: once_cell::sync::Lazy<regex::Regex> = once_cell::sync::Lazy::new(|| {
    regex::Regex::new(r"\b(z library|zlibrary|pdfdrive|libgen|completo|www|pdf|ebook|scan|copia)\b").unwrap()
});

/// Guardas G1 (discriminadores), G2 (proporção de páginas) e G3 (subtítulos).
pub fn is_structurally_compatible(
    a: &Record,
    b: &Record,
    via_identifier: bool,
) -> bool {
    let a_rev = _tipo_eh_revista(a);
    let b_rev = _tipo_eh_revista(b);
    if a_rev != b_rev {
        return false;
    }

    for k in ["part", "aud", "livro"] {
        let va = a._disc.get(k);
        let vb = b._disc.get(k);
        if va != vb {
            return false;
        }
    }

    // Guarda G4
    if a._disc.get("issue") != b._disc.get("issue") {
        return false;
    }
    if let (Some(va), Some(vb)) = (a._disc.get("vol"), b._disc.get("vol")) {
        if va != vb {
            return false;
        }
    }
    if (a._disc.contains_key("vol")) != (b._disc.contains_key("vol")) {
        let a_title = fold_text_for_sort(&a.titulo);
        if a_title.contains("seminario") || a_title.contains("obras completas") || a_title.contains("colecao") {
            return false;
        }
    }

    let a_serial = a._is_serial;
    let b_serial = b._is_serial;
    if a_serial || b_serial {
        if a._disc.get("vol") != b._disc.get("vol") {
            return false;
        }
        if let (Some(va), Some(vb)) = (a._disc.get("period_m"), b._disc.get("period_m")) {
            if va != vb {
                return false;
            }
        }
        if let (Some(ya), Some(yb)) = (a._year, b._year) {
            if ya != yb {
                return false;
            }
        }
        if let (Some(ea), Some(eb)) = (a._ed, b._ed) {
            if ea != eb {
                return false;
            }
        }
    }

    // G2: proporção de páginas
    if let (Some(pa), Some(pb)) = (a._pages, b._pages) {
        if pa > 0 && pb > 0 {
            let ratio = pa.min(pb) as f64 / pa.max(pb) as f64;
            if ratio < MIN_PAGE_RATIO {
                return false;
            }
        }
    }

    // G3: subtítulos
    let sa = &a._sub_tokens;
    let sb = &b._sub_tokens;
    if !sa.is_empty() && !sb.is_empty() && sa.is_disjoint(sb) {
        let tkey_words = a._tkey.split_whitespace().count();
        if tkey_words <= 3 {
            return false;
        }
    }

    if via_identifier {
        let ta: std::collections::HashSet<&str> = a._tkey.split_whitespace().collect();
        let tb: std::collections::HashSet<&str> = b._tkey.split_whitespace().collect();
        let inter = ta.intersection(&tb).count();
        let union = ta.union(&tb).count();
        let jacc = if union > 0 { inter as f64 / union as f64 } else { 0.0 };
        let same_author = !a._akey.is_empty() && a._akey == b._akey;
        if jacc < 0.70 && !(same_author && jacc >= 0.50) && a._fkey != b._fkey {
            return false;
        }
    }

    true
}

/// Comparar duas versões da mesma obra (DUPLICATE vs OBSOLETE).
pub fn compare_editions(
    inc: &Record,
    can: &Record,
) -> (String, String) {
    let yr_inc = inc._year;
    let yr_can = can._year;
    let ed_inc = inc._ed;
    let rev_inc = inc._rev;
    let ed_can = can._ed;
    let rev_can = can._rev;

    if let (Some(yi), Some(yc)) = (yr_inc, yr_can) {
        if yi != yc {
            return if yi > yc {
                ("OBSOLETE".to_string(), "inc".to_string())
            } else {
                ("OBSOLETE".to_string(), "can".to_string())
            };
        }
    }

    if let (Some(ei), Some(ec)) = (ed_inc, ed_can) {
        if (ei, rev_inc) != (ec, rev_can) {
            return if (ei, rev_inc) > (ec, rev_can) {
                ("OBSOLETE".to_string(), "inc".to_string())
            } else {
                ("OBSOLETE".to_string(), "can".to_string())
            };
        }
    }

    if (yr_inc.is_some()) != (yr_can.is_some()) {
        return if yr_inc.is_some() {
            ("OBSOLETE".to_string(), "inc".to_string())
        } else {
            ("OBSOLETE".to_string(), "can".to_string())
        };
    }

    ("DUPLICATE".to_string(), "can".to_string())
}

fn _tipo_eh_revista(rec: &Record) -> bool {
    rec.tipo == "Revista" || rec.tipo == "Revista Científica"
}

fn _issn_issue_compatible(a: &Record, b: &Record) -> bool {
    if a._disc.get("issue") != b._disc.get("issue") {
        return false;
    }
    let vol_ok = match (a._disc.get("vol"), b._disc.get("vol")) {
        (Some(va), Some(vb)) => va == vb,
        _ => true,
    };
    if !vol_ok {
        return false;
    }
    let yr_ok = match (a._year, b._year) {
        (Some(ya), Some(yb)) => ya == yb,
        _ => true,
    };
    if !yr_ok {
        return false;
    }
    let des_ok = match (a._issue_designation.as_deref(), b._issue_designation.as_deref()) {
        (Some(da), Some(db)) => da == db,
        _ => true,
    };
    if !des_ok {
        return false;
    }
    let sup_ok = match (a._supplement.as_deref(), b._supplement.as_deref()) {
        (Some(sa), Some(sb)) => sa == sb,
        _ => true,
    };
    if !sup_ok {
        return false;
    }
    let ja = &a._journal_canonical;
    let jb = &b._journal_canonical;
    if !ja.is_empty() && !jb.is_empty() && ja != jb {
        return false;
    }
    true
}

fn _journal_serial_compatible(a: &Record, b: &Record) -> bool {
    let ja = &a._journal_canonical;
    let jb = &b._journal_canonical;
    if ja.is_empty() || jb.is_empty() || ja != jb {
        return false;
    }
    _issn_issue_compatible(a, b)
}

