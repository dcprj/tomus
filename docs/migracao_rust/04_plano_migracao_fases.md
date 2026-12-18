# 04 — Plano de Migracao em Fases, Paridade e CI/CD

## 1. Comparativo de Estrategias de Migracao

| Estrategia | Descricao | Pros | Contras | Veredito |
| :--- | :--- | :--- | :--- | :--- |
| **1. Linha v2.0 Paralela (Cargo + Tauri v2) com Golden Tests** | Congela `v1.4.x` (Python) apenas para bugfixes criticos e constroi `v2.0` em Rust/Tauri em branch dedicado (`v2-rust`), validando paridade contra fixtures dos 509 testes atuais | Zero codigo FFI descartavel; arquitetura limpa desde o dia 1; resolve `REFACT-MOD-01` e remove 864 MB de bundle; usuarios beta nao sofrem regressao | Exige disciplina de escopo para nao desenvolver novas features em duplicidade no Python | **Recomendada** |
| **2. Strangler Fig via PyO3/Maturin** | Reescreve `core/` e `storage/` em Rust e expoe como extensao Python para o app PySide6 atual | Entregas incrementais dentro da v1.x | Mantem PySide6 + PyInstaller (864 MB) ate a ultima fase; adiciona ~2.000 LOC de cola PyO3 que serao jogadas fora ao migrar para Tauri; complica CI dual-OS | Nao recomendada |
| **3. Big Bang no `develop`** | Substitui `src/tomus/` de uma vez no branch principal de desenvolvimento | Sem manutencao de duas linhas | Alto risco de travar releases beta por meses e perder referencia executavel para depurar divergencias | Nao recomendada |

---

## 2. Roteiro Executavel em 6 Fases

### Fase 0 — Fundacao, Toolchain e Spike de Prova de Conceito (PDF + OCR)
**Objetivo:** Eliminar os dois maiores riscos tecnicos ANTES de portar regras de negocio.
- Instalar toolchain Rust (`rustup`, `cargo`, `clippy`, `rustfmt`) no macOS e na maquina/VM Windows.
- Criar branch `v2-rust` e esqueleto do Cargo Workspace (`Cargo.toml` + 6 crates).
- **Spike 1 (`tomus-pdf`):** Validar `pdfium-render` extraindo texto/metadados e renderizando paginas (150/120 DPI) no macOS e no Windows.
- **Spike 2 (`tomus-ocr`):** Validar `ort` + modelos PP-OCRv4/v5 + `image`/`imageproc` rodando o equivalente a `--self-test-ocr` (reconhecendo `"TOMUS"` e `"2026"`) e testando 2+ PDFs escaneados do conjunto de referencia.
- **Criterio de saida (Gate):** `tomus-pdf` + `tomus-ocr` compilam e passam em smoke test identico no macOS e no Windows (VM `Tomus-QA-Win11-x64`) com `used_ocr = true` verificado (`FEAT-QA-03`).

### Fase 1 — Nucleo Deterministico e Golden Test Suite (`tomus-core` + `tomus-pdf/identifiers`)
**Objetivo:** Portar toda a logica pura de dominio, configuracao e cache com paridade comprovada.
- Exportar **Golden Fixtures** a partir do Python v1.4.3 (casos de entrada/saida em JSON) cobrindo:
  - `taxonomy.py` (normalizacao e reparo de 4 niveis CAPES/CNPq);
  - `periodicals.py` (897 LOC de `test_periodicals.py`);
  - `identifiers.py` (ISBN/ISSN/DOI, blacklists e CIP);
  - `text_utils.py` (acentos TeX) e `prompts.py` (autores e titulos genericos).
- Implementar `models`, `config`, `cache` (SQLite WAL compativel com `state.db`), `scanner`, `file_security` (0600/ACL) e `logging` (redacao).
- **Criterio de saida (Gate):** 100% das golden fixtures passando em `cargo test` no macOS e Windows; `tomus-core` le `config.toml` e `state.db` gerados pela v1.4.3 sem erro.

### Fase 2 — Storage, Deduplicacao e ABNT (`tomus-storage`)
**Objetivo:** Portar `namer.py`, `companion.py` e `organizer.py` (3.314 LOC) de forma modular.
- Implementar `namer.rs` (sanitizacao cross-OS, truncamento seguro UTF-8 e limite `WIN_SAFE_FULL_PATH_CHARS`).
- Implementar `companion.rs` (front matter YAML, trilha de auditoria e ABNT NBR 6023 para todos os tipos documentais).
- Implementar `index.rs` (`LibraryIndex` L1/L2/L3 + Guardas G1/G2/G3/G4 + comparacao de edicoes).
- Implementar `organizer.rs` e `audit.rs` (materializacao, `duplicatas/`, `obsoletos/`, `revisao_manual/`, promocao manual e auditoria read-only `FEAT-AUDIT-01`).
- **Criterio de saida (Gate):** Testes de paridade de saida `.md` (diff estrutural), testes de `LibraryIndex` (equivalentes a `test_library_index_dedup_obsolete.py` — 493 LOC) e testes de caminhos longos Windows passando no CI dual-OS.

