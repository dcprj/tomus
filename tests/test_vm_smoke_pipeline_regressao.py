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
