//! Classificação estruturada de falhas HTTP.
//! Porte de `src/tomus/core/llm.py` (_FailureDecision,
//! _pacific_midnight_deadline, _retry_after_segundos, _extrair_details_api_error,
//! _classificar_falha) para Rust.

/// Resultado imutável da classificação estruturada de uma falha.
#[derive(Debug, Clone, PartialEq)]
pub struct _FailureDecision {
    pub categoria: String,
    pub escopo: String,
    pub status: Option<i32>,
    pub retry_after: Option<f64>,
    pub motivo: String,
}

/// Converter o cabeçalho Retry-After (segundos ou data HTTP RFC) em segundos.
pub fn _retry_after_segundos(header_valor: &str) -> Option<f64> {
    if header_valor.is_empty() {
        return None;
    }
    // Tenta como número de segundos.
    if let Ok(segundos) = header_valor.parse::<f64>() {
        return Some(segundos);
    }
    // Data HTTP RFC 1123 / RFC 850 / asctime (aproximação simples sem
    // parsedate_to_datetime do std). Retorna None para datas RFC.
    None
}

/// Calcular o deadline monotônico para a próxima meia-noite America/Los_Angeles.
pub fn _pacific_midnight_deadline() -> Option<f64> {
    use chrono::{DateTime, Utc};
    use chrono_tz::Tz;

    let agora: DateTime<Utc> = Utc::now();
    let tz_la: Tz = "America/Los_Angeles".parse().ok()?;
    let agora_la = agora.with_timezone(&tz_la);
    let meia_noite_naive = agora_la.date_naive().and_hms_opt(0, 0, 0)?;
    let meia_noite_la = meia_noite_naive.and_local_timezone(tz_la).single()?;
    let mut proxima = meia_noite_la;
    if proxima <= agora_la {
        proxima = meia_noite_la + chrono::Duration::days(1);
    }
    let proxima_utc = proxima.with_timezone(&Utc);
    Some((proxima_utc - agora).num_seconds() as f64)
}

/// Extrair details de erro da resposta API (stub — não guarda exceção).
pub fn _extrair_details_api_error(_body: &str) -> (Vec<serde_json::Value>, Option<i32>) {
    (Vec::new(), None)
}

/// Classificar uma falha HTTP (paridade com _classificar_falha do Python).
pub fn _classificar_falha(status: i32, body: &str) -> Option<_FailureDecision> {
    let body_lower = body.to_lowercase();

    let eh_diario = body_lower.contains("perday")
        || body_lower.contains("rpd")
        || body_lower.contains("requests per day")
        || body_lower.contains("daily")
        || body_lower.contains("diário")
        || body_lower.contains("por dia");
    let eh_por_minuto = body_lower.contains("perminute")
        || body_lower.contains("rpm")
        || body_lower.contains("requests per minute")
        || body_lower.contains("tpm")
        || body_lower.contains("tokens per minute");
    let eh_resource_exhausted = body_lower.contains("resource_exhausted");
    let eh_modelo_especifico = false; // sem details de quotaDimensions no stub

    // 401/403: permanente para a entrada.
    if matches!(status, 401 | 403) {
        return Some(_FailureDecision {
            categoria: "permanente".to_string(),
            escopo: "entrada".to_string(),
            status: Some(status),
            retry_after: None,
            motivo: format!("httpx {status} credencial inválida ou expirada"),
        });
    }

    // 404/410 Gone: marcar só o par.
    if matches!(status, 404 | 410) {
        return Some(_FailureDecision {
            categoria: "modelo_indisponivel".to_string(),
            escopo: "par".to_string(),
            status: Some(status),
            retry_after: None,
            motivo: format!("httpx {status} modelo/par indisponível"),
        });
    }

    // 429: diferenciar PerDay/RPD vs RPM/FreeTier/RESOURCE_EXHAUSTED.
    if status == 429 {
        if eh_diario {
            let segundos_ate_meia_noite = _pacific_midnight_deadline();
            let espera = segundos_ate_meia_noite.unwrap_or(24.0 * 60.0 * 60.0);
            let escopo = if eh_modelo_especifico { "par" } else { "entrada" };
            return Some(_FailureDecision {
                categoria: "cooldown_diario".to_string(),
                escopo: escopo.to_string(),
                status: Some(status),
                retry_after: Some(espera),
                motivo: "cota diária esgotada até o reset do Pacífico".to_string(),
            });
        }
        // Sem retry_delay disponível neste stub -> transitorio por par
        if eh_por_minuto || eh_resource_exhausted || true {
            return Some(_FailureDecision {
                categoria: "transitorio".to_string(),
                escopo: "par".to_string(),
                status: Some(status),
                retry_after: None,
                motivo: "429 sem detalhes de cota".to_string(),
            });
        }
    }

    // 503/504/529: indisponibilidade transitória.
    if matches!(status, 503 | 504 | 529) {
        return Some(_FailureDecision {
            categoria: "transitorio".to_string(),
            escopo: "par".to_string(),
            status: Some(status),
            retry_after: None,
            motivo: format!("httpx {status} indisponibilidade transitória"),
        });
    }

    // Demais 4xx: sem cooldown coletivo (nao_retryavel).
    if (400..500).contains(&status) && !matches!(status, 401 | 403 | 404 | 429) {
        return Some(_FailureDecision {
            categoria: "nao_retryavel".to_string(),
            escopo: "par".to_string(),
            status: Some(status),
            retry_after: None,
            motivo: format!("httpx {status} erro de cliente sem cooldown coletivo"),
        });
    }

    // Não reconhecido: sem cooldown coletivo.
    None
}
