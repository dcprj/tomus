# 05 — Matriz de Riscos, Estimativa de Esforco e Decisoes Pendentes

## 1. Matriz de Riscos e Mitigacoes

| ID | Risco | Probabilidade | Impacto | Mitigacao Concreta |
| :--- | :--- | :---: | :---: | :--- |
| **R-01** | **Paridade de OCR (`ort` + PP-OCR vs RapidOCR):** pequenas diferencas no pre-processamento DBNet/CRNN (sem OpenCV) degradarem a leitura de capas/folhas de rosto em portugues | Alta | Alto | Executar **Spike na Fase 0** comparando saida textual lado a lado nos PDFs escaneados de referencia; avaliar crates maduros (`oar-ocr` / `paddle-ocr-rs`) antes de escrever pre-processamento manual. |
| **R-02** | **Empacotamento dinamico de PDFium e ONNX Runtime no macOS/Windows:** falha de `@rpath` no `.app` macOS ou DLL ausente (`vcruntime140.dll` / `pdfium.dll` / `onnxruntime.dll`) no Windows limpo | Media | Alto | Empacotar via `bundle.resources` do Tauri v2 e validar obrigatoriamente na VM limpa `Tomus-QA-Win11-x64` e em macOS fora do ambiente de dev usando `--self-test-ocr` ja na Fase 0 e Fase 5. |
| **R-03** | **Regressao sutil nas regras de dominio:** `llm.py` (2.476 LOC), `organizer.py` (2.081 LOC), `companion.py` (701 LOC) e `periodicals.py` (451 LOC) acumulam dezenas de edge cases corrigidos ao longo da v1.0–v1.4.3 | Alta | Alto | Nao reescrever "de memoria". Extrair **Golden Fixtures** diretamente dos 509 testes Python atuais e exigir 100% de paridade comportamental em cada fase. |
| **R-04** | **Divergencia de comportamento entre WKWebView (macOS) e WebView2 (Windows):** diferencas sutis de CSS/JS ou drag-and-drop que nao existiam quando ambos usavam Chromium (QtWebEngine) | Media | Medio | Testar a UI no macOS (Safari/WKWebView) e Windows (Edge/WebView2) desde o inicio da Fase 5; evitar APIs experimentais de Chromium em `app.js`/`style.css`. |
| **R-05** | **Gatekeeper (macOS) e SmartScreen (Windows):** a migracao para Rust **nao elimina** avisos de SO sem certificados pagos (Apple Developer ID / Authenticode EV) | Certa | Baixo | Alinhar expectativa: o ganho e em tamanho, velocidade, memoria e estabilidade do bundle, nao na isencao de assinatura. Manter documentacao de primeira execucao (`BUG-PKG-01`). |
| **R-06** | **Curva de compilacao e tempo de CI:** builds Rust + Tauri + `ort` podem levar 8–15 min no GitHub Actions se mal cacheados | Media | Baixo | Usar `Swatinem/rust-cache` no CI, separar workspace em crates granulares (recompilacao incremental) e manter `changes` filter para pular builds em PRs apenas de `docs/`. |
| **R-07** | **Paralisacao de entregas do produto durante a migracao:** desenvolver v2.0 Rust em paralelo pode atrasar itens de valor ao usuario (`FEAT-BATCH-01`) | Media | Medio | Congelar novas features na v1.4.x (apenas bugfixes criticos) e incorporar `FEAT-ENRICH-01`, `FEAT-QA-03` e `PROD-GUI-01` diretamente na v2.0. |

---

## 2. Ganhos Quantitativos Esperados

