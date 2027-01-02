/* Layer: feature (editor)
 * Responsibility: Script paragraph card view rendering, virtual pagination, line-conflict banner, diagnostics rows, fixes, and inline text editing.
 * Depends on: injected ctx from editor.js controller.
 * Exposes: MW.Features.Editor.createScriptCards(ctx) -> { offsets, rowAt, cardHTML, updateDialogueCard, paintProgress, listShell, drawPage, updateLineConflictBanner, onLineConflictAction, render, updateCount, diagSoft, rowHTML, rowActions, dialogRow, commentRow, commandRow, diagRow, fixesFor, startTextEdit }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Editor = MW.Features.Editor || {};

  function createScriptCards(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, SoundChips, clamp, esc, markSelected, renderCode, revealLine, $ } = ctx;

    function offsets(rows) {
      const sums = new Float64Array(rows.length + 1);
      for (let i = 0; i < rows.length; i++) sums[i + 1] = sums[i] + rows[i].height;
      return sums;
    }
    function rowAt(sums, y) {
      let lo=0, hi=sums.length-1;
      while (lo < hi) {
        const mid=(lo+hi)>>>1;
        if (sums[mid+1] <= y) lo=mid+1; else hi=mid;
      }
      return Math.min(lo, Math.max(0, sums.length - 2));
    }
    // 列表只为即将上屏的卡片运行富文本解析。滚动进来时读取最新时间、诊断和覆盖层。
    function cardHTML(row){
      return row.html??=rowHTML(row.line,row.raw,MW.parseLine(row.raw),MW.diagFor(row.line));
    }
    // 行数、演员和诊断不变时，不销毁附近的卡片、头像或滚动锚点。
    // 时长改变只平移后文时间标签；屏幕外的模板等再次滚到时再生成。
    function updateDialogueCard(change){
      if(!st.page||st.page.doc!==MW.S.doc||st.page.q||st.page.onlyIssues||st.page.lo<0)return false;
      const {rows,list,lo,hi}=st.page,line=change.segments[0].line,index=rows.findIndex(r=>r.line===line),row=rows[index];
      if(index<0||row?.line!==line)return false;
      row.raw=MW.getLine(line);row.html=null;
      if(change.shift){
        for(let i=index+1;i<rows.length;i++)rows[i].html=null;
        const fps=MW.S.tl.fps;
        if(index<hi)for(const label of list.querySelectorAll('.mw-card-time')){
          const n=Number(label.closest('.srow').dataset.line);
          if(n<=line)continue;
          const s=MW.S.tl.segments[n-1];
          if(s?.line!==n)return false;
          const time=MW.fmtTime(s.start,fps)+(s.frames?' · '+(s.frames/fps).toFixed(1)+'s':'');
          if(label.textContent!==time)label.textContent=time;
        }
        updateCount((MW.S.doc?.rgl||'').split(String.fromCharCode(10)).length);
      }
      st.page.html=null;
      if(index<lo||index>=hi)return true;
      const el=list.querySelector(`.srow[data-line="${line}"]`);
      if(!el)return false;
      el.outerHTML=cardHTML(row);
      const card=list.querySelector(`.srow[data-line="${line}"]`);
      if(!card)return false;
      SoundChips.hydrate(card);
      card.classList.toggle('selected',line===MW.S.selection.line);
      card.classList.toggle('follow-current', MW.S.playing && (MW.FollowPlay?.on!==false) && st.followLineNo===line);
      if (line === st.progressLine) { st.progressLine = 0; st.progressBar = null; }
      paintProgress();
      const height=card.getBoundingClientRect().height+(parseFloat(getComputedStyle(card).marginBottom)||0);
      if(height>0&&height!==row.height){
        const delta=height-row.height;row.height=height;
        for(let i=index+1;i<st.page.sums.length;i++)st.page.sums[i]+=delta;
      }
      return true;
    }
    /** 播放/定位时给当前正在播放的剧本卡片底部画进度条（仅当前句，不改动任何数据）。 */
    function paintProgress() {
      if (MW.S.mode !== 'pro' || MW.S.ui.dock === 'code' || st.editing) return;
      const list = $('#scriptList');
      if (!list || !MW.S.tl) return;
      const t = Number(MW.S.time) || 0;
      const hit = MW.segAt ? MW.segAt(t) : null;
      const seg = hit && hit.frames > 0 && t >= hit.start && t < hit.start + hit.frames ? hit : null;
      const line = seg ? seg.line : 0;
      if (line !== st.progressLine) {
        if (st.progressBar) {
          st.progressBar.hidden = true;
          const old = st.progressBar.closest('.srow');
          if (old) old.classList.remove('is-progress');
        }
        st.progressLine = line;
        st.progressBar = null;
        if (line) {
          const row = list.querySelector(`.srow[data-line="${line}"]`);
          const bar = row && row.querySelector('.srow-progress');
          if (bar) {
            st.progressBar = bar;
            bar.hidden = false;
            row.classList.add('is-progress');
          }
        }
      }
      if (st.progressBar && seg) {
        const pct = clamp((t - seg.start) / Math.max(1, seg.frames), 0, 1) * 100;
        const fill = st.progressBar.firstElementChild;
        if (fill) fill.style.width = pct.toFixed(2) + '%';
      }
    }
    // 虚拟列表外壳：顶部占位、当前实际卡片、底部占位。换页时只替换中间卡片，
    // 占位高度保持到测量完成后再更新，避免列表总高度在滚动中瞬间塌缩导致滚动条跳底。
    function listShell(list) {
      let top = null, host = null, bottom = null;
      for (const el of list.children) {
        if (el.hasAttribute?.('data-rows')) host = el;
        else if (el.dataset?.pad === 'top') top = el;
        else if (el.dataset?.pad === 'bottom') bottom = el;
      }
      if (!top || !host || !bottom) {
        list.innerHTML = '<div data-pad="top" aria-hidden="true"></div><div data-rows></div><div data-pad="bottom" aria-hidden="true"></div>';
        top = list.children[0]; host = list.children[1]; bottom = list.children[2];
      }
      return { top, host, bottom };
    }
    function drawPage(jumpLine=0,anchorTop) {
      if (!st.page || st.editing || MW.S.mode!=='pro' || MW.S.ui.dock==='code') return;
      const {list,rows,sums}=st.page, n=rows.length;
      const jump=jumpLine ? rows.findIndex(row=>row.line===jumpLine) : -1;
      if (jump>=st.page.lo && jump<st.page.hi) return;
      const top=anchorTop??list.scrollTop, height=list.clientHeight, bottom=top+height;
      const current=jump>=0 ? jump : rowAt(sums,top);
      const visibleEnd=rowAt(sums,bottom);
      if (jump<0 && st.page.lo>=0 && (current>=st.page.lo+5||!st.page.lo) && (visibleEnd<st.page.hi-5||st.page.hi===n)) return;
      const chunk=Math.max(16,Math.ceil(height/26));
      const lo=n>100?clamp(current-chunk,0,Math.max(0,n-3*chunk)):0, hi=n>100?Math.min(n,lo+3*chunk):n;
      st.page.lo=lo; st.page.hi=hi;
      if (!n) {
        st.page.html = null;
        list.innerHTML = '<div class="empty"><strong>没有匹配的行</strong>换个关键词，或关掉「只看问题」 <button type="button" class="btn small ghost" data-act="clear-filter">清除筛选</button></div>';
        const clr = list.querySelector('[data-act="clear-filter"]');
        if (clr) clr.onclick = () => {
          MW.S.ui.search = ''; MW.S.ui.filterIssues = false;
          const s = $('#scriptSearch'); if (s) s.value = '';
          const f = $('#filterToggle'); if (f) { f.classList.remove('active'); f.setAttribute('aria-pressed', 'false'); }
          render({ soft: false });
        };
        return;
      }
      const center=rows.slice(lo,hi).map(cardHTML).join('');
      const shell=listShell(list);
      const htmlChanged = center !== st.page.html;
      if (htmlChanged) {
        shell.host.innerHTML=center;
        st.page.html=center;
        SoundChips.hydrate(shell.host);
      }
      const hostW = shell.host.clientWidth;
      if (htmlChanged || hostW !== st.page.lastW) {
        st.page.lastW = hostW;
        const cards = Array.from(shell.host.children);
        const mbCache = new Map();
        // 批量读高度并按 className 缓存 margin-bottom，避免逐张卡片重复触发 getComputedStyle
        const rects = cards.map((el) => {
          const key = el.className;
          let mb = mbCache.get(key);
          if (mb === undefined) { mb = parseFloat(getComputedStyle(el).marginBottom) || 0; mbCache.set(key, mb); }
          return el.getBoundingClientRect().height + mb;
        });
        for (let i = 0; i < rects.length; i++) if (rects[i] > 0) rows[lo + i].height = rects[i];
        st.page.sums = offsets(rows);
        shell.top.style.height = st.page.sums[lo] + 'px';
        shell.bottom.style.height = (st.page.sums[n] - st.page.sums[hi]) + 'px';
      }
      let target=top;
      if (jump>=0) {
        if (st.page.sums[jump]<top||st.page.sums[jump+1]>bottom) target=Math.max(0,st.page.sums[jump]-height*.35);
      } else {
        // 保持视口顶部原本看到的那一行和行内偏移不变；不主动吸到底部。
        target=Math.max(0,st.page.sums[current]+(top-sums[current]));
      }
      if (Math.abs(list.scrollTop-target)>0.5) { st.lastAutoScroll=target; list.scrollTop=target; }
      markSelected();
      st.progressLine = 0; st.progressBar = null;
      paintProgress();
    }
    function updateLineConflictBanner() {
      const banner=$('#lineConflictBanner');if(!banner)return;
      const conflicts=MW.lineIdentityConflicts?.()||[];
      banner.hidden=!conflicts.length;
      if(!conflicts.length){banner.innerHTML='';return;}
      const lines=String(MW.S.doc?.rgl||'').split('\n');
      banner.innerHTML=`<div class="line-conflict-head"><strong>对白身份需要确认（${conflicts.length}）</strong><span>重复文本发生增删，无法判断原覆盖属性应跟随哪一句；请选择绑定目标，或撤销文本编辑。</span></div>`+
        conflicts.map(c=>{
          const candidates=[];
          lines.forEach((raw,i)=>{if(raw===c.raw&&MW.parseLine(raw).type==='dialog')candidates.push(i+1);});
          const ov=c.overrideData||{},detail=[ov.fade?.frames?`立绘淡入 ${ov.fade.frames} 帧`:null,ov.duration?`时长 ${ov.duration} 帧`:null,ov.fx?.length?`${ov.fx.length} 个效果`:null,ov.note?'有备注':null].filter(Boolean).join(' · ')||'行覆盖属性';
          return `<div class="line-conflict-row" data-conflict="${esc(c.id)}"><div class="line-conflict-info"><b>原第 ${Number(c.sourceLine)} 行 · ${esc(detail)}</b><code>${esc(c.raw)}</code></div><select class="select" data-conflict-target aria-label="选择对白绑定目标">${candidates.map(n=>{const prev=(lines[n-2]||'').trim().slice(0,16);return `<option value="${n}">第 ${n} 行${prev?`（前文：${esc(prev)}）`:'（相同对白）'}</option>`;}).join('')}</select><button class="btn small ghost" data-conflict-action="jump" data-id="${esc(c.id)}" ${candidates.length?'':'disabled'}>定位</button><button class="btn small" data-conflict-action="bind" data-id="${esc(c.id)}" ${candidates.length?'':'disabled'}>恢复</button><button class="btn small ghost" data-conflict-action="discard" data-id="${esc(c.id)}">丢弃</button></div>`;
        }).join('');
    }
    async function onLineConflictAction(e){
      const button=e.target.closest('[data-conflict-action]');if(!button)return;
      const id=button.dataset.id;
      const row=button.closest('[data-conflict]'),line=Number(row?.querySelector('[data-conflict-target]')?.value);
      if(button.dataset.conflictAction==='jump'){
        if(line){MW.selectLine(line,{seek:true});revealLine(line);}
      }else if(button.dataset.conflictAction==='bind'){
        if(line)MW.resolveLineIdentityConflict(id,line);
      }else if(button.dataset.conflictAction==='discard'){
        if(!await MW.native.confirm('确定丢弃这条冲突对白上的覆盖属性（淡入/时长/效果/备注）吗？','丢弃覆盖属性'))return;
        MW.discardLineIdentityConflict(id);
      }
    }

    function render(opts = {}) {
      updateLineConflictBanner();
      if(MW.S.mode!=='pro'||st.editing)return;
      if (MW.S.ui.dock === 'code') { renderCode(); return; }
      const list = $('#scriptList');
      if (!list || !MW.S.doc) return;
      if(opts.soft&&st.page?.doc===MW.S.doc){markSelected();return;}
      const rawLines = MW.S.doc.rgl.split('\n');
      const q = (MW.S.ui.search || '').trim().toLowerCase();
      const onlyIssues = MW.S.ui.filterIssues;
      // 文档、编译结果、筛选与语言均未变时直接复用现有卡片 DOM（切回专业模式零重排）
      if (st.page && st.page.list === list && st.page.doc === MW.S.doc && st.page.rev === st.editorRev && st.page.q === q && st.page.onlyIssues === onlyIssues && st.page.html != null && !opts.restoreScroll) {
        st.page.selected = MW.S.selection.line;
        if (opts.jump) drawPage(opts.jump);
        markSelected();
        return;
      }
      const rows = [];
      rawLines.forEach((raw, i) => {
        const line = i + 1;
        if (onlyIssues&&!diagSoft(MW.diagFor(line))) return;
        if (q) {
          const parsed=MW.parseLine(raw);
          const hay = (raw + ' ' + MW.CommandZh.chinese(raw) + ' ' + (parsed.text || '') + ' ' + (parsed.title || '')).toLowerCase();
          if (!hay.includes(q)) return;
        }
        // 卡片视图不展示普通空行：连续空行原本会叠成一大块没有内容的空隙。
        // 带诊断、备注、隐藏/时长覆盖的空行仍保留，避免丢失信息。
        if (!q && !onlyIssues && !raw.trim()) {
          const d=MW.diagFor(line), ov=MW.getOv(line);
          if (!(d.errors.length||d.warnings.length||ov.note||ov.hidden||ov.duration||(ov.fx&&ov.fx.length))) return;
        }
        const height=/^\s*\[/.test(raw)?96:!raw.trim()?16:/^\s*#s(?:\s|$)/.test(raw)?42:62;
        rows.push({line,height,raw,html:null});
      });
      const same=st.page&&st.page.list===list&&st.page.q===q&&st.page.onlyIssues===onlyIssues;
      let anchorTop;
      if(same){
        const top=list.scrollTop,old=st.page.rows,i=rowAt(st.page.sums,top);
        const j=top>0&&!opts.jump?MW.rowAnchor(old,rows,i):-1;
        rows.forEach((row,k)=>{const prev=old[k+(j<0?0:i-j)];if(prev?.raw===row.raw)row.height=prev.height;});
        if(j>=0)anchorTop=top-st.page.sums[i]+offsets(rows)[j];
      }
      st.page={list,rows,q,onlyIssues,selected:MW.S.selection.line,doc:MW.S.doc,rev:st.editorRev,sums:offsets(rows),lo:-1,hi:-1,html:same?st.page.html:null,lastW:same?st.page.lastW:-1};
      if(!same)list.scrollTop=0;
      drawPage(opts.jump||(!same&&!q&&!onlyIssues?MW.S.selection.line:0),anchorTop);
      if (opts.restoreScroll != null && list && opts.restoreScroll > 0) {
        const max = Math.max(0, list.scrollHeight - list.clientHeight);
        if (opts.restoreScroll <= max) list.scrollTop = opts.restoreScroll;
        else drawPage(rows.length);
      }
      updateCount(rawLines.length);
      markSelected();
    }
    function updateCount(count){
      const c = $('#scriptCount');
      if (c) {
        const st = MW.S.summary ? MW.S.summary.stats : null;
        c.textContent = st ? `${st.lines} 行 · ${st.dialogueCount} 句台词 · ${MW.fmtTime(st.totalFrames, MW.S.tl ? MW.S.tl.fps : 30)}` : `${count} 行`;
      }
    }

    function diagSoft(d) { return !!(d.errors.length || d.warnings.length); }

    function rowHTML(line, raw, parsed, diag) {
      const ov = MW.getOv(line);
      const seg = MW.stmtOfLine(line) || MW.segmentOfLine(line);
      const hasErr = diag.errors.length > 0, hasWarn = diag.warnings.length > 0;
      const stateCls = [hasErr ? 'has-error' : hasWarn ? 'has-warn' : '', ov.hidden ? 'dimmed' : ''].filter(Boolean).join(' ');
      const diagHTML = [...diag.errors.map((e) => diagRow(e, line, parsed, true)), ...diag.warnings.map((e) => diagRow(e, line, parsed, false))].join('');
      if (parsed.type === 'blank') {
        const cls = ['srow', 'blank', stateCls].filter(Boolean).join(' ');
        return `<div class="${cls}" data-line="${line}"><div class="srow-gutter">${line}</div><div class="srow-rail"></div><div></div><div></div><div></div></div>`;
      }
      if (parsed.type === 'comment' && parsed.chapter) {
        const chIdx = MW.S.tl && MW.S.tl.chapters ? MW.S.tl.chapters.findIndex((c) => c.line === line) : -1;
        return `<div class="srow chapter" data-line="${line}">
          <div class="srow-gutter">${line}</div>
          <div class="chapter-line">
            <span class="ch-idx">${chIdx >= 0 ? 'SCENE ' + String(chIdx + 1).padStart(2, '0') : 'SCENE'}</span>
            <span class="ch-title">${esc(parsed.title || '章节')}</span>
            <span class="ch-rule"></span>
          </div>
          <div class="srow-actions">${rowActions(line)}</div>
        </div>`;
      }
      const m = MW.ScriptCard.model({ line, raw, parsed, seg, ov });
      const cls = ['srow', 'mw-card', `kind-${m.kind}`, parsed.type === 'dialog' ? 'dialog-row' : 'cmd', stateCls].filter(Boolean).join(' ');
      if (parsed.type === 'comment') return commentRow(line, raw, parsed, diag, ov, seg, cls, diagHTML, m);
      if (parsed.type === 'dialog') return dialogRow(line, raw, parsed, diag, ov, seg, cls, diagHTML, m);
      return commandRow(line, raw, parsed, diag, ov, cls, diagHTML, m);
    }

    function rowActions(line) {
      return `<button class="icon-btn" data-act="up" data-line="${line}" title="上移"><svg><use href="#i-arrow-up"/></svg></button>
        <button class="icon-btn" data-act="down" data-line="${line}" title="下移"><svg><use href="#i-arrow-down"/></svg></button>
        <button class="icon-btn" data-act="more" data-line="${line}" title="更多"><svg><use href="#i-more"/></svg></button>`;
    }

    function dialogRow(line, raw, p, diag, ov, seg, cls, diagHTML, m) {
      m = m || MW.ScriptCard.model({ line, raw, parsed: p, seg, ov });
      const first = m.first || { name: '旁白', subtype: 'default' };
      const ch = MW.charInfo(first.name, first.subtype);
      const portrait = ch && ch.portraitPath;
      const fps = m.fps || 30;
      const time = seg && m.start != null ? `${MW.fmtTime(m.start, fps)} · ${((m.frames || 0) / fps).toFixed(1)}s` : '';
      const tags = [];
      if (p.method) tags.push(`<span class="tag">${esc(MW.CommandZh.method(p.method))}</span>`);
      if (p.effect) tags.push(`<span class="tag">${esc(MW.CommandZh.method(p.effect))}</span>`);
      // 音效不再只报个数：卡片头下面单独一行列出名称和时长（最多 3 条，其余折成 +N）
      const sounds = SoundChips.chipHTML(line);
      if (ov.duration) tags.push(`<span class="tag">时长 ${(ov.duration / fps).toFixed(1)}s</span>`);
      if (ov.hidden) tags.push(`<span class="tag">已隐藏</span>`);
      if (Number(ov.fade?.frames) > 0) tags.push(`<span class="tag" title="仅本句说话角色淡入">立绘淡入 ${Math.round(Number(ov.fade.frames))}帧</span>`);
      const avatar = portrait
        ? `<div class="av"><img src="${esc(portrait)}" alt="" loading="lazy" decoding="async"></div>`
        : `<div class="av"><span class="ph">${esc((m.speaker || '旁').slice(0, 1))}</span></div>`;
      const showAv = MW.ScriptCard.avatarSettings().cardAvatar;
      const header = MW.ScriptCard.headerHTML(m, {
        headClass: 'srow-top',
        avatar: showAv ? MW.ScriptCard.avatarHTML(m, { cls: 'mw-card-av-in' }) : '',
        sub: first.subtype && first.subtype !== 'default' ? first.subtype : '',
        tags,
        time,
      });
      return `<div class="${cls}${showAv ? ' has-card-avatar' : ''}" data-line="${line}">
        <div class="srow-gutter">${line}</div>
        <div class="srow-rail"></div>
        <div class="srow-avatar">${avatar}</div>
        <div class="srow-main">
          ${header}
          ${sounds}
          ${MW.ScriptCard.bodyHTML(m, { cls: 'srow-text' })}
          ${diagHTML}
        </div>
        <div class="srow-actions">${rowActions(line)}</div>
        <div class="srow-progress" hidden><i></i></div>
      </div>`;
    }

    function commentRow(line, raw, p, diag, ov, seg, cls, diagHTML, m) {
      m = m || MW.ScriptCard.model({ line, raw, parsed: p, seg, ov });
      const time = m.start != null && m.frames > 0 ? `${MW.fmtTime(m.start, m.fps)} · ${(m.frames / m.fps).toFixed(1)}s` : '';
      const header = MW.ScriptCard.headerHTML(m, {
        headClass: 'cmd-line',
        titleClass: 'cmd-name',
        arg: m.arg,
        time,
      });
      return `<div class="${cls}" data-line="${line}">
        <div class="srow-gutter">${line}</div>
        <div class="srow-rail"></div>
        ${MW.ScriptCard.leadHTML(m)}
        <div class="srow-main">
          ${header}
          ${diagHTML}
        </div>
        <div class="srow-actions">${rowActions(line)}</div>
        <div class="srow-progress" hidden><i></i></div>
      </div>`;
    }

    function commandRow(line, raw, p, diag, ov, cls, diagHTML, m) {
      m = m || MW.ScriptCard.model({ line, raw, parsed: p, ov });
      const fps = m.fps || 30;
      const tags = [];
      if (p.method) tags.push(`<span class="tag">${esc(MW.CommandZh.method(p.method))}</span>`);
      if (ov.hidden) tags.push('<span class="tag">已隐藏</span>');
      if (ov.duration) tags.push(`<span class="tag" title="手动时长">时长 ${(ov.duration / fps).toFixed(1)}s</span>`);
      const time = m.start != null ? `${MW.fmtTime(m.start, fps)}${m.frames > 0 ? ` · ${(m.frames / fps).toFixed(1)}s` : ''}` : '';
      const header = MW.ScriptCard.headerHTML(m, {
        headClass: 'cmd-line',
        titleClass: 'cmd-name',
        arg: m.arg,
        tags,
        time,
      });
      return `<div class="${cls}" data-line="${line}">
        <div class="srow-gutter">${line}</div>
        <div class="srow-rail"></div>
        ${MW.ScriptCard.leadHTML(m)}
        <div class="srow-main">
          ${header}
          ${diagHTML}
        </div>
        <div class="srow-actions">${rowActions(line)}</div>
        <div class="srow-progress" hidden><i></i></div>
      </div>`;
    }

    function diagRow(e, line, parsed, isErr) {
      const fixes = fixesFor(e, line, parsed);
      return `<div class="diag-row ${isErr ? '' : 'warn'}">
        <svg style="width:12px;height:12px;flex:0 0 auto;margin-top:2px"><use href="#i-warning"/></svg>
        <span class="diag-msg">${esc(e.message)}${e.hint ? `<span class="dim"> · ${esc(e.hint)}</span>` : ''}</span>
        <span class="dcode">${esc(e.code)}</span>
        ${fixes.length ? `<span class="fix-btns">${fixes.map((f) => `<button class="${f.primary ? 'primary' : ''}" data-fix="${f.id}" data-line="${line}">${esc(f.label)}</button>`).join('')}</span>` : ''}
      </div>`;
    }

    function fixesFor(e, line, parsed) {
      const out = [];
      const names = MW.uniqueCharNames();
      if (e.code === 'W_CHAR_SUBTYPE') {
        const sp = (parsed.speakers || []).find((s) => s.subtype && s.subtype !== 'default');
        const variants = sp ? MW.variantsOf(sp.name) : [];
        variants.filter((v) => v !== sp.subtype && v !== 'default').slice(0, 2).forEach((v, i) => {
          out.push({ id: `sub:${v}`, label: `改成「${v}」`, primary: i === 0 });
        });
        if (sp) out.push({ id: 'sub-default', label: '用默认差分' });
      } else if (e.code === 'E_CHAR_404') {
        names.slice(0, 2).forEach((n, i) => out.push({ id: `char:${n}`, label: `改成「${n}」`, primary: i === 0 }));
        out.push({ id: 'delete', label: '删掉这行' });
      } else if (e.code === 'W_PORTRAIT_404') {
        const sp = (parsed.speakers || [])[0];
        if (sp) out.push({ id: 'portrait', label: '绑立绘', primary: true });
      } else if (e.code === 'W_MEDIA_404') {
        out.push({ id: 'delete', label: '删掉这行', primary: true });
        out.push({ id: 'media', label: '看媒体表' });
      } else if (e.code === 'W_BUBBLE_404') {
        out.push({ id: 'media', label: '看媒体表', primary: true });
      } else if (e.code && e.code.startsWith('E_')) {
        out.push({ id: 'delete', label: '删掉这行' });
      }
      return out;
    }

    function startTextEdit(el) {
      if (st.editing) return;
      const line = Number(el.closest('.srow').dataset.line);
      const raw = MW.getLine(line);
      const parts = MW.dialogParts(raw);
      if (!parts) return;
      st.editing = { line, el };
      MW.ScriptCard.inlineEdit(el, {
        line, raw, text: parts.text, label: '改台词',
        commit: (v) => {
          MW.setLineText(line, v, { label: '改台词' });
          if (MW.markSimpleDone) MW.markSimpleDone('line');
        },
        done: () => {
          st.editing = null;
          if (st.page) st.page.html = null;
          render({ soft: false });
        },
      });
    }


    return { offsets, rowAt, cardHTML, updateDialogueCard, paintProgress, listShell, drawPage, updateLineConflictBanner, onLineConflictAction, render, updateCount, diagSoft, rowHTML, rowActions, dialogRow, commentRow, commandRow, diagRow, fixesFor, startTextEdit };
  }

  MW.Features.Editor.createScriptCards = createScriptCards;
})();
