# FEAT-UX-06 — Modal Apoio: coluna única centralizada (diagnóstico definitivo)

> **Execução:** Native nesta sessão. Escopo mínimo em style.css.

**Goal:** Corrigir o container `.support-content` (flex em linha → duas colunas) para coluna única centralizada no modal de Apoio: bloco Chave Pix e bloco QR empilhados, cada um centralizado, nada encostado nas bordas laterais.

**Tech Stack:** CSS (style.css).

**Spec:** Ordem do Chefe (FEAT-UX-06 coluna única centralizada, 01/12/2026); diagnóstico: `.support-content` é `display:flex` em linha com `flex-wrap`.

## Global Constraints

1. `.support-content`: `flex-direction: column; align-items: center; gap: 16px` (manter margin).
2. `.support-pix-box`: manter `align-items: center`; remover `flex: 1` (dimensionar pelo conteúdo); `width: 100%` com `text-align: center` se necessário para label/hint.
3. `.support-qr-box`: manter como está (já centraliza).
4. Nada de index.html, bridge, packaging.
5. Critério visual: dois blocos empilhados em UMA coluna, cada bloco centralizado no modal, nada encostado nas bordas laterais.
6. Testes GUI locais seguem passando; branch dedicada; CI verde; PR com pedido do Dario; nada em main/stage, tag, CHANGELOG; reportar a Chefe quando PR aberto.

## Tarefa única

### Task 1: style.css — coluna única centralizada

**Files:**
- Modify: `src/tomus/gui/web/style.css` (`.support-content`, `.support-pix-box`)

- [ ] **Step 1: Aplicar `flex-direction: column; align-items: center; gap: 16px` em `.support-content` e remover `flex: 1` em `.support-pix-box`.**
- [ ] **Step 2: Rodar pytest GUI locais (72 devem passar).**
- [ ] **Step 3: Branch dedicada, commit, push, PR contra develop com pedido do Dario.**
- [ ] **Step 4: Reportar a Chefe via maestri ask Chefe quando PR estiver aberto.**
