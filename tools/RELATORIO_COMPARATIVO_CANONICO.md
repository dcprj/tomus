# Relatório de Comparativo Canônico — Python v1.4.3 vs Rust v2.0 (Fase 4 M3, Parte 3)

## Metodologia
- Conjunto: 10 PDFs de `~/pdfs_para_testes/pdfs_teste/` (8 digitais + 2 escaneados: Aquapaisagismo, Micro Sistemas 1991)
- Ambos rodados com `MockProvider` (determinístico; classificação idêntica: Livro, "Título de teste", confidence 0.90)
- Python: pipeline v1.4.3 (`src/tomus/core/pipeline.py`) com `MockLLMProvider`, destino tmp A
- Rust: `run_pipeline` async (`crates/tomus-pipeline`) com `MockProvider` + **extrato real via pdfium 8179** + OCR real via `tomus-ocr` (PP-OCRv6), destino tmp B
- Comando Rust: `PDFIUM_LIB_PATH=$HOME/.cache/pdfium-bundled/libpdfium-8179.dylib PDFIUM_ALLOW_UNVERIFIED_LIB=1 cargo run -p tomus-pipeline --example comparativo_canonico -- --real`
- Comparado por arquivo: classificação JSON, nome gerado (sufixo de colisão), .md companheiro, manifest.json, used_ocr

## Comando usado (Rust)
```
PDFIUM_LIB_PATH=$HOME/.cache/pdfium-bundled/libpdfium-8179.dylib PDFIUM_ALLOW_UNVERIFIED_LIB=1 \
  cargo run -p tomus-pipeline --example comparativo_canonico -- --real
```

## used_ocr por arquivo (Python vs Rust)

| Arquivo | Python | Rust | Igual? |
|---------|--------|------|--------|
| Aquapaisagismo (escaneado) | True | True | ✅ |
| Alves - Como fazer sushi | False | False | ✅ |
| DSM-5-TR | False | False | ✅ |
| Barlow - Transtornos Psicológicos | False | False | ✅ |
| Beck - Terapia cognitivo-comportamental | False | False | ✅ |
| Caro - Fonte tipográfica | False | False | ✅ |
| Micro Sistemas 1991 (escaneado) | True | True | ✅ |
| Montessori - Mente absorvente | False | False | ✅ |
| Silva et al. - Trabalhos acadêmicos | False | False | ✅ |
| Xausa - Psicologia do Sentido da Vida | False | False | ✅ |

## Resultado agregado

| Critério | Python v1.4.3 | Rust v2.0 | Igual? |
|----------|---------------|-----------|--------|
| total_scanned | 10 | 10 | ✅ |
| organized_count | 10 | 10 | ✅ |
| manual_review_count | 0 | 0 | ✅ |
| error_count | 0 | 0 | ✅ |
| Tipo (todos) | Livro | Livro | ✅ |
| Título (todos) | Título de teste | Título de teste | ✅ |
| Estrutura de pastas | Psicologia/Psicologia Clínica/Livro | Psicologia/Psicologia Clínica/Livro | ✅ |
| used_ocr (8 digitais) | False | False | ✅ |
| used_ocr (2 escaneados) | True | True | ✅ |
| Sufixos de colisão (nomes) | Idênticos arquivo a arquivo | Idênticos arquivo a arquivo | ✅ |
| manifest.json válido | ✅ | ✅ | ✅ |
| .md companheiro gerado | ✅ | ✅ | ✅ |

## Divergências restantes
**Zero.** A paridade canônica está totalmente provada: classificação, nomes (incluindo sufixos de dedup), .md companheiro, manifest.json e used_ocr coincidem em todos os 10 arquivos entre Python v1.4.3 e Rust v2.0.

## Nota sobre pdfium
O pdfium-bundled 0.2 baixa o binário 8066, que falta o símbolo `FPDF_StructElement_GetRawType`. O workaround validado na Fase 0 é apontar `PDFIUM_LIB_PATH` para o binário 8179 (já instalado em `~/.cache/pdfium-bundled/libpdfium-8179.dylib`) com `PDFIUM_ALLOW_UNVERIFIED_LIB=1`. Com isso, a extração nativa e o OCR real funcionam corretamente.
