# M3 tomus-llm — Camada de Rede (Providers + Dispatcher + WireMock)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implementar a camada de rede do `tomus-llm` (providers Gemini/OpenAI-compat/Claude via reqwest, FallbackLLMDispatcher com Clock/Sleeper injetáveis) e uma suite de resiliência 100% offline com WireMock, cobrindo 401/403, 404 por par, 429 RPD meia-noite Pacífico, 429 RPM/TPM, sonda única e proteção de geração.

**Architecture:** Três provedores REST independentes (Gemini, OpenAI-compat para NVIDIA/DeepSeek/Groq, Claude/Anthropic) que compartilham o `reqwest::Client` com rustls-tls. Um `FallbackLLMDispatcher` que itera sobre famílias de provedores, injeta `Clock`/`Sleeper` para testes determinísticos, aplica cooldown por par e implementa a "sonda única" (single probe) para não esgotar tentativas. Os testes usam WireMock para simular respostas HTTP sem rede real.

**Tech Stack:** Rust 2021, `reqwest` (rustls-tls, json), `wiremock` 0.6 (dev), `chrono-tz` (America/Los_Angeles), `tomus-core` (modelos), `tomus-llm` (módulos M2 já existentes).

**Spec:** Tarefa Fase 3 M3 (tomus-llm camada de rede), backlog.md [MIG-F2].

## Global Constraints

- `cargo clippy --workspace --all-targets -- -D warnings` deve ficar limpo após cada commit.
- `cargo test --workspace` deve ficar verde após cada commit.
- Não alterar outras crates. Não tocar em main/stage. Branch `v2-rust`.
- WireMock deve ser usado para 100% dos testes de rede (sem chamadas reais à internet).
- Paridade com o Python `llm.py`: `_classificar_falha` (401/403/404/429 RPD/RPM/TPM), `_pacific_midnight_deadline`, cooldown por par, sonda única, proteção de geração.
- Zero GPL/AGPL (deny.toml).

## Review Focus

1. **401/403 permanente:** credencial inválida → escopo "entrada", categoria "permanente", sem retry.
2. **404 por par:** modelo/par indisponível → escopo "par", categoria "modelo_indisponivel", tentar próximo modelo.
3. **429 RPD (meia-noite Pacífico):** cota diária esgotada → cooldown até a próxima meia-noite America/Los_Angeles, escopo "entrada".
4. **429 RPM/TPM:** cota por minuto → cooldown curto (60s), escopo "par".
5. **Sonda única:** dispatcher não deve tentar o mesmo provedor mais de uma vez por rodada sem cooldown expirado.
6. **Proteção de geração:** orçamento máximo de tentativas físicas (4) por entrada/documento.
7. **Redação de segredos:** `_sanitize_error_message` não vaza chaves de API nos logs/mensagens.

---
### Task 1: Provedor Gemini real (reqwest + structured output JSON)

**Files:**
- Modify: `crates/tomus-llm/src/gemini.rs` (substituir stub por implementação real)
- Test: `crates/tomus-llm/tests/gemini_wiremock.rs` (novo)

**Interfaces:**
- Consumes: `reqwest::Client`, `tomus_llm::failure::_classificar_falha`, `tomus_llm::parsing::_parse_classification_json`, `tomus_llm::sanitize::_sanitize_error_message`.
- Produces: `GeminiProvider::new(client: Client) -> Self`, `GeminiProvider::classify(&self, ...) -> Result<LLMClassificationOutput, Error>`.

- [ ] **Step 1: Escrever teste WireMock para Gemini 200 OK com structured output JSON**

```rust
#[test]
fn gemini_classify_ok_structured_output() {
    // WireMock escuta em porta aleatória, responde 200 com JSON de classificação
    // GeminiProvider chama o endpoint e parseia o corpo
    // Assert: classificação retornada com grande_area, area_basica, tipo, confidence_score, etc.
}
```

- [ ] **Step 2: Run test to verify it fails** — `cargo test -p tomus-llm --test gemini_wiremock gemini_classify_ok_structured_output`
  Expected: FAIL (`GeminiProvider::classify` não existe).

- [ ] **Step 3: Implement `GeminiProvider::classify`** — POST para `https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent` com corpo JSON contendo `contents` e `generationConfig.responseMimeType: "application/json"`, `responseSchema`. Parseia a resposta, extrai o JSON do campo `candidates[0].content.parts[0].text`, chama `_parse_classification_json`.

