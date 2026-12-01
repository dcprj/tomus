# FEAT-UX-06 ajustes GUI — alinhar botoes à direita + QR estático no modal Apoio

> **Para trabalhadores agenteis:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recomendado) ou superpowers:executing-plans para implementar este plano tarefa a tarefa. Passos usam sintaxe de checkbox (`- [ ]`) para rastreamento.

**Goal:** Aplicar dois ajustes de GUI pedidos pelo Dario (01/12): (1) alinhar a fileira Preferências/Cache/Sobre/Apoio à DIREITA na linha inferior da janela principal (style.css); (2) substituir a geração de QR Code via bridge por imagem estática `qr_pix_apoio.png` no modal de Apoio (index.html + app.js), removendo a chamada ao bridge `gerarQrCodePix`, mantendo chave Pix, botão Copiar Pix, aviso legal e botão OK. Não alterar packaging (pyinstaller.spec já embarca todo gui/web). Sem quebrar testes; sem main/stage; sem tag; sem CHANGELOG.

**Architecture:** Duas tarefas de edição independentes (CSS do alinhamento; HTML+JS do QR estático), cada uma com verificação visual/funcional própria, mais uma tarefa de finalização (testes locais ruff/pytest, branch, push, PR contra develop com a decisão do Dario registrada no corpo).

**Tech Stack:** HTML, CSS (style.css), JavaScript (app.js), PySide6/QtWebEngine (carrega gui/web via file relativo); PyInstaller (packaging/pyinstaller.spec — não alterar).

**Spec:** Ordem do Chefe (FEAT-UX-06 ajustes, 01/12/2026); decisão do Dario (QR sem valor, valor pelo pagador no app do banco); contrato com Forja (bridge.gerarQrCodePix removido da chamada de UI; Forja remove o bridge no lado dele).

## Global Constraints

- AJUSTE 1: fileira Preferências / Cache / Sobre / Apoio alinhada pela DIREITA, mantendo espaçamento e hierarquia visual atuais (style.css, linha inferior da janela principal).
- AJUSTE 2: QR estático via `<img src="qr_pix_apoio.png">` (asset já existe em src/tomus/gui/web/, 224x224); remover chamada `window.backend.gerarQrCodePix()` do `openSupportModal`; manter chave Pix em texto, botão Copiar Pix, aviso legal, OK.
- Assets de web/ já entram no mesmo esquema do pyinstaller.spec (`datas` embarca todo `src/tomus/gui/web` como `tomus/gui/web`); não alterar packaging (competência do Farol).
- Nenhuma menção a valor fixo de R$ 10,00 a adicionar; QR sem valor (doação aberta).
- Sem quebrar testes; se houver teste de GUI que dependa da chamada do bridge de QR, reportar (Forja remove o bridge do lado dele).
- ruff/pytest locais; branch dedicada a partir de develop; push; CI verde; registrar a decisão do Dario no corpo do PR.
- Nada em main ou stage; nenhuma tag; nenhum CHANGELOG.
- Reportar a Chefe via `maestri ask Chefe <resumo>` quando o PR estiver aberto.

## Review Focus

- Botões da fileira inferior realmente ficam alinhados à direita (não apenas o spacer existente que pode não estar funcionando).
- Modal de Apoio exibe a imagem estática `qr_pix_apoio.png` no lugar do QR gerado via bridge, sem estado quebrado e sem erro no console quando `backend.gerarQrCodePix` não existe.
- Caminho relativo do asset funciona tanto em desenvolvimento quanto no build PyInstaller (mesmo esquema de logo.png/icon.png/tomus_emblem.png).
- Nenhum teste existente queima por causa da remoção da chamada ao bridge no frontend.

---
## Tarefas

### Task 1: style.css — alinhar fileira de botoes inferiores à direita

**Files:**
- Modify: `src/tomus/gui/web/style.css:371-375` (`.action-buttons`)

**Interfaces:**
- Consumes: `.toolbar-row` é flex container; `.action-buttons` contém Preferências/Cache/Sobre/Apoio.
- Produces: `.action-buttons` empurrado para a direita (ex: `margin-left: auto`), mantendo `display: flex`, `align-items: center`, `gap: 8px`.

- [ ] **Step 1: Adicionar `margin-left: auto` à regra `.action-buttons`** (ou equivalente que alinhe à direita sem quebrar o espaçamento/gap entre os botões).

### Task 2: index.html — QR estático no modal de Apoio

**Files:**
- Modify: `src/tomus/gui/web/index.html:588-592` (`.support-qr-box` / `#supportQrCode`)

**Interfaces:**
- Consumes: container vazio `#supportQrCode`; asset `qr_pix_apoio.png` em `src/tomus/gui/web/`.
- Produces: `#supportQrCode` preenchido com `` `<img src="qr_pix_apoio.png" alt="QR Code Pix" ...>` `` estático no mesmo lugar do QR atual.

- [ ] **Step 1: Substituir o container vazio do QR pela tag de imagem estática** apontando para `qr_pix_apoio.png` (dimensões 224x224, border-radius 8px, alt descritivo), mantendo label e hint existentes.

### Task 3: app.js — remover chamada ao bridge de QR

**Files:**
- Modify: `src/tomus/gui/web/app.js:1710-1727` (`openSupportModal`)

**Interfaces:**
- Consumes: `el.supportQrCode` (já capturado na linha 147).
- Produces: `openSupportModal` define `el.supportQrCode.innerHTML` com a `` estática e **não** chama mais `window.backend.gerarQrCodePix()`.

- [ ] **Step 1: Reescrever `openSupportModal`** para injetar a imagem estática e remover o bloco `if (window.backend && window.backend.gerarQrCodePix) {...}` (incluindo o `try/catch` vazio).

### Task 4: Verificação e finalização

**Files:**
- Verify: `src/tomus/gui/web/style.css`, `src/tomus/gui/web/index.html`, `src/tomus/gui/web/app.js`; `tests/test_gui_web_bridge.py` (confirma que não depende da chamada do frontend).

**Interfaces:**
- Consumes: todas as tarefas anteriores.
- Produces: branch `feat/gui-ux-06-ajustes-gui` (ou equivalente) a partir de `develop`, commit, push, PR contra `develop`, decisão do Dario registrada no corpo do PR, relatório a Chefe.

- [ ] **Step 1: Rodar ruff e pytest locais** (`ruff check src/ tests/` e `pytest tests/ -m 'not slow' -q`) confirmando 100% aprovado.
- [ ] **Step 2: Atualizar repo com `develop`**, criar branch dedicada, commitar as 3 alterações.
- [ ] **Step 3: Abrir Pull Request contra `develop`** registrando no corpo a decisão do Dario (QR estático sem valor, valor pelo pagador; alinhamento dos botoes à direita).
- [ ] **Step 4: Reportar a Chefe** via `maestri ask Chefe <resumo>` informando PR aberto, aguardando CI verde.

---
**Self-review (concluída):** cada requisito do Chefe tem tarefa correspondente:
1. Alinhar botoes à direita → Task 1.
2. QR estático qr_pix_apoio.png, remover chamada bridge → Tasks 2-3.
3. Manter chave Pix/Copiar Pix/aviso legal/OK → inalterado (verificado, não precisa de tarefa).
4. Packaging não alterado (mesmo esquema de assets) → constraint global, verificado no pyinstaller.spec.
5. Sem quebrar testes; reportar teste de GUI dependente → Task 4 verifica test_gui_web_bridge.py (testa backend, não o frontend).
6. Branch dedicada, CI verde, decisão no PR, relatório ao Chefe → Task 4.
