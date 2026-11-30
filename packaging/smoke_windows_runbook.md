# Smoke Check Windows — Runbook

Documentação operacional do smoke check de instalação do Tomus na VM Windows (TOMUS-QA-WIN11-X64).
Este arquivo é documentação interna de operação (scripts, snapshot, venv, runtimes, armadilhas de ambiente) e **não passa pelo porteiro de revisão** — não é regra de governança.

---

## 1. Snapshot Canônico

| Campo | Valor |
|-------|-------|
| Nome | `tomusagent_com_pdfs_teste_v3` |
| Criação | 28/11/2026 às 18:07:23 |
| Posição na árvore | 7º snapshot |
| Linhagem | Windows 11 Limpo sem Tomus (25/11) → PFDs_para_testes_no_disco_c → Tomus-QA-Win11-x64 (28/11 12:51:08) → tomusagent_com_pdfs (12:55:30) → tomusagent_com_pdfs_teste (16:09:56) → tomusagent_com_pdfs_teste_v2 (17:07:29) → v3 |
| Sistema | Windows 11, Python 3.12.9, venv validado com runtimes e os 10 PDFs |

**Nota:** O snapshot anterior `PFDs_para_testes_no_disco_c` não tem a conta `tomusagent` e **não serve** para execução autônoma. A base canônica é `tomusagent_com_pdfs_teste_v3`.

---

## 2. Contas de Usuário

| Contexto | Conta | Privilégios |
|----------|-------|-------------|
| Guest (VM) | `tomusagent` | Usuário padrão, **não** administrador local. Tudo roda via PowerShell Direct com credencial DPAPI. |
| Host | `inspiron15\dcpin` | **Não** administrador local elevado (`net session` nega). |

A sessão de console da VM fica sem usuário logado (sessão "Conn" vazia). Por isso o boot da GUI só tem evidência por processo em sessão 0 — não há logon interativo no console.

---

## 3. Caminhos e Pasta de Trabalho

| Item | Caminho |
|------|---------|
| Origem dos PDFs | `C:\PDFs_para_testes` (14 arquivos) |
| Conjunto de referência | `C:\PDFs_para_testes\pdfs_teste` (exatamente 10 arquivos) |
| Destino da rodada mock | `C:\PDFs_para_testes\destino_smoke` (10 organizados, dentro do v3) |
| Script que recria a pasta de destino | `C:\emp\rc143\select143.ps1` (no host) — padrões ASCII para não quebrar no PowerShell 5.1 sem BOM |

---

## 4. Os 10 Arquivos de Referência (pdfs_teste/)

| # | Arquivo | Tamanho | Tipo | Páginas | Notas |
|---|---------|---------|------|---------|-------|
| 1 | Beck Judith S Terapia cognitivo-comportamental 2014 | 4.919 KB | livro | 399 | menor arquivo |
| 2 | Alves Carla Cristina Como fazer sushi s.d. | 8.341 KB | livro | 15 | mais curto, sem ano |
| 3 | Barlow David H Manual Clínico dos Transtornos Psicológicos 2016 | 8.877 KB | livro | 783 | |
| 4 | American Psychiatric Association DSM-5-TR 2023 | 8.922 KB | manual | 1.332 | |
| 5 | Montessori Maria Mente absorvente 2021 | 10.679 KB | livro | 316 | |
| 6 | Silva et al. Trabalhos acadêmicos Anima Educação 2021 | 19.230 KB | artigo/material acadêmico | 43 | |
| 7 | Almeida; Suzuki Aquapaisagismo 2008 | 19.413 KB | livro ESCANEADO | 88 | sem camada de texto |
| 8 | Caro Fernando de Moraes Desenvolvimento de uma fonte tipográfica 2007 | 23.517 KB | tese | | |
| 9 | Micro Sistemas 1991-10 v010 n0109 | 32.398 KB | revista ESCANEADA | 76 | sem camada de texto |
| 10 | Xausa Izar A Psicologia do Sentido da Vida 2013 | 33.584 KB | livro | 147 | maior arquivo |

