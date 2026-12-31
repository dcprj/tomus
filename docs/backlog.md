# Backlog do Tomus

> **Última atualização:** 30/12/2026
> **Baseline vigente:** `v1.4.3` (ver `docs/governanca/baseline.md`)
> **Histórico de itens concluídos (v1.0.0 a v1.4.1):** `docs/historico/backlog_v1_concluido.md` e `CHANGELOG.md`
> **RITMO REDUZIDO até 19/01/2027 (decisão de Dario, 30/12/2026):** apenas CI e registros. Somente macOS; o Windows da v2.0 fica para depois da validação no macOS. `docs/relatorio_consultor_pausa_rust.md` é histórico de 19/12 e contém afirmações corrigidas neste backlog.

Este documento mantém exclusivamente itens abertos, sem duplicidades e sem histórico encerrado.

## Prioridade Alta (Próximas Entregas)

### [BUG-PKG-01] Caminho de Instalação pela GUI no macOS Não Funciona (Gatekeeper)
- **Status:** Aberto (achado testado por Dario em 29/11/2026) — documentação concluída nas quatro superfícies (landing, README, manual .md e manual .html); PR contra develop pendente de CI verde e veredito da Vigia; correção de build depende de decisão de assinatura
- **Responsáveis:** Farol (packaging/assinatura) e Prisma (documentação, concluída)
- **Escopo:** `packaging/` (build do `.app`/DMG), `docs/`, `README.md`
- **Sintoma:** a documentação apresenta dois caminhos para a primeira execução no macOS — clique com botão direito no Finder → Abrir, e `xattr -cr /Applications/Tomus.app` no Terminal. Na prática somente o do terminal funciona; o caminho pela GUI não abre o app.
- **Causa provável, não verificada:** o app é distribuído sem assinatura de desenvolvedor; o macOS aplica o atributo `com.apple.quarantine` a todo arquivo baixado, e o atalho do Finder não remove o bloqueio neste build.
- **Caminhos de correção:** (1) assinatura ad-hoc no build (`codesign`), custo zero, pode restaurar o caminho pelo Finder; (2) Apple Developer ID paga (US$ 99/ano), elimina o aviso por completo — decisão de custo do Dario, autorização expressa necessária; (3) manter apenas o caminho do terminal, que é a mitigação documental já em curso.
- **Impacto:** primeira interação do usuário com o produto. Com a documentação corrigida há saída, mas o atrito permanece.
- **Encaminhado:** correção da documentação delegada ao Prisma nas quatro superfícies (landing, README, manual .md e manual .html), mantendo a coerência entre elas.
- **Decisão registrada (30/11/2026, Dario):** manter o caminho pelo Terminal como rota principal da primeira execução no macOS, sem investimento em assinatura paga de desenvolvedor (Apple Developer ID) neste momento. A mitigação é exclusivamente documental, com documentação detalhada e acolhedora nas quatro superfícies (landing, README, manual .md e manual .html). A correção de build (assinatura ad-hoc `codesign` ou Apple Developer ID) fica pendente de decisão futura.

### [FEAT-BATCH-01] Processamento Fracionado de Grandes Acervos (Sub-Lotes de 50 a 100 PDFs com Retomada)
- **Status:** Aberto (recomendado executar após `[REFACT-MOD-01]`)
- **Responsáveis:** Forja (Core/Session) e Prisma (UX/UI)
- **Escopo:** `src/tomus/core/session.py`, `src/tomus/core/pipeline.py`, `src/tomus/storage/organizer.py`, `src/tomus/gui/web/`
- **Objetivo:** Ao detectar mais de 100 PDFs pendentes na origem, oferecer fatiamento opcional em sub-lotes de 50 ou 100 arquivos, com persistência determinística do progresso por par `(source_dir, target_dir)`, consolidação cumulativa em `manifest.json` e `relatorio_revisao.md` sem sobrescrever lotes anteriores, e banner de retomada ao reabrir o app.

