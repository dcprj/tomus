//! Front matter YAML, trilha de auditoria e referência ABNT NBR 6023.
//! Porte de `src/tomus/storage/companion.py` para Rust.
//! TODAS as funções são puras (sem I/O): recebem dados, retornam String.

use chrono::Local;
use tomus_core::periodicals::is_redundant_issue_designation;
use tomus_core::prompts::is_institutional_author;


/// Extrair o sobrenome e colocá-lo em maiúsculas (equivalente a `_sobrenome_maiusculo`).
pub fn _sobrenome_maiusculo(autor: &str) -> String {
    let autor = autor.trim();
    if autor.is_empty() {
        return String::new();
    }
    if is_institutional_author(autor) {
        let trimmed = autor.trim();
        if trimmed.to_lowercase().starts_with("brasil") {
            let resto = trimmed[6..].trim();
            let resto = resto.trim_start_matches(['.', ',', ' ']);
            if resto.is_empty() {
                return "BRASIL".to_string();
            }
            return format!("BRASIL. {}", resto);
        }
        return trimmed.to_uppercase();
    }
    if autor.contains(',') {
        let partes: Vec<&str> = autor.splitn(2, ',').collect();
        let sobrenome = partes[0].trim().to_uppercase();
        let nome = partes.get(1).map(|s| s.trim()).unwrap_or("");
        return format!("{}, {}", sobrenome, nome);
    }
    let partes: Vec<&str> = autor.split_whitespace().collect();
    if partes.len() == 1 {
        return partes[0].to_uppercase();
    }
    let sobrenome = partes.last().unwrap().to_uppercase();
    let nome = partes[..partes.len() - 1].join(" ");
    format!("{}, {}", sobrenome, nome)
}

/// Converter um único autor para o formato ABNT.
pub fn format_abnt_author(author: &str) -> String {
    _sobrenome_maiusculo(author)
}

/// Formatar lista de autores segundo ABNT NBR 6023.
pub fn format_abnt_authors(authors: &[String]) -> String {
    if authors.is_empty() {
        return String::new();
    }
    let autores_formatados: Vec<String> = authors
        .iter()
        .filter(|a| !a.trim().is_empty())
        .map(|a| _sobrenome_maiusculo(a))
        .filter(|s| !s.is_empty())
        .collect();
    if autores_formatados.is_empty() {
        return String::new();
    }
    match autores_formatados.len() {
        1 => format!("{}.", autores_formatados[0]),
        2 => format!("{}; {}.", autores_formatados[0], autores_formatados[1]),
        3 => format!(
            "{}; {}; {}.",
            autores_formatados[0], autores_formatados[1], autores_formatados[2]
        ),
        _ => format!("{} et al.", autores_formatados[0]),
    }
}

/// Deixar a primeira palavra do título em caixa alta (equivalente a `_primeira_palavra_maiuscula`).
fn _primeira_palavra_maiuscula(titulo: &str) -> String {
    let mut partes = titulo.splitn(2, |c: char| c.is_whitespace());
    match (partes.next(), partes.next()) {
        (Some(primeira), Some(resto)) => format!("{} {}", primeira.to_uppercase(), resto),
        (Some(primeira), None) => primeira.to_uppercase(),
        (None, _) => String::new(),
    }
}

/// Obter um campo opcional do classification como String, com fallback PT/EN.
fn opt_str<'a>(classification: &'a serde_json::Value, chaves: &[&str]) -> Option<String> {
    for chave in chaves {
        if let Some(v) = classification.get(chave) {
            if v.is_null() {
                continue;
            }
            return Some(v.as_str().unwrap_or("").to_string());
        }
    }
    None
}

/// Obter um campo numérico opcional como i64.
fn opt_i64<'a>(classification: &'a serde_json::Value, chaves: &[&str]) -> Option<i64> {
    for chave in chaves {
        if let Some(v) = classification.get(chave) {
            if v.is_null() {
                continue;
            }
            return v.as_i64();
        }
    }
    None
}

