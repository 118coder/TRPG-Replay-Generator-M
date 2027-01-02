/* Layer: feature (core)
 * Responsibility: Native in-app modal dialogs (`confirm`, `prompt`, `alert`, `pickFiles`, etc.) replacing browser popups in Tauri.
 * Depends on: window.MW, DOM.
 * Exposes: MW.Features.Core.createNativeDialogs(MW) -> nativeDialog object (assigned to MW.native).
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Core = MW.Features.Core || {};

  function createNativeDialogs(MW) {
  return (() => {
    const esc = MW.esc || MW.Shared.esc;
    let root = null;
    function host() {
      if (!root) { root = document.createElement('div'); root.id = 'nativeDialogRoot'; document.body.appendChild(root); }
      return root;
    }
    let openCount = 0;
    let queue = Promise.resolve();
    function show(opts) {
      const task = queue.then(() => showOne(opts));
      queue = task.catch(() => {});
      return task;
    }
    function showOne({ title = '回声工坊：M', message = '', defaultValue = null, kind = 'confirm', canOverwrite = false }) {
      return new Promise((resolve) => {
        const root = host();
        const promptMode = kind === 'prompt';
        const conflict = kind === 'projectConflict';
        const prevFocus = document.activeElement;
        let done = false;
        const finish = (value) => {
          if (done) return; done = true; openCount = Math.max(0, openCount - 1);
          root.innerHTML = '';
          document.removeEventListener('keydown', onKey, true);
          if (prevFocus && prevFocus !== document.body && document.contains(prevFocus) && prevFocus.getClientRects?.().length) {
            try { prevFocus.focus({ preventScroll: true }); } catch (_) {}
          }
          resolve(value);
        };
        root.innerHTML = `<div class="native-dialog" role="alertdialog" aria-modal="true" aria-label="${esc(title)}" data-modal-overlay="1">
          <div class="nd-mask"></div>
          <div class="nd-box${conflict ? ' nd-project-conflict' : ''}">
            <div class="nd-title">${esc(title)}</div>
            <div class="nd-msg">${esc(message).replace(/\n/g, '<br>')}</div>
            ${promptMode ? `<input class="input nd-input" id="ndInput" value="${esc(defaultValue == null ? '' : defaultValue)}">` : ''}
            <div class="nd-foot">
              <button class="btn ghost" data-r="0">取消</button>
              ${conflict ? `<button class="btn" data-r="overwrite" ${canOverwrite ? '' : 'disabled'}>覆盖原工程</button>
              <button class="btn primary" data-r="copy">保存为副本</button>` : '<button class="btn primary" data-r="1">确定</button>'}
            </div>
          </div>
        </div>`;
        openCount++;
        const mask = root.querySelector('.nd-mask');
        if (mask) mask.onclick = () => finish(promptMode ? null : false);
        const box = root.querySelector('.nd-box');
        box.querySelectorAll('[data-r]').forEach((b) => b.onclick = () => {
          if (conflict) return finish(b.dataset.r === '0' ? null : b.dataset.r);
          const ok = b.dataset.r === '1';
          if (!ok) return finish(promptMode ? null : false);
          if (promptMode) { const v = root.querySelector('#ndInput').value; finish(v); }
          else finish(true);
        });
        const onKey = (e) => {
          if (e.isComposing || e.keyCode === 229) return;
          if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); finish(promptMode ? null : false); return; }
          if (e.key === 'Tab') {
            const list = Array.from(box.querySelectorAll('input, button')).filter((el) => !el.disabled);
            if (!list.length) return;
            const i = list.indexOf(document.activeElement);
            e.preventDefault(); e.stopPropagation();
            if (i < 0) (e.shiftKey ? list[list.length - 1] : list[0]).focus();
            else list[(i + (e.shiftKey ? -1 : 1) + list.length) % list.length].focus();
            return;
          }
          if (e.key === 'Enter') {
            // 若焦点在某个按钮上，让按钮自身 click 生效（避免在「取消」按钮按回车却误确认）
            if (e.target && e.target.closest && e.target.closest('button[data-r]')) return;
            e.preventDefault(); e.stopPropagation();
            if (conflict) finish('copy');
            else if (promptMode) finish(root.querySelector('#ndInput').value); else finish(true);
          }
        };
        document.addEventListener('keydown', onKey, true);
        const focus = () => { if (done) return; const el = box.querySelector(promptMode ? '#ndInput' : '.btn.primary'); el?.focus(); el?.select?.(); };
        if (conflict) focus(); else setTimeout(focus, 40);
      });
    }
    const hasTauri = () => !!(window.__TAURI_INVOKE__ || window.__TAURI_INTERNALS__?.invoke || window.__TAURI__?.core?.invoke);
    const invoke = (cmd, args) => {
      const a = args || {};
      if (window.__TAURI_INVOKE__) return window.__TAURI_INVOKE__(cmd, a);
      if (window.__TAURI_INTERNALS__?.invoke) return window.__TAURI_INTERNALS__.invoke(cmd, a);
      return window.__TAURI__.core.invoke(cmd, a);
    };
    const FILTERS = {
      image: '图片文件 (*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp)|*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp|所有文件 (*.*)|*.*',
      audio: '音频文件 (*.mp3;*.wav;*.flac;*.ogg;*.m4a;*.m4b;*.aac;*.opus;*.wma;*.aiff;*.aif)|*.mp3;*.wav;*.flac;*.ogg;*.m4a;*.m4b;*.aac;*.opus;*.wma;*.aiff;*.aif|所有文件 (*.*)|*.*',
      font: '字体文件 (*.ttf;*.otf;*.ttc)|*.ttf;*.otf;*.ttc|所有文件 (*.*)|*.*',
      any: '所有文件 (*.*)|*.*',
    };
    const TITLES = { image: '选择图片', audio: '选择音频', font: '选择字体', any: '选择文件' };
    /** 系统原生选择框（桌面版优先进程内 Tauri 对话框，毫秒级；浏览器版回退同源 /api/dialog/pick）。 */
    async function pickNativeFiles(k, multiple, { title, filter, initialDir, defaultName }) {
      let tauriErr = null;
      let serverErr = null;
      if (hasTauri()) {
        try {
          const paths = await invoke('pick_files', {
            kind: k, multiple, title, filter,
            initialDir: initialDir || '', defaultName: defaultName || '',
          });
          if (Array.isArray(paths)) return paths;
        } catch (e) { tauriErr = e; }
      }
      if (MW.api?.dialogPick) {
        try {
          const r = await MW.api.dialogPick({ kind: multiple ? 'files' : 'open', title, filter, initialDir });
          if (r && !r.cancelled) return (Array.isArray(r.paths) && r.paths.length ? r.paths : (r.path ? [r.path] : []));
          return [];
        } catch (e) { serverErr = e; }
      }
      if (tauriErr) throw new Error((tauriErr && tauriErr.message) || (serverErr && serverErr.message) || '无法打开系统文件选择框');
      if (serverErr) throw serverErr;
      return [];
    }
    return {
      projectConflict: (message, canOverwrite) => show({ message, title: '已有同名工程', kind: 'projectConflict', canOverwrite }),
      confirm: (message, title) => show({ message, title: title || '确认', kind: 'confirm' }),
      prompt: (message, defaultValue, title) => show({ message, defaultValue, title: title || '输入', kind: 'prompt' }),
      alert: (message, title) => show({ message, title: title || '提示', kind: 'confirm' }).then(() => undefined),
      /**
       * 选择本机文件。返回路径数组；取消返回 []。
       * 默认打开内置素材资源管理器（前端模态 + 本地目录接口，零进程启动、秒开，可按素材类型过滤/预览/多选）；
       * 传 `{native: true}` 或内置不可用时走系统原生选择框（桌面版为进程内 Tauri 对话框，不再是 PowerShell 冷启动）。
       */
      pickFiles: async (kind = 'any', multiple = true, opts = {}) => {
        const k = ['image', 'audio', 'font'].includes(kind) ? kind : 'any';
        const title = opts.title || TITLES[k];
        const filter = opts.filter || FILTERS[k];
        const initialDir = opts.initialDir || '';
        if (!opts.native && MW.FileExplorer && typeof MW.FileExplorer.pickFiles === 'function') {
          try {
            const paths = await MW.FileExplorer.pickFiles({ kind: k, multiple, title, filter, initialDir });
            return Array.isArray(paths) ? paths : [];
          } catch (e) {
            if (opts.strictBuiltin) throw e;
            console.warn('[FileExplorer] 内置资源管理器打开失败，回退系统选择框：', e);
          }
        }
        return await pickNativeFiles(k, multiple, { title, filter, initialDir, defaultName: opts.defaultName || '' });
      },
      pickFilesNative: (kind = 'any', multiple = true, opts = {}) => {
        const k = ['image', 'audio', 'font'].includes(kind) ? kind : 'any';
        return pickNativeFiles(k, multiple, {
          title: opts.title || TITLES[k], filter: opts.filter || FILTERS[k],
          initialDir: opts.initialDir || '', defaultName: opts.defaultName || '',
        });
      },
      /** 选择本机文件夹（导出路径用）。桌面版走进程内 Tauri 文件夹框，浏览器版回退系统对话框；取消返回空字符串。 */
      pickDirectory: async (opts = {}) => {
        const title = opts.title || '选择文件夹';
        const initialDir = opts.initialDir || '';
        if (hasTauri()) {
          try {
            const paths = await invoke('pick_files', {
              kind: 'dir', multiple: false, title, filter: '',
              initialDir, defaultName: '',
            });
            return Array.isArray(paths) && paths.length ? paths[0] : '';
          } catch (e) { /* 回退到服务端系统对话框 */ }
        }
        if (MW.api?.dialogPick) {
          const r = await MW.api.dialogPick({ kind: 'dir', title, initialDir });
          if (r && !r.cancelled) return (Array.isArray(r.paths) && r.paths[0]) || r.path || r.dir || '';
          return '';
        }
        return '';
      },
      /** 桌面版原生另存为对话框；取消返回 null，非 Tauri 环境返回 undefined。 */
      pickSaveFile: async (opts = {}) => {
        if (!hasTauri()) return undefined;
        try {
          const p = await invoke('pick_save_file', {
            title: opts.title || '保存导出文件',
            filter: opts.filter || '',
            initialDir: opts.initialDir || '',
            defaultName: opts.defaultName || '',
          });
          return p ? String(p) : null;
        } catch (e) {
          return undefined;
        }
      },
      isNative: hasTauri,
      /** 当前工程保存位置。桌面版读宿主配置（默认在程序同目录 projects，可自定义）；浏览器版只读服务端返回的当前目录。 */
      projectsLocation: async () => {
        if (hasTauri()) {
          try { return await invoke('projects_location'); } catch (e) { /* 回退服务端信息 */ }
        }
        return { dir: (MW.S.server && MW.S.server.projectsDir) || '', defaultDir: '', custom: null, editable: false };
      },
      /** 设置自定义工程目录；传空字符串恢复默认（程序同目录 projects）。返回 { ok, dir }，需重启生效。 */
      setProjectsDir: async (dir) => {
        if (!hasTauri()) throw new Error('浏览器版请在启动网页服务时用 --projects 指定工程目录');
        return await invoke('set_projects_dir', { dir: dir || '' });
      },
      /** 在系统文件管理器里打开目录。 */
      openPath: async (path) => {
        if (!hasTauri()) return false;
        try { await invoke('open_path', { path: path || '' }); return true; } catch (e) { return false; }
      },
      /** 改完工程保存位置后重启程序。 */
      restartApp: async () => {
        if (!hasTauri()) return false;
        try { await invoke('restart_app'); return true; } catch (e) { return false; }
      },
    };
  })();
  MW.native = nativeDialog;

  }

  MW.Features.Core.createNativeDialogs = createNativeDialogs;
})();
