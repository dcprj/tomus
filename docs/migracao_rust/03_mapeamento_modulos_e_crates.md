# 03 — Mapeamento de Modulos, Dependencias e Gargalos Criticos

## 1. Mapeamento de Dependencias (`pyproject.toml` -> `Cargo.toml`)

| Dependencia Python | Papel no Tomus | Equivalente Rust Recomendado | Complexidade | Observacoes Tecnicas |
| :--- | :--- | :--- | :--- | :--- |
| `pyside6` (491 MB) | GUI, QWebEngineView, QWebChannel, PreferencesDialog | **Tauri v2** (`tauri`, `tauri-plugin-dialog`, `tauri-plugin-opener`, `tauri-plugin-clipboard-manager`) | Media | Reaproveita 90% do frontend Web; migra `preferences_dialog.py` para modal HTML |
| `pymupdf` (98 MB, AGPLv3) | Extracao de texto, metadados, contagem de paginas, renderizacao p/ OCR | **`pdfium-render`** (PDFium, Apache-2.0) | Media-Alta | Unica biblioteca que cobre extracao robusta + renderizacao de pagina sem AGPL; exige empacotar `libpdfium.dylib` / `pdfium.dll` (~15–25 MB) |
| `rapidocr` + `onnxruntime` + `cv2` (191 MB) | OCR offline de paginas escaneadas | **`ort`** (ONNX Runtime) + **`image`** + **`imageproc`** + modelos PP-OCRv4/v5 (ou `oar-ocr` / `paddle-ocr-rs`) | **Alta** | Elimina OpenCV (86 MB); alternativa secundaria: OCR nativo do SO (detalhado na Secao 3) |
| `pydantic` + `pydantic-settings` + `tomli-w` | Modelos tipados, validacao, leitura/escrita TOML | **`serde`**, **`serde_json`**, **`toml`** / **`toml_edit`**, **`directories`** | Baixa | `toml_edit` preserva comentarios ao gravar `config.toml` |
| `httpx` + `tenacity` | Cliente HTTP e retry/backoff | **`reqwest`** (`rustls-tls`, `json`) + **`tokio`** + logica propria de retry/cooldown | Baixa | Sem dependencia de OpenSSL do SO |
| `google-genai` | Chamadas ao Gemini com structured output JSON | **`reqwest`** direto na API REST `generativelanguage.googleapis.com/v1beta` | Baixa | Payload simples (`systemInstruction`, `generationConfig.responseMimeType = "application/json"`, `responseSchema` via `schemars`) |
| `sqlite3` (stdlib) | Cache local WAL (`state.db`) | **`rusqlite`** (`features = ["bundled"]`) | Baixa | Compila SQLite embutido no binario; zero dependencia externa |
| `rapidfuzz` | Fuzzy matching (`token_sort_ratio`, etc.) | **`rapidfuzz`** (crate oficial do mesmo autor) | Baixa | Paridade algoritmica direta com a versao Python |
| `python-stdnum` | Validacao ISBN-10/13 e ISSN | Implementacao propria (~60 LOC) ou crate **`isbn`** | Baixa | Digitos verificadores ISBN-10, ISBN-13 e ISSN sao aritmetica modular trivial e 100% testavel |
| `zoneinfo` | Calculo da meia-noite `America/Los_Angeles` | **`chrono`** + **`chrono-tz`** | Baixa | Base IANA compilada no binario; elimina `ZoneInfoNotFoundError` no Windows |
| `unicodedata` + `re` + `hashlib` | NFKD, regex, SHA-256 | **`unicode-normalization`**, **`regex`**, **`sha2`** | Baixa | `regex` em Rust e imune a ReDoS (tempo linear garantido) |
| `logging` | Log em arquivo com redacao | **`tracing`** + **`tracing-subscriber`** + **`tracing-appender`** | Baixa | Logs estruturados + layer de redacao de chaves |
| `typer` + `rich` | CLI (ja em remocao por `PROD-GUI-01`) | **`clap`** (opcional, apenas para `--self-test-ocr`) | Baixa | Reduz escopo e dependencias |
| `pytest` + `respx` + `ruff` | Testes, mock HTTP, lint | **`cargo test`**, **`wiremock`** / **`mockito`**, **`cargo clippy`**, **`cargo fmt`** | Baixa | Ecossistema nativo do Rust |

---

## 2. Mapeamento Arquivo-por-Arquivo (`src/tomus/` -> Crates Rust)

