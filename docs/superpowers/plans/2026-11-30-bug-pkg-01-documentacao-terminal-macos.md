# BUG-PKG-01 — Documentação macOS: Terminal como rota principal da primeira execução (Gatekeeper)

> **Para trabalhadores agenteis:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (execução inline nesta sessão, conforme ordem do Chefe). Passos usam sintaxe de checkbox (`- [ ]`) para rastreamento.

**Goal:** Reestruturar a documentação de primeira execução no macOS (Gatekeeper) para que o caminho pelo Terminal (`xattr -cr /Applications/Tomus.app`) seja a rota principal, detalhada e acolhedora, mantendo o caminho pelo Finder como segunda opção com aviso honesto — nas quatro superfícies (landing page, README.md, manual .md, manual .html), coerentes entre si, sem alterar código, nomes de arquivo estritamente ASCII, e registrar a decisão do Dario (30/11/2026) no docs/backlog.md.

**Architecture:** Quatro tarefas de edição de documentação (uma por superfície) mais uma tarefa de registro no backlog e uma tarefa de verificação/finalização (leitura dos arquivos alterados, consistência, abertura de PR contra `develop`). Cada tarefa de superfície produz um deliverável autossuficiente: a seção de Gatekeeper reescrita com o Terminal como passo 1 numerado (onde clicar para abrir o Terminal, comando exato, o que cada parte do comando faz, por que é seguro) seguido do Finder como segunda opção com aviso honesto.

**Tech Stack:** Nenhum (edição de documentação: Markdown e HTML; português do Brasil; sem código, sem dependências).

**Spec:** Ordem do Chefe (BUG-PKG-01, 30/11/2026) + critérios de aceitação listados abaixo; decisões registradas em `docs/backlog.md` item [BUG-PKG-01].

## Global Constraints

- Tom acolhedor, sem jargão; leitor não-técnico (usuários comuns têm medo de terminal).
- Terminal como rota principal, em passo a passo numerado: exatamente o que digitar, onde clicar para abrir o Terminal, o que cada parte do comando faz, por que é seguro (só remove o atributo de quarentena de download `com.apple.quarantine`; não altera o app).
- Caminho pelo Finder mantido como segunda opção, com aviso honesto de que pode não funcionar nesta versão.
- Nenhuma mudança de comportamento de código; nomes de arquivo estritamente ASCII.
- Quatro superfícies coerentes entre si: `docs/index.html` (landing), `README.md`, `docs/produto/MANUAL_DO_USUARIO.md`, `docs/manual_do_usuario.html`.
- Versões citadas (v1.4.2 / v1.4.3) mantidas como estão — fora do escopo.
- Registro no `docs/backlog.md` da decisão do Dario: caminho do terminal, sem assinatura paga.
- Processo: branch `docs/<escopo>` a partir de `develop`, PR contra `develop`, CI verde exigido; documentação pública passa pela Vigia antes do merge (gatilho de documentação pública em AGENTS.md §1); reportar a Chefe via `maestri ask Chefe <resumo>` quando o PR estiver aberto.

## Review Focus

- Leitor não-técnico consegue abrir o Terminal seguindo a instrução (onde clicar: Launchpad > Outros > Terminal, ou ⌘+Espaço e digitar "Terminal").
- Comando exato copiável: `xattr -cr /Applications/Tomus.app`.
- Cada parte do comando explicada em linguagem simples (`xattr`, `-c`, `-r`, caminho do app).
- Justificativa de segurança clara: remove apenas o atributo de quarentena que o macOS coloca em arquivos baixados da internet; não modifica o aplicativo Tomus.
- Aviso do Finder honesto e visível: pode não abrir o app nesta versão do build; usar o Terminal.
- Nenhuma referência a assinatura paga ou Apple Developer ID como solução vigente.
- Nomes de arquivo estritamente ASCII em todo o repositório (não há novos arquivos com nomes não-ASCII).

---
## Tarefas

### Task 1: README.md — seção "1. Instalação no macOS"

**Files:**
- Modify: `README.md:52-66`

**Interfaces:**
- Consumes: texto atual da seção Gatekeeper (linhas 58-66).
- Produces: seção reescrita com Terminal como rota principal (passo a passo numerado com abertura do Terminal, comando exato, explicação parte a parte, por que é seguro) e Finder como segunda opção com aviso honesto.

- [ ] **Step 1: Reescrever o bloco `[!IMPORTANT] "Primeira Execução no macOS (Aviso do Gatekeeper)"`**

Colocar o Terminal como passo 1 numerado:
1. Abra o Terminal: clique no Launchpad (ícone de foguete no Dock), abra a pasta "Outros" e clique em "Terminal". Ou pressione `⌘ + Espaço`, digite "Terminal" e pressione Enter.
2. Digite (ou cole) exatamente este comando e pressione Enter:
   ```
   xattr -cr /Applications/Tomus.app
   ```
   - `xattr`: gerencia atributos extras (metadados) de arquivos no Mac.
   - `-c`: remove (limpa) os atributos.
   - `-r`: aplica a tudo dentro da pasta (recursivo).
   - `/Applications/Tomus.app`: caminho do aplicativo Tomus na pasta Aplicativos.
3. Abra o Tomus normalmente (pasta Aplicativos ou Launchpad).

Por que é seguro: o comando apenas remove a "quarentena" (atributo `com.apple.quarantine`) que o macOS coloca automaticamente em tudo que é baixado da internet. Ele não altera nem modifica o aplicativo Tomus em si.

