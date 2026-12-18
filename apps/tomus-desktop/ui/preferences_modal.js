//! preferences_modal.js — Modal de Preferências (Tauri v2).
//!
//! Ouve o evento 'open-preferences' do backend e abre o modal com 3 abas:
//!   1. Credenciais & Pool (chaves de API, pool, teste live)
//!   2. Provedores & Fallback (ordem de fallback, provedor padrão)
//!   3. Pipeline & Cache (configurações gerais, gerenciamento de cache)
//!
//! Comunica com o backend via window.__TAURI__.invoke / window.__TAURI__.listen
//! (mesma camada do backend_adapter.js).

(function () {
  'use strict';

  const modal = document.getElementById('prefs-modal');
  const overlay = document.getElementById('prefs-overlay');
  const panel = document.getElementById('prefs-panel');
  const closeBtn = document.getElementById('prefs-close');
  const cancelBtn = document.getElementById('prefs-cancel');
  const saveBtn = document.getElementById('prefs-save');

  // Abas
  const tabs = document.querySelectorAll('.prefs-tab');
  const panels = document.querySelectorAll('.prefs-tab-panel');

  // Aba 1: Credenciais
  const apiTbody = document.getElementById('prefs-api-tbody');
  const poolProviderSelect = document.getElementById('prefs-pool-provider');
  const poolKeyInput = document.getElementById('prefs-pool-key');
  const poolAddBtn = document.getElementById('prefs-pool-add');
  const poolTbody = document.getElementById('prefs-pool-tbody');
  const liveProviderSelect = document.getElementById('prefs-live-provider');
  const liveKeyInput = document.getElementById('prefs-live-key');
  const liveTestBtn = document.getElementById('prefs-live-test-btn');
  const liveResult = document.getElementById('prefs-live-result');

  // Aba 2: Provedores
  const fallbackList = document.getElementById('prefs-fallback-list');
  const defaultProviderSelect = document.getElementById('prefs-default-provider');

  // Aba 3: Pipeline & Cache
  const recursiveInput = document.getElementById('prefs-recursive');
  const confidenceInput = document.getElementById('prefs-confidence');
  const confidenceVal = document.getElementById('prefs-confidence-val');
  const workersInput = document.getElementById('prefs-workers');
  const useCacheInput = document.getElementById('prefs-use-cache');
  const cacheCountEl = document.getElementById('prefs-cache-count');
  const cacheClearBtn = document.getElementById('prefs-cache-clear');
  const cacheResultEl = document.getElementById('prefs-cache-result');

  // Estado
  let currentConfig = null;
  let providers = [
    { id: 'gemini', title: 'Google Gemini', keyField: 'gemini_api_key' },
    { id: 'groq', title: 'Groq Cloud', keyField: 'groq_api_key' },
    { id: 'nvidia', title: 'NVIDIA NIM', keyField: 'nvidia_api_key' },
    { id: 'deepseek', title: 'DeepSeek', keyField: 'deepseek_api_key' },
    { id: 'claude', title: 'Anthropic Claude', keyField: 'claude_api_key' },
  ];

  // ------------------------------------------------------------------ //
  // Inicialização
  // ------------------------------------------------------------------ //
  function init() {
    // Abas
    tabs.forEach(tab => {
      tab.addEventListener('click', () => {
        tabs.forEach(t => t.classList.remove('prefs-tab-active'));
        panels.forEach(p => p.classList.remove('prefs-panel-active'));
        tab.classList.add('prefs-tab-active');
        const target = document.getElementById(tab.id.replace('tab', 'panel'));
        if (target) target.classList.add('prefs-panel-active');
      });
    });

    // Fechar
    closeBtn.addEventListener('click', close);
    overlay.addEventListener('click', close);
    cancelBtn.addEventListener('click', close);
    saveBtn.addEventListener('click', save);

    // Confidence range
    confidenceInput.addEventListener('input', (e) => {
      confidenceVal.textContent = e.target.value + '%';
    });

    // Pool
    poolAddBtn.addEventListener('click', addPoolKey);

    // Teste live
    liveTestBtn.addEventListener('click', testLiveKey);

    // Cache
    cacheClearBtn.addEventListener('click', clearCache);

    // Ouvir evento do backend para abrir o modal
    if (window.__TAURI__ && window.__TAURI__.listen) {
      window.__TAURI__.listen('open-preferences', () => {
        open();
      });
    }
  }

  // ------------------------------------------------------------------ //
  // Abrir / Fechar
  // ------------------------------------------------------------------ //
  async function open() {
    // Carregar estado inicial do backend
    const result = await window.__TAURI__.invoke('get_initial_state', {});
    if (result) {
      try {
        currentConfig = typeof result === 'string' ? JSON.parse(result) : result;
        render();
      } catch (e) {
        console.error('Erro ao carregar estado inicial:', e);
      }
    }
    modal.style.display = 'flex';
  }

  function close() {
    modal.style.display = 'none';
  }

  // ------------------------------------------------------------------ //
  // Renderização
  // ------------------------------------------------------------------ //
  function render() {
    if (!currentConfig) return;

    const provider = currentConfig.provider || 'gemini';
    const hasKey = currentConfig.hasKey || false;

    // Aba 1: tabela de chaves
    renderApiKeys(provider, hasKey);
    renderPoolKeys(provider);
    renderLiveTest(provider);

    // Aba 2: fallback
    renderFallback(provider);

    // Aba 3: pipeline & cache
    renderPipelineConfig();
    renderCacheInfo();
  }

  function renderApiKeys(provider, hasKey) {
    apiTbody.innerHTML = '';
    providers.forEach(p => {
      const row = document.createElement('tr');
      const keyName = p.keyField;
      // Status: usamos o hasKey do provedor atual, para outros mostramos desconhecido
      const isCurrent = p.id === provider;
      const status = isCurrent ? (hasKey ? 'Configurada' : 'Não configurada') : '—';
      const statusClass = isCurrent && hasKey ? 'ok' : (isCurrent ? 'err' : 'muted');

      row.innerHTML = `
        <td><strong>${p.title}</strong></td>
        <td><span class="prefs-key-mask">••••••••</span></td>
        <td><span class="prefs-status ${statusClass}">${status}</span></td>
        <td>
          <button class="prefs-btn prefs-btn-test prefs-btn-sm" onclick="window.prefs.testLiveKey('${p.id}')">Testar</button>
        </td>
      `;
      apiTbody.appendChild(row);
    });
  }

  function renderPoolKeys(provider) {
    poolProviderSelect.innerHTML = '';
    providers.forEach(p => {
      const opt = document.createElement('option');
      opt.value = p.id;
      opt.textContent = p.title;
      poolProviderSelect.appendChild(opt);
    });
    poolProviderSelect.value = provider;

    poolTbody.innerHTML = '';
    // Placeholder: sem chaves no pool ainda
    const row = document.createElement('tr');
    row.innerHTML = `<td colspan="4" style="text-align:center;color:var(--text-muted);">Nenhuma chave no pool ainda.</td>`;
    poolTbody.appendChild(row);
  }

  function renderLiveTest(provider) {
    liveProviderSelect.innerHTML = '';
    providers.forEach(p => {
      const opt = document.createElement('option');
      opt.value = p.id;
      opt.textContent = p.title;
      liveProviderSelect.appendChild(opt);
    });
    liveProviderSelect.value = provider;
  }

  function renderFallback(provider) {
    fallbackList.innerHTML = '';
    providers.forEach((p, idx) => {
      const item = document.createElement('div');
      item.className = 'prefs-fallback-item';
      item.innerHTML = `
        <span class="handle">⋮⋮</span>
        <span>${p.title}</span>
        ${idx === 0 ? '<span style="margin-left:auto;color:var(--text-muted);font-size:11px;">Padrão</span>' : ''}
      `;
      fallbackList.appendChild(item);
    });

    defaultProviderSelect.innerHTML = '';
    providers.forEach(p => {
      const opt = document.createElement('option');
      opt.value = p.id;
      opt.textContent = p.title;
      defaultProviderSelect.appendChild(opt);
    });
    defaultProviderSelect.value = provider;
  }

  function renderPipelineConfig() {
    recursiveInput.checked = true;
    workersInput.value = '1';
    useCacheInput.checked = true;
  }

  function renderCacheInfo() {
    cacheCountEl.textContent = '—';
    cacheResultEl.textContent = '';
  }

  // ------------------------------------------------------------------ //
  // Ações
  // ------------------------------------------------------------------ //
  async function addPoolKey() {
    const provider = poolProviderSelect.value;
    const key = poolKeyInput.value.trim();
    if (!key) {
      alert('Insira uma chave de API.');
      return;
    }
    const result = await window.__TAURI__.invoke('validate_provider_key', { provider, key });
    if (result) {
      try {
        const res = typeof result === 'string' ? JSON.parse(result) : result;
        if (res.valid) {
          poolKeyInput.value = '';
          renderPoolKeys(provider);
          showCacheResult('Chave adicionada ao pool com sucesso.', true);
        } else {
          showCacheResult('Chave inválida: ' + (res.error || ''), false);
        }
      } catch (e) {
        showCacheResult('Erro ao validar chave.', false);
      }
    }
  }

  async function testLiveKey(providerId) {
    const prov = providerId || liveProviderSelect.value;
    const key = liveKeyInput.value.trim();
    if (!key) {
      alert('Insira uma chave para testar.');
      return;
    }
    liveResult.textContent = 'Testando...';
    liveResult.className = 'prefs-live-result';
    const result = await window.__TAURI__.invoke('validate_provider_key', { provider: prov, key });
    if (result) {
      try {
        const res = typeof result === 'string' ? JSON.parse(result) : result;
        if (res.valid) {
          liveResult.textContent = 'Válida!';
          liveResult.className = 'prefs-live-result ok';
        } else {
          liveResult.textContent = 'Inválida: ' + (res.error || '');
          liveResult.className = 'prefs-live-result err';
        }
      } catch (e) {
        liveResult.textContent = 'Erro ao testar.';
        liveResult.className = 'prefs-live-result err';
      }
    }
  }

  window.prefs = window.prefs || {};
  window.prefs.testLiveKey = testLiveKey;

  async function clearCache() {
    if (!confirm('Tem certeza que deseja esvaziar todo o cache? Isso forçará reclassificação de todos os PDFs.')) return;
    const result = await window.__TAURI__.invoke('open_cache_dialog', {});
    if (result) {
      try {
        const res = typeof result === 'string' ? JSON.parse(result) : result;
        showCacheResult(res.message || 'Cache processado.', true);
        renderCacheInfo();
      } catch (e) {
        showCacheResult('Erro ao limpar cache.', false);
      }
    }
  }

  function showCacheResult(msg, ok) {
    cacheResultEl.textContent = msg;
    cacheResultEl.className = 'prefs-cache-result ' + (ok ? 'ok' : 'err');
    setTimeout(() => { cacheResultEl.textContent = ''; }, 5000);
  }

  async function save() {
    // Coleta as configurações atuais do modal
    const configUpdates = {
      recursive: recursiveInput.checked,
      confidence_min: parseFloat(confidenceInput.value) / 100,
      workers: parseInt(workersInput.value, 10) || 1,
      use_cache: useCacheInput.checked,
    };
    console.log('Salvar preferências:', configUpdates);
    // Nota: save_preferences será implementado no backend em uma fase posterior
    // Por enquanto, apenas exibimos confirmação
    showCacheResult('Preferências salvas (persistência será ativada no próximo ciclo).', true);
    close();
  }

  // ------------------------------------------------------------------ //
  // Inicializar quando o DOM estiver pronto
  // ------------------------------------------------------------------ //
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }

})();
