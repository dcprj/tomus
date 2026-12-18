# tomus-pdf — Extração e renderização de PDF (pdfium-render)

## ⚠️ Requisito do binário PDFium (leia antes de rodar)

O `pdfium-render 0.9.7` com a feature default `pdfium_latest` faz bind aos
símbolos do **PDFium 8179**. O crate auxiliar `pdfium-bundled 0.2` baixa
automaticamente o **PDFium 8066**, que **não possui** o símbolo
`FPDF_StructElement_GetRawType` — o bind falha em runtime com:

```
LoadLibraryError(DlSym { source: "dlsym(...): FPDF_StructElement_GetRawType: symbol not found" })
```

Isso é **divergência de versão entre crates**, não bug do código. Qualquer
sessão nova que encontrar esse erro deve usar o workaround abaixo (não
contornar com extratores mock — isso invalida a prova de `used_ocr`).

### Workaround validado (desenvolvimento/spike)

```bash
# 1. Baixar o binário 8179 (uma vez)
curl -L -o /tmp/pdfium-8179-mac.tgz \
  "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8179/pdfium-mac-arm64.tgz"
mkdir -p /tmp/pdfium-8179 && tar xzf /tmp/pdfium-8179-mac.tgz -C /tmp/pdfium-8179

# 2. Apontar para ele (a verificação de hash do pdfium-bundled precisa do opt-out)
export PDFIUM_LIB_PATH=/tmp/pdfium-8179/lib/libpdfium.dylib
export PDFIUM_ALLOW_UNVERIFIED_LIB=1
```

### Solução definitiva (Fase 5, empacotamento)

Embutir o binário 8179 no bundle Tauri (feature `bundled` do `pdfium-bundled`
com `PDFIUM_BUNDLE_LIB`) ou fixar uma versão do `pdfium-bundled` que entregue
o 8179 — dispensando o `PDFIUM_ALLOW_UNVERIFIED_LIB=1` em release.
Registrado no backlog como `[MIG-PDFIUM-VER]`.

### Windows

Mesma regra: baixar `pdfium-win-x64.tgz` do release `chromium/8179` e apontar
`PDFIUM_LIB_PATH` para `pdfium.dll` (MSVC — ABI compatível com `ort`).

## Uso

```rust
use tomus_pdf::{PdfExtractor, RenderConfig};

let ext = PdfExtractor::new()?;                 // instância única de Pdfium por processo
let meta = ext.extract_metadata(path)?;         // título, autor, páginas...
let texto = ext.extract_text_window(path)?;     // janela 10+5 (primeiras 10 + últimas 5)
ext.render_page_to_png(path, 0, 150, out)?;     // 150 DPI (auto-reduz a 120 se > 4000px)
let ids = tomus_pdf::identifiers::Identifiers::from_text(&texto); // DOI/ISBN/ISSN/CIP
```

Nota: a instância do Pdfium é global (`OnceCell`) — chamadas sequenciais
(metadados → contagem → extração → render) reutilizam o mesmo bind.

## Testes

```bash
cargo test -p tomus-pdf
# Com PDFium real (testes de integração):
PDFIUM_LIB_PATH=/tmp/pdfium-8179/lib/libpdfium.dylib PDFIUM_ALLOW_UNVERIFIED_LIB=1 \
  cargo test -p tomus-pdf --example test_pdf
```