Em seguida, bloco separado: "Outra forma (Finder — segunda opção)": clique com o botão direito (ou Control + clique) no ícone do Tomus em Aplicativos e escolha Abrir. Atenção: nesta versão do build esse caminho pode não remover o bloqueio do Gatekeeper e o app pode não iniciar. Se isso acontecer, use o comando do Terminal acima.

### Task 2: docs/produto/MANUAL_DO_USUARIO.md — seção 2.1, passo 5

**Files:**
- Modify: `docs/produto/MANUAL_DO_USUARIO.md:34-45`

**Interfaces:**
- Consumes: passo 5 atual da seção 2.1.
- Produces: passo 5 reescrito com Terminal como rota principal detalhada e Finder como segunda opção com aviso honesto.

- [ ] **Step 1: Reescrever o passo 5 ("Primeira abertura (Aviso de Segurança do macOS)")** seguindo a mesma estrutura da Task 1 (Terminal primeiro com passo a passo, explicação do comando, por que é seguro; Finder em seguida com aviso honesto).

### Task 3: docs/manual_do_usuario.html — seção 2.1 Instalação no macOS

**Files:**
- Modify: `docs/manual_do_usuario.html:216-223`

**Interfaces:**
- Consumes: item único `<li>` atual contendo ambos os caminhos.
- Produces: item dividido — Terminal como rota principal detalhada (comando, o que faz, por que é seguro) e um novo item para o Finder com aviso honesto, mantendo classes de estilo existentes (`warning-box` ou similar quando couber).

- [ ] **Step 1: Editar o `<li>` do passo 4 da seção 2.1** para destacar o Terminal como método que funciona neste build, com o comando e sua explicação simples, e acrescentar um segundo `<li>` para o Finder com aviso honesto de que pode não funcionar nesta versão.

### Task 4: docs/index.html — landing page, callout Gatekeeper (seção #download)

**Files:**
- Modify: `docs/index.html:661-705`

**Interfaces:**
- Consumes: blocos `gatekeeper-callout` existentes (Opção 1 Terminal, Opção 2 Interface Gráfica) e o lead do download (linha 661).
- Produces: Terminal rotulado como método recomendado/principal com passo a passo detalhado (onde clicar para abrir o Terminal, comando exato, o que cada parte do comando faz, por que é seguro); Finder como segunda opção com aviso honesto; lead do download ajustado para não dizer "sem configurações pelo terminal" (contradição com abrir o Terminal).

- [ ] **Step 1: Ajustar o lead do download (linha 661)** — remover "nem configurações pelo terminal", mantendo "Não requer instalação de Python nem gerenciadores de pacotes."
- [ ] **Step 2: Reescrever o callout do Gatekeeper** — Terminal como "Método recomendado (funciona neste build)" com passo a passo numerado, explicação parte a parte do comando e por que é seguro; Finder como "Outra opção (pode não funcionar neste build)" com aviso honesto em destaque.

### Task 5: docs/backlog.md — registrar decisão do Dario

**Files:**
- Modify: `docs/backlog.md:11-19` (item [BUG-PKG-01])

**Interfaces:**
- Consumes: texto atual do item [BUG-PKG-01].
- Produces: acréscimo de decisão registrada (30/11/2026): caminho do terminal como rota principal, sem assinatura paga; mitigação documental nas quatro superfícies; correção de build (assinatura ad-hoc ou Apple Developer ID) pendente de decisão futura.

- [ ] **Step 1: Acrescentar à seção [BUG-PKG-01] uma linha "Decisão registrada (30/11/2026)"** com o teor da decisão do Dario.

### Task 6: Verificação e finalização

**Files:**
- Verify: `README.md`, `docs/produto/MANUAL_DO_USUARIO.md`, `docs/manual_do_usuario.html`, `docs/index.html`, `docs/backlog.md`

**Interfaces:**
- Consumes: todas as tarefas anteriores.
- Produces: branch `docs/bug-pkg-01-terminal-macos` criada a partir de `develop`, PR aberto contra `develop`, relatório enviado a Chefe via `maestri ask Chefe`.

- [ ] **Step 1: Ler todos os arquivos alterados** e confirmar coerência entre as quatro superfícies, tom acolhedor sem jargão, comando exato correto, ausência de nomes de arquivo não-ASCII.
- [ ] **Step 2: Atualizar o repositório local com `develop`** (`git fetch origin develop`), criar branch `docs/bug-pkg-01-terminal-macos` a partir de `develop`, commitar as alterações.
- [ ] **Step 3: Abrir Pull Request contra `develop`** usando `.github/PULL_REQUEST_TEMPLATE.md` (ou descrição direta se o template não existir), registrando no corpo a decisão do Dario e a atualização do `docs/backlog.md`.
- [ ] **Step 4: Reportar a Chefe** via `maestri ask Chefe <resumo>` informando que o PR está aberto, aguardando CI verde e veredito da Vigia.

---
**Self-review (concluída):** cada critério de aceitação tem uma tarefa correspondente:
1. Terminal como rota principal com passo a passo numerado → Tasks 1-4 (cada superfície).
2. Onde clicar para abrir o Terminal, o que cada parte do comando faz, por que é seguro → Steps detalhados nas Tasks 1-4.
3. Finder como segunda opção com aviso honesto → Steps nas Tasks 1-4.
4. Tom acolhedor, sem jargão, leitor não-técnico → constraint global + revisão na Task 6.
5. Sem mudança de código; nomes ASCII → constraint global (edição apenas de Markdown/HTML).
6. Registro da decisão no backlog.md → Task 5.
