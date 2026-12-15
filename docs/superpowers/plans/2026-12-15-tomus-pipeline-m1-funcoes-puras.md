# FASE 4 — M1: tomus-pipeline — Funções Puras (porte de pipeline.py)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implementar `crates/tomus-pipeline` com as funções puras do `pipeline.py` (1.068 LOC) + Golden Fixtures + Golden Fixtures via `tools/export_pipeline_fixtures.py` chamando funções Python reais.

**Architecture:** Crate `tomus-pipeline` dependendo de `tomus-core`, `tomus-storage` e `tomus-llm`. Funções puras: `_classification_to_dict`, `_apply_canonical_normalization`, `_organizer_filename` (usa `tomus-storage::namer`), `_record_materialization_error`, regra de bloqueio BUG-ENRICH-01. Sem rede.

**Tech Stack:** Rust 2021, `tomus-core` (models, taxonomy, periodicals, prompts, text_utils), `tomus-storage` (namer, organizer, index), `tomus-llm` (failure, parsing, sanitize), `serde_json`, `regex`, `thiserror`.

**Spec:** Tarefa Fase 4 M1 (tomus-pipeline funções puras), backlog.md [MIG-F2].

## Global Constraints

- `cargo clippy --workspace --all-targets -- -D warnings` deve ficar limpo após cada commit.
- `cargo test --workspace` deve ficar verde após cada commit.
- Não alterar outras crates. Não tocar em main/stage. Branch `v2-rust`.
- Golden Fixtures **sempre** gerados do Python real (nunca hardcoded) — decisão D-003.
- Paridade exata com Python `pipeline.py` para as funções puras.

## Review Focus

1. **BUG-ENRICH-01:** enriquecimento só integra se confiável (text_search com len_ratio>=0.45 AND sort_ok); senão mantém classificação local e descarta externo.
2. **Revista sem periódico:** preencher `periodico`/`journal_name` com `title` quando não houver periódico identificado.
3. **Revista: não herdar DOI/ISBN/autor/journal de artigo externo** (block_doi, block_isbn, block_journal = true para revista).
4. **Livro com OpenAlex article:** block volume/pages/doi.
5. **Normalização de identificadores:** `normalize_doi`/`normalize_isbn` aplicados tanto no `_classification_to_dict` quanto no `_apply_canonical_normalization`.

---
### Task 1: Criar crate tomus-pipeline + workspace + Cargo.toml

**Files:**
- Create: `crates/tomus-pipeline/Cargo.toml`
- Create: `crates/tomus-pipeline/src/lib.rs`
- Modify: `/Users/dario/projetos/tomus/Cargo.toml` (adicionar `crates/tomus-pipeline` aos members)

**Interfaces:**
- Consumes: nada (novo crate).
- Produces: `tomus-pipeline` crate compilando (mesmo vazio), membro do workspace.

- [ ] **Step 1: Criar estrutura de diretórios e arquivos vazios**

- [ ] **Step 2: Adicionar `crates/tomus-pipeline` aos membros do workspace Cargo.toml**

- [ ] **Step 3: Rodar `cargo check --workspace`** — verificar que compila sem erros.

- [ ] **Step 4: Commit**

```bash
git add crates/tomus-pipeline/ Cargo.toml
git commit -m "feat(pipeline): M4 M1 — criar crate tomus-pipeline no workspace"
```

---
### Task 2: Implementar funções puras (_classification_to_dict, _apply_canonical_normalization, _organizer_filename)

**Files:**
- Modify: `crates/tomus-pipeline/src/lib.rs` (adicionar funções puras)
- Test: `crates/tomus-pipeline/tests/pipeline_pure.rs` (novo, contra Golden Fixtures)

**Interfaces:**
- Consumes: `tomus_core::models::{DocumentType, LlmClassificationOutput, ProcessStatus}`, `tomus_core::periodicals::{canonical_journal}`, `tomus_core::taxonomy::{normalize_and_resolve_taxonomy, canon_label}`, `tomus_core::prompts::{normalize_authors, extract_first_author_key, format_authors_for_filename}`, `tomus_core::text_utils::normalize_tex_accents`, `tomus_storage::namer::{format_academic_filename, format_periodical_filename}`, `tomus_llm::failure::_classificar_falha` (opcional).
- Produces: `pub fn classification_to_dict(result: &LlmClassificationOutput) -> serde_json::Value`, `pub fn apply_canonical_normalization(classification: &mut serde_json::Value)`, `pub fn organizer_filename(classification: &serde_json::Value, dest_dir: Option<&Path>) -> String`.

