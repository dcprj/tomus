# 01 — Inventario Tecnico e Arquitetura Atual (Python v1.4.3)

## 1. Metricas Gerais do Repositorio

Levantamento exato realizado sobre o workspace `/Users/dario/projetos/tomus` (excluindo `.git`, `.venv`, `dist`, `build` e binarios):

| Diretorio | Linguagens / Extensoes | Arquivos | Linhas de Codigo (LOC) |
| :--- | :--- | ---: | ---: |
| `src/tomus/` (backend + GUI Qt) | `.py` | 37 | **16.515** |
| `src/tomus/gui/web/` (frontend Web) | `.js` (2.598), `.css` (1.637), `.html` (649) | 4 | **4.884** *(4.428 proprios + 456 `qwebchannel.js`)* |
| `src/tomus/` (recursos texto) | `.json` (128), `.svg` (3) | 2 | **131** |
| `tests/` | `.py` (33 suites, **509 testes coletados**) | 33 | **12.145** |
| `packaging/` | `.sh`, `.ps1`, `.spec`, `.py`, `.iss` | 11 | **1.271** |
| `scripts/` | `.py`, `.sh`, `.ps1` | 6 | **690** |
| `.github/workflows/` | `.yml` (`ci.yml`, `release.yml`) | 2 | **434** |
| **Total de codigo** | | **95** | **36.070** |

Observacao: embora `typer` e `rich` ainda constem em `pyproject.toml`, o pacote `src/tomus/cli/` nao existe mais no codigo ativo (alinhado ao item `PROD-GUI-01` do backlog). O produto e 100% orientado a GUI, com apenas um gancho headless (`--self-test-ocr`) em `src/tomus/gui/app.py`.

---

## 2. Mapa de Modulos em `src/tomus/`

### 2.1 Camada Core (`src/tomus/core/` — 7.058 LOC Python + 128 LOC JSON)

| Modulo | LOC | Responsabilidade Principal | Dependencias Externas |
| :--- | ---: | :--- | :--- |
| `llm.py` | **2.476** | 5 provedores (Gemini, NVIDIA, DeepSeek, Groq, Claude), `FallbackLLMDispatcher`, `_PoolCooldownState`, classificacao de falhas HTTP, cadenciamento Groq (8k TPM), reset meia-noite Pacifico | `google-genai`, `httpx`, `zoneinfo` |
| `pipeline.py` | **1.068** | Orquestrador de 5 estagios (Scanner -> Cache -> Extrator -> Enriquecedor -> LLM -> Organizer), `ThreadPoolExecutor` com `finalize_lock`, merge de metadados, emissao de `PipelineEvent` | `rapidfuzz` |
| `enrichers.py` | **589** | Consultas HTTP a OpenAlex (DOI/titulo) e Google Books (ISBN/titulo+autor), fuzzy matching e scoring de candidatos | `httpx`, `tenacity`, `rapidfuzz` |
| `taxonomy.py` | **555** | Carregamento de `taxonomy_capes.json`, normalizacao, reparo de 4 niveis CAPES/CNPq e resolucao por autor/titulo | stdlib |
| `periodicals.py` | **451** | Identidade serial de revistas (`SerialIdentity`), parsing de romanos/fasciculos/meses/suplementos, canonicalizacao de periodicos | stdlib |
| `config.py` | **410** | `AppConfig` com precedencia `CLI/init > ENV > ./tomus.toml > ~/.config/tomus/config.toml`, mascara de chaves, template inicial | `pydantic`, `pydantic-settings` |
| `prompts.py` | **384** | Construcao de system prompt e payload de contexto, normalizacao de autores e deteccao de autores institucionais / titulos genericos | stdlib |
| `key_validator.py` | **335** | Validacao sintatica e live-check (dry-run HTTP) de chaves dos 5 provedores + Google Books | `httpx` |
| `cache.py` | **295** | Cache SQLite WAL (`~/.cache/tomus/state.db`) com tabelas `processed_files` e `model_aliases`, fail-closed ACL 0600 | `sqlite3` |
| `models.py` | **213** | Entidades de dominio (`DocumentType`, `ProcessStatus`, `ExtractedDocument`, `ExternalMetadata`, `LLMClassificationOutput`, `ExecutionSummary`, `PipelineEvent`) | `pydantic` |
| `scanner.py` | **197** | Varredura recursiva/plana, validacao de assinatura `%PDF-`, calculo SHA-256 em streaming, filtro de ocultos e contencao de diretorio | stdlib |
| `text_utils.py` | **173** | Normalizacao de acentos TeX/LaTeX quebrados em PDFs academicos (`BUG-TXT-01`) | stdlib |
| `logging.py` | **158** | Configuracao de logs em `~/.tomus/tomus.log` com `RedactingFilter` para chaves de API | stdlib |
| `file_security.py` | **139** | Permissao restrita 0600 em POSIX (`os.chmod`) e NTFS no Windows (`whoami /user` + `icacls`) | stdlib / `subprocess` |
| `session.py` | **64** | Persistencia basica de estado de sessao (`SessionState`) | `pydantic` |

