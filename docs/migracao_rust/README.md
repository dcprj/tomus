# Analise de Migracao do Tomus: Python para Rust

> **Data da analise:** 12/12/2026
> **Versao analisada:** Tomus `v1.4.3` (baseline `v1.4.1`, repositorio `dcprj/tomus`)
> **Objetivo:** Avaliar viabilidade tecnica, arquitetura alvo, riscos, esforco e roteiro de execucao para substituir integralmente o backend Python/PySide6 por Rust.

## Resumo Executivo

A migracao do Tomus de Python para Rust e **tecnicamente viavel e estrategicamente vantajosa**, com um facilitador arquitetural decisivo: **a interface principal ja e baseada em Web (HTML/CSS/JS — 4.428 LOC)** rodando sobre `QWebEngineView` e comunicando-se com o backend por apenas **24 pontos de contrato** (`window.backend`).

A migracao recomendada combina um **Cargo Workspace modular** no backend com **Tauri v2** como casca desktop (WKWebView no macOS e WebView2 no Windows), eliminando Python, PyInstaller, PySide6/Chromium (491 MB) e OpenCV (86 MB).

| Indicador | Atual (Python v1.4.3) | Alvo (Rust + Tauri v2) | Impacto |
| :--- | :--- | :--- | :--- |
| Bundle descompactado (macOS) | **864 MB** (`dist/Tomus`) | **~65–110 MB** (ONNX) ou **~20–30 MB** (OCR nativo) | Reducao de **87% a 96%** |
| Instalador `.dmg` (macOS) | **355 MB** | **~35–55 MB** (ONNX) ou **~10–15 MB** (OCR nativo) | Reducao de **85% a 95%** |
| Codigo-fonte backend | 16.515 LOC Python (37 arquivos) | ~12.000–15.000 LOC Rust (6 crates) | Tipagem estatica + zero GIL |
| Reaproveitamento da UI | 4.428 LOC Web + 1.731 LOC Qt | ~90% do HTML/CSS/JS reaproveitado | Apenas `preferences_dialog.py` migra para HTML |
| Licenca PDF | PyMuPDF (**AGPLv3** vs MIT do Tomus) | PDFium (**Apache-2.0**) | Elimina conflito de licenciamento |
| Timezone / ACL / TLS | Hacks para `tzdata`, `libcrypto.3.dylib`, `icacls` | `chrono-tz` embutido, `rustls`, Win32/POSIX nativos | Fim dos workarounds de bundle congelado |

## Indice da Documentacao

1. **[01_inventario_arquitetura_atual.md](01_inventario_arquitetura_atual.md)** — Raio-X quantitativo do codigo atual (LOC por modulo, anatomia dos 864 MB do bundle, monolitos, contrato JS-Python, suite de 509 testes e dividas tecnicas).
2. **[02_arquitetura_alvo_rust.md](02_arquitetura_alvo_rust.md)** — Desenho do Cargo Workspace (`tomus-core`, `tomus-pdf`, `tomus-ocr`, `tomus-llm`, `tomus-storage`, `tomus-tauri`), justificativa do Tauri v2, modelo de concorrencia, seguranca e retrocompatibilidade de dados (`config.toml`, `state.db`, `.md` e `manifest.json`).
3. **[03_mapeamento_modulos_e_crates.md](03_mapeamento_modulos_e_crates.md)** — Mapeamento 1-para-1 de cada modulo Python e dependencia do `pyproject.toml` para crates Rust, com aprofundamento nos dois gargalos reais: **extracao/renderizacao de PDF** e **OCR offline**.
4. **[04_plano_migracao_fases.md](04_plano_migracao_fases.md)** — Comparativo de estrategias de migracao, plano executavel em 6 fases, estrategia de paridade comportamental (Golden Tests), novo CI/CD e impacto na orquestracao Maestri (macOS + Windows).
5. **[05_riscos_esforco_e_decisoes.md](05_riscos_esforco_e_decisoes.md)** — Matriz de riscos, estimativa de esforco por fase e lista de 5 decisoes arquiteturais (ADRs) necessarias antes de iniciar a implementacao.

## Veredito Recomendado

- **Nao fazer reescrita "Big Bang" no branch `develop` atual.**
- **Nao usar migracao hibrida via PyO3/Maturin** (mantem PySide6 + PyInstaller de 864 MB ate o fim e gera codigo descartavel de FFI).
- **Recomendado:** Manter a linha `v1.4.x` (Python) congelada apenas para correcoes criticas enquanto a **`v2.0` (Rust + Tauri v2)** e construida em paralelo em fases incrementais, validada contra uma bateria de **Golden Tests** extraida dos 509 testes atuais e do conjunto canonico de PDFs de referencia.
