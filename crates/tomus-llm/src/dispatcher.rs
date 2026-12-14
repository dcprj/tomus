//! FallbackLLMDispatcher com Clock/Sleeper injetáveis.
//! Porte de `src/tomus/core/llm.py` (FallbackLLMDispatcher) para Rust.
//! M2: stub puro (sem rede). A camada de rede fica para o M3.

use std::time::Duration;

/// Relógio injetável para testes.
pub trait Clock {
    fn now(&self) -> std::time::SystemTime;
}

/// Durmidor injetável para testes.
pub trait Sleeper {
    fn sleep(&self, dur: Duration);
}

/// Dispatcher de fallback com múltiplas famílias de provedores.
pub struct FallbackLLMDispatcher {
    _familias: Vec<String>,
}

impl FallbackLLMDispatcher {
    pub fn new() -> Self {
        Self { _familias: Vec::new() }
    }
}

impl Default for FallbackLLMDispatcher {
    fn default() -> Self {
        Self::new()
    }
}