### 2.2 Camada Extractors (`src/tomus/extractors/` — 832 LOC Python)

| Modulo | LOC | Responsabilidade Principal | Dependencias Externas |
| :--- | ---: | :--- | :--- |
| `ocr.py` | **431** | OCR seletivo (janela 10 primeiras + 5 ultimas, max 15 paginas, 150/120 DPI, ordem prioritaria, early stop em 15k alnum, timeout absoluto 60s, ordenacao geometrica de caixas) | `pymupdf` (`fitz`), `rapidocr`, `onnxruntime`, `cv2` |
| `identifiers.py` | **188** | Extracao/normalizacao de DOI, ISBN-10/13, ISSN, blacklists de contaminantes e deteccao de ficha catalografica CIP | `python-stdnum` |
| `native_pdf.py` | **102** | Extracao de metadados e texto nativo das 10 primeiras + 5 ultimas paginas, deteccao de `needs_ocr` (< 30 alnum/pagina em >50%) | `pymupdf` (`fitz`) |
| `__init__.py` | **74** | Fachada `extract_document_content` (nativo -> OCR seletivo -> identificadores -> CIP) | interno |
| `ocr_docling.py` | **37** | Shim de retrocompatibilidade redirecionando para `ocr.py` (Docling foi removido) | interno |

### 2.3 Camada Storage (`src/tomus/storage/` — 3.314 LOC Python)

| Modulo | LOC | Responsabilidade Principal | Dependencias Externas |
| :--- | ---: | :--- | :--- |
| `organizer.py` | **2.081** | `LibraryIndex` (deduplicacao em 3 camadas: SHA-256, DOI/ISBN/ISSN, fingerprint + Guardas G1/G2/G3/G4), comparacao de edicoes, promocao/rebaixamento para `obsoletos/` e `duplicatas/`, revisao manual, auditoria read-only (`FEAT-AUDIT-01`), protecao `MAX_PATH` Windows | `pymupdf` (apenas `_read_pdf_page_count`) |
| `companion.py` | **701** | Geracao de arquivos `.md` companheiros com front matter YAML, trilha de auditoria e referencias **ABNT NBR 6023** (Livro, Artigo, Revista, Tese/Dissertacao, Outros) | stdlib |
| `namer.py` | **517** | Sanitizacao de nomes cross-OS, truncamento por fronteira de palavra em bytes UTF-8 (`MAX_BYTES` e `WIN_SAFE_FULL_PATH_CHARS`), formatacao academica e de periodicos | stdlib |

### 2.4 Camada GUI (`src/tomus/gui/` — 5.291 LOC Python + 4.884 LOC Web)

| Modulo | LOC | Responsabilidade Principal | Dependencias Externas |
| :--- | ---: | :--- | :--- |
| `widgets/preferences_dialog.py` | **1.731** | Unico dialogo nativo Qt complexo: 3 abas (Credenciais + Pool de Chaves + Teste Live assincrono, Provedores & Fallback reordenavel, Pipeline & Cache) | `PySide6`, `tomli-w` |
| `bridge.py` | **969** | Ponte `QWebChannel` (`window.backend`), validacao de caminhos seguros (`_is_safe_path` POSIX/Windows + bloqueio de symlinks/UNC), rate-limit de validacao de chaves, dialogo de cache | `PySide6` |
| `theme.py` | **545** | Tokens visuais e QSS para dialogos Qt (Editorial Paper) | stdlib |
| `worker.py` | **514** | `PipelineWorker` (`QThread`) e `ManualTriageService` (aprovacao e undo de triagem manual) | `PySide6` |
| `app.py` | **302** | Entry point, `_apply_webengine_defenses()` (workarounds SIGABRT/sandbox PyInstaller) e `--self-test-ocr` | `PySide6`, `pymupdf` |
| `icons.py` | **288** | Renderizacao de icones SVG para Qt | `PySide6` |
| `main_window.py` | **195** | Janela principal hospedando `QWebEngineView` e `QWebChannel` | `PySide6` |
| `os_integration.py` | **160** | Abrir arquivo e revelar no Finder/Explorer (incluindo Win32 Shell API `SHOpenFolderAndSelectItems` via `ctypes`) | `ctypes` / `subprocess` |
| `web/app.js` + `index.html` + `style.css` | **4.428** | Toda a interface principal: bancada, selecao de pastas, progresso em tempo real, grade de resultados, inspetor de triagem manual, auditoria de biblioteca, modais Sobre/Apoio | JS/HTML5/CSS3 puro (sem framework) |

