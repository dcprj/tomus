# Backlog do Tomus

> **Última atualização:** 30/11/2026
> **Baseline vigente:** `v1.4.1` (ver `docs/governanca/baseline.md`)
> **Histórico de itens concluídos (v1.0.0 a v1.4.1):** `docs/historico/backlog_v1_concluido.md` e `CHANGELOG.md`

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
- **Responsáveis:** Atlas (Foundation) e Forja (Pipeline)
- **Escopo:** `src/tomus/core/llm.py`, `src/tomus/storage/organizer.py`, `src/tomus/gui/web/app.js`, `src/tomus/gui/widgets/preferences_dialog.py`
- **Objetivo:** Quebrar esses quatro arquivos em submódulos menores e coesos sem alterar o comportamento externo nem quebrar testes.

### [FEAT-ENRICH-01] Suporte Opcional a `openalex_api_key` (OpenAlex)
- **Status:** Aberto
- **Responsáveis:** Lince (Extractors) e Atlas (Foundation)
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

### [FEAT-ORG-01] Hierarquia CAPES Completa na Árvore de Destino
- **Status:** Aberto (achado do smoke da 1.4.3 — lacuna de design, não regressão)
- **Responsáveis:** Forja (storage)
- **Escopo:** `src/tomus/storage/organizer.py`
- **Contexto:** o caminho de destino usa `area_basica/subarea/tipo` desde a baseline v1.4.1. A taxonomia resolve corretamente `Psicologia → Ciências Humanas`, `Turismo → Ciências Sociais Aplicadas` etc., mas `grande_area` nunca é usada no path. Consequência: hierarquia truncada em 2 níveis; áreas básicas de grandes áreas diferentes ficam irmãs no topo.
- **Impacto de mudar:** afeta bibliotecas já organizadas (do Dario e de usuários). Exige migração ou reclassificação.
- **Recomendação:** decidir fora do calor de release. Se um dia o Tomus for usado por bibliotecas grandes, o terceiro nível passa a importar mais.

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

## Visão de Longo Prazo (v2.0.0+)

- **`[LIB-01]` Modo Gerenciar Biblioteca Existente:** varredura e indexação de `.md` já organizados (Atlas e Lince).
- **`[LIB-02]` Ciclo de Leitura no Front Matter:** campo `status_leitura: a_ler | lendo | lido` (Prisma e Forja).
- **`[LIB-03]` Fichamento Acadêmico e Exportador:** templates e exportação de referências (Atlas e Prisma).
