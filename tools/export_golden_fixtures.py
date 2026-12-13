#!/usr/bin/env python3
"""Exportar Golden Fixtures a partir dos módulos Python do Tomus.

Gera JSONs em tests/golden/ com casos entrada/saída extraídos dos testes
pytest existentes e de casos adicionais cobrindo:
- taxonomy.py  -> taxonomy.json  (normalização + reparo 4 níveis CAPES/CNPq)
- periodicals.py -> periodicals.json (romanos, fascículos, datas, canonical_journal)
- identifiers.py -> identifiers.json (ISBN/ISSN/DOI, blacklists, CIP)
- text_utils.py -> text_utils.json (acentos TeX)
- prompts.py -> prompts.json (autores, títulos genéricos)

Uso:
    PYTHONPATH=src python tools/export_golden_fixtures.py
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

# Garantir import dos módulos do Tomus
sys.path.insert(0, "src")

from tomus.core.periodicals import (
    canonical_journal,
    format_display_name,
    journal_sort_key,
    parse_date,
    parse_issue,
    parse_roman,
    supplement_label,
    is_redundant_issue_designation,
)
from tomus.core.prompts import (
    normalize_author_name,
    normalize_authors,
    is_generic_title,
    extract_first_author_key,
    is_institutional_author,
    build_context_payload,
)
from tomus.core.taxonomy import (
    validate_or_repair_pair,
    repair_taxonomy_levels,
    normalize_and_resolve_taxonomy,
    canon_label,
    get_grandes_areas,
    get_areas_basicas,
    get_taxonomy_version,
    format_taxonomy_for_prompt,
)
from tomus.core.text_utils import normalize_tex_accents
from tomus.extractors.identifiers import (
    extract_doi,
    extract_isbn,
    normalize_isbn,
    normalize_issn,
    normalize_doi,
    detect_cip_page,
    ISBN_BLACKLIST,
    DOI_BLACKLIST,
)

GOLDEN_DIR = Path("tests/golden")


def _write_json(name: str, data) -> None:
    """Escrever JSON pretty-print em tests/golden/<name>.json."""
    GOLDEN_DIR.mkdir(parents=True, exist_ok=True)
    out_path = GOLDEN_DIR / f"{name}.json"
    payload = data if isinstance(data, list) else {"fixtures": data}
    out_path.write_text(
        json.dumps(payload, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print(f"  gerado: {out_path} ({len(payload) if isinstance(data, list) else len(data.get('fixtures', []))} fixtures)")


def _fixture(entrada, saida) -> dict:
    return {"entrada": entrada, "saida": saida}


# --------------------------------------------------------------------------- #
# Taxonomy
# --------------------------------------------------------------------------- #
def _gerar_taxonomy() -> list[dict]:
    casos = [
        # validate_or_repair_pair - pares válidos
        _fixture(
            {"grande_area": "Ciências Humanas", "area_basica": "Psicologia"},
            ["Ciências Humanas", "Psicologia"],
        ),
        _fixture(
            {"grande_area": "Engenharias", "area_basica": "Engenharia Civil"},
            ["Engenharias", "Engenharia Civil"],
        ),
        # validate_or_repair_pair - case insensitive
        _fixture(
            {"grande_area": "ciências humanas", "area_basica": "psicologia"},
            ["Ciências Humanas", "Psicologia"],
        ),
        # validate_or_repair_pair - repara grande_area
        _fixture(
            {"grande_area": "Ciências Exatas e da Terra", "area_basica": "Psicologia"},
            ["Ciências Humanas", "Psicologia"],
        ),
        # validate_or_repair_pair - alias computação
        _fixture(
            {"grande_area": "Ciências Exatas e da Terra", "area_basica": "ciencia da computacao"},
            ["Ciências Exatas e da Terra", "Computação"],
        ),
        _fixture(
            {"grande_area": "Ciências Exatas e da Terra", "area_basica": "ciencias da computacao"},
            ["Ciências Exatas e da Terra", "Computação"],
        ),
        # validate_or_repair_pair - ambos inválidos -> None
        _fixture(
            {"grande_area": "Não Existe", "area_basica": "Também Não Existe"},
            None,
        ),
        # repair_taxonomy_levels - ficção Letras/Literatura
        _fixture(
            {"grande_area": "Ciências Humanas", "area_basica": "Letras", "subarea": "Literatura", "especialidade": ""},
            ["Letras", "Literatura", "Geral", "Geral"],
        ),
        _fixture(
            {"grande_area": "Ciências Humanas", "area_basica": "Letras", "subarea": "Literatura", "especialidade": "Teoria Literária"},
            ["Letras", "Literatura", "Teoria Literária", "Geral"],
        ),
        _fixture(
            {"grande_area": "Ciências Humanas", "area_basica": "Psicologia", "subarea": "Psicanálise", "especialidade": ""},
            ["Ciências Humanas", "Psicologia", "Psicanálise", "Geral"],
        ),
        _fixture(
            {"grande_area": "Ciências Humanas", "area_basica": "Letras", "subarea": "", "especialidade": ""},
            None,
        ),
        _fixture(
            {"grande_area": "Não Existe", "area_basica": "Também Não Existe", "subarea": "X", "especialidade": "Y"},
            None,
        ),
        # canon_label
        _fixture({"label": "psicanálise"}, "Psicanálise"),
        _fixture({"label": "psicanalise"}, "Psicanálise"),
        _fixture({"label": "teoria psicanalítica"}, "Psicanálise"),
        _fixture({"label": "psicologia clínica"}, "Psicologia Clínica"),
        _fixture({"label": "avaliação psicológica"}, "Avaliação Psicológica"),
        _fixture({"label": "Geral"}, "Geral"),
        _fixture({"label": ""}, "Geral"),
        _fixture({"label": None}, "Geral"),
        _fixture({"label": "neuropsicologia"}, "Neuropsicologia"),
        _fixture({"label": "psicologia jurídica"}, "Psicologia Jurídica"),
        # get_grandes_areas / get_areas_basicas
        _fixture({"grande_area": "Ciências Humanas"}, None),  # placeholder
    ]
    return casos


# --------------------------------------------------------------------------- #
# Periodicals
# --------------------------------------------------------------------------- #
def _gerar_periodicals() -> list[dict]:
    casos = [
        # canonical_journal
        _fixture({"name": "micro sistemas"}, "Micro Sistemas"),
        _fixture({"name": "MICRO SISTEMAS"}, "Micro Sistemas"),
        _fixture({"name": "microsistemas"}, "Micro Sistemas"),
        _fixture({"name": "Revista de Tecnologia"}, "Revista de Tecnologia"),
        _fixture({"name": None}, None),
        _fixture({"name": ""}, None),
        _fixture({"name": "   "}, None),
        # journal_sort_key
        _fixture({"name": "Micro Sistemas"}, "micro sistemas"),
        _fixture({"name": "MICRO SISTEMAS"}, "micro sistemas"),
        # parse_roman
        _fixture({"value": "V"}, 5),
        _fixture({"value": "VIII"}, 8),
        _fixture({"value": "X"}, 10),
        _fixture({"value": "Ano V"}, 5),
        _fixture({"value": ""}, None),
        _fixture({"value": "ABCD"}, None),
        _fixture({"value": "VV"}, None),
        # parse_issue
        _fixture({"value": "58"}, {"kind": "simple", "value": "58", "label": "n0058", "primary": "58"}),
        _fixture({"value": "52/53"}, {"kind": "double", "value": "52-53", "label": "n0052-0053", "primary": "52"}),
        _fixture({"value": "52A"}, {"kind": "alpha", "value": "52A", "label": "n0052A", "primary": "52"}),
        _fixture({"value": "0"}, {"kind": "zero", "value": "0", "label": "n0000", "primary": "0"}),
        _fixture({"value": "informática86"}, {"kind": "raw", "value": "informática86", "label": "informática86", "primary": "informática86"}),
        # parse_date
        _fixture({"value": "julho de 1986"}, {"year": 1986, "month": 7, "raw": "julho de 1986"}),
        _fixture({"value": "July 1986"}, {"year": 1986, "month": 7, "raw": "July 1986"}),
        _fixture({"value": "07/1986"}, {"year": 1986, "month": 7, "raw": "07/1986"}),
        _fixture({"value": "1986"}, {"year": 1986, "month": None, "raw": "1986"}),
        _fixture({"value": ""}, {"year": None, "month": None, "raw": ""}),
        # supplement_label
        _fixture({"value": "supl-01"}, "supl-01"),
        _fixture({"value": "supl. 01"}, "supl-01"),
        _fixture({"value": "suplemento"}, "supl-00"),
        _fixture({"value": None}, None),
        _fixture({"value": ""}, None),
        # format_display_name
        _fixture(
            {"journal": "Micro Sistemas", "year": 1986, "month": 7, "volume": None, "volume_label": None, "issue": None, "designation": None},
            "Micro Sistemas - 1986-07",
        ),
        _fixture(
            {"journal": "Micro Sistemas", "year": 1986, "month": 7, "volume": "5", "issue": "58", "designation": "supl-01", "volume_label": None},
            "Micro Sistemas - 1986-07 - v005 - n0058 - supl-01",
        ),
        # is_redundant_issue_designation
        _fixture({"designation": "N° 109", "number": "109"}, True),
        _fixture({"designation": "Nº 110", "number": "110"}, True),
        _fixture({"designation": "n. 109", "number": "109"}, True),
        _fixture({"designation": "Edição Especial", "number": "109"}, False),
        _fixture({"designation": "Suplemento", "number": "109"}, False),
        _fixture({"designation": None, "number": "109"}, False),
        _fixture({"designation": "N° 109", "number": None}, False),
    ]
    return casos


# --------------------------------------------------------------------------- #
# Identifiers
# --------------------------------------------------------------------------- #
def _gerar_identifiers() -> list[dict]:
    casos = [
        # extract_doi
        _fixture({"text": "DOI: 10.1037/arc0000014 e mais texto"}, "10.1037/arc0000014"),
        _fixture({"text": "https://doi.org/10.1000/xyz123."}, "10.1000/xyz123"),
        _fixture({"text": "não há doi aqui"}, None),
        # extract_isbn
        _fixture({"text": "ISBN 978-85-363-1234-7"}, "9788536312347"),
        _fixture({"text": "531581939"}, None),
        _fixture({"text": "não há isbn aqui"}, None),
        # normalize_isbn
        _fixture({"raw": "0-306-40615-2"}, "0306406152"),
        _fixture({"raw": "0306406152"}, "0306406152"),
        _fixture({"raw": "1-234-56789-X"}, "123456789X"),
        _fixture({"raw": "0-306-40615-3"}, None),
        _fixture({"raw": "123"}, None),
        # normalize_issn
        _fixture({"raw": "1234-5679"}, "1234-5679"),
        _fixture({"raw": "12345679"}, "1234-5679"),
        _fixture({"raw": "7000-000X"}, "7000-000X"),
        # normalize_doi
        _fixture({"raw": "10.1037/arc0000014"}, "10.1037/arc0000014"),
        _fixture({"raw": "https://doi.org/10.1000/xyz123."}, "10.1000/xyz123"),
        _fixture({"raw": "não há doi aqui"}, None),
        # detect_cip_page
        _fixture({"text": "Sumário\n...\nFicha catalográfica\nSilva, João.\nTítulo da obra / João Silva. -- São Paulo : Editora, 2021.\nCDD 150.19"}, "Ficha catalográfica\nSilva, João.\nTítulo da obra / João Silva. -- São Paulo : Editora, 2021.\nCDD 150.19"),
        _fixture({"text": "apenas texto comum sem ficha"}, ""),
        # blacklists
        _fixture({"isbn": "0000000000"}, "0000000000" in ISBN_BLACKLIST),
        _fixture({"isbn": "9780000000000"}, "9780000000000" in ISBN_BLACKLIST),
        _fixture({"isbn": "9780306406157"}, "9780306406157" in ISBN_BLACKLIST),
        _fixture({"issn": "0000-0000"}, "0000-0000" in DOI_BLACKLIST or "0000-0000" in ISBN_BLACKLIST),
        _fixture({"issn": "1111-1111"}, "1111-1111" in DOI_BLACKLIST or "1111-1111" in ISBN_BLACKLIST),
        _fixture({"issn": "9999-9999"}, "9999-9999" in DOI_BLACKLIST or "9999-9999" in ISBN_BLACKLIST),
        _fixture({"issn": "1234-5679"}, "1234-5679" in DOI_BLACKLIST or "1234-5679" in ISBN_BLACKLIST),
        _fixture({"doi": "10.1590/1980-53148425"}, "10.1590/1980-53148425" in DOI_BLACKLIST),
        _fixture({"doi": "10.56083/rcv5n6-015"}, "10.56083/rcv5n6-015" in DOI_BLACKLIST),
        _fixture({"doi": "10.1037/arc0000014"}, "10.1037/arc0000014" in DOI_BLACKLIST),
    ]
    return casos


# --------------------------------------------------------------------------- #
# Text Utils
# --------------------------------------------------------------------------- #
def _gerar_text_utils() -> list[dict]:
    casos = [
        # normalize_tex_accents - ligaduras
        _fixture({"text": "\ufb00"}, "ff"),
        _fixture({"text": "\ufb01"}, "fi"),
        _fixture({"text": "\ufb02"}, "fl"),
        _fixture({"text": "\ufb03"}, "ffi"),
        _fixture({"text": "\ufb04"}, "ffl"),
        # normalize_tex_accents - cedilha
        _fixture({"text": "\u00b8c"}, "ç"),
        _fixture({"text": "\u00b8 C"}, "Ç"),
        # normalize_tex_accents - til
        _fixture({"text": "\u02dca"}, "ã"),
        _fixture({"text": "~o"}, "õ"),
        _fixture({"text": "~n"}, "ñ"),
        # normalize_tex_accents - agudo
        _fixture({"text": "\u00b4a"}, "á"),
        _fixture({"text": "\u02cae"}, "é"),
        _fixture({"text": "\u0131"}, "í"),
        # normalize_tex_accents - circunflexo
        _fixture({"text": "\u02c6o"}, "ô"),
        _fixture({"text": "a^e"}, "â"),  # ^ entre letras
        _fixture({"text": "x^2"}, "x^2"),  # fórmula preservada
        # normalize_tex_accents - trema
        _fixture({"text": "\u00a8u"}, "ü"),
        # normalize_tex_accents - crase
        _fixture({"text": "\u02cba"}, "à"),
        # normalize_tex_accents - None e vazio
        _fixture({"text": None}, ""),
        _fixture({"text": ""}, ""),
        _fixture({"text": "texto sem acento"}, "texto sem acento"),
        # normalize_tex_accents - caminho preservado
        _fixture({"text": "~/documentos/livro.pdf"}, "~/documentos/livro.pdf"),
    ]
    return casos


# --------------------------------------------------------------------------- #
# Prompts
# --------------------------------------------------------------------------- #
def _gerar_prompts() -> list[dict]:
    casos = [
        # normalize_author_name - pessoal "Nome Sobrenome" -> "Sobrenome, Nome"
        _fixture({"raw": "Donald Woods Winnicott"}, "Winnicott, Donald Woods"),
        _fixture({"raw": "Winnicott, Donald Woods"}, "Winnicott, Donald Woods"),
        # normalize_author_name - institucional
        _fixture({"raw": "CFP"}, "Conselho Federal de Psicologia"),
        _fixture({"raw": "conselho federal de psicologia"}, "Conselho Federal de Psicologia"),
        _fixture({"raw": "APA"}, "American Psychiatric Association"),
        _fixture({"raw": "OMS"}, "Organização Mundial da Saúde"),
        _fixture({"raw": "WHO"}, "Organização Mundial da Saúde"),
        # normalize_author_name - sufixos
        _fixture({"raw": "Silva Filho"}, "Silva, Filho"),
        _fixture({"raw": "Silva, Júnior"}, "Silva, Júnior"),
        # normalize_author_name - desconhecido
        _fixture({"raw": "Autor Desconhecido"}, "Autor Desconhecido"),
        _fixture({"raw": "desconhecido"}, "Autor Desconhecido"),
        _fixture({"raw": "anonimo"}, "Autor Desconhecido"),
        _fixture({"raw": ""}, "Autor Desconhecido"),
        _fixture({"raw": None}, "Autor Desconhecido"),
        # normalize_authors
        _fixture({"authors": ["Winnicott, Donald Woods", "Lacan, Jacques"]}, ["Winnicott, Donald Woods", "Lacan, Jacques"]),
        _fixture({"authors": ["Donald Woods Winnicott", "Jacques Lacan"]}, ["Winnicott, Donald Woods", "Lacan, Jacques"]),
        _fixture({"authors": []}, []),
        _fixture({"authors": None}, []),
        # extract_first_author_key
        _fixture({"authors": ["Winnicott, Donald Woods"]}, "winnicott"),
        _fixture({"authors": ["Lacan, Jacques"]}, "lacan"),
        _fixture({"authors": ["CFP"]}, "conselhofederaldepsicologia"),
        _fixture({"authors": []}, ""),
        # is_institutional_author
        _fixture({"raw": "CFP"}, True),
        _fixture({"raw": "Associação Americana de Psiquiatria"}, True),
        _fixture({"raw": "Silva, João"}, False),
        _fixture({"raw": "Winnicott, Donald Woods"}, False),
        # is_generic_title
        _fixture({"title": "sem título"}, True),
        _fixture({"title": "Sem Título"}, True),
        _fixture({"title": "untitled"}, True),
        _fixture({"title": "O festim dos corvos"}, False),
        _fixture({"title": "Micro Sistemas - 1986-07"}, False),
        _fixture({"title": None}, True),
        _fixture({"title": ""}, True),
    ]
    return casos


# --------------------------------------------------------------------------- #
# Main
# --------------------------------------------------------------------------- #
def main() -> None:
    print("Exportando Golden Fixtures para tests/golden/ ...\n")

    print("\n[1/5] taxonomy.json")
    _write_json("taxonomy", _gerar_taxonomy())

    print("\n[2/5] periodicals.json")
    _write_json("periodicals", _gerar_periodicals())

    print("\n[3/5] identifiers.json")
    _write_json("identifiers", _gerar_identifiers())

    print("\n[4/5] text_utils.json")
    _write_json("text_utils", _gerar_text_utils())

    print("\n[5/5] prompts.json")
    _write_json("prompts", _gerar_prompts())

    print("\nConcluído. Fixtures gerados em tests/golden/")


if __name__ == "__main__":
    main()