/// Gerar referência bibliográfica completa segundo ABNT NBR 6023.
pub fn format_abnt_reference(classification: &serde_json::Value) -> String {
    let authors: Vec<String> = classification
        .get("authors")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let title = opt_str(classification, &["titulo", "title"]).unwrap_or_default();
    let subtitle = opt_str(classification, &["subtitulo", "subtitle"]).unwrap_or_default();
    let year = opt_i64(classification, &["ano", "year"]);
    let edition = opt_str(classification, &["edicao", "edition"]);
    let city = opt_str(classification, &["cidade", "city"]);
    let publisher = opt_str(classification, &["editora", "publisher"]);
    let journal_name = opt_str(classification, &["periodico", "journal_name"]);
    let volume = opt_str(classification, &["volume"]);
    let volume_label = opt_str(classification, &["rotulo_volume", "volume_label"]);
    let number = opt_str(classification, &["numero", "number"]);
    let pages = opt_str(classification, &["paginas", "pages"]);
    let doi = opt_str(classification, &["doi"]);
    let isbn = opt_str(classification, &["isbn"]);
    let tipo = opt_str(classification, &["tipo"]).unwrap_or_default();

    let autores_texto = format_abnt_authors(&authors);
    let autores_texto = autores_texto.trim().trim_end_matches('.');

    let title = if title.is_empty() { "Sem título" } else { title.trim() };

    let mut partes: Vec<String> = Vec::new();

    if tipo == "Artigo" && journal_name.is_some() {
        if !autores_texto.is_empty() {
            partes.push(autores_texto.to_string());
        }

        let journal = journal_name.as_deref().unwrap_or("");
        let art_title = if !subtitle.is_empty() {
            format!("{}: {}", title, subtitle)
        } else {
            title.to_string()
        };
        let art_title = if autores_texto.is_empty() {
            _primeira_palavra_maiuscula(&art_title)
        } else {
            art_title.trim_end_matches('.').to_string()
        };
        partes.push(art_title.trim_end_matches('.').to_string());

        let mut j_parts: Vec<String> = vec![format!("**{}**", journal)];
        if let Some(c) = &city {
            j_parts.push(c.clone());
        }
        if let Some(v) = &volume {
            let v_str = if v.to_lowercase().starts_with("v.") {
                v.clone()
            } else {
                format!("v. {}", v)
            };
            j_parts.push(v_str);
        }
        if let Some(n) = &number {
            let n_str = if n.to_lowercase().starts_with("n.") {
                n.clone()
            } else {
                format!("n. {}", n)
            };
            j_parts.push(n_str);
        }
        if let Some(p) = &pages {
            let p_str = if p.to_lowercase().starts_with("p.") {
                p.clone()
            } else {
                format!("p. {}", p)
            };
            j_parts.push(p_str);
        }
        if let Some(y) = year {
            j_parts.push(y.to_string());
        }

        partes.push(j_parts.join(", "));
    } else if tipo == "Revista" || tipo == "Revista Científica" {
        // Ramo de fascículo (NBR 6023:2025, §7.7.3) ANTES do livro.
        // Inicia pelo periódico em caixa alta. NÃO incluir autores antes do periódico.
        partes = Vec::new();
        let jn = journal_name.as_deref().unwrap_or(title);
        partes.push(format!("**{}**.", jn.to_uppercase()));
        let mut editorial_parts: Vec<String> = Vec::new();
        if let Some(c) = &city {
            editorial_parts.push(c.clone());
        }
        if let Some(p) = &publisher {
            editorial_parts.push(format!(": {}", p));
        }
        if let Some(v) = &volume {
            let v_str = v.clone();
            let use_ano = volume_label
                .as_ref()
                .map(|vl| vl.trim().to_lowercase().starts_with("ano"))
                .unwrap_or(false);
            if use_ano {
                editorial_parts.push(format!(", ano {}", v_str));
            } else {
                let v_fmt = if v_str.to_lowercase().starts_with("v.") {
                    v_str.clone()
                } else {
                    format!("v. {}", v_str)
                };
                editorial_parts.push(format!(", {}", v_fmt));
            }
        }
        if let Some(n) = &number {
            let n_fmt = if n.to_lowercase().starts_with("n.") {
                n.clone()
            } else {
                format!("n. {}", n)
            };
            editorial_parts.push(format!(", {}", n_fmt));
        }
        // Mês por extenso (abreviado) se disponível.
        if let Some(m) = opt_i64(classification, &["publication_month"]) {
            let mes_map: &[(&str, &str)] = &[
                ("1", "jan."), ("2", "fev."), ("3", "mar."), ("4", "abr."),
                ("5", "mai."), ("6", "jun."), ("7", "jul."), ("8", "ago."),
                ("9", "set."), ("10", "out."), ("11", "nov."), ("12", "dez."),
            ];
            let m_str = m.to_string();
            if let Some(abrev) = mes_map.iter().find(|(k, _)| *k == m_str).map(|(_, v)| *v) {
                editorial_parts.push(format!(", {}", abrev));
            }
        }
        if let Some(y) = year {
            editorial_parts.push(format!(", {}", y));
        }
        // Designação de suplemento/especial após a data.
        let designation = opt_str(classification, &["issue_designation", "designacao_fasciculo"]);
        let supplement = opt_str(classification, &["supplement"]);
        if let Some(supp) = &supplement {
            editorial_parts.push(format!(", suplemento {}", supp));
        } else if let Some(desig) = &designation {
            let num_ref = number.as_deref().unwrap_or("");
            if !is_redundant_issue_designation(desig, num_ref) {
                editorial_parts.push(format!(", {}", desig));
            }
        }

        let editorial = editorial_parts.join("").trim_start_matches(&[':', ','][..]).to_string();
        partes.push(editorial);
    } else {
        if !autores_texto.is_empty() {
            partes.push(autores_texto.to_string());
        }

        let mut titulo_formatado = format!("**{}**", title);
        if !subtitle.is_empty() {
            titulo_formatado = format!("{}: {}", titulo_formatado, subtitle);
        }
        if autores_texto.is_empty() {
            titulo_formatado = _primeira_palavra_maiuscula(&titulo_formatado);
        }
        partes.push(titulo_formatado.trim_end_matches('.').to_string());

        if let Some(ed) = &edition {
            let ed_str = if ed.ends_with("ed.") {
                ed.clone()
            } else {
                format!("{}.", ed.trim_end_matches('.'))
            };
            partes.push(ed_str);
        }

        let mut imprint_parts: Vec<String> = Vec::new();
        match (&city, &publisher) {
            (Some(c), Some(p)) => imprint_parts.push(format!("{}: {}", c, p)),
            (None, Some(p)) => imprint_parts.push(format!("[S.l.]: {}", p)),
            (Some(c), None) => imprint_parts.push(format!("{}: [s.n.]", c)),
            _ => {}
        }
        if let Some(y) = year {
            if let Some(first) = imprint_parts.first_mut() {
                first.push_str(&format!(", {}", y));
            } else {
                imprint_parts.push(y.to_string());
            }
        }
        if let Some(first) = imprint_parts.first() {
            partes.push(first.clone());
        }

        if let Some(p) = &pages {
            let p_str = if p.chars().all(|c| c.is_ascii_digit()) {
                format!("{} p.", p)
            } else {
                p.clone()
            };
            partes.push(p_str);
        }
    }

    let partes_limpas: Vec<String> = partes
        .iter()
        .filter(|p| !p.is_empty())
        .map(|p| p.trim().trim_end_matches('.').to_string())
        .collect();
    let mut referencia = partes_limpas.join(". ");
    if !referencia.is_empty() && !referencia.ends_with('.') {
        referencia.push('.');
    }

    if let Some(d) = &doi {
        let d_clean = d.trim();
        let doi_url = if d_clean.starts_with("http") {
            d_clean.to_string()
        } else {
            format!("https://doi.org/{}", d_clean)
        };
        referencia.push_str(&format!(" Disponível em: {}.", doi_url));
    }
    if let Some(i) = &isbn {
        referencia.push_str(&format!(" ISBN {}.", i.trim()));
    }

    referencia
}

