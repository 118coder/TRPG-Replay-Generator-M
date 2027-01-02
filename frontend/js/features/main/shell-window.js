/* Layer: feature (main)
 * Responsibility: Frameless Tauri desktop window controls, accessibility toggles, and global keyboard dispatch (`onKey`).
 * Depends on: injected ctx from main.js controller.
 * Exposes: MW.Features.Main.createShellWindow(ctx) -> { bindWindowControls, a11yToggles, onKey }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Main = MW.Features.Main || {};

  function createShellWindow(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, MODES, historyTarget, setDockCollapsed, setInspFold, toggleFocusMode, toggleView, $ } = ctx;

    function bindWindowControls() {
      const getWin = () => window.__TAURI__?.window?.getCurrentWindow?.();
      const isTauri = !!getWin() || new URLSearchParams(location.search).has('tauri');
      const wrap = $('#winControls');
      if (!isTauri || !wrap) return;
      document.body.dataset.frameless = '1';
      wrap.hidden = false;
      // 平时窗控留在主顶栏原槽位（不动顶栏 flex 排布与皮肤 padding）；仅手册/公告整窗覆盖时移到 body 顶层，
      // 脱离 #app 的 z-index:1 层叠上下文，使右上角最小化/最大化/关闭在覆盖层上依然可见可点。
      const slot = document.createComment('win-controls-slot');
      wrap.parentNode.insertBefore(slot, wrap);
      const syncWinFloating = () => {
        const needFloat = !!document.querySelector('#guideView:not([hidden]), #changelogView');
        if (needFloat && wrap.parentElement !== document.body) {
          document.body.appendChild(wrap);
          document.body.dataset.winFloating = '1';
        } else if (!needFloat && wrap.parentElement === document.body && slot.parentNode) {
          slot.parentNode.insertBefore(wrap, slot.nextSibling);
          delete document.body.dataset.winFloating;
        }
      };
      syncWinFloating();
      if (window.MutationObserver) new MutationObserver(syncWinFloating).observe(document.body, { childList: true });

      const minBtn = $('#winMinBtn');
      const maxBtn = $('#winMaxBtn');
      const closeBtn = $('#winCloseBtn');
      let maximized = false;

      const syncMax = async () => {
        const w = getWin();
        if (!w || !maxBtn) return;
        try {
          maximized = !!(await w.isMaximized());
          document.body.dataset.maximized = maximized ? '1' : '0';
          const use = maxBtn.querySelector('use');
          if (use) use.setAttribute('href', maximized ? '#i-win-restore' : '#i-win-max');
          maxBtn.dataset.tip = maximized ? '向下还原' : '最大化';
          maxBtn.setAttribute('aria-label', maximized ? '向下还原' : '最大化');
        } catch (e) {}
      };

      if (minBtn) minBtn.onclick = () => { try { getWin()?.minimize(); } catch (e) {} };
      if (maxBtn) maxBtn.onclick = async () => {
        const w = getWin();
        if (!w) return;
        try { await w.toggleMaximize(); } catch (e) {}
        await syncMax();
      };
      if (closeBtn) closeBtn.onclick = async () => {
        if (MW.confirmReplace && !await MW.confirmReplace()) return;
        window.__mwAllowUnload?.(true);
        try { getWin()?.close(); } catch (e) { window.__mwAllowUnload?.(false); }
      };

      // 文档、更新公告和大图预览会完全覆盖主顶栏，统一在窗口上委托。
      // 只认窗口标题栏，不能把舞台工具条、分栏和可拖动面板当成窗口。
      const noDrag = [
        'button', 'a', 'input', 'select', 'textarea', 'label', 'summary',
        '[contenteditable]:not([contenteditable="false"])', '[draggable="true"]',
        '[role="button"]', '[role="tab"]', '[role="slider"]', '[role="search"]',
        '[data-window-control]', '.cl-searchbox', '.compile-state.clickable',
      ].join(',');
      const hitEdge = (e) => {
        if (maximized || !getWin()?.startResizeDragging) return '';
        const edge = 5, x = e.clientX, y = e.clientY, W = window.innerWidth, H = window.innerHeight;
        const n = y <= edge, s = y >= H - edge, w = x <= edge, r = x >= W - edge;
        if (n && w) return 'NorthWest';
        if (n && r) return 'NorthEast';
        if (s && w) return 'SouthWest';
        if (s && r) return 'SouthEast';
        if (n) return 'North';
        if (s) return 'South';
        if (w) return 'West';
        if (r) return 'East';
        return '';
      };
      const cursorMap = {
        North: 'n-resize', South: 's-resize', West: 'w-resize', East: 'e-resize',
        NorthWest: 'nw-resize', NorthEast: 'ne-resize', SouthWest: 'sw-resize', SouthEast: 'se-resize',
      };
      let activeCursor = '';
      window.addEventListener('mousemove', (e) => {
        const next = cursorMap[hitEdge(e)] || '';
        if (next !== activeCursor) {
          activeCursor = next;
          document.documentElement.style.cursor = next;
        }
      }, true);
      window.addEventListener('mousedown', (e) => {
        if (e.button !== 0 || e.defaultPrevented) return;
        const dir = hitEdge(e);
        const win = getWin();
        if (!win) return;
        if (!dir && (!e.target.closest?.('[data-window-bar]') || e.target.closest(noDrag))) return;
        e.preventDefault();
        e.stopPropagation();
        try {
          const action = dir ? win.startResizeDragging(dir)
            : e.detail === 2 ? win.toggleMaximize().then(syncMax) : win.startDragging();
          action?.catch?.(err => console.warn('窗口操作未完成', err));
        } catch (err) { console.warn('窗口操作未完成', err); }
      }, true);

      const w = getWin();
      if (w?.onResized) { try { w.onResized(() => { syncMax(); }); } catch (e) {} }
      window.addEventListener('resize', () => { syncMax(); });
      setTimeout(syncMax, 80);
    }

    /* 开关的键盘可达性：.toggle 是 div，Tab 键原本停不上去。
       出现一个开关就让它可聚焦、声明成 switch；空格 / 回车等于点击（并拦住全局快捷键，免得同时触发播放）；
       开 / 关的状态同步给读屏软件。同一轮 DOM 改动只整理一次（用微任务，不等下一帧——窗口在后台时下一帧可能很久才来）。 */
    let a11yQueued = false;
    function a11yToggles() {
      if (a11yQueued) return;
      a11yQueued = true;
      queueMicrotask(() => {
        a11yQueued = false;
        document.querySelectorAll('.toggle:not([data-a11y])').forEach((t) => {
          t.dataset.a11y = '1';
          t.tabIndex = 0;
          t.setAttribute('role', 'switch');
          // 读屏软件要报得出「这是哪个开关」：名字取同一行里的标题（.setting-line / .toggle-row 里的 .t）
          const row = t.closest('.setting-line, .toggle-row');
          const label = row && row.querySelector('.t');
          if (label && !t.hasAttribute('aria-label') && !t.hasAttribute('aria-labelledby')) t.setAttribute('aria-label', label.textContent.trim());
          t.addEventListener('keydown', (e) => {
            if (e.key !== ' ' && e.key !== 'Enter') return;
            e.preventDefault();
            e.stopPropagation();
            t.click();
          });
        });
        document.querySelectorAll('.toggle[data-a11y]').forEach((t) => t.setAttribute('aria-checked', t.classList.contains('on') ? 'true' : 'false'));
      });
    }

    function onKey(e) {
      // 使用手册覆盖在工作区上方时，键盘事件交给手册自己处理，工作区快捷键不穿透
      if(MW.Home.active||document.body.dataset.guide==='1')return;
      const tag = (e.target.tagName || '').toLowerCase();
      const typing = ['input', 'textarea', 'select'].includes(tag) || e.target.isContentEditable;
      const mod = e.ctrlKey || e.metaKey;
      const k = String(e.key).toLowerCase();
      if(e.defaultPrevented || e.isComposing || e.keyCode===229 || e.target.closest?.('#modalRoot,#cmdkRoot,#nativeDialogRoot,#ctxRoot,#mwRelink,[data-modal-overlay]'))return;
      // 若任意浮层正处于打开态，也拦截后台全局快捷键，避免误删/误触发
      if(document.querySelector('#modalRoot.open, #cmdkRoot .cmdk-panel, #nativeDialogRoot .native-dialog, #ctxRoot .ctx-menu, dialog[open], #tlClipPop:not([hidden]), #mwRelink[open], [data-modal-overlay]'))return;
      if (MW.Composer?.active && MW.Composer.key(e,typing)) return;
      if (MW.S.mode==='avg' && MW.AVG.state.debug && (['Delete','Backspace'].includes(e.key) || mod && ['z','y','x','v'].includes(k))) {e.preventDefault();return;}
      if (MW.S.mode==='avg' && e.target.closest?.('#avgBlocks') && (e.key==='Tab' && !e.shiftKey || e.key==='Enter' && !mod && typing) && MW.AVG.handleKey(e))return;
      // 输入态放行浏览器原生撤销/重做/查找：在 textarea 里按 Ctrl+Z 不该撤销整篇文档
      if (typing && mod && ['z', 'y', 'f'].includes(k)) return;
      // AVG 的 Ctrl+Enter 调试允许从输入框直接进入（其余组合在下面统一拦）
      if (mod && k === 'enter' && MW.S.mode === 'avg' && MW.AVG && MW.AVG.handleKey(e)) return;
      // Ctrl+Shift+P 为全站统一命令面板 / 全局搜索；Ctrl+K 专用于时间轴在播放头切开片段
      if (mod && e.shiftKey && !e.altKey && k === 'p') { e.preventDefault(); if (MW.GlobalSearch) MW.GlobalSearch.open(); else MW.Dialogs.openCmdk(); return; }
      if (MW.Commands?.dispatch?.(e, 'global')) return;
      if (mod && k === 's') { e.preventDefault(); MW.saveProject(); return; }
      if (mod && !e.altKey && k === 'e') { e.preventDefault(); MW.Dialogs.openExport(); return; }
      // Ctrl+F 全站统一为当前界面查找（AVG 搜索 / 专业剧本查找 / 普通编辑器自身处理）
      if (mod && k === 'f' && MW.S.mode === 'avg' && MW.AVG && MW.AVG.handleKey(e)) return;
      if (mod && k === 'f' && MW.S.mode !== 'pro') { e.preventDefault(); MW.GlobalSearch.open(); return; }
      if (mod && k === 'f') { e.preventDefault(); $('#scriptSearchWrap').hidden = false; $('#scriptSearch').focus(); return; }
      if (mod && k === 'z') { e.preventDefault(); if (e.shiftKey) historyTarget().redo(); else historyTarget().undo(); return; }
      if (mod && k === 'y') { e.preventDefault(); historyTarget().redo(); return; }
      // 焦点是「用键盘走到」的按钮 / 开关时，空格和回车归控件自己（否则按一下会同时触发播放）。
      // 鼠标点过的按钮不会匹配 :focus-visible，所以「点一下界面再按空格播放」的老习惯不受影响。
      if ((e.key === ' ' || e.key === 'Enter') && e.target.matches && e.target.matches(':focus-visible') &&
          e.target.closest('button, a, [role="switch"], [role="button"], [role="tab"], [role="menuitem"], [role="option"]')) return;
      // 输入态：方向键 / Space / Tab / Delete / 数字 / Alt 全部还给浏览器，只有 Esc 先失焦一次
      if (typing && mod && !['s', 'e', 'k', 'enter'].includes(k)) return;
      if (typing) { if (e.key === 'Escape' && !mod) { e.target.blur(); } return; }

      if (MW.S.mode === 'battle') {
        if (!mod && !e.altKey && !e.shiftKey && /^[1-5]$/.test(e.key)) MW.setMode(MODES[Number(e.key)-1]);
        else if (e.key === ' ') { e.preventDefault(); MW.BattleWorkspace.play(); }
        else if (['Delete','Backspace'].includes(e.key)) e.preventDefault();
        return;
      }
      // 演出台的快捷键（Delete = 撤销上一条试用、[ ] 换锚点、R 重播）
      if (MW.S.mode === 'stage' && MW.Perf && MW.Perf.handleKey(e)) return;

      // AVG 模式优先处理自己的快捷键（返回 true 表示已消费）
      if (MW.S.mode === 'avg' && MW.AVG && MW.AVG.handleKey(e)) return;

      // 专业模式焦点：Alt+0/1/2/3 同键再按退出
      if (e.altKey && ['0', '1', '2', '3'].includes(e.key) && MW.S.mode === 'pro') {
        e.preventDefault();
        const map = { '1': 'stage', '2': 'script', '3': 'timeline' };
        toggleFocusMode(e.key === '0' ? '' : map[e.key], true);
        return;
      }
      if (e.altKey && k === 'i' && MW.S.mode === 'pro') { e.preventDefault(); setInspFold(document.body.dataset.focusInsp !== '1'); return; }
      if (e.altKey && k === 'd' && MW.S.mode === 'pro') { e.preventDefault(); setDockCollapsed(!st.dockCollapsed, true); return; }

      const normal = MW.S.mode === 'normal';
      const fps = MW.S.tl ? MW.S.tl.fps : 30;
      // 普通模式没有可见走带和舞台：Space/方向键等不能悄悄驱动被隐藏的时间轴或删掉剧本行。
      if (e.key === ' ') { if (normal) return; e.preventDefault(); MW.togglePlay(); }
      else if (e.key === 'ArrowLeft') { if (normal) return; e.preventDefault(); MW.pause(); MW.seekFrame(MW.S.time - (e.altKey ? fps * 5 : e.shiftKey ? 5 : 1)); }
      else if (e.key === 'ArrowRight') { if (normal) return; e.preventDefault(); MW.pause(); MW.seekFrame(MW.S.time + (e.altKey ? fps * 5 : e.shiftKey ? 5 : 1)); }
      else if (e.key === 'ArrowUp') { if (normal) return; e.preventDefault(); MW.gotoSeg(-1); }
      else if (e.key === 'ArrowDown') { if (normal) return; e.preventDefault(); MW.gotoSeg(1); }
      else if (e.key === 'Home') { if (normal) return; e.preventDefault(); MW.seekFrame(0); }
      else if (e.key === 'End') { if (normal) return; e.preventDefault(); MW.seekFrame(MW.S.tl ? MW.S.tl.totalFrames - 1 : 0); }
      else if (e.key === 'f' || e.key === 'F') { if (MW.S.mode === 'pro') toggleFocusMode('stage', false); }
      else if (e.key === 'g' || e.key === 'G') { if (MW.S.mode === 'pro') toggleView('grid'); }
      else if (e.key === '?') { e.preventDefault(); MW.Dialogs.openShortcuts(); }
      else if (e.key === '1') MW.setMode('normal');
      else if (e.key === '2') MW.setMode('pro');
      else if (e.key === '3') MW.setMode('avg');
      else if (e.key === '4') MW.setMode('stage');
      else if (e.key === '5') MW.setMode('battle');
      else if (e.key === 'Delete' || e.key === 'Backspace') {
        if (normal) return;
        if (MW.Timeline?.ownsDelete?.()) { e.preventDefault(); return; }
        // 素材库 / 时间轴 / 舞台 / 弹窗里的 Delete 有自己的语义，别当成「删剧本行」
        if (e.target && e.target.closest && e.target.closest('#libBody,#tlScroll,#stageShell,#modalRoot')) return;
        if (MW.S.selection.line) {
          const st = MW.stmtOfLine?.(MW.S.selection.line);
          if (st && MW.Timeline?.TrackState?.isLocked?.(st.track)) {
            e.preventDefault();
            return MW.toast(`轨道 ${st.track} 已锁定，解锁后再删除`, 'warn', 1800);
          }
          e.preventDefault(); MW.deleteLine(MW.S.selection.line);
        }
      }
      else if (mod && !e.altKey && !typing && MW.S.mode !== 'normal' && (e.key === '0' || e.key === '=' || e.key === '+' || e.key === '-')) {
        e.preventDefault();
        if (e.key === '0') MW.setStageZoom(1);
        else if (e.key === '-') MW.setStageZoom((MW.S.view.zoom || 1) / 1.12);
        else MW.setStageZoom((MW.S.view.zoom || 1) * 1.12);
      }
      else if (e.key === 'Escape') {
        if (document.body.classList.contains('focus-stage')) toggleFocusMode('stage', false);
      }
    }


    return { bindWindowControls, a11yToggles, onKey };
  }

  MW.Features.Main.createShellWindow = createShellWindow;
})();
