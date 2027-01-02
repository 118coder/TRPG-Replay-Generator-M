/* 摸工坊 · 回声工坊交互完整复刻：RGL 可编辑剧本区 + TAE 文本联想引擎
 * 依据官方 GUI_Snippets.py、GUI_CodeView.py、RGLRightClick 逐条移植。
 * 设计原则：菜单和编辑区支持中文显示，提交时还原官方 RGL 语法。
 */
(function () {
  'use strict';
  const root = typeof MW === 'undefined' ? null : MW;
  if (!root) return;

  const esc = root.esc;

  /* ============ 编辑器功能模块：高亮 / 补全上下文 / 补全候选（features/editor/，须在 rgl-editor.js 之前加载） ============ */
  const editorFeatures = root.Features && root.Features.Editor;
  if (!editorFeatures || !editorFeatures.createRglHighlight || !editorFeatures.createRglContext || !editorFeatures.createRglCompletion) {
    console.error('rgl-editor: 缺少 features/editor 模块（rgl-highlight.js / rgl-context.js / rgl-completion.js），请在 rgl-editor.js 之前引入');
    return;
  }
  const { highlightLine } = editorFeatures.createRglHighlight({ MW: root, esc });
  const { contextOf } = editorFeatures.createRglContext({ MW: root });
  const { SNIPPETS: S, charRows, charNames, subTypes, customCols, mediaDefs, mediaNames, menuItems } =
    editorFeatures.createRglCompletion({ MW: root });

  /* ============ Tab 补全统一说明字典（已抽离至 js/domain/command-docs.js） ============ */
  const COMMAND_DOCS = (MW.CommandDocs && MW.CommandDocs.COMMAND_DOCS) || {};
  const docForItem = (ctx, it) => (MW.CommandDocs && MW.CommandDocs.docForItem ? MW.CommandDocs.docForItem(ctx, it) : null);

  /* ============ 编辑器主类 ============ */
  let editor = null;

  // 从上到下：编辑、播放与配音、输出、批量操作。图标、朗读名称与按键说明只维护一份。
  const railGroups = [
    [['save','save','保存工程','Ctrl+S'], ['undo','undo','撤销','Ctrl+Z'], ['redo','redo','重做','Ctrl+Y'],
      ['find','search','查找与替换','Ctrl+F']],
    [['templates','sparkle','演出组合模板'],['dialogue','duet','多人互动编排'],['preview','play','在专业模式播放预览'], ['magic','sliders-horizontal','音效魔术与节奏音']],
    [['exportpr','cut-list','导出 PR 工程（XML）'], ['exportvideo','film','导出视频']],
    [['asteriskAdd','star-add','添加语音合成星标'], ['asteriskDel','star-remove','移除语音合成星标'],
      ['intelImport','import','智能导入剧本']],
  ];
  function railHTML() {
    return railGroups.map(group=>group.map(([action,icon,label,key])=>`
      <button type="button" data-ract="${action}" aria-label="${label}" tabindex="${action==='save'?0:-1}"
        ${key?`aria-keyshortcuts="${key.replace('Ctrl','Control')}"`:''}>
        <svg aria-hidden="true" focusable="false"><use href="#i-${icon}"/></svg>
      </button>`).join('')).join('<span class="rgl-rail-sep" aria-hidden="true"></span>');
  }

  function mount(host, opts) {
    if (!host) return null;
    opts = opts || {};
    const popup = document.querySelector('#rglPopup') || document.createElement('div');
    popup.className='rgl-popup'; popup.id='rglPopup'; popup.hidden=true;
    document.body.appendChild(popup);
    host.innerHTML = `
      <div class="rgl-editor" id="rglEditor">
        <div class="rgl-gutter" id="rglGutter"></div>
        <div class="rgl-area">
          <pre class="rgl-highlight" id="rglHighlight" aria-hidden="true"></pre>
          <textarea class="rgl-input" id="rglInput" aria-label="剧本正文" spellcheck="false" autocomplete="off" wrap="off"></textarea>
        </div>
        <div class="rgl-rail" role="toolbar" aria-label="剧本工具" aria-orientation="vertical">${railHTML()}</div>
        <div class="rgl-tool-hint" aria-hidden="true" hidden><span></span><kbd></kbd></div>
      </div>
      <div class="rgl-findbar" id="rglFindBar" role="search" aria-label="查找与替换" hidden>
        <div class="rgl-findbar-row">
          <label class="rgl-find-label" for="rglFindQ">查找：</label>
          <input id="rglFindQ" aria-label="查找" placeholder="">
          <label class="rgl-find-regex" title="正则表达式"><input type="checkbox" id="rglRegex"><span>正则</span></label>
          <button type="button" data-ract="findNext">查找</button>
          <button type="button" class="rgl-find-close" data-ract="findClose" aria-label="关闭查找" title="关闭查找"><svg><use href="#i-close"/></svg></button>
        </div>
        <div class="rgl-findbar-row">
          <label class="rgl-find-label" for="rglFindR">替换：</label>
          <input id="rglFindR" aria-label="替换为" placeholder="">
          <button type="button" data-ract="replace">替换</button>
          <button type="button" data-ract="replaceAll">全部替换</button>
          <span class="rgl-find-sp" aria-hidden="true"></span>
        </div>
        <span id="rglFindInfo" class="rgl-findinfo" aria-live="polite"></span>
      </div>`;

    const input=host.querySelector('#rglInput'), hl=host.querySelector('#rglHighlight');
    const gutter=host.querySelector('#rglGutter'), findbar=host.querySelector('#rglFindBar');
    const rail=host.querySelector('.rgl-rail'), hint=host.querySelector('.rgl-tool-hint');
    const tools=Array.from(rail.querySelectorAll('button'));
    const readOnly=!!opts.readOnly;
    input.readOnly=rail.hidden=readOnly;

    let searchQ = '', searchRe = false, hits = [], hitCur = -1, activeLine = 0;
    let hist = [], hpos = -1, histTimer = null;
    const events = new AbortController();
    const owner=root.S.doc, episode=root.S.source?.episode;
    const alive = () => !events.signal.aborted && input.isConnected &&
      (readOnly || (root.S.doc===owner && root.S.source?.episode===episode));
    function position() {
      return {start:input.selectionStart, end:input.selectionEnd, dir:input.selectionDirection,
        top:input.scrollTop, left:input.scrollLeft};
    }
    const undoTool=rail.querySelector('[data-ract="undo"]'), redoTool=rail.querySelector('[data-ract="redo"]');
    function historyTools(pending=false) {
      undoTool.setAttribute('aria-disabled',String(!pending && hpos<=0));
      redoTool.setAttribute('aria-disabled',String(pending || hpos>=hist.length-1));
    }
    function pushHistory() {
      clearTimeout(histTimer); histTimer=null;
      const state={value:input.value, ...position()};
      if (hist[hpos]?.value===state.value) { Object.assign(hist[hpos],state); historyTools(); return; }
      hist.length=hpos+1;
      hist.push(state);
      if (hist.length>200) hist.shift();
      hpos=hist.length-1; historyTools();
    }
    function scheduleHistory() {
      if (readOnly) return;
      clearTimeout(histTimer);
      histTimer=setTimeout(pushHistory,450); historyTools(true);
    }
    function snapshot() { if (!readOnly) pushHistory(); }
    function resetHistory() { hist=[]; hpos=-1; pushHistory(); }
    function restore(state, focus=true) {
      if (focus) input.focus({preventScroll:true});
      input.setSelectionRange(state.start,state.end,state.dir);
      input.scrollTop=state.top; input.scrollLeft=state.left;
      syncScroll();
    }
    // 浏览器重写 value 会先定位到文末。普通操作只改目标区间；历史与批量操作共用位置恢复。
    function replaceRange(from, to, text, state, focus=true, relocation) {
      if (readOnly || !alive()) return;
      closePopup(); snapshot();
      input.setRangeText(text,from,to,'preserve');
      input.setSelectionRange(state.start,state.end,state.dir);
      commit(relocation?.forward); refresh(); restore(state,focus); updateActiveLine();
      if (focus && state.start===state.end) revealCaret();
      pushHistory();
      if(relocation)hist[hpos].relocation=relocation;
    }
    function replaceSelection(text) {
      text=text.replace(/\r\n?/g,'\n');
      const st=position(), end=st.start+text.length;
      replaceRange(st.start,st.end,text,{...st,start:end,end});
    }
    function replaceRows(value) {
      if (value===input.value) return;
      replaceRange(0,input.value.length,value,root.CommandZh.mapSelection(input.value,value,position()));
    }
    function applyHistory(dir) {
      if (readOnly) return;
      closePopup(); snapshot();
      const state=hist[hpos+dir];
      if (!state) return;
      const relocate=dir<0?hist[hpos].relocation?.back:state.relocation?.forward;
      hpos+=dir; historyTools();
      input.value=state.value;
      input.setSelectionRange(state.start,state.end,state.dir);
      commit(relocate); refresh(); restore(state); updateActiveLine();
    }

    // 查找、跳转、替换都消费同一份匹配。区间有序，绘制时逐行前进，不逐行遍历所有命中。
    let searchValue, searchPattern, invalidSearch=false;
    function lineRanges() {
      const pattern=(searchRe?'r':'s')+searchQ, val=input.value;
      if (pattern===searchPattern && val===searchValue) return hits;
      searchValue=val; searchPattern=pattern; invalidSearch=false; hits=[]; hitCur=-1;
      if (!searchQ) return hits;
      if (searchRe) {
        let re;
        try { re=new RegExp(searchQ,'g'); } catch { invalidSearch=true; return hits; }
        for (const m of val.matchAll(re)) {
          if (!m[0]) continue;
          hits.push({start:m.index,end:m.index+m[0].length,captures:m.slice(1)});
        }
      } else {
        let i=0;
        while ((i=val.indexOf(searchQ,i))!==-1) {
          hits.push({start:i,end:i+searchQ.length}); i+=searchQ.length;
        }
      }
      if (hits.length) hitCur=0;
      return hits;
    }
    function renderLine(line, start, ranges, first) {
      if (!ranges || !ranges.length) return highlightLine(line);
      // 把命中区间切成片段，命中段包 mark；未命中段照常着色
      let out = '', pos = 0;
      const end = start + line.length;
      for (let idx=first; idx<ranges.length && ranges[idx].start<end; idx++) {
        const r=ranges[idx];
        const a = Math.max(r.start, start) - start;
        const b = Math.min(r.end, end) - start;
        if (a > pos) out += highlightLine(line.slice(pos, a));
        out += `<mark class="rgl-hit${r === hits[hitCur] ? ' cur' : ''}">${esc(line.slice(a, b))}</mark>`;
        pos = b;
      }
      if (pos < line.length) out += highlightLine(line.slice(pos));
      return out || '&nbsp;';
    }
    // 刷新高亮时顺带记录行首。光标、弹层、试听和跳转共用，不再反复切分光标前的全文。
    const starts=[];
    function lineNumber(pos) {
      let lo=0, hi=starts.length;
      while (lo<hi) {
        const mid=(lo+hi)>>>1;
        if (starts[mid]<=pos) lo=mid+1; else hi=mid;
      }
      return Math.max(1,lo);
    }
    let painted=[],paintedSearch=false,paintedErrors=new Set(),paintedActive=-1;
    function refresh() {
      const lines=input.value.split('\n'),ranges=lineRanges(),errors=new Set(currentErrors||[]);
      const searching=!!ranges.length;
      // 不让短词或正则把几十万处匹配同时展开成 DOM；仍可查找和替换所有命中。
      const paintedRanges=ranges.length>2000 ? ranges.slice(Math.max(0,hitCur-1000),Math.max(0,hitCur-1000)+2000) : ranges;
      const same=painted.length===lines.length&&hl.childElementCount===lines.length&&gutter.childElementCount===lines.length;
      let h='',g='',off=0,first=0;
      starts.length=lines.length;
      for(let i=0;i<lines.length;i++){
        starts[i]=off;
        const n=i+1,line=lines[i],err=errors.has(n);
        if(!same||painted[i]!==line||searching||paintedSearch){
          while (first<paintedRanges.length && paintedRanges[first].end<=off) first++;
          const html=renderLine(line,off,paintedRanges,first);
          if(same)hl.children[i].innerHTML=html;
          else h+='<span>'+html+'</span>\n';
        }
        if(!same||paintedErrors.has(n)!==err||((n===activeLine)!==(n===paintedActive))){
          const cls=`ln${n===activeLine?' active':''}${err?' err':''}`,title=err?'这一行有语法错误':'右键预览该行';
          if(same){gutter.children[i].className=cls;gutter.children[i].title=title;}
          else g+=`<div class="${cls}" data-line="${n}" title="${title}">${n}</div>`;
        }
        off+=line.length+1;
      }
      if(!same){hl.innerHTML=h;gutter.innerHTML=g;}
      painted=lines;paintedSearch=searching;paintedErrors=errors;paintedActive=activeLine;
      syncScroll();updateInfo();
    }
    function updateInfo() {
      const info = findbar.querySelector('#rglFindInfo');
      if (info) info.textContent = invalidSearch ? '正则无效' : searchQ ? (hits.length ? `${hitCur + 1}/${hits.length}` : '0/0') : '';
    }
    const area=input.parentElement;
    function syncScroll() {
      hl.scrollTop=input.scrollTop; hl.scrollLeft=input.scrollLeft; gutter.scrollTop=input.scrollTop;
      area.style.setProperty('--rgl-scroll',input.scrollTop+'px');
      area.style.setProperty('--rgl-row',String(activeLine-1));
    }
    let lastEdit=0;
    function commit(relocation) {
      if (readOnly || !root.S.doc || !alive()) return;
      if (root.S.doc.rgl === root.CommandZh.source(input)) return;
      if (Date.now()-lastEdit>900 || root.S.undo.at(-1)?.label!=='普通模式编辑') root.mark('普通模式编辑');
      lastEdit=Date.now(); root.commitSource(input,relocation);
      root.S.ui.dirty = true;
      root.scheduleCompile && root.scheduleCompile();
    }
    function load() {
      closePopup();
      if (!root.S.doc && opts.value == null) return;
      root.CommandZh.load(input, opts.value != null ? String(opts.value) : String(root.S.doc.rgl || ''));

      input.setSelectionRange(0,0); input.scrollTop=input.scrollLeft=0;
      resetHistory();
      activeLine = 1;
      refresh();
      if (opts.onLoaded) opts.onLoaded(input.value);
    }
    function setActive(n) {
      n = Math.max(0, Number(n) || 0);
      if (n===activeLine) {
        if (!readOnly && root.S.selection?.line!==n) opts.onLine?.(n);
        return;
      }
      activeLine = n;
      area.style.setProperty('--rgl-row',String(n-1));
      if (opts.onLine) opts.onLine(n);
      gutter.children[paintedActive-1]?.classList.remove('active');
      gutter.children[n-1]?.classList.add('active');paintedActive=n;
    }
    function updateActiveLine() {
      setActive(lineNumber(input.selectionStart));
    }
    function rowStart(text,pos) { return pos ? text.lastIndexOf('\n',pos-1)+1 : 0; }
    function rowEnd(text,pos) { const end=text.indexOf('\n',pos); return end<0 ? text.length : end; }
    function insert(snippet, cpos, forceLine) {
      if (readOnly || !alive()) return;
      const st=position(), text=input.value, from=rowStart(text,st.start), to=rowEnd(text,st.end);
      const prefix=forceLine?'':text.slice(from,st.start), suffix=forceLine?'':text.slice(st.end,to);
      const row=prefix+snippet+suffix, view=root.CommandZh.show(root.CommandZh.read(row));
      // 有些模板的落点故意跨过右侧已有的括号，但不能跨到下一行。
      const pos=prefix.length+(forceLine ? snippet.length : (cpos??snippet.length));
      const caret=from+root.CommandZh.locate(row,view,Math.min(row.length,pos));
      replaceRange(from,to,view,{...st,start:caret,end:caret});
    }
    let choices=[], choice=-1, choiceDocs=[];
    const rglState = {
      get activeLine() { return activeLine; }, set activeLine(v) { activeLine = v; },
      get choice() { return choice; }, set choice(v) { choice = v; },
      get choiceDocs() { return choiceDocs; }, set choiceDocs(v) { choiceDocs = v; },
      get choices() { return choices; }, set choices(v) { choices = v; },
      get ctxMenu() { return ctxMenu; }, set ctxMenu(v) { ctxMenu = v; },
      get hitCur() { return hitCur; }, set hitCur(v) { hitCur = v; },
      get hits() { return hits; }, set hits(v) { hits = v; },
      get invalidSearch() { return invalidSearch; }, set invalidSearch(v) { invalidSearch = v; },
      get painted() { return painted; }, set painted(v) { painted = v; },
      get searchQ() { return searchQ; }, set searchQ(v) { searchQ = v; },
      get searchRe() { return searchRe; }, set searchRe(v) { searchRe = v; },
    };
    const { updatePopupDoc, choose, popupKey, openPopup, closePopup, openShow, runAct, tryTab, caretRect, revealCaret, placePopup, selectLine, moveLine, splitLine } = MW.Features.Editor.createRglPopup({
      MW,
    st: rglState,
    alive,
    events,
    input,
    popup,
    readOnly,
    starts,
    insert: (...a) => insert(...a),
    lineNumber: (...a) => lineNumber(...a),
    position: (...a) => position(...a),
    replaceRange: (...a) => replaceRange(...a),
    restore: (...a) => restore(...a),
    rowEnd: (...a) => rowEnd(...a),
    rowStart: (...a) => rowStart(...a),
    setActive: (...a) => setActive(...a),
    syncScroll: (...a) => syncScroll(...a),
    updateActiveLine: (...a) => updateActiveLine(...a),
      esc,
      root,
      contextOf: (...a) => contextOf(...a),
      docForItem: (...a) => docForItem(...a),
      mediaDefs: (...a) => mediaDefs(...a),
      menuItems: (...a) => menuItems(...a),
    });
    const { syncSearch, nextHit, doFind, replaceOne, openFind, closeFind, indentLines, handleKey } = MW.Features.Editor.createRglFindKeys({
      MW,
    st: rglState,
    alive,
    getEditor: () => editor,
    chrT: (...a) => chrT(...a),
    findbar,
    input,
    rail,
    readOnly,
    starts,
    applyHistory: (...a) => applyHistory(...a),
    caretRect: (...a) => caretRect(...a),
    closePopup: (...a) => closePopup(...a),
    hideHint: (...a) => hideHint(...a),
    lineRanges: (...a) => lineRanges(...a),
    load: (...a) => load(...a),
    moveLine: (...a) => moveLine(...a),
    popupKey: (...a) => popupKey(...a),
    position: (...a) => position(...a),
    refresh: (...a) => refresh(...a),
    replaceRange: (...a) => replaceRange(...a),
    replaceSelection: (...a) => replaceSelection(...a),
    restore: (...a) => restore(...a),
    revealCaret: (...a) => revealCaret(...a),
    rowEnd: (...a) => rowEnd(...a),
    rowStart: (...a) => rowStart(...a),
    selectLine: (...a) => selectLine(...a),
    showLinePreview: (...a) => showLinePreview(...a),
    splitLine: (...a) => splitLine(...a),
    tryTab: (...a) => tryTab(...a),
    updateActiveLine: (...a) => updateActiveLine(...a),
      root,
    });
    // 官方 RGLRightClick：12 项菜单
    let ctxMenu = document.querySelector('#rglCtxMenu');
    if (!ctxMenu) {
      ctxMenu = document.createElement('div');
      ctxMenu.className = 'rgl-popup rgl-ctx'; ctxMenu.id = 'rglCtxMenu'; ctxMenu.hidden = true;
      document.body.appendChild(ctxMenu);
    }
    const CTX_ITEMS = [
      ['复制', 'Ctrl+C', () => { input.focus(); document.execCommand('copy'); }],
      ['粘贴', 'Ctrl+V', async () => { try { const t = await navigator.clipboard.readText(); if (t && alive()) replaceSelection(t); } catch (err) { root.toast && root.toast('浏览器不允许直接读取剪贴板，请按 Ctrl+V', 'warn'); } }],
      ['剪切', 'Ctrl+X', () => { input.focus(); document.execCommand('cut'); }],
      ['全选', 'Ctrl+A', () => { input.focus(); input.select(); }], ['—'],
      ['撤回', 'Ctrl+Z', () => applyHistory(-1)], ['重做', 'Ctrl+Y', () => applyHistory(1)], ['—'],
      ['上移', 'Alt+↑', () => moveLine(-1)], ['下移', 'Alt+↓', () => moveLine(1)],
      ['拆分', 'Alt+回车', () => splitLine()], ['—'],
      ['保存', 'Ctrl+S', () => root.saveProject && root.saveProject()],
      ['刷新', 'Ctrl+R', () => { load(); root.toast && root.toast('已从项目重新载入剧本'); }],
      ['查找替换', 'Ctrl+F', () => openFind()],
    ];
    function lineAtMouseEvent(e) {
      if (!e || typeof e.clientY !== 'number') return activeLine || 1;
      const rect = input.getBoundingClientRect();
      const cs = getComputedStyle(hl);
      const padTop = parseFloat(cs.paddingTop) || 8;
      const lh = parseFloat(cs.lineHeight) || 20;
      const relY = e.clientY - rect.top + input.scrollTop - padTop;
      return Math.max(1, Math.min(starts.length, Math.floor(relY / lh) + 1));
    }
    let ctxLine = 0, ctxRedrawRAF = 0;
    function drawCtxPreview() {
      if (ctxMenu.hidden || !ctxLine || !root.Stage?.resolveLineFrame) return;
      const cv = ctxMenu.querySelector('canvas.lp-canvas');
      if (!cv) return;
      const info = root.Stage.resolveLineFrame(ctxLine);
      root.Stage.renderFrame(cv, info.frame);
    }
    function openCtx(e) {
      e.preventDefault();
      closePopup();
      ctxLine = lineAtMouseEvent(e);
      if (input.selectionStart === input.selectionEnd) {
        setActive(ctxLine);
      }
      const info = root.Stage?.resolveLineFrame ? root.Stage.resolveLineFrame(ctxLine) : { seg: null, frame: 0, exact: false };
      const fps = root.S?.tl?.fps || 30;
      const timeMeta = info.seg
        ? `${info.exact ? '' : `延续第 ${info.seg.line} 行 · `}句首帧 ${Math.round(info.start ?? info.frame)} · 整句预览帧 ${Math.round(info.frame)} · ${root.fmtTime ? root.fmtTime(info.frame, fps) : ''}`
        : '暂无画面段';
      ctxMenu.innerHTML = `
        <div class="rgl-ctx-preview" role="button" tabindex="0" title="点击固定预览第 ${ctxLine} 行的整句画面（定位时从句首开始）">
          <canvas class="lp-canvas" width="288" height="162"></canvas>
          <div class="rgl-ctx-meta"><b>第 ${ctxLine} 行整句画面</b><span>${esc(timeMeta)}</span></div>
        </div>
        <button data-ci="previewFrame">预览 / 定位到舞台<span>Alt+P</span></button>
        <div class="rgl-sep"></div>
        ${CTX_ITEMS.map((it) => it[0] === '—'
          ? '<div class="rgl-sep"></div>'
          : `<button data-ci="${CTX_ITEMS.indexOf(it)}">${esc(it[0])}<span>${esc(it[1])}</span></button>`).join('')}`;
      if (readOnly) for (const b of ctxMenu.querySelectorAll('button[data-ci]')) {
        const item=CTX_ITEMS[+b.dataset.ci];
        if (item && !['复制','全选','查找替换'].includes(item[0])) b.disabled=true;
      }
      ctxMenu.onkeydown=ev=>{
        const buttons=Array.from(ctxMenu.querySelectorAll('button:enabled'));
        const i=buttons.indexOf(ev.target);
        if (ev.key==='Escape') { ctxMenu.hidden=true; input.focus({preventScroll:true}); }
        else if (ev.key==='ArrowDown' || ev.key==='ArrowUp') {
          const next=ev.key==='ArrowDown' ? i+1 : (i<=0 ? buttons.length-1 : i-1);
          buttons[next%buttons.length].focus();
        } else if (ev.key==='Enter' || ev.key===' ') {
          ev.stopPropagation();
          if (i>=0) return;
          ev.target.click();
        } else return;
        ev.preventDefault(); ev.stopPropagation();
      };
      ctxMenu.hidden = false;
      drawCtxPreview();
      const mr = ctxMenu.getBoundingClientRect();
      ctxMenu.style.left = Math.max(8, Math.min(e.clientX, window.innerWidth - mr.width - 8)) + 'px';
      ctxMenu.style.top = Math.max(8, Math.min(e.clientY, window.innerHeight - mr.height - 8)) + 'px';
      const triggerPreview = (ev) => {
        ev.preventDefault();
        const line = ctxLine || activeLine || 1;
        ctxMenu.hidden = true;
        showLinePreview(e, line, { pinned: true, playVoice: true });
      };
      ctxMenu.querySelector('.rgl-ctx-preview').onclick = triggerPreview;
      ctxMenu.querySelector('button[data-ci="previewFrame"]').onclick = triggerPreview;
      ctxMenu.querySelectorAll('button[data-ci]').forEach((b) => {
        if (b.dataset.ci === 'previewFrame') return;
        b.onclick = (ev) => { ev.preventDefault(); const fn = CTX_ITEMS[+b.dataset.ci][2]; if (fn) fn(); ctxMenu.hidden = true; };
      });
    }

    /* 行号/剧本右键当帧画面预览（复用 MW.Stage.showLinePreview） */
    let previewLineNo = 0;
    let previewPinned = false;
    function clearPreviewGutter() {
      previewPinned = false;
      previewLineNo = 0;
      gutter.querySelectorAll('.ln').forEach((g) => g.classList.remove('preview'));
    }
    function showLinePreview(e, n, opts = {}) {
      previewLineNo = n;
      previewPinned = opts.pinned !== false;
      gutter.querySelectorAll('.ln').forEach((g) => g.classList.toggle('preview', +g.dataset.line === n));
      if (root.Stage?.showLinePreview) {
        root.Stage.showLinePreview(n, {
          x: (e?.clientX ?? 220) + 14,
          y: (e?.clientY ?? 120) + 12,
          pinned: previewPinned,
          playVoice: !!opts.playVoice,
          onClose: clearPreviewGutter,
        });
      }
    }
    function hideLinePreview(force) {
      if (previewPinned && !force) return;
      root.Stage?.hideLinePreview?.();
      clearPreviewGutter();
    }

    input.addEventListener('beforeinput',e=>{
      closePopup();
      if (e.inputType==='historyUndo' || e.inputType==='historyRedo') {
        e.preventDefault(); applyHistory(e.inputType==='historyUndo'?-1:1);
      } else if (!histTimer && !e.isComposing) snapshot();
    });
    input.addEventListener('compositionstart',()=>{ closePopup(); snapshot(); });
    input.addEventListener('input',e=>{ if (!e.isComposing) { scheduleHistory(); commit(); } refresh(); updateActiveLine(); });
    input.addEventListener('compositionend',()=>{ scheduleHistory(); commit(); refresh(); updateActiveLine(); });
    input.addEventListener('scroll',()=>{ syncScroll(); if (!popup.hidden) placePopup(); });
    input.addEventListener('blur',closePopup);
    input.addEventListener('keyup',updateActiveLine);
    input.addEventListener('click',()=>{ updateActiveLine(); closePopup(); ctxMenu.hidden=true; });
    input.addEventListener('contextmenu',openCtx);
    const chrT = () => String.fromCharCode(9);
    // Tab / Shift+Tab 缩进与反缩进：多行选区时逐行加减 2 空格，保留选区范围
    // 提示放在滚动栏之外，小窗口滚到最后一项时也不裁字。
    function showHint(button) {
      const rect=button.getBoundingClientRect(), parent=hint.parentElement.getBoundingClientRect();
      hint.firstElementChild.textContent=button.getAttribute('aria-label');
      const key=button.getAttribute('aria-keyshortcuts');
      hint.lastElementChild.hidden=!key;
      hint.lastElementChild.textContent=key?.replace('Control','Ctrl')||'';
      hint.hidden=false;
      hint.style.top=Math.max(3,Math.min(parent.height-hint.offsetHeight-4,rect.top-parent.top+(rect.height-hint.offsetHeight)/2))+'px';
    }
    function hideHint() { hint.hidden=true; }
    rail.addEventListener('pointerover',e=>{
      const b=e.target.closest('button');
      if (b && e.pointerType!=='touch') showHint(b); else hideHint();
    });
    rail.addEventListener('pointerleave',hideHint);
    rail.addEventListener('focusout',hideHint);
    rail.addEventListener('scroll',()=>{
      if (rail.contains(document.activeElement) && document.activeElement.matches(':focus-visible')) showHint(document.activeElement);
      else hideHint();
    });
    rail.addEventListener('focusin',e=>{
      for (const b of tools) b.tabIndex=b===e.target?0:-1;
      showHint(e.target);
    });
    rail.addEventListener('mousedown',e=>{ if (e.target.closest('button')) e.preventDefault(); });
    rail.addEventListener('keydown',e=>{
      const i=tools.indexOf(e.target), key=e.key;
      if (i<0 || e.isComposing) return;
      if ((e.ctrlKey || e.metaKey) && ['z','y','f','s'].includes(key.toLowerCase())) { handleKey(e); return; }
      if (key==='Enter' || key===' ') { e.stopPropagation(); return; }
      if (key==='Escape') input.focus({preventScroll:true});
      else if (key==='Home' || key==='End') tools[key==='Home'?0:tools.length-1].focus();
      else if (key==='ArrowDown' || key==='ArrowUp') tools[(i+tools.length+(key==='ArrowDown'?1:-1))%tools.length].focus();
      else return;
      e.preventDefault(); e.stopPropagation();
    });
    function openSoundStudio(currentOnly=false){
      const st=position(),first=lineNumber(st.start),last=currentOnly?first:lineNumber(Math.max(st.start,st.end-1));
      root.SoundStudio.open(first,last,(raw,map)=>{
        if(!alive())return;
        const view=root.CommandZh.showScript(raw),rows=view.split('\n');
        const offset=pos=>{
          const i=lineNumber(pos)-1,j=map.get(i+1)-1;
          let col=pos-starts[i];
          const old=root.SoundMagic.split(input.value.slice(starts[i],rowEnd(input.value,pos))),next=root.SoundMagic.split(rows[j]);
          if(old&&next&&col>=old.prefix.length)col+=next.prefix.length-old.prefix.length;
          return (j?rows.slice(0,j).join('\n').length+1:0)+Math.min(col,rows[j]?.length||0);
        };
        const moved={...st,start:offset(st.start),end:offset(st.end)};
        moved.top+=(map.get(first)-first)*(parseFloat(getComputedStyle(input).lineHeight)||20);
        const back=new Map([...map].map(([old,next])=>[next,old]));
        const forward=Array.from({length:input.value.split('\n').length},(_,i)=>map.get(i+1)||0);
        const backward=Array.from({length:rows.length},(_,i)=>back.get(i+1)||0);
        replaceRange(0,input.value.length,view,moved,true,{forward,back:backward});
      });
    }
    rail.addEventListener('click',e=>{
      const b=e.target.closest('button[data-ract]');
      if (!b || readOnly || b.getAttribute('aria-disabled')==='true') return;
      hideHint(); closePopup();
      const a=b.dataset.ract;
      if(a==='templates'||a==='dialogue')openShow(a);
      else if (a==='find') openFind();
      else if (a === 'save') root.saveProject && root.saveProject();
      else if (a === 'undo') applyHistory(-1);
      else if (a === 'redo') applyHistory(1);
      else if (a === 'preview') {
        // 普通模式没有独立播放窗；借用专业模式的舞台播放
        root.setMode('pro');
        if (root.S.mode==='pro' && !root.S.playing) root.play();
      }
      else if(a==='magic')openSoundStudio();
      else if (a === 'exportpr') root.Dialogs.openExport('xml');
      else if (a === 'exportvideo') root.Dialogs.openExport('video');
      else if (a === 'asteriskAdd') addAsterisk();
      else if (a === 'asteriskDel') delAsterisk();
      else if (a === 'intelImport') { if (root.Dialogs && root.Dialogs.openImport) root.Dialogs.openImport(); }
    });
    gutter.addEventListener('click', (e) => {
      const ln = e.target.closest('.ln'); if (ln) selectLine(+ln.dataset.line);
    });
    gutter.addEventListener('dblclick', (e) => {
      const ln = e.target.closest('.ln'); if (!ln) return;
      showLinePreview(e, +ln.dataset.line, { pinned: true });
    });
    gutter.addEventListener('contextmenu', (e) => {
      const ln = e.target.closest('.ln'); if (!ln) return;
      e.preventDefault(); e.stopPropagation(); showLinePreview(e, +ln.dataset.line, { pinned: true, playVoice: true });
    });
    gutter.addEventListener('mousemove', (e) => {
      if (previewPinned) return;
      const ln = e.target.closest('.ln');
      if (!ln || +ln.dataset.line !== previewLineNo) hideLinePreview(false);
    });
    gutter.addEventListener('mouseleave', () => hideLinePreview(false));

    // 查找条：Enter 下一处、Shift+Enter 上一处。批量替换必须明确点击，不让快捷键误改全文。
    // 查找栏与编辑器同生共灭；不在 body 上保留已经切走的集。
    findbar.onclick = (ev) => {
      const b = ev.target.closest('[data-ract]');
      if (!b) return;
      const a = b.dataset.ract;
      if (a === 'findNext') doFind(false);
      else if (a === 'replace') replaceOne(false);
      else if (a === 'replaceAll') replaceOne(true);
      else if (a === 'findClose') closeFind();
    };
    const listen={signal:events.signal};
    findbar.addEventListener('keydown',ev=>{
      if (ev.isComposing || ev.keyCode===229) return;
      if (ev.key==='Escape') closeFind();
      else if (ev.key==='Enter' && ev.target.matches('#rglFindQ,#rglFindR')) doFind(ev.shiftKey);
      else return;
      ev.preventDefault(); ev.stopPropagation();
    },listen);
    findbar.addEventListener('input',()=>{ if (!findbar.hidden) { syncSearch(); refresh(); } },listen);
    for (const el of findbar.querySelectorAll('#rglFindR,[data-ract="replace"],[data-ract="replaceAll"]')) el.disabled=readOnly;

    // 官方星标：只给角色表 Voice != NA 的对话行加 {*}
    function addAsterisk() {
      snapshot();
      const lines = input.value.split('\n');
      let add = 0, miss = 0;
      const rows = charRows();
      const next = lines.map((line) => {
        const m = line.match(/^\[([^\]]+)\](?:[<〈][^>〉]+[>〉])*\\?[:：](.*)$/);
        if (!m) return line;
        if (/\{[^}]*\*[^}]*\}/.test(line)) return line;
        const first = m[1].split(',')[0].trim();
        const parts = first.split('.');
        const name = parts[0], sub = parts[1] || 'default';
        const row = rows.find((r) => r.Name === name && r.Subtype === sub) || rows.find((r) => r.Name === name);
        if (!row) { miss++; return line; }
        if (String(row.Voice || 'NA') === 'NA') return line;
        add++;
        return line + '{*}';
      });
      replaceRows(next.join('\n'));
      root.toast && root.toast(add ? `添加语音合成标记 ${add} 个${miss ? `；${miss} 行角色未定义` : ''}` : '没有可添加标记的角色', add ? 'ok' : 'warn');
    }
    function delAsterisk() {
      snapshot();
      let n = 0;
      const value = input.value.replace(/\{\*\}/g, () => { n++; return ''; }).replace(/\{\*;[^}]*\}/g, () => { n++; return ''; });
      replaceRows(value);
      root.toast && root.toast(n ? `移除星标 ${n} 个` : '没有找到星标', n ? 'ok' : 'warn');
    }

    let currentErrors = [];
    editor = {
      el: host, input, refresh, load, selectLine, tryTab, insert,
      getValue: () => input.value,
      focus: () => input.focus(),
      setDiagnostics: (errors) => {
        currentErrors = (errors || []).map((e) => Number(e.line)).filter((n) => n > 0);
        refresh();
      },
      setLine: (n) => {
        activeLine=Math.max(1,Math.min(starts.length,Math.trunc(Number(n))||1));
        refresh();
        const lh=parseFloat(getComputedStyle(input).lineHeight)||20, pos=starts[activeLine-1];
        input.setSelectionRange(pos,pos); input.scrollLeft=0;
        // 目标行已经在可视范围内时不强拉滚动位置，避免切模式/同步选中时编辑器跳动
        const lineTop=(activeLine-1)*lh, lineBottom=lineTop+lh;
        if(lineTop<input.scrollTop)input.scrollTop=Math.max(0,lineTop-2*lh);
        else if(lineBottom>input.scrollTop+input.clientHeight)input.scrollTop=Math.max(0,Math.min(input.scrollHeight-input.clientHeight,lineBottom-input.clientHeight+2*lh));
        syncScroll();
        const gl = gutter.querySelector(`.ln[data-line="${activeLine}"]`);
        if (gl) { gl.classList.add('flash'); setTimeout(() => gl.classList.remove('flash'), 650); }
      },
      getLine: () => activeLine,
      handleKey,
      keepView: () => {
        const state=position(), focused=document.activeElement;
        closePopup(); ctxMenu.hidden=true; hideHint();
        return () => {
          restore(state,focused===input);
          if (focused!==input && host.contains(focused)) focused.focus({preventScroll:true});
        };
      },
      destroy: () => {
        events.abort(); languageOff(); unsubscribe?.(); assetOff?.(); modeOff?.(); clearTimeout(histTimer);
        cancelAnimationFrame(ctxRedrawRAF); hideLinePreview(true);
        if (editor?.input===input) {
          closePopup(); popup.onmousedown=null; findbar.onclick=null;
          findbar.hidden=ctxMenu.hidden=true; ctxMenu.onkeydown=null; ctxMenu.replaceChildren(); editor=null;
        }
        host.replaceChildren();
      },
    };
    const languageOff = root.on('command-language', () => {
      if (!alive()) return;
      closePopup();
      snapshot();
      root.CommandZh.switchInput(input,readOnly?String(opts.value):root.S.doc.rgl);
      hist=hist.map(state=>{
        const value=root.CommandZh.showScript(root.CommandZh.readScript(state.value));
        return {...root.CommandZh.mapSelection(state.value,value,state),value};
      });
      refresh(); syncScroll();
    });
    const assetOff = root.on('asset-loaded', () => {
      if (!ctxMenu.hidden && !ctxRedrawRAF) {
        ctxRedrawRAF = requestAnimationFrame(() => { ctxRedrawRAF = 0; drawCtxPreview(); });
      }
    });
    const modeOff=root.on('mode',()=>{
      if (root.S.mode!=='normal') { closePopup(); hideHint(); ctxMenu.hidden=findbar.hidden=true; searchQ=''; }
    });
    const unsubscribe=root.on('doc',change=>{
      if(change?.workspace&&alive()&&!readOnly){hist=[];hpos=-1;clearTimeout(histTimer);load();return;}
      if (alive() && host.offsetParent && !readOnly && document.activeElement!==input && root.CommandZh.source(input)!==root.S.doc?.rgl) load();
    });
    load();
    return editor;
  }

  root.RGLEditor = {
    mount,
    highlightLine,
    contextOf,
    menuItems,
    charNames,
    subTypes,
    customCols,
    mediaNames,
    getInstance: () => editor,
    SNIPPETS: S,
    COMMAND_DOCS,
    docForItem,
    debugMenu: (type) => {
      const ed = editor; if (!ed) return false;
      const items = menuItems({ type });
      if (!items.length) return false;
      const popup = document.querySelector('#rglPopup');
      if (!popup) return false;
      popup.innerHTML = items.map((it, i) => it.header ? `<div class="rgl-head">${esc(it.header)}</div>`
        : it.seponly ? '<div class="rgl-sep"></div>'
          : `<button data-i="${i}">${esc(it.label)}</button>${it.sep ? '<div class="rgl-sep"></div>' : ''}`).join('');
      popup.hidden = false;
      popup.style.left = '260px'; popup.style.top = '180px';
      return true;
    },
  };
})();
