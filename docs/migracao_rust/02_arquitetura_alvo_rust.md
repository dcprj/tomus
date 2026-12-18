# 02 — Arquitetura Alvo em Rust

## 1. Escolha da Casca Desktop (GUI): Tauri v2

Antes de desenhar os crates, a decisao estrutural mais importante e a camada de interface grafica:

| Alternativa | Reaproveitamento da UI atual | Tamanho estimado do bundle | Maturidade macOS + Windows | Custo de migracao da UI |
| :--- | :--- | :--- | :--- | :--- |
| **Tauri v2 (Recomendado)** | **~90%** (`index.html`, `style.css`, `app.js`) | ~65–110 MB (ONNX) / ~20–30 MB (OCR nativo) | Excelente (WKWebView + WebView2 nativos) | **Baixo** (portar `preferences_dialog.py` para HTML + adapter de 24 comandos) |
| **Slint / Iced / egui** | **0%** (reescrita total de 4.428 + 1.731 LOC) | ~55–95 MB (ONNX) / ~15–25 MB (OCR nativo) | Boa, mas tipografia/tabelas/modais exigem muito codigo manual | **Muito Alto** |
| **Qt6 + `cxx-qt`** | ~90% (mantem QtWebEngine) | ~550+ MB (mantem Chromium/Qt) | Complexa no build Windows/macOS | Alto e nao resolve o peso do bundle |

**Por que Tauri v2 vence com folga:**
1. Remove imediatamente **491 MB** de `PySide6` + `QtWebEngine` usando o WebView nativo do SO (WKWebView no macOS 12+, WebView2 pre-instalado no Windows 10/11).
2. Preserva o design Editorial Paper, tabelas, modais, inspetor de triagem manual e auditoria ja validados pelos usuarios em `src/tomus/gui/web/`.
3. Substitui `qwebchannel.js` + `bridge.py` por comandos tipados `#[tauri::command]` e eventos `app.emit("pipeline-event", ...)`, com um fino adapter `window.backend` em JS para minimizar mudancas em `app.js`.
4. Elimina `preferences_dialog.py` (1.731 LOC de PySide6) ao move-lo para um modal/aba HTML dentro do mesmo design system, unificando toda a experiencia visual.
5. Traz empacotamento nativo integrado (`tauri-bundler`) para `.app`/`.dmg` (macOS) e instalador NSIS/MSI per-user sem admin (Windows), alem de suporte nativo a assinatura e notarizacao futuras.

---

## 2. Estrutura do Cargo Workspace

A arquitetura alvo aproveita a migracao para resolver o item `REFACT-MOD-01` na raiz, quebrando os monolitos em **6 crates coesos** dentro de um Cargo Workspace:

