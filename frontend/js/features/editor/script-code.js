/* Layer: feature (editor)
 * Responsibility: Source code view rendering, syntax tokenizer, locate/follow bands, and `locateScriptLine`.
 * Depends on: injected ctx from editor.js controller.
 * Exposes: MW.Features.Editor.createScriptCode(ctx) -> { renderCode, onCodeInput, commitCodeBaseline, paintCode, tokenize, syncCodeScroll, paintLocateBand, codeFollowActive, playingSeg, paintCodeFollow, revealCodeFollow, paintCodeFollowBand, markSelected, followEnabled, syncFollowBtn, paintFollow, followToLine, locateScriptLine }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Editor = MW.Features.Editor || {};

  function createScriptCode(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, clamp, esc, drawPage, revealCode, setMode, $, $$ } = ctx;

    function renderCode() {
      const ta = $('#codeInput');
      if (!ta || !MW.S.doc) return;
      if (document.activeElement !== ta) MW.CommandZh.switchInput(ta,MW.S.doc.rgl);
      paintCode();
      syncCodeScroll();
      paintCodeFollow();
    }

    function onCodeInput(e) {
      if (e.isComposing) { paintCode(); return; }
      if (!MW.S.doc) return;
      if (!st.codeTouched) { st.codeTouched = true; }
      // 一动源码行号就可能变，定位高亮不再可信
      if (st.locateMark) { st.locateMark = null; if (typeof paintLocateBand === 'function') paintLocateBand(); }
      MW.commitSource($('#codeInput'));
      MW.S.ui.dirty = true;
      paintCode();
      MW.scheduleCompile();
    }

    function commitCodeBaseline() {
      if (!st.codeTouched || !st.codeBaseline) { st.codeBaseline = null; st.codeTouched = false; return; }
      const base = st.codeBaseline.doc ? st.codeBaseline : { doc: MW.S.doc, snap: st.codeBaseline };
      st.codeBaseline = null;
      st.codeTouched = false;
      if (!MW.S.doc || base.doc !== MW.S.doc || !base.snap) return;
      if (base.snap.rgl !== MW.S.doc.rgl) {
        MW.S.undo.push({ doc: base.snap, time: MW.S.time, sel: MW.S.selection.line, label: '编辑源码', at: Date.now() });
        MW.S.redo.length = 0;
        MW.emit('history');
        MW.toast('源码已更新（撤销可回退）');
      }
    }

    let paintedCode=[];
    function paintCode() {
      const ta = $('#codeInput');
      if (!ta) return;
      const lines = ta.value.split('\n');
      const dmap = new Map();
      (MW.S.diags.errors || []).forEach((e) => { if (e.line) { const a = dmap.get(e.line) || { e: 0, w: 0 }; a.e++; dmap.set(e.line, a); } });
      (MW.S.diags.warnings || []).forEach((e) => { if (e.line) { const a = dmap.get(e.line) || { e: 0, w: 0 }; a.w++; dmap.set(e.line, a); } });
      const hl=$('#codeHighlight'),gutter=$('#codeGutter');
      const same=hl.childElementCount===lines.length&&gutter.childElementCount===lines.length&&paintedCode.length===lines.length;
      const mark=st.locateMark;
      const followLine = codeFollowActive() ? st.codeFollowLine : 0;
      let h='',g='';
      lines.forEach((line,i)=>{
        const n=i+1,d=dmap.get(n),base=d?.e?'err':d?.w?'warn':'';
        const hit=!!mark&&n>=mark.from&&n<=mark.to;
        const playing=!!followLine&&n===followLine;
        const cls=(base+(hit?' locate':'')+(playing?' follow':'')).trim();
        const old=paintedCode[i];
        if(same&&old?.line===line&&old.cls===cls)return;
        const name=[base?base+'line':'',hit?'locate':'',playing?'follow':''].filter(Boolean).join(' ');
        if(same){
          const el=hl.children[i];
          if(old?.line!==line)el.innerHTML=tokenize(line);
          el.className=name;gutter.children[i].className=('ln '+cls).trim();
        }else{
          h+=`<span class="${name}">${tokenize(line)}</span>\n`;
          g+=`<div class="ln ${cls}" data-line="${n}" title="双击跳到第 ${n} 行台词">${n}</div>`;
        }
        paintedCode[i]={line,cls};
      });
      paintedCode.length=lines.length;
      if(!same){hl.innerHTML=h;gutter.innerHTML=g;}
    }

    function tokenize(line) {
      const re = /(\{[^}]*\}|<[^<>]*>|〈[^〈〉]*〉|\[[^\]]*\]|\\(?:S|D|Z|W|NW)\[[^\]]*\]|\\WS|#.*$)/g;
      let out = '', last = 0, m;
      while ((m = re.exec(line))) {
        out += esc(line.slice(last, m.index));
        const t = m[0];
        const cls = t.startsWith('#') ? 'c' : (t.startsWith('<') || t.startsWith('〈')) ? 'cmd' : t.startsWith('{') ? 's' : 'k';
        out += `<span class="${cls}">${esc(t)}</span>`;
        last = re.lastIndex;
      }
      out += esc(line.slice(last));
      return out || ' ';
    }

    function syncCodeScroll() {
      const ta = $('#codeInput');
      if (!ta) return;
      $('#codeHighlight').scrollTop = ta.scrollTop;
      $('#codeHighlight').scrollLeft = ta.scrollLeft;
      $('#codeGutter').scrollTop = ta.scrollTop;
      paintLocateBand();
      paintCodeFollowBand();
    }

    /** 源码里「定位剧本位置」的整句底色：一整条横贯的色带，跟着源码一起滚动 */
    function paintLocateBand() {
      const band = $('#codeLocateBand'), hl = $('#codeHighlight');
      if (!band || !hl) return;
      const mark = st.locateMark;
      if (!mark || MW.S.ui.dock !== 'code') { band.hidden = true; return; }
      const style = getComputedStyle(hl);
      const lh = parseFloat(style.lineHeight) || 21;
      const padTop = parseFloat(style.paddingTop) || 0;
      band.hidden = false;
      band.style.height = `${Math.max(1, mark.to - mark.from + 1) * lh}px`;
      band.style.transform = `translateY(${padTop + (mark.from - 1) * lh - hl.scrollTop}px)`;
    }

    /* ---------------- 源码视图跟随播放（专业模式） ----------------
     * 播放时当前正在读的剧本行跟着播放头高亮、自动滚动到视口约三分之一处，
     * 并在行底画进度条；顶部【剧本跟随播放】关掉即停止跟随，方便自由修改别的行。 */
    function codeFollowActive() {
      return !!(MW.S.mode === 'pro' && MW.S.ui.dock === 'code' && MW.S.playing && followEnabled() && !MW.S.ui.previewDoc);
    }
    function playingSeg() {
      if (!MW.S.tl || !MW.segAt) return null;
      const t = Number(MW.S.time) || 0;
      const seg = MW.segAt(t);
      return seg && seg.frames > 0 && t >= seg.start && t < seg.start + seg.frames ? seg : null;
    }
    function paintCodeFollow(forceScroll = false) {
      const ta = $('#codeInput');
      if (!ta) return;
      if (!codeFollowActive()) {
        if (st.codeFollowLine) { st.codeFollowLine = 0; paintCode(); }
        paintCodeFollowBand();
        return;
      }
      const seg = playingSeg();
      const line = seg ? seg.line : 0;
      const changed = line !== st.codeFollowLine;
      if (changed) {
        st.codeFollowLine = line;
        paintCode();
      }
      if (line && (changed || forceScroll)) revealCodeFollow(line);
      else syncCodeScroll();
      const pct = line && seg ? clamp((Number(MW.S.time) - seg.start) / Math.max(1, seg.frames), 0, 1) * 100 : 0;
      paintCodeFollowBand(pct);
    }
    function revealCodeFollow(line) {
      const ta = $('#codeInput');
      if (!ta || !line) return;
      const style = getComputedStyle(ta);
      const lh = parseFloat(style.lineHeight) || 21;
      const padTop = parseFloat(style.paddingTop) || 0;
      const top = padTop + (line - 1) * lh, bottom = top + lh;
      const view = ta.clientHeight, cur = ta.scrollTop;
      if (view > 0 && (top < cur + view * 0.08 || bottom > cur + view * 0.78)) {
        ta.scrollTop = clamp(top - view * 0.35, 0, Math.max(0, ta.scrollHeight - view));
      }
      syncCodeScroll();
    }
    function paintCodeFollowBand(pct) {
      const band = $('#codeFollowBand'), hl = $('#codeHighlight'), ta = $('#codeInput');
      if (!band || !hl || !ta) return;
      if (!codeFollowActive() || !st.codeFollowLine) { band.hidden = true; return; }
      const lines = ta.value.split('\n').length;
      if (st.codeFollowLine > lines) { band.hidden = true; return; }
      const style = getComputedStyle(hl);
      const lh = parseFloat(style.lineHeight) || 21;
      const padTop = parseFloat(style.paddingTop) || 0;
      band.hidden = false;
      band.style.height = lh + 'px';
      band.style.transform = `translateY(${padTop + (st.codeFollowLine - 1) * lh - hl.scrollTop}px)`;
      const fill = band.firstElementChild;
      if (fill && pct != null) fill.style.width = clamp(pct, 0, 100).toFixed(2) + '%';
    }

    function markSelected() {
      if(st.page)st.page.selected=MW.S.selection.line;
      const line = MW.S.selection.line;
      $$('#scriptList .srow').forEach((el) => el.classList.toggle('selected', Number(el.dataset.line) === line));
      paintFollow();
    }

    /* ---------------- 剧本跟随播放（专业模式） ---------------- */
    function followEnabled() { return MW.FollowPlay?.on !== false; }
    function syncFollowBtn() {
      const btn = $('#scriptFollowBtn'); if (!btn) return;
      const on = followEnabled();
      btn.setAttribute('aria-pressed', on ? 'true' : 'false');
      btn.classList.toggle('active', on);
      btn.title = on
        ? '剧本卡片跟着播放位置自动滚动；点一下可关闭，方便自由滚动修改'
        : '已关闭剧本跟随播放；点一下重新开启，播放时卡片会跟着推进';
    }
    function paintFollow() {
      const line = MW.S.playing && followEnabled() ? st.followLineNo : 0;
      $$('#scriptList .srow').forEach(el => el.classList.toggle('follow-current', !!line && Number(el.dataset.line) === line));
    }
    // 播放推进时把当前台词卡稳定托在视口约三分之一处，像提词器一样逐句滚动；编辑中/筛选不到就跳过。
    function followToLine(line) {
      line = Number(line) || 0;
      if (!line || !st.page || st.editing || !followEnabled() || !MW.S.playing || MW.S.mode !== 'pro' || MW.S.ui.dock !== 'script') return;
      if (!st.page.rows.some(r => r.line === line)) return;
      st.followLineNo = line;
      st.pendingReveal = line;
      drawPage(line);
      const list = $('#scriptList');
      if (!list || !list.clientHeight) { paintFollow(); return; }
      const row = list.querySelector(`.srow[data-line="${line}"]`);
      if (row) {
        const r = row.getBoundingClientRect(), v = list.getBoundingClientRect();
        const target = list.scrollTop + (r.top - v.top) - Math.max(0, (v.height - r.height) * 0.32);
        list.scrollTop = clamp(target, 0, Math.max(0, list.scrollHeight - list.clientHeight));
      }
      paintFollow();
    }

    /** 统一定位剧本行：AVG 切到 AVG 自己的源码视图；专业模式切到源码页签；两种模式都把整句高亮。
     *  普通模式打开剧本；其它模式先回专业模式再定位。 */
    async function locateScriptLine(line) {
      const target = Number(line) || (MW.S.selection && MW.S.selection.line) || 0;
      if (!target || !MW.S.doc) return false;
      const mode = MW.S.mode;
      if (mode === 'normal') {
        try { if (window.MWEcho && typeof window.MWEcho.openScript === 'function') await window.MWEcho.openScript(); } catch (e) {}
        MW.selectLine(target, { seek: true });
        const ed = MW.echoNormalEditor ? MW.echoNormalEditor() : null;
        if (ed && typeof ed.revealLine === 'function') { try { ed.revealLine(target); } catch (e) {} }
        else if (ed && typeof ed.setLine === 'function') { try { ed.setLine(target); ed.input?.focus?.({ preventScroll: true }); } catch (e) {} }
        return true;
      }
      if (mode === 'avg' && MW.AVG && typeof MW.AVG.locateSource === 'function') return MW.AVG.locateSource(target);
      if (mode !== 'pro') {
        try { await MW.setMode('pro'); } catch (e) {}
      }
      if (MW.S.mode !== 'pro') return false;
      try { if (typeof MW.clearFocus === 'function') MW.clearFocus(); } catch (e) {}
      if (MW.Workbench && MW.Workbench.key === 'pro' && typeof MW.Workbench.reveal === 'function') {
        try { MW.Workbench.reveal('lines'); } catch (e) {}
      }
      // 只在真正收起时展开；自由布局下重复调用会重排面板并把列表滚动位置清零。
      const dockEl = document.getElementById('scriptDock');
      if (dockEl && dockEl.classList.contains('collapsed')) {
        try { if (typeof MW.setDockCollapsed === 'function') MW.setDockCollapsed(false); } catch (e) {}
      }
      if (MW.S.ui && (MW.S.ui.search || MW.S.ui.filterIssues)) {
        MW.S.ui.search = '';
        MW.S.ui.filterIssues = false;
        const search = $('#scriptSearch'); if (search) search.value = '';
        const filter = $('#filterToggle'); if (filter) filter.classList.remove('active');
      }
      MW.selectLine(target, { seek: true });
      // 直接落到源码：整句（这一行 + 归它的演出行）高亮，看得见它在剧本里的位置
      st.locateMark = MW.ScriptCard.sentenceRange(target);
      if (MW.S.ui.dock !== 'code') setMode('code');
      else paintCode();
      revealCode(st.locateMark);
      return true;
    }

    return { renderCode, onCodeInput, commitCodeBaseline, paintCode, tokenize, syncCodeScroll, paintLocateBand, codeFollowActive, playingSeg, paintCodeFollow, revealCodeFollow, paintCodeFollowBand, markSelected, followEnabled, syncFollowBtn, paintFollow, followToLine, locateScriptLine };
  }

  MW.Features.Editor.createScriptCode = createScriptCode;
})();
