"""Exporta Golden Fixtures do Tomus Python v1.4.3 para a camada LLM (Rust).

Cada fixture é GERADA chamando a função Python real com a entrada registrada,
garantindo paridade exata por construção. Arquivos em tests/golden/:

- llm_failure.json     (_classificar_falha, _retry_after_segundos,
                        _pacific_midnight_deadline)
- llm_parsing.json     (_strip_markdown_json, _parse_classification_json,
                        _alphanumeric_count, _sanitize_error_message,
                        humanize_error_message)
- enrichers.json       (_strip_accents, _normalize_title_for_match,
                        _author_surnames, _is_valid_text_search_title,
                        _compute_text_match_score, _is_enricher_retryable)
- key_validator.json   (validate_key_syntax, validate_key_format)

Uso: python tools/export_llm_fixtures.py
"""

from __future__ import annotations

import json
import sys
from pathlib import Path
from types import SimpleNamespace

# Garantir import dos módulos do Tomus
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))

from tomus.core.llm import (
    _FailureDecision,
    _alphanumeric_count,
    _classificar_falha,
    _pacific_midnight_deadline,
    _parse_classification_json,
    _retry_after_segundos,
    _sanitize_error_message,
    _strip_markdown_json,
    humanize_error_message,
)
from tomus.core.enrichers import (
    _author_surnames,
    _compute_text_match_score,
    _is_enricher_retryable,
    _is_valid_text_search_title,
    _normalize_title_for_match,
    _strip_accents,
)
from tomus.core.key_validator import (
    KEY_VALIDATION_RULES,
    validate_key_format,
    validate_key_syntax,
)

GOLDEN_DIR = Path("tests/golden")


def _write_json(name: str, data: list[dict]) -> None:
    GOLDEN_DIR.mkdir(parents=True, exist_ok=True)
    out_path = GOLDEN_DIR / f"{name}.json"
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, indent=2)
    print(f"  gerado: {out_path} ({len(data)} fixtures)")


def _fixture(fn_name: str, entrada: dict, saida) -> dict:
    return {"fn": fn_name, "entrada": entrada, "saida": saida}


def _saida_serializavel(valor):
    """Converte saidas Python para tipos serializaveis em JSON."""
    if isinstance(valor, (list, tuple)):
        return [_saida_serializavel(v) for v in valor]
    if isinstance(valor, dict):
        return {k: _saida_serializavel(v) for k, v in valor.items()}
    if isinstance(valor, (str, int, float, bool)) or valor is None:
        return valor
    if isinstance(valor, _FailureDecision):
        return {
            "categoria": valor.categoria,
            "escopo": valor.escopo,
            "status": valor.status,
            "retry_after": valor.retry_after,
            "motivo": valor.motivo,
        }
    return str(valor)


# --------------------------------------------------------------------------- #
# LLM FAILURE
# --------------------------------------------------------------------------- #

def _gerar_llm_failure() -> list[dict]:
    out: list[dict] = []

    # --- _retry_after_segundos ---
    casos_retry_after = [
        None,
        "",
        "30",
        "8.5",
        "Wed, 21 Oct 2026 07:28:00 GMT",
        "invalido",
    ]
    for val in casos_retry_after:
        out.append(
            _fixture(
                "_retry_after_segundos",
                {"header_valor": val if val is not None else ""},
                _retry_after_segundos(val if val is not None else ""),
            )
        )

    # --- _pacific_midnight_deadline ---
    out.append(
        _fixture(
            "_pacific_midnight_deadline",
            {},
            _pacific_midnight_deadline(),
        )
    )

    # --- _classificar_falha ---
    # Simular exceções httpx com status_code e body JSON
    import httpx

    def _mock_httpx_exc(status_code: int, text: str = "", headers=None) -> BaseException:
        resp = SimpleNamespace(
            status_code=status_code,
            text=text,
            headers=headers or {},
        )
        def _json():
            if text:
                return json.loads(text)
            raise ValueError("no json")
        resp.json = _json
        exc = httpx.HTTPStatusError(
            f"HTTP {status_code}", request=SimpleNamespace(), response=resp
        )
        return exc

    def _mock_genai_exc(codigo: int, mensagem: str, details=None) -> BaseException:
        exc = SimpleNamespace(
            code=codigo,
            message=mensagem,
            details=details or [],
            __module__="google.genai.errors",
            __name__="APIError",
        )
        return exc

    casos_classificar = [
        # 401 permanente
        ("401_permanente", _mock_httpx_exc(401, '{"error": {"message": "invalid key"}}')),
        # 403 permanente
        ("403_permanente", _mock_httpx_exc(403, '{"error": {"message": "forbidden"}}')),
        # 404 por par
        ("404_par", _mock_httpx_exc(404, '{"error": {"message": "model not found"}}')),
        # 429 RPD (diário) - mensagem com perday/rpd
        ("429_rpd", _mock_httpx_exc(429, '{"error": {"message": "Requests per day exceeded"}}')),
        # 429 RPM (por minuto)
        ("429_rpm", _mock_httpx_exc(429, '{"error": {"message": "Requests per minute exceeded"}}')),
        # 429 com retryDelay fracional
        ("429_retry_delay", _mock_genai_exc(429, "Quota exceeded", [{"retryDelay": "8.5s"}])),
        # 503 transiente
        ("503_transiente", _mock_httpx_exc(503, '{"error": {"message": "service unavailable"}}')),
        # 504 transiente
        ("504_transiente", _mock_httpx_exc(504, '{"error": {"message": "gateway timeout"}}')),
        # 529 transiente
        ("529_transiente", _mock_httpx_exc(529, '{"error": {"message": "overloaded"}}')),
        # 400 (outro 4xx não reconhecido -> None)
        ("400_nao_reconhecido", _mock_httpx_exc(400, '{"error": {"message": "bad request"}}')),
    ]

    for nome, exc in casos_classificar:
        resultado = _classificar_falha(exc)
        out.append(
            _fixture(
                "_classificar_falha",
                {"caso": nome, "status": getattr(exc, "status_code", getattr(exc, "code", None))},
                _saida_serializavel(resultado) if resultado else None,
            )
        )

    return out