```text
tomus/
├── Cargo.toml                      # Workspace root
├── crates/
│   ├── tomus-core/                 # Dominio, config, taxonomia, periodicos, prompts, scanner, cache, seguranca
│   │   ├── src/
│   │   │   ├── models.rs           # DocumentType, ProcessStatus, ExtractedDocument, etc.
│   │   │   ├── config.rs           # AppConfig (ENV > ./tomus.toml > ~/.config/tomus/config.toml)
│   │   │   ├── taxonomy.rs         # CAPES/CNPq embutida via include_str! + reparo 4 niveis
│   │   │   ├── periodicals.rs      # SerialIdentity, romanos, fasciculos, datas, canonical_journal
│   │   │   ├── prompts.rs          # System prompt, payload, normalizacao de autores
│   │   │   ├── text_utils.rs       # Normalizacao de acentos TeX
│   │   │   ├── scanner.rs          # Varredura, %PDF-, SHA-256 streaming
│   │   │   ├── cache.rs            # SQLite WAL (rusqlite) — schema 100% compativel
│   │   │   ├── file_security.rs    # chmod 0600 (Unix) / ACL restritiva (Windows)
│   │   │   ├── logging.rs          # tracing + RedactingLayer para chaves de API
│   │   │   └── session.rs          # Estado de sessao e suporte futuro a FEAT-BATCH-01
│   │   └── resources/
│   │       └── taxonomy_capes.json
│   │
│   ├── tomus-pdf/                  # Extracao nativa de PDF, renderizacao de paginas e identificadores
│   │   └── src/
│   │       ├── native.rs           # PDFium (pdfium-render): metadados, texto 10+5 paginas, contagem
│   │       ├── render.rs           # Renderizacao de pagina para RGBA/PNG (150/120 DPI)
│   │       └── identifiers.rs      # DOI, ISBN-10/13, ISSN, blacklists, deteccao CIP
│   │
│   ├── tomus-ocr/                  # Motor de OCR seletivo (trait OcrEngine plugavel)
│   │   └── src/
│   │       ├── lib.rs              # Janela 10+5, prioridade, early stop 15k alnum, timeout 60s
│   │       ├── layout.rs           # Ordenacao geometrica de caixas (y_mid, x0)
│   │       ├── onnx_backend.rs     # ort (ONNX Runtime) + PP-OCRv4/v5 + image/imageproc (sem OpenCV)
│   │       └── native_backend.rs   # (Opcional/v2.1) Apple Vision / Windows.Media.Ocr
│   │
│   ├── tomus-llm/                  # Provedores LLM, enrichers externos e dispatcher com cooldown
│   │   └── src/
│   │       ├── provider.rs         # Trait LlmProvider (async) + MockLlmProvider
│   │       ├── failure.rs          # FailureDecision tipado + Pacific midnight (chrono-tz)
│   │       ├── cooldown.rs         # PoolCooldownState (tokio::sync::Mutex + Notify)
│   │       ├── dispatcher.rs       # FallbackLLMDispatcher (familias, cursor, sonda unica)
│   │       ├── gemini.rs           # REST API direta via reqwest (structured output JSON)
│   │       ├── openai_compat.rs    # Base compartilhada: NVIDIA NIM, DeepSeek, Groq (com cadenciamento)
│   │       ├── claude.rs           # Anthropic Messages API via reqwest
│   │       ├── key_validator.rs    # Validacao sintatica + live-check assincrono
│   │       └── enrichers.rs        # OpenAlex (DOI/titulo/API key) + Google Books (ISBN/titulo)
│   │
│   ├── tomus-storage/              # Organizacao fisica, deduplicacao, nomeacao e ABNT
│   │   └── src/
│   │       ├── namer.rs            # Sanitizacao cross-OS, truncamento UTF-8 e WIN_SAFE_FULL_PATH_CHARS
│   │       ├── companion.rs        # Front matter YAML, trilha auditoria e ABNT NBR 6023
│   │       ├── index.rs            # LibraryIndex (L1 SHA-256, L2 DOI/ISBN/ISSN, L3 fingerprint + G1-G4)
│   │       ├── organizer.rs        # Materializacao, duplicatas/, obsoletos/, revisao_manual/, promocao
│   │       └── audit.rs            # Auditoria read-only da biblioteca (FEAT-AUDIT-01)
│   │
│   └── tomus-pipeline/             # Orquestrador de 5 estagios + servico de triagem manual
│       └── src/
│           ├── pipeline.rs         # run_pipeline assincrono/hibrido + CancellationToken
│           └── triage.rs           # ManualTriageService (aprovacao + undo)
│
├── apps/
│   └── tomus-desktop/              # App Tauri v2 (substitui src/tomus/gui/ + packaging/)
│       ├── src-tauri/
│       │   ├── Cargo.toml
│       │   ├── tauri.conf.json
│       │   └── src/
│       │       ├── main.rs         # Intercepta --self-test-ocr antes de subir GUI
│       │       ├── commands.rs     # 21 comandos #[tauri::command] + validacao de path seguro
│       │       └── os_integration.rs # open / reveal (Finder + Win32 SHOpenFolderAndSelectItems)
│       └── ui/                     # Frontend Web reaproveitado de src/tomus/gui/web/
│           ├── index.html
│           ├── style.css
│           ├── app.js              # + modal de Preferencias migrado de preferences_dialog.py
│           └── backend_adapter.js  # Ponte window.backend -> @tauri-apps/api invoke/listen
└── tests/
    └── golden/                     # Fixtures JSON/MD/PDF para paridade 1-para-1 com Python v1.4.3
```

---

## 3. Modelo de Concorrencia (Fim do GIL e da Contencao de Threads)

No Python atual (`pipeline.py`), um unico `finalize_lock` serializa tanto o OCR quanto o SQLite e o `LibraryOrganizer`, e o `ThreadPoolExecutor` so paraleliza chamadas HTTP sincronas.

