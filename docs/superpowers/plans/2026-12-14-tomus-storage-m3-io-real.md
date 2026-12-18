# M3 tomus-storage — I/O real no organizer.rs

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implementar I/O real (move/copy + dry-run) em `crates/tomus-storage/src/organizer.rs`, com testes de caminho em tmp, atingindo paridade funcional com o Python `src/tomus/storage/organizer.py`.

**Architecture:** `LibraryOrganizer` materializa arquivos no `target_dir` respeitando `file_operation` (copy/move) e `dry_run`. Validação AppSec (`_is_within`, source existe) em `_materialize`. Rotas para `duplicatas/`, `obsoletos/`, `revisao_manual/` com resolução de colisão (`_resolve_collision`) e encurtamento Windows (`_shorten_name_for_win`). `LibraryIndex` já existe no M2 (dedup L1/L2/L3 + G1-G4).

**Tech Stack:** Rust 2021, `tomus-core` (models, scanner), `sha2`, `serde_json`, `chrono`, `tempfile` (dev).

**Spec:** Tarefa Fase 2 Milestone 3 (tomus-storage I/O real), backlog.md [MIG-F2].

## Global Constraints

- Cargo workspace: `tomus-storage` já é membro (adicionado no M1).
- Dependências permitidas: apenas licenças permissivas (`deny.toml` allow-list). Zero GPL/AGPL.
- `cargo test --workspace` deve ficar verde após cada commit.
- Não alterar outras crates. Não tocar em main/stage. Branch `v2-rust`.
- I/O deixado para o M3 (conforme M2); M2 entregou apenas funções puras.

## Review Focus

1. **Path traversal:** destino fora de `target_dir` deve ser rejeitado (`_is_within`).
2. **Dry-run:** nenhum arquivo é escrito no disco; apenas `_planned_destinations` é atualizado.
3. **Colisão de nome:** SHA igual → `DUPLICATE_SKIPPED`; SHA diferente → sufixo `(2)` ou `-h<hash>` para seriais.
4. **Windows MAX_PATH:** caminhos acima de `WIN_SAFE_FULL_PATH_CHARS` (245) devem ser encurtados.
5. **Promoção:** campos obrigatórios (titulo, autores, ano, tipo, taxonomia) devem estar preenchidos senão recusa com `ValueError`.

---
### Task 1: `_materialize` e validação AppSec

**Files:**
- Modify: `crates/tomus-storage/src/organizer.rs` (re-escrever stub com I/O real)
- Test: `crates/tomus-storage/tests/storage_organizer_io.rs`

**Interfaces:**
- Consumes: `tomus_core::models::ProcessStatus`, `tomus_core::scanner::{PDF_SIGNATURE, PDF_SIGNATURE_BYTES}`, `tomus_storage::index::LibraryIndex`.
- Produces: `LibraryOrganizer::_materialize(source, destination, sha256, status, forcar_copia) -> bool`.

- [ ] **Step 1: Write o teste de `_materialize` com copy real em tmp**

```rust
#[test]
fn materialize_copia_arquivo_em_tmp() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("orig.pdf");
    std::fs::write(&src, b"%PDF-1.7 teste").unwrap();
    let dst = tmp.path().join("dest.pdf");
    let mut org = LibraryOrganizer::new(tmp.path().to_path_buf());
    org.file_operation = FileOperation::Copy;
    let ok = org._materialize(&src, &dst, "sha123", ProcessStatus::Organized, false);
    assert!(ok);
    assert!(dst.exists());
    assert_eq!(std::fs::read(&dst).unwrap(), b"%PDF-1.7 teste");
}
```

- [ ] **Step 2: Run test to verify it fails** — `cargo test -p tomus-storage --test storage_organizer_io materialize_copia_arquivo_em_tmp --nocapture`
  Expected: FAIL (`LibraryOrganizer` não tem `file_operation` nem `_materialize` real).

- [ ] **Step 3: Implement `LibraryOrganizer` com `file_operation`, `dry_run`, `_materialize`** em `organizer.rs`. `_materialize`: validar source existe, `_is_within(destination, target_dir)`, criar parent dirs, `shutil.copy2` equivalente (`std::fs::copy`), se `move` e não `forcar_copia` então `std::fs::remove_file(source)`.