| Modulo Python | LOC | Destino Rust | Dificuldade | Pontos de Atencao na Migracao |
| :--- | ---: | :--- | :--- | :--- |
| `core/models.py` | 213 | `tomus-core/src/models.rs` | Baixa | Manter aliases de desserializacao em `DocumentType` (`"Revista Cientifica"` -> `Revista`) e `ProcessStatus` |
| `core/config.py` | 410 | `tomus-core/src/config.rs` | Baixa | Preservar ordem `init > ENV > ./tomus.toml > ~/.config/tomus/config.toml` e pool de chaves separadas por virgula |
| `core/cache.py` | 295 | `tomus-core/src/cache.rs` | Baixa | Manter fail-closed ACL antes de qualquer SQL e filtro contra gravacao de resultados `mock` no cache real |
| `core/scanner.py` | 197 | `tomus-core/src/scanner.rs` | Baixa | Usar `walkdir` + leitura em chunks de 64 KB para SHA-256 e verificacao `%PDF-` nos primeiros bytes |
| `core/taxonomy.py` | 555 | `tomus-core/src/taxonomy.rs` | Media | Embutir `taxonomy_capes.json` com `include_str!`; portar todas as heuristicas de reparo de 4 niveis |
| `core/periodicals.py` | 451 | `tomus-core/src/periodicals.rs` | Media | Muitas regexes e regras finas de fasciculos/romanos/meses — portar com tabela de casos dos 897 LOC de `test_periodicals.py` |
| `core/prompts.py` | 384 | `tomus-core/src/prompts.rs` | Baixa | Manter textos de prompt identicos para nao alterar a taxa de acerto dos LLMs |
| `core/text_utils.py` | 173 | `tomus-core/src/text_utils.rs` | Baixa | Tabela de mapeamento de acentos TeX portavel diretamente |
| `core/file_security.py` | 139 | `tomus-core/src/file_security.rs` | Media | Validar ACL NTFS no Windows real (VM QA) |
| `core/logging.py` | 158 | `tomus-core/src/logging.rs` | Baixa | Portar todas as regexes de redacao de chaves (`AIzaSy`, `sk-ant-`, `nvapi-`, `gsk-`, etc.) |
| `core/session.py` | 64 | `tomus-core/src/session.rs` | Baixa | Ja preparar struct para suportar `FEAT-BATCH-01` (retomada de sub-lotes) |
| `core/enrichers.py` | 589 | `tomus-llm/src/enrichers.rs` | Media | Portar OpenAlex (ja incluir `FEAT-ENRICH-01`: `openalex_api_key`) e Google Books + scoring com `rapidfuzz` |
| `core/key_validator.py` | 335 | `tomus-llm/src/key_validator.rs` | Baixa | Validacao sintatica + ping HTTP assincrono paralelo |
| `core/llm.py` | **2.476** | `tomus-llm/src/{failure,cooldown,dispatcher,gemini,openai_compat,claude}.rs` | **Alta** | Nucleo critico com 2.280 LOC de testes (`test_multi_provider.py`). Quebrar em 6 modulos e manter injeccao de `Clock` para testes deterministicos |
| `core/pipeline.py` | 1.068 | `tomus-pipeline/src/pipeline.rs` | Media-Alta | Portar todas as regras de bloqueio de merge externo (`BUG-ENRICH-01`) por tipo documental |
| `extractors/native_pdf.py` | 102 | `tomus-pdf/src/native.rs` | Media | Validar extracao de texto e metadados com PDFium nos PDFs de referencia |
| `extractors/identifiers.py` | 188 | `tomus-pdf/src/identifiers.rs` | Baixa | Portar blacklists (`ISBN_BLACKLIST`, `DOI_BLACKLIST`), rejeicao de corpos triviais e deteccao CIP |
| `extractors/ocr.py` | 431 | `tomus-ocr/src/{lib,layout,onnx_backend}.rs` | **Alta** | Maior risco tecnico do projeto (ver Secao 3) |
| `storage/namer.py` | 517 | `tomus-storage/src/namer.rs` | Media | Cuidado especial com truncamento por bytes UTF-8 sem quebrar codepoints e `WIN_SAFE_FULL_PATH_CHARS` |
| `storage/companion.py` | 701 | `tomus-storage/src/companion.rs` | Media | Regras ABNT NBR 6023 muito detalhadas — portar com testes snapshot contra `test_companion.py` |
| `storage/organizer.py` | **2.081** | `tomus-storage/src/{index,organizer,audit}.rs` | **Alta** | Quebrar `LibraryIndex` (G1/G2/G3/G4), `LibraryOrganizer` e `audit.rs`; usar `serde_yaml` no lugar do parser manual `_parse_front_matter_safe` (com fallback tolerante) |
| `gui/bridge.py` + `worker.py` + `main_window.py` + `app.py` + `os_integration.py` | 2.141 | `apps/tomus-desktop/src-tauri/src/` | Media | Comandos Tauri + `ManualTriageService` + `SHOpenFolderAndSelectItems` via crate `windows` |
| `gui/widgets/preferences_dialog.py` | **1.731** | `apps/tomus-desktop/ui/` (modal HTML/CSS/JS) | Media | Reescrever as 3 abas (Credenciais + Pool + Teste Live, Provedores & Fallback, Pipeline & Cache) em HTML/CSS/JS no padrao visual ja existente |
| `gui/web/{index.html,style.css,app.js}` | 4.428 | `apps/tomus-desktop/ui/` | **Baixa** | Reaproveitamento direto; criar `backend_adapter.js` traduzindo os 24 pontos de `window.backend` para Tauri `invoke`/`listen` |

---

## 3. Aprofundamento nos Dois Gargalos Tecnicos Criticos

### Gargalo 1: Extracao e Renderizacao de PDF (`PyMuPDF` -> `PDFium`)

- **Por que nao usar crates 100% pure-Rust (`lopdf`, `pdf-extract`, `hayro`) como unica opcao:** PDFs academicos reais contem fontes CMap nao padrao, encodings quebrados, compressao JBIG2/JPEG2000 e tabelas complexas. Crates pure-Rust ainda falham em extracao de texto e nao renderizam paginas escaneadas para bitmap com fidelidade suficiente para OCR.
- **Solucao recomendada — `pdfium-render` (Apache-2.0):**
  - Usa o mesmo motor PDF do Google Chrome (C++ maduro, licenca permissiva compativel com MIT).
  - Resolve **os tres usos de `pymupdf` de uma so vez**: extracao de texto/metadados (`native_pdf.py`), contagem de paginas (`organizer.py`) e renderizacao de paginas em 150/120 DPI (`ocr.py`).
  - Binario dinamico (`libpdfium.dylib` / `pdfium.dll`) empacotado pelo Tauri como `resource`: ~15–25 MB (contra 98 MB do `pymupdf`).
  - **Cuidado operacional:** O PDFium nao e thread-safe por instancia; encapsular em uma thread dedicada ou `Mutex` no `tomus-pdf` (exatamente como o pipeline ja faz).

### Gargalo 2: OCR Offline Multiplataforma (`RapidOCR + OpenCV + ONNXRuntime`)

Existem duas arquiteturas viaveis em Rust, que podem ser abstraidas atras de uma trait `OcrEngine`:

#### Opcao A — ONNX Runtime em Rust (`ort` + PP-OCRv4/v5 + `image`/`imageproc`) **[Recomendada para v2.0]**
- **Como funciona:** Carrega os mesmos modelos `.onnx` do RapidOCR (deteccao DBNet + classificacao de orientacao + reconhecimento CRNN) via crate `ort`, usando `image` e `imageproc` (100% Rust) para redimensionamento, normalizacao e recorte de poligonos — **eliminando completamente o OpenCV (86 MB)**.
- **Vantagens:**
  - Comportamento deterministico e identico em macOS (Intel/Apple Silicon) e Windows x64.
  - Zero dependencia de pacotes de idioma instalados no Windows (critico para VMs limpas e usuarios finais).
  - Mantem a logica de ordenacao geometrica (`_order_boxes_geometricamente`), janela 10+5, prioridade, early stop 15k alnum e timeout absoluto de 60s.
  - Elimina o bug de contencao Apple GCD + OpenCV.
- **Desvantagens:**
  - Mantem ~45–75 MB no bundle (ONNX Runtime + modelos PP-OCR), levando o app total para ~65–110 MB descompactados (~35–55 MB no instalador).
  - Exige cuidado no pre/pos-processamento DBNet/CRNN (mitigavel usando crates existentes como `oar-ocr` / `paddle-ocr-rs` ou validando byte-a-byte contra o RapidOCR em um conjunto de PDFs de teste).

#### Opcao B — OCR Nativo do Sistema Operacional (Apple Vision + WinRT `Windows.Media.Ocr`)
- **Como funciona:** Usa `VNRecognizeTextRequest` (macOS via `objc2-vision`) e `Windows.Media.Ocr.OcrEngine` (Windows via crate `windows`).
- **Vantagens:**
  - Bundle minusculo (**~20–30 MB** descompactado, **~10–15 MB** instalador).
  - Aceleracao por Neural Engine/GPU no macOS (muito mais rapido que CPU ONNX).
- **Desvantagens:**
  - No Windows, `Windows.Media.Ocr` **depende de pacotes de idioma instalados no SO**; em instalacoes minimalistas ou em ingles sem `pt-BR`, o reconhecimento de acentos em portugues degrada ou falha.
  - Dois backends distintos para testar e manter em paridade.

**Recomendacao pratica:** Implementar a trait `OcrEngine` com **Opcao A (`ort` + PP-OCR)** como padrao garantido na `v2.0` (paridade 100% offline e zero surpresas no Windows) e deixar a **Opcao B (Apple Vision / WinRT)** como otimizacao opcional em `v2.1+` com fallback automatico para ONNX.
