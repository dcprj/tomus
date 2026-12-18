//! FallbackLLMDispatcher com Clock/Sleeper injetáveis.
//! Porte de `src/tomus/core/llm.py` (FallbackLLMDispatcher) para Rust.
//! M3: implementação real com cooldown por par, sonda única e proteção de geração.

use std::time::Duration;

use crate::cooldown::_PoolCooldownState;
use crate::failure::_FailureDecision;
use crate::gemini::LlmError;
use tomus_core::models::LlmClassificationOutput;

/// Relógio injetável para testes determinísticos.
pub trait Clock: Send + Sync {
    fn now(&self) -> std::time::SystemTime;
}

/// Durmidor injetável para testes determinísticos.
pub trait Sleeper: Send + Sync {
    fn sleep(&self, dur: Duration);
}

/// Resultado de uma tentativa de classificação.
#[derive(Debug, Clone)]
pub enum ClassifyOutcome {
    /// Classificação bem-sucedida.
    Success(Box<LlmClassificationOutput>),
    /// Falha estruturada (não tentar retry neste provedor).
    Failure(_FailureDecision),
}

/// Tipo de função de classificação assíncrona (closure boxada).
///
/// Espelha a assinatura de `GeminiProvider::classify`,
/// `OpenAICompatProvider::classify`, `ClaudeProvider::classify`.
pub type ClassifyFn = Box<
    dyn for<'a> Fn(&'a str, &'a str) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<LlmClassificationOutput, LlmError>> + Send + 'a>>
        + Send
        + Sync,
>;

/// Dispatcher de fallback com múltiplas famílias de provedores.
///
/// Implementa:
/// - Iteração sobre provedores com fallback.
/// - Cooldown por par (entrada/modelo) via _PoolCooldownState.
/// - Sonda única: cada provedor é chamado no máximo uma vez por rodada.
/// - Proteção de geração: orçamento máximo de 4 tentativas físicas.
/// - Clock/Sleeper injetáveis para testes determinísticos.
pub struct FallbackLLMDispatcher {
    /// Lista de (nome_provedor, função de classificação).
    provedores: Vec<(String, ClassifyFn)>,
    clock: Box<dyn Clock>,
    #[allow(dead_code)]
    sleeper: Box<dyn Sleeper>,
    cooldown: _PoolCooldownState,
    max_tentativas_fisicas: usize,
}

impl FallbackLLMDispatcher {
    /// Cria um novo dispatcher com os provedores, clock e sleeper informados.
    pub fn new(
        provedores: Vec<(String, ClassifyFn)>,
        clock: Box<dyn Clock>,
        sleeper: Box<dyn Sleeper>,
    ) -> Self {
        Self {
            provedores,
            clock,
            sleeper,
            cooldown: _PoolCooldownState::default(),
            max_tentativas_fisicas: 4,
        }
    }

    /// Classificar com fallback entre provedores.
    ///
    /// Retorna a primeira classificação bem-sucedida ou o último erro estruturado.
    pub async fn classificar_com_fallback(
        &mut self,
        texto_amostrado: &str,
        prompt_sistema: &str,
        id_entrada: &str,
    ) -> Result<LlmClassificationOutput, LlmError> {
        let mut tentativas_fisicas = 0usize;
        let mut ultimo_erro: Option<LlmError> = None;

        for (nome_provedor, fn_classificar) in &self.provedores {
            if tentativas_fisicas >= self.max_tentativas_fisicas {
                break;
            }

            // Chave de cooldown por par (entrada + provedor).
            let chave_cooldown = format!("{id_entrada}::{nome_provedor}");

            // Verificar se o par está em cooldown.
            if self.esta_em_cooldown(&chave_cooldown) {
                continue;
            }

            tentativas_fisicas += 1;

            match fn_classificar(texto_amostrado, prompt_sistema).await {
                Ok(saida) => return Ok(saida),
                Err(LlmError::Classify(decisao)) => {
                    ultimo_erro = Some(LlmError::Classify(decisao.clone()));
                    // Registrar cooldown com base na decisão de falha.
                    self.registrar_cooldown(&chave_cooldown, &decisao);
                    continue;
                }
                Err(e) => {
                    ultimo_erro = Some(e);
                    continue;
                }
            }
        }

        Err(ultimo_erro.unwrap_or_else(|| {
            LlmError::Transport("todos os provedores esgotados sem sucesso".to_string())
        }))
    }

