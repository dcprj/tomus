"""Exporta Golden Fixtures do Tomus Python v1.4.3 para a camada storage (Rust).

Cada fixture e GERADA chamando a funcao Python real com a entrada registrada,
garantindo paridade exata por construcao. Arquivos em tests/golden/:

- storage_namer.json     (_sanitize, _strip_trailing_punct,
                         _strip_redundant_bilingual, _truncate_word_boundary,
                         format_academic_filename, format_periodical_filename)
- storage_companion.json (generate_companion_markdown, format_abnt_reference,
                         format_abnt_authors, front matter YAML + ABNT NBR 6023)
- storage_organizer.json (LibraryIndex.check L1/L2/L3, is_structurally_compatible
                         G1-G4, compare_editions, _parse_edition, _parse_year)

Uso: python tools/export_storage_fixtures.py
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

# Garantir import dos módulos do Tomus
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))

from tomus.storage.namer import (
    MAX_BYTES,
    WIN_SAFE_FULL_PATH_CHARS,
    _sanitize,
    _strip_redundant_bilingual,
    _strip_trailing_punct,
    _truncate_word_boundary,
    format_academic_filename,
    format_periodical_filename,
)
from tomus.storage.companion import (
    format_abnt_authors,
    format_abnt_author,
    format_abnt_reference,
    generate_companion_markdown,
    generate_duplicate_companion_markdown,
    generate_manual_review_companion_markdown,
    generate_obsolete_companion_markdown,
    _auditoria_bloco,
    _sobrenome_maiusculo,
)
from tomus.storage.organizer import (
    LibraryIndex,
    compare_editions,
    is_structurally_compatible,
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
    if isinstance(valor, Path):
        return str(valor)
    if isinstance(valor, bool):
        return valor
    if isinstance(valor, (int, float, str)) or valor is None:
        return valor
    return str(valor)


# --------------------------------------------------------------------------- #
# NAMER
# --------------------------------------------------------------------------- #

def _gerar_namer() -> list[dict]:
    out: list[dict] = []

    # --- _sanitize ---
    casos_sanitize = [
        "café",
        "ação",
        "coração",
        "você",
        "Olá, Mundo!",
        "título / com \\ proibidos : * ? \" < > |",
        "  espaços   extras   ",
        "ﬂoresta",           # ligadura fi
        "ﬁle",               # ligadura fi
        "Café da Manhã - Edição Especial",
        "",
        None,
        "path~/arquivo",
        "x^2 = 4",
    ]
    for val in casos_sanitize:
        entrada = {"value": val if val is not None else ""}
        saida = _sanitize(val if val is not None else "")
        out.append(_fixture("_sanitize", entrada, saida))

    # --- _strip_trailing_punct ---
    casos_strip_punct = [
        "título.",
        "título,,",
        "título - ",
        "título /",
        "título (",
        "título |",
        "título ; - :",
        "sem pontuação",
        "",
        "a b c",
    ]
    for val in casos_strip_punct:
        out.append(_fixture("_strip_trailing_punct", {"text": val}, _strip_trailing_punct(val)))

    # --- _strip_redundant_bilingual ---
    casos_bilingual = [
        "The Psychology of Learning - A Psicologia da Aprendizagem",
        "Psicologia da Aprendizagem - The Psychology of Learning",
        "Introdução à Psicologia / Introduction to Psychology",
        "Memória e Esquecimento | Memory and Forgetting",
        "curto - traduzido",  # primeira metade < 20 chars, nao entra
        "sem separador bilinguês aqui",
        "A - B",  # muito curto
    ]
    for val in casos_bilingual:
        out.append(
            _fixture("_strip_redundant_bilingual", {"text": val}, _strip_redundant_bilingual(val))
        )

    # --- _truncate_word_boundary ---
    casos_trunc = [
        ("título bem curto", 100),
        ("esta é uma palavra bem longa que excede o orçamento de bytes", 30),
        ("palavraúnica", 5),
        ("", 10),
        ("café ação coração", 20),
        ("a", 0),
        ("unicode test café ação", 15),
    ]
    for text, max_bytes in casos_trunc:
        out.append(
            _fixture(
                "_truncate_word_boundary",
                {"text": text, "max_bytes": max_bytes},
                _truncate_word_boundary(text, max_bytes),
            )
        )

    # --- format_academic_filename ---
    casos_academic = [
        {
            "authors": ["Winnicott, Donald Woods"],
            "title": "O processo de conhecer em avaliação psicológica",
            "subtitle": "",
            "year": 1971,
        },
        {
            "authors": ["Silva, João", "Souza, Maria"],
            "title": "Psicologia Clínica",
            "subtitle": "Teoria e Prática",
            "year": 2020,
        },
        {
            "authors": ["Autor Um", "Autor Dois", "Autor Tres", "Autor Quatro"],
            "title": "Livro Múltiplos Autores",
            "subtitle": "Subtítulo bem longo",
            "year": None,
        },
        {
            "authors": ["Autor Desconhecido"],
            "title": "Sem Título",
            "subtitle": "",
            "year": None,
        },
        {
            "authors": ["CFP"],
            "title": "Resolução",
            "subtitle": "",
            "year": 2015,
        },
        {
            "authors": ["Silva, João"],
            "title": "Título com / caracteres : proibidos * ? \" < > | \\",
            "subtitle": "",
            "year": 2021,
        },
        {
            "authors": ["Silva, João"],
            "title": "Título muito longo que precisa ser truncado em fronteira de palavra para caber no limite de bytes",
            "subtitle": "Subtítulo também longo que vai ser cortado primeiro",
            "year": 2023,
        },
        {
            "authors": ["Autor Com Nome Muito Longo Que Precisa Ser Truncado Também"],
            "title": "Título",
            "subtitle": "",
            "year": 2020,
        },
        {
            "authors": ["Silva, João"],
            "title": "Título",
            "subtitle": "",
            "year": 2020,
            "ext": ".pdf",
            "dest_dir": "/mnt/dados/tomus/biblioteca",
            "max_full_path_chars": 245,
        },
        {
            "authors": ["Silva, João"],
            "title": "Título",
            "subtitle": "",
            "year": 2020,
            "ext": ".pdf",
            "dest_dir": "C:\\Users\\dario\\Documents\\Tomus\\Biblioteca",
            "max_full_path_chars": 245,
        },
    ]
    for entrada in casos_academic:
        entrada_copy = dict(entrada)
        # Converter dest_dir para Path se presente
        if "dest_dir" in entrada_copy and entrada_copy["dest_dir"] is not None:
            entrada_copy["dest_dir"] = Path(entrada_copy["dest_dir"])
        saida = format_academic_filename(**entrada_copy)
        out.append(_fixture("format_academic_filename", entrada, saida))

    # --- format_periodical_filename ---
    casos_periodical = [
        {
            "journal": "Micro Sistemas",
            "year": 1986,
            "month": 7,
            "volume": None,
            "number": None,
        },
        {
            "journal": "micro sistemas",
            "year": 1986,
            "month": 7,
            "volume": "5",
            "number": "58",
        },
        {
            "journal": "Revista de Psicologia",
            "year": 2020,
            "month": 3,
            "volume": "VIII",
            "number": "12",
            "issue_designation": "Edição Especial",
        },
        {
            "journal": "Revista Científica",
            "year": None,
            "month": None,
            "volume": None,
            "number": None,
        },
        {
            "journal": "Micro Sistemas",
            "year": 1986,
            "month": 7,
            "volume": None,
            "number": "58",
            "supplement": "supl-01",
        },
        {
            "journal": "Revista Longo Nome de Periódico Que Precisa Ser Abreviado Para Caber no Limite",
            "year": 1986,
            "month": 7,
            "volume": "5",
            "number": "58",
            "sha": "abcdef1234567890",
        },
        {
            "journal": "Revista de Psicologia",
            "year": 1986,
            "month": 7,
            "year_end": 1986,
            "month_end": 8,
            "volume": "V",
            "number": "52/53",
        },
        {
            "journal": "Micro Sistemas",
            "year": 1986,
            "month": 7,
            "volume": None,
            "number": None,
            "ext": ".pdf",
            "dest_dir": "/mnt/dados/tomus/revistas",
            "max_full_path_chars": 245,
        },
    ]
    for entrada in casos_periodical:
        entrada_copy = dict(entrada)
        if "dest_dir" in entrada_copy and entrada_copy["dest_dir"] is not None:
            entrada_copy["dest_dir"] = Path(entrada_copy["dest_dir"])
        saida = format_periodical_filename(**entrada_copy)
        out.append(_fixture("format_periodical_filename", entrada, saida))

    return out


# --------------------------------------------------------------------------- #
# COMPANION
# --------------------------------------------------------------------------- #

def _gerar_companion() -> list[dict]:
    out: list[dict] = []

    from pathlib import Path as _P

    source_path = _P("/tmp/source/documento.pdf")
    dest_path = _P("/tmp/target/Livro/Outros/documento - 2020.pdf")
    sha = "a" * 64

    classificacao_livro = {
        "titulo": "O processo de conhecer em avaliação psicológica",
        "subtitulo": "Teoria e prática",
        "autores": ["Winnicott, Donald Woods"],
        "ano": 1971,
        "editora": "Editora ABC",
        "cidade": "São Paulo",
        "edicao": "2",
        "tipo": "Livro",
        "grande_area": "Ciências Humanas",
        "area_basica": "Psicologia",
        "subarea": "Psicologia Clínica",
        "especialidade": "Avaliação Psicológica",
        "doi": "10.1037/arc0000014",
        "isbn": "978-85-363-1234-7",
        "paginas_pdf": 150,
        "confidence_score": 0.92,
        "used_ocr": False,
    }

    classificacao_artigo = {
        "titulo": "Artigo sobre memória",
        "autores": ["Silva, João", "Souza, Maria"],
        "ano": 2020,
        "periodico": "Revista de Psicologia",
        "volume": "10",
        "numero": "2",
        "paginas": "45-60",
        "tipo": "Artigo",
        "grande_area": "Ciências Humanas",
        "area_basica": "Psicologia",
        "subarea": "",
        "especialidade": "",
        "doi": "10.1590/1980-53148425",
        "paginas_pdf": 16,
        "confidence_score": 0.88,
        "used_ocr": True,
    }

    classificacao_revista = {
        "titulo": "Micro Sistemas",
        "periodico": "Micro Sistemas",
        "ano": 1986,
        "mes": 7,
        "volume": "5",
        "numero": "58",
        "tipo": "Revista",
        "grande_area": "Ciências Exatas",
        "area_basica": "Ciência da Computação",
        "subarea": "",
        "especialidade": "",
        "paginas_pdf": 40,
        "confidence_score": 0.95,
        "used_ocr": False,
    }

    # generate_companion_markdown — livro
    out.append(
        _fixture(
            "generate_companion_markdown",
            {
                "destination_path": str(dest_path),
                "source_path": str(source_path),
                "sha256": sha,
                "classification": classificacao_livro,
                "used_ocr": False,
                "usuario_responsavel": "local",
            },
            generate_companion_markdown(
                destination_path=dest_path,
                source_path=source_path,
                sha256=sha,
                classification=classificacao_livro,
                used_ocr=False,
                usuario_responsavel="local",
            ),
        )
    )

    # generate_companion_markdown — artigo
    out.append(
        _fixture(
            "generate_companion_markdown",
            {
                "destination_path": str(dest_path),
                "source_path": str(source_path),
                "sha256": sha,
                "classification": classificacao_artigo,
                "used_ocr": True,
            },
            generate_companion_markdown(
                destination_path=dest_path,
                source_path=source_path,
                sha256=sha,
                classification=classificacao_artigo,
                used_ocr=True,
            ),
        )
    )

    # generate_companion_markdown — revista
    out.append(
        _fixture(
            "generate_companion_markdown",
            {
                "destination_path": str(dest_path),
                "source_path": str(source_path),
                "sha256": sha,
                "classification": classificacao_revista,
                "used_ocr": False,
            },
            generate_companion_markdown(
                destination_path=dest_path,
                source_path=source_path,
                sha256=sha,
                classification=classificacao_revista,
                used_ocr=False,
            ),
        )
    )

    # format_abnt_authors
    for autores in [
        ["Silva, João"],
        ["Silva, João", "Souza, Maria"],
        ["Silva, João", "Souza, Maria", "Oliveira, Pedro"],
        ["Silva, João", "Souza, Maria", "Oliveira, Pedro", "Costa, Ana"],
        [],
    ]:
        out.append(
            _fixture("format_abnt_authors", {"authors": autores}, format_abnt_authors(autores))
        )

    # format_abnt_author
    for autor in [
        "Márcio Borges Moreira",
        "Moreira, M. B.",
        "Conselho Federal de Psicologia",
        "CFP",
    ]:
        out.append(_fixture("format_abnt_author", {"author": autor}, format_abnt_author(autor)))

    # _sobrenome_maiusculo
    for autor in [
        "Silva, João",
        "João Silva",
        "Conselho Federal de Psicologia",
        "",
    ]:
        out.append(
            _fixture("_sobrenome_maiusculo", {"autor": autor}, _sobrenome_maiusculo(autor))
        )

    # _auditoria_bloco
    out.append(
        _fixture(
            "_auditoria_bloco",
            {
                "status_atual": "organizado",
                "transicoes": [
                    {"de": "", "para": "organizado", "data": "2026-12-14 10:00:00", "motivo": ""}
                ],
                "usuario_responsavel": "local",
                "data_ultima_alteracao": "2026-12-14 10:00:00",
            },
            _auditoria_bloco(
                "organizado",
                transicoes=[
                    {"de": "", "para": "organizado", "data": "2026-12-14 10:00:00", "motivo": ""}
                ],
                usuario_responsavel="local",
                data_ultima_alteracao="2026-12-14 10:00:00",
            ),
        )
    )

    # generate_manual_review_companion_markdown
    out.append(
        _fixture(
            "generate_manual_review_companion_markdown",
            {
                "destination_path": str(dest_path),
                "source_path": str(source_path),
                "sha256": sha,
                "motivo": "confiança abaixo do limiar",
                "classificacao": classificacao_livro,
                "usuario_responsavel": "local",
            },
            generate_manual_review_companion_markdown(
                destination_path=dest_path,
                source_path=source_path,
                sha256=sha,
                motivo="confiança abaixo do limiar",
                classificacao=classificacao_livro,
                usuario_responsavel="local",
            ),
        )
    )

    # generate_duplicate_companion_markdown
    out.append(
        _fixture(
            "generate_duplicate_companion_markdown",
            {
                "duplicate_source": str(source_path),
                "canonical_dest": str(dest_path),
                "sha256": sha,
                "match_layer": "L1_SHA256",
                "target_dir": "/tmp/target",
            },
            generate_duplicate_companion_markdown(
                duplicate_source=source_path,
                canonical_dest=dest_path,
                sha256=sha,
                match_layer="L1_SHA256",
                target_dir=_P("/tmp/target"),
            ),
        )
    )

    # generate_obsolete_companion_markdown
    out.append(
        _fixture(
            "generate_obsolete_companion_markdown",
            {
                "obsolete_source": str(source_path),
                "canonical_dest": str(dest_path),
                "sha256": sha,
                "match_layer": "L2_IDENTIFIER",
                "obsolete_info": {"titulo": "Livro Antigo", "ano": 2010, "edicao": "1"},
                "canonical_info": {"titulo": "Livro Novo", "ano": 2020, "edicao": "2"},
                "replaced_existing": True,
                "target_dir": "/tmp/target",
            },
            generate_obsolete_companion_markdown(
                obsolete_source=source_path,
                canonical_dest=dest_path,
                sha256=sha,
                match_layer="L2_IDENTIFIER",
                obsolete_info={"titulo": "Livro Antigo", "ano": 2010, "edicao": "1"},
                canonical_info={"titulo": "Livro Novo", "ano": 2020, "edicao": "2"},
                replaced_existing=True,
                target_dir=_P("/tmp/target"),
            ),
        )
    )

    # format_abnt_reference
    cls_ref = dict(classificacao_livro)
    cls_ref["tipo"] = "Livro"
    out.append(
        _fixture(
            "format_abnt_reference",
            {"classification": cls_ref},
            format_abnt_reference(cls_ref),
        )
    )

    cls_artigo_ref = dict(classificacao_artigo)
    cls_artigo_ref["tipo"] = "Artigo"
    out.append(
        _fixture(
            "format_abnt_reference",
            {"classification": cls_artigo_ref},
            format_abnt_reference(cls_artigo_ref),
        )
    )

    cls_revista_ref = dict(classificacao_revista)
    cls_revista_ref["tipo"] = "Revista"
    out.append(
        _fixture(
            "format_abnt_reference",
            {"classification": cls_revista_ref},
            format_abnt_reference(cls_revista_ref),
        )
    )

    return out


# --------------------------------------------------------------------------- #
# ORGANIZER (funcoes puras de decisao)
# --------------------------------------------------------------------------- #

def _make_rec(
    *,
    sha256: str,
    title: str = "",
    subtitle: str = "",
    authors: list[str] | None = None,
    year: int | None = None,
    tipo: str = "Livro",
    journal_name: str = "",
    volume: str | None = None,
    number: str | None = None,
    edition: str | None = None,
    issn: str | None = None,
    doi: str | None = None,
    isbn: str | None = None,
    pages: int | None = None,
    publication_month: int | None = None,
    publication_year_end: int | None = None,
    issue_designation: str | None = None,
    supplement: str | None = None,
    source_path: str = "/tmp/source.pdf",
    pdf_path: str = "/tmp/source.pdf",
    weak: bool = False,
) -> dict:
    """Construir um registro parecido com o de LibraryIndex.build_record para testar funcoes puras."""
    cls = {
        "titulo": title,
        "subtitulo": subtitle,
        "autores": authors or [],
        "ano": year,
        "edicao": edition,
        "tipo": tipo,
        "periodico": journal_name,
        "volume": volume,
        "numero": number,
        "issn": issn,
        "doi": doi,
        "isbn": isbn,
        "paginas_pdf": pages,
        "mes": publication_month,
        "ano_final": publication_year_end,
        "designacao_fasciculo": issue_designation,
        "suplemento": supplement,
        "arquivo_origem": source_path.split("/")[-1],
    }
    return LibraryIndex.build_record(
        sha256=sha256,
        classification=cls,
        source_path=Path(source_path),
        pdf_path=Path(pdf_path),
        pages=pages,
        from_same_run=False,
    )


def _gerar_organizer() -> list[dict]:
    out: list[dict] = []

    # --- compare_editions ---
    casos_compare = [
        # Mesmo ano, mesma edicao -> DUPLICATE, can vence
        (
            {"_year": 2020, "_ed": 1, "_rev": 0},
            {"_year": 2020, "_ed": 1, "_rev": 0},
        ),
        # Entrante mais recente -> OBSOLETE, inc vence
        (
            {"_year": 2021, "_ed": 1, "_rev": 0},
            {"_year": 2020, "_ed": 1, "_rev": 0},
        ),
        # Canônico mais recente -> OBSOLETE, can vence
        (
            {"_year": 2020, "_ed": 1, "_rev": 0},
            {"_year": 2021, "_ed": 1, "_rev": 0},
        ),
        # Mesmo ano, edicao entrante maior -> OBSOLETE, inc vence
        (
            {"_year": 2020, "_ed": 2, "_rev": 0},
            {"_year": 2020, "_ed": 1, "_rev": 0},
        ),
        # DSM-5-TR vs DSM-5 (rev flag)
        (
            {"_year": 2020, "_ed": 5, "_rev": 1},
            {"_year": 2020, "_ed": 5, "_rev": 0},
        ),
    ]
    for i, (inc_fields, can_fields) in enumerate(casos_compare):
        inc = _make_rec(
            sha256=f"inc{i:02d}",
            title="Título de Teste",
            authors=["Autor, Um"],
            **{k: v for k, v in inc_fields.items() if k != "_year" and k != "_ed" and k != "_rev"},
        )
        inc["_year"] = inc_fields.get("_year")
        inc["_ed"] = inc_fields.get("_ed")
        inc["_rev"] = inc_fields.get("_rev")

        can = _make_rec(
            sha256=f"can{i:02d}",
            title="Título de Teste",
            authors=["Autor, Um"],
            **{k: v for k, v in can_fields.items() if k != "_year" and k != "_ed" and k != "_rev"},
        )
        can["_year"] = can_fields.get("_year")
        can["_ed"] = can_fields.get("_ed")
        can["_rev"] = can_fields.get("_rev")

        verdict, winner = compare_editions(inc, can)
        out.append(
            _fixture(
                "compare_editions",
                {
                    "inc": {k: v for k, v in inc.items() if not k.startswith("_")},
                    "can": {k: v for k, v in can.items() if not k.startswith("_")},
                    "inc_internal": {
                        "year": inc["_year"],
                        "edicao": inc["_ed"],
                        "rev": inc["_rev"],
                    },
                    "can_internal": {
                        "year": can["_year"],
                        "edicao": can["_ed"],
                        "rev": can["_rev"],
                    },
                },
                {"verdict": verdict, "winner": winner},
            )
        )

    # --- is_structurally_compatible (Guardas G1-G4) ---
    base = {
        "title": "Título Comum",
        "subtitle": "",
        "authors": ["Autor, Um"],
        "year": 2020,
        "tipo": "Livro",
        "journal_name": "",
        "volume": None,
        "number": None,
        "edition": "1",
        "issn": None,
        "doi": None,
        "isbn": None,
        "pages": 100,
    }

    def _public(rec: dict) -> dict:
        return {k: v for k, v in rec.items() if not k.startswith("_")}

    rec_a = _make_rec(sha256="sha_a", **base)
    rec_b = _make_rec(sha256="sha_b", **base)
    out.append(
        _fixture(
            "is_structurally_compatible",
            {
                "a_public": _public(rec_a),
                "b_public": _public(rec_b),
                "via_identifier": False,
            },
            is_structurally_compatible(rec_a, rec_b, via_identifier=False),
        )
    )

    # Diferentes tipos -> nao compatível
    rec_c = _make_rec(sha256="sha_c", **{**base, "tipo": "Artigo"})
    out.append(
        _fixture(
            "is_structurally_compatible",
            {
                "a_public": _public(rec_a),
                "b_public": _public(rec_c),
                "via_identifier": False,
            },
            is_structurally_compatible(rec_a, rec_c, via_identifier=False),
        )
    )

    # Diferentes discriminadores de parte
    rec_d = _make_rec(
        sha256="sha_d",
        title="Título Comum Parte 2",
        subtitle="Parte 2",
        authors=["Autor, Um"],
        year=2020,
        tipo="Livro",
    )
    rec_d["_disc"] = {"part": "2", "aud": "", "livro": ""}
    rec_a["_disc"] = {"part": "1", "aud": "", "livro": ""}
    out.append(
        _fixture(
            "is_structurally_compatible",
            {
                "a_public": _public(rec_a),
                "b_public": _public(rec_d),
                "via_identifier": False,
            },
            is_structurally_compatible(rec_a, rec_d, via_identifier=False),
        )
    )

    # --- LibraryIndex.check (L1 SHA-256) ---
    index = LibraryIndex()
    rec_original = _make_rec(
        sha256="abc123def456",
        title="Obra Canônica",
        authors=["Autor, Um"],
        year=2020,
        tipo="Livro",
    )
    index.register_canonical(rec_original)

    # Mesmo SHA, caminho diferente -> DUPLICATE L1
    rec_dup = _make_rec(
        sha256="abc123def456",
        title="Obra Canônica",
        authors=["Autor, Um"],
        year=2020,
        tipo="Livro",
        source_path="/tmp/outro/copia.pdf",
    )
    verdict, layer, matched, winner = index.check(rec_dup)
    out.append(
        _fixture(
            "LibraryIndex.check",
            {
                "sha256": rec_dup["sha256"],
                "titulo": rec_dup["titulo"],
                "source_path": rec_dup["_source_path"],
                "camada_esperada": "L1_SHA256",
            },
            {"verdict": verdict, "match_layer": layer, "winner": winner},
        )
    )

    # Mesmo SHA, mesmo caminho -> CANONICAL
    rec_same = _make_rec(
        sha256="abc123def456",
        title="Obra Canônica",
        authors=["Autor, Um"],
        year=2020,
        tipo="Livro",
        source_path="/tmp/source.pdf",
    )
    verdict, layer, matched, winner = index.check(rec_same)
    out.append(
        _fixture(
            "LibraryIndex.check",
            {
                "sha256": rec_same["sha256"],
                "titulo": rec_same["titulo"],
                "source_path": rec_same["_source_path"],
                "mesmo_caminho": True,
            },
            {"verdict": verdict, "match_layer": layer, "winner": winner},
        )
    )

    # SHA novo, sem identificadores -> CANONICAL
    rec_novo = _make_rec(
        sha256="novo789",
        title="Obra Nova",
        authors=["Novo, Autor"],
        year=2021,
        tipo="Livro",
    )
    verdict, layer, matched, winner = index.check(rec_novo)
    out.append(
        _fixture(
            "LibraryIndex.check",
            {
                "sha256": rec_novo["sha256"],
                "titulo": rec_novo["titulo"],
                "sem_identificadores": True,
            },
            {"verdict": verdict, "match_layer": layer, "winner": winner},
        )
    )

    return out


def main() -> None:
    print("Gerando Golden Fixtures de storage a partir das funcoes Python v1.4.3:")
    _write_json("storage_namer", _gerar_namer())
    _write_json("storage_companion", _gerar_companion())
    _write_json("storage_organizer", _gerar_organizer())
    print("Concluido.")


if __name__ == "__main__":
    main()
