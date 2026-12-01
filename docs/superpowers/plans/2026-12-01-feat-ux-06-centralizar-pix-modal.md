# FEAT-UX-06 — Centralizar informações do Pix no modal de Apoio

> **Para trabalhadores agenteis:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (execução Native nesta sessão). Passos usam sintaxe de checkbox (`- [ ]`) para rastreamento.

**Goal:** Centralizar as informações do Pix no modal de Apoio (src/tomus/gui/web/style.css e index.html se necessário): (1) linha da Chave Pix (chave em texto + botão Copiar Pix) centralizada como um grupo; (2) cartão do QR Code Pix (título, imagem e legenda "Aponte a câmera...") centralizado dentro do cartão; (3) manter inalterados: aviso legal, botão OK/Entendi, título e subtítulo do modal, botão fechar. Critério: alinhamento centralizado e limpo, sem quebrar layout em janela estreita; testes GUI locais seguem passando.

**Architecture:** Uma tarefa de ajuste de CSS (style.css) com possível ajuste mínimo de HTML (index.html) para envolver/centralizar grupos; uma tarefa de verificação (testes locais, branch, push, PR).

**Tech Stack:** CSS (style.css), HTML (index.html), PySide6/QtWebEngine.

**Spec:** Ordem do Chefe (FEAT-UX-06 centralizar Pix no modal Apoio, 01/12/2026); decisão do Dario (QR sem valor, já aplicado no PR #67 — manter).

## Global Constraints

- AJUSTE 1: chave Pix em texto + botão Copiar Pix centralizados como grupo dentro da linha da Chave Pix.
- AJUSTE 2: título "QR Code Pix", imagem qr_pix_apoio.png e legenda "Aponte a câmera do seu app bancário para pagar" centralizados dentro do cartão; hoje a imagem encosta à esquerda do cartão.
- MANTER inalterado: aviso legal (.support-legal), botão OK/Entendi (#btnSupportOk), título e subtítulo do modal (modal-header), botão fechar (#btnSupportClose).
- Critério visual: alinhamento centralizado e limpo, sem quebrar layout em janela estreita (.support-content já tem flex-wrap: wrap).
- Sem quebrar testes GUI locais (test_gui_base.py, test_gui_components.py, test_gui_web_bridge.py).
- Branch dedicada a partir de develop; push; CI verde; PR registrando o pedido do Dario.
- Nada em main ou stage; nenhuma tag; nenhum CHANGELOG.
- Reportar a Chefe via maestri ask Chefe quando o PR estiver aberto.

## Review Focus

- Linha da Chave Pix centralizada como grupo (não apenas o input).
- Cartão do QR com título, imagem e legenda centralizados.
- Layout não quebra em janela estreita (flex-wrap mantido).
- Nenhum teste GUI queima.

---
## Tarefas

### Task 1: style.css — centralizar grupo da Chave Pix e cartão do QR

**Files:**
- Modify: `src/tomus/gui/web/style.css` (`.support-content`, `.support-pix-box`, `.support-pix-input-wrap`, `.support-pix-box`, `.support-qr-box`)

**Interfaces:**
- Consumes: classes existentes `.support-content`, `.support-pix-box`, `.support-pix-input-wrap`, `.support-qr-box`, `.support-pix-hint`, `.support-qr-label`.
- Produces: `.support-pix-box` com conteúdo centralizado (input + botão como grupo central); `.support-qr-box` com label, imagem e legenda centralizados (`text-align: center`); `.support-content` mantendo flex-wrap para janela estreita.

- [ ] **Step 1: Ajustar `.support-pix-box` e `.support-pix-input-wrap`** para centralizar o grupo chave + botão Copiar Pix (justify-content: center, limitar flex:1 do input, text-align center no box).
- [ ] **Step 2: Ajustar `.support-qr-box`** com `text-align: center` para centralizar título, imagem e legenda.
- [ ] **Step 3: Confirmar `.support-content`** mantendo `justify-content` adequado para os dois boxes ficarem centralizados e empilharem corretamente em janela estreita.

### Task 2: index.html — ajustes mínimos de estrutura (se necessário)

**Files:**
- Modify: `src/tomus/gui/web/index.html` (se necessário para envolver grupos)

**Interfaces:**
- Consumes: estrutura atual do `.support-pix-box` e `.support-qr-box`.
- Produces: HTML que suporte a centralização via CSS (ex: wrapper para chave+botão, se o CSS sozinho não bastar).

- [ ] **Step 1: Avaliar se o CSS sozinho centraliza tudo** sem mudar HTML; se precisar, adicionar wrapper mínimo sem alterar comportamento dos elementos existentes.

### Task 3: Verificação e finalização

**Files:**
- Verify: `src/tomus/gui/web/style.css`, `src/tomus/gui/web/index.html`; testes GUI locais.

**Interfaces:**
- Consumes: todas as tarefas anteriores.
- Produces: branch dedicada a partir de develop, commit, push, PR contra develop, relatório a Chefe.

- [ ] **Step 1: Rodar pytest GUI locais** (test_gui_base.py, test_gui_components.py, test_gui_web_bridge.py -m 'not slow' -q) confirmando que seguem passando.
- [ ] **Step 2: Atualizar repo com develop**, criar branch dedicada, commitar alterações.
- [ ] **Step 3: Push e abrir PR contra develop** registrando o pedido do Dario (centralizar Pix no modal Apoio).
- [ ] **Step 4: Reportar a Chefe** via maestri ask Chefe informando PR aberto, aguardando CI verde.

---
**Self-review (concluída):** cada requisito do Chefe tem tarefa correspondente:
1. Grupo chave+botão centralizado → Task 1.
2. Cartão QR (título, imagem, legenda) centralizado → Task 1.
3. Aviso legal/OK/título/fechar mantidos → constraint global, não há alteração nesses elementos.
4. Layout não quebra em janela estreita → Task 1 (flex-wrap mantido).
5. Testes GUI locais seguem passando → Task 3.
6. Branch dedicada, CI verde, pedido do Dario no PR → Task 3.