/// Gerar o bloco YAML auditoria padronizado para front matter.
pub fn _auditoria_bloco(
    status_atual: &str,
    transicoes: Option<&[serde_json::Value]>,
    usuario_responsavel: Option<&str>,
    data_ultima_alteracao: Option<&str>,
) -> Vec<String> {
    let agora = data_ultima_alteracao
        .map(|s| s.to_string())
        .unwrap_or_else(|| Local::now().format("%Y-%m-%d %H:%M:%S").to_string());

    let mut transicoes = transicoes.unwrap_or(&[]).to_vec();
    if transicoes.is_empty() {
        transicoes.push(serde_json::json!({
            "de": "",
            "para": status_atual,
            "data": agora,
            "motivo": ""
        }));
    }
    let usuario = usuario_responsavel.unwrap_or("local").trim();
    let usuario = if usuario.is_empty() { "local" } else { usuario };

    let mut lines: Vec<String> = Vec::new();
    lines.push("auditoria:".to_string());
    lines.push(format!("  status_atual: '{}'", status_atual));
    lines.push("  historico:".to_string());
    for t in transicoes {
        lines.push("    - {".to_string());
        let de = t.get("de").and_then(|v| v.as_str()).unwrap_or("");
        let para = t.get("para").and_then(|v| v.as_str()).unwrap_or("");
        let data = t.get("data").and_then(|v| v.as_str()).unwrap_or(&agora);
        let motivo = t.get("motivo").and_then(|v| v.as_str()).unwrap_or("");
        lines.push(format!("        de: '{}',", de));
        lines.push(format!("        para: '{}',", para));
        lines.push(format!("        data: '{}',", data));
        lines.push(format!("        motivo: '{}'", motivo));
        lines.push("    }".to_string());
    }
    lines.push(format!("  usuario_responsavel: '{}'", usuario));
    lines.push(format!("  data_ultima_alteracao: '{}'", agora));
    lines
}

