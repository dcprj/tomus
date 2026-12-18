# Design: run_pipeline async (tomus-pipeline) — FASE 4 M2

## Objetivo
Porte de `src/tomus/core/pipeline.py` (run_pipeline + _process_one + _emit) para Rust assíncrono em `crates/tomus-pipeline`, com paridade de eventos (PipelineEvent), sumário (ExecutionSummary) e manifest (FileManifestEntry v1.4.3).

## Escopo (este PR)
- `PipelineEvent` (já existe em tomus-core::models) reutilizado; emissor com total_files.
- `run_pipeline(source, target, config, classifier, ocr, cache, organizer, callback, cancel)` async.
- Varredura via tomus-core::scanner.
- Extração nativa tomus-pdf (janela 10+5); decisão digital vs escaneado.
- OCR seletivo tomus-ocr (janela 10+5, prio 3+última+restante, early stop 15k alnum, timeout 60s) via spawn_blocking.
- Classificação LLM via ClassifyFn async (dispatcher/fallback), tolerante a erro.
- Enriquecimento + BUG-ENRICH-01 (apply_enrichment_rules existente).
- Organização via tomus-storage::LibraryOrganizer.
- spawn_blocking para PDF/OCR; semaphore OCR=1; CancellationToken cooperativo (Arc<AtomicBool>).
- Nunca segurar lock durante rede/OCR.
- _process_one tolerante: falha de um arquivo não aborta o lote.
- Métricas fim: ExecutionSummary + FileManifestEntry (serde).

## Fora de escopo
- Provedores LLM concretos (rede) — injetados via ClassifyFn.
- OCR real (onnx_backend) — injetado via OcrProcessor; testes usam mock/short-circuit.
- GUI/CLI.

## Testes (este PR)
1. Paridade de eventos (total_files propagado).
2. Continuidade após exceção em _process_one (lote continua).
3. E2E em tmp: 2 PDFs (1 digital + 1 escaneado) + MockProvider -> used_ocr correto, .md gerado, manifest.json valido.

## Gate
`cargo test --workspace` + `clippy -D warnings`.
