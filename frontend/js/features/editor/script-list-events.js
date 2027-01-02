/* Layer: feature (editor)
 * Responsibility: Script list click/dblclick/context menus, row/insert/tab menus, and quick-fix application.
 * Depends on: injected ctx from editor.js controller.
 * Exposes: MW.Features.Editor.createScriptListEvents(ctx) -> { onListClick, onListDblClick, onListContext, openCardTabMenu, defaultSpeaker, defaultBg, openRowMenu, openInsertMenu, applyFix }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Editor = MW.Features.Editor || {};

  function createScriptListEvents(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { render, startTextEdit, $ } = ctx;

    function onListClick(e) {
      const fix = e.target.closest('[data-fix]');
      if (fix) {
        e.stopPropagation();
        applyFix(Number(fix.dataset.line), fix.dataset.fix);
        return;
      }
      const act = e.target.closest('[data-act]');
      if (act) {
        e.stopPropagation();
        const line = Number(act.dataset.line);
        if (act.dataset.act === 'up') MW.moveLine(line, -1);
        else if (act.dataset.act === 'down') MW.moveLine(line, 1);
        else if (act.dataset.act === 'more') openRowMenu(act, line);
        return;
      }
      const row = e.target.closest('.srow');
      if (!row) return;
      const line = Number(row.dataset.line);
      if (!line) return;
      MW.selectLine(line, { seek: true });
      if (MW.S.ui.dock === 'code') return;
      render({ soft: true });
    }

    function onListDblClick(e) {
      if(e.target.closest('.inline-edit'))return;
      const text=e.target.closest('.srow-text');if(text){startTextEdit(text);return;}
      const row = e.target.closest('.srow');
      if (!row) return;
      const line = Number(row.dataset.line);
      if (!line) return;
      MW.selectLine(line, { seek: true });
      const rowEl = $('#scriptList .srow.selected') || document.querySelector(`#scriptList .srow[data-line="${line}"]`);
      openCardTabMenu(rowEl || { getBoundingClientRect: () => ({ left: 0, right: 200, top: 0, bottom: 60, width: 200, height: 60 }) }, line);
    }

    function onListContext(e) {
      const row = e.target.closest('.srow');
      if (!row) return;
      e.preventDefault();
      const line = Number(row.dataset.line);
      MW.selectLine(line, { seek: true });
      openRowMenu({ getBoundingClientRect: () => ({ left: e.clientX, bottom: e.clientY }) }, line);
    }

    /** 卡片快捷选项菜单：鼠标点选卡片按 Tab、卡片聚焦按 Tab、或双击非正文区时弹出（条目与 AVG 共用 ScriptCard.quickMenu） */
    const cardMenuItems = (line, anchorRect) => {
      const r = anchorRect || { left: 220, right: 420, bottom: 200, top: 160 };
      return MW.ScriptCard.quickMenu({
        line,
        rect: r,
        editText: (n) => {
          const row = document.querySelector(`#scriptList .srow[data-line="${n}"] .srow-text`)
            || document.querySelector(`#scriptList .srow[data-line="${n}"]`);
          if (row) startTextEdit(row);
        },
        previewFrame: (n) => MW.Stage.showLinePreview?.(n, { x: r.left + 14, y: r.bottom + 6, pinned: true, playVoice: true }),
        speaker: defaultSpeaker,
        bgName: defaultBg,
      });
    };

    function openCardTabMenu(rowEl, line) {
      if (!line || !rowEl || typeof MW.showContext !== 'function') return;
      if (document.querySelector('#ctxRoot .ctx-menu')) return; // 已打开菜单不重复叠开
      const r = rowEl.getBoundingClientRect ? rowEl.getBoundingClientRect() : { left: 200, right: 500, top: 200, bottom: 240 };
      // 菜单贴在卡片右下、避开右侧操作按钮；屏幕右边缘不够放时由 showContext 自动收回
      const x = Math.max(r.left + 40, r.right - 190);
      const y = r.bottom - 4;
      rowEl.classList.add('mw-tab-menu-owner');
      const cleanup = () => {
        rowEl.classList.remove('mw-tab-menu-owner');
        document.removeEventListener('pointerdown', onDocDown, true);
      };
      const onDocDown = (ev) => {
        if (!document.getElementById('ctxRoot')?.contains(ev.target)) cleanup();
      };
      setTimeout(() => document.addEventListener('pointerdown', onDocDown, true), 0);
      MW.showContext(x, y, cardMenuItems(line, r));
      // 聚焦第一项菜单按钮（同步 + 微延迟兜底），使用户按 Tab 弹出后可直接 ↑↓/Tab 移动、Enter 立即执行
      const focusFirstItem = () => {
        if (!document.querySelector('#ctxRoot .ctx-menu')) return;
        const first = document.querySelector('#ctxRoot .ctx-menu button.ctx-item:not([disabled])');
        if (first && first.isConnected && !first.disabled) first.focus({ preventScroll: true });
      };
      focusFirstItem();
      setTimeout(focusFirstItem, 50);
    }

    function defaultSpeaker() {
      return (MW.uniqueCharNames?.()?.[0]) || '旁白';
    }
    function defaultBg() {
      return (MW.S.summary?.mediaByType?.Background?.[0]) || 'black';
    }
    function openRowMenu(anchor, line) {
      const r = anchor.getBoundingClientRect ? anchor.getBoundingClientRect() : anchor;
      const idx = line || MW.S.selection.line || 0;
      const items = MW.ScriptCard.menuItems({
        line: idx,
        previewFrame: (n) => MW.Stage.showLinePreview?.(n, { x: r.left + 14, y: (r.bottom || r.top) + 6, pinned: true, playVoice: true }),
        locate: (n) => MW.locateScriptLine(n),
        insertLine: (n) => MW.insertLine(n + 1, `[${defaultSpeaker()}]:新台词`, '插入台词'),
        insertBg: (n) => MW.insertLine(n + 1, `<background>:${defaultBg()}`, '插入背景'),
        fx: (n) => (MW.Perf && MW.Perf.openAt ? MW.Perf.openAt(n) : MW.Dialogs.openFxPalette(n)),
        stageEdit: (n) => MW.Composer?.editTimeline?.(n),
        duplicate: () => MW.duplicateLine(idx),
        move: (dir) => MW.moveLine(idx, dir),
        remove: () => MW.deleteLine(idx),
      });
      MW.showContext(r.left, r.bottom || r.top, items);
    }

    function openInsertMenu() {
      const line = MW.S.selection.line || 0;
      const at = line || MW.S.doc.rgl.split('\n').length;
      const br = $('#addLineBtn')?.getBoundingClientRect();
      const x = br ? br.left : window.innerWidth / 2 - 110;
      const y = br ? br.bottom + 4 : 180;
      MW.showContext(x, y, [
        { label: '台词', icon: 'bubble', action: () => MW.insertLine(at, `[${defaultSpeaker()}]:新台词`, '插入台词') },
        { label: '旁白', icon: 'text', action: () => MW.insertLine(at, '[旁白]:新旁白', '插入旁白') },
        { label: 'AVG 分段', icon: 'book', action: () => MW.insertLine(at, '# mw-fragment', '插入 AVG 分段') },
        { label: '背景切换', icon: 'image', action: () => MW.insertLine(at, `<background>:${defaultBg()}`, '插入背景') },
        { label: '天气', icon: 'weather', action: () => MW.insertLine(at, '<fx:weather.rain>:amount=(1,1)', '插入天气') },
        { label: '镜头', icon: 'camera', action: () => MW.insertLine(at, '<fx:camera.push>:time=(0,30),amount=(1.12,1.12)', '插入镜头') },
        { label: '效果', icon: 'wand', action: () => MW.insertLine(at, '<fx:fx.vignette>:amount=(0.45,0.45)', '插入效果') },
        { label: '等待', icon: 'clock', action: () => MW.insertLine(at, '<wait>:30', '插入等待') },
        { label: '骰子', icon: 'dice', action: () => MW.insertLine(at, '<dice>:(侦查,100,45,17)', '插入骰子') },
        { label: '血量', icon: 'heart', action: () => MW.insertLine(at, '<hitpoint>:(角色,12,11,7)', '插入血量') },
        { label: '新章节', icon: 'book', action: () => MW.insertLine(at, '#s 新章节\n<fx:text.title>:time=(0,90),text=新章节', '插入章节') },
      ]);
    }

    function applyFix(line, fix) {
      const raw = MW.getLine(line);
      const p = MW.parseLine(raw);
      if (fix === 'delete') { MW.deleteLine(line); return; }
      if (fix === 'media') { MW.Dialogs.openMedia(); return; }
      if (fix === 'portrait') {
        const sp = (p.speakers || [])[0];
        if (sp) MW.Dialogs.portrait(sp.name, sp.subtype);
        return;
      }
      if (fix === 'sub-default') {
        const sp = (p.speakers || [])[0];
        if (sp) MW.fixRemoveSubtype(line, sp.name);
        return;
      }
      if (fix.startsWith('sub:')) {
        const v = fix.slice(4);
        const sp = (p.speakers || [])[0];
        if (sp) MW.fixSubtype(line, sp.name, v);
        return;
      }
      if (fix.startsWith('char:')) {
        MW.fixChar(line, fix.slice(5));
      }
    }


    return { onListClick, onListDblClick, onListContext, openCardTabMenu, defaultSpeaker, defaultBg, openRowMenu, openInsertMenu, applyFix };
  }

  MW.Features.Editor.createScriptListEvents = createScriptListEvents;
})();
