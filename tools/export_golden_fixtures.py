"""Exporta Golden Fixtures do Tomus Python v1.4.3 para validacao cruzada em Rust.

Cada fixture e GERADA chamando a funcao Python real com a entrada registrada,
garantindo paridade exata por construcao. Arquivos em tests/golden/:

- taxonomy.json     (validate_or_repair_pair, repair_taxonomy_levels, canon_label)
- periodicals.json  (canonical_journal, parse_roman, parse_issue, parse_date,
                     supplement_label, format_display_name, is_redundant_issue_designation)
- identifiers.json  (extract_doi, extract_isbn, normalize_isbn, normalize_issn,
                     normalize_doi, detect_cip_page, blacklists)
- text_utils.json   (normalize_tex_accents)
- prompts.json      (normalize_author_name, normalize_authors,
                     extract_first_author_key, is_institutional_author, is_generic_title)

Uso: python tools/export_golden_fixtures.py
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

# Garantir import dos módulos do Tomus
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))

from tomus.core.periodicals import (
    canonical_journal,
    format_display_name,
    is_redundant_issue_designation,
    parse_date,
    parse_issue,
    parse_roman,
    supplement_label,
)
from tomus.core.prompts import (
    extract_first_author_key,
    is_generic_title,
    is_institutional_author,
    normalize_author_name,
    normalize_authors,
)
from tomus.core.taxonomy import (
    canon_label,
    repair_taxonomy_levels,
    validate_or_repair_pair,
)
from tomus.core.text_utils import normalize_tex_accents
from tomus.extractors.identifiers import (
    DOI_BLACKLIST,
    ISBN_BLACKLIST,
    detect_cip_page,
    extract_doi,
    extract_isbn,
    normalize_doi,
    normalize_isbn,
    normalize_issn,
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


def _gerar_taxonomy() -> list[dict]:
    casos_validate = [
        ("Ciências Humanas", "Psicologia"),
        ("Engenharias", "Engenharia Civil"),
        ("ciências humanas", "psicologia"),
        ("Ciências Exatas e da Terra", "Psicologia"),
        ("Ciências Exatas e da Terra", "ciencia da computacao"),
        ("Ciências Humanas", "nao existe area"),
        ("Grande Área Inexistente", "Psicologia"),
    ]
    out: list[dict] = []
    for ga, ab in casos_validate:
        result = validate_or_repair_pair(ga, ab)
        # Tupla -> lista para JSON
        out.append(
            _fixture(
                "validate_or_repair_pair",
                {"grande_area": ga, "area_basica": ab},
                list(result) if isinstance(result, tuple) else result,
            )
        )
    for label in [
        "ciencias humanas",
        "CIÊNCIAS HUMANAS",
        "engenharias",
        "ciencias exatas e da terra",
        "psicologia",
    ]:
        out.append(_fixture("canon_label", {"label": label}, canon_label(label)))
    return out


def _gerar_periodicals() -> list[dict]:
    out: list[dict] = []

    for name in [
        "micro sistemas",
        "MICRO SISTEMAS",
        "microsistemas",
        "Revista de Psicologia",
        "",
    ]:
        out.append(
            _fixture("canonical_journal", {"name": name}, canonical_journal(name))
        )

    for value in ["XV", "xv", "IX", "iv", "MM", "abc", ""]:
        out.append(_fixture("parse_roman", {"value": value}, parse_roman(value)))

    for value in ["5", "05", "5-6", "s1", "0", "12a", ""]:
        out.append(_fixture("parse_issue", {"value": value}, parse_issue(value)))

    for value in [
        "julho de 1986",
        "07/1986",
        "7/1986",
        "março de 2020",
        "December 2019",
        "2011",
        "sem data",
        "",
    ]:
        out.append(_fixture("parse_date", {"value": value}, parse_date(value)))

    for value in ["supl-01", "supl. 3", "Suplemento", "supl", ""]:
        out.append(
            _fixture("supplement_label", {"value": value}, supplement_label(value))
        )

    for designation, number in [
        ("N° 109", "109"),
        ("Nº 110", "110"),
        ("n. 109", "109"),
        ("Edição Especial", "109"),
        ("Suplemento", "109"),
        ("N° 0", "109"),
        ("N° 109", ""),
    ]:
        out.append(
            _fixture(
                "is_redundant_issue_designation",
                {"designation": designation, "number": number},
                is_redundant_issue_designation(designation, number),
            )
        )

    out.append(
        _fixture(
            "format_display_name",
            {
                "name": "Micro Sistemas",
                "year": 1986,
                "month": 7,
                "volume": None,
                "issue": None,
                "supplement": None,
                "designation": None,
            },
            format_display_name("Micro Sistemas", 1986, 7, None, None, None, None),
        )
    )
    return out


def _gerar_identifiers() -> list[dict]:
    out: list[dict] = []

    for text in [
        "DOI: 10.1037/arc0000014 e mais texto",
        "https://doi.org/10.1000/xyz123.",
        "não há doi aqui",
    ]:
        out.append(_fixture("extract_doi", {"text": text}, extract_doi(text)))

    for text in [
        "ISBN 978-85-363-1234-7",
        "531581939",
        "não há isbn aqui",
    ]:
        out.append(_fixture("extract_isbn", {"text": text}, extract_isbn(text)))

    for raw in [
        "0-306-40615-2",
        "0306406152",
        "1-234-56789-X",
        "0-306-40615-3",
        "123",
        "9786557826669",
    ]:
        out.append(_fixture("normalize_isbn", {"raw": raw}, normalize_isbn(raw)))

    for raw in ["1234-5679", "12345679", "7000-000X", "0000-0000", "abc"]:
        out.append(_fixture("normalize_issn", {"raw": raw}, normalize_issn(raw)))

    for raw in [
        "10.1037/arc0000014",
        "https://doi.org/10.1000/xyz123.",
        "não há doi aqui",
        "10.1590/1980-53148425",
    ]:
        out.append(_fixture("normalize_doi", {"raw": raw}, normalize_doi(raw)))

    for text in [
        "Sumário\n...\nFicha catalográfica\nSilva, João.\nTítulo da obra / João Silva. -- São Paulo : Editora, 2021.\nCDD 150.19",
        "apenas texto comum sem ficha",
    ]:
        out.append(
            _fixture("detect_cip_page", {"text": text}, detect_cip_page(text))
        )

    # Blacklists: valores REAIS do Python
    for isbn in sorted(ISBN_BLACKLIST) + ["9780306406157"]:
        out.append(
            _fixture("isbn_blacklisted", {"isbn": isbn}, isbn in ISBN_BLACKLIST)
        )
    for doi in sorted(DOI_BLACKLIST) + ["10.1037/arc0000014"]:
        out.append(
            _fixture("doi_blacklisted", {"doi": doi}, doi in DOI_BLACKLIST)
        )
    return out


def _gerar_text_utils() -> list[dict]:
    out: list[dict] = []
    for text in [
        "café",
        "ação",
        "coração",
        "você",
        "ﬂoresta",
        "ﬁle",
        "Österreich",
        "Über",
        "Ärger",
        "aperfeiçoar",
        "pão",
        "avô",
        "mãe",
        "vovô",
    ]:
        out.append(
            _fixture("normalize_tex_accents", {"text": text}, normalize_tex_accents(text))
        )
    return out


def _gerar_prompts() -> list[dict]:
    out: list[dict] = []

    for name in [
        "João Silva",
        "SILVA, João",
        "Maria Souza Lima",
        "Universidade Federal de Santa Catarina",
        "Silva",
        "",
    ]:
        out.append(
            _fixture(
                "normalize_author_name", {"name": name}, normalize_author_name(name)
            )
        )

    for authors in [
        ["João Silva", "Maria Souza"],
        ["Silva, J.", "SANTOS, A. B."],
        [],
    ]:
        out.append(
            _fixture("normalize_authors", {"authors": authors}, normalize_authors(authors))
        )

    for name in [
        "João Silva",
        "Universidade Federal de Santa Catarina",
        "Organização Mundial da Saúde",
        "Silva",
    ]:
        out.append(
            _fixture(
                "extract_first_author_key",
                {"authors": [name]},
                extract_first_author_key([name]),
            )
        )
        out.append(
            _fixture(
                "is_institutional_author",
                {"name": name},
                is_institutional_author(name),
            )
        )

    for title in [
        "Introdução",
        "Capítulo 1",
        "Anexo A",
        "Prefácio",
        "Sumário",
        "O processo de conhecer em avaliação psicológica",
    ]:
        out.append(
            _fixture("is_generic_title", {"title": title}, is_generic_title(title))
        )
    return out


def main() -> None:
    print("Gerando Golden Fixtures a partir das funcoes Python v1.4.3:")
    _write_json("taxonomy", _gerar_taxonomy())
    _write_json("periodicals", _gerar_periodicals())
    _write_json("identifiers", _gerar_identifiers())
    _write_json("text_utils", _gerar_text_utils())
    _write_json("prompts", _gerar_prompts())
    print("Concluido.")


if __name__ == "__main__":
    main()