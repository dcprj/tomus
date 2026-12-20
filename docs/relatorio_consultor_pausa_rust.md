# Relatório para o Consultor — Pausa do Desenvolvimento Tomus (Migração Rust v2.0)

> **Data:** 19/12/2026  
> **Remetente:** Chefe (Maestro/Orquestrador, Tomus)  
> **Destinatário:** Consultor externo estratégico  
> **Motivo:** Pausa no desenvolvimento do Tomus até Dario completar outro projeto.  
> **Estado do repositório:** `develop` no commit `299b48a` (head igual ao remoto `origin/develop`).

---

## 1. Contexto — O que é o Tomus

Organizador de biblioteca acadêmica usado em produção por Dario: classifica PDFs pela taxonomia CAPES/CNPq, organiza em pastas com nomes canônicos e companheiros `.md` com referência ABNT NBR 6023, mantendo cache SQLite para não reprocessar. Produto **100% GUI** (`PROD-GUI-01`). Portal oficial `tomus.app.br`.

---

## 2. Estado das Duas Linhas de Produto

### Linha Python v1.4.3 (congelada)
- PySide6/QtWebEngine, bundle ~864 MB descompactado.
- Apenas bugfixes críticos (ADR-03). Congelada para features novas.
- Última versão publicada: 1.4.3 (assinatura ad-hoc, smoke 5/5 aprovado).

### Linha Rust v2.0 + Tauri v2 (em `develop`, em migração)
- Alvo: runtime nativo ~52 MB vs 289 MB da linha Python.
- Zero GPL/AGPL (`cargo deny check licenses` verde).
- OCR offline-first, sem OpenCV (PP-OCRv6 via `oar-ocr` + ONNX Runtime CPU-only).
- PDFium substitui PyMuPDF (licença AGPLv3 → Apache-2.0).
- Paridade comprovada por Golden Fixtures gerados do Python real (nunca fixtures hardcoded).
- Retrocompatibilidade total com v1.4.3: `config.toml`, `state.db` (WAL), companheiros `.md`, `manifest.json`.
- Windows em MSVC (ABI) para binários pré-compilados.

---

## 3. O que Foi Feito — Migração Rust (Fases 0 a 5)

Todas as fases abaixo têm gate aprovado pelo Consultor, salvo onde indicado.

### Fase 0 — Fundação, Toolchain e Spikes PDF/OCR
**Status:** CONCLUÍDA e aprovada pelo Consultor em 13/12/2026 (commit `9188063`).
- `tomus-pdf`: `pdfium-render`/`pdfium-bundled`.
- `tomus-ocr`: `oar-ocr 0.11.2` + PP-OCRv6, zero OpenCV.
- `--self-test-ocr` com `used_ocr = true` (conf 1.00), 22-23% mais rápido/página e 45-56% menos RAM que RapidOCR Python.
- Peso combinado ~52 MB vs 289 MB.
- `cargo deny check licenses` verde (zero GPL/AGPL).

### Fase 1 — `tomus-core` + Golden Fixtures + Retrocompatibilidade
**Status:** CONCLUÍDA — gate aprovado dual-OS em 14/12/2026 (commits até `c088687`).
- cache.rs (rusqlite WAL, fail-closed 0600, mock guard), file_security.rs (0600 + icacls), logging.rs (redação), session.rs.
- Retrocompatibilidade comprovada com `state.db` (85 entradas) e `config.toml` reais da v1.4.3.
- macOS 128/128 e Windows 125/125; clippy `-D warnings` e deny verdes.

### Fase 2 — `tomus-storage`
**Status:** CONCLUÍDA — gate aprovado dual-OS em 14/12/2026.
- namer/companion/index/organizer/audit com paridade por 90 Golden Fixtures.
- macOS 131/131 e Windows 125/125; clippy/deny verdes.
- Revisão AppSec da Vigia: CUMPRIDA em 17/12/2026 (GO COM RESSALVAS).

### Fase 3 — `tomus-llm`
**Status:** CONCLUÍDA — gate aprovado dual-OS em 15/12/2026.
- failure/cooldown/dispatcher, gemini/openai_compat/claude/key_validator/enrichers.
- Suíte WireMock offline; macOS 165/165 e Windows 162/162; clippy/deny verdes.