## Prioridade Média (Enriquecimento, Arquitetura e UX)

### [REFACT-MOD-01] Modularização Gradual dos 4 Módulos Monolíticos
- **Status:** Aberto (pré-requisito técnico antes de `[FEAT-BATCH-01]` e da v2.0)
- **Responsáveis:** Forja
- **Escopo:** `src/tomus/core/llm.py`, `src/tomus/storage/organizer.py`, `src/tomus/gui/web/app.js`, `src/tomus/gui/widgets/preferences_dialog.py`
- **Objetivo:** Quebrar esses quatro arquivos em submódulos menores e coesos sem alterar o comportamento externo nem quebrar testes.

### [FEAT-ENRICH-01] Suporte Opcional a `openalex_api_key` (OpenAlex)
- **Status:** Aberto
- **Responsáveis:** Forja
- **Escopo:** `src/tomus/core/enrichers.py`, `src/tomus/core/key_validator.py`, `src/tomus/core/config.py`, `src/tomus/gui/widgets/preferences_dialog.py`
- **Objetivo:** Substituir ou complementar o parâmetro `mailto` legado da OpenAlex por autenticação opcional via `openalex_api_key`, mantendo falha graciosa em `try/except` no Stage 3.

### [BUG-UI-03] Badge do Provedor Não se Adapta à Janela Reduzida
- **Status:** Aberto (achado cosmético do smoke da 1.4.3, 28/11/2026)
- **Responsáveis:** Prisma (UX/UI)
- **Escopo:** `src/tomus/gui/web/index.html`, `src/tomus/gui/web/style.css`
- **Objetivo:** o badge de provedor validado na barra principal não reduz proporcionalmente quando a janela é estreitada, ficando cortado ou sobrepondo o campo de modelo. Aplicar responsividade (flex-shrink, min-width, ellipsis ou reorganização em duas linhas).

### [FEAT-UX-06] QR Code Pix Real no Modal de Apoio
- **Status:** Aberto (o QR falso foi removido na 1.4.3)
- **Responsáveis:** Forja (backend) e Prisma (interface)
- **Escopo:** backend de geração de imagem, `src/tomus/gui/web/`
- **Objetivo:** gerar QR Code EMVCo BR Code válido no backend com biblioteca Python pura (ex.: `segno`, sem dependência de runtime externo) e servir a imagem para o modal. Critério de aceitação testável: **um aplicativo bancário lê o QR** e o payload EMVCo corresponde à chave Pix configurada.
- **Aprendizado:** itens que declaram integração externa (QR, API, formato de arquivo) precisam de critério de aceitação que valide a integração, não apenas que o código não quebra.
- **Decisão do Dario (30/11):** o valor da contribuição é definido pelo pagador no app do banco; o QR Code Pix NÃO leva campo de valor no payload EMVCo BR Code. Não há valor hardcoded nem campo de valor na GUI. O parâmetro `valor_centavos` de `gerarQrCodePix` é mantido apenas por compatibilidade (default `None` = sem valor). Isso supera a ressalva (d) do PR #54 (chave Pix e valor hardcoded).