/// Gerar o conteúdo Markdown completo do arquivo companheiro.
pub fn generate_companion_markdown(
    _destination_path: &std::path::Path,
    source_path: &std::path::Path,
    sha256: &str,
    classification: &serde_json::Value,
    used_ocr: bool,
    usuario_responsavel: Option<&str>,
    transicoes_auditoria: Option<&[serde_json::Value]>,
) -> String {
    let _ = _destination_path;
    let authors: Vec<String> = classification
        .get("authors")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let title = opt_str(classification, &["titulo", "title"]).unwrap_or_default();
    let subtitle = opt_str(classification, &["subtitulo", "subtitle"]).unwrap_or_default();
    let year = opt_i64(classification, &["ano", "year"]);
    let publisher = opt_str(classification, &["editora", "publisher"]);
    let city = opt_str(classification, &["cidade", "city"]);
    let edition = opt_str(classification, &["edicao", "edition"]);
    let journal_name = opt_str(classification, &["periodico", "journal_name"]);
    let volume = opt_str(classification, &["volume"]);
    let number = opt_str(classification, &["numero", "number"]);
    let pages = opt_str(classification, &["paginas", "pages"]);
    let paginas_pdf = opt_i64(classification, &["paginas_pdf"]);
    let grande_area = opt_str(classification, &["grande_area"]).unwrap_or_default();
    let area_basica = opt_str(classification, &["area_basica"]).unwrap_or_default();
    let subarea = opt_str(classification, &["subarea"]).unwrap_or_default();
    let especialidade = opt_str(classification, &["especialidade"]).unwrap_or_default();
    let tipo = opt_str(classification, &["tipo"]).unwrap_or_default();
    let doi = opt_str(classification, &["doi"]);
    let isbn = opt_str(classification, &["isbn"]);
    let confidence_score = classification
        .get("confidence_score")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let now = Local::now();
    let organized_at = now.format("%Y-%m-%d %H:%M:%S").to_string();
    let data_amigavel = now.format("%d/%m/%Y às %H:%M:%S").to_string();

    let mut lines: Vec<String> = Vec::new();
    lines.push("---".to_string());
    lines.push("status: 'organizado'".to_string());
    lines.extend(_auditoria_bloco(
        "organizado",
        transicoes_auditoria,
        usuario_responsavel,
        Some(&organized_at),
    ));
    lines.push(format!("titulo: '{}'", title));
    if !subtitle.is_empty() {
        lines.push(format!("subtitulo: '{}'", subtitle));
    }
    if !authors.is_empty() {
        lines.push("autores:".to_string());
        for a in &authors {
            lines.push(format!("  - '{}'", a));
        }
    }
    if let Some(y) = year {
        lines.push(format!("ano: {}", y));
    }
    if let Some(p) = &publisher {
        lines.push(format!("editora: '{}'", p));
    }
    if let Some(c) = &city {
        lines.push(format!("cidade: '{}'", c));
    }
    if let Some(e) = &edition {
        lines.push(format!("edicao: '{}'", e));
    }
    if let Some(j) = &journal_name {
        lines.push(format!("periodico: '{}'", j));
    }
    if let Some(v) = &volume {
        lines.push(format!("volume: '{}'", v));
    }
    if let Some(n) = &number {
        lines.push(format!("numero: '{}'", n));
    }
    if let Some(p) = &pages {
        lines.push(format!("paginas: '{}'", p));
    }
    if let Some(pp) = paginas_pdf {
        lines.push(format!("paginas_pdf: {}", pp));
    }
    if let Some(d) = &doi {
        lines.push(format!("doi: '{}'", d));
    }
    if let Some(i) = &isbn {
        lines.push(format!("isbn: '{}'", i));
    }
    if let Some(m) = opt_i64(classification, &["publication_month"]) {
        lines.push(format!("mes: {}", m));
    }
    if let Some(m) = opt_i64(classification, &["publication_month_end"]) {
        lines.push(format!("mes_final: {}", m));
    }
    if let Some(y) = opt_i64(classification, &["ano_final", "publication_year_end"]) {
        lines.push(format!("ano_final: {}", y));
    }
    if let Some(i) = opt_str(classification, &["issn"]) {
        lines.push(format!("issn: '{}'", i));
    }
    if let Some(j) = opt_str(classification, &["journal_genre"]) {
        lines.push(format!("natureza_editorial: '{}'", j));
    }
    if let Some(v) = opt_str(classification, &["volume_label"]) {
        lines.push(format!("rotulo_volume: '{}'", v));
    }
    if let Some(d) = opt_str(classification, &["issue_designation"]) {
        lines.push(format!("designacao_fasciculo: '{}'", d));
    }
    if let Some(e) = opt_str(classification, &["serial_evidence"]) {
        lines.push(format!("evidencia_serial: '{}'", e));
    }
    lines.push(format!("grande_area: '{}'", grande_area));
    lines.push(format!("area_basica: '{}'", area_basica));
    lines.push(format!("subarea: '{}'", subarea));
    lines.push(format!("especialidade: '{}'", especialidade));
    lines.push(format!("tipo: '{}'", tipo));
    lines.push(format!("sha256: {}", sha256));
    lines.push(format!("indice_confianca: {}", confidence_score));
    lines.push(format!("utilizou_ocr: {}", used_ocr));
    lines.push(format!(
        "arquivo_origem: '{}'",
        source_path.file_name().unwrap_or_default().to_string_lossy()
    ));
    lines.push(format!("organizado_em: '{}'", organized_at));
    lines.push("---".to_string());
    lines.push(String::new());

    lines.push(format!("# {}", title));
    lines.push(String::new());
    let referencia = format_abnt_reference(classification);
    lines.push("## Referência Bibliográfica (ABNT NBR 6023)".to_string());
    lines.push(String::new());
    lines.push(referencia);
    lines.push(String::new());
    lines.push("## Metadados do Arquivo".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- **Área Temática:** {} / {} / {} / {}",
        grande_area, area_basica, subarea, especialidade
    ));
    lines.push(format!("- **Tipo de Documento:** {}", tipo));
    if let Some(j) = &journal_name {
        lines.push(format!("- **Periódico / Revista:** {}", j));
    }
    if volume.is_some() || number.is_some() {
        let vol_str = volume.as_deref().filter(|v| !v.to_lowercase().starts_with("v."));
        let vol_display = vol_str.map_or_else(|| volume.as_deref().unwrap_or("").to_string(), |v| format!("v. {}", v));
        let num_str = number.as_deref().filter(|n| !n.to_lowercase().starts_with("n."));
        let num_display = num_str.map_or_else(|| number.as_deref().unwrap_or("").to_string(), |n| format!("n. {}", n));
        let vol_num: Vec<&str> = [vol_display.as_str(), num_display.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect();
        lines.push(format!("- **Volume / Fascículo:** {}", vol_num.join(", ")));
    }
    if let Some(p) = &publisher {
        lines.push(format!("- **Editora / Publicador:** {}", p));
    }
    if let Some(c) = &city {
        lines.push(format!("- **Local de Publicação:** {}", c));
    }
    if let Some(e) = &edition {
        lines.push(format!("- **Edição:** {}", e));
    }
    if let Some(p) = &pages {
        lines.push(format!("- **Páginas:** {}", p));
    }
    if let Some(pp) = paginas_pdf {
        lines.push(format!("- **Páginas do PDF:** {}", pp));
    }
    if let Some(d) = &doi {
        let d_clean = d.trim();
        let doi_url = if d_clean.starts_with("http") {
            d_clean.to_string()
        } else {
            format!("https://doi.org/{}", d_clean)
        };
        lines.push(format!("- **DOI:** {}", doi_url));
    }
    if let Some(i) = &isbn {
        lines.push(format!("- **ISBN:** {}", i));
    }
    lines.push(format!(
        "- **Arquivo Original:** {}",
        source_path.file_name().unwrap_or_default().to_string_lossy()
    ));
    lines.push(format!("- **SHA-256:** {}", sha256));
    lines.push(format!("- **Organizado em:** {}", data_amigavel));

    lines.join("\n") + "\n"
}