### Fase 4 — `tomus-pipeline`
**Status:** Liberada em 15/12/2026.
- `run_pipeline` (tokio + CancellationToken + PipelineEvent), `ManualTriageService` (aprovação + undo), binário headless `--self-test-ocr`, comparativo canônico 10 PDFs com paridade total Python×Rust.

### Fase 5 — `tomus-desktop` (casca Tauri v2)
**Status:** Em desenvolvimento, PRs #71 e #73 mergeados em `develop`; PR #74 (CI Rust) aberto, pendente de CI verde.

- **[MIG-PDFIUM-VER]** libpdfium-8179.dylib embutido no bundle Tauri via `build.rs` + `tauri.conf.json`; não é necessário `PDFIUM_LIB_PATH` em produção.
- **[MIG-OCR-OFFLINE]** Modelos PP-OCRv6 (29,7 MB) embutidos no bundle. App consome modelos do bundle em runtime (ordem: bundle → `~/.oar/` → fallback auto-download). Verificado pelo Chefe com 17 testes passando em `tomus-ocr`.
- **Casca Tauri v2** gerando `.app` e `.dmg` macOS; boot offscreen aprovado (exit 124 = app subiu).
- **Casca Tauri v2** buildado e funcionando em macOS (testado localmente).

---

## 4. Pendentes e Bloqueios no Momento da Pausa

### Pendente imediato — CI Rust (PR #74, aberto)
Branch `feat/ci-rust-gate`, commit `e1936e1`, PR #74 aberto contra `develop`. Adiciona jobs `cargo test --workspace`, `cargo clippy --workspace -- -D warnings`, `cargo deny check licenses` em macOS e Windows. Run do CI falhou no "Set up job" dos runners (infraestrutura, não código). Precisa ser reexecutado e aprovado antes do merge.

### Pendente — Smoke Windows (Agente Windows / Inspiron15)
Não executado no momento da pausa. O Agente Windows só atua sob ordem explícita do Chefe via Maestri Wire. É necessário para a promoção `develop → stage`.

### Pendente — PDFium no workspace (headless)
O binário headless `--self-test-ocr` falha com `HOME` limpo porque o workspace usa `pdfium-bundled 0.2.0+pdfium-8066` (incompatível com `pdfium-render 0.9.x` que espera 8179). No **app está resolvido** (8179 embutido no bundle); fora do app segue dependente do cache/local ou workaround `PDFIUM_LIB_PATH`.

### Pendente — Promoção `develop → stage`
Requer CI verde + smoke real em ambos os SOs + veredito da Vigia. Bloqueado pela ausência do smoke Windows.

---

## 5. Regras e Combinados de Trabalho (para não explicar do zero)

### Papéis (AGENTS.md v4.0)
- **Dario:** dono do produto; decide escopo, custos, autoriza `main`/tags/release.
- **Chefe (Maestro):** orquestra, não escreve código; aprova merges até `develop`/`stage` (CI verde + Vigia nos 5 gatilhos).
- **Forja:** backend/pipeline Rust. **Prisma:** UX/GUI + landing + docs. **Sentinela:** AppSec. **Farol:** empacotamento/CI/CD/fluxo git. **Vigia:** revisão somente leitura nos 5 gatilhos. **Córtex:** arquiteto (dispensado em 13/12). **Agente Windows:** só sob ordem do Chefe via Maestri Wire, na Inspiron15.

### Fluxo Git
`feature/* → develop → stage → main`. Nunca commitar diretamente em `main`/`stage`. Merge em `develop` exige CI verde + veredito da Vigia nos 5 gatilhos (segurança/credencial, CI/release, dependência nova, contradição com baseline/backlog, documentação pública). Merge em `main` exige autorização explícita do Dario, caso a caso.

### Diretrizes inegociáveis (não mudar sem consultar Dario)
1. Zero GPL/AGPL na árvore de dependências.
2. OCR offline-first, sem OpenCV.
3. Paridade comprovada por Golden Fixtures gerados do Python real.
4. Retrocompatibilidade total com v1.4.3 (`config.toml`, `state.db`, `.md`, `manifest.json`).
5. Windows em MSVC (não MinGW em produção).
6. Segredos nunca no Git nem no cofre Obsidian.
7. v1.4.x congelada para features novas.