### [FEAT-UX-07] Badge da Versão na Barra de Status (Rodapé)
- **Status:** Aberto (pedido do Chefe em 29/11/2026, registrado como backlog — não executar agora)
- **Responsáveis:** Prisma (interface)
- **Escopo:** `src/tomus/gui/web/index.html`, `src/tomus/gui/web/app.js`, `src/tomus/gui/web/style.css`
- **O que foi pedido:** substituir o indicador à direita da barra de status (`Revisão Manual: 0,0% (dentro do teto ≤ 20%)`) pelo badge da versão, no formato já usado no modal Sobre (`v1.4.3 Beta`).
- **Diagnóstico em código (fazer antes de implementar):** o elemento **não é placeholder estático**. O `app.js` o atualiza ao vivo — linhas 364-365 (escreve a proporção real de revisão manual após o lote e troca a classe para `badge-red` quando passa do teto de 20%) e linhas 1623-1624 (reset para `Revisão Manual: 0,0%` em cinza, `badge-gray`). Remover o elemento sem tratamento elimina a única indicação ao vivo da taxa de revisão manual na interface.
- **Decisão a tomar:** (a) substituir e perder o indicador ao vivo; (b) manter o indicador funcional e exibir o badge da versão em estado de repouso ou em outro ponto do rodapé; (c) mover a taxa de revisão para dentro do modal de conclusão (que já exibe texto equivalente em `modalQualityText`, linha 461) e liberar o espaço do rodapé para o badge. Recomendação registrada: (c) ou (b) — a informação muda de lugar, não desaparece.
- **Observação:** o texto do modal de conclusão (`Taxa de Revisão Manual: 0,0% (dentro do teto ≤ 20%)`, `modalQualityText`, linha 461) **não** foi pedido para mudar; manter, a menos que a opção escolhida diga o contrário.

### [FEAT-WEB-07] Landing Page com Animações (Skill de Clonagem com Quality Gate Visual)
- **Status:** Aberto (melhoria futura — registrada em 28/11/2026)
- **Responsáveis:** Prisma (UX/UI)
- **Escopo:** `docs/index.html`, `docs/site_assets/`
- **Contexto:** skill gratuita (ex.: Reanimate, mencionada por Gustavo Campelo) permite transformar site genérico em site com animações e design customizado a partir de um prompt. Funciona em 4 etapas: captura da animação de referência (vídeo, não HTML estático) → análise de timestamps → implementação (CSS puro, GSAP, Three.js, Rive, Framer Motion) → auditoria visual pixel a pixel, iterando até a diferença ficar abaixo de 2%.
- **Diferencial:** quality gate visual determinístico — a maioria das ferramentas de IA para na entrega do snippet; essa fecha o loop com métrica.
- **Ressalvas registradas:** (1) sites com animação complexa têm custo de manutenção maior e quebram mais; (2) a skill replica estrutura e lógica, não assets — qualquer referência clonada exige assets próprios por direitos autorais; (3) priorizar depois que `[FEAT-WEB-06]` (domínio) estiver resolvido e a versão final estiver lançada.
- **Recomendação:** não executar durante o beta. Simplicidade rende mais nesta fase.

## Qualidade e Automação de Smoke

### [FEAT-QA-03] Smoke do Pipeline Não Valida `used_ocr` (Confiança Falsa)
- **Status:** Aberto (achado no smoke Windows da 1.4.3, 28/11/2026)
- **Responsáveis:** Forja (script)
- **Escopo:** `scripts/vm_smoke_pipeline.py`, `tests/`
- **Contexto:** no smoke Windows o OCR estava quebrado no venv e o resultado foi `used_ocr=False` em todas as entradas — e o smoke **passou**, porque os critérios conferem contagens e confiança, não o uso de OCR. A classificação seguiu pelo provedor mock com confiança 0,9 uniforme.
- **Por que é grave:** um smoke que passa com o caminho principal quebrado é pior que nenhum smoke — gera confiança falsa. O conjunto de referência existe justamente para exercitar o OCR nos arquivos escaneados; sem a verificação, os 10 PDFs de referência poderiam ser trocados por 10 digitais sem ninguém notar.
- **Correção:** incluir `used_ocr` como campo conferido e falhar se qualquer escaneado do conjunto de referência vier `False`. Exigir que o conjunto mantenha ao menos 2 arquivos sem camada de texto.
- **Como a falha foi detectada:** por acerto de ambiente feito pelo Agente Windows ao corrigir os runtimes, não pelo smoke. Registrado como aprendizado: a validação não pode depender de o operador perceber o sintoma.

