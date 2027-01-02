/* Layer: feature (timeline)
 * Responsibility: Timeline coordinate mapping, snap guides, ruler windowing, incremental lane/timing/look refresh, `render()`, and `clipsFor()`.
 * Depends on: injected ctx from timeline.js controller.
 * Exposes: MW.Features.Timeline.createTimelineRender(ctx) -> { totalFrames, pxPerFrame, frameToX, xToFrame, contentWidth, snapFrames, showSnapLine, hideSnapLine, chooseStep, rulerWindow, inWindow, refreshWindow, updateMarkerSelect, layoutChanged, refreshRuler, refreshTiming, refreshLane, refreshLook, onCompiled, render, fmtTick, clipsFor }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Timeline = MW.Features.Timeline || {};

  function createTimelineRender(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, getReview, getReviewTools, LAYER_FOCUS_KEY, LAYER_MODE_KEY, TrackState, audioTools, clamp, cleanSoundName, esc,
      fmtTime, isAdjustEmpty, isVoiceSound, markCutSelection, markSelected, markTimeline, renderLane, scrollToSelection,
      showViewport, soundLength, trimHandleHTML, updateFoldHint, updateMap, lineLabel, markerFlagHTML, markersOf,
      soundBoxes, soundInfo, soundSeconds, tick,
      applyLayerModeNode, buildGutterHTML, buildHierarchy, collectRows, filterTokens, filterTreeNode, laneMatchesFilter, layerLaneVisible, previousLineMatching, readLayerMode, spriteLayerKey, syncLayerModeControl,
    } = ctx;

    function totalFrames() { return MW.S.tl ? MW.S.tl.totalFrames : 0; }
    function pxPerFrame() { return st.zoom / (MW.S.tl ? MW.S.tl.fps : 30); }
    function frameToX(f) { return f * pxPerFrame(); }
    function xToFrame(x) { return Math.round(x / pxPerFrame()); }
    function contentWidth() {
      // 自定义轨道上的循环视频可以拉得比剧情长：内容宽度要跟着最晚片段延伸
      const tl = MW.S.tl;
      let last = totalFrames();
      const cues = tl && tl.cues;
      if (cues) {
        for (let i = 0; i < cues.length; i++) {
          const end = (cues[i].start || 0) + (cues[i].frames || 0) + 30;
          if (end > last) last = end;
        }
      }
      return Math.max(st.scrollEl.clientWidth, frameToX(last) + 160);
    }

    /* ---------------- 吸附 ---------------- */
    // 每次手势只给 WASM 发一次候选点，移动期间由 Rust 二分匹配左右两端。
    function snapFrames(f,span=0) {
      if(!MW.S.ui.snap || !pxPerFrame()){hideSnapLine();return f;}
      const req={frame:Math.round(f),span:Math.round(span||0),radius:6/pxPerFrame()};
      if(!st.dragging?.indexed){
        const tl=MW.S.tl, types=getReviewTools().snap,points=[];
        if(types.head)points.push(MW.S.time);if(types.edge)points.push(0,tl.totalFrames);
        for(const group of [tl?.segments,tl?.cues,tl?.chapters]) for(const item of group||[]){
          if(!(group===tl.segments?types.dialog:group===tl.cues?types.cue:types.marker))continue;
          if(item.line===st.dragging?.line && !st.dragging?.independent && st.dragging?.kind!=='sfx')continue;
          points.push(item.start,item.end??(item.start+item.frames));
        }
        if(types.marker)for(const m of markersOf())points.push(m.frame);
        for(const el of st.lanesEl.querySelectorAll('.clip[data-start][data-frames]')){
          const id=el.closest('[data-lane]')?.dataset.lane;
          if(el===st.dragging?.clip||el.classList.contains('tl-screened')||el.closest('[hidden]')||!(id==='voice'||id==='sfx'||id==='music'?types.audio:id==='dialog'||id?.startsWith('layer:Bb')?types.dialog:types.cue))continue;
          const start=+el.dataset.start;points.push(start,start+(+el.dataset.frames));
        }
        req.points=points;
        if(st.dragging)st.dragging.indexed=true;
      }
      const result=MW.Rules.call('cut.snap',req);
      if(result.guide==null)hideSnapLine();else showSnapLine(result.guide);
      return result.frame;
    }

    function showSnapLine(frame) {
      if (!st.contentEl) return;
      let el = st.contentEl.querySelector('.snap-line');
      if (!el) {
        el = document.createElement('div');
        el.className = 'snap-line';
        // 位置/颜色/层级全部交给 timeline.css 的 .snap-line；这里只保定位方式，left 由下面按帧写
        el.style.cssText = 'position:absolute';
        st.contentEl.appendChild(el);
      }
      el.style.left = frameToX(frame) + 'px';
    }

    function hideSnapLine() {
      if (!st.contentEl) return;
      const el = st.contentEl.querySelector('.snap-line');
      if (el) el.remove();
    }

    function chooseStep() {
      const fps = MW.S.tl ? MW.S.tl.fps : 30;
      const candidates = [0.5, 1, 2, 5, 10, 15, 30, 60, 120, 180, 300, 600, 1200];
      return candidates.find((s) => s * st.zoom >= 54) || Math.ceil(54 / st.zoom / 3600) * 3600;
    }

    // 一小时长稿按秒排满会有几千个节点。只生成视窗和前后各一屏的尺标。
    function rulerWindow(scroller,holder,seconds,step,unit,makeTick){
      const count=Math.floor(seconds/step)+2;
      let first=-1,last=-1;
      return function drawTicks(snapshot){
        const left=snapshot?.left??scroller.scrollLeft, width=Math.max(snapshot?.width??scroller.clientWidth,640), stride=step*unit;
        const a=Math.max(0,Math.floor(left/stride)),b=Math.min(count,Math.ceil((left+width)/stride)+1);
        if(a>=first&&b<=last)return;
        const pad=Math.ceil(width/stride);
        first=Math.max(0,a-pad);last=Math.min(count,b+pad);
        let html='';for(let i=first;i<last;i++)html+=makeTick(i*step,i);
        holder.innerHTML=html;
      };
    }
    // 长稿只建立当前视窗和左右各两屏的详细片段。搜索、吸附、剪辑仍用完整时间轴。
    function inWindow(s){
      return !st.clipWindow||s.start<=st.clipWindow.end&&(s.end??s.start+(s.frames||30))>=st.clipWindow.start;
    }
    function refreshWindow(){
      if(!st.clipWindow||st.dragging||MW.S.mode!=='pro')return;
      const left=st.scrollEl.scrollLeft,width=st.scrollEl.clientWidth;
      if(left<st.clipWindow.left||left+width>st.clipWindow.right){st.tlRenderRev++;render();}
    }
    function updateMarkerSelect(tl) {
      const pick = MW.$('#tlMarkList');
      if (!pick) return;
      const fps = tl?.fps || 30;
      const list = markersOf();
      const sig = JSON.stringify(list.map(m => [m.id, m.frame, m.name, m.color])) + '|' + fps;
      if (sig === st.markListSig) return;
      st.markListSig = sig;
      pick.replaceChildren(new Option('标记跳转', ''));
      list.forEach(m => pick.add(new Option(`${m.name} · ${fmtTime(clamp(m.frame, 0, Math.max(0, (tl?.totalFrames || 0) - 1)), fps)}`, m.id)));
      pick.disabled = !list.length;
      if (!list.length) pick.value = '';
    }
    function layoutChanged(){
      if(!st.scrollEl||MW.S.mode!=='pro')return;
      const wPx=contentWidth()+'px';if(st.contentEl.style.width!==wPx)st.contentEl.style.width=wPx;
      if(st.followOnOpen && st.scrollEl.clientWidth){st.followOnOpen=false;scrollToSelection();}
      st.refreshTicks?.();showViewport();refreshWindow();
    }
    function refreshRuler(tl,w,snapshot){
      const step=chooseStep();
      let ticks='<div class="tl-ticks"></div>';
      const chapters = (tl.chapters && tl.chapters.length) ? tl.chapters : [{ title: (MW.S.source && MW.S.source.episode) || '全片', start: 0, end: tl.totalFrames, line: 0 }];
      chapters.forEach((c) => {
        const x = frameToX(c.start), ww = frameToX(c.end - c.start);
        if(ww<22)return; // 过短的章节可从全片导航选择，不让文字挤压相邻章节。
        ticks += `<div class="chapter-span" style="left:${x}px;width:${ww}px">${esc(c.title)}</div>`;
      });
      markersOf().forEach((m) => { ticks += markerFlagHTML(m, tl); });
      st.rulerEl.innerHTML = ticks;
      getReview().paint();
      st.refreshTicks=rulerWindow(st.scrollEl,st.rulerEl.firstElementChild,tl.totalFrames/tl.fps,step,st.zoom,(s,i)=>{
        const major=i%2===0;
        return `<div class="tick ${major?'major':''}" style="left:${s*st.zoom}px">${major?`<span>${fmtTick(s)}</span>`:''}</div>`;
      });

      const left=snapshot?.left??st.scrollEl.scrollLeft,view=Math.max(snapshot?.width??st.scrollEl.clientWidth,640);
      st.clipWindow=tl.stmts.length>160&&w>view*4?{
        left:left-view,right:left+2*view,start:xToFrame(left-2*view),end:xToFrame(left+3*view)
      }:null;
    }
    // 只有时长变化时，轨道树、分组、焦点和行号仍然有效。沿用现有容器，
    // 只替换发生了几何或内容变化的片段；所有轨道处理完才校正一次选中态。
    function refreshTiming(){
      // 轨道高度和数量不变：先一次读完视窗，避免写完每组 DOM 都强制浏览器排版。
      const tl=MW.S.tl,width=st.scrollEl.clientWidth,w=Math.max(width,frameToX(totalFrames())+160);
      const snapshot={width,left:Math.min(st.scrollEl.scrollLeft,w-width)};
      st.contentEl.style.width=w+'px';
      updateMap(tl,snapshot);refreshRuler(tl,w,snapshot);
      for(const el of st.lanesEl.querySelectorAll('[data-lane]')){
        // 顺排文本移时不会新增调整效果。依据整轨合并结果，而非当前可见窗口判断空轨。
        if(el.dataset.lane==='adjust'&&isAdjustEmpty())continue;
        refreshLane(el,true);
      }
      audioTools.layout();getReviewTools().filter();st.refreshTicks(snapshot);markSelected();markCutSelection();tick();
    }
    function refreshLane(el,batch=false){
      if(!el)return;
      const lane=el.dataset.lane;
      const html=clipsFor(lane,MW.S.tl.segments)||`<div class="lane-empty">本集没有${lane==='main'?'主线':'该类'}片段</div>`;
      if(el._source===html)return;
      el.innerHTML=html;el._source=html;st.lanesEl._content='patched';
      MW.Features?.TimelinePolish?.syncClipAvatars?.();
      if(!batch){markSelected();markCutSelection();}
    }
    function refreshLook(change){
      const a=change.previous.scene,b=change.segments[0].scene;
      const changed=b.sprites.filter((sp,i)=>sp.alpha!==a.sprites[i].alpha);
      // 过零可能创建或删除整条立绘轨，否则只需要重新合并有变化的槽位。
      if(b.sprites.some((sp,i)=>(sp.alpha>0)!==(a.sprites[i].alpha>0)))return render();
      markTimeline(MW.S.tl);
      for(const key of new Set(changed.map(spriteLayerKey)))refreshLane(st.lanesEl.querySelector(`[data-lane="layer:${key}"]`));
      if(changed.length)refreshLane(st.lanesEl.querySelector('[data-lane="cast"]'));
      if(['grade','dim','vignette','flash','glitch','shake'].some(k=>a[k]!==b[k])
          ||Object.keys(b.weather).some(k=>a.weather[k]!==b.weather[k]))refreshLane(st.lanesEl.querySelector('[data-lane="adjust"]'));
    }
    function onCompiled(change){
      st.previousHit=null;
      if(MW.S.mode!=='pro'||!st.lanesEl)return;
      if(MW.S.tl?.sequences?.length)return render();
      if(change?.kind==='appearance'&&st.lanesEl._content)return refreshLook(change);
      if(change?.kind!=='text'||!st.lanesEl._content)return render();
      if(change.shift)return refreshTiming();
      const s=change.segments[0];
      if(!s||s.track||s.scene.title)return render();
      markTimeline(MW.S.tl);
      // 同时长台词不改变所有轨道的几何。主轨就地更新，气泡可能和左右邻居合并或拆开。
      for(const clip of st.lanesEl.querySelectorAll(`.clip[data-line="${s.line}"]`)){
        const lane=clip.closest('[data-lane]')?.dataset.lane;
        if(lane!=='main'&&lane!=='dialog')continue;
        clip.closest('[data-lane]')._source=null;
        clip.querySelector('.cl-label').textContent=lane==='main'?lineLabel(s.line):s.label;
        clip.title=(lane==='main'?lineLabel(s.line,40):s.label)+' · '+fmtTime(s.start,MW.S.tl.fps);
      }
      MW.Features?.TimelinePolish?.syncClipAvatars?.();
      refreshLane(st.lanesEl.querySelector('[data-lane="layer:Bb"]'));
      // 完整渲染不能拿局部改写前的模板做相等判断。
      st.lanesEl._content='patched';tick();
    }

    function render(opts) {
      if (!st.rulerEl || MW.S.mode!=='pro') return;
      const tl = MW.S.tl;
      if (tl !== st.tlLastObj) { st.tlLastObj = tl; st.tlRenderRev++; }
      const quickSig = `${st.tlRenderRev}|${MW.S.ui.timelineMode}|${st.zoom}|${st.sequenceScope||''}|${MW.CommandZh?.language?.()||''}|${MW.$('#tlFilter')?.value||''}|${localStorage.getItem(LAYER_MODE_KEY)||''}|${localStorage.getItem(LAYER_FOCUS_KEY)||''}`;
      if (opts?.cached && quickSig === st.tlLastSig && st.lanesEl._content != null && !st.lanesEl.querySelector('.tl-empty')) {
        if (st.followOnOpen) { st.followOnOpen = false; requestAnimationFrame(() => { if (MW.S.mode === 'pro') scrollToSelection(); }); }
        markSelected(); markCutSelection(); tick(); requestAnimationFrame(() => { if (MW.S.mode === 'pro') updateFoldHint(); });
        return;
      }
      const w = contentWidth();
      st.contentEl.style.width = w + 'px';
      updateMap(tl);
      const seq=tl?.sequences||[],scope=seq.find(c=>c.id===st.sequenceScope);
      const toggle=MW.$('#tlSequenceScope');toggle.hidden=!seq.length;toggle.textContent=scope?'返回总览':st.sequenceScope==='all'?'全部展开':'收起剧本';
      const allTracks = MW.S.ui.timelineMode === 'pro';
      const tree = buildHierarchy();
      const layerKeys = [...new Set(tree.flat.filter((l) => l.layerKey).map((l) => l.layerKey))];
      const storedLayerMode = readLayerMode();
      const layerMode = storedLayerMode.mode === 'focus' && !layerKeys.includes(storedLayerMode.focus)
        ? { mode: 'all', focus: '' } : storedLayerMode;
      syncLayerModeControl(layerKeys, layerMode);
      const tokens = filterTokens();
      const outerNodes = tree.outer.filter((l) => layerLaneVisible(l, layerMode)
        && (!tokens || l.id.startsWith('seq:') || laneMatchesFilter(l)));
      const rootFiltered = (seq.length && st.sequenceScope === 'all')
        ? null
        : filterTreeNode(applyLayerModeNode(tree.root, layerMode));
      const rows = [];
      for (const l of outerNodes) rows.push({ node: l, hidden: false, depth: 0, expanded: true, isParent: false });
      if (rootFiltered) collectRows(rootFiltered, false, 0, allTracks, rows);
      const ts = TrackState.read();
      // gutter：父行（根/分组）带展开箭头与 aria-expanded；并行轨带小眼睛/锁；图层轨带“只看此层”。
      const gutter = buildGutterHTML(rows, { ts, layerMode, allTracks });
      if(st.gutterEl._source!==gutter){st.gutterEl.innerHTML=gutter;st.gutterEl._source=gutter;}
      if (!tl || !tl.segments.length) {
        st.clipWindow=null;st.refreshTicks=null;st.rulerEl.innerHTML = '';st.lanesEl._content=null;tick();
        st.lanesEl.innerHTML = '<div class="tl-empty">写第一句台词后，这里会长出可拖的时间轴 <button type="button" class="btn small ghost" data-tl-empty-add="1">写第一句台词</button></div>';
        const addEmptyBtn = st.lanesEl.querySelector('[data-tl-empty-add]');
        if (addEmptyBtn) addEmptyBtn.onclick = () => MW.$('#addLineBtn')?.click();
        st.playheadEl.style.left = '0px';
        return;
      }
      refreshRuler(tl,w);
      const segs = tl.segments;
      const html = rows.map((r) => {
        const l = r.node, hiddenAttr = r.hidden ? ' hidden' : '', style = `height:${l.h}px`;
        if (l.kind === 'group') {
          const n = (l.children || []).length;
          return `<div class="tl-lane tl-group-row lane-group"${hiddenAttr} style="${style}" data-group="${esc(l.group)}" data-group-toggle="${esc(l.group)}" role="button" tabindex="0" aria-expanded="${r.expanded}"><span class="tl-group-hint">${r.expanded ? '已展开' : '点击展开'} · ${n} 条子轨道</span></div>`;
        }
        if (l.kind === 'root') {
          const clips = clipsFor('main', segs) || '<div class="lane-empty">本集没有主线片段</div>';
          return `<div class="tl-lane tl-root-lane"${hiddenAttr} style="${style}" data-lane="main" aria-expanded="${r.expanded}">${clips}</div>`;
        }
        const clips = clipsFor(l.id, segs);
        const fill = clips || '<div class="lane-empty">本集没有该类片段</div>';
        return `<div class="tl-lane"${hiddenAttr} style="${style}" data-lane="${esc(l.id)}">${fill}</div>`;
      }).join('');
      if(st.lanesEl._content!==html||st.lanesEl.querySelector('.tl-empty')){
        st.lanesEl.innerHTML=html;st.lanesEl._content=html;
      }
      st.tlLastSig = quickSig;
      if(scope)for(const clip of st.lanesEl.querySelectorAll('.clip[data-line]')){
        const n=+clip.dataset.line;clip.hidden=!clip.hasAttribute('data-sequence')&&(n<scope.firstLine||n>scope.lastLine);
      }else for(const clip of st.lanesEl.querySelectorAll('.clip[hidden]'))clip.hidden=false;
      audioTools.layout();getReviewTools().filter();
      if(st.followOnOpen&&st.scrollEl.clientWidth){st.followOnOpen=false;scrollToSelection();}
      st.refreshTicks();markSelected();markCutSelection();
      tick();
      updateFoldHint();
      // 轨道名在 .tl-gutter、轨道条在 .tl-scroll，两个兄弟节点：纵向滚动必须同步，否则名与条错行
      if (!st.scrollEl._syncBound) {
        st.scrollEl._syncBound = true;
        st.scrollEl.addEventListener('scroll', () => { if (st.gutterEl) st.gutterEl.scrollTop = st.scrollEl.scrollTop; st.refreshTicks?.();showViewport();refreshWindow();updateFoldHint(); }, { passive: true });
      }
      MW.emit?.('timeline-rendered');
    }

    function fmtTick(s) {

      if (s < 60) return Math.round(s) + 's';
      return Math.floor(s / 60) + ':' + String(Math.round(s % 60)).padStart(2, '0');
    }
    function clipsFor(lane, segs) {
      const tl = MW.S.tl;
      const byIndex = (i) => tl.segments[i];
      const fps = tl.fps;
      if(lane.startsWith('global.'))return tl.cues.filter(c=>c.id===lane).map(c=>`<button type="button" class="clip music" data-global-line="${c.line}" data-global-start="${c.start}" data-global-frames="${c.frames}" style="left:${frameToX(c.start)}px;width:${Math.max(15,frameToX(c.frames))}px" title="${esc(c.params.text||c.params.src)} · ${esc(fmtTime(c.start, fps))} · 拖动调整起始帧，点击编辑"><span class="cl-label">${esc(c.params.text||c.params.src)}</span></button>`).join('');
      if(lane.startsWith('seq:'))return tl.sequences.filter(c=>c.track===+lane.slice(4)).map(c=>
        `<button type="button" class="clip title" data-sequence="${c.firstLine}" data-line="${c.firstLine}" data-seq-start="${c.start}" data-seq-track="${c.track}" data-seq-frames="${c.frames}" style="left:${frameToX(c.start)}px;width:${Math.max(12,frameToX(c.frames))}px" title="${esc(c.name)} · ${c.frames} 帧 · 拖动调整起点/轨道，点击进入细调"><span class="cl-label">${esc(c.name)} · ${c.frames} 帧</span></button>`).join('');
      if (lane === 'audio') return clipsFor('music', segs) + clipsFor('sfx', segs);
      if (lane === 'bg') {
        // 显式时长的背景行独立成片段（拖入/裁剪成 3 秒），其余背景持续到下一次切换
        const runs = [];
        for (const seg of segs) {
          if (!seg.scene.background) continue;
          const key = seg.scene.background.key;
          const raw = (MW.getLine(seg.line) || '').trim();
          const explicit = /^<background>/i.test(raw) && !!(MW.getOv(seg.line) || {}).duration;
          const last = runs[runs.length - 1];
          if (last && last.key === key && last.end === seg.start && !last.explicit) last.end = seg.end;
          else runs.push({ key, line: seg.line, start: seg.start, end: seg.end, explicit });
        }
        return runs.map((r) => {
          const raw=(MW.getLine(r.line)||'').trim();
          const target=/^<background>/i.test(raw)?r.line:previousLineMatching(r.line,/^<background>(?:<[^>]+>)?\s*:/i);
          return `<div class="clip bg" data-start="${r.start}" data-frames="${r.end-r.start}" data-line="${r.line}" data-drag-line="${target||r.line}" style="left:${frameToX(r.start)}px;width:${Math.max(8, frameToX(Math.max(1, r.end - r.start)))}px" title="${esc(r.key)} · 拖动调整起始时间"><span class="cl-label">${esc(r.key)}</span>${trimHandleHTML()}</div>`;
        }).join('');
      }
      if (lane === 'music') {
        // BGM 区间：只取 scene.music 变化，不混入音效；显式时长的 BGM 行独立成片段
        const runs = [];
        for (const seg of segs) {
          const cur = seg.scene?.music ?? null;
          if (!cur) continue;
          const raw = (MW.getLine(seg.line) || '').trim();
          const explicit = /^<BGM>/i.test(raw) && !!(MW.getOv(seg.line) || {}).duration;
          const last = runs[runs.length - 1];
          if (last && last.name === cur && last.end === seg.start && !last.explicit) last.end = seg.end;
          else runs.push({ name: cur, line: seg.line, start: seg.start, end: seg.end, explicit });
        }
        return runs.map((r) => {
          const raw=(MW.getLine(r.line)||'').trim();
          const target=/^<BGM>/i.test(raw)?r.line:previousLineMatching(r.line,/^<BGM>\s*:/i);
          return `<div class="clip music" data-start="${r.start}" data-frames="${r.end-r.start}" data-line="${r.line}" data-drag-line="${target||r.line}" style="left:${frameToX(r.start)}px;width:${Math.max(8, frameToX(Math.max(1, r.end - r.start)))}px" title="♪ ${esc(r.name)} · 拖动调整起始时间"><span class="cl-label">♪ ${esc(r.name)}</span>${trimHandleHTML()}</div>`;
        }).join('');
      }
      if (lane === 'sfx') {
        // 音效：优先按内核拆好的音效事件（含延迟与时长），旧产物回退 scene.sfx；
        // data-sfx 指向原文 `{...}` 序号，拖动时可以精确改写该条音效的延迟/所在句。
        const out = [], seen = new Set();
        for (const s of segs) {
          if (!s.frames) continue;
          if (s.stmtStart != null && s.stmtStart !== s.start) continue;
          const raw = MW.getLine(s.line) || '';
          const boxes = soundBoxes(raw);
          const usedBoxes = new Set();
          const claimBox = (name) => {
            const want = cleanSoundName(name);
            let idx = boxes.findIndex((b, i) => !usedBoxes.has(i) && !isVoiceSound(b) && b.name === want);
            if (idx < 0) idx = boxes.findIndex((b, i) => !usedBoxes.has(i) && !b.star && b.name === want);
            if (idx >= 0) usedBoxes.add(idx);
            return idx;
          };
          const tracks = soundInfo(s).tracks.filter((t) => !t.voice);
          for (const t of tracks) {
            const boxIdx = claimBox(t.name);
            const key = `${s.line}:${t.name}:${t.delay || 0}:${boxIdx}`;
            if (seen.has(key)) continue;
            seen.add(key);
            const start = s.start + (t.delay || 0);
            const delay = t.delay || 0;
            const maxDelay = Math.max(0, (MW.stmtOfLine(s.line)?.frames ?? s.frames ?? 1) - 1);
            const drag = boxIdx >= 0 ? ` data-sfx="${boxIdx}" data-sfx-name="${esc(boxes[boxIdx].nameRaw)}" data-sfx-base="${s.start}" data-sfx-delay="${delay}" data-sfx-max="${maxDelay}"` : '';
            // 星标配音用标注的秒数；普通音效用音频文件的实际长度
            const seconds = t.seconds || soundSeconds(t.name);
            out.push(`<div class="clip sfx" data-start="${start}" data-frames="${Math.max(1,Math.round((seconds||.28)*fps))}" data-line="${s.line}"${drag} style="left:${frameToX(start)}px;width:${Math.max(6, st.zoom * (seconds || .28))}px" title="音效 ${esc(t.name)} · ${esc(fmtTime(start, fps))}${esc(soundLength(seconds))} · 可左右拖动调整时间"><span class="cl-label">${esc(t.name)}</span></div>`);
          }
          if (!Array.isArray(s.audio) && !tracks.length && (s.scene?.sfx || []).length) {
            for (const rawName of s.scene.sfx) {
              const name = String(rawName).split('/').pop();
              const key = `${s.line}:${rawName}:0`;
              if (seen.has(key)) continue;
              seen.add(key);
              const boxIdx = claimBox(rawName);
              const drag = boxIdx >= 0 ? ` data-sfx="${boxIdx}" data-sfx-name="${esc(boxes[boxIdx].nameRaw)}" data-sfx-base="${s.start}" data-sfx-delay="0" data-sfx-max="${Math.max(0, (MW.stmtOfLine(s.line)?.frames ?? s.frames ?? 1) - 1)}"` : '';
              const seconds = soundSeconds(name);
              out.push(`<div class="clip sfx" data-start="${s.start}" data-frames="${Math.max(1,Math.round((seconds||.28)*fps))}" data-line="${s.line}"${drag} style="left:${frameToX(s.start)}px;width:${Math.max(6, st.zoom * (seconds || .28))}px" title="音效 ${esc(name)} · ${esc(fmtTime(s.start, fps))}${esc(soundLength(seconds))} · 可左右拖动调整时间"><span class="cl-label">${esc(name)}</span></div>`);
            }
          }
        }
        return out.join('');
      }
      return renderLane(lane, segs);
    }

    return { totalFrames, pxPerFrame, frameToX, xToFrame, contentWidth, snapFrames, showSnapLine, hideSnapLine, chooseStep, rulerWindow, inWindow, refreshWindow, updateMarkerSelect, layoutChanged, refreshRuler, refreshTiming, refreshLane, refreshLook, onCompiled, render, fmtTick, clipsFor };
  }

  MW.Features.Timeline.createTimelineRender = createTimelineRender;
})();
