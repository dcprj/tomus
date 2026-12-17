//! backend_adapter.js — Ponte entre o frontend Web (app.js) e o backend Tauri (Rust).
//!
//! Mapeia os 24 pontos de `window.backend` do QWebChannel (Python) para
//! `invoke()` (comandos) e `listen()` (eventos) do Tauri v2.
//!
//! Carregar ANTES do app.js. Substitui a inicialização QWebChannel.
//!
//! Uso:
//!   <script src="backend_adapter.js"></script>
//!   <script src="app.js"></script>
//!
//! O app.js chama initWebChannel() que agora usa este adapter.

(function () {
  'use strict';

  // ------------------------------------------------------------------ //
  // Utilitário: invocar comando do backend Tauri
  // ------------------------------------------------------------------ //
  async function invokeCommand(commandName, payload) {
    if (typeof window.__TAURI__ === 'undefined' || !window.__TAURI__.invoke) {
      console.warn(`Tauri invoke não disponível — comando ${commandName} ignorado`);
      return null;
    }
    try {
      return await window.__TAURI__.invoke(commandName, payload);
    } catch (e) {
      console.error(`Erro ao invocar ${commandName}:`, e);
      throw e;
    }
  }

  // ------------------------------------------------------------------ //
  // Utilitário: escutar evento do backend Tauri
  // ------------------------------------------------------------------ //
  function listenEvent(eventName, callback) {
    if (typeof window.__TAURI__ === 'undefined' || !window.__TAURI__.listen) {
      console.warn(`Tauri listen não disponível — evento ${eventName} ignorado`);
      return () => {}; // unsubscribe no-op
    }
    return window.__TAURI__.listen(eventName, (event) => {
      callback(event.payload);
    });
  }

  // ------------------------------------------------------------------ //
  // Construir o objeto window.backend com a mesma interface do QWebChannel
  // ------------------------------------------------------------------ //
  const backend = {};

  // ----- Comandos que retornam Promise (JSON string) -----

  backend.getProviderKeyStatus = function (provider) {
    return invokeCommand('get_provider_key_status', { provider });
  };

  backend.checkProviderKey = function (provider) {
    return invokeCommand('check_provider_key', { provider });
  };

  backend.getInitialState = function () {
    return invokeCommand('get_initial_state', {});
  };

  backend.browseSource = function () {
    return invokeCommand('browse_source', {});
  };

  backend.browseTarget = function () {
    return invokeCommand('browse_target', {});
  };

  backend.startOrganize = function (paramsJson) {
    return invokeCommand('start_organize', { params_json: paramsJson });
  };

  backend.cancelPipeline = function () {
    return invokeCommand('cancel_pipeline', {});
  };

  backend.openPdf = function (path) {
    return invokeCommand('open_pdf', { path });
  };

  backend.validateProviderKey = function (provider, key) {
    return invokeCommand('validate_provider_key', { provider, key });
  };

  backend.revealPath = function (path) {
    return invokeCommand('reveal_path', { path });
  };

  backend.copyToClipboard = function (text) {
    return invokeCommand('copy_to_clipboard', { text });
  };

  backend.openExternalUrl = function (url) {
    return invokeCommand('open_external_url', { url });
  };

  backend.approveManualTriage = function (triageJson) {
    return invokeCommand('approve_manual_triage', { triage_json: triageJson });
  };

  backend.undoManualTriage = function () {
    return invokeCommand('undo_manual_triage', {});
  };

  backend.listManualReviewItems = function () {
    return invokeCommand('list_manual_review_items', {});
  };

  backend.promoteFromManualReview = function (promoJson) {
    return invokeCommand('promote_from_manual_review', { promo_json: promoJson });
  };

  backend.auditLibrary = function () {
    return invokeCommand('audit_library', {});
  };

  backend.recolocarNaFila = function (sourcePath) {
    return invokeCommand('recolocar_na_fila', { source_path: sourcePath });
  };

  backend.confirmarIntegridade = function (itemCaminhoRel, usuarioResponsavel) {
    return invokeCommand('confirmar_integridade', {
      item_caminho_rel: itemCaminhoRel,
      usuario_responsavel: usuarioResponsavel,
    });
  };

  backend.openPreferences = function () {
    return invokeCommand('open_preferences', {});
  };

  backend.openCacheDialog = function () {
    return invokeCommand('open_cache_dialog', {});
  };

  // ----- Sinais/Eventos (expostos com método .connect(callback)) -----

  function makeEvent(eventName) {
    return {
      connect: function (callback) {
        return listenEvent(eventName, callback);
      },
    };
  }

  backend.pipelineEvent = makeEvent('pipeline-event');
  backend.pipelineFinished = makeEvent('pipeline-finished');
  backend.sourceChanged = makeEvent('source-changed');
  backend.targetChanged = makeEvent('target-changed');
  backend.keyStatusChanged = makeEvent('key-status-changed');

  // ----- Expor no window -----

  window.backend = backend;

  // ----- Inicialização automática -----

  // Disponibilizar uma função initWebChannel compatível com o app.js
  window.initWebChannel = function () {
    console.log('Tauri backend adapter conectado!');
    // O backend já está disponível via window.backend
    // Ouvir eventos do backend e disparar callbacks correspondentes no app.js
    // (os eventos são ouvidos via listen acima; o app.js chama .connect())
  };

})();
