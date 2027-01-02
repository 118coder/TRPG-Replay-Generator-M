/* Layer: feature (avgstudio)
 * Responsibility: AVG gap insertion, block/tab context menus, and source line locator.
 * Depends on: injected ctx from avg-studio.js controller.
 * Exposes: MW.Features.AvgStudio.createAvgMenus(ctx) -> { insertGap, gapContextInfo, openGapMenu, doInsert, blockMenu, openCardTabMenuAvg, locateSource }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.AvgStudio = MW.Features.AvgStudio || {};

  function createAvgMenus(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, A, S, closeMenus, copyProps, deleteSelected, duplicateSelected, followLine,
      moveBlock, openInsertMenu, pasteProps, showHelp, blockByLine, blockOf, buildModel, firstCast,
      playSelected, render, renderInspector, revealIn, startTextEditAvg,
      $,
    } = ctx;

    function insertGap(afterLine, text, label) {
      closeMenus();
      return MW.insertLine(afterLine, text, label).then(() => {
        MW.AVG.enter();
        MW.selectLine(afterLine + 1, { seek: false });
      });
    }
    function gapContextInfo(x, y) {
      const list = st.blocksEl.querySelector('.avg-block-list');
      if (!list) return null;
      const cards = [...list.querySelectorAll('[data-blk]')];
      if (!cards.length) {
        const last = st.blocks.length ? st.blocks[st.blocks.length - 1].line : 0;
        return { list, afterLine: last };
      }
      let before = null, after = null;
      for (const el of cards) {
        const r = el.getBoundingClientRect();
        if (y < r.top) { before = el; break; }
        if (y <= r.bottom) {
          if (y < r.top + r.height / 2) before = el; else after = el;
          break;
        }
        after = el;
      }
      const below = before && blockByLine(Number(before.dataset.line));
      const above = after && blockByLine(Number(after.dataset.line));
      const afterLine = below ? below.line - 1 : (above ? above.line : (st.blocks.length ? st.blocks[st.blocks.length - 1].line : 0));
      return { list, before: below || null, after: above || null, afterLine };
    }
    function openGapMenu(x, y, afterLine) {
      const rows = MW.lines();
      let speaker = '';
      for (let i = Math.min(afterLine, rows.length) - 1; i >= 0; i--) {
        const p = MW.parseLine(rows[i]);
        if (p.speakers?.[0]?.name) { speaker = p.speakers[0].name; break; }
      }
      if (!speaker) for (let i = Math.max(0, afterLine); i < rows.length; i++) {
        const p = MW.parseLine(rows[i]);
        if (p.speakers?.[0]?.name) { speaker = p.speakers[0].name; break; }
      }
      if (!speaker) speaker = firstCast();
      const bg = (S.summary?.mediaByType?.Background || [])[0] || 'black';
      const items = [
        { label: '在此处插入台词', icon: 'bubble', action: () => insertGap(afterLine, `[${speaker}]:新台词`, '插入台词') },
        { label: '插入背景切换', icon: 'image', action: () => insertGap(afterLine, `<background>:${bg}`, '插入背景') },
        { label: '插入演出/指令…', icon: 'wand', action: () => openInsertMenu(x, y, { afterLine }) },
      ];
      MW.showContext(x, y, items);
    }
    function doInsert(ci, ri) {
      const item=st.insertMenu?.cols[ci]?.items[ri];
      if (!item) return;
      const gapAt = st.insertMenu && Number.isInteger(st.insertMenu.at) ? st.insertMenu.at : null;
      const anchor = gapAt != null
        ? (blockByLine(gapAt) || blockByLine(gapAt + 1) || blockOf(A.anchor || A.preview.blockId))
        : (blockByLine(S.selection.line) || blockOf(A.anchor || A.preview.blockId));
      // 无锚点（未按行选中、刚进 AVG 等）时插到开头，绝不回退到末行——
      // 否则「在开头加指令」会被插到剧本末尾并跳过去。
      const anchorLine = gapAt != null ? gapAt : anchor ? anchor.line : 0;
      if (item.act==='exp' || item.act==='pos') {
        closeMenus();if (!anchor?.parsed.speakers?.length) return MW.toast('先点一句对白','warn');
        if(item.act==='exp')MW.CharStage.openCharStudio(anchor.parsed.speakers[0].name);
        else {const pos=$('.pos-cell',st.inspectorEl);pos?.scrollIntoView({block:'center'});pos?.focus();}return;
      }
      if(item.act==='pip'){closeMenus();MW.Timeline.openAddVideo('video.insert');return;}
      if(['背景视频','整屏视频'].includes(item.name)){closeMenus();MW.Timeline.openAddVideo(item.name==='背景视频'?'video.bg':'video.play');return;}
      if (item.act === 'stage') {
        closeMenus();
        if (anchor) MW.selectLine(anchor.line, { seek: false });
        if (MW.Perf && MW.Perf.openAt) MW.Perf.openAt(anchorLine);
        return;
      }
      if(item.hub){closeMenus();return MW.ShowHub.open(item.hub,anchorLine);}
      if (item.continuous) {
        const speaker = anchor?.parsed?.speakers?.[0]?.name || firstCast();
        st.continuous = { speaker };
        MW.toast(`进入连续对话：${speaker} · 换行沿用角色，空行 Enter 退出`);
        closeMenus(); return;
      }
      const media=S.summary?.mediaByType||{};
      const speaker = anchor?.parsed?.speakers?.[0];
      const bound = MW.charInfo(speaker?.name || firstCast(), speaker?.subtype)?.animation;
      const animation = media.Animation?.includes(bound) ? bound : media.Animation?.[0];
      if (item.needsAnimation && !animation) { closeMenus(); return MW.toast('请先在素材库添加立绘', 'warn'); }
      let text = (item.needsAnimation ? item.text(animation) : item.text()).replace('host=主角','host='+(speaker?.name||firstCast())).replace('背景名',media.Background?.[0] || 'black').replace('音乐名',media.BGM?.[0] || 'stop');
      if(item.name==='演出段·开始') text+='\n<perf>:end';
      closeMenus(); MW.insertLine(anchorLine, text, '插入指令').then(()=>{MW.AVG.enter();MW.selectLine(anchorLine+1)});
    }
    function blockMenu(x, y) {
      const lines = A.selected.map(blockOf).filter(Boolean).map((b) => b.line).sort((a, b) => a - b);
      const start = lines[0], end = lines.at(-1);
      const block = S.tl?.blocks.find((b) => b.firstLine <= start && b.lastLine >= end);
      const overlap = S.tl?.blocks.some((b) => b.firstLine <= end && b.lastLine >= start);
      const toggleGroup = () => {
        if (A.debug || !start) return;
        MW.mutateScript((a) => {
          if (block) { a.splice(block.lastLine - 1, 1); a.splice(block.firstLine - 1, 1); }
          else { a.splice(end, 0, '<perf>:end'); a.splice(start - 1, 0, `<perf>:start,name=演出${start}`); }
        }, block ? '解散演出段' : '包成演出段', { select: block ? block.firstLine : start + 1 }).then(() => MW.AVG.enter());
      };
      // 与专业模式共用同一套卡片右键条目，模式差异通过回调/扩展项注入。
      const items = MW.ScriptCard.menuItems({
        lines,
        line: start,
        previewPlay: () => playSelected(),
        previewFrame: (n) => MW.Stage?.showLinePreview?.(n, { x: x + 12, y: y + 8, pinned: true, playVoice: true }),
        locate: (n) => MW.locateScriptLine?.(n),
        insertLine: (n) => MW.insertLine(n, `[${firstCast()}]:新台词`, '插入台词'),
        insertBg: (n) => MW.insertLine(n, `<background>:${(S.summary?.mediaByType?.Background || [])[0] || 'black'}`, '插入背景'),
        fx: (n) => (MW.Perf && MW.Perf.openAt ? MW.Perf.openAt(n) : MW.Dialogs.openFxPalette(n)),
        stageEdit: (n) => MW.Composer?.editTimeline?.(n),
        middle: [
          { label: block ? '解散演出段（保留内容）' : `第 ${start}–${end} 行包成演出段`, icon: 'layers', disabled: !block && overlap, action: toggleGroup },
        ],
        duplicate: () => duplicateSelected(),
        duplicateKbd: 'Ctrl+D',
        move: (dir) => moveBlock(dir),
        moveKbd: true,
        copyProps: () => copyProps(),
        pasteProps: () => pasteProps(),
        pasteDisabled: !st.clipboardProps,
        shortcuts: () => showHelp(),
        remove: () => deleteSelected(),
      });
      MW.showContext(x, y, items);
    }
    /** 卡片快捷选项菜单（与专业模式同一套条目）：卡片视图选中一张卡片按 Tab 弹出，返回 true 表示已消费 */
    function openCardTabMenuAvg(targetEl) {
      if (!st.built || S.mode !== 'avg' || A.debug || A.view !== 'card') return false;
      if (typeof MW.showContext !== 'function') return false;
      if (document.querySelector('#ctxRoot .ctx-menu')) return true;
      const list = $('.avg-block-list', st.blocksEl) || st.blocksEl;
      let el = targetEl && targetEl.closest ? targetEl.closest('.avg-blk') : null;
      if (!el) el = list.querySelector('.avg-blk.selected');
      // 没有选中任何卡片时不抢 Tab：交回键盘层走原来的「插入菜单」分支
      if (!el) return false;
      const blkId = el.dataset.blk;
      const blk = blockOf(blkId) || blockByLine(Number(el.dataset.line));
      if (!blk) return false;
      const line = blk.line;
      // 点选/键盘焦点落在未选中卡片上时，先同步选中态（不整表重绘，保留当前滚动位置与菜单锚点）
      if (!A.selected.includes(blkId)) {
        A.selected = [blkId]; A.anchor = A.preview.blockId = blkId;
        list.querySelectorAll('.avg-blk.selected').forEach((x) => { x.classList.remove('selected'); x.setAttribute('aria-selected', 'false'); });
        el.classList.add('selected'); el.setAttribute('aria-selected', 'true');
        renderInspector();
      }
      if (S.selection.line !== line) MW.selectLine(line, { seek: false });
      const r = el.getBoundingClientRect();
      const x = Math.max(r.left + 40, r.right - 190);
      const y = r.bottom - 4;
      el.classList.add('mw-tab-menu-owner');
      const cleanup = () => {
        el.classList.remove('mw-tab-menu-owner');
        document.removeEventListener('pointerdown', onDocDown, true);
      };
      const onDocDown = (ev) => {
        if (!document.getElementById('ctxRoot')?.contains(ev.target)) cleanup();
      };
      setTimeout(() => document.addEventListener('pointerdown', onDocDown, true), 0);
      const items = MW.ScriptCard.quickMenu({
        line,
        rect: r,
        editText: (n) => {
          const card = list.querySelector(`.avg-blk[data-blk="${blkId}"]`) || el;
          const text = card && card.querySelector('.mw-card-text');
          const target = blockByLine(n) || blk;
          if (text && target) startTextEditAvg(text, target);
          else {
            const field = card && card.querySelector('[data-edit], [data-edit-raw], [data-avg-raw], .blk-blank');
            if (field) field.focus();
          }
        },
        previewFrame: (n) => MW.Stage?.showLinePreview?.(n, { x: r.left + 14, y: r.bottom + 6, pinned: true, playVoice: true }),
        insertAbove: (n, text, label) => MW.insertLineBefore(n, text, label).then(() => { if (S.mode === 'avg') MW.AVG.enter(); }),
        insertBelow: (n, text, label) => MW.insertLine(n, text, label).then(() => { if (S.mode === 'avg') { MW.AVG.enter(); MW.selectLine(n + 1, { seek: false }); } }),
        duplicate: () => duplicateSelected(),
        move: (n, dir) => moveBlock(dir),
        remove: () => deleteSelected(),
        speaker: () => firstCast(),
        bgName: () => (S.summary?.mediaByType?.Background?.[0] || 'black'),
      });
      MW.showContext(x, y, items);
      // 聚焦第一项（编辑台词），按 Tab 弹出后可直接 ↑↓/Tab 移动、Enter 立即执行
      const focusFirstItem = () => {
        if (!document.querySelector('#ctxRoot .ctx-menu')) return;
        const first = document.querySelector('#ctxRoot .ctx-menu button.ctx-item:not([disabled])');
        if (first && first.isConnected && !first.disabled) first.focus({ preventScroll: true });
      };
      focusFirstItem();
      setTimeout(focusFirstItem, 50);
      return true;
    }
    /** 「定位剧本位置」：切到 AVG 自己的源码视图，打开这一句所在的页签，滚过去并把整句高亮 */
    function locateSource(line) {
      const target = Math.max(1, Number(line) || 0);
      if (!S.doc || target > MW.lines().length) return false;
      buildModel();
      const mark = MW.ScriptCard.sentenceRange(target);
      const row = st.blocks.find((b) => b.line >= mark.from && b.line <= mark.to) || blockByLine(target);
      if (row) {
        if (!st.searchText) followLine(row);
        A.selected = [row.id]; A.anchor = A.preview.blockId = row.id;
      }
      st.locateMark = mark; st.locateDoc = S.doc.rgl;
      // 切到「源码」视图看高亮；这是一次性的导航，不改用户保存的视图偏好
      A.view = 'text';
      MW.selectLine(row ? row.line : target, { seek: true });
      render();
      const list = $('.avg-block-list', st.blocksEl);
      const el = list && list.querySelector('.avg-blk-text.locate');
      if (list && el) revealIn(list, el);
      return true;
    }

    return { insertGap, gapContextInfo, openGapMenu, doInsert, blockMenu, openCardTabMenuAvg, locateSource };
  }

  MW.Features.AvgStudio.createAvgMenus = createAvgMenus;
})();