- [ ] **Step 1: Escrever teste do Golden Fixture `_classification_to_dict`** — comparar saída do Rust com a saída do Python armazenada no fixture.

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement `classification_to_dict`** — converter `LlmClassificationOutput` para `serde_json::Value` com normalização de DOI/ISBN via `tomus_llm::failure::_classificar_falha`? Não — usar `tomus_core` identifiers. Na verdade o pipeline.py usa `normalize_doi`/`normalize_isbn` do `tomus.extractors.identifiers`. No Rust, não há módulo identifiers exposto em tomus-core. Vou usar funções inline ou criar helpers. Vou verificar se existe algo equivalente. Se não, implementar inline simples.

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Implement `apply_canonical_normalization`** — normalizar autores, identificar revista (autores=[]), normalizar acentos TeX nos campos de texto, normalizar taxonomia via `normalize_and_resolve_taxonomy`, normalizar DOI/ISBN.

- [ ] **Step 6: Run test to verify it passes.**

- [ ] **Step 7: Implement `_organizer_filename`** — usar `format_academic_filename` para livros e `format_periodical_filename` para revistas (via `tomus_storage::namer`).

- [ ] **Step 8: Run test to verify it passes.**

- [ ] **Step 9: Commit**

```bash
git add crates/tomus-pipeline/src/lib.rs crates/tomus-pipeline/tests/pipeline_pure.rs
git commit -m "feat(pipeline): M4 M1 — funções puras (classification_to_dict, apply_canonical_normalization, organizer_filename)"
```

---
### Task 3: Implementar regra de bloqueio BUG-ENRICH-01 + merge de metadados externos

**Files:**
- Modify: `crates/tomus-pipeline/src/lib.rs`
- Test: `crates/tomus-pipeline/tests/pipeline_pure.rs`

**Interfaces:**
- Consumes: `tomus_core::models::ExternalMetadata`.
- Produces: `pub fn apply_enrichment_rules(classification: &mut serde_json::Value, external_metadata: Option<&ExternalMetadata>, doc_detected_doi: Option<&str>, doc_detected_isbn: Option<&str>, doc_tipo: &str)`.

- [ ] **Step 1: Escrever teste de bloqueio BUG-ENRICH-01** (text_search com divergência de título → pular merge externo).

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement regras de bloqueio** (block_journal, block_number, block_volume, block_pages, block_doi, block_isbn por tipo documental e fonte externa).

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Commit**

```bash
git add crates/tomus-pipeline/src/lib.rs crates/tomus-pipeline/tests/pipeline_pure.rs
git commit -m "feat(pipeline): M4 M1 — regra de bloqueio BUG-ENRICH-01 e merge de metadados externos"
```

---
### Task 4: Golden Fixtures via tools/export_pipeline_fixtures.py

**Files:**
- Create: `tools/export_pipeline_fixtures.py` (chamando funções Python reais de pipeline.py)
- Create: `tests/golden/pipeline_*.json` (gerados pelo script)

**Interfaces:**
- Consumes: funções Python reais de `src/tomus/core/pipeline.py`.
- Produces: `tests/golden/pipeline_classification.json`, `tests/golden/pipeline_normalization.json`, `tests/golden/pipeline_enrichment.json`, `tests/golden/pipeline_filename.json`.

- [ ] **Step 1: Escrever `tools/export_pipeline_fixtures.py`** chamando as funções Python reais (`_classification_to_dict`, `_apply_canonical_normalization`, `_organizer_filename`, regras de bloqueio).

- [ ] **Step 2: Rodar o script e gerar os JSONs.**

- [ ] **Step 3: Commit dos JSONs e do script.**

```bash
git add tools/export_pipeline_fixtures.py tests/golden/pipeline_*.json
git commit -m "feat(pipeline): M4 M1 — Golden Fixtures de pipeline (funções Python reais)"
```

---
### Task 5: Verificação final + commit M1

**Files:**
- Test: `cargo test -p tomus-pipeline`, `cargo clippy -p tomus-pipeline --all-targets -- -D warnings`, `cargo test --workspace`

- [ ] **Step 1: Run `cargo test -p tomus-pipeline`** — verificar todos verdes.

- [ ] **Step 2: Run `cargo clippy -p tomus-pipeline --all-targets -- -D warnings`** — verificar limpo.

- [ ] **Step 3: Run `cargo test --workspace`** — workspace inteiro verde.

- [ ] **Step 4: Commit final M1**

```bash
git add crates/tomus-pipeline/
git commit -m "feat(pipeline): M4 M1 concluído — funções puras + Golden Fixtures + clippy/teste verde"
```

- [ ] **Step 5: Reportar ao Chefe via `maestri ask Chefe`**