Em Rust, o pipeline separa claramente workloads **CPU-bound** e **I/O-bound**:
- **Runtime assincrono (`tokio`):** gerencia todas as chamadas de rede (OpenAlex, Google Books, 5 provedores LLM, validacao live de chaves) e o streaming de `PipelineEvent` para a WebView via canais `mpsc`.
- **Pool de bloqueio controlado (`tokio::task::spawn_blocking` + `Semaphore`):** executa extracao PDF e OCR com limite explicito de concorrencia (padrao 1 para OCR para nao saturar RAM/CPU, configuravel), com cancelamento cooperativo via `tokio_util::sync::CancellationToken`.
- **Estado compartilhado sem deadlocks:**
  - `PoolCooldownState` protegido por `tokio::sync::Mutex` + `tokio::sync::Notify` (substitui `threading.Condition` sem bloquear threads do runtime).
  - `LibraryOrganizer` e `FileCache` (SQLite WAL) encapsulados em atores ou `Mutex` dedicado apenas para a fase curta de materializacao/gravacao, nunca segurando lock durante rede ou OCR.

---

## 4. Seguranca e Controles Preservados

Todos os requisitos de seguranca auditados no Tomus v1.4.x sao preservados ou fortalecidos:

1. **Contencao de caminhos (`_is_safe_path`):** Portado para `tomus-desktop/src-tauri/src/security.rs`, mantendo bloqueio de dotfiles, pastas protegidas (`.ssh`, `.gnupg`, `.aws`, etc.), raizes do sistema POSIX/Windows, caminhos UNC (`\\servidor\...`) e verificacao de symlinks em cada componente do caminho. Alem disso, o sistema de **Capabilities/Permissions do Tauri v2** restringe nativamente o que a WebView pode invocar.
2. **Permissoes restritas 0600 / ACL NTFS (fail-closed):**
   - POSIX (macOS/Linux): `std::os::unix::fs::PermissionsExt::from_mode(0o600)` aplicado antes de qualquer operacao SQL no `state.db` e imediatamente apos gravar `config.toml`.
   - Windows: pode usar `whoami /user` + `icacls` (paridade imediata) ou chamadas Win32 nativas via crate `windows` (`SetNamedSecurityInfoW` com DACL apenas para o SID do usuario corrente), eliminando spawn de processos externos.
3. **Redacao de segredos em logs e erros:** `tracing` com `Layer` customizado aplicando as mesmas expressoes regulares de `RedactingFilter` e `_sanitize_error_message`.
4. **TLS sem OpenSSL do sistema:** `reqwest` configurado com `rustls-tls` elimina definitivamente conflitos de `libcrypto.3.dylib` / `libssl.3.dylib` no macOS e diferencas de CA root no Windows.
5. **URLs externas:** `openExternalUrl` continua validando estritamente esquemas `http` e `https` antes de delegar ao `tauri-plugin-opener`.

---

## 5. Compatibilidade Retroativa Obrigatoria (Zero Quebra para Usuarios v1.4.x)

Um usuario que atualizar do Tomus v1.4.x (Python) para o Tomus v2.0 (Rust) **nao pode perder configuracoes, cache nem compatibilidade com a biblioteca ja organizada**:

| Artefato Persistido | Caminho | Garantia de Compatibilidade |
| :--- | :--- | :--- |
| Configuracao | `~/.config/tomus/config.toml` e `./tomus.toml` | Mesmas secoes `[general]`, `[llm]`, `[api_keys]`, aliases (`provider`/`default_provider`, chaves unicas ou listas) e precedencia `ENV > Local TOML > Global TOML`. |
| Cache SQLite | `~/.cache/tomus/state.db` | Mesmo schema (`processed_files` e `model_aliases`), mesmo modo WAL e mesma chave composta `(sha256, taxonomy_version, model_name)`. |
| Companions `.md` | `<Destino>/.../*.md` | Mesmo formato de front matter YAML, trilha `auditoria`, referencia ABNT NBR 6023 e leitura tolerante de chaves em portugues/ingles. |
| Manifesto | `<Destino>/manifest.json` e `revisao_manual/relatorio_revisao.md` | Mesmo schema JSON (`ExecutionSummary` + `FileManifestEntry`) e mesmos valores de `ProcessStatus` (`organized`, `manual_review`, `duplicate_skipped`, `obsolete`, `ignored_non_pdf`, `error`). |
| Logs | `~/.tomus/tomus.log` | Mesmo diretorio e politica de redacao de chaves. |
