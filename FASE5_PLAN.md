# Plano FASE 5 — Casca Tauri v2 (apps/tomus-desktop/)

## Milestones
- [x] M1: Projeto Tauri base (Cargo.toml, tauri.conf.json, main.rs, commands.rs, security.rs, copiar web/ para ui/, adicionar ao workspace)
- [x] M2: backend_adapter.js (mapear 24 pontos window.backend -> invoke()/listen())
- [x] M3: Portar preferences_dialog.py -> modal HTML/CSS/JS (3 abas) - interface concluída, persistência via save_preferences em backend (próximo ciclo)
- [ ] M4: Portar os_integration.rs (macOS Finder open -R, Windows SHOpenFolderAndSelectItems) - FEITO em M1
- [ ] M5: Portar _is_safe_path + testes AppSec - FEITO em M1
- [x] M6: Configurar tauri.conf.json (recursos libpdfium + PP-OCR, .dmg + NSIS per-user) - libpdfium.dylib (aarch64-apple-darwin) adicionado ao bundle, build.rs copia recursos, tauri.conf.json configurado
- [x] M7: Testes e gate (macOS concluído; Windows via Agente Windows pendente) - cargo test, clippy --all-targets -- -D warnings, cargo deny check licenses: todos verdes

## Regras
- cargo test --workspace + cargo clippy --workspace --all-targets -- -D warnings
- cargo deny check licenses verde (zero GPL/AGPL)
- NAO alterar outras crates (tomus-pdf, tomus-ocr, tomus-core, tomus-storage, tomus-pipeline)
- NAO tocar em main/stage — tudo na branch v2-rust
- Reportar ao Chefe ao final de cada milestone

## Estado inicial
- Branch: v2-rust (commit 38fde4d)
- cargo-tauri 2.13.1 disponível
- apps/ nao existe
- Web em src/tomus/gui/web/ (index.html, style.css, app.js, qwebchannel.js, imagens)