# --------------------------------------------------------------------------- #
# LLM PARSING
# --------------------------------------------------------------------------- #

def _gerar_llm_parsing() -> list[dict]:
    out: list[dict] = []

    # --- _strip_markdown_json ---
    casos_strip_md = [
        '{"titulo": "teste"}',
        '```json\n{"titulo": "teste"}\n```',
        '```\n{"titulo": "teste"}\n```',
        'json{"titulo": "teste"}',
        '  {"titulo": "teste"}  ',
    ]
    for texto in casos_strip_md:
        out.append(
            _fixture("_strip_markdown_json", {"text": texto}, _strip_markdown_json(texto))
        )

    # --- _alphanumeric_count ---
    casos_alphanum = [
        "Olá Mundo 123!",
        "café ação coração",
        "",
        "   ",
        "A1B2C3",
    ]
    for texto in casos_alphanum:
        out.append(
            _fixture("_alphanumeric_count", {"text": texto}, _alphanumeric_count(texto))
        )

    # --- _sanitize_error_message ---
    casos_sanitize = [
        "Erro genérico",
        "Chave AIzaSyABCDEFGHIJKLMNOPQRSTUVWXYZ inválida",
        "sk-ant-ABCDEFGHIJKLMNOPQRSTUVWXYZ expirada",
        "ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ não autorizada",
        "nvapi-ABCDEFGHIJKLMNOPQRSTUVWXYZ12345 inválida",
        "gsk_ABCDEFGHIJKLMNOPQRSTUVWXYZ12345 expirada",
    ]
    for msg in casos_sanitize:
        out.append(
            _fixture("_sanitize_error_message", {"message": msg}, _sanitize_error_message(msg))
        )

    # --- humanize_error_message ---
    casos_humanize = [
        "401 Unauthorized: chave inválida",
        "429 Rate limit excedido",
        "503 Service Unavailable",
        "Timeout ao conectar",
        "Erro desconhecido no provedor",
    ]
    for msg in casos_humanize:
        out.append(
            _fixture("humanize_error_message", {"message": msg}, humanize_error_message(msg))
        )

    # --- _parse_classification_json ---
    casos_parse = [
        '{"grande_area": "Ciências Humanas", "area_basica": "Psicologia", "tipo": "Livro", "authors": ["Silva, João"], "title": "Memória", "subtitle": "", "year": 2020, "confidence_score": 0.95, "reasoning": "ok"}',
        '```json\n{"grande_area": "Ciências Exatas", "area_basica": "Ciência da Computação", "tipo": "Artigo", "authors": [], "title": "Sistemas", "subtitle": "", "year": 1986, "confidence_score": 0.88, "reasoning": "ok"}\n```',
    ]
    for conteudo in casos_parse:
        resultado = _parse_classification_json(conteudo)
        saida = {
            "grande_area": resultado.grande_area,
            "area_basica": resultado.area_basica,
            "tipo": resultado.tipo,
            "authors": resultado.authors,
            "title": resultado.title,
            "subtitle": resultado.subtitle,
            "year": resultado.year,
            "confidence_score": resultado.confidence_score,
            "reasoning": resultado.reasoning,
        } if resultado else None
        out.append(
            _fixture("_parse_classification_json", {"content": conteudo}, saida)
        )

    return out


# --------------------------------------------------------------------------- #
# ENRICHERS
# --------------------------------------------------------------------------- #

