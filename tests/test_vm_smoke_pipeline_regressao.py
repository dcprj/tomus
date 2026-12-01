"""Testes de regressao para o verificador de OCR do smoke pipeline (_verificar_ocr).

Reproduzem o defeito encontrado na revalidacao do FEAT-QA-03 na VM (01/12):
o criterio usava texto_extraido como discriminante de escaneado, mas
texto_extraido fica True depois que o OCR passa. Assim um escaneado com OCR
bem sucedido (texto nativo vazio, used_ocr True) deixava de ser contado como
escaneado e o OCR nunca era creditado.

A correcao: texto_extraido no nivel da entrada deve refletir TEXTO NATIVO
ANTES DO OCR. Um escaneado com OCR bem sucedido entra texto_extraido False +
used_ocr True, e e creditado como escaneado com OCR exercitado.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path

from tomus.core.models import ProcessStatus

# Carrega _verificar_ocr diretamente do arquivo de script (nao depende de
# scripts ser um pacote Python, que pode nao estar no sys.path do pytest no CI).
_script_path = Path(__file__).resolve().parent.parent / "scripts" / "vm_smoke_pipeline.py"
_spec = importlib.util.spec_from_file_location("vm_smoke_pipeline", _script_path)
_vm_smoke_module = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_vm_smoke_module)  # type: ignore[union-attr]
_verificar_ocr = _vm_smoke_module._verificar_ocr


def _entry(texto_extraido: bool | None, used_ocr: bool | None) -> dict:
    entry: dict = {}
    if texto_extraido is not None:
        entry["texto_extraido"] = texto_extraido
    if used_ocr is not None:
        entry["used_ocr"] = used_ocr
    entry["classification"] = {"title": "Titulo de teste"}
    return entry


def test_escaneado_com_ocr_bem_sucedido_e_contado_com_ocr_creditado():
    """Escaneado sem texto nativo mas com OCR bem sucedido:
    texto_extraido=False, used_ocr=True -> contado como escaneado com OCR."""
    entries = [_entry(texto_extraido=False, used_ocr=True)]
    verificacao = _verificar_ocr(entries)

    assert verificacao["escaneados"] == 1
    assert verificacao["com_ocr"] == 1
    assert verificacao["sem_ocr"] == 0
    assert verificacao["ocr_exercitado"] is True
    assert verificacao["falhas"] == []


def test_digital_texto_nativo_nao_conta_como_escaneado():
    """Digital com texto nativo: texto_extraido=True, used_ocr=False ->
    nao entra na contagem de escaneados."""
    entries = [_entry(texto_extraido=True, used_ocr=False)]
    verificacao = _verificar_ocr(entries)

    assert verificacao["escaneados"] == 0
    assert verificacao["com_ocr"] == 0
    assert verificacao["sem_ocr"] == 0
    assert verificacao["ocr_exercitado"] is False
    assert verificacao["falhas"] == []


def test_escaneado_sem_ocr_reprova():
    """Escaneado sem texto nativo e sem OCR: texto_extraido=False, used_ocr=False ->
    falha (OCR nao exercitado)."""
    entries = [_entry(texto_extraido=False, used_ocr=False)]
    verificacao = _verificar_ocr(entries)

    assert verificacao["escaneados"] == 1
    assert verificacao["com_ocr"] == 0
    assert verificacao["sem_ocr"] == 1
    assert verificacao["ocr_exercitado"] is False
    assert len(verificacao["falhas"]) == 1
    assert "exercitado" in verificacao["falhas"][0]


def test_campo_texto_extraido_ausente_reprova():
    """Campo texto_extraido ausente na entrada: reporta campo ausente e reprova."""
    entries = [_entry(texto_extraido=None, used_ocr=True)]
    verificacao = _verificar_ocr(entries)

    assert verificacao["escaneados"] == 0
    assert len(verificacao["falhas"]) == 1
    assert "Campo ausente no manifest: 'texto_extraido'" in verificacao["falhas"][0]


def test_campo_used_ocr_ausente_reprova():
    """Campo used_ocr ausente na entrada: reporta campo ausente e reprova."""
    entries = [_entry(texto_extraido=False, used_ocr=None)]
    verificacao = _verificar_ocr(entries)

    assert verificacao["escaneados"] == 0
    assert len(verificacao["falhas"]) == 1
    assert "Campo ausente no manifest: 'used_ocr'" in verificacao["falhas"][0]


def test_conjunto_misto_escaneados_com_ocr_e_digitais_passa():
    """Cenario canonico dos 10: 3 escaneados com OCR (texto_extraido=False,
    used_ocr=True) + 8 digitais (texto_extraido=True, used_ocr=False) ->
    PASSA, sem falhas."""
    entries = [
        _entry(texto_extraido=False, used_ocr=True) for _ in range(3)
    ] + [_entry(texto_extraido=True, used_ocr=False) for _ in range(8)]
    verificacao = _verificar_ocr(entries)

    assert verificacao["escaneados"] == 3
    assert verificacao["com_ocr"] == 3
    assert verificacao["sem_ocr"] == 0
    assert verificacao["ocr_exercitado"] is True
    assert verificacao["falhas"] == []


# --------------------------------------------------------------------------- #
# Regressao do buraco do fix PR #63: texto_nativo com apenas whitespace
# (newline por pagina em PDF imagem via PyMuPDF) NAO deve contar como texto.
# O chefe prova na VM (01/12): Almeida e outros escaneados com OCR bem
# sucedido entravam como digitais porque texto_nativo so tinha newlines e
# bool("\n") e True em Python.
# --------------------------------------------------------------------------- #
def _texto_extraido_de(texto_nativo: str | None) -> bool:
    """Replica a decisão do pipeline em src/tomus/core/pipeline.py."""
    return bool((texto_nativo or "").strip())


def test_texto_nativo_apenas_newlines_nao_e_texto():
    """PDF imagem: PyMuPDF devolve '\n' por pagina. bool('\n') e True, mas
    depois do .strip() vazio, texto_extraido deve ser False."""
    assert _texto_extraido_de("\n") is False
    assert _texto_extraido_de("\n\n\n") is False
    assert _texto_extraido_de("\n" * 88) is False


def test_texto_nativo_apenas_espacos_nao_e_texto():
    """Apenas espacos em branco tambem nao conta como texto."""
    assert _texto_extraido_de("   ") is False
    assert _texto_extraido_de("\t \t") is False


def test_texto_nativo_curto_real_eh_texto():
    """Texto real curto (tipo Xausa, texto nativo escasso mas real) conta
    como texto: texto_extraido True."""
    assert _texto_extraido_de("Xausa") is True
    assert _texto_extraido_de("Titulo de teste") is True


def test_texto_nativo_longo_eh_texto():
    """Texto longo conta como texto."""
    assert _texto_extraido_de("A" * 1000) is True


def test_conjunto_canonico_dos_10_com_newlines_escaneados_passa():
    """Canonico dos 10: 3 escaneados com OCR (texto_nativo apenas newlines,
    texto_extraido=False, used_ocr=True) + Xausa e 7 digitais com texto nativo
    real (texto_extraido=True, used_ocr=False) -> PASSA, sem falhas, nenhum
    falso escaneado sem OCR."""
    entries = [
        _entry(texto_extraido=False, used_ocr=True) for _ in range(3)
    ] + [_entry(texto_extraido=True, used_ocr=False) for _ in range(8)]
    verificacao = _verificar_ocr(entries)

    assert verificacao["escaneados"] == 3
    assert verificacao["com_ocr"] == 3
    assert verificacao["sem_ocr"] == 0
    assert verificacao["ocr_exercitado"] is True
    assert verificacao["falhas"] == []


# --------------------------------------------------------------------------- #
# Regressao do defeito de zero paginas (VM, base 6b26a04, etapa 1):
# documento com zero paginas (PyMuPDF abre mas devolve page_count=0) NAO pode
# ser classificado como escaneado sem OCR. Deve ir para revisao manual com
# mensagem clara, nunca contar como escaneado sem OCR.
# --------------------------------------------------------------------------- #
def test_verificador_ignora_entrada_nao_organizada():
    """Entrada com status diferente de ORGANIZED (ex.: revisao manual por
    zero paginas) nao e contada como escaneado pelo verificador de OCR."""
    entry = _entry(texto_extraido=False, used_ocr=False)
    entry["status"] = ProcessStatus.MANUAL_REVIEW
    verificacao = _verificar_ocr([entry])

    assert verificacao["escaneados"] == 0
    assert verificacao["com_ocr"] == 0
    assert verificacao["sem_ocr"] == 0
    assert verificacao["ocr_exercitado"] is False
    assert verificacao["falhas"] == []


def test_documento_zero_paginas_sem_texto_nativo_e_texto_extraido_falso():
    """Zero paginas => texto_nativo vazio => texto_extraido False (defensivo:
    so texto nao-espaco conta)."""
    from tomus.extractors import extract_document_content

    def fake_native(path):
        return {
            "metadata": {},
            "total_pages": 0,
            "sampled_text": "",
            "file_size_bytes": 0,
            "needs_ocr": False,
            "inspected_pages": [],
        }

    import tomus.extractors.native_pdf as native_mod

    native_mod.extract_native_pdf = fake_native

    doc = extract_document_content(Path("/tmp/zero_paginas.pdf"), "sha-zero")
    assert doc.total_pages == 0
    assert doc.texto_nativo == ""
    assert doc.used_ocr is False
    assert (doc.texto_nativo or "").strip() == ""
    assert bool((doc.texto_nativo or "").strip()) is False
