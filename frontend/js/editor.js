/* 摸工坊 · 剧本坞：段落视图 + 源码视图 */
(function () {
  'use strict';
  const MW = window.MW;
  const { $, $$, esc, clamp } = MW;

  let editing = null;
  let codeBaseline = null;
  let codeTouched = false;
  let followLineNo = 0;
  let codeFollowLine = 0;
  let progressLine = 0, progressBar = null;
  let editorRev = 0;
  // 本句声音条目（名称 + 时长）与「定位剧本位置」的高亮范围都在这里维护
  const SoundChips = MW.Features.Editor.createSoundChips(MW);
  MW.SoundChips = SoundChips;

  const ICO = {
    background: 'image', animation: 'user', bubble: 'bubble', music: 'music',
    set: 'settings', move: 'arrow-up', table: 'note', wait: 'clock', dice: 'dice',
    hitpoint: 'heart', clear: 'eraser', comment: 'note', raw: 'text',
    fx: 'wand', camera: 'camera', weather: 'weather', prop: 'wand', title: 'text',
  };

  function init() {
    new ResizeObserver(() => {
      const list = $('#scriptList');
      if (!page || MW.S.mode !== 'pro' || editing || !list.clientWidth) return;
      // 切回专业模式时列表会先按旧布局排一遍、再被压成最终高度，中间浏览器可能把滚动清零；
      // 这里记着「回来要落在哪一句」，尺寸稳定后重新落位，不跳回第一行
      const jump = pendingReveal; pendingReveal = 0;
      page.lo = page.hi = -1;
      drawPage(jump);
    }).observe($('#scriptList'));
    $('#scriptList').addEventListener('scroll',()=>{
      // 程序自己设置的滚动位置不清掉待落位目标；只有用户滚动才放弃本次定位。
      const top=$('#scriptList').scrollTop;
      if(top > 0 && Math.abs(top - lastAutoScroll) > 1) pendingReveal = 0;
      if(!scrollRAF)scrollRAF=requestAnimationFrame(()=>{scrollRAF=0;drawPage();});
    },{passive:true});
    $('#scriptList').addEventListener('click', onListClick);
    $('#scriptList').addEventListener('dblclick', onListDblClick);
    $('#scriptList').addEventListener('contextmenu', onListContext);
    if (MW.ScriptCardDrop) MW.ScriptCardDrop.attach($('#scriptList'));
    $('#scriptList').addEventListener('keydown', (e) => {
      if (e.isComposing || e.keyCode === 229 || e.ctrlKey || e.metaKey || e.altKey) return;
      // 卡片内正编辑的输入框（行内改台词 textarea / 内联输入框）不拦截 Tab，保留原生光标与焦点行为
      const tag = (e.target.tagName || '').toLowerCase();
      if (tag === 'input' || tag === 'textarea' || tag === 'select' || e.target.isContentEditable || e.target.classList.contains('inline-edit')) return;
      const cur = e.target.closest?.('.srow');
      if (!cur || cur.classList.contains('chapter') || cur.classList.contains('blank')) return;
      if (e.key === 'Tab' && !e.shiftKey) {
        // 鼠标点选卡片后焦点在 body 或卡片上：按 Tab 弹出该卡片的快捷选项菜单（Shift+Tab 保留原生焦点后退）
        e.preventDefault(); e.stopPropagation();
        MW.selectLine(Number(cur.dataset.line), { seek: false });
        openCardTabMenu(cur, Number(cur.dataset.line));
        return;
      }
      if (editing) return;
      const rows = Array.from($('#scriptList').querySelectorAll('.srow'));
      const idx = rows.indexOf(cur);
      if (idx < 0) return;
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        const next = rows[clamp(idx + (e.key === 'ArrowDown' ? 1 : -1), 0, rows.length - 1)];
        if (next) { next.setAttribute('tabindex', '0'); next.focus({ preventScroll: true }); next.scrollIntoView({ block: 'nearest' }); MW.selectLine(Number(next.dataset.line), { seek: true }); }
      } else if (e.key === 'Enter') {
        e.preventDefault();
        cur.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
      }
    });
    // 鼠标点击卡片后焦点通常留在 body（列表容器无焦点），在窗口级兜底接住「选中卡片按 Tab」
    window.addEventListener('keydown', (e) => {
      if (e.key !== 'Tab' || e.shiftKey || e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.defaultPrevented || e.isComposing || e.keyCode === 229) return;
      if (MW.S.mode !== 'pro' || MW.S.ui.dock !== 'script' || document.body.dataset.guide === '1') return;
      if (editing || document.querySelector('#ctxRoot .ctx-menu, #modalRoot.open, #rglPopup:not([hidden]), #tlClipPop:not([hidden]), .inline-edit, #rglEditor:focus-within, dialog[open]')) return;
      const t = e.target;
      if (!t || t === document.body || t === document.documentElement || t.id === 'scriptList' || t.classList?.contains('srow')) {
        // 若点击过卡片则 e.target 可能是卡片内的 span/div（冒泡后 target 为具体元素），统一处理：
        const activeRow = (t && t.closest && t.closest('#scriptList .srow'))
          || document.querySelector('#scriptList .srow.selected')
          || (MW.S.selection.line ? document.querySelector(`#scriptList .srow[data-line="${MW.S.selection.line}"]`) : null);
        if (!activeRow || activeRow.classList.contains('chapter') || activeRow.classList.contains('blank')) return;
        // 不劫持正落在普通按钮/链接/其他面板上的键盘 Tab 焦点遍历
        if (t && t !== document.body && t.closest && t.closest('input, textarea, select, [contenteditable="true"], #scriptSearchWrap, #inspBody, #codeInput, .wb-tabs, .dock-tabs')) return;
        e.preventDefault();
        const ln = Number(activeRow.dataset.line);
        MW.selectLine(ln, { seek: false });
        openCardTabMenu(activeRow, ln);
      }
    });
    // 点击卡片时给卡片一个 -1 tabindex 并聚焦它，让「选中态」和键盘焦点都落在当前卡片上
    $('#scriptList').addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      if (e.target.closest('button, input, textarea, select, .inline-edit')) return;
      const row = e.target.closest('.srow');
      if (!row || row.classList.contains('chapter') || row.classList.contains('blank')) return;
      row.setAttribute('tabindex', '-1');
      try { row.focus({ preventScroll: true }); } catch (_) {}
    });
    $('#lineConflictBanner').addEventListener('click', onLineConflictAction);
    const searchEl = $('#scriptSearch');
    let codeFindIdx = -1, codeFindQuery = '';
    const jumpCodeMatch = (dir = 1) => {
      const ta = $('#codeInput');
      const q = (searchEl.value || '').trim().toLowerCase();
      if (!ta || !q) return;
      const hay = ta.value.toLowerCase();
      const hits = [];
      let pos = 0;
      while ((pos = hay.indexOf(q, pos)) >= 0) { hits.push(pos); pos += Math.max(1, q.length); }
      if (!hits.length) { codeFindIdx = -1; MW.toast(`源码中未找到「${searchEl.value.trim()}」`, 'warn', 1500); return; }
      if (q !== codeFindQuery) { codeFindQuery = q; codeFindIdx = dir > 0 ? 0 : hits.length - 1; }
      else codeFindIdx = (codeFindIdx + dir + hits.length) % hits.length;
      const at = hits[codeFindIdx];
      ta.setSelectionRange(at, at + q.length);
      const lineNo = ta.value.slice(0, at).split('\n').length;
      revealCode({ from: lineNo, to: lineNo });
      searchEl.title = `匹配 ${codeFindIdx + 1} / ${hits.length}（Enter 下一处 · Shift+Enter 上一处 · Esc 关闭）`;
    };
    searchEl.addEventListener('input', (e) => {
      if (e.isComposing) return;
      MW.S.ui.search = e.target.value;
      codeFindQuery = ''; codeFindIdx = -1;
      if (MW.S.ui.dock === 'code') {
        if (e.target.value.trim()) jumpCodeMatch(1);
        else searchEl.title = '';
      } else {
        render({ soft: false });
      }
    });
    searchEl.addEventListener('compositionend', (e) => {
      MW.S.ui.search = e.target.value;
      if (MW.S.ui.dock !== 'code') render({ soft: false });
      else if (e.target.value.trim()) jumpCodeMatch(1);
    });
    searchEl.addEventListener('keydown', (e) => {
      if (e.isComposing || e.keyCode === 229) return;
      if (e.key === 'Escape') {
        e.preventDefault(); e.stopPropagation();
        searchEl.value = ''; MW.S.ui.search = ''; codeFindQuery = ''; codeFindIdx = -1;
        $('#scriptSearchWrap').hidden = true;
        const fb = $('#findBtn'); if (fb) { fb.classList.remove('active'); fb.setAttribute('aria-pressed', 'false'); }
        render({ soft: false });
      } else if (e.key === 'Enter' && MW.S.ui.dock === 'code') {
        e.preventDefault();
        jumpCodeMatch(e.shiftKey ? -1 : 1);
      }
    });
    $('#filterToggle').addEventListener('click', () => {
      MW.S.ui.filterIssues = !MW.S.ui.filterIssues;
      const ft = $('#filterToggle');
      ft.classList.toggle('active', MW.S.ui.filterIssues);
      ft.setAttribute('aria-pressed', String(!!MW.S.ui.filterIssues));
      render({ soft: false });
    });
    $('#addLineBtn').addEventListener('click', openInsertMenu);
    $('#addFxBtn').addEventListener('click', () => MW.Perf && MW.Perf.openAt ? MW.Perf.openAt(MW.S.selection.line) : MW.Dialogs.openFxPalette(MW.S.selection.line));
    const closeSearch = () => {
      searchEl.value = ''; MW.S.ui.search = ''; codeFindQuery = ''; codeFindIdx = -1;
      searchEl.title = '';
      $('#scriptSearchWrap').hidden = true;
      const fb = $('#findBtn'); if (fb) { fb.classList.remove('active'); fb.setAttribute('aria-pressed', 'false'); }
      render({ soft: false });
    };
    $('#scriptSearchClear')?.addEventListener('click', closeSearch);
    $('#findBtn').addEventListener('click', () => {
      const w = $('#scriptSearchWrap');
      w.hidden = !w.hidden;
      const fb = $('#findBtn');
      if (fb) { fb.classList.toggle('active', !w.hidden); fb.setAttribute('aria-pressed', String(!w.hidden)); }
      if (!w.hidden) { searchEl.focus(); searchEl.select(); }
    });
    $('#scriptFollowBtn')?.addEventListener('click', () => MW.FollowPlay?.toggle());
    $$('.dock-tab').forEach((b) => b.addEventListener('click', () => { commitCodeBaseline(); setMode(b.dataset.dock); }));
    const codeTa = $('#codeInput');
    codeTa.addEventListener('input', onCodeInput);
    codeTa.addEventListener('compositionend', onCodeInput);
    codeTa.addEventListener('scroll', syncCodeScroll);
    codeTa.addEventListener('focus', () => { codeBaseline = { doc: MW.S.doc, snap: MW.historyDoc() }; codeTouched = false; });
    codeTa.addEventListener('blur', commitCodeBaseline);
    codeTa.addEventListener('keydown', (e) => {
      if (e.isComposing || e.keyCode === 229) return;
      if (e.key === 'Tab' && !e.altKey) {
        e.preventDefault(); e.stopPropagation();
        const s = codeTa.selectionStart, end = codeTa.selectionEnd;
        const val = codeTa.value;
        const ls = val.lastIndexOf(String.fromCharCode(10), s - 1) + 1;
        let le = val.indexOf(String.fromCharCode(10), end); if (le < 0) le = val.length;
        // Ctrl+Tab：强制插入制表符缩进，便于精确对齐
        if (e.ctrlKey || e.metaKey) {
          codeTa.setRangeText(String.fromCharCode(9), s, end, 'end');
          onCodeInput({ isComposing: false });
          return;
        }
        const multiLine = val.slice(s, end).includes(String.fromCharCode(10));
        // 单行且行首无缩进时，Shift+Tab 也可退掉光标正前方的空格/Tab（像常规编辑器退格）
        if (e.shiftKey && !multiLine && !/^(?:	| )/.test(val.slice(ls, le)) && /(?:	| +)$/.test(val.slice(ls, s))) {
          const pre = val.slice(ls, s).match(/(	| +)$/)[0];
          codeTa.setRangeText('', s - pre.length, s, 'end');
          onCodeInput({ isComposing: false });
          return;
        }
        if (multiLine || e.shiftKey) {
          const block = val.slice(ls, le).split(String.fromCharCode(10));
          let dS = 0, dE = 0;
          const next = block.map((ln, i) => {
            if (e.shiftKey) {
              const m = ln.match(/^(?:	| {1,4})/);
              const cut = m ? m[0].length : 0;
              if (i === 0) dS -= cut;
              dE -= cut;
              return ln.slice(cut);
            }
            if (i === 0) dS += 2;
            dE += 2;
            return '  ' + ln;
          }).join(String.fromCharCode(10));
          codeTa.setRangeText(next, ls, le, 'preserve');
          const ns = Math.max(ls, s + dS);
          const ne = Math.max(ns, end + (s === end ? dS : dE));
          codeTa.setSelectionRange(ns, ne);
          onCodeInput({ isComposing: false });
        } else {
          codeTa.setRangeText('  ', s, end, 'end');
          onCodeInput({ isComposing: false });
        }
      } else if ((e.ctrlKey || e.metaKey) && e.key === '/') {
        e.preventDefault();
        const s = codeTa.selectionStart, end = codeTa.selectionEnd, val = codeTa.value;
        const ls = val.lastIndexOf('\n', s - 1) + 1;
        let le = val.indexOf('\n', end); if (le < 0) le = val.length;
        const block = val.slice(ls, le).split('\n');
        const allComment = block.every((ln) => /^\s*#/.test(ln));
        const next = block.map((ln) => allComment ? ln.replace(/^(\s*)#\s?/, '$1') : '# ' + ln).join('\n');
        codeTa.setRangeText(next, ls, le, 'select');
        onCodeInput({ isComposing: false });
      }
    });
    const codeGutter = $('#codeGutter');
    if (codeGutter) {
      // 仅双击行号跳转到对应台词，避免单击误触；跳转时锁定当前滚动位置并保留整行高亮色块。
      codeGutter.addEventListener('dblclick', (e) => {
        const numEl = e.target.closest?.('.ln');
        const n = Number(numEl?.dataset.line || numEl?.textContent?.trim());
        if (!Number.isInteger(n) || n < 1) return;
        e.preventDefault();
        const prevTop = codeTa.scrollTop, prevLeft = codeTa.scrollLeft;
        locateMark = { from: n, to: n };
        MW.selectLine(n, { seek: true });
        paintCode();
        if (codeTa.scrollTop !== prevTop) codeTa.scrollTop = prevTop;
        if (codeTa.scrollLeft !== prevLeft) codeTa.scrollLeft = prevLeft;
        syncCodeScroll();
      });
    }
    codeTa.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      const rect = codeTa.getBoundingClientRect();
      const cs = getComputedStyle(codeTa);
      const padTop = parseFloat(cs.paddingTop) || 8;
      const lh = parseFloat(cs.lineHeight) || 21;
      const total = codeTa.value.split('\n').length;
      const line = clamp(Math.floor((e.clientY - rect.top + codeTa.scrollTop - padTop) / lh) + 1, 1, total);
      MW.selectLine(line, { seek: true });
      MW.showContext?.(e.clientX, e.clientY, [
        { label: `预览第 ${line} 行画面`, icon: 'eye', action: () => MW.Stage.showLinePreview?.(line, { x: e.clientX + 12, y: e.clientY + 12, pinned: true, playVoice: true }) },
        { sep: true },
        { label: '剪切', icon: 'cut-list', kbd: 'Ctrl+X', action: () => { try { document.execCommand('cut'); } catch (_) {} } },
        { label: '复制', icon: 'copy', kbd: 'Ctrl+C', action: () => { try { document.execCommand('copy'); } catch (_) {} } },
        { label: '粘贴', icon: 'copy', kbd: 'Ctrl+V', action: async () => { try { const t = await navigator.clipboard.readText(); codeTa.setRangeText(t, codeTa.selectionStart, codeTa.selectionEnd, 'end'); onCodeInput({ isComposing: false }); } catch (_) { MW.toast('请按 Ctrl+V 粘贴', 'warn', 1500); } } },
        { label: '全选', icon: 'list-checks', kbd: 'Ctrl+A', action: () => { codeTa.focus(); codeTa.select(); } },
      ]);
    });
    for(const ev of ['compiled','doc','line-conflicts'])MW.on(ev,change=>{
      if(change?.willCompile||change?.kind==='appearance')return;
      editorRev++;
      if(change?.kind==='text'&&MW.S.mode==='pro'&&!editing){
        if(MW.S.ui.dock==='code'&&document.activeElement===$('#codeInput'))return;
        if(MW.S.ui.dock==='script'&&updateDialogueCard(change))return;
      }
      render({soft:false});
    });
    MW.on('project',()=>{editorRev++;page=null;SoundChips.forget();locateMark=null;codeBaseline=null;codeTouched=false;editing=false;});
    MW.on('selection',event=>{
      if(editing||MW.S.mode!=='pro'||MW.S.ui.dock!=='script')return;
      if(event?.reveal && MW.S.selection.line)revealLine(MW.S.selection.line);
      markSelected();
    });
    MW.on('command-language', () => {
      editorRev++;
      commitCodeBaseline();
      if (MW.S.ui.dock==='code' && MW.S.doc) MW.CommandZh.switchInput($('#codeInput'), MW.S.doc.rgl);
      render({soft:false});
    });
    MW.on('mode', () => {
      if (MW.S.mode==='pro' && MW.S.ui.dock==='script' && MW.S.selection.line) {
        pendingReveal = MW.S.selection.line;
        setTimeout(() => {
          if (!pendingReveal) return;
          const targetLine = pendingReveal;
          pendingReveal = 0;
          if (MW.S.mode!=='pro' || MW.S.ui.dock!=='script' || !page) return;
          const idx = page.rows.findIndex(r => r.line === targetLine);
          if (idx >= page.lo && idx < page.hi && page.html != null) return;
          page.lo=page.hi=-1; drawPage(MW.S.selection.line);
        }, 500);
      }
      if (MW.S.mode!=='pro') { pendingReveal = 0; syncFollowBtn(); return; }
      const runRender = () => {
        if (MW.S.mode !== 'pro') return;
        render({soft:false,jump:page?.selected!==MW.S.selection.line?MW.S.selection.line:0});
        syncFollowBtn();
        if (MW.S.playing && MW.S.ui.dock==='script') followToLine(MW.FollowPlay?.line());
        else paintFollow();
        paintCodeFollow(true);
      };
      if (MW.scheduleModeRender) MW.scheduleModeRender(runRender); else runRender();
    });
    MW.on('playhead-line', seg => {
      if (!seg || MW.S.mode!=='pro') return;
      if (MW.S.ui.dock==='script') followToLine(seg.line);
      else if (MW.S.ui.dock==='code') paintCodeFollow(true);
    });
    MW.on('playing', () => {
      syncFollowBtn();
      if (MW.S.playing && MW.S.mode==='pro' && MW.S.ui.dock==='script') followToLine(MW.FollowPlay?.line());
      else paintFollow();
      paintProgress();
      paintCodeFollow(true);
    });
    MW.on('tick', () => { paintProgress(); paintCodeFollow(); });
    MW.on('follow-play', () => {
      syncFollowBtn();
      if (MW.S.playing && MW.S.mode==='pro' && MW.S.ui.dock==='script' && MW.FollowPlay?.on) followToLine(MW.FollowPlay.line());
      else paintFollow();
      paintCodeFollow(true);
    });
    syncFollowBtn();
    render({ soft: false });
  }

  function setMode(mode) {
    const list = $('#scriptList');
    // 切走卡片视图前记下滚动位置：display:none 会把它清零，切回来时接着看
    if (MW.S.ui.dock === 'script' && mode !== 'script' && list) savedScroll = list.scrollTop;
    MW.S.ui.dock = mode;
    $$('.dock-tab').forEach((b) => b.classList.toggle('active', b.dataset.dock === mode));
    $('#scriptView').hidden = mode !== 'script';
    $('#codeView').hidden = mode !== 'code';
    if (mode === 'code') renderCode();
    else {
      if (mode === 'script') locateMark = null;
      render({ soft: false, restoreScroll: mode === 'script' ? savedScroll : null });
      if (MW.S.mode==='pro' && MW.S.playing && MW.FollowPlay?.on) followToLine(MW.FollowPlay.line());
      else paintFollow();
      paintCodeFollow(mode === 'code');
    }
    syncFollowBtn();
    MW.Stage.resize();
  }
  let savedScroll = null;

  /* ---------------- 段落视图 ---------------- */
  // 提词板上只挂可视行附近的卡片。保留完整行号和筛选结果，快速滚动、跨模式跳行都能定位原文。
  let page, scrollRAF=0, pendingReveal=0, lastAutoScroll=-1;
  // 未上屏的卡片按种类估算，已经浏览的用真实高度。二分找行，不能用同一行高去除滚动量。
  const edState = {
    get codeBaseline() { return codeBaseline; }, set codeBaseline(v) { codeBaseline = v; },
    get codeFollowLine() { return codeFollowLine; }, set codeFollowLine(v) { codeFollowLine = v; },
    get codeTouched() { return codeTouched; }, set codeTouched(v) { codeTouched = v; },
    get editing() { return editing; }, set editing(v) { editing = v; },
    get editorRev() { return editorRev; }, set editorRev(v) { editorRev = v; },
    get followLineNo() { return followLineNo; }, set followLineNo(v) { followLineNo = v; },
    get lastAutoScroll() { return lastAutoScroll; }, set lastAutoScroll(v) { lastAutoScroll = v; },
    get locateMark() { return locateMark; }, set locateMark(v) { locateMark = v; },
    get page() { return page; }, set page(v) { page = v; },
    get pendingReveal() { return pendingReveal; }, set pendingReveal(v) { pendingReveal = v; },
    get progressBar() { return progressBar; }, set progressBar(v) { progressBar = v; },
    get progressLine() { return progressLine; }, set progressLine(v) { progressLine = v; },
  };
  const { offsets, rowAt, cardHTML, updateDialogueCard, paintProgress, listShell, drawPage, updateLineConflictBanner, onLineConflictAction, render, updateCount, diagSoft, rowHTML, rowActions, dialogRow, commentRow, commandRow, diagRow, fixesFor, startTextEdit } = MW.Features.Editor.createScriptCards({
    MW,
    st: edState,
    SoundChips,
    clamp,
    esc,
    markSelected: (...a) => markSelected(...a),
    renderCode: (...a) => renderCode(...a),
    revealLine: (...a) => revealLine(...a),
    $,
  });
  const { onListClick, onListDblClick, onListContext, openCardTabMenu, defaultSpeaker, defaultBg, openRowMenu, openInsertMenu, applyFix } = MW.Features.Editor.createScriptListEvents({
    MW,
    render: (...a) => render(...a),
    startTextEdit: (...a) => startTextEdit(...a),
    $,
  });
  const { renderCode, onCodeInput, commitCodeBaseline, paintCode, tokenize, syncCodeScroll, paintLocateBand, codeFollowActive, playingSeg, paintCodeFollow, revealCodeFollow, paintCodeFollowBand, markSelected, followEnabled, syncFollowBtn, paintFollow, followToLine, locateScriptLine } = MW.Features.Editor.createScriptCode({
    MW,
    st: edState,
    clamp,
    esc,
    drawPage: (...a) => drawPage(...a),
    revealCode: (...a) => revealCode(...a),
    setMode: (...a) => setMode(...a),
    $,
    $$,
  });
  /* ---------------- 列表交互 ---------------- */
  /* ---------------- 源码视图 ---------------- */
  MW.locateScriptLine = locateScriptLine;

  /** 「定位剧本位置」要高亮的整句范围（源码视图）；改源码或切回卡片视图就清掉 */
  let locateMark = null;
  /** 把源码滚到能看见这一句：已经在视野里就不动，不打断用户自己的滚动 */
  function revealCode(mark) {
    const ta = $('#codeInput');
    if (!ta || !mark) return;
    const from = Number(Array.isArray(mark) ? mark[0] : mark.from) || 0;
    const to = Number(Array.isArray(mark) ? mark[1] : mark.to) || from;
    if (!from) return;
    const style = getComputedStyle(ta);
    const lh = parseFloat(style.lineHeight) || 21;
    const padTop = parseFloat(style.paddingTop) || 0;
    const top = padTop + (from - 1) * lh, bottom = padTop + to * lh;
    const view = ta.clientHeight, cur = ta.scrollTop;
    if (top >= cur && bottom <= cur + view) { syncCodeScroll(); return; }
    ta.scrollTop = clamp(top - view * 0.35, 0, Math.max(0, ta.scrollHeight - view));
    syncCodeScroll();
  }
  MW.EditorLocate = { reveal: revealCode,
    get range() { return locateMark; },
    /** 给源码视图换了一篇剧本后重新套用高亮（行号可能变了） */
    refresh() { if (locateMark) { paintCode(); revealCode(locateMark); } } };

  function revealLine(line){
    // 记录最近一次显式定位目标：列表尺寸随后变化（切模式/拖坞/字体回流）时 ResizeObserver 仍落回这一行。
    if (line) pendingReveal = line;
    drawPage(line);
    const list=$('#scriptList'),row=list.querySelector(`.srow[data-line="${line}"]`);
    if(!row||!list.clientHeight)return;
    const r=row.getBoundingClientRect(),v=list.getBoundingClientRect();
    if(r.top<v.top)list.scrollTop+=r.top-v.top;
    else if(r.bottom>v.bottom)list.scrollTop+=Math.min(r.top-v.top,r.bottom-v.bottom);
    lastAutoScroll=list.scrollTop;
  }
  MW.Editor = {
    init, render, setMode,
    locateLine: locateScriptLine,
    scrollToLine: revealLine,
    get mode() { return MW.S.ui.dock; },
  };
})();