---

## 3. Anatomia do Bundle Atual (Por que o Tomus pesa 864 MB)

Medicao real sobre `dist/Tomus` (v1.4.3 macOS, build PyInstaller):

| Componente dentro de `_internal/` | Tamanho | % do Total | Papel Atual |
| :--- | ---: | ---: | :--- |
| `PySide6` (Qt6 + QtWebEngine/Chromium) | **491 MB** | 56,8% | Apenas para hospedar o HTML/JS e o modal de Preferencias |
| `pymupdf` (MuPDF) | **98 MB** | 11,3% | Extracao de texto + renderizacao de pagina para OCR + contagem de paginas |
| `cv2` (OpenCV headless) | **86 MB** | 10,0% | Dependencia transitiva do RapidOCR (causa conflito de threads GCD e `libcrypto.3.dylib`) |
| `onnxruntime` | **75 MB** | 8,7% | Motor de inferencia CPU para modelos PP-OCR |
| `rapidocr` | **30 MB** | 3,5% | Modelos `.onnx` de deteccao/classificacao/reconhecimento + wrappers |
| Demais (`cryptography`, `PIL`, `numpy`, `Python.framework`, `pydantic_core`, `shapely`, `rapidfuzz`, `stdnum`, etc.) | **84 MB** | 9,7% | Runtime Python e bibliotecas auxiliares |
| **Total descompactado (`dist/Tomus`)** | **864 MB** | **100%** | Compactado no `.dmg`: **355 MB** |

---

## 4. Contrato Completo Frontend Web <-> Backend (24 pontos)

O frontend `src/tomus/gui/web/app.js` interage com o backend por um contrato enxuto e bem delimitado via `window.backend`:

- **Comandos sincronos/assincronos (19):** `getInitialState`, `browseSource`, `browseTarget`, `startOrganize`, `cancelPipeline`, `checkProviderKey`, `getProviderKeyStatus`, `openPreferences`, `openCacheDialog`, `openPdf`, `revealPath`, `copyToClipboard`, `openExternalUrl`, `approveManualTriage`, `listManualReviewItems`, `promoteFromManualReview`, `auditLibrary`, `recolocarNaFila`, `confirmarIntegridade` (alem de `validateProviderKey` e `undoManualTriage` expostos em `bridge.py`).
- **Eventos/Sinais emitidos pelo backend (5):** `pipelineEvent`, `pipelineFinished`, `sourceChanged`, `targetChanged`, `keyStatusChanged`.

Esse acoplamento estreito e a principal razao pela qual migrar para Rust + Tauri v2 nao exige reescrever a interface do usuario.

---

## 5. Dores Tecnicas e Riscos Atuais que o Rust Resolve

1. **Peso e fragilidade do empacotamento PyInstaller:** 864 MB descompactados, `pyinstaller.spec` de 209 linhas com exclusoes manuais de `cv2/.dylibs/libcrypto.3.dylib`, coleta fragil de `QtWebEngineProcess` e workarounds de sandbox em `app.py`.
2. **Conflito de licenciamento (PyMuPDF):** O Tomus e licenciado sob **MIT**, enquanto o PyMuPDF/MuPDF usa **AGPLv3** (comercial para uso nao-AGPL). Substituir por **PDFium (Apache-2.0)** elimina essa exposicao juridica.
3. **Contencao de threads e GIL:** `pipeline.py` serializa OCR e finalizacao com `finalize_lock`, e `ocr.py` precisa forcar `cv2.setNumThreads(0)` e `OPENCV_FOR_THREADS_NUM=1` para evitar deadlock/contencao entre Apple GCD e ONNX Runtime no macOS.
4. **Falhas de ambiente multiplataforma:** Dependencia de `tzdata` no Windows (`ZoneInfoNotFoundError` em `llm.py`), risco de `icacls` via subprocesso e divergencias entre `.venv` macOS e Windows (ex.: quebra silenciosa de OCR no smoke Windows registrada em `FEAT-QA-03`).
5. **Monolitos identificados no proprio backlog (`REFACT-MOD-01`):** `llm.py` (2.476 LOC), `organizer.py` (2.081 LOC), `app.js` (2.142 LOC) e `preferences_dialog.py` (1.731 LOC) ja demandam modularizacao antes da v2.0.
