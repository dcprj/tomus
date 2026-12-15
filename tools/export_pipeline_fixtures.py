"""Exporta Golden Fixtures do Tomus Python v1.4.3 para o pipeline (Rust).

Cada fixture é GERADA chamando a função Python real com a entrada registrada,
garantindo paridade exata por construção. Arquivos em tests/golden/:

- pipeline_classification.json  (_classification_to_dict)
- pipeline_normalization.json   (_apply_canonical_normalization)
- pipeline_filename.json        (_organizer_filename)

Uso: python tools/export_pipeline_fixtures.py
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

# Garantir import dos módulos do Tomus
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "src"))

from tomus.core.llm import ClassificationResult
from tomus.core.pipeline import (
    _apply_canonical_normalization,
    _classification_to_dict,
    _organizer_filename,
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


def _gerar_classification_to_dict() -> list[dict]:
    out: list[dict] = []

    resultados: list[ClassificationResult] = [
        ClassificationResult(
            grande_area="Ciências Humanas",
            area_basica="Psicologia",
            tipo="Livro",
            authors=["Winnicott, Donald Woods"],
            title="O processo de conhecer",
            subtitle="em avaliação psicológica",
            year=1971,
            publisher="Editora ABC",
            city="São Paulo",
            edition="2",
            journal_name=None,
            volume=None,
            number=None,
            pages=None,
            doi="10.1037/arc0000014",
            isbn="978-85-363-1234-7",
            confidence_score=0.92,
            reasoning="Classificação de teste",
            provider_name="gemini",
            model_name="gemini-1.5-pro",
            used_ocr=False,
            publication_month=None,
            publication_month_end=None,
            publication_year_end=None,
            issn=None,
            journal_genre=None,
            volume_label=None,
            issue_designation=None,
            serial_evidence=None,
        ),
        ClassificationResult(
            grande_area="Ciências Exatas",
            area_basica="Ciência da Computação",
            tipo="Artigo",
            authors=["Silva, João", "Souza, Maria"],
            title="Micro Sistemas",
            subtitle="",
            year=1986,
            publisher=None,
            city=None,
            edition=None,
            journal_name="Micro Sistemas",
            volume="5",
            number="58",
            pages=None,
            doi="10.1590/1980-53148425",
            isbn=None,
            confidence_score=0.88,
            reasoning="Artigo de periódico",
            provider_name="openai",
            model_name="gpt-3.5",
            used_ocr=True,
            publication_month=7,
            publication_month_end=None,
            publication_year_end=None,
            issn="0000-0000",
            journal_genre="Revista",
            volume_label="ano",
            issue_designation=None,
            serial_evidence=None,
        ),
        ClassificationResult(
            grande_area="Ciências Humanas",
            area_basica="Psicologia",
            tipo="Revista Científica",
            authors=["Autor Desconhecido"],
            title="Revista de Psicologia",
            subtitle="",
            year=2020,
            publisher=None,
            city=None,
            edition=None,
            journal_name="Revista de Psicologia",
            volume="10",
            number="2",
            pages="45-60",
            doi="10.1590/1980-53148425",
            isbn=None,
            confidence_score=0.95,
            reasoning="Revista científica",
            provider_name="gemini",
            model_name="gemini-1.5-pro",
            used_ocr=False,
            publication_month=3,
            publication_month_end=None,
            publication_year_end=None,
            issn="1234-5678",
            journal_genre="Periódico",
            volume_label="ano",
            issue_designation="supl-01",
            serial_evidence=None,
        ),
    ]

    for cls in resultados:
        entrada = {
            "grande_area": cls.grande_area,
            "area_basica": cls.area_basica,
            "subarea": cls.subarea,
            "especialidade": cls.especialidade,
            "tipo": cls.tipo,
            "authors": cls.authors,
            "title": cls.title,
            "subtitle": cls.subtitle,
            "year": cls.year,
            "publisher": cls.publisher,
            "city": cls.city,
            "edition": cls.edition,
            "journal_name": cls.journal_name,
            "volume": cls.volume,
            "number": cls.number,
            "pages": cls.pages,
            "doi": cls.doi,
            "isbn": cls.isbn,
            "confidence_score": cls.confidence_score,
            "reasoning": cls.reasoning,
            "provider_name": cls.provider_name,
            "model_name": cls.model_name,
        }
        saida = _classification_to_dict(cls)
        out.append(_fixture("_classification_to_dict", entrada, saida))

    return out


def _gerar_apply_canonical_normalization() -> list[dict]:
    out: list[dict] = []

    casos: list[dict] = [
        {
            "classification": {
                "grande_area": "Ciências Humanas",
                "area_basica": "Psicologia",
                "subarea": "",
                "especialidade": "",
                "tipo": "Livro",
                "authors": ["Autor Desconhecido"],
                "title": "Título de Teste",
                "subtitle": "",
                "year": 2020,
            },
            "first_author_key": "autor",
        },
        {
            "classification": {
                "grande_area": "Ciências Exatas e da Terra",
                "area_basica": "Ciencia da Computacao",
                "subarea": "",
                "especialidade": "",
                "tipo": "Livro",
                "authors": ["Silva, João"],
                "title": "Computação",
                "subtitle": "",
                "year": 2020,
            },
            "first_author_key": "silva",
        },
        {
            "classification": {
                "grande_area": "Ciências Humanas",
                "area_basica": "Psicologia",
                "subarea": "psicanalise",
                "especialidade": "",
                "tipo": "Livro",
                "authors": ["freud"],
                "title": "Interpretação dos Sonhos",
                "subtitle": "",
                "year": 1900,
            },
            "first_author_key": "freud",
        },
    ]

    for caso in casos:
        cls = dict(caso["classification"])
        saida = _apply_canonical_normalization(cls)
        out.append(
            _fixture(
                "_apply_canonical_normalization",
                {"classification": cls},
                saida,
            )
        )

    return out


def _gerar_organizer_filename() -> list[dict]:
    out: list[dict] = []

    casos: list[dict] = [
        {
            "classification": {
                "tipo": "Livro",
                "authors": ["Winnicott, Donald Woods"],
                "title": "O processo de conhecer",
                "subtitle": "em avaliação psicológica",
                "year": 1971,
            },
            "dest_dir": "/tmp/target",
        },
        {
            "classification": {
                "tipo": "Revista",
                "authors": [],
                "title": "Micro Sistemas",
                "subtitle": "",
                "year": 1986,
                "periodico": "Micro Sistemas",
                "volume": "5",
                "numero": "58",
            },
            "dest_dir": "/tmp/target",
        },
        {
            "classification": {
                "tipo": "Revista Científica",
                "authors": [],
                "title": "Micro Sistemas",
                "subtitle": "",
                "year": 1986,
                "periodico": "Micro Sistemas",
                "volume": "5",
                "numero": "58",
                "mes": 10,
                "numero_fasciculo": "109",
            },
            "dest_dir": "/tmp/target",
        },
    ]

    for caso in casos:
        cls = dict(caso["classification"])
        dest_dir = caso["dest_dir"]
        saida = _organizer_filename(cls, dest_dir=dest_dir)
        out.append(
            _fixture(
                "_organizer_filename",
                {"classification": cls, "dest_dir": dest_dir},
                saida,
            )
        )

    return out


def main() -> None:
    print("Gerando Golden Fixtures do pipeline a partir das funcoes Python v1.4.3:")
    _write_json("pipeline_classification", _gerar_classification_to_dict())
    _write_json(
        "pipeline_normalization", _gerar_apply_canonical_normalization()
    )
    _write_json("pipeline_filename", _gerar_organizer_filename())
    print("Concluido.")


if __name__ == "__main__":
    main()