/// Resolver caminhos exibíveis do canônico.
fn _resolve_canonical_paths(
    canonical_dest: &std::path::Path,
    target_dir: Option<&std::path::Path>,
) -> (String, String) {
    if let Some(target_dir) = target_dir {
        if let Ok(canonical_rel) = canonical_dest.strip_prefix(target_dir) {
            let canonical_path = canonical_rel.to_string_lossy().replace('\\', "/");
            let canonical_md = std::path::Path::new(&canonical_path)
                .with_extension("md")
                .to_string_lossy()
                .replace('\\', "/");
            return (canonical_path, canonical_md);
        }
        let canonical_path = canonical_dest.to_string_lossy().replace('\\', "/");
        let canonical_md = canonical_dest
            .with_extension("md")
            .to_string_lossy()
            .replace('\\', "/");
        return (canonical_path, canonical_md);
    }
    let canonical_path = canonical_dest.to_string_lossy().replace('\\', "/");
    let canonical_md = canonical_dest
        .with_extension("md")
        .to_string_lossy()
        .replace('\\', "/");
    (canonical_path, canonical_md)
}

/// Normalizar identificador de camada de detecção para pt-BR.
fn _traduzir_camada_deteccao(match_layer: &str) -> String {
    let raw = match_layer.trim();
    match raw {
        "L3_FINGERPRINT" => "L3_IMPRESSAO_DIGITAL".to_string(),
        "L2_IDENTIFIER" => "L2_IDENTIFICADOR".to_string(),
        _ => raw.to_string(),
    }
}