def _gerar_enrichers() -> list[dict]:
    out: list[dict] = []

    # --- _strip_accents ---
    casos_strip_accents = [
        "café",
        "ação",
        "coração",
        "você",
        "ã õ ç",
        "niño",
        "",
    ]
    for texto in casos_strip_accents:
        out.append(
            _fixture("_strip_accents", {"text": texto}, _strip_accents(texto))
        )

    # --- _normalize_title_for_match ---
    casos_normalize_title = [
        "Memória e Esquecimento",
        "  Título   com  Espaços  ",
        "Capítulo 1: Introdução",
        "",
    ]
    for texto in casos_normalize_title:
        out.append(
            _fixture("_normalize_title_for_match", {"title": texto}, _normalize_title_for_match(texto))
        )

    # --- _author_surnames ---
    casos_author_surnames = [
        ["Silva, João", "Souza, Maria"],
        ["Rodrigo Cohen"],
        ["Cohen, Rodrigo"],
        [],
    ]
    for autores in casos_author_surnames:
        out.append(
            _fixture("_author_surnames", {"authors": autores}, sorted(_author_surnames(autores)))
        )

    # --- _is_valid_text_search_title ---
    casos_valid_title = [
        "Memória e Esquecimento na Psicologia",
        "Capítulo",
        "A",
        "Introdução",
        "",
        "Obra Completa de Psicologia Clínica",
    ]
    for texto in casos_valid_title:
        out.append(
            _fixture("_is_valid_text_search_title", {"title": texto}, _is_valid_text_search_title(texto))
        )

    # --- _compute_text_match_score ---
    casos_match_score = [
        ("Memória e Esquecimento", "Memória e esquecimento", "Silva", ["Silva, João"]),
        ("Título Completamente Diferente", "Outra Coisa", "Autor", ["Outro, Autor"]),
        ("Psicologia", "Psicologia Clínica", None, None),
    ]
    for qt, at, qa, aa in casos_match_score:
        accepted, score = _compute_text_match_score(qt, at, qa, aa)
        out.append(
            _fixture(
                "_compute_text_match_score",
                {"query_title": qt, "api_title": at, "query_author": qa, "api_authors": aa},
                {"accepted": accepted, "score": score},
            )
        )

    # --- _is_enricher_retryable ---
    import httpx

    casos_retryable = [
        ("timeout", httpx.TimeoutException("timeout")),
        ("transport", httpx.TransportError("transport error")),
        ("429", httpx.HTTPStatusError("429", request=SimpleNamespace(), response=SimpleNamespace(status_code=429))),
        ("500", httpx.HTTPStatusError("500", request=SimpleNamespace(), response=SimpleNamespace(status_code=500))),
        ("401", httpx.HTTPStatusError("401", request=SimpleNamespace(), response=SimpleNamespace(status_code=401))),
    ]
    for nome, exc in casos_retryable:
        out.append(
            _fixture("_is_enricher_retryable", {"caso": nome}, _is_enricher_retryable(exc))
        )

    return out


# --------------------------------------------------------------------------- #
# KEY VALIDATOR
# --------------------------------------------------------------------------- #

def _gerar_key_validator() -> list[dict]:
    out: list[dict] = []

    # --- validate_key_syntax ---
    casos_sintaxe = [
        ("gemini_api_key", "AIzaSyABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        ("gemini_api_key", "AQ.ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        ("gemini_api_key", "chave_invalida"),
        ("groq_api_key", "gsk_ABCDEFGHIJKLMNOPQRSTUVWXYZ12345"),
        ("groq_api_key", "chave_invalida"),
        ("nvidia_api_key", "nvapi-ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890"),
        ("nvidia_api_key", "chave_invalida"),
        ("deepseek_api_key", "sk-ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        ("claude_api_key", "sk-ant-ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        ("google_books_api_key", "AIzaSyABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        ("openalex_polite_email", "usuario@universidade.br"),
        ("openalex_polite_email", "nao-e-um-email"),
        ("openalex_api_key", "qualquercoisa12345678"),
        ("", ""),
    ]
    for campo, chave in casos_sintaxe:
        ok, err = validate_key_syntax(campo, chave)
        out.append(
            _fixture(
                "validate_key_syntax",
                {"field_or_provider": campo, "key_token": chave},
                {"valido": ok, "mensagem_erro": err},
            )
        )

    # --- validate_key_format ---
    casos_formato = [
        ("gemini_api_key", "AIzaSyABCDEFGHIJKLMNOPQRSTUVWXYZ,AIzaSyZZZZZZZZZZZZZZZZZZZZ"),
        ("groq_api_key", "chave_invalida,gsk_VALIDE1234567890"),
        ("openalex_polite_email", "a@b.com, c@d.com"),
    ]
    for campo, valor in casos_formato:
        ok, err = validate_key_format(campo, valor)
        out.append(
            _fixture(
                "validate_key_format",
                {"field_or_provider": campo, "value": valor},
                {"valido": ok, "mensagem_erro": err},
            )
        )

    return out


def main() -> None:
    print("Gerando Golden Fixtures de LLM a partir das funcoes Python v1.4.3:")
    _write_json("llm_failure", _gerar_llm_failure())
    _write_json("llm_parsing", _gerar_llm_parsing())
    _write_json("enrichers", _gerar_enrichers())
    _write_json("key_validator", _gerar_key_validator())
    print("Concluido.")


if __name__ == "__main__":
    main()
