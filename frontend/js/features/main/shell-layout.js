/* Layer: feature (main)
 * Responsibility: Layout scheduler, center reordering, focus modes, dock/inspector folding, pro toolbar, timeline anchor, and WASM mismatch banner.
 * Depends on: injected ctx from main.js controller.
 * Exposes: MW.Features.Main.createShellLayout(ctx) -> { scheduleLayout, flushModeRenderJobs, focusEl, reorderCenter, applyFocus, clearFocus, toggleFocusMode, setInspFold, setDockCollapsed, buildProToolbar, updateProToolbar, bindTimelineAnchor, showWasmMismatchBanner, canTogglePlayKey, notTypingKey, goRackCommand, goAvgCommand }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Main = MW.Features.Main || {};

  function createShellLayout(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, CENTER_IDS, CENTER_PRO, DOCK_TOOL_IDS, FOCUS_CLASS, afterLayoutJobs, $, $$ } = ctx;

    function scheduleLayout(afterFn) {
      if (typeof afterFn === 'function') afterLayoutJobs.push(afterFn);
      if (st.layoutRAF) return;
      st.layoutRAF = requestAnimationFrame(() => {
        st.layoutRAF = 0;
        const jobs = afterLayoutJobs.splice(0);
        // 不在 rAF 里手动调 Stage.resize()：stage.js 的 frameEl ResizeObserver 在浏览器排完布局后自然回调 resize()，
        // 手动调会在微任务 DOM 变更后强排整页 clientWidth（一次 50~120ms）。先做时间轴与滚动恢复，再由浏览器统一布局一次。
        for (const fn of jobs) { try { fn(); } catch (e) {} }
        try { if (MW.S.mode==='pro') MW.Timeline?.layoutChanged(); } catch (e) {}
        try { if (MW.S.mode==='avg' && MW.AVG && MW.AVG.layoutChanged) MW.AVG.layoutChanged(); } catch (e) {}
      });
    }
    MW.scheduleLayout = scheduleLayout;

    // 切模式同帧微任务合批：把所有面板的 DOM 写入集中做完，再统一进入 rAF 布局/滚动恢复，避免边改边读几何造成 3~4 次全页重排
    const modeRenderJobs = [];
    let modeRenderQueued = false;
    function flushModeRenderJobs() {
      modeRenderQueued = false;
      const jobs = modeRenderJobs.splice(0);
      for (const job of jobs) { try { job(); } catch (e) { console.error(e); } }
    }
    MW.scheduleModeRender = (fn) => {
      modeRenderJobs.push(fn);
      if (!modeRenderQueued) { modeRenderQueued = true; queueMicrotask(flushModeRenderJobs); }
    };

    function focusEl(el) {
      if (!el || typeof el.focus !== 'function') return;
      try {
        if (typeof el.tabIndex === 'number' && el.tabIndex < 0) el.tabIndex = -1;
        el.focus({ preventScroll: true });
      } catch (e) { try { el.focus(); } catch (_) {} }
    }
    MW.focusEl = focusEl;

    /**
     * 保护 Tab 焦点序：共 7 个节点做 reparent（不是只用 CSS grid-row 骗视觉）
     *  1) .center 的 5 个直接子节点：pro 序 proQuick→stageArea→transport→scriptDock→timelineWrap
     *  2) #scriptSearchWrap / #filterToggle：pro 下移入 .dock-head > .dock-tools，避免被隐藏的
     *     .script-toolbar 吞掉搜索浮层；退出时按 nextSibling 精确还原
     * id/class/监听器都不变（editor.js 按 id 绑定），只在 DOM 树上搬家。
     */
    function reorderCenter(mode) {
      const center = $('.center');
      if (!center) return;
      // 同模式内刷新（如切集后重进 setMode）：面板顺序与工具栏位置已就位时不再重插 DOM、不抢焦点
      const dockAlreadyOk = mode === 'pro' ? !!st.dockToolsSnapshot : !st.dockToolsSnapshot;
      if (center.dataset.centerMode === mode && dockAlreadyOk) return;
      const active = document.activeElement;
      const els = CENTER_IDS.map((id) => document.getElementById(id)).filter(Boolean);
      if (!st.centerOrder) st.centerOrder = els.slice();
      const order = mode === 'pro' ? CENTER_PRO : CENTER_IDS;
      // 最小搬动：只 insertBefore 错位节点，已就位的节点不重复拆插（保住视频/画布状态与滚动）
      const targetEls = order.map((id) => document.getElementById(id)).filter((el) => el && el.parentElement === center);
      let prev = null;
      for (const el of targetEls) {
        const atRightSpot = prev ? prev.nextElementSibling === el : el.previousElementSibling === null;
        if (!atRightSpot) center.insertBefore(el, prev ? prev.nextElementSibling : center.firstChild);
        prev = el;
      }
      center.dataset.centerMode = mode;

      if (mode === 'pro') {
        if (!st.dockToolsSnapshot) {
          st.dockToolsSnapshot = DOCK_TOOL_IDS.map((id) => {
            const el = document.getElementById(id);
            return el && el.parentElement ? { el, parent: el.parentElement, nextSibling: el.nextSibling } : null;
          }).filter(Boolean);
        }
        const head = $('.dock-head');
        const tools = $('.dock-head .dock-tools');
        st.dockToolsSnapshot.forEach(({ el }) => {
          const dest = el.id === 'scriptSearchWrap' ? head : tools;
          if (dest && el.parentElement !== dest) dest.appendChild(el);
        });
      } else if (st.dockToolsSnapshot) {
        // 逆序插回，两个节点原本同父时相对顺序才不会颠倒
        st.dockToolsSnapshot.slice().reverse().forEach(({ el, parent, nextSibling }) => {
          if (!parent || !document.contains(parent)) return;
          if (nextSibling && nextSibling.parentElement === parent) parent.insertBefore(el, nextSibling);
          else parent.appendChild(el);
        });
        st.dockToolsSnapshot = null;
      }

      // 只有搬家真的把焦点丢回 body 时才补回焦点，避免每次切模式都强制抢焦点触发 focusin/滚动
      if (active && active !== document.body && document.contains(active) && document.activeElement !== active && document.activeElement === document.body) {
        focusEl(active);
      }
    }

    let returnFocus='';
    function applyFocus(kind) {
      if(kind==='stage' && !MW.S.ui.cleanPreview)returnFocus=document.body.dataset.focus||'';
      MW.S.ui.cleanPreview=kind==='stage' && MW.S.mode==='pro';
      $('#leavePreview').hidden=!MW.S.ui.cleanPreview;
      if(kind==='timeline'){setInspFold(false);}
      MW.Stage.invalidate();
      const body = document.body;
      body.dataset.focus = kind || '';
      if (kind !== 'script') body.classList.remove('tl-peek');
      Object.keys(FOCUS_CLASS).forEach((k) => body.classList.toggle(FOCUS_CLASS[k], k === kind));
      MW.Workbench?.sync();
      if (kind) {
        const target = kind === 'stage' ? $('#stageShell') : kind === 'script' ? $('.dock-head') : $('.tl-head');
        focusEl(target);
      }
      updateProToolbar();
      scheduleLayout();
    }
    MW.applyFocus = applyFocus;
    function clearFocus() { if (document.body.dataset.focus) { applyFocus(''); return true; } return false; }
    MW.clearFocus = clearFocus;

    function toggleFocusMode(kind, viaAlt) {
      const cur = document.body.dataset.focus || '';
      const next = kind && cur !== kind ? kind : (kind==='stage' ? returnFocus : '');
      applyFocus(next);
      const names = { stage: '舞台', script: '剧本', timeline: '时间轴' };
      MW.toast(next
        ? (viaAlt ? `已聚焦${names[next]}：同键再按或 Alt+0 退出` : '专注预览：按 F 或 Esc 退出')
        : (viaAlt ? '已退出专注，回到常规布局' : '已退出专注预览'), 'ok', 1500);
    }
    MW.toggleFocusMode = toggleFocusMode;

    function setInspFold(collapsed) {
      if(collapsed&&document.body.dataset.workbench==='pro')return MW.toast('自由布局中，可把「属性」拖到另一面板中央收为标签页。');
      const cur = document.body.dataset.focusInsp === '1';
      if (!!collapsed === cur) return;
      const insp = $('#inspector');
      if (collapsed && insp) {
        try { localStorage.setItem('mw.inspW', String(Math.round(insp.getBoundingClientRect().width))); } catch (e) {}
      } else if (!collapsed && insp) {
        const w = Number(localStorage.getItem('mw.inspW') || 0);
        if (w >= 120 && w <= 640) insp.style.width = w + 'px';
      }
      document.body.dataset.focusInsp = collapsed ? '1' : '';
      MW.S.ui.focusInsp = !!collapsed;
      const btn = $('#inspFold');
      if (btn) {
        btn.setAttribute('aria-pressed', collapsed ? 'true' : 'false');
        btn.dataset.tip = collapsed ? '展开检查器 Alt+I' : '折叠检查器 Alt+I';
      }
      try { localStorage.setItem('mw.inspCollapsed', collapsed ? '1' : '0'); } catch (e) {}
      updateProToolbar();
      MW.toast(collapsed ? '检查器已折叠 · Alt+I 展开' : '检查器已展开', 'ok', 1400);
      scheduleLayout();
    }
    MW.setInspFold = setInspFold;

    function setDockCollapsed(collapsed, viaKey) {
      if(collapsed&&document.body.dataset.workbench==='pro')return MW.toast('自由布局中，可把「剧本」拖到另一面板中央收为标签页。');
      const dock = $('#scriptDock');
      if (!dock) return;
      const want = !!collapsed;
      // 已经是目标状态时不要重写高度/display；自由布局下会触发布局刷新并把剧本列表滚回顶部。
      if (st.dockCollapsed === want && dock.classList.contains('collapsed') === want) {
        if (viaKey) MW.toast(want ? '剧本坞已收起 · Alt+D 展开' : '剧本坞已展开', 'ok', 1400);
        return;
      }
      st.dockCollapsed = want;
      dock.classList.toggle('collapsed', st.dockCollapsed);
      const bodyEl = dock.querySelector('.dock-body');
      if (bodyEl) bodyEl.style.display = st.dockCollapsed ? 'none' : '';
      dock.style.height = st.dockCollapsed ? '34px' : '';
      MW.S.ui.dockH = st.dockCollapsed ? 34 : st.dockExpandedH;
      if (st.dockCollapsed && document.body.dataset.focus === 'script') applyFocus('');
      updateProToolbar();
      if (viaKey) MW.toast(st.dockCollapsed ? '剧本坞已收起 · Alt+D 展开' : '剧本坞已展开', 'ok', 1400);
      scheduleLayout();
    }
    MW.setDockCollapsed = setDockCollapsed;

    function buildProToolbar() {
      const bar=$('#proQuick');
      bar.innerHTML=[['script','剧本对照'],['timeline','时间轴模式'],['stage','完全预览']]
        .map(([key,label])=>`<button class="btn small" data-pro="${key}">${label}</button>`).join('');
      bar.onclick=e=>{
        const key=e.target.closest('[data-pro]')?.dataset.pro;
        if(!key)return;
        if(key==='script'){
          clearFocus();if(document.body.dataset.workbench!=='pro')setDockCollapsed(false);
          if(MW.S.selection.line)MW.Editor.scrollToLine(MW.S.selection.line);
        }else applyFocus(key);
      };
      $('#leavePreview').onclick=()=>toggleFocusMode('stage',false);
      updateProToolbar();
    }
    function updateProToolbar(){
      const view=document.body.dataset.focus || 'script';
      $$('#proQuick [data-pro]').forEach(b=>{
        const selected=b.dataset.pro===view;
        b.classList.toggle('primary',selected);b.setAttribute('aria-pressed',String(selected));
      });
    }

    /** Ctrl/⌘+滚轮锚点缩放：捕获阶段记下指针下的帧，冒泡阶段在 timeline 缩放后把该帧拉回指针处 */
    function bindTimelineAnchor() {
      const el = $('#tlScroll');
      if (!el) return;
      let anchorFrame = null;
      el.addEventListener('wheel', (e) => {
        if (!(e.ctrlKey || e.metaKey) || !MW.S.tl || !MW.Timeline) return;
        const rect = el.getBoundingClientRect();
        const ppf = MW.Timeline.zoom / (MW.S.tl.fps || 30);
        anchorFrame = (e.clientX - rect.left + el.scrollLeft) / Math.max(0.0001, ppf);
      }, { capture: true, passive: true });
      el.addEventListener('wheel', (e) => {
        if (!(e.ctrlKey || e.metaKey) || anchorFrame == null || !MW.S.tl || !MW.Timeline) return;
        const frame = anchorFrame; anchorFrame = null;
        const rect = el.getBoundingClientRect();
        const ppf = MW.Timeline.zoom / (MW.S.tl.fps || 30);
        el.scrollLeft = Math.max(0, frame * ppf - (e.clientX - rect.left));
      }, { passive: true });
    }

    function showWasmMismatchBanner(info) {
      if (!info || document.getElementById('wasmMismatchBanner')) return;
      const bar = document.createElement('div');
      bar.id = 'wasmMismatchBanner';
      bar.className = 'mw-diag-banner';
      bar.setAttribute('role', 'alert');
      const txt = document.createElement('span');
      txt.textContent = info.message || '规则内核修订号不一致，建议重建规则包。';
      const close = document.createElement('button');
      close.type = 'button';
      close.textContent = '知道了';
      close.onclick = () => bar.remove();
      bar.append(txt, close);
      document.body.appendChild(bar);
      MW.Log?.warn?.('rules', info.message || 'wasm mismatch', info);
    }

    function canTogglePlayKey(e) {
      if (MW.S.mode !== 'pro') return false;
      if ((e.key === ' ' || e.key === 'Enter') && e.target?.matches?.(':focus-visible') &&
          e.target.closest?.('button, a, [role="switch"], [role="button"], [role="tab"], [role="menuitem"], [role="option"]')) return false;
      return true;
    }
    function notTypingKey(e) {
      const el = e?.target || document.activeElement;
      const tag = (el?.tagName || '').toLowerCase();
      return !(['input', 'textarea', 'select'].includes(tag) || el?.isContentEditable);
    }
    async function goRackCommand() {
      if (!MW.Composer) return;
      if (MW.S.mode !== 'stage') MW.setMode('stage');
      await MW.Composer.enter?.();
      await MW.Composer.run?.('page:rack');
    }
    async function goAvgCommand() {
      if (MW.S.mode !== 'avg') MW.setMode('avg');
      await new Promise((r) => setTimeout(r, 0));
    }
    // 顶栏、命令面板和键盘必须撤销同一份内容，不能误改隐藏的剧本。

    return { scheduleLayout, flushModeRenderJobs, focusEl, reorderCenter, applyFocus, clearFocus, toggleFocusMode, setInspFold, setDockCollapsed, buildProToolbar, updateProToolbar, bindTimelineAnchor, showWasmMismatchBanner, canTogglePlayKey, notTypingKey, goRackCommand, goAvgCommand };
  }

  MW.Features.Main.createShellLayout = createShellLayout;
})();