pub fn generate_manual_review_companion_markdown(
    _destination_path: &std::path::Path,
    source_path: &std::path::Path,
    sha256: &str,
    motivo: &str,
    classificacao: Option<&serde_json::Value>,
    usuario_responsavel: Option<&str>,
) -> String {
    let agora = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let data_detectada = agora.clone();
    let default_cls = serde_json::json!({});
    let cls = classificacao.unwrap_or(&default_cls);

    let title = opt_str(cls, &["titulo", "title"])
        .unwrap_or_else(|| source_path.file_name().unwrap_or_default().to_string_lossy().to_string());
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
    let year = opt_i64(cls, &["ano", "year"]);
    let tipo = opt_str(cls, &["tipo"]).unwrap_or_default();
    let grande_area = opt_str(cls, &["grande_area"]).unwrap_or_default();
    let area_basica = opt_str(cls, &["area_basica"]).unwrap_or_default();
    let subarea = opt_str(cls, &["subarea"]).unwrap_or_default();
    let especialidade = opt_str(cls, &["especialidade"]).unwrap_or_default();

    let mut lines: Vec<String> = Vec::new();
    lines.push("---".to_string());
    lines.push("status: 'revisao_manual'".to_string());
    lines.push(format!("motivo: '{}'", motivo));
    lines.push(format!(
        "arquivo_origem: '{}'",
        source_path.file_name().unwrap_or_default().to_string_lossy()
    ));
    lines.push(format!("sha256: {}", sha256));
    lines.push("destino_arvore: null".to_string());
    lines.push(format!("detectado_em: '{}'", data_detectada));
    lines.extend(_auditoria_bloco(
        "revisao_manual",
        Some(&[serde_json::json!({
            "de": "",
            "para": "revisao_manual",
            "data": agora,
            "motivo": motivo
        })]),
        usuario_responsavel,
        Some(&agora),
    ));
    if !title.is_empty() {
        lines.push(format!("titulo: '{}'", title));
    }
    if !authors.is_empty() {
        lines.push("autores:".to_string());
        for a in &authors {
            lines.push(format!("  - '{}'", a));
        }
    }
    if let Some(y) = year {
        lines.push(format!("ano: {}", y));
    }
    if !tipo.is_empty() {
        lines.push(format!("tipo: '{}'", tipo));
    }
    if !grande_area.is_empty() {
        lines.push(format!("grande_area: '{}'", grande_area));
    }
    if !area_basica.is_empty() {
        lines.push(format!("area_basica: '{}'", area_basica));
    }
    if !subarea.is_empty() {
        lines.push(format!("subarea: '{}'", subarea));
    }
    if !especialidade.is_empty() {
        lines.push(format!("especialidade: '{}'", especialidade));
    }
    lines.push("---".to_string());
    lines.push(String::new());

    lines.push(format!("# {}", title));
    lines.push(String::new());
    lines.push("## Item em Revisao Manual".to_string());
    lines.push(String::new());
    lines.push(format!("- **Motivo da revisao:** {}", motivo));
    lines.push(format!("- **Detectado em:** {}", data_detectada));
    lines.push(format!(
        "- **Arquivo original:** {}",
        source_path.file_name().unwrap_or_default().to_string_lossy()
    ));
    lines.push(format!("- **SHA-256:** {}", sha256));
    lines.push(String::new());
    lines.push(
        "Este arquivo aguarda revisao manual. Quando a classificacao estiver completa, use a acao de promocao para mover o item para a arvore definitiva."
            .to_string(),
    );
    lines.push(String::new());

    lines.join("\n") + "\n"
}

