/* Layer: feature (avgstudio)
 * Responsibility: AVG follow-play indicator, tab bar, block cards HTML, inspector rendering, and inline text editing.
 * Depends on: injected ctx from avg-studio.js controller.
 * Exposes: MW.Features.AvgStudio.createAvgViews(ctx) -> { followEnabled, avgFollowReady, followBtnHTML, syncAvgFollowBtn, paintAvgFollow, scrollFollowAvg, paintAvgProgress, followPlayback, renderTabs, blocksHTML, renderInspector, startTextEditAvg }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.AvgStudio = MW.Features.AvgStudio || {};

  function createAvgViews(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, A, EMPTY, KIND_LABEL, S, VIEWS, actions, clamp,
      debounce, esc, fmtTime, jsonHTML, renpyHTML, blockByLine, blockInActiveTab, blockOf,
      buildModel, chapterOf, isTypingInAvg, locateHit, render, revealIn, syncPreviewPlayBtn, visibleBlocks,
      $, $$,
    } = ctx;

    function followEnabled() { return MW.FollowPlay?.on !== false; }
    function avgFollowReady() {
      // 正在按钮/输入框里（例如从卡片正文或检查器点开播放）也照常跟随，不因为焦点位置停住。
      return S.mode==='avg' && followEnabled() && MW.S.playing && !A.debug && !A.perfFullscreen &&
        !st.searchText && (A.view==='card'||A.view==='text');
    }
    function followBtnHTML() {
      const on = followEnabled();
      return `<button id="avgFollowBtn" class="follow-play" data-follow-play aria-pressed="${on}" title="${on ? '剧本卡片跟着播放位置自动滚动；点一下可关闭，方便自由滚动修改' : '已关闭剧本跟随播放；点一下重新开启，播放时卡片会跟着推进'}">剧本跟随播放</button>`;
    }
    function syncAvgFollowBtn() {
      const btn = st.blocksEl && st.blocksEl.querySelector('#avgFollowBtn'); if (!btn) return;
      const on = followEnabled();
      btn.setAttribute('aria-pressed', on ? 'true' : 'false');
      btn.classList.toggle('active', on);
      btn.title = on
        ? '剧本卡片跟着播放位置自动滚动；点一下可关闭，方便自由滚动修改'
        : '已关闭剧本跟随播放；点一下重新开启，播放时卡片会跟着推进';
    }
    function paintAvgFollow() {
      const line = MW.S.playing && followEnabled() && S.mode==='avg' && !A.debug && !A.perfFullscreen ? st.followLineNo : 0;
      $$('[data-blk]', st.blocksEl).forEach(el => el.classList.toggle('follow-current', !!line && Number(el.dataset.line) === line));
    }
    function scrollFollowAvg(list, row) {
      if (!list || !row || !list.clientHeight) return;
      const a = list.getBoundingClientRect(), b = row.getBoundingClientRect();
      const target = list.scrollTop + (b.top - a.top) - Math.max(0, (a.height - b.height) * 0.32);
      list.scrollTop = Math.max(0, Math.min(list.scrollHeight - list.clientHeight, target));
    }
    /** AVG 卡片视图与源码视图当前播放行底部的细进度条（播放时始终显示进度，自动滚动与聚焦高亮仍由跟随开关控制）。 */
    function paintAvgProgress() {
      const list = st.blocksEl && $('.avg-block-list', st.blocksEl);
      if (!list) return;
      let seg = null;
      if ((A.view === 'card' || A.view === 'text') && S.playing && !A.debug && !A.perfFullscreen) {
        const t = Number(S.time) || 0;
        const hit = MW.segAt ? MW.segAt(t) : null;
        seg = hit && hit.frames > 0 && t >= hit.start && t < hit.start + hit.frames ? hit : null;
      }
      const line = seg ? seg.line : 0;
      if (line !== st.avgProgressLine) st.avgProgressLine = line;
      const rowSel = A.view === 'text' ? '.avg-blk-text' : '.avg-blk';
      const activeRow = line ? list.querySelector(`${rowSel}[data-line="${line}"]`) : null;
      const bar = activeRow && activeRow.querySelector('.blk-progress');
      for (const el of list.querySelectorAll('.blk-progress')) el.hidden = el !== bar;
      for (const el of list.querySelectorAll('.playing-now')) el.classList.remove('playing-now');
      if (activeRow) activeRow.classList.add('playing-now');
      if (bar && seg) {
        const pct = clamp((Number(S.time) - seg.start) / Math.max(1, seg.frames), 0, 1) * 100;
        const fill = bar.firstElementChild;
        if (fill) fill.style.width = pct.toFixed(2) + '%';
      }
    }
    function followPlayback(line) {
      line = Number(line) || 0;
      if (!line || !avgFollowReady()) return;
      st.followLineNo = line;
      const b = blockByLine(line);
      // 只跟随当前选择的本段：不自动切换页签，播放到别的片段时不抢视图。
      if (!b || !blockInActiveTab(b) || (chapterOf(b.chapterId) || {}).disabled) { paintAvgFollow(); return; }
      const list = $('.avg-block-list', st.blocksEl);
      const row = list && list.querySelector(`[data-blk="${b.id}"]`);
      if (!row) { paintAvgFollow(); return; }
      st.pendingFollow = 0;
      scrollFollowAvg(list, row);
      paintAvgFollow();
    }

    function renderTabs() {
      const key=JSON.stringify([A.activeTabId,st.searchText]), same=st.cardView===key;
      const tabs = A.openTabs.length ? A.openTabs.map((t) => `<div class="avg-tab ${A.activeTabId === t.id ? 'active' : ''}" data-tab="${esc(t.id)}" role="tab" aria-selected="${A.activeTabId === t.id}" tabindex="0">
          <span data-open="${esc(t.id)}">${esc(t.title)}</span><button class="avg-tab-x" data-close="${esc(t.id)}" aria-label="关闭页签">×</button></div>`).join('')
        : (MW.UIState ? MW.UIState.emptyHTML({ className: 'avg-empty', icon: 'book-open-text', title: '点左侧剧本 / 片段打开页签' }) : `<div class="avg-empty" style="padding:6px">点左侧剧本 / 片段打开页签</div>`);
      const nextTabs = `<div class="avg-toolbar">
          <div class="avg-viewseg" role="group" aria-label="卡片视图">${VIEWS.slice(0,2).map((v) => `<button data-view="${v.id}" class="${A.view === v.id ? 'active' : ''}" aria-pressed="${A.view === v.id}">${v.name}</button>`).join('')}</div>
          ${followBtnHTML()}
          <button type="button" class="avg-gear-btn icon-btn" data-avg-gear title="剧本显示设置" aria-label="剧本显示设置" aria-haspopup="menu">${MW.Atelier.svg('settings')}</button>
          <span class="sp"></span>
          ${st.continuous ? '<button data-avg-act="cont-exit">结束连写</button>' : '<button id="swCompose" title="选择人物，一次写多句">写对白</button>'}
          <button data-avg-act="insert" data-avg-write="1" title="插入卡片（选中卡片按 Tab 打开快捷选项）">＋ 插入</button>
          <button id="avgPreviewPlay" data-avg-act="preview" aria-pressed="false" title="在右侧画面试播当前本段">${MW.Atelier.svg('play')}试播</button>
          <details id="swMore"><summary aria-label="更多视图与快捷键">${MW.Atelier.svg('more')}</summary><div>
            <div class="avg-more-note">线性视频剧本（非游戏引擎）</div>
            ${VIEWS.slice(2).map(v=>`<button data-view="${v.id}" aria-pressed="${A.view===v.id}">${v.name} 预览</button>`).join('')}
            <button data-avg-act="layout" title="Alt+L 切换布局">${A.layout === 'advanced' ? '切到基础布局' : '切到高级布局'}</button>
            <button data-sw-dialog title="为这个工程设计对白样式">${MW.Atelier.svg('bubble')}对话框设计</button>
            <button data-avg-act="help">快捷键</button></div></details>
        </div>
        <div class="avg-tabs" role="tablist" aria-label="打开的剧本">${tabs}${['card','text'].includes(A.view)?MW.AvgTools.strip():''}</div>
        <div class="avg-block-list" role="listbox" aria-label="卡片列表" tabindex="0">${blocksHTML()}</div>`;
      const needDOM = A.view === 'text' || st.blocksEl._lastTabsHtml !== nextTabs;
      if (needDOM) {
        const old=$('.avg-block-list',st.blocksEl), strip=$('.avg-tabs',st.blocksEl);
        const y=old?.scrollTop||0,x=old?.scrollLeft||0,left=strip?.scrollLeft||0;
        // 用视口顶端的真实卡片作锚点，兼容变高的卡片、切视图与上方插入指令。
        const rect=old?.getBoundingClientRect();
        let anchor=null,offset=null,target;
        if(same&&rect?.height&&y>0){
          const rows=old.children;let lo=0,hi=rows.length;
          while(lo<hi){const mid=(lo+hi)>>>1;if(rows[mid].getBoundingClientRect().bottom<=rect.top+4)lo=mid+1;else hi=mid;}
          anchor=rows[lo];
          if(anchor?.dataset.blk){
            const index=st.paintedBlocks.findIndex(b=>b.id===anchor.dataset.blk);
            target=st.blocks[MW.rowAnchor(st.paintedBlocks,st.blocks,index)]?.id;
            offset=anchor.getBoundingClientRect().top-rect.top;
          }
        }
        st.blocksEl.innerHTML = nextTabs;
        st.blocksEl._lastTabsHtml = nextTabs;
        MW.AvgTools.cards();
        const list=$('.avg-block-list',st.blocksEl), tabsBox=$('.avg-tabs',st.blocksEl);
        tabsBox.scrollLeft=left;
        if(!same)revealIn(tabsBox,$('.avg-tab.active',tabsBox),true);
        if(same){
          list.scrollLeft=x;list.scrollTop=y;
          const row=target&&list.querySelector(`[data-blk="${target}"]`);
          if(row)list.scrollTop+=row.getBoundingClientRect().top-list.getBoundingClientRect().top-offset;
        }
        if(st.revealBlock||(!same&&!st.searchText))revealIn(list,$('[data-blk].selected',list));
        if(st.pendingFollow&&avgFollowReady()){
          const fr=list.querySelector(`[data-blk="${st.pendingFollow}"]`);
          if(fr)scrollFollowAvg(list,fr);
        }
        st.pendingFollow=0;
        if(avgFollowReady()&&st.followLineNo){
          const b=blockByLine(st.followLineNo), fr=b&&list.querySelector(`[data-blk="${b.id}"]`);
          if(fr)scrollFollowAvg(list,fr);
        }
      } else if (st.revealBlock || (st.pendingFollow && avgFollowReady())) {
        const wantReveal = st.revealBlock, wantFollow = st.pendingFollow;
        st.pendingFollow = 0;
        requestAnimationFrame(() => {
          if (S.mode !== 'avg') return;
          const list=$('.avg-block-list',st.blocksEl);
          if (!list) return;
          if (wantReveal) revealIn(list,$('[data-blk].selected',list));
          if (wantFollow&&avgFollowReady()){const fr=list.querySelector(`[data-blk="${wantFollow}"]`);if(fr)scrollFollowAvg(list,fr);}
        });
      }
      st.paintedBlocks=st.blocks;st.cardView=key;st.revealBlock=false;
      syncAvgFollowBtn();
      syncPreviewPlayBtn();
      paintAvgFollow();
      paintAvgProgress();
    }

    /* ---------------- 中栏：卡片四视图 ---------------- */
    function blocksHTML() {
      const list = visibleBlocks();
      if (!list.length) return MW.UIState ? MW.UIState.emptyHTML({ className: 'avg-empty', icon: 'gallery-horizontal-end', title: st.searchText ? EMPTY.search : EMPTY.block, hint: st.searchText ? '清空搜索或换个关键词。' : '双击左侧片段或点「新建片段」。', actions: st.searchText ? [{ html: '<button type="button" class="btn sm" data-avg-act="search-clear">清空搜索</button>' }] : [] }) : `<div class="avg-empty">${st.searchText ? esc(EMPTY.search) : esc(EMPTY.block)}</div>`;
      if (A.view === 'renpy') return renpyHTML(list);
      if (A.view === 'json') return jsonHTML(list);
      return list.map((b, i) => {
        const sel = A.selected.includes(b.id);
        // 连续对话相邻卡：与上一张同为对白且说话人 / 完整角色名都相同 → 标记 cont-next（CSS 收窄间距+隐藏重复标签）
        const prev = i > 0 ? list[i - 1] : null;
        const contNext = A.view === 'card' && prev && prev.kind === b.kind
          && b.kind === 'dialog' && prev.speaker && prev.speaker === b.speaker && prev.title === b.title ? 'cont-next' : '';
        if (A.view === 'text') {
          // 源码视图就是对应剧本的 RGL 原文：左侧行号仅双击跳转台词（避免单击误触）并锁定滚动与色块高亮。
          return `<div class="avg-blk-text ${sel ? 'selected' : ''}${locateHit(b.line) ? ' locate' : ''}" data-blk="${esc(b.id)}" data-line="${b.line}" tabindex="0" role="option" aria-selected="${sel}">
            <span class="bt-ln" data-avg-ln="${b.line}" title="双击跳到第 ${b.line} 行台词">${b.line}</span>
            <span class="bt-kind">${esc(KIND_LABEL[b.kind] || b.kind)}</span>
            <input class="bt-input bt-raw" data-avg-raw="${b.line}" value="${esc(MW.CommandZh.show(b.raw))}" aria-label="第 ${b.line} 行剧本源码" title="第 ${b.line} 行剧本源码：回车或失焦写回剧本" spellcheck="false" ${A.debug ? 'readonly' : ''}>
            <div class="blk-progress" hidden><i></i></div>
          </div>`;
        }
        const mForAv = b.model || b;
        const showAv = !!(mForAv && mForAv.isDialog && MW.ScriptCard.avatarSettings().cardAvatar);
        const header = MW.ScriptCard.headerHTML(b.model || b, {
          time: fmtTime(b.start, S.tl ? S.tl.fps : 30),
          avatar: showAv ? MW.ScriptCard.avatarHTML(mForAv, { cls: 'mw-card-av-in' }) : '',
        });
        // 小图标 / 正文富文本 / 内联编辑全部走共享 ScriptCard，与专业模式保持一致。
        const lead = MW.ScriptCard.leadHTML(b.model || b);
        const rich = b.kind === 'dialog' || b.kind === 'narration'
          ? MW.ScriptCard.bodyHTML(b.model || b, { cls: 'blk-text blk-rich', title: MW.CommandZh.show(b.raw), editable: !A.debug })
          : '';
        return `<article class="avg-blk mw-card kind-${esc(b.kind)} ${sel ? 'selected' : ''} ${contNext} ${lead ? 'has-lead' : ''} ${showAv ? 'has-card-avatar' : ''}" data-blk="${esc(b.id)}" data-line="${b.line}" tabindex="0" role="option" aria-selected="${sel}">
          ${A.debug ? '' : `<div class="avg-card-actions" role="group" aria-label="卡片操作">
            <button type="button" class="icon-btn" data-avg-card-act="up" data-line="${b.line}" title="上移" aria-label="上移"><svg><use href="#i-arrow-up"/></svg></button>
            <button type="button" class="icon-btn" data-avg-card-act="down" data-line="${b.line}" title="下移" aria-label="下移"><svg><use href="#i-arrow-down"/></svg></button>
            <button type="button" class="icon-btn" data-avg-card-act="more" data-line="${b.line}" title="更多" aria-label="更多"><svg><use href="#i-more"/></svg></button>
          </div>`}
          ${lead}
          ${header}
          <div class="bd">
            ${rich || (!b.raw.trim()
                ? `<input class="blk-blank" data-blank="${b.line}" placeholder="空白旁白 · 输入后生成台词" aria-label="空白卡片旁白" ${A.debug ? 'readonly' : ''}>`
                : b.kind === 'raw'
                  ? `<textarea rows="1" class="blk-text blk-raw-edit" data-edit-raw="${b.line}" aria-label="第 ${b.line} 行原文" ${A.debug ? 'readonly' : ''} title="${esc(b.raw)}">${esc(b.raw)}</textarea>`
                : b.parsed?.cmd==='compose'?MW.AvgTools.story(b):`<div class="blk-raw">${esc(MW.CommandZh.show(b.raw))}</div>`)}
            ${MW.AvgTools.meter(b)}
          </div>
          ${b.frames > 0 ? `<div class="ft"><span class="avg-badge">${(b.kind === 'perf' || b.kind === 'fx') && b.frames <= 1 ? '即时' : `${Math.round(b.frames / (S.tl ? S.tl.fps : 30) * 100) / 100}s`}</span>${b.start === A.preview.frame ? ' <span class="avg-badge">播放头</span>' : ''}</div>` : ''}
          <div class="blk-progress" hidden><i></i></div>
        </article>`;
      }).join('');
    }
    /* ---------------- 右栏：检查器 ---------------- */
    function renderInspector() {
      if (st.inspectorEl && st.inspectorEl.style.overflowAnchor !== 'none') st.inspectorEl.style.overflowAnchor = 'none';
      const sel = A.selected.map(blockOf).filter(Boolean);
      if (!sel.length) {
        const emptyHtml = `<div class="avg-head"><b>检查器</b></div>${MW.UIState ? MW.UIState.emptyHTML({ className: 'avg-empty', icon: 'mouse-pointer', title: EMPTY.unselected, text: EMPTY.reference }) : `<div class="avg-empty">${esc(EMPTY.unselected)}</div><div class="avg-empty">${esc(EMPTY.reference)}</div>`}`;
        if (st.inspectorEl._lastInspHtml !== emptyHtml || !st.inspectorEl._avgInspMounted) {
          const y0 = st.inspectorEl.scrollTop;
          st.inspectorEl.innerHTML = emptyHtml;
          st.inspectorEl._lastInspHtml = emptyHtml; st.inspectorEl._avgInspMounted = true;
          st.inspectorEl.scrollTop = y0;
        }
        return;
      }
      const one = sel[0];
      const batch = sel.length > 1
        ? `<div class="avg-batch"><span>批量编辑 ${sel.length} 个同类卡片 · 改一项写全部</span><button data-avg-act="play-selected" ${A.debug ? 'disabled title="调试快照中：只读"' : ''} title="只播放所选卡片的首尾范围">预览播放所选 ${sel.length} 张</button></div>`
        : '';
      const field = (label, key, value, opts = {}) => `<div class="avg-field"><label>${esc(label)}</label>
        ${opts.multi ? `<textarea data-prop="${key}" rows="3" ${A.debug ? 'readonly' : ''}>${esc(value)}</textarea>`
          : `<input data-prop="${key}" value="${esc(value)}" ${A.debug ? 'readonly' : ''}>`}</div>`;
      let form = '';
      if (one.parsed?.cmd==='compose') {
        form=`<div class="avg-insp-ops"><b>${esc(one.text)}</b><span>${one.frames} 帧 · ${esc(MW.SceneEngine.describe(one.raw))}</span></div>`;
      } else if (one.kind === 'dialog' || one.kind === 'narration') {
        const who = MW.ScriptCard.speakerField(one.parsed) || one.speakerLabel || one.speaker || '';
        form = field('角色', 'speaker', who) + field('正文', 'text', (one.parsed && one.parsed.text) || '', { multi: true }) + field('登场方式', 'method', MW.CommandZh.method(one.parsed?.method || '')) + field('演出', 'effect', MW.CommandZh.method(one.parsed?.effect || ''));
        if(!A.debug)form+=`<div class="avg-insp-ops"><button data-avg-act="magic">音效魔术与节奏音</button></div>`;
        if (!A.debug && sel.length === 1 && one.kind === 'dialog' && MW.CharStage) form += `<div class="avg-insp-ops"><button data-avg-act="expression">角色表情</button></div>${MW.CharStage.posSectionHTML(one.line)}`;
        if (!A.debug && sel.length === 1 && one.kind === 'dialog') {
          const fadeFrames=Number(MW.getOv(one.line)?.fade?.frames)||0;
          form += `<div class="avg-insp-ops"><label>本句立绘淡入（帧）<input type="number" min="0" max="600" step="1" value="${fadeFrames}" data-avg-fade ${A.debug?'disabled':''}></label><span>仅当前句说话角色</span></div>`;
        }
      } else if (one.kind === 'scene') {
        form = field('目标', 'target', one.text) + field('方式', 'method', MW.CommandZh.method(one.parsed?.method || ''));
      } else {
        form = field('指令', 'raw', MW.CommandZh.show(one.raw), { multi: true });
      }
      const nextInspHtml = `<div class="avg-head"><b>检查器</b><span class="sp"></span><span class="avg-badge">${sel.length} 选中</span></div>
        ${batch}${form}
        <div class="avg-insp-ops">
          <button data-avg-act="copy-prop" data-avg-write="1" ${A.debug ? 'disabled title="调试快照中：只读"' : ''}>复制属性</button>
          <button data-avg-act="paste-prop" data-avg-write="1" ${!st.clipboardProps || A.debug ? 'disabled title="' + (A.debug ? '调试快照中：只读' : '先复制属性') + '"' : ''}>粘贴属性</button>
          <button data-avg-act="duplicate" data-avg-write="1" ${A.debug ? 'disabled title="调试快照中：只读"' : ''}>创建副本</button>
        </div>
        ${one.kind==='perf' && (one.parsed?.type==='fx' || /^<(?:perf|at|compose):/i.test(one.raw.trim())) && !A.debug ? '<button data-avg-act="edit-fx" class="btn">在演出台调整参数</button>' : ''}`;
      // AvgTools.inspect 会往按钮组里插入控件（非幂等），所以只在基础 HTML 变化时整块重建并调用一次；
      // HTML 未变时保留原 DOM（含附加控件、滚动位置、输入框焦点与光标）。Rig 标签变化也纳入键。
      const rigKey = sel.length === 1 && MW.Rig?.get ? String(MW.Rig.label(MW.Rig.get(sel[0].line)) || '') : '';
      const sig = nextInspHtml + '\u0001' + rigKey;
      if (st.inspectorEl._lastInspHtml !== sig || !st.inspectorEl._avgInspMounted) {
        const y = st.inspectorEl.scrollTop;
        st.inspectorEl.innerHTML = nextInspHtml;
        st.inspectorEl._lastInspHtml = sig; st.inspectorEl._avgInspMounted = true;
        if (sel.length === 1) MW.AvgTools.inspect(one);
        st.inspectorEl.scrollTop = y;
        requestAnimationFrame(() => { if (st.inspectorEl.isConnected && S.mode === 'avg' && Math.abs(st.inspectorEl.scrollTop - y) > 2 && st.inspectorEl.scrollHeight - st.inspectorEl.clientHeight >= y - 2) st.inspectorEl.scrollTop = y; });
      }
    }

    let e_shift = false;
    document.addEventListener('keydown', (e) => { e_shift = e.shiftKey; }, true);
    document.addEventListener('keyup', (e) => { e_shift = e.shiftKey; }, true);

    /* ---------------- 卡片编辑：增删改 / 复制粘贴 / 批量 ---------------- */
    function startTextEditAvg(el, b) {
      if (!el || A.debug || !b) return;
      const raw = MW.getLine(b.line);
      const parts = MW.dialogParts(raw);
      if (!parts) return;
      MW.ScriptCard.inlineEdit(el, {
        line: b.line, raw, text: parts.text, label: '改台词',
        commit: (v) => MW.setLineText(b.line, v, { label: '改台词' }),
        done: () => {
          buildModel();
          A.selected = A.selected.filter((id) => blockOf(id));
          if (!A.selected.length) { const n = blockByLine(b.line); A.selected = n ? [n.id] : []; }
          A.anchor = A.preview.blockId = A.selected[0] || '';
          render();
        },
      });
    }
    const rebuildSoon = debounce(() => { buildModel(); if (!isTypingInAvg()) render(); }, 180);

    return { followEnabled, avgFollowReady, followBtnHTML, syncAvgFollowBtn, paintAvgFollow, scrollFollowAvg, paintAvgProgress, followPlayback, renderTabs, blocksHTML, renderInspector, startTextEditAvg, rebuildSoon };
  }

  MW.Features.AvgStudio.createAvgViews = createAvgViews;
})();