    /// Sonda única: verificar se um provedor específico está disponível sem
    /// consumir orçamento de geração.
    pub async fn probe_once(
        &mut self,
        indice_provedor: usize,
        id_entrada: &str,
        texto_amostrado: &str,
        prompt_sistema: &str,
    ) -> Result<LlmClassificationOutput, LlmError> {
        if indice_provedor >= self.provedores.len() {
            return Err(LlmError::InvalidResponse("índice de provedor inválido".to_string()));
        }

        let (nome_provedor, fn_classificar) = &self.provedores[indice_provedor];
        let chave_cooldown = format!("{id_entrada}::{nome_provedor}");

        if self.esta_em_cooldown(&chave_cooldown) {
            return Err(LlmError::Transport("provedor em cooldown".to_string()));
        }

        fn_classificar(texto_amostrado, prompt_sistema).await
    }

    /// Proteger a geração: limitar o número de tentativas físicas.
    pub fn tentativas_restantes(&self, usadas: usize) -> usize {
        self.max_tentativas_fisicas.saturating_sub(usadas)
    }

    fn esta_em_cooldown(&self, chave: &str) -> bool {
        self.cooldown.chaves.lock().unwrap().contains_key(chave)
    }

    fn registrar_cooldown(&self, chave: &str, decisao: &_FailureDecision) {
        let mut chaves = self.cooldown.chaves.lock().unwrap();
        let agora = self
            .clock
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| LlmError::Transport("relógio inválido".to_string()))
            .unwrap_or(std::time::Duration::ZERO)
            .as_secs_f64();

        let tempo_liberacao = match decisao.retry_after {
            Some(segundos) => agora + segundos,
            None => match decisao.categoria.as_str() {
                "cooldown_diario" => agora + 24.0 * 60.0 * 60.0,
                "cooldown_curto" => agora + 60.0,
                "transitorio" => agora + 2.0,
                _ => agora + 60.0,
            },
        };

        chaves.insert(chave.to_string(), tempo_liberacao);
    }
}

impl Default for FallbackLLMDispatcher {
    fn default() -> Self {
        Self::new(Vec::new(), Box::new(RelogioSistema), Box::new(DurmidorSistema))
    }
}

/// Relógio do sistema (uso em produção).
struct RelogioSistema;
impl Clock for RelogioSistema {
    fn now(&self) -> std::time::SystemTime {
        std::time::SystemTime::now()
    }
}

/// Durmidor do sistema (uso em produção).
struct DurmidorSistema;
impl Sleeper for DurmidorSistema {
    fn sleep(&self, dur: Duration) {
        std::thread::sleep(dur);
    }
}

/// Relógio falso para testes determinísticos.
pub struct RelogioFalso {
    pub agora: std::sync::Mutex<std::time::SystemTime>,
}

impl RelogioFalso {
    pub fn novo(agora: std::time::SystemTime) -> Self {
        Self {
            agora: std::sync::Mutex::new(agora),
        }
    }

    pub fn avançar(&self, dur: Duration) {
        *self.agora.lock().unwrap() += dur;
    }
}

impl Clock for RelogioFalso {
    fn now(&self) -> std::time::SystemTime {
        *self.agora.lock().unwrap()
    }
}

/// Durmidor falso para testes (não dorme de verdade).
pub struct DurmidorFalso;

impl Sleeper for DurmidorFalso {
    fn sleep(&self, _dur: Duration) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dispatcher_padrao() {
        let d = FallbackLLMDispatcher::default();
        assert_eq!(d.provedores.len(), 0);
        assert_eq!(d.tentativas_restantes(0), 4);
        assert_eq!(d.tentativas_restantes(3), 1);
        assert_eq!(d.tentativas_restantes(4), 0);
    }

    #[test]
    fn test_cooldown_registro_e_verificacao() {
        let d = FallbackLLMDispatcher::default();
        let chave = "entrada1::gemini".to_string();

        assert!(!d.esta_em_cooldown(&chave));

        let decisao = _FailureDecision {
            categoria: "cooldown_curto".to_string(),
            escopo: "par".to_string(),
            status: Some(429),
            retry_after: Some(60.0),
            motivo: "teste".to_string(),
        };
        d.registrar_cooldown(&chave, &decisao);

        assert!(d.esta_em_cooldown(&chave));
    }
}