### [PROD-BETA-01] Identificar o Tomus como Versão Beta nas Superfícies Oficiais
- **Status:** Aberto (aguardando definição de momento por Dario)
- **Responsáveis:** Prisma (UX/UI) e Farol (Release)
- **Escopo:** `src/tomus/gui/`, `src/tomus/gui/web/`, `docs/`, landing page e textos de release
- **Objetivo:** Exibir identificação visual e textual de versão beta nas superfícies voltadas ao usuário sem alterar a tag `v1.4.1` existente.

### [PROD-GUI-01] Tomus Exclusivamente pela GUI (Remoção da CLI de Produto)
- **Status:** Aberto (aguardando definição de momento por Dario)
- **Responsáveis:** Prisma (UX/UI) e Forja (Pipeline/CLI)
- **Escopo:** `src/tomus/cli/`, `pyproject.toml`, `README.md`, `docs/`, `packaging/`
- **Objetivo:** Remover entry points, subcomandos, flags e documentação de uso via terminal do produto final, preservando apenas scripts internos de desenvolvimento, empacotamento e CI.

## Migração v2.0 (Rust + Tauri v2) — Branch `v2-rust`

> Escopo detalhado em `docs/migracao_rust/` (análise) e ADRs aprovadas em 13/12/2026 (ADR-01 a ADR-05).
> Estado por fase registrado em `comunicacao_consultor_chefe/`.

### [MIG-F0] Fase 0 — Fundação, Toolchain e Spikes PDF/OCR
- **Status:** Concluída e aprovada pelo Consultor em 13/12/2026 (commit `9188063`)
- **Entregue:** workspace Cargo com `tomus-pdf` (`pdfium-render`/`pdfium-bundled`), `tomus-ocr` (`oar-ocr 0.11.2`, PP-OCRv6, zero OpenCV) — `--self-test-ocr` com `used_ocr = true` (conf 1.00), 22-23% mais rápido/página e 45-56% menos RAM que o RapidOCR Python; peso combinado ~52 MB vs 289 MB; `cargo deny check licenses` verde (zero GPL/AGPL).

### [MIG-F1] Fase 1 — `tomus-core` + Golden Fixtures + Retrocompatibilidade
- **Status:** CONCLUÍDA — GATE APROVADO dual-OS em 14/12/2026 (commits até `c088687`)
- **Concluído:** todos os módulos de `tomus-core` com paridade comprovada por ~120 Golden Fixtures gerados do Python real; `cache.rs` (rusqlite WAL, fail-closed 0600, mock guard), `file_security.rs` (0600 + icacls), `logging.rs` (redação), `session.rs`; **retrocompatibilidade comprovada com `state.db` (85 entradas) e `config.toml` reais da v1.4.3**; macOS 128/128 e Windows 125/125 (MSVC; 3 testes de chmod são Unix-only); clippy `-D warnings` e deny verdes nos dois SO
- **Achados dual-OS corrigidos:** `getrusage` cfg-gateado (E0425 no MSVC); grant `icacls` exigia prefixo `*` (`*SID:F`, paridade Python) — 5 testes do cache falhavam até a correção
- **Responsáveis:** Chefe (trilha de paridade), Forja (M1/M2), Agente Windows (validação), Vigia (revisão pendente nos gatilhos de segurança do cache/file_security)

### [MIG-WIN-BLOCKER] Linker C/C++ na máquina Windows (Inspiron15)
- **Status:** RESOLVIDO (14/12/2026) — VS Build Tools 2022 instalado por Dario; validação Windows verde (125/125)

