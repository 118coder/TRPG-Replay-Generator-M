/* Layer: feature (dialogs)
 * Responsibility: Context menus (`showContext`), native menu hook, command palette (`openCmdk`), and shortcuts modal (`openShortcuts`).
 * Depends on: injected ctx from dialogs.js controller.
 * Exposes: MW.Features.Dialogs.createContextCmdk(ctx) -> { showContext, installNativeContextMenu, openCmdk, openShortcuts }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Dialogs = MW.Features.Dialogs || {};

  function createContextCmdk(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      copyToClipboard, cutFieldText, esc, fieldSelected, fieldTarget, openFxPalette, openHistory, openImport,
      openProblems, pasteFieldText, open, openConsole, openExport, openRgpj, openSettings,
      $,
    } = ctx;

    function showContext(x, y, items) {
      const root = $('#ctxRoot');
      if (!root) return;
      const list = (items || []).filter(Boolean);
      if (!list.length) return;
      let ctxClosed = false;
      const openMenus = [];
      let hoverTimer = null;

      const itemHTML = (it, i) => {
        if (it.sep) return '<div class="ctx-sep" role="separator"></div>';
        const hasSub = Array.isArray(it.children) && it.children.length > 0;
        const swatch = it.swatch !== undefined
          ? `<i class="ctx-swatch${it.swatch ? ' is-' + esc(it.swatch) : ' is-default'}" aria-hidden="true"></i>`
          : (it.checked ? `<svg class="ctx-check" aria-hidden="true"><use href="#i-check"/></svg>` : `<svg aria-hidden="true"><use href="#i-${it.icon || 'chevron-right'}"/></svg>`);
        const tail = hasSub
          ? (String(it.label || '').includes('▸') ? '' : `<svg class="ctx-arrow" aria-hidden="true"><use href="#i-chevron-right"/></svg>`)
          : (it.kbd ? `<span class="k">${esc(it.kbd)}</span>` : '');
        return `<button type="button" role="menuitem" class="ctx-item${it.danger ? ' danger' : ''}${hasSub ? ' has-sub' : ''}${it.checked ? ' is-checked' : ''}" data-i="${i}"${it.act ? ` data-act="${esc(it.act)}"` : ''}${hasSub ? ' aria-haspopup="menu" aria-expanded="false"' : ''}${it.disabled ? ' disabled' : ''}>${swatch}<span class="ctx-label">${esc(it.label)}</span>${tail}</button>`;
      };

      const closeFrom = (level) => {
        while (openMenus.length > level) {
          const entry = openMenus.pop();
          if (entry.trigger) {
            entry.trigger.setAttribute('aria-expanded', 'false');
            entry.trigger.classList.remove('sub-open');
          }
          entry.el.remove();
        }
      };

      const closeCtx = () => {
        if (ctxClosed) return;
        ctxClosed = true;
        clearTimeout(hoverTimer);
        root.innerHTML = '';
        openMenus.length = 0;
        document.removeEventListener('pointerdown', onDown, true);
        document.removeEventListener('keydown', onKey, true);
        window.removeEventListener('blur', closeCtx);
        window.removeEventListener('resize', closeCtx);
      };

      const buildMenu = (subList, level, anchorX, anchorY, anchorRect, triggerBtn) => {
        const cleanList = (subList || []).filter(Boolean);
        if (!cleanList.length) return null;
        const tpl = document.createElement('template');
        tpl.innerHTML = '<div class="ctx-menu" role="menu"></div>';
        const menu = tpl.content.firstElementChild;
        if (level > 0) menu.classList.add('ctx-submenu');
        menu.dataset.ctxLevel = String(level);
        menu.style.left = '0px';
        menu.style.top = '0px';
        menu.style.visibility = 'hidden';
        menu.innerHTML = cleanList.map(itemHTML).join('');
        root.appendChild(menu);
        const buttons = Array.from(menu.querySelectorAll('button.ctx-item:enabled'));
        const entry = { el: menu, list: cleanList, buttons, activeIdx: -1, trigger: triggerBtn || null };
        openMenus.push(entry);
        if (triggerBtn) {
          triggerBtn.setAttribute('aria-expanded', 'true');
          triggerBtn.classList.add('sub-open');
        }

        const place = () => {
          const w = menu.offsetWidth, h = menu.offsetHeight;
          const vw = window.innerWidth, vh = window.innerHeight;
          let left, top;
          if (level === 0) {
            left = Math.max(8, Math.min(anchorX, vw - w - 8));
            top = Math.max(8, Math.min(anchorY, vh - h - 8));
          } else {
            left = anchorRect.right - 2;
            if (left + w > vw - 8) left = Math.max(8, anchorRect.left - w + 2);
            top = Math.max(8, Math.min(anchorRect.top - 4, vh - h - 8));
          }
          menu.style.left = left + 'px';
          menu.style.top = top + 'px';
        };
        menu.style.visibility = 'visible';
        place();
        requestAnimationFrame(place);

        const openChild = (btn, focusFirst) => {
          const idx = Number(btn.dataset.i);
          const it = cleanList[idx];
          if (!it || !Array.isArray(it.children) || !it.children.length || it.disabled) return;
          const existing = openMenus[level + 1];
          if (existing && existing.trigger === btn) {
            if (focusFirst && existing.buttons.length) {
              existing.activeIdx = 0;
              existing.buttons[0].focus({ preventScroll: true });
            }
            return;
          }
          closeFrom(level + 1);
          const child = buildMenu(it.children, level + 1, 0, 0, btn.getBoundingClientRect(), btn);
          if (child && focusFirst && child.buttons.length) {
            child.activeIdx = 0;
            child.buttons[0].focus({ preventScroll: true });
          }
        };

        menu.addEventListener('pointerover', (ev) => {
          const b = ev.target.closest('button.ctx-item');
          if (!b || !menu.contains(b)) return;
          const bIdx = entry.buttons.indexOf(b);
          if (bIdx >= 0) entry.activeIdx = bIdx;
          clearTimeout(hoverTimer);
          const it = cleanList[Number(b.dataset.i)];
          if (it && Array.isArray(it.children) && it.children.length && !it.disabled) {
            hoverTimer = setTimeout(() => { if (!ctxClosed && menu.isConnected) openChild(b, false); }, 70);
          } else if (openMenus.length > level + 1) {
            hoverTimer = setTimeout(() => { if (!ctxClosed && menu.isConnected) closeFrom(level + 1); }, 110);
          }
        });

        menu.querySelectorAll('[data-i]').forEach((b) => {
          b.onclick = (ev) => {
            const it = cleanList[Number(b.dataset.i)];
            if (!it || it.disabled) { ev.stopPropagation(); return; }
            if (Array.isArray(it.children) && it.children.length) {
              ev.stopPropagation();
              clearTimeout(hoverTimer);
              openChild(b, false);
              return;
            }
            ev.stopPropagation(); closeCtx();
            if (it.action) it.action();
          };
        });

        return entry;
      };

      root.innerHTML = '';
      buildMenu(list, 0, x, y, null, null);

      const onDown = (ev) => { if (!root.contains(ev.target)) closeCtx(); };
      const setActiveBtn = (entry, idx) => {
        if (!entry || !entry.buttons.length) return;
        entry.activeIdx = ((idx % entry.buttons.length) + entry.buttons.length) % entry.buttons.length;
        entry.buttons[entry.activeIdx].focus({ preventScroll: true });
      };
      const onKey = (ev) => {
        const top = openMenus[openMenus.length - 1];
        if (!top) return;
        if (ev.key === 'Escape') {
          ev.preventDefault(); ev.stopPropagation();
          if (openMenus.length > 1) {
            const trigger = top.trigger;
            closeFrom(openMenus.length - 1);
            trigger?.focus?.({ preventScroll: true });
          } else closeCtx();
          return;
        }
        if (!top.buttons.length) return;
        if (ev.key === 'ArrowDown') { ev.preventDefault(); ev.stopPropagation(); setActiveBtn(top, top.activeIdx < 0 ? 0 : top.activeIdx + 1); }
        else if (ev.key === 'ArrowUp') { ev.preventDefault(); ev.stopPropagation(); setActiveBtn(top, top.activeIdx < 0 ? top.buttons.length - 1 : top.activeIdx - 1); }
        else if (ev.key === 'Home') { ev.preventDefault(); ev.stopPropagation(); setActiveBtn(top, 0); }
        else if (ev.key === 'End') { ev.preventDefault(); ev.stopPropagation(); setActiveBtn(top, top.buttons.length - 1); }
        else if (ev.key === 'Tab') { ev.preventDefault(); ev.stopPropagation(); setActiveBtn(top, ev.shiftKey ? top.activeIdx - 1 : top.activeIdx + 1); }
        else if (ev.key === 'ArrowRight') {
          const curBtn = top.buttons[top.activeIdx];
          const it = curBtn && top.list[Number(curBtn.dataset.i)];
          if (it && Array.isArray(it.children) && it.children.length) {
            ev.preventDefault(); ev.stopPropagation(); curBtn.click();
            const sub = openMenus[openMenus.length - 1];
            if (sub && sub !== top && sub.buttons.length) setActiveBtn(sub, 0);
          }
        } else if (ev.key === 'ArrowLeft' && openMenus.length > 1) {
          ev.preventDefault(); ev.stopPropagation();
          const trigger = top.trigger;
          closeFrom(openMenus.length - 1);
          trigger?.focus?.({ preventScroll: true });
        }
      };
      document.addEventListener('keydown', onKey, true);
      setTimeout(() => {
        if (ctxClosed) return;
        document.addEventListener('pointerdown', onDown, true);
        window.addEventListener('blur', closeCtx);
        window.addEventListener('resize', closeCtx);
      }, 0);
    }
    MW.showContext = showContext;

    /* 原生级右键菜单：全应用禁用浏览器右键；已自定义菜单会先 preventDefault，不受影响 */
    function installNativeContextMenu() {
      if (window.__mwNativeCtx) return;
      window.__mwNativeCtx = true;
      document.addEventListener('contextmenu', (e) => {
        if (e.defaultPrevented) return;
        e.preventDefault();
        const x = e.clientX, y = e.clientY;
        const el = fieldTarget(e.target);
        if (el) {
          const editable = el.isContentEditable || (!el.readOnly && !el.disabled);
          const hasSel = !!fieldSelected(el);
          const items = [];
          if (editable && hasSel) items.push({ label: '剪切', kbd: 'Ctrl+X', icon: 'eraser', action: () => cutFieldText(el) });
          if (hasSel) items.push({ label: '复制', kbd: 'Ctrl+C', icon: 'copy', action: async () => { if (!(await copyToClipboard(fieldSelected(el), el))) MW.toast && MW.toast('复制失败', 'warn'); } });
          if (editable) items.push({ label: '粘贴', kbd: 'Ctrl+V', icon: 'plus', action: () => pasteFieldText(el) });
          if (items.length) items.push({ sep: true });
          items.push({ label: '全选', kbd: 'Ctrl+A', icon: 'list-checks', action: () => {
            if (el.isContentEditable) { el.focus(); try { document.execCommand('selectAll'); } catch (er) {} }
            else { el.focus(); try { el.select(); } catch (er) {} }
          } });
          showContext(x, y, items);
          return;
        }
        const pageSel = String(window.getSelection ? window.getSelection() : '');
        const items = [];
        // 引导文档页专属右键菜单：只保留阅读/复制/全选/搜索，不混入编辑器动作
        if ((document.body.dataset.guide === '1' && e.target.closest?.('#guideView')) || (document.body.dataset.changelog === '1' && e.target.closest?.('#changelogView'))) {
          if (pageSel.trim()) {
            items.push({ label: '复制选中文字', kbd: 'Ctrl+C', icon: 'copy', action: async () => { if (!(await copyToClipboard(pageSel, null))) MW.toast && MW.toast('复制失败', 'warn'); } });
            if (document.body.dataset.guide === '1') items.push({ label: '在手册中搜索选中内容', icon: 'search', action: () => {
              const inp = document.querySelector('#guideSearch');
              if (inp) { inp.value = pageSel.trim().slice(0, 60); inp.focus(); inp.dispatchEvent(new Event('input', { bubbles: true })); }
            } });
            items.push({ sep: true });
          }
          const codeEl = e.target.closest?.('.mg-code-box')?.querySelector('pre code');
          if (codeEl) {
            items.push({ label: '复制整段代码', icon: 'copy', action: async () => { if (await copyToClipboard(codeEl.textContent || '', null)) MW.toast && MW.toast('已复制代码', 'ok', 1200); } });
          }
          const area = document.querySelector('#guideScroll .mg-article, #guideScroll .mg-volume, #guideScroll .mg-home, #changelogView .cl-article');
          if (area) {
            items.push({ label: '全选本页内容', kbd: 'Ctrl+A', icon: 'list-checks', action: () => {
              const sel = window.getSelection?.(); if (!sel) return;
              const range = document.createRange(); range.selectNodeContents(area);
              sel.removeAllRanges(); sel.addRange(range);
            } });
          }
          items.push({ sep: true });
          if (document.body.dataset.changelog === '1') items.push({ label: '返回首页', kbd: 'Esc', icon: 'exit', action: () => MW.Features?.Changelog?.close?.() });
          else items.push({ label: '返回回声工坊：M', kbd: 'Esc', icon: 'exit', action: () => MW.Guide?.close?.() });
          showContext(x, y, items);
          return;
        }
        if (pageSel.trim()) {
          items.push({ label: '复制', kbd: 'Ctrl+C', icon: 'copy', action: async () => { if (!(await copyToClipboard(pageSel, null))) MW.toast && MW.toast('复制失败', 'warn'); } });
          items.push({ sep: true });
        }
        const hasDoc = !!(MW.S && MW.S.doc);
        if (hasDoc) {
          const playing = !!MW.S.playing;
          items.push({ label: playing ? '暂停' : '播放', kbd: 'Space', icon: playing ? 'pause' : 'play', action: () => MW.togglePlay && MW.togglePlay() });
          if (MW.S.mode === 'pro' || MW.S.mode === 'avg') {
            items.push({ label: '上一句', kbd: '↑', icon: 'prev', action: () => MW.gotoSeg && MW.gotoSeg(-1) });
            items.push({ label: '下一句', kbd: '↓', icon: 'next', action: () => MW.gotoSeg && MW.gotoSeg(1) });
          }
          items.push({ sep: true });
          items.push({ label: '保存工程', kbd: 'Ctrl+S', icon: 'save', action: () => MW.saveProject && MW.saveProject() });
          items.push({ label: '导出…', kbd: 'Ctrl+E', icon: 'export', action: () => MW.Dialogs && MW.Dialogs.openExport && MW.Dialogs.openExport() });
          items.push({ sep: true });
          items.push({ label: '重绘当前画面', icon: 'refresh', action: () => { if (MW.Stage) { MW.Stage.invalidate && MW.Stage.invalidate(); MW.Stage.draw && MW.S && MW.Stage.draw(MW.S.time); } } });
        }
        items.push({ label: '命令 / 全局搜索', kbd: 'Ctrl+Shift+P', icon: 'search', action: () => (MW.GlobalSearch ? MW.GlobalSearch.open() : openCmdk()) });
        items.push({ label: '运行日志…', kbd: 'Ctrl+Shift+L', icon: 'terminal', action: () => openConsole() });
        items.push({ label: '快捷键…', kbd: 'F1', icon: 'help', action: () => openShortcuts() });
        items.push({ label: '设置…', icon: 'settings', action: () => MW.Dialogs && MW.Dialogs.openSettings && MW.Dialogs.openSettings() });
        showContext(x, y, items);
      }, false);
    }
    MW.installNativeContextMenu = installNativeContextMenu;

    function openCmdk() {
      const actions = [
        { n: '播放 / 暂停', g: '播放', i: 'play', run: () => MW.togglePlay() },
        { n: '导出', g: '文件', i: 'export', run: openExport },
        { n: '保存工程', g: '文件', i: 'save', run: () => MW.saveProject() },
        { n: '找回素材 · 重定位脱机文件', g: '文件', i: 'folder', run: async () => { await MW.setMode('normal'); if(MW.S.mode==='normal')await window.MWEcho.locateMedia(); } },
        { n: '打开工程文件（摸工坊 / 回声工坊）', g: '文件', i: 'folder', run: openRgpj },
        { n: '从稿件新建工程 · 智能分集', g: '文件', i: 'import', run: ()=>MW.Dialogs.openSmart() },
        { n: '导入剧本文本', g: '文件', i: 'import', run: openImport },
        { n: '问题清单', g: '编辑', i: 'warning', run: openProblems },
        { n: '历史记录', g: '编辑', i: 'clock', run: openHistory },
        { n: '给选中句加效果', g: '演出', i: 'wand', run: () => (MW.Perf && MW.Perf.openAt ? MW.Perf.openAt(MW.S.selection.line) : openFxPalette(MW.S.selection.line)) },
        { n: '切换普通模式', g: '视图', i: 'bubble', run: () => MW.setMode('normal') },
        { n: '切换专业模式', g: '视图', i: 'layers', run: () => MW.setMode('pro') },
        { n: '切换 AVG 模式', g: '视图', i: 'code', run: () => MW.setMode('avg') },
        { n: '切换演出台', g: '视图', i: 'wand', run: () => MW.setMode('stage') },
        { n: '设置', g: '应用', i: 'settings', run: openSettings },
        { n: '运行日志 / 导出日志', g: '帮助', i: 'help', run: openConsole },
        { n: '快捷键', g: '帮助', i: 'help', run: openShortcuts },
      ];
      try {
        const seen = new Set(actions.map((a) => a.n));
        for (const c of MW.Commands?.list?.() || []) {
          if (!c.run || seen.has(c.title)) continue;
          const kbd = (c.keys || []).map((k) => MW.Commands.formatKey(k)).join(' / ');
          actions.push({ n: c.title, g: c.category, i: 'command', kbd, run: c.run });
          seen.add(c.title);
        }
      } catch (_) {}
      const root = $('#cmdkRoot');
      const prevFocus = document.activeElement;
      root.innerHTML = `<div class="cmdk" data-modal-overlay="1"><div class="cmdk-box">
        <div class="cmdk-input"><svg><use href="#i-search"/></svg><input placeholder="输入命令，或直接搜索动作…" id="cmdkInput" aria-label="命令面板"></div>
        <div class="cmdk-list" id="cmdkList" role="listbox"></div>
        <div class="cmdk-foot"><span><span class="kbd">↑↓</span> 选择</span><span><span class="kbd">Enter</span> 执行</span><span><span class="kbd">Esc</span> 关闭</span></div>
      </div></div>`;
      const input = root.querySelector('#cmdkInput'), list = root.querySelector('#cmdkList');
      let sel = 0, filtered = actions;
      const draw = () => {
        list.innerHTML = filtered.map((a, i) => `<div class="cmdk-item ${i === sel ? 'active' : ''}" role="option" aria-selected="${i === sel}" data-i="${i}"><svg><use href="#i-${a.i}"/></svg>${esc(a.n)}<span class="grp">${a.g}</span>${a.kbd ? `<span class="kbd">${esc(a.kbd)}</span>` : ''}</div>`).join('') || '<div class="empty">没有匹配</div>';
        list.querySelectorAll('[data-i]').forEach((el) => el.onclick = () => { execute(Number(el.dataset.i)); });
        list.querySelector('.cmdk-item.active')?.scrollIntoView({ block: 'nearest' });
      };
      const execute = (i) => { const a = filtered[i]; cleanup(); if (a) a.run(); };
      const cleanup = () => {
        root.innerHTML = '';
        document.removeEventListener('keydown', key);
        if (prevFocus && prevFocus !== document.body && document.contains(prevFocus) && prevFocus.getClientRects?.().length) {
          try { prevFocus.focus({ preventScroll: true }); } catch (_) {}
        }
      };
      const key = (e) => {
        if (e.isComposing || e.keyCode === 229) return;
        // 命令面板是个「只有输入框」的浮层：Tab 留在输入框里，不跑到被它盖住的界面上
        if (e.key === 'Tab') { e.preventDefault(); }
        else if (e.key === 'Escape') { e.preventDefault(); cleanup(); }
        else if (e.key === 'ArrowDown') { e.preventDefault(); sel = Math.min(filtered.length - 1, sel + 1); draw(); }
        else if (e.key === 'ArrowUp') { e.preventDefault(); sel = Math.max(0, sel - 1); draw(); }
        else if (e.key === 'Enter') { e.preventDefault(); execute(sel); }
      };
      root.querySelector('.cmdk')?.addEventListener('mousedown', (e) => { if (e.target.classList.contains('cmdk')) cleanup(); });
      input.oninput = () => { const q = input.value.toLowerCase(); filtered = actions.filter((a) => (a.n + a.g).toLowerCase().includes(q)); sel = 0; draw(); };
      document.addEventListener('keydown', key);
      input.focus(); draw();
    }

    function openShortcuts() {
      const list = (MW.S.catalog && MW.S.catalog.shortcuts) || [];
      const rows = [];
      const seen = new Set();
      const addRow = (k, d) => { const key = String(k) + '|' + String(d); if (!k || seen.has(key)) return; seen.add(key); rows.push([k, d]); };
      for (const [k, d] of list) addRow(k, d);
      addRow('Ctrl+Shift+P', '全局搜索 / 命令面板（可搜容器设置、AVG、时间轴命令）');
      addRow('Ctrl+E', '导出工程 / 视频（全模式统一）');
      addRow('Ctrl+Alt+E / Ctrl+Alt+Q', '普通模式媒体页：固定预览 / 解除固定预览');
      addRow('Alt+V', '粘贴属性（普通模式媒体 / 角色差分）');
      addRow('Alt+Shift+V', '专业模式：添加视频轨');
      addRow('Alt+M', 'AVG 模式：循环切换四视图');
      addRow('Ctrl+F', '当前界面查找 / 搜索（全模式统一）');
      addRow('Ctrl+Z / Ctrl+Y 或 Ctrl+Shift+Z', '撤销 / 重做（全模式统一）');
      addRow('/（容器设置）', '聚焦搜索框；Esc 清空全部筛选');
      addRow('↑↓←→ / Home / End（容器设置）', '移动选中卡片；Space 上场/候场；Enter 编辑；Delete 删除');
      addRow('Ctrl/Shift+点击（容器设置）', '多选容器，批量上场/候场、替换、锁定、复制、删除');
      addRow('拖动（容器设置）', '拖素材到卡片替换；拖卡片左侧手柄调整图层顺序；拖快捷素材芯片跨容器替换');
      try {
        for (const c of MW.Commands?.list?.() || []) {
          // Mode-specific tools consume keys directly; the help table must not require an executable palette action.
          if (!c.keys?.length) continue;
          const keys=c.keys.map(k=>MW.Commands.formatKey(k).replace('ArrowLeft','←').replace('ArrowRight','→').replace('Space','空格'));
          addRow(keys.join(' / '), c.title + (c.category ? ' · ' + c.category : ''));
        }
      } catch (_) {}
      open({
        title: '快捷键', eyebrow: 'Shortcuts', size: 'narrow',
        body: `<div class="kv-table"><table>${rows.map(([k, d]) => `<tr><td><span class="kbd">${esc(k)}</span></td><td>${esc(d)}</td></tr>`).join('')}
          <tr><td><span class="kbd">Ctrl+Shift+P</span></td><td>全局搜索 / 命令面板</td></tr>
          <tr><td><span class="kbd">Ctrl+K</span></td><td>时间轴：在播放头添加编辑点（裁切片段）</td></tr>
          <tr><td><span class="kbd">Ctrl+Shift+K</span></td><td>时间轴：裁切播放头穿过的所有轨道片段</td></tr>
          <tr><td><span class="kbd">Alt+拖拽</span></td><td>时间轴：复制片段并移动到目标位置（原片段保留）</td></tr>
          <tr><td><span class="kbd">Ctrl+C / X / V</span></td><td>时间轴：复制 / 剪切选中片段，Ctrl+V 粘贴到播放头</td></tr>
          <tr><td><span class="kbd">M / Shift+M / Ctrl+Shift+M</span></td><td>时间轴：在播放头打标记 / 跳到下一标记 / 上一标记（双击标尺也能打标）</td></tr>
          <tr><td><span class="kbd">S</span></td><td>时间轴：开关吸附（拖动时按住 Ctrl 临时取消吸附）</td></tr>
          <tr><td><span class="kbd">+ / - / \</span></td><td>时间轴：放大 / 缩小 / 适应全片</td></tr>
          <tr><td><span class="kbd">Ctrl+S</span></td><td>保存工程</td></tr>
          <tr><td><span class="kbd">Ctrl+E</span></td><td>导出</td></tr>
          <tr><td><span class="kbd">Ctrl+Z</span></td><td>撤销（在输入框里是浏览器原生撤销）</td></tr>
          <tr><td><span class="kbd">Ctrl+Shift+Z</span></td><td>重做</td></tr>
          <tr><td><span class="kbd">←→ / Shift+←→</span></td><td>前后 1 帧 / 5 帧；Alt+←→ 前后 5 秒</td></tr>
          <tr><td><span class="kbd">1 / 2 / 3 / 4 / 5</span></td><td>普通 / 专业 / AVG / 演出台 / 战斗剧本</td></tr>
          <tr><td><span class="kbd">?</span></td><td>按住查看当前可用的快捷键，Esc 返回</td></tr></table></div>`,
      });
    }




    return { showContext, installNativeContextMenu, openCmdk, openShortcuts };
  }

  MW.Features.Dialogs.createContextCmdk = createContextCmdk;
})();