/// Gerar arquivo companheiro .md para uma duplicata detectada.
pub fn generate_duplicate_companion_markdown(
    _duplicate_source: &std::path::Path,
    _canonical_dest: &std::path::Path,
    sha256: &str,
    match_layer: &str,
    target_dir: Option<&std::path::Path>,
) -> String {
    let agora = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let data_detectada = agora.clone();
    let camada_pt = _traduzir_camada_deteccao(match_layer);

    let mut lines: Vec<String> = Vec::new();
    lines.push("---".to_string());
    lines.push("status: 'duplicata'".to_string());
    lines.extend(_auditoria_bloco(
        "duplicata",
        Some(&[serde_json::json!({
            "de": "",
            "para": "duplicata",
            "data": agora,
            "motivo": "Duplicata detectada na mesma edicao"
        })]),
        Some("local"),
        Some(&agora),
    ));
    lines.push(format!("camada_deteccao: '{}'", camada_pt));
    lines.push(format!(
        "arquivo_origem: '{}'",
        _duplicate_source.file_name().unwrap_or_default().to_string_lossy()
    ));
    lines.push(format!("sha256: {}", sha256));
    let (canonical_path, _canonical_md) = _resolve_canonical_paths(_canonical_dest, target_dir);
    lines.push(format!("caminho_canonico: '{}'", canonical_path));
    lines.push(format!("detectado_em: '{}'", data_detectada));
    lines.push("---".to_string());
    lines.push(String::new());

    lines.push(format!("# {}", _duplicate_source.file_name().unwrap_or_default().to_string_lossy()));
    lines.push(String::new());
    lines.push("## Arquivo Duplicado Detectado".to_string());
    lines.push(String::new());
    lines.push(format!("- **Detectado em:** {}", data_detectada));
    lines.push(format!("- **Camada de detecção:** {}", camada_pt));
    lines.push(String::new());
    lines.push(
        "Este arquivo é uma **duplicata da mesma edição** de uma obra já organizada na árvore temática. Por não haver conteúdo ou edição mais recente, foi mantido apenas o exemplar canônico."
            .to_string(),
    );
    lines.push(String::new());
    lines.push("### Informações da Duplicata".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- **Arquivo duplicado:** {}",
        _duplicate_source.file_name().unwrap_or_default().to_string_lossy()
    ));
    lines.push(format!("- **SHA-256:** {}", sha256));
    lines.push(format!("- **Detectado em:** {}", data_detectada));
    lines.push(String::new());
    lines.push("### Obra Canônica".to_string());
    lines.push(String::new());
    let (canonical_path, canonical_md) = _resolve_canonical_paths(_canonical_dest, target_dir);
    lines.push(format!("- **PDF canônico:** {}", canonical_path));
    lines.push(format!("- **Companheiro canônico:** {}", canonical_md));
    lines.push(String::new());
    lines.push("> Apenas a cópia canônica foi mantida na árvore temática.".to_string());

    lines.join("\n") + "\n"
}