| Dimensao | Python v1.4.3 (Medido) | Rust + Tauri v2 (Estimado) | Ganho Esperado |
| :--- | :--- | :--- | :--- |
| **Tamanho descompactado (macOS)** | 864 MB | ~65–110 MB (ONNX) / ~20–30 MB (OCR nativo) | **-87% a -96%** |
| **Tamanho do instalador `.dmg`** | 355 MB | ~35–55 MB (ONNX) / ~10–15 MB (OCR nativo) | **-85% a -95%** |
| **Tempo de startup (cold start)** | ~3–6s (PyInstaller + Python + QtWebEngine) | ~0,3–0,8s (binario nativo + WebView do SO) | **5x a 10x mais rapido** |
| **Consumo de RAM em repouso** | ~250–400 MB (Chromium + Python) | ~50–100 MB (WebView nativo + Rust) | **-65% a -75%** |
| **Varredura + SHA-256 + `LibraryIndex`** | Python interpretado + GIL | Rust compilado nativo + I/O concorrente | **5x a 20x mais rapido** |
| **Throughput em lotes com rede (`workers > 1`)** | `ThreadPoolExecutor` com `finalize_lock` global | `tokio` assincrono sem GIL | Melhor escalabilidade e menor jitter |
| **Licenciamento** | Risco AGPLv3 (`PyMuPDF`) em projeto MIT | 100% permissivo (MIT / Apache-2.0) | Conformidade juridica plena |

*Nota sobre gargalo de latencia real:* em lotes grandes com PDFs digitais, o tempo total de ponta a ponta continua dominado pela latencia de rede e cotas dos provedores LLM (Gemini/NVIDIA/Groq). O Rust elimina o gargalo local (startup, varredura, memoria, empacotamento, estabilidade e licenca), mas nao acelera a resposta da API de IA.

---

## 3. Estimativa de Esforco por Fase

Estimativa calibrada para desenvolvimento assistido por IA (fluxo Maestri macOS + Windows) com revisao e QA rigorosos:

| Fase | Escopo Principal | Volume Python Substituido | Esforco Estimado | Risco |
| :--- | :--- | ---: | :--- | :---: |
| **Fase 0** | Setup Rust + Spike `pdfium-render` + Spike `ort`/PP-OCR dual-OS | ~533 LOC (criticos) | **3–5 dias** | Alto |
| **Fase 1** | `tomus-core` + `identifiers` + Golden Fixtures | ~3.100 LOC | **5–7 dias** | Baixo |
| **Fase 2** | `tomus-storage` (`namer`, `companion` ABNT, `index` G1-G4, `organizer`, `audit`) | ~3.314 LOC | **7–10 dias** | Medio-Alto |
| **Fase 3** | `tomus-llm` (5 provedores, cooldown, dispatcher, enrichers, key_validator) | ~3.400 LOC | **7–10 dias** | Alto |
| **Fase 4** | `tomus-pipeline` + validacao headless contra conjunto canonico de 10 PDFs | ~1.582 LOC | **3–5 dias** | Medio |
| **Fase 5** | Tauri v2 + `backend_adapter.js` + Modal Preferencias HTML + Packaging/QA VM | ~5.291 LOC Qt | **7–10 dias** | Medio |
| **Total** | **Migracao completa v1.4.3 -> v2.0 Rust** | **16.515 LOC Python** | **~5 a 8 semanas** | — |

---

## 4. Registro de Decisoes Arquiteturais (ADRs) — Aprovadas em 13/12/2026

Todas as 5 decisoes estruturais foram aprovadas pelo Dono do Produto em **13/12/2026**, liberando o inicio da **Fase 0**:

| ADR | Tema | Decisao Aprovada | Status |
| :--- | :--- | :--- | :--- |
| **ADR-01** | Casca GUI | **Opcao A — Tauri v2** (reaproveitando HTML/CSS/JS atual e migrando `preferences_dialog.py` para modal HTML) | **Aprovada** |
| **ADR-02** | Motor de OCR Offline | **Opcao A — `ort` (ONNX Runtime) + PP-OCRv4/v5 + `image`/`imageproc`** (sem OpenCV; OCR nativo fica como opcional para v2.1+) | **Aprovada** |
| **ADR-03** | Linha Python `v1.4.x` | **Opcao A — Congelar features na `v1.4.x`**, mantendo apenas bugfixes criticos durante a construcao da v2.0 Rust | **Aprovada** |
| **ADR-04** | Escopo de CLI (`PROD-GUI-01`) | **Opcao A — Produto 100% GUI**, preservando apenas `--self-test-ocr` e binario interno de smoke para QA/CI | **Aprovada** |
| **ADR-05** | Repositorio e Branching | **Opcao A — Branch paralelo `v2-rust`** no proprio repositorio `dcprj/tomus` | **Aprovada** |