- [ ] **Step 4: Run test to verify it passes** — mesmo comando do Step 1. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/tomus-storage/src/organizer.rs crates/tomus-storage/tests/storage_organizer_io.rs
git commit -m "feat(storage): M3 _materialize com copy/move real e validacao AppSec"
```

---
### Task 2: `_resolve_collision` e `_shorten_name_for_win`

**Files:**
- Modify: `crates/tomus-storage/src/organizer.rs`
- Test: `crates/tomus-storage/tests/storage_organizer_io.rs`

**Interfaces:**
- Consumes: `LibraryOrganizer::_planned_destinations`, `ProcessStatus`.
- Produces: `(_resolve_collision(dest_dir, filename, src_path, planned_destinations, src_sha256, serial_mode) -> (String, String))`.

- [ ] **Step 1: Write teste de colisão por SHA igual → DUPLICATE_SKIPPED**

```rust
#[test]
fn resolve_collision_mesmo_sha_skip() {
    // ... criar arquivo em dest_dir com mesmo SHA, colisão deve retornar DUPLICATE_SKIPPED
}
```

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement `_resolve_collision`** — se destino não existe e não está planejado, retorna `(filename, "")`. Se existe com mesmo SHA, retorna `(filename, DUPLICATE_SKIPPED)`. Se existe com SHA diferente, tenta sufixo `(2)` incrementado; para `serial_mode`, tenta `-h<hash[:12]>` primeiro.

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Commit**

---
### Task 3: `add_organized` — roteador de destino e dedup

**Files:**
- Modify: `crates/tomus-storage/src/organizer.rs`
- Test: `crates/tomus-storage/tests/storage_organizer_io.rs`

**Interfaces:**
- Consumes: `LibraryIndex::check`, `generate_companion_markdown` (companion.rs).
- Produces: `LibraryOrganizer::add_organized(...) -> FileManifestEntry`.

- [ ] **Step 1: Write teste de organização canônica (sem duplicata)**

```rust
#[test]
fn add_organized_canonico_em_tmp() {
    // ... criar PDF tmp, chamar add_organized, verificar arquivo + .md criado no destino
}
```

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement `add_organized`** — determinar `dest_dir` por `area_basica/subarea/tipo` (revistas vão para `Revista/<periodico_canonical>`), construir `LibraryIndex.build_record`, chamar `index.check`, lidar com DUPLICATE/OBSOLETE/CANONICAL, materializar, gerar companion .md, registrar no índice.

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Commit**

---
### Task 4: `add_manual_review`, `add_error`, `promote_from_manual_review`

**Files:**
- Modify: `crates/tomus-storage/src/organizer.rs`
- Test: `crates/tomus-storage/tests/storage_organizer_io.rs`

**Interfaces:**
- Consumes: `generate_manual_review_companion_markdown`, `generate_companion_markdown`.
- Produces: `add_manual_review(...)`, `add_error(...)`, `promote_from_manual_review(...) -> FileManifestEntry`.

- [ ] **Step 1: Write teste de `add_manual_review`** — arquivo vai para `revisao_manual/` com .md companheiro contendo motivo.

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement `add_manual_review`, `add_error`, `promote_from_manual_review`**.

- [ ] **Step 4: Run tests to verify they pass.**

- [ ] **Step 5: Commit**

---
### Task 5: `build_summary`, `write_manifest`, `write_relatorio_revisao`, `finalize`

**Files:**
- Modify: `crates/tomus-storage/src/organizer.rs`
- Test: `crates/tomus-storage/tests/storage_organizer_io.rs`

**Interfaces:**
- Consumes: `ProcessStatus`, `FileManifestEntry`, `ExecutionSummary` (de `tomus_core::models`).
- Produces: `LibraryOrganizer::finalize(total_scanned) -> ExecutionSummary`.

- [ ] **Step 1: Write teste de `finalize` gera `manifest.json` e `relatorio_revisao.md`.**

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement `build_summary`, `write_manifest`, `write_relatorio_revisao`, `finalize`**.

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Commit**

---
### Task 6: Auditoria read-only (`auditar_biblioteca`)

**Files:**
- Modify: `crates/tomus-storage/src/organizer.rs` (ou `audit.rs`)
- Test: `crates/tomus-storage/tests/storage_organizer_io.rs`

**Interfaces:**
- Consumes: nada externo além do filesystem.
- Produces: `LibraryOrganizer::auditar_biblioteca(target_dir) -> serde_json::Value`.

- [ ] **Step 1: Write teste de auditoria de biblioteca com PDF órfão (sem .md).**

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement `auditar_biblioteca` e `_auditar_um_pdf` (read-only)**.

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Commit**

---
### Task 7: `cargo test --workspace` verde + commit final M3

**Files:**
- Test: `cargo test --workspace`

- [ ] **Step 1: Run `cargo test --workspace` — verificar todos verdes.**

- [ ] **Step 2: Commit final M3**

```bash
git add crates/tomus-storage/src/organizer.rs crates/tomus-storage/src/audit.rs crates/tomus-storage/tests/
git commit -m "feat(storage): M3 organizer.rs I/O real (move/copy/dry-run) + testes em tmp"
```

- [ ] **Step 3: Reportar ao Chefe via `maestri ask Chefe`**

---
### Task 8: Validação Windows com Agente Windows

**Files:** nenhum (execução externa)

- [ ] **Step 1: Solicitar ao Chefe para acionar o Agente Windows via Maestri Wire.**

- [ ] **Step 2: Aguardar resultado do `cargo test --workspace` no Windows (MSVC).**

- [ ] **Step 3: Reportar conclusão da Fase 2 ao Chefe.**