### [MIG-F3] Fase 3 — `tomus-llm`
- **Status:** CONCLUÍDA — GATE APROVADO dual-OS em 15/12/2026 (commits `0284d32`, `9e368af`, `f9a25ef`)
- **Concluído:** failure/cooldown/dispatcher (Clock/Sleeper injetados)/gemini/openai_compat/claude/key_validator/enrichers; suíte WireMock offline (401/403, 404 por par, 429 RPD/RPM, cooldown, sonda única, proteção de geração); macOS 165/165 e Windows 162/162; clippy/deny verdes
- **Achado de paridade corrigido:** réplica do `rapidfuzz token_sort_ratio` era difflib (divergência +6..9 pts, inverteria o corte de 88) → algoritmo Indel fiel + 47 fixtures de fronteira com tolerância 1e-9

### [MIG-F4] Fase 4 — `tomus-pipeline`
- **Status:** CONCLUÍDA — gate aprovado pelo Consultor com ressalva em 19/12/2026 (`0017`)
- **Escopo:** `run_pipeline` (tokio + CancellationToken + PipelineEvent), bloqueio de merge (BUG-ENRICH-01), `ManualTriageService` (aprovação + undo), binário headless `--self-test-ocr`, comparativo no conjunto canônico de 10 PDFs (classificação, nomes, `.md`, `manifest.json`, `used_ocr`)
- **Responsáveis:** Forja

### [MIG-F2] Fase 2 — `tomus-storage`
- **Status:** CONCLUÍDA — GATE APROVADO dual-OS em 14/12/2026 (commits d0ee609, 74aa3e6, 3797aef, ba66f09)
- **Concluído:** namer/companion/index/organizer/audit com paridade por 90 Golden Fixtures; macOS 131/131 e Windows 125/125 (6 testes chmod Unix-only); clippy/deny verdes
- **Pendência de governança:** revisão da Vigia nos itens AppSec de organizer.rs/file_security.rs/cache.rs antes do merge em develop (5 gatilhos) — **CUMPRIDA em 17/12/2026**: Vigia deu GO COM RESSALVAS sobre PRs #71/#72; os dois achados médios (`cache.rs` `is_real_cache` e `organizer.rs` `_is_within`) foram corrigidos e verificados por execução de teste no commit `027fd33`. Ressalvas não bloqueantes registradas.
- **Ressalva obrigatória do Consultor (0017, 19/12/2026):** `crates/tomus-storage/src/audit.rs` ainda está como **stub** (`{"erro": "stub"}`). Implementar a lógica real de `auditar_biblioteca`, `_auditar_um_pdf` e os fluxos de `recolocarNaFila` / `confirmarIntegridade` (`FEAT-AUDIT-01`) com testes **antes de fechar a Fase 5**, para que a tela de Auditoria da UI funcione sem regressão.
- **Escopo:** Golden Fixtures de `namer.py`/`companion.py`/`organizer.py`; portar `namer.rs` (sanitização cross-OS, truncamento UTF-8, `WIN_SAFE_FULL_PATH_CHARS`), `companion.rs` (front matter YAML, ABNT NBR 6023), `index.rs` (L1/L2/L3 + guardas G1–G4), `organizer.rs`, `audit.rs`
- **Responsáveis:** Forja

### [MIG-PDFIUM-VER] Alinhar versão do PDFium em release
- **Status:** Concluído na configuração (17/12/2026) — binário 8179 já embutido no bundle Tauri via `build.rs` + `tauri.conf.json` (`externalBin`/`resources`); não é necessário `PDFIUM_LIB_PATH` em produção.
- **Contexto:** `pdfium-render 0.9.7` (feature `pdfium_latest`) espera PDFium 8179; `pdfium-bundled 0.2` baixa 8066. Workaround validado no spike: `PDFIUM_LIB_PATH` + `PDFIUM_ALLOW_UNVERIFIED_LIB=1`.
- **PR #72 (`feat/fase-5-pdfium-8179-bundle`):** **fechado por redundância** — não acrescentava código além do `.gitleaks.toml` (já coberto pelo PR #71).
- **Lacuna restante (evidência empírica, 18/12/2026):** o binário headless `self_test_ocr`, rodado com `HOME` limpo (máquina sem cache), falha em `Failed to bind PDFium from '.../pdfium-8066/libpdfium.dylib': symbol not found`. O workspace usa `pdfium-bundled 0.2.0+pdfium-8066` (única versão publicada), incompatível com o `pdfium-render 0.9.x` (espera 8179). **No app está resolvido** (8179 embutido no bundle); fora do app (headless, comparativo canônico) segue dependente do cache/local ou do workaround `PDFIUM_LIB_PATH`.
- **Ação restante:** fixar PDFium 8179 para o workspace (fork/patch do `pdfium-bundled`, feature não publicada, ou passo de setup documentado) — hoje só o bundle do app dispensa o bypass.
- **Ressalva registrada (Vigia, média):** `apps/tomus-desktop/src-tauri/build.rs` copia `libpdfium.dylib` do cache do usuário sem verificação de integridade. Implementar hash de referência publicado antes de dispensar a validação.

### [MIG-CI-RUST] CI não cobria a linha Rust

- **Status:** Concluído em 30/12/2026 (PR #76, merge `cde0e8f`; Farol, revisão da Vigia)
- **Causa:** o PR #74 entrou em `develop` em 19/12 por push direto, com o `CI Gate` reprovado. Os jobs Rust falhavam por configuração: `actions/setup-rust` não existe e o SHA fixado de `actions/cache` não foi encontrado (run 50361505817).
- **Cobertura atual:** testes e clippy da raiz e de `apps/tomus-desktop` em macOS; licenças dos dois workspaces em Linux; `Cargo.lock` versionados. O `CI Gate` reprova se a detecção de mudanças falhar.
- **Evidência:** run 52825667554 verde, com 190 testes Rust aprovados e nenhum ignorado. Controle negativo no PR #78 (fechado sem merge): o gate reprovou por causa do teste quebrado de propósito.
- **Fora da cobertura:** autoteste de OCR em PDF com PDFium. O job Rust em Windows volta quando a v2.0 de Windows começar.
- **Ação:** embutir binário 8179 no bundle Tauri (ou fixar versão compatível do `pdfium-bundled`) para dispensar o bypass em produção.

### [MIG-LICENCA] Declarar MIT nos crates e no aplicativo v2.0
- **Status:** Declaração concluída em 30/12/2026 (PR #81, merge `5bbb3ab`). Aberta só a verificação da etapa 5A.
- **Responsável:** Farol
- **Ação:** `license = "MIT"` nos `Cargo.toml` dos crates e de `apps/tomus-desktop/src-tauri`.
- **Etapa 5A:** verificar se o instalador traz os avisos de licença dos componentes de terceiros (PDFium, ONNX Runtime, modelos PP-OCRv6 e crates).

### [DOC-VERSAO] Documentação pública apontava a v1.4.2
- **Status:** Concluído em 31/12/2026 (PR #83 na `main`, merge `293e572`; Prisma, GO da Vigia; autorizado por Dario). Site conferido no ar.
- **Sincronização:** `main` levada para `stage` (PR #85) e `develop` (PR #84), com os commits do `CNAME`.
- **Pendente, baixa prioridade:** o `CHANGELOG.md` ainda marca a v1.4.3 como "pendente de publicação", embora publicada em 28/11/2026; a ilustração do site e as capturas do README são da v1.4.2; a `DOCUMENTACAO_TECNICA.md` declara a especificação 1.4.2.

### [CI-FILTRO-RENAME] Mover código para `docs/` pula os testes
- **Status:** Concluído em 30/12/2026 (PR #81, merge `5bbb3ab`)
- **Responsável:** Farol
- **Problema:** no `detect` do `ci.yml`, `git diff --name-only` mostra só o destino de um arquivo renomeado. Mover código para `docs/` resulta em `code_changed=false` e gate verde sem testes. Reproduzido em 30/12/2026.
- **Ação:** usar `git diff --no-renames --name-only`.

### [MIG-OCR-OFFLINE] Modelos PP-OCRv6 embutidos no bundle (offline-first)
- **Status:** CONCLUÍDO e mergeado em `develop` (18/12/2026) — PR #71 (modelos no bundle) e PR #73 (app consome os modelos).
- **Entregue:** `build.rs` corrigido para buscar os modelos em `~/.oar/` (`pp-ocrv6_small_det.onnx`, `pp-ocrv6_small_rec.onnx`, `ppocrv6_dict.txt`); `resources/ppocr/` adicionado ao `tauri.conf.json`.
- **Consumo offline (PR #73):** `OnnxOcrEngine::with_models_dir()` resolve nesta ordem — (a) `resource_dir/resources/ppocr` injetado pelo Tauri, (b) `~/.oar/`, (c) fallback preset + `auto-download`; `commands.rs` habilita OCR **apenas** quando os 3 arquivos existem no bundle (`models_complete`). Verificado pelo Chefe: `resolve_model_path` retorna caminho em disco as-is quando o arquivo existe. Testes: 17 passed em `tomus-ocr` (7 novos), executados pelo Chefe.
- **Correções AppSec incluídas** (achados médios da Vigia, confirmados pelo Chefe com reprodução):
  - `crates/tomus-core/src/cache.rs`: `is_real_cache` agora derivado de `db_path.is_none()` — a guarda de mock volta a valer em produção (antes era fixo em `false`).
  - `crates/tomus-storage/src/organizer.rs`: `_is_within` normaliza componentes `..`/`.` lexicalmente antes do `starts_with`, fechando path traversal provado (`/app/data/area/../../etc/passwd` era aceito como dentro do alvo).
- **Ressalvas registradas (não bloqueantes):** modelos `.onnx` carregados sem verificação de integridade (hash) — mitigação real é assinatura do bundle, decisão do Dario; `auto-download` mantido apenas como fallback; CSP com `unsafe-inline` no `tauri.conf.json`; `externalBin` expondo `libpdfium.dylib`; allowlist do gitleaks cobre diretórios de teste por padrão.
- **Ação:** embutir os 29,7 MB de modelos (`~/.oar/`) nos recursos do app Tauri para funcionar 100% offline sem download no primeiro uso.

### [MIG-F5] Fase 5 — Casca Tauri v2 e Gate de Release
- **Status:** REABERTA em 30/12/2026 (decisão de Dario). O gate vale antes de `develop -> stage`; a parte de Windows fica adiada até a validação no macOS.
- **Estado conferido no código em 30/12/2026** (leitura, sem executar o app):
  - `commands.rs`: a organização usa um classificador fixo de demonstração, não os provedores reais; triagem, promoção, recolocar na fila e confirmar integridade devolvem sucesso sem agir; a escolha de pastas não abre diálogo; a configuração do usuário não é carregada.
  - Auditoria: há dois stubs, `audit.rs` e `organizer.rs::auditar_biblioteca`. A tela usa o segundo, que sempre informa zero problemas.
  - Ponte da interface: usa `window.__TAURI__.invoke`/`listen`, mas `withGlobalTauri` não está ligado e, no Tauri v2, essas funções ficam em `core` e `event`. O evento emitido (`pipeline_finished`) também difere do escutado (`pipeline-finished`).
  - `src-tauri/Cargo.toml`: dependências por caminho absoluto, o que impede compilar fora da máquina de desenvolvimento.
  - A paridade 10/10 do comparativo canônico usou provedor simulado nos dois lados: vale para nomes, pastas, `.md`, manifesto e OCR, não para a classificação por LLM.
- **Etapas acordadas com o Consultor (30/12/2026):**
  - **5A (macOS), bloqueia `develop -> stage`:** critérios de macOS abaixo, mais: comandos ligados ao pipeline e aos serviços reais, sem respostas simuladas; auditoria única e real; ponte Tauri v2 corrigida; preferências gravadas em `config.toml`; CI Rust verde. **Teste eliminatório com LLM real:** PDFs digitais e 1 escaneado com OCR, enriquecimento OpenAlex/Google Books e teste de chave nas Preferências.
  - **5B (Windows), depois da validação no macOS:** critérios de Windows abaixo. Obrigatória antes de qualquer release v2.0 para Windows.
  - A aprovação da Fase 4 foi mantida. O código da 5A começa depois de 19/01/2027.
- **Critérios obrigatórios do Gate da Fase 5 (antes de `develop -> stage`):**
  1. **Casca Tauri v2 e Contrato Web:** copiar `src/tomus/gui/web/` para `apps/tomus-desktop/ui/` e implementar `backend_adapter.js` cobrindo os 24 pontos de `window.backend` (`invoke`/`listen`). Validar visual e funcionalmente em **WKWebView (macOS)** e **WebView2 (Windows)**.
  2. **Preferências e Cache em HTML:** portar as 3 abas de `preferences_dialog.py` (Credenciais + Pool de Chaves + Teste Live assíncrono, Provedores & Fallback reordenável, Pipeline & Cache) + diálogo/modal de gestão de Cache.
  3. **Integração de SO e AppSec:** portar `os_integration.rs` (Finder `open -R`, Win32 `SHOpenFolderAndSelectItems`) e `_is_safe_path` (bloqueio de dotfiles, pastas sensíveis, symlinks, UNC e validação `http`/`https` em `openExternalUrl`) com testes equivalentes a `test_auditoria_bridge_seguranca.py`. Configurar `Capabilities` mínimas no Tauri v2. Concluir revisão do **Vigia** (`organizer.rs`, `file_security.rs`, `cache.rs`, `commands.rs`, `tauri.conf.json`, CI/release).
  4. **Empacotamento Offline-First e Produção:** embutir modelos PP-OCRv6 (~29,7 MB) e `libpdfium`/`pdfium.dll` em `bundle.resources` para operação **100% offline no 1º uso** (zero download em runtime). Alinhar versão de `pdfium-render` e binário PDFium empacotado **sem depender de `PDFIUM_ALLOW_UNVERIFIED_LIB=1` em release**. Gerar `.dmg` (macOS), instalador NSIS per-user sem admin (Windows) e `SHA256SUMS.txt`.
  5. **Smoke Test Final Dual-OS:** instalação limpa, 1ª execução offline, `--self-test-ocr` (`used_ocr=true`), organização real (incluindo validação com LLM real além do mock), triagem manual (aprovação + undo), auditoria real da biblioteca, Preferências (teste live de chave) e desinstalação. Reportar métricas reais finais: tamanho descompactado e dos instaladores, tempo de cold start e consumo de RAM em repouso.
  6. **Cercas verdes:** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo deny check licenses` e validação de nomes de arquivo ASCII.
- **Responsáveis:** Chefe (coordenação), Forja (implementação), Farol (empacotamento/CI/CD), Prisma (UI), Sentinela (AppSec), Vigia (revisão), Agente Windows (smoke Windows).
- **Retorno esperado:** reportar fechamento da Fase 5 em `0018_YYYY-MM-DD_CHEFE_resultado_fase5.md` (atualizando `status-atual.md` no Obsidian) para revisão final antes de qualquer PR/merge da `v2-rust` em `develop`.

## Visão de Longo Prazo (v2.0.0+)

- **`[LIB-01]` Modo Gerenciar Biblioteca Existente:** varredura e indexação de `.md` já organizados (Forja).
- **`[LIB-02]` Ciclo de Leitura no Front Matter:** campo `status_leitura: a_ler | lendo | lido` (Prisma e Forja).
- **`[LIB-03]` Fichamento Acadêmico e Exportador:** templates e exportação de referências (Forja e Prisma).
