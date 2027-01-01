/* 回声工坊：M · 检查更新（非模态浮窗）
 * 只在 Tauri 桌面宿主启用；浏览器预览静默跳过。
 * 依赖宿主命令：update_check / update_install / update_quit / update_state。
 */
(() => {
  'use strict';
  const MW = (window.MW = window.MW || {});
  const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  const isTauri = () => !!(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke)
    || !!window.__TAURI_INVOKE__;
  const invoke = (cmd, args) => {
    if (window.__TAURI_INVOKE__) return window.__TAURI_INVOKE__(cmd, args || {});
    if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke)
      return window.__TAURI__.core.invoke(cmd, args || {});
    return Promise.reject(new Error('非桌面环境'));
  };

  let root = null;
  let busy = false;
  let checking = false;
  function host() {
    if (!root) {
      root = document.createElement('div');
      root.id = 'updateRoot';
      root.className = 'update-root';
      document.body.appendChild(root);
    }
    return root;
  }

  function close() { if (root) { root.replaceChildren(); } }

  function fmtSize(n) {
    if (!n || n <= 0) return '';
    return n >= 1024 * 1024 ? (n / 1024 / 1024).toFixed(1) + ' MB' : Math.max(1, Math.round(n / 1024)) + ' KB';
  }

  /** 弹非模态小浮窗：发现新版本，用户可下载或稍后。 */
  function show(info) {
    const el = host();
    const patch = info.assetKind === 'patch';
    const kind = patch ? '有可用更新' : '需要完整包';
    const size = info.assetSize ? ` · ${fmtSize(info.assetSize)}` : '';
    el.innerHTML = `<div class="update-card" role="status">
      <div class="uc-ico"><svg><use href="#i-sparkle"/></svg></div>
      <div class="uc-body">
        <div class="uc-t">${kind} · ${esc(info.latest)}</div>
        <div class="uc-d">当前 ${esc(info.current)}${size} · 更新后重启${info.notes ? ' · ' + esc(info.notes.slice(0, 40)) : ''}</div>
      </div>
      <div class="uc-act">
        <button class="btn small ghost" data-act="later">稍后</button>
        <button class="btn small primary" data-act="install" ${info.available ? '' : 'disabled'}>${info.available ? (patch ? '下载补丁' : '下载完整包') : '暂无对应安装包'}</button>
      </div>
    </div>`;
    el.querySelector('[data-act="later"]').onclick = () => {
      try { localStorage.setItem('mw.update.skipped', info.latest); } catch (_) {}
      close();
    };
    el.querySelector('[data-act="install"]').onclick = () => doInstall(info);
  }

  function needsSave() {
    return MW.hasUnsavedDocChanges?.() || MW.Composer?.unsaved || MW.BattleWorkspace?.unsaved;
  }

  async function doInstall(info) {
    if (busy) return;
    if (needsSave()) {
      MW.toast?.('请先保存工程和演出草稿，再点更新。', 'warn');
      return;
    }
    busy = true;
    const el = host();
    el.innerHTML = `<div class="update-card busy" role="status">
      <div class="uc-ico"><svg><use href="#i-sparkle"/></svg></div>
      <div class="uc-body">
        <div class="uc-t">正在下载 ${esc(info.latest)}…</div>
        <div class="uc-d">下载并校验完成后，程序会自动重启并替换为新版本</div>
      </div>
    </div>`;
    try {
      const msg = await invoke('update_install', { ticket: info.ticket });
      const cancel = !!needsSave();
      if (cancel) {
        await invoke('update_quit', { cancel: true });
        throw new Error('下载时有新的改动，已取消重启。请保存后重新检查更新。');
      }
      el.querySelector('.uc-d').textContent = (msg || '准备完成') + '，即将重启…';
      await invoke('update_quit', { cancel: false });
    } catch (e) {
      busy = false;
      el.innerHTML = `<div class="update-card err" role="alert">
        <div class="uc-ico"><svg><use href="#i-terminal"/></svg></div>
        <div class="uc-body"><div class="uc-t">更新失败</div><div class="uc-d">${esc(e && e.message ? e.message : e)}</div></div>
        <div class="uc-act">
          <button class="btn small primary" data-act="retry">重新检查</button>
          <button class="btn small ghost" data-act="close">关闭</button>
        </div>
      </div>`;
      el.querySelector('[data-act="close"]').onclick = close;
      el.querySelector('[data-act="retry"]').onclick = () => { close(); check({ manual: true }); };
    }
  }

  /**
   * 检查更新。manual=true 时无论是否跳过都弹窗并反馈结果；静默检查会尊重"稍后"。
   * 失败时绝不锁定状态，用户再次点击「检查更新 / 重新检查」即可重新发起检查。
   */
  async function check(opts = {}) {
    if (busy || checking) return null;
    const manual = !!opts.manual;
    if (!isTauri()) {
      if (manual && MW.toast) MW.toast('检查更新只在桌面版可用', 'warn');
      return { error: '检查更新只在桌面版可用', hasUpdate: false, retryable: false };
    }
    checking = true;
    let info;
    try {
      info = await invoke('update_check');
    } catch (e) {
      const msg = e && e.message ? e.message : String(e);
      if (manual && MW.toast) MW.toast('检查更新失败：' + msg + '，可再次点击重新检查', 'err');
      return { error: msg, hasUpdate: false, retryable: true };
    } finally {
      checking = false;
    }
    // Rust UpdateInfo 序列化为 camelCase，兼容旧的下划线字段。
    if (!(info?.hasUpdate ?? info?.has_update)) {
      if (manual && MW.toast) {
        MW.toast(info && info.error ? '检查更新：' + info.error + '（可再次点击重新检查）' : '已是最新版本', info && info.error ? 'err' : 'ok');
      }
      return info ? { ...info, retryable: !!info.error } : { hasUpdate: false, error: '未收到更新信息', retryable: true };
    }
    if (!manual) {
      let skipped = '';
      try { skipped = localStorage.getItem('mw.update.skipped') || ''; } catch (_) {}
      if (skipped === info.latest) return info; // 用户点过"稍后"，本次不再打扰
    }
    if (!busy) show(info);
    return info;
  }

  async function state() {
    if (!isTauri()) return null;
    try { return await invoke('update_state'); } catch (_) { return null; }
  }

  MW.Updater = { check, close, isTauri, state };
})();