**Cobertura:** 7 livros, 1 revista, 1 tese, 1 artigo; 4.919 a 33.584 KB; anos 2007, 2008, 2013, 2014, 2016, 2021, 2023 e um sem ano; sem duplicatas de obra. Dois arquivos escaneados (sem camada de texto) exercitam o OCR.

---

## 5. Quatro Runtimes VC++

O venv está em `C:\Users\Public\venv_smoke`. Os quatro runtimes vêm do bundle do instalador e são copiados para dois destinos:

| # | DLL | Tamanho | Origem no bundle | Destino |
|---|-----|---------|------------------|---------|
| 1 | `msvcp140.dll` | 575.056 bytes | `_internal\msvcp140.dll` | `site-packages\pymupdf` E `site-packages\onnxruntime\capi` |
| 2 | `vcruntime140.dll` | 119.192 bytes | `_internal\msvcp140.dll` | `site-packages\pymupdf` E `site-packages\onnxruntime\capi` |
| 3 | `vcruntime140_1.dll` | 49.528 bytes | `_internal\msvcp140_1.dll` | `site-packages\pymupdf` E `site-packages\onnxruntime\capi` |
| 4 | `MSVCP140_1.dll` | 27.448 bytes | `_internal\PySide6\MSVCP140_1.dll` | **Somente** `site-packages\onnxruntime\capi` |

**Motivo:** o CPython carrega extensão com `LOAD_WITH_ALTERED_SEARCH_PATH`, que substitui o application directory pelo diretório do `.pyd`. `pymupdf` precisa de três DLLs; `onnxruntime` precisa de quatro. O teste que separou arquivo ruim de arquivo no lugar errado foi o `ctypes`: nome puro falha, caminho completo carrega.

---

## 6. Setup do Venv

| Item | Valor |
|------|-------|
| Python | 3.12.9 x64, por usuário |
| Instalador | `python-3.12.9-amd64.exe` com `quiet InstallAllUsers=0 PrependPath=1 Include_pip=1 Include_test=0` |
| Local | `C:\Users\tomusagent\AppData\Local\Programs\Python\Python312\python.exe` |
| Alias `python3.exe` da Microsoft Store | **Não serve** |
| Venv | `python -m venv` em `C:\Users\Public\venv_smoke` |
| Instalação de pacotes | `pip install --no-input --progress-bar off` apontando para `C:\Users\Public\omus_pkg` |
| Fonte do zip | `C:\emp\rc143\omus_src.zip` (do host) com `pyproject.toml` e `src` |
| Versões instaladas | `pymupdf 2.2`, `onnxruntime 1.32.0`, `pyside6 6.12.0` |

---

## 7. Duas Armadilhas de Ambiente

1. **Interface de Serviço de Convidado** (nome localizado no Windows) precisa ser habilitada a cada boot para o `Copy-VMFile` funcionar.
2. O `python` do venv **tem que ser chamado por caminho completo**, porque o PATH do usuário aponta para a `Python312` do sistema e não para o venv.

---

## 7. SHA-256 do Executável da Release v1.4.3

| Item | Valor |
|------|-------|
| SHA-256 | `7AA82E78766A1FE8A7FBEDB7DBCE16814465070C7A5305CC45FB9C168B72E862` |
| Tamanho | 289.553.939 bytes |
| Comparação | Diferente do rascunho anterior (`51A75D63FB47EDCFB56E3A295B5F49A2D9389F152EE63136a1fb50542d13440b`, 289.523.454 bytes) |

---

## 8. Smoke Checks Automatizados

Os scripts de validação estão em `packaging/smoke_check_windows.py` e valida:

1. Ausência de `pyi_rth_pkgres` no CArchive do executável
2. Ausência de `pkg_resources` no PYZ
3. Nenhuma dependência pesada de ML (torch, torchvision, transformers, docling) no bundle
4. Presença das DLLs do `onnxruntime`
5. Presença de `QtWebEngineProcess.exe` e `qtwebengine_resources.pak`
6. Presença de `tomus.gui.os_integration` (função `_reveal_windows_shell`) no PYZ
7. Self-test OCR do executável (`--self-test-ocr` com exit code 0)
8. Boot offscreen do executável por 5s (sem Traceback/ImportError/AttributeError/SIGABRT)

---

**Última atualização:** 30/11/2026
