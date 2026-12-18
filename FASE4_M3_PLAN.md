# Plano FASE 4 M3 — ManualTriageService + headless + comparativo canonico

## Partes
- [x] PARTE 1: ManualTriageService (aprove + undo) — `crates/tomus-pipeline` (teste passando)
- [x] PARTE 2: binário headless `--self-test-ocr` — `crates/tomus-pipeline/examples/self_test_ocr.rs` (compila; OCR de PDF nao executavel devido ao pdfium quebrado — relato no reporte)
- [x] PARTE 3: comparativo canonico 10 PDFs (Python vs Rust) + relatorio de divergencias — `tools/comparativo_canonico.py`, `crates/tomus-pipeline/examples/comparativo_canonico.rs`, `tools/RELATORIO_COMPARATIVO_CANONICO.md`
- [ ] Gate: cargo test --workspace + clippy -D warnings
- [ ] Commit + reporte ao Chefe

## Estado inicial
- Branch: v2-rust (commit 1748b2d, M2 ja validado)
- `promote_from_manual_review` ja existe em tomus-storage::organizer (parcial, usa destino_arvore opcional)
- `add_manual_review` e `add_error` ja existem