/// Gerar arquivo companheiro .md para uma edicao superada enviada a obsoletos/.
pub fn generate_obsolete_companion_markdown(
    _obsolete_source: &std::path::Path,
    _canonical_dest: &std::path::Path,
    sha256: &str,
    match_layer: &str,
    obsolete_info: Option<&serde_json::Value>,
    canonical_info: Option<&serde_json::Value>,
    replaced_existing: bool,
    target_dir: Option<&std::path::Path>,
) -> String {
    let agora = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let data_detectada = agora.clone();
    let camada_pt = _traduzir_camada_deteccao(match_layer);
    let default_obs = serde_json::json!({});
    let default_can = serde_json::json!({});
    let obs = obsolete_info.unwrap_or(&default_obs);
    let can = canonical_info.unwrap_or(&default_can);

    let mut lines: Vec<String> = Vec::new();
    lines.push("---".to_string());
    lines.push("status: 'obsoleto'".to_string());
    lines.extend(_auditoria_bloco(
        "obsoleto",
        Some(&[serde_json::json!({
            "de": "",
            "para": "obsoleto",
            "data": agora,
            "motivo": "Edicao superada arquivada em obsoletos"
        })]),
        Some("local"),
        Some(&agora),
    ));
    lines.push(format!("camada_deteccao: '{}'", camada_pt));
    lines.push(format!("substituiu_existente: {}", replaced_existing));
    lines.push(format!(
        "arquivo_origem: '{}'",
        _obsolete_source.file_name().unwrap_or_default().to_string_lossy()
    ));
    if let Some(t) = obs.get("titulo").and_then(|v| v.as_str()) {
        lines.push(format!("titulo: '{}'", t));
    }
    if let Some(a) = obs.get("ano").and_then(|v| v.as_i64()) {
        lines.push(format!("ano_obsoleto: {}", a));
    }
    if let Some(e) = obs.get("edicao").and_then(|v| v.as_str()) {
        lines.push(format!("edicao_obsoleta: '{}'", e));
    }
    if let Some(a) = can.get("ano").and_then(|v| v.as_i64()) {
        lines.push(format!("ano_canonico: {}", a));
    }
    if let Some(e) = can.get("edicao").and_then(|v| v.as_str()) {
        lines.push(format!("edicao_canonica: '{}'", e));
    }
    lines.push(format!("sha256: {}", sha256));
    let (canonical_path, canonical_md) = _resolve_canonical_paths(_canonical_dest, target_dir);
    lines.push(format!("caminho_canonico: '{}'", canonical_path));
    lines.push(format!("detectado_em: '{}'", data_detectada));
    lines.push("---".to_string());
    lines.push(String::new());

    lines.push(format!("# {}", _obsolete_source.file_name().unwrap_or_default().to_string_lossy()));
    lines.push(String::new());
    lines.push("## Edição Obsoleta Arquivada".to_string());
    lines.push(String::new());
    lines.push(format!("- **Detectado em:** {}", data_detectada));
    lines.push(format!("- **Camada de detecção:** {}", camada_pt));
    lines.push(format!(
        "- **Substituiu exemplar anteriormente na árvore:** {}",
        if replaced_existing { "Sim" } else { "Não" }
    ));
    lines.push(String::new());
    lines.push(
        "Esta edição foi superada por uma edição/ano mais recente da mesma obra. A edição mais recente permanece ativa na árvore temática e este exemplar foi preservado em `obsoletos/`."
            .to_string(),
    );
    lines.push(String::new());
    lines.push("### Edição Superada (Obsoleta)".to_string());
    lines.push(String::new());
    let obs_ano = obs.get("ano").and_then(|v| v.as_i64()).unwrap_or(0);
    let obs_edicao = obs.get("edicao").and_then(|v| v.as_str()).unwrap_or("nao especificada");
    lines.push(format!(
        "- **Arquivo:** {}",
        _obsolete_source.file_name().unwrap_or_default().to_string_lossy()
    ));
    lines.push(format!("- **Ano / Edição:** {} / {}", obs_ano, obs_edicao));
    lines.push(format!("- **SHA-256:** {}", sha256));
    lines.push(String::new());
    lines.push("### Edição Canônica Ativa (Mais Recente)".to_string());
    lines.push(String::new());
    let can_ano = can.get("ano").and_then(|v| v.as_i64()).unwrap_or(0);
    let can_edicao = can.get("edicao").and_then(|v| v.as_str()).unwrap_or("nao especificada");
    lines.push(format!("- **Ano / Edição:** {} / {}", can_ano, can_edicao));
    lines.push(format!("- **PDF canônico:** {}", canonical_path));
    lines.push(format!("- **Companheiro canônico:** {}", canonical_md));

    lines.join("\n") + "\n"
}