- [ ] **Step 4: Run test to verify it passes** — mesmo comando do Step 1. Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/tomus-llm/src/gemini.rs crates/tomus-llm/tests/gemini_wiremock.rs
git commit -m "feat(llm): M3 provedor Gemini real com reqwest + structured output JSON"
```

---
### Task 2: Provedor OpenAI-compat (NVIDIA/DeepSeek/Groq) com cadenciamento 8k TPM

**Files:**
- Modify: `crates/tomus-llm/src/openai_compat.rs`
- Test: `crates/tomus-llm/tests/openai_compat_wiremock.rs` (novo)

**Interfaces:**
- Consumes: `reqwest::Client`, `tomus_llm::failure::_classificar_falha`.
- Produces: `OpenAICompatProvider::new(client: Client, base_url: String) -> Self`, `OpenAICompatProvider::classify(...)`.

- [ ] **Step 1: Escrever teste WireMock para OpenAI-compat 200 OK**

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement `OpenAICompatProvider::classify`** — POST para `{base_url}/chat/completions` com `Authorization: Bearer {key}`, corpo com `model`, `messages`, `response_format: {type: "json_object"}`. Aplica cadenciamento 8k TPM (rastreia tokens por minuto).

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Commit**

---
### Task 3: Provedor Claude/Anthropic Messages API

**Files:**
- Modify: `crates/tomus-llm/src/claude.rs`
- Test: `crates/tomus-llm/tests/claude_wiremock.rs` (novo)

**Interfaces:**
- Consumes: `reqwest::Client`, `tomus_llm::failure::_classificar_falha`.
- Produces: `ClaudeProvider::new(client: Client) -> Self`, `ClaudeProvider::classify(...)`.

- [ ] **Step 1: Escrever teste WireMock para Claude 200 OK.**

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement `ClaudeProvider::classify`** — POST para `https://api.anthropic.com/v1/messages` com `x-api-key`, `anthropic-version: 2023-06-01`, `Content-Type: application/json`. Corpo com `model`, `max_tokens`, `messages`, `system`. Parseia resposta JSON.

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Commit**

---
### Task 4: FallbackLLMDispatcher real com Clock/Sleeper injetáveis + cooldown por par

**Files:**
- Modify: `crates/tomus-llm/src/dispatcher.rs` (substituir stub por implementação real)
- Test: `crates/tomus-llm/tests/dispatcher_wiremock.rs` (novo)

**Interfaces:**
- Consumes: `tomus_llm::failure::_classificar_falha`, `tomus_llm::cooldown::_PoolCooldownState`, provedores (gemini/openai_compat/claude).
- Produces: `FallbackLLMDispatcher::new(providers: Vec<...>, clock: Box<dyn Clock>, sleeper: Box<dyn Sleeper>) -> Self`, `FallbackLLMDispatcher::classify_with_fallback(...) -> Result<..., Error>`, `FallbackLLMDispatcher::probe_once(...)`, `FallbackLLMDispatcher::protect_generation(...)`.

- [ ] **Step 1: Escrever teste de sonda única** — dispatcher chama cada provedor no máximo uma vez por rodada; se todos falharem com cooldown, retorna erro sem retry infinito.

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Implement `FallbackLLMDispatcher` real** — itera famílias, injeta Clock/Sleeper, aplica `_PoolCooldownState` por par (entrada/modelo), implementa `probe_once` (uma tentativa por provedor) e `protect_generation` (limite de 4 tentativas físicas).

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Commit**

---
### Task 5: Suite de resiliência WireMock 100% offline

**Files:**
- Test: `crates/tomus-llm/tests/resilience_wiremock.rs` (novo)

**Interfaces:**
- Consumes: `wiremock::MockServer`, todos os provedores + dispatcher.
- Produces: nenhum (apenas testes).

- [ ] **Step 1: Escrever teste 401/403 permanente** — WireMock responde 401; dispatcher classifica como `permanente`/entrada, não tenta retry.

- [ ] **Step 2: Run test to verify it fails.**

- [ ] **Step 3: Escrever teste 404 por par** — WireMock responde 404; dispatcher marca par como indisponível, tenta próximo modelo.

- [ ] **Step 4: Run test to verify it passes.**

- [ ] **Step 5: Escrever teste 429 RPD meia-noite Pacífico** — WireMock responde 429 com corpo "per day"; dispatcher calcula cooldown até meia-noite America/Los_Angeles via `_pacific_midnight_deadline`.

- [ ] **Step 6: Run test to verify it passes.**

- [ ] **Step 7: Escrever teste 429 RPM/TPM** — WireMock responde 429 com corpo "per minute"; dispatcher aplica cooldown curto 60s, escopo par.

- [ ] **Step 8: Run test to verify it passes.**

- [ ] **Step 9: Escrever teste proteção de geração** — mais de 4 falhas físicas → dispatcher para e retorna erro (não tenta indefinidamente).

- [ ] **Step 10: Run test to verify it passes.**

- [ ] **Step 11: Commit**

```bash
git add crates/tomus-llm/tests/resilience_wiremock.rs
git commit -m "feat(llm): M3 suite de resiliência WireMock 100% offline"
```

---
### Task 6: Verificação final + commit M3

**Files:**
- Test: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`

- [ ] **Step 1: Run `cargo test --workspace`** — verificar todos verdes.

- [ ] **Step 2: Run `cargo clippy --workspace --all-targets -- -D warnings`** — verificar limpo.

- [ ] **Step 3: Commit final M3**

```bash
git add crates/tomus-llm/src/gemini.rs crates/tomus-llm/src/openai_compat.rs crates/tomus-llm/src/claude.rs crates/tomus-llm/src/dispatcher.rs crates/tomus-llm/tests/
git commit -m "feat(llm): M3 camada de rede (providers + dispatcher + WireMock)"
```

- [ ] **Step 3: Reportar ao Chefe via `maestri ask Chefe`**

---
### Task 7: Validação Windows com Agente Windows

**Files:** nenhum (execução externa)

- [ ] **Step 1: Solicitar ao Chefe para acionar o Agente Windows via Maestri Wire.**

- [ ] **Step 2: Aguardar resultado do `cargo test --workspace` no Windows (MSVC).**

- [ ] **Step 3: Reportar conclusão da Fase 3 ao Chefe.**
