/* 原生内嵌像素舞台页引导脚本：复用 Web stage.js 与全部效果/Spine/Live2D/Shader 渲染器 */
(function () {
  'use strict';
  const ORIGIN_PROXY = '/__mw_proxy__';
  const origFetch = window.fetch.bind(window);
  // 把所有同源相对路径 API / 素材请求统一包装成普通 fetch（自定义协议 handler 已负责转发）
  function proxyUrl(u) {
    const s = String(u || '');
    if (s.startsWith('http://127.0.0.1:') || s.startsWith('http://localhost:')) {
      try { const url = new URL(s); return url.pathname + url.search; } catch (_) { return s; }
    }
    if (/^https?:/i.test(s) || /^data:/i.test(s) || /^blob:/i.test(s)) return s;
    if (s.startsWith('/')) return s;
    return s;
  }
  window.fetch = function (input, init) {
    if (typeof input === 'string') input = proxyUrl(input);
    return origFetch(input, init);
  };

  function fitCanvas() {
    const shell = document.getElementById('stageShell');
    if (!shell) return;
    const vw = window.innerWidth, vh = window.innerHeight;
    const ar = 16 / 9;
    let w = vw, h = w / ar;
    if (h > vh) { h = vh; w = h * ar; }
    shell.style.width = Math.round(w) + 'px';
    shell.style.height = Math.round(h) + 'px';
  }
  window.addEventListener('resize', fitCanvas);
  fitCanvas();

  window.__mwStageReady = false;
  window.__mwBootErr = '';
  window.addEventListener('error', e => { window.__mwBootErr = String(e.message || e); window.ipc && window.ipc.postMessage('boot-err:' + window.__mwBootErr); });
  window.addEventListener('unhandledrejection', e => { window.__mwBootErr = String(e.reason && (e.reason.stack || e.reason.message) || e.reason); window.ipc && window.ipc.postMessage('boot-err:' + window.__mwBootErr); });
  window.__mwLastSig = '';

  async function boot() {
    try {
      await MW.Rules.init(undefined, { origin: location.origin, allowMismatch: true });
    } catch (e) {
      try { await MW.Rules.init(undefined, { allowMismatch: true }); } catch (e2) { console.warn('Rules init warn', e2); }
    }
    // 初始化必要的状态字段
    Object.assign(MW.S, {
      doc: MW.S.doc || null,
      tl: MW.S.tl || null,
      summary: MW.S.summary || {},
      time: MW.S.time || 0,
      sound: false,
      tts: false,
      playing: false,
      mode: 'pro',
      selection: MW.S.selection || { line: 0 },
      view: MW.S.view || { zoom: 1 },
    });
    // 避免编辑器快捷键/UI 监听干扰
    MW.Stage.init();
    try { MW.Stage.setFullRes && MW.Stage.setFullRes(true); } catch (_) {}
    try { await document.fonts.load('28px "Source Han Sans CN"'); await document.fonts.ready; } catch (_) {}
    window.__mwStageReady = true;
    try { window.ipc && window.ipc.postMessage('mw-stage-ready'); } catch (_) {}
    document.body.dataset.stageReady = '1';
  }

  // Rust 调用入口：传入编译结果（raw tl）和工程 doc、帧号
  window.__mwApplyState = function (payload) {
    try {
      if (!window.__mwStageReady || !payload) return 'not-ready';
      const tl = payload.tl;
      const doc = payload.doc;
      const t = Number(payload.time || 0);
      const fps = Number(tl && tl.fps || payload.fps || 30) || 30;
      const sig = (payload.rev || 0) + ':' + (doc && doc.rgl ? doc.rgl.length : 0) + ':' + (doc && doc.rgl ? doc.rgl.charCodeAt(Math.max(0, doc.rgl.length - 1)) : 0) + ':' + Math.round(t * 100) / 100;
      const sameTl = window.MW.S.tl === tl && window.__mwLastDoc === doc;
      if (doc && (MW.S.doc !== doc)) {
        MW.S.doc = doc;
        if (MW.S.source) MW.S.source.path = payload.sourcePath || '';
      }
      if (tl && MW.S.tl !== tl) {
        MW.S.tl = tl;
        MW.S.summary = payload.summary || MW.S.summary || {};
        MW.emit('compiled', null);
      }
      MW.S.playing = !!payload.playing;
      if (payload.selection != null && MW.S.selection) MW.S.selection.line = Number(payload.selection) || 0;
      MW.S.time = t;
      if (MW.S.view) MW.S.view.zoom = 1;
      if (!sameTl) {
        try { MW.Stage.invalidate && MW.Stage.invalidate(); } catch (_) {}
      }
      MW.Stage.draw(t, !!payload.playing);
      window.__mwLastDoc = doc;
      window.__mwLastSig = sig;
      return 'ok';
    } catch (e) {
      return 'err:' + (e && e.message || e);
    }
  };

  boot();
})();

/* 像素舞台键盘事件回传宿主：鼠标点击舞台后按 Space/F/Esc/方向键/Ctrl+K 等仍由原生效台快捷键处理 */
(function () {
  const SEND_KEYS = new Set(['Space', 'Escape', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'KeyF', 'KeyG', 'KeyK', 'KeyZ', 'KeyE', 'KeyS', 'KeyV', 'KeyC', 'KeyQ', 'KeyA', 'KeyD', 'Delete', 'Enter', 'Tab', 'Digit1', 'Digit2', 'Digit3', 'Digit4', 'Digit5', 'Home', 'End']);
  function codeToEg(key, code) {
    if (key === ' ') return 'Space';
    const map = {
      Escape: 'Escape', ArrowLeft: 'ArrowLeft', ArrowRight: 'ArrowRight', ArrowUp: 'ArrowUp', ArrowDown: 'ArrowDown',
      Enter: 'Enter', Tab: 'Tab', Delete: 'Delete', Backspace: 'Backspace', Home: 'Home', End: 'End',
    };
    if (map[key]) return map[key];
    if (key && key.length === 1 && key >= 'a' && key <= 'z') return key.toUpperCase();
    if (key && key.length === 1 && key >= '0' && key <= '9') return 'Num' + key;
    return null;
  }
  window.addEventListener('keydown', function (ev) {
    if (ev.target && (ev.target.tagName === 'INPUT' || ev.target.tagName === 'TEXTAREA')) return;
    const en = codeToEg(ev.key, ev.code);
    const isShortcut = ev.ctrlKey || ev.metaKey || SEND_KEYS.has(ev.code) || ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Escape'].includes(ev.key);
    if (!en || !isShortcut || !window.ipc) return;
    if (ev.key === ' ' || ev.key.startsWith('Arrow') || ev.key === 'Tab') ev.preventDefault();
    const mods = (ev.ctrlKey ? 'c' : '') + (ev.shiftKey ? 's' : '') + (ev.altKey ? 'a' : '');
    window.ipc.postMessage('mwkey:' + mods + ':' + en);
  }, true);
})();