### Fase 3 — Provedores LLM, Cooldown e Enriquecedores (`tomus-llm`)
**Objetivo:** Portar o monolito `llm.py` (2.476 LOC) + `enrichers.py` (589 LOC) + `key_validator.py` (335 LOC) de forma limpa e assincrona.
- Quebrar `llm.py` em `failure.rs`, `cooldown.rs`, `dispatcher.rs`, `gemini.rs`, `openai_compat.rs` (NVIDIA, DeepSeek, Groq com cadenciamento 8k TPM) e `claude.rs`.
- Injetar trait `Clock` / `Sleeper` para portar os cenarios deterministicos de `test_multi_provider.py` (2.280 LOC) usando `wiremock`.
- Portar `enrichers.rs` (OpenAlex + `openalex_api_key` do `FEAT-ENRICH-01` + Google Books + `rapidfuzz`).
- **Criterio de saida (Gate):** Suite de resiliencia multi-provedor (401/403 permanente, 404 por par, 429 RPD meia-noite Pacifico via `chrono-tz`, 429 RPM/TPM, sonda unica, protecao de geracao) 100% verde offline.

### Fase 4 — Pipeline Completo e Validacao Headless (`tomus-pipeline`)
**Objetivo:** Conectar os 5 estagios e validar o motor de ponta a ponta antes da GUI.
- Implementar `run_pipeline` com `tokio`, `CancellationToken`, emissao de `PipelineEvent`, regras de bloqueio de merge (`BUG-ENRICH-01`) e `ManualTriageService` (aprovacao + undo).
- Implementar binario de validacao headless / `--self-test-ocr` e rodar o conjunto canonico de 10 PDFs de referencia lado a lado com o Python v1.4.3.
- **Criterio de saida (Gate):** Paridade de classificacao, nomes gerados, `.md` companheiros, `manifest.json` e `used_ocr` no conjunto de referencia em macOS e Windows.

### Fase 5 — Casca Tauri v2, Migracao de Preferencias e Empacotamento (`apps/tomus-desktop`)
**Objetivo:** Substituir `PySide6` + `PyInstaller` + `Inno Setup`/`create-dmg` pelo app Tauri v2.
- Criar projeto Tauri v2 copiando `src/tomus/gui/web/` para `apps/tomus-desktop/ui/`.
- Criar `backend_adapter.js` mapeando os 24 pontos de `window.backend` para `invoke()` e `listen()` do Tauri (evitando reescrever `app.js`).
- Portar `preferences_dialog.py` (1.731 LOC) para modal HTML/CSS/JS com as 3 abas (Credenciais + Pool + Teste Live assincrono, Provedores & Fallback reordenavel, Pipeline & Cache) + modal de gerenciamento de Cache.
- Portar `os_integration.rs` (Finder `open -R` e Win32 `SHOpenFolderAndSelectItems`) e `_is_safe_path` com testes de AppSec equivalentes a `test_auditoria_bridge_seguranca.py` e `test_auditoria_seguranca.py`.
- Configurar `tauri.conf.json` para empacotar `libpdfium` e modelos PP-OCR como recursos, gerando `.dmg` (macOS) e instalador NSIS per-user sem admin (Windows).
- **Criterio de saida (Gate):** Smoke test manual e automatizado na VM Windows (`Tomus-QA-Win11-x64`) e no macOS, verificando instalacao limpa, primeira execucao, `--self-test-ocr`, organizacao real, triagem manual, auditoria e desinstalacao.

---

## 3. Impacto no CI/CD (`.github/workflows/`) e Governanca Maestri

### 3.1 Novo CI (`ci.yml`)
- **Lint & Format:** `cargo fmt --check` + `cargo clippy --workspace --all-targets -- -D warnings` (substitui `ruff`).
- **Seguranca & Supply Chain:** Mantem `gitleaks` e validacao de nomes de arquivo estritamente ASCII; adiciona `cargo audit` (vulnerabilidades) e `cargo deny` (verificacao automatica de licencas — garante zero dependencias GPL/AGPL!).
- **Testes Dual-OS:** Matriz `macos-latest` e `windows-latest` executando `cargo test --workspace` com cache de compilacao (`Swatinem/rust-cache`). Nao precisa mais de `QT_QPA_PLATFORM=offscreen` nem matriz Python 3.11/3.12.

### 3.2 Novo Release (`release.yml`)
- Substitui PyInstaller + Inno Setup/create-dmg por `tauri-apps/tauri-action` (ou `cargo tauri build`), gerando `.dmg` (macOS) e `_x64-setup.exe` (Windows NSIS per-user) + `SHA256SUMS.txt` relativo (preservando a verificacao ja existente).
- Verificacao de consistencia de versao passa a conferir a tag `vX.Y.Z` contra `Cargo.toml` e `tauri.conf.json` em vez de `pyproject.toml`.

### 3.3 Governanca Maestri (macOS + Windows)
- O fluxo `feature/* -> develop -> stage -> main` e a comunicacao assincrona entre `Chefe macOS` e `Chefe Windows` continuam identicos.
- **Mudanca operacional em `AGENTS.md`:** atualizar referencias de `.venv`/`ruff`/`pytest`/`pyproject.toml` para `cargo`/`clippy`/`cargo test`/`Cargo.toml` apenas quando o branch `v2-rust` for promovido; manter as instrucoes atuais intactas na linha `v1.4.x`.
- **Bonus na sinergia do backlog:** Itens como `FEAT-BATCH-01` (sub-lotes com retomada), `FEAT-ENRICH-01` (`openalex_api_key`), `FEAT-QA-03` (`used_ocr` no smoke) e `PROD-GUI-01` (remocao da CLI) encaixam naturalmente na v2.0 Rust sem retrabalho.