### 5 Gatilhos da Vigia (revisão obrigatória antes de merge)
1. Segurança e credencial.
2. CI e release.
3. Dependência nova.
4. Contradição com decisão registrada em `baseline.md` ou `backlog.md`.
5. Documentação pública (landing, manuais, white papers).

### Canal de Comunicação
Maestri Wire (`maestri ask "<Agente>"`). Agente Windows só via `maestri ask "Agente Windows @ Inspiron15 > Tomus Win"`.

---

## 6. O que Precisa Ser Feito para Retomar (em ordem)

1. **CI Rust (PR #74):** reexecutar CI no PR #74 (falha foi de infra "Set up job", não código). Se verde, aprovar merge em `develop` (alçada do Chefe).
2. **Smoke Windows:** acionar Agente Windows via Maestri Wire para smoke completo (instalação limpa, primeira execução, `--self-test-ocr`, organização real, triagem manual, auditoria, desinstalação).
3. **Promoção `develop → stage`:** com CI verde + smoke aprovado nos dois SOs + Vigia aprovada.
4. **PDFium no workspace:** decidir se fixa 8179 via fork/patch ou passo de setup documentado (só afeta headless, não o app).
5. **Promoção `stage → main` e publicação:** exigem autorização explícita do Dario.

---

## 7. Documentos de Referência (repositório)

| Documento | Conteúdo |
|-----------|----------|
| `docs/governanca/baseline.md` | Baseline vigente e decisões ativas |
| `docs/governanca/fluxo_trabalho.md` | Fluxo Git, responsabilidades por arquivo, canal Maestri Wire |
| `docs/backlog.md` | Itens abertos (este documento deve ser atualizado na retomada) |
| `docs/migracao_rust/` | Análise da migração (01–05 + README) |
| `comunicacao_consultor_chefe/` | Canal assíncrono com o Consultor (último: `0010_CHEFE_obsidian_configurado.md`) |
| `docs/historico/` | Histórico completo v1.0.0 a v1.4.1 |

---

## 8. Memória Persistente (Obsidian — `~/memoria/Projetos/tomus/`)

| Nota | Conteúdo |
|------|----------|
| `tomus.md` | Nota principal do projeto (arquitetura, stack, status, histórico) |
| `status-atual.md` | Estado vivo e pendências |
| `decisoes/` | ADRs e decisões técnicas (8 arquivos, veja abaixo) |

### ADRs em `decisoes/`
- `2026-12-13-adrs-migracao-v2-rust.md` — ADR-01 a ADR-05 + decisões derivadas
- `2026-12-13-fase-0-gate-aprovado.md` — gate Fase 0
- `2026-12-15-fase-4-m3-manual-triage-headless-comparativo.md` — Fase 4 M3
- `2026-12-15-run-pipeline-async.md` — run_pipeline assíncrono
- `2026-12-17-gate-appsec-prs-71-72.md` — gate AppSec PRs #71/#72
- `2026-12-17-gitleaks-allowlist-falsos-positivos.md` — armadilha gitleaks
- `2026-12-18-armadilhas-worktree-compartilhado-e-checkout-defasado.md` — armadilhas de orquestração
- `2026-12-18-offline-first-modelos-do-bundle.md` — lacuna offline-first e correção

---

## 9. Próximos Passos Planejados (resumo para gerente com contexto novo)

| Prioridade | Tarefa | Responsável | Bloqueante |
|------------|--------|-------------|------------|
| 1 | PR #74 CI Rust: reexecutar CI, aprovar se verde | Chefe/Farol | Falha de infra no runner Windows |
| 2 | Smoke Windows completo | Agente Windows | Só sob ordem do Chefe via Maestri Wire |
| 3 | Promover `develop → stage` | Chefe | Requer 1 + 2 + Vigia |
| 4 | PDFium 8179 no workspace (headless) | Forja | Decisão técnica (fork/patch/documentação) |
| 5 | Promover `stage → main` + publicar | Dario (autorização explícita) | Requer 3 |

---

Este relatório serve de retrato atual para o Consultor criar o documento de retomada. Qualquer dúvida, os fontes da verdade estão no repositório `/Users/dario/projetos/tomus` e na memória `~/memoria/Projetos/tomus/`.
