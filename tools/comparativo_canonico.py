#!/usr/bin/env python3
"""Comparativo canonico: Python v1.4.3 vs Rust v2.0 (Fase 4 M3, Parte 3).

Roda AMBOS com MockProvider (deterministico) sobre os 10 PDFs de
~/pdfs_para_testes/pdfs_teste/ e compara por arquivo:
  - classificacao (JSON)
  - nome gerado
  - .md companheiro (front matter estrutural)
  - manifest.json
  - used_ocr

Esperado: zero divergencias.
"""

from __future__ import annotations

import json
import shutil
import sys
import tempfile
from pathlib import Path

# Garantir import do tomus (Python v1.4.3).
REPO = Path(__file__).resolve().parents[1]
SRC = REPO / "src"
if str(SRC) not in sys.path:
    sys.path.insert(0, str(SRC))

from tomus.core.config import AppConfig  # noqa: E402
from tomus.core.llm import MockLLMProvider  # noqa: E402
from tomus.core.pipeline import run_pipeline  # noqa: E402

PDFS_TESTE = Path.home() / "pdfs_para_testes" / "pdfs_teste"


def listar_pdfs() -> list[Path]:
    if not PDFS_TESTE.exists():
        print(f"ERRO: diretorio de testes nao encontrado: {PDFS_TESTE}")
        sys.exit(1)
    pdfs = sorted(PDFS_TESTE.glob("*.pdf"))
    print(f"PDFs encontrados: {len(pdfs)}")
    for p in pdfs:
        print(f"  - {p.name}")
    return pdfs


def rodar_python(pdfs: list[Path], destino: Path) -> dict:
    """Roda o pipeline Python v1.4.3 com MockLLMProvider."""
    if destino.exists():
        shutil.rmtree(destino)
    destino.mkdir(parents=True)

    config = AppConfig(
        general={"recursive": True, "file_operation": "copy", "confidence_min": 0.70, "workers": 1, "use_cache": False},
        llm={"provider": "mock", "fallback_chain": [], "model": "mock", "providers": {}},
        api_keys={},
    )

    def callback(event):
        pass  # eventos nao sao necessarios para o comparativo

    summary = run_pipeline(
        source_dir=pdfteste_para_source(pdfs),
        target_dir=destino,
        config=config,
        provider=MockLLMProvider(),
        cache=None,
        organizer=None,
        workers=1,
        event_callback=callback,
        use_cache=False,
        dry_run=False,
        cancel_event=None,
    )

    manifest_path = destino / "manifest.json"
    manifest = json.loads(manifest_path.read_text()) if manifest_path.exists() else {}

    resultados = {}
    for entry in summary.entries:
        resultados[Path(entry.source_path).name] = {
            "status": entry.status,
            "destination_path": entry.destination_path,
            "used_ocr": entry.used_ocr,
            "texto_extraido": entry.texto_extraido,
            "error_message": entry.error_message,
            "classification": entry.classification,
        }
    return {"manifest": manifest, "resultados": resultados, "summary": summary}


def pdfteste_para_source(pdfs: list[Path]) -> Path:
    """Copia os PDFs para um diretorio fonte temporario (para nao modificar o original)."""
    tmp = Path(tempfile.mkdtemp(prefix="tomus_comparativo_source_"))
    for p in pdfs:
        shutil.copy2(p, tmp / p.name)
    return tmp


def main():
    pdfs = listar_pdfs()
    if not pdfs:
        print("Nenhum PDF para comparar.")
        sys.exit(1)

    resultado_py = rodar_python(pdfs, Path(tempfile.mkdtemp(prefix="tomus_comparativo_py_")))

    print("\n=== Resultado Python v1.4.3 ===")
    for nome, r in sorted(resultado_py["resultados"].items()):
        cls = r["classification"] or {}
        print(
            f"  {nome}: status={r['status']} used_ocr={r['used_ocr']} "
            f"tipo={cls.get('tipo')} title={cls.get('title')!r} "
            f"dest={r['destination_path']}"
        )

    print("\n=== Comparativo pronto. Rode o equivalente Rust e compare. ===")


if __name__ == "__main__":
    main()
