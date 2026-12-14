//! Estado compartilhado de cooldown por par.
//! Porte de `src/tomus/core/llm.py` (_PoolCooldownState, _deduplicar_chaves).

use std::collections::HashMap;
use std::sync::Mutex;

/// Estado compartilhado de cooldown.
#[derive(Default)]
pub struct _PoolCooldownState {
    pub chaves: Mutex<HashMap<String, f64>>,
}

/// Deduplicar chaves de cooldown.
pub fn _deduplicar_chaves(chaves: &[String]) -> Vec<String> {
    let mut visto: HashMap<&str, bool> = HashMap::new();
    let mut resultado = Vec::new();
    for chave in chaves {
        if !visto.contains_key(chave.as_str()) {
            visto.insert(chave.as_str(), true);
            resultado.push(chave.clone());
        }
    }
    resultado
}
