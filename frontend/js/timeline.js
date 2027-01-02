/* 摸工坊 · 时间轴 */
(function () {
  'use strict';
  const MW = window.MW;
  const { clamp, esc, fmtTime, icon } = MW;

  let zoom = clamp(Number(localStorage.getItem('mw.tlZoom')) || 64, .001, 220);
  let rulerEl, lanesEl, gutterEl, contentEl, playheadEl, scrollEl;
  let dragging = null;
  let selectedClip = null, sequenceScope = null, clipClipboard = null;
  let timelineActive = false, suppressClipClick = false;
  let dropHintEl = null;
  let markListSig = '';
  let tlRenderRev = 0, tlLastObj = null, tlLastSig = '';

  /* ---------------- 时间轴打标（工程级，随 .emprojects / .rgpj 保存） ----------------
   * 标记只记录帧位置、名称、颜色，用于快速跳转；不改剧本、不参与编译和画面。 */
  const MARK_COLORS = ['#e8b55b', '#e06c75', '#61afef', '#98c379', '#c678dd', '#56b6c2'];
  const markersCtrl = MW.Features.Timeline.createMarkers({ MARK_COLORS, clamp, esc, fmtTime, totalFrames: (...a) => totalFrames(...a), locate: (...a) => locate(...a) });
  function sanitizeMarkers(list) { return markersCtrl.sanitizeMarkers(list); }
  function markersOf(doc = MW.S.doc) { return markersCtrl.markersOf(doc); }
  function markerById(id) { return markersCtrl.markerById(id); }
  function maxMarkerFrame() { return markersCtrl.maxMarkerFrame(); }
  function writeMarkers(next, label) { return markersCtrl.writeMarkers(next, label); }
  function jumpToMarker(id, opts = {}) { return markersCtrl.jumpToMarker(id, opts); }
  function jumpMarker(dir = 1) { return markersCtrl.jumpMarker(dir); }
  function addMarkerAt(frame, opts = {}) { return markersCtrl.addMarkerAt(frame, opts); }
  function updateMarker(id, patch = {}) { return markersCtrl.updateMarker(id, patch); }
  function removeMarker(id) { return markersCtrl.removeMarker(id); }
  function editMarker(id) { return markersCtrl.editMarker(id); }
  function markerFlagHTML(m, tl) {
    const frame = clamp(m.frame, 0, Math.max(0, (tl?.totalFrames || 0) - 1));
    const fps = tl?.fps || 30;
    const short = m.name.length > 6 ? m.name.slice(0, 6) + '…' : m.name;
    return `<button type="button" class="tl-mark" data-marker-id="${esc(m.id)}" style="left:${frameToX(frame)}px" title="${esc(m.name)} · ${esc(fmtTime(frame, fps))}（单击跳转 · 双击编辑 · 右键更多）" aria-label="标记 ${esc(m.name)}，${esc(fmtTime(frame, fps))}"><span class="tl-mark-flag" style="background:${m.color};color:#1b1712">${esc(short)}</span></button>`;
  }

  /* ---------------- 图层轴显示模式（只记忆在 localStorage，不写剧本） ----------------
   * all   = 显示全部已有图层轨道（默认，保持与既有验收一致）
   * hide  = 隐藏常驻立绘/常驻气泡等辅助槽位，保留动态角色立绘与对话气泡
   * focus = 只看某一层（mw.tlLayerFocus），其余图层轨暂时收起
   * 非图层轨道（章节/台词/轨道/演出事件…）在所有模式下始终显示。 */
  const LAYER_MODE_KEY = 'mw.tlLayerMode';
  const LAYER_FOCUS_KEY = 'mw.tlLayerFocus';
  const layerModeCtrl = MW.Features.Timeline.createLayerMode({
    $: MW.$, esc, LAYER_MODE_KEY, LAYER_FOCUS_KEY, render: (...a) => render(...a),
  });
  const {
    readLayerMode, writeLayerMode, isAuxLayerKey, layerLaneVisible,
    layerLabelInfo, toggleLayerFocus, syncLayerModeControl,
  } = layerModeCtrl;
  function enterSequence(line){
    const c=MW.S.tl?.sequences?.find(x=>x.firstLine===line);
    sequenceScope=c?.id||'all';MW.S.ui.timelineMode='pro';render();
    if(c){MW.selectLine(c.firstLine+1,{seek:false});setZoom(scrollEl.clientWidth*.8*MW.S.tl.fps/c.frames);locate(c.start);}
    else fit();
  }

  /* ---------------- 轨道状态：小眼睛（停用）/ 锁 ----------------
   * 状态写进剧本注释行，跟回声扩展注释走同一套：# mw-track:2 mute=1 lock=0
   * 这样所有模式看到的是同一份真实剧本，切换/导出/导入都同步。
   * mute = 停用预览演出，保留位置；lock = 禁止时间轴修改。 */
  const TRACK_LIMIT = 64;
  const TRACK_MARK = /^\s*#\s*mw-track:(\d+)(.*)$/i;
  // 自定义轨道可以放到的舞台层级
  const CUSTOM_LAYERS = [['below-bg', '背景下方'], ['above-bg', '背景上方'], ['below-sprite', '立绘下方'], ['above-sprite', '立绘上方'], ['above-bubble', '气泡上方'], ['top', '最顶层']];
  const CUSTOM_LAYER_LABEL = Object.fromEntries(CUSTOM_LAYERS);
  const trackStateCtrl = MW.Features.Timeline.createTrackState({ CUSTOM_LAYERS, CUSTOM_LAYER_LABEL, TRACK_LIMIT, TRACK_MARK });
  /** 把自定义轨道按层级插入 config.zorder（X<轨道号>），保证舞台按所选层级绘制。 */
  function syncCustomZorder(doc) { return trackStateCtrl.syncCustomZorder(doc); }
  const TrackState = (MW.TrackState = {
    ...trackStateCtrl.TrackState,
    async addCustom(name, layer) { return trackStateCtrl.TrackState.addCustom(name, layer); },
    async removeCustom(n) { return trackStateCtrl.TrackState.removeCustom(n); },
    async reorderCustom(ns) { return trackStateCtrl.TrackState.reorderCustom(ns); },
  });
  MW.syncCustomZorder = syncCustomZorder;

  // 音频分类沿用播放器。内核会按并行事件切开同一句，录音只铺一次。
  const audioCache=new WeakMap();
  function soundInfo(seg){
    const raw=seg.raw||MW.getLine(seg.line),cached=audioCache.get(seg);
    const rule=seg.dialogue?MW.SoundMagic.rules().get(seg.line):null;
    if(cached?.raw===raw&&cached.rule===rule)return cached;
    const tracks=rule||seg.audio?.length||seg.scene?.sfx?.length?MW.Sound.tracks(seg):[],recorded=tracks.find(t=>t.voice);
    const pending=!tracks.noSpeech&&!recorded&&seg.dialogue&&raw.includes('{*')&&soundBoxes(raw).some(b=>b.name.startsWith('*'));
    const result={raw,tracks,recorded,pending,rule};audioCache.set(seg,result);return result;
  }
  /* ---------------- 台词行内音效框 `{名字}` / `{名字;延迟帧}` ---------------- */
  const cleanSoundName = (s) => String(s == null ? '' : s).trim().replace(/^(['"])([\s\S]*)\1$/, '$2');
  /* 音效块按音频实际长度铺开：时长由 MW.SoundDuration 按素材缓存（和剧本卡片共用一份）。
     没量到之前先画最窄的占位，量到后重画一次；量不出来（没有文件 / 格式解不了）保持原来的 0.28 秒窄条。 */
  let soundSubscribed = false;
  function soundSeconds(name) {
    const SD = MW.SoundDuration;
    if (!SD) return 0;
    const path = SD.pathOf(name);
    const known = SD.seconds(path);
    if (known || !path) return known;
    if (!soundSubscribed) {
      soundSubscribed = true;
      SD.subscribe(MW.debounce(() => { if (MW.S.mode === 'pro') { tlRenderRev++; render(); } }, 180));
    }
    SD.measure(path);
    return 0;
  }
  const soundLength = (seconds) => (seconds ? ` · 长 ${MW.Features.Editor.formatSoundSeconds ? MW.Features.Editor.formatSoundSeconds(seconds) : seconds.toFixed(1) + 's'}` : '');
  const isVoiceSound = (box) => { const nm = cleanSoundName(box.name); return box.star || /^@?voice[:/]/i.test(nm) || nm.startsWith('@/voice') || nm.startsWith('@/convert') || nm.includes('/') || nm.includes('\\'); };
  function soundBoxes(raw) {
    return MW.Rules.call('soundBox.parse', { raw: String(raw || '') });
  }
  function changeSoundBox(raw, tokenIndex, replace) {
    const line = String(raw || '');
    const box = soundBoxes(line)[tokenIndex];
    if (!box) return line;
    return line.slice(0, box.index) + replace(box) + line.slice(box.index + box.full.length);
  }
  function updateSoundBoxDelay(raw, tokenIndex, delay) {
    return MW.Rules.call('soundBox.updateDelay', { raw: String(raw || ''), tokenIndex: Number(tokenIndex), delay: Number(delay) || 0 });
  }
  function removeSoundBox(raw, tokenIndex) {
    return MW.Rules.call('soundBox.remove', { raw: String(raw || ''), tokenIndex: Number(tokenIndex) });
  }
  function appendSoundBox(raw, name, delay) {
    const line = String(raw || '');
    if (!MW.dialogParts(line.trimEnd())) return null;
    return MW.Rules.call('soundBox.append', { raw: line, name: String(name || ''), delay: Number(delay) || 0 });
  }
  function dialogSegmentAtFrame(frame) {
    const segs = ((MW.S.tl && MW.S.tl.segments) || []).filter((s) => s && s.dialogue && s.frames > 0);
    if (!segs.length) return null;
    const at = segs.find(s => frame >= s.start && frame < s.end);
    if (at) return at;
    let best = null, dist = Infinity;
    for (const s of segs) {
      const a = s.stmtStart ?? s.start, d = frame < a ? a - frame : Math.max(0, frame - ((s.stmtEnd ?? s.end) - 1));
      if (d < dist) { dist = d; best = s; }
    }
    return best;
  }
  function replayLabel(scene){
    const dice=scene.dice?.items.map(roll=>`${roll.label} D${roll.faces} → ${roll.roll} ${roll.level}`)||[];
    const hp=Object.entries(scene.hp||{}).map(([name,v])=>`${name} 血量 ${v.begin} → ${v.finish}`);
    return [...dice,...hp].join(' · ');
  }
  /* ---------------- 层级轨道树（已抽离至 features/timeline/hierarchy.js） ---------------- */
  const hierarchyCtrl = MW.Features.Timeline.createHierarchy({
    layerLabelInfo, soundInfo, TrackState, TRACK_LIMIT, CUSTOM_LAYER_LABEL,
    esc, icon, $: MW.$, layerLaneVisible, render: (...a) => render(...a), getLanesEl: () => lanesEl,
  });
  const {
    expandedNodes, nodeExpanded, toggleExpand, scriptDisplayName, spriteLayerKey, bubbleLayerKey,
    buildHierarchy, lanes, registerLaneProvider, filterTokens, laneMatchesFilter, filterTreeNode,
    applyLayerModeNode, collectRows, buildGutterHTML,
  } = hierarchyCtrl;

  /** 一行剧本的短标签（时间轴片段上用） */
  function lineLabel(line, max = 18) {
    const p = MW.parseLine(MW.getLine(line));
    if (p.type === 'dialog') { const s = MW.plain(p.text || '') || '（空白台词）'; return s.length > max ? s.slice(0, max) + '…' : s; }
    if (p.type === 'place') return (p.what === 'background' ? '背景 · ' : '') + String(p.target || '').slice(0, max);
    if (p.cmd==='compose') { const c=MW.ShowSyntax?.composeInfo(MW.getLine(line)); return '模板 · '+(c?.name||''); }
    const raw = MW.CommandZh.show(MW.getLine(line).trim());
    if (p.cmd==='video') { const c=MW.S.tl.cues.find(c=>c.kind==='video' && c.line===line); if(c)return cueLabel(c); }
    const layerCue = (MW.S.tl?.cues || []).find((c) => c.line === line && (c.kind === 'image' || c.kind === 'audio' || c.kind === 'video'));
    if (layerCue && /^\s*<fx:layer\./i.test(MW.getLine(line))) return cueLabel(layerCue);
    return raw.length > max ? raw.slice(0, max) + '…' : raw || '空行';
  }

  const showSyntaxCtrl = MW.Features.Timeline.createShowSyntax({ frameToX: (...a) => frameToX(...a) });
  const {
    showAction, isVideoLine, showTokens, setShowTime, showTime,
    atTokens, atBefore, atTrack, atDuration, atTime, placeClip,
  } = showSyntaxCtrl;
  const clipReplaceCtrl = MW.Features.Timeline.createClipReplace({
    getSelectedClip: () => selectedClip, showAction, isVideoLine, showTokens,
  });
  const {
    replaceVideoInParam, replaceVideoSrc, rawMatchesPick, previousLineMatching,
    resolveLibraryTargetLine, canReplaceTimelineClip, replaceTimelineClipFromLibrary,
  } = clipReplaceCtrl;
  MW.canReplaceTimelineClip = canReplaceTimelineClip;
  MW.replaceTimelineClipFromLibrary = replaceTimelineClipFromLibrary;

  /** 演出事件的短标签：粒子 · rain_m / 镜头 · push / … */
  function cueLabel(c) {
    const P = c.params || {};
    if (c.id === 'line.fade') return '句子演出 · 立绘淡入';
    if(c.kind==='compose') return ['模板',P.name,MW.SceneEngine.describe(MW.getLine(c.line))].filter(Boolean).join(' · ');
    if(c.kind==='video') return (({insert:'画中画',bg:'背景',play:'整屏'})[P.mode]||'视频')+' · '+String(P.src||'').split(/[\\/]/).pop().replace(/-[a-f0-9]{16}(?=\.)/i,'');
    if(c.kind==='image') return '图片 · '+String(P.src||'').split(/[\\/]/).pop().replace(/-[a-f0-9]{16}(?=\.)/i,'');
    if(c.kind==='audio') return '声音 · '+String(P.src||'').split(/[\\/]/).pop().replace(/-[a-f0-9]{16}(?=\.)/i,'');
    const names = { particle: '粒子', camera: '镜头', act: '立绘', fx: '特效', curtain: '幕布', video: '视频', title: '文字' };
    const base = P.preset || P.mode || (c.kind === 'video' ? String(P.src || '').split(/[\\/]/).pop() : '') || String(c.id || '').split('.').pop();
    return (names[c.kind] || MW.CommandZh.tag(c.kind)) + ' · ' + MW.CommandZh.effect(c.kind,base,c.id);
  }

  function init() {
    const voiceBtn=MW.$('#tlVoiceStudio');
    if(voiceBtn)voiceBtn.onclick=()=>sections.openVoice(selectedClip?.line||MW.S.selection.line);
    rulerEl = MW.$('#tlRuler');
    lanesEl = MW.$('#tlLanes');
    gutterEl = MW.$('#tlGutter');
    contentEl = MW.$('#tlContent');
    playheadEl = MW.$('#playhead');
    scrollEl = MW.$('#tlScroll');
    if (contentEl && !dropHintEl) {
      dropHintEl = document.createElement('div');
      dropHintEl.className = 'tl-drop-line';
      dropHintEl.hidden = true;
      contentEl.appendChild(dropHintEl);
    }
    bind();
    review.init();reviewTools.bind();
    MW.on('compiled', onCompiled);
    MW.on('edit-source',()=>{previousHit=null;selectedClip=null;sequenceScope=null;clipClipboard=null;});
    let lastSelection=null;
    MW.on('project',()=>{previousHit=null;selectedClip=null;timelineActive=false;clipClipboard=null;lastSelection=null;manualPan=false;markListSig='';});
    MW.on('markers',()=>{if(MW.S.mode==='pro'){tlRenderRev++;render();}});
    MW.on('playing',()=>{manualPan=false;});
    // 播放时主动翻看别处，直到下次播放或明确定位才继续跟随。
    const hold=()=>{if(MW.S.playing)manualPan=true;};
    for(const el of [scrollEl,gutterEl])el.addEventListener('wheel',hold,{passive:true});
    scrollEl.addEventListener('pointerdown',hold);
    MW.on('selection', event => {
      if (MW.S.mode !== 'pro') return;
      if (selectedClip && Number(selectedClip.line) !== Number(MW.S.selection.line)) selectedClip = null;
      lastSelection=MW.S.selection.line;
      markSelected(); markCutSelection();
      if(event?.reveal&&!event.seek){manualPan=false;scrollToSelection();}
    });
    MW.on('tick', tick);
    MW.on('compiled', () => { tlRenderRev++; });
    MW.on('doc', change=>{
      tlRenderRev++;
      if (change?.mcp || change?.history) { selectedClip=null; clipEditorCtrl.close(); }
      if(!change?.willCompile)render();
    });
    MW.on('mode',()=>{
      if(MW.S.mode!=='pro'){ timelineActive=false; selectedClip=null; clipEditorCtrl.close(); return; }
      followOnOpen=lastSelection!==MW.S.selection.line;lastSelection=MW.S.selection.line;render({cached:true});
    });
    MW.on('command-language', () => { tlRenderRev++; render(); });
    MW.on('view', () => { tlRenderRev++; render(); });
    document.addEventListener('pointerdown', (e) => {
      timelineActive = !!e.target?.closest?.('#timelineWrap,#tlClipPop');
      if (selectedClip && e.target?.closest?.('#scriptList,#scriptEditor')) sections.clear();
    }, true);
    document.addEventListener('keydown', (e) => {
      if (MW.S.mode !== 'pro' || MW.Home?.active || MW.Composer?.active || e.defaultPrevented || e.isComposing || e.keyCode===229) return;
      const tag = (e.target && e.target.tagName || '').toLowerCase();
      if (['input', 'textarea', 'select'].includes(tag) || (e.target && e.target.isContentEditable)) return;
      if (e.target && e.target.closest && e.target.closest('#modalRoot.open,#cmdkRoot')) return;
      const mod = e.ctrlKey || e.metaKey, k = String(e.key).toLowerCase();
      if (document.querySelector('#modalRoot.open,#cmdkRoot .cmdk-panel,#ctxRoot .ctx-menu,#nativeDialogRoot .native-dialog,#mwRelink[open],[data-modal-overlay],dialog[open]')) return;
      if (document.querySelector('#tlClipPop:not([hidden])')) {
        if (k==='escape') { e.preventDefault();e.stopPropagation();clipEditorCtrl.close(); }
        return;
      }
      if (e.repeat && ((!mod && ['c','m'].includes(k)) || (mod && ['k','x','v'].includes(k)))) {
        e.preventDefault(); e.stopPropagation(); return;
      }
      if (!mod && !e.altKey && !e.shiftKey && k==='/') {
        e.preventDefault();e.stopPropagation();const jump=MW.$('#tlJump');jump.focus();jump.select();return;
      }
      if(multi.active&&['Escape','Delete','Backspace'].includes(e.key)){
        e.preventDefault();e.stopPropagation();if(!e.repeat){if(k==='escape')multi.reset();else multi.erase();}return;
      }
      if (!dragging && review.key(e)) return;
      // 打标：M 在播放头打标；Shift+M 下一处；Ctrl+Shift+M 上一处（循环）。
      if (mod && e.shiftKey && !e.altKey && k === 'm') { e.preventDefault(); e.stopPropagation(); jumpMarker(-1); return; }
      if (!mod && !e.altKey && e.shiftKey && k === 'm') { e.preventDefault(); e.stopPropagation(); jumpMarker(1); return; }
      if (!mod && !e.altKey && !e.shiftKey && k === 'm') { e.preventDefault(); e.stopPropagation(); addMarkerAt(MW.S.time); return; }
      // PR：Ctrl+K = 添加编辑点（切播放头所在片段；选中片段在播放头下则只切它）；Ctrl+Shift+K = 所有轨全切。
      if (mod && !e.altKey && k === 'k') {
        e.preventDefault(); e.stopPropagation(); addEditAtPlayhead(e.shiftKey); return;
      }
      // PR 工具快捷键：V 选择工具、C 切换剃刀裁切工具、Esc 退出剃刀模式。
      if (!mod && !e.altKey && !e.shiftKey && k === 'v') {
        e.preventDefault(); e.stopPropagation(); toolRailCtrl.setTool('select'); return;
      }
      if (!mod && !e.altKey && !e.shiftKey && k === 'c') {
        e.preventDefault(); e.stopPropagation();
        const next = toolRailCtrl.getTool() === 'razor' ? 'select' : 'razor';
        toolRailCtrl.setTool(next);
        MW.toast(next === 'razor' ? '剃刀工具已开启：点击片段即可在该位置裁切（V / Esc 返回选择）' : '已切换为选择工具', 'ok', 1500);
        return;
      }
      if (e.key === 'Escape' && toolRailCtrl.getTool() === 'razor') {
        e.preventDefault(); e.stopPropagation(); toolRailCtrl.setTool('select'); return;
      }
      // Alt+G 快速定位目标轨道（在 pro 模式下全局可用，不再劫持单键 G 网格开关）
      if (e.altKey && !mod && !e.shiftKey && k === 'g') {
        e.preventDefault(); e.stopPropagation(); openQuickJump(); return;
      }
      const inTimeline = timelineActive || (e.target && e.target.closest && e.target.closest('#timelineWrap'));
      if (!inTimeline) return;
      if (!mod && !e.altKey && e.key === 'Escape' && selectedClip) {
        e.preventDefault(); e.stopPropagation(); clipEditorCtrl.close(); sections.clear(); return;
      }
      if (!mod && !e.altKey && e.key === 'Enter' && selectedClip && !e.target.closest?.('button')) {
        e.preventDefault(); e.stopPropagation(); openClipEditor(selectedClip.line); return;
      }
      if (!mod && e.altKey && selectedClip && !sections.lineEdit(selectedClip) && ['ArrowLeft','ArrowRight'].includes(e.key)) {
        e.preventDefault(); e.stopPropagation();
        sections.offset(selectedClip, (e.key === 'ArrowLeft' ? -1 : 1) * (e.shiftKey ? 5 : 1)); return;
      }
      if (mod && !e.altKey && !e.shiftKey && k === 'c') {
        if (selectedClip) { e.preventDefault(); e.stopPropagation(); copySelectedClip(); }
        return;
      }
      if (mod && !e.altKey && !e.shiftKey && k === 'x') {
        if (selectedClip) { e.preventDefault(); e.stopPropagation(); if (copySelectedClip()) deleteSelectedClip(); }
        return;
      }
      if (mod && !e.altKey && !e.shiftKey && k === 'v') {
        if (clipClipboard) { e.preventDefault(); e.stopPropagation(); pasteTimelineClip(); }
        return;
      }
      if (!mod && !e.altKey && (e.key === 'Delete' || e.key === 'Backspace')) {
        // 空选区和长按的重复按键也要接住，不能冒泡给全局的剧本删行。
        e.preventDefault(); e.stopPropagation();
        if (selectedClip && !e.repeat) { clipEditorCtrl.close(); if(e.shiftKey)sections.ripple();else deleteSelectedClip(); }
        return;
      }
      if (!mod && !e.altKey && !e.shiftKey && k === 's') {
        e.preventDefault(); e.stopPropagation();
        const btn = MW.$('#snapBtn'); if (btn) btn.click();
        return;
      }
      if (!mod && !e.altKey && !e.shiftKey && (e.key === '+' || e.key === '=')) {
        e.preventDefault(); e.stopPropagation(); setZoom(zoom * 1.25); return;
      }
      if (!mod && !e.altKey && !e.shiftKey && e.key === '-') {
        e.preventDefault(); e.stopPropagation(); setZoom(zoom / 1.25); return;
      }
      if (!mod && !e.altKey && !e.shiftKey && e.key === '\\') {
        e.preventDefault(); e.stopPropagation(); fit(); return;
      }
    }, true);
    MW.$('#tlSection').onclick = () => { if (selectedClip) openClipEditor(selectedClip.line); };
    const qjBtn = MW.$('#tlQuickJumpBtn');
    if (qjBtn) qjBtn.onclick = () => openQuickJump();
    toolRailCtrl.init();
    render();
  }

  /* ---------------- 全片导航条（已抽离至 features/timeline/timeline-map.js） ---------------- */
  const timelineMapCtrl = MW.Features.Timeline.createTimelineMap({
    $: MW.$, clamp, fmtTime, totalFrames: (...a) => totalFrames(...a), frameToX: (...a) => frameToX(...a), locate: (...a) => locate(...a), fit, setZoom,
    getZoom: () => zoom, getScrollEl: () => scrollEl, refreshTicks: () => refreshTicks?.(),
    jumpToMarker, updateMarkerSelect: (...a) => updateMarkerSelect(...a),
  });
  const { showViewport, updateMap, bindMap, markTimeline } = timelineMapCtrl;

  /* ---------------- 片段模板生成（已抽离至 features/timeline/clip-render.js） ---------------- */
  const clipRenderCtrl = MW.Features.Timeline.createClipRender({
    getZoom: () => zoom, frameToX: (...a) => frameToX(...a), esc, fmtTime, inWindow: (...a) => inWindow(...a), lineLabel, cueLabel, previousLineMatching,
    replayLabel, soundInfo, soundSeconds, soundLength, TrackState, spriteLayerKey, bubbleLayerKey,
  });
  const { trimHandleHTML, layerContent, renderLane, isAdjustEmpty } = clipRenderCtrl;


  /* ---------------- 选中片段定位/高亮（已抽离至 features/timeline/selection.js） ---------------- */
  const selectionCtrl = MW.Features.Timeline.createSelection({
    isWhole: s => sections.whole(s), label: s => sections.label(s),
    getSelectedClip: () => selectedClip, getLanesEl: () => lanesEl, getGutterEl: () => gutterEl,
    getScrollEl: () => scrollEl, contentWidth: (...a) => contentWidth(...a), xToFrame: (...a) => xToFrame(...a), clamp, isVideoLine, scrollToTime: (...a) => scrollToTime(...a),
  });
  const { findSelectedClipEl, markSelected, markCutSelection, scrollToSelection, selectedTimeSpan } = selectionCtrl;

  /* ---------------- 任务 4：下方轨道提示 / 快速定位 / 片段快捷编辑（已抽离至 features/timeline/） ---------------- */
  /* ---------------- 片段写回（已抽离至 features/timeline/clip-writeback.js） ---------------- */
  const clipWritebackCtrl = MW.Features.Timeline.createClipWriteback({
    xToFrame: (...a) => xToFrame(...a),
    TrackState, TRACK_LIMIT, clamp, showAction, showTime, setShowTime,
    atBefore, atTokens, atTrack, atDuration, atTime,
    getSelectedClip: () => selectedClip, setSelectedClip: (v) => { selectedClip = v; }, render: (...a) => render(...a),
  });
  const { timing, setLineTrack, trimLine, trimClipLeft, moveLineStart, flowMoveLineStart, beginFlowSession, endFlowSession, computeFlowTargets, independentClip, editIndependent } = clipWritebackCtrl;

  const sections = MW.Features.Timeline.createClipSections({
    TrackState, atBefore, changeSoundBox, soundBoxes, removeSoundBox, appendSoundBox, updateSoundBoxDelay, cleanSoundName,
    dialogSegmentAtFrame, independentClip, editIndependent, findSelectedClipEl, render: (...a) => render(...a), clamp, xToFrame: (...a) => xToFrame(...a),
    getSelectedClip: () => selectedClip, setSelectedClip: s => { selectedClip = s; },
    armTimeline: () => { timelineActive = true; }, setClipboard: data => { clipClipboard = data; }, mark: () => { markSelected(); markCutSelection(); },
  });
  const audioTools=MW.Features.Timeline.soundTools({sections,lanes:()=>lanesEl,showTip,frameToX: (...a) => frameToX(...a),xToFrame: (...a) => xToFrame(...a),render: (...a) => render(...a),locate: (...a) => locate(...a),TrackState,changeSoundBox,
    showAction,showTokens,showTime,setShowTime,atBefore,atTokens,atDuration,replaceVideoInParam,replaceVideoSrc,resolveLibraryTargetLine,choose:(...args)=>MW.Features.Timeline.choose(...args)});
  const multi=MW.Features.Timeline.selectionSet({sections,TrackState,independentClip,independentSpan:clipWritebackCtrl.independentSpan,atBefore,
    filtered:()=>!!MW.$('#tlReview')?.classList.contains('tl-only-missing')||MW.S.tl.sequences?.some(s=>s.id===sequenceScope),
    offscreen:(lane,collect)=>{if(clipWindow)renderLane(lane,MW.S.tl.segments,collect);},atTokens,atDuration,render: (...a) => render(...a),xToFrame: (...a) => xToFrame(...a),frameToX: (...a) => frameToX(...a),
    soundBoxes,removeSoundBox,appendSoundBox,dialogSegmentAtFrame,lanes:()=>lanesEl,selectedEl:findSelectedClipEl,
    enabled:()=>MW.S.mode==='pro'&&toolRailCtrl.getTool()!=='razor'&&!dragging&&!scrollEl.classList.contains('is-panning')});
  // 同一时刻重叠的声音可能互相挡住。从同句大节或声音右键可精确改选，不动播放头。
  function soundChoices(s, anchor) {
    const area = sections.sound(s) ? '' : `[data-line="${Number(s.line)}"]`;
    const candidates = lanesEl.querySelectorAll(`[data-lane="sfx"] .clip${area},[data-lane="voice"] .clip${area}`);
    const items = [];
    for (const el of candidates) {
      if (el.hidden) continue;
      const other = +el.dataset.line !== s.line;
      if (other && (!sections.sound(s) || el.parentElement !== anchor.parentElement ||
        +el.dataset.start >= s.start+s.frames || +el.dataset.start + +el.dataset.frames <= s.start)) continue;
      const sound = sections.identify(el), text = el.querySelector('.cl-label')?.textContent || '声音';
      items.push({ label:`${items.length+1}. 第 ${sound.line} 行 · ${text.slice(0,18)} · ${sound.start} 帧`, checked:el === anchor,
        action:()=>{
          if (!el.isConnected || sound.raw !== MW.getLine(sound.line)) return MW.toast('片段已变化，请重新选择','warn');
          if (el.closest('[data-lane][hidden]')) {
            expandedNodes.set('root',true); expandedNodes.set('sfx',true); tlRenderRev++; render();
          }
          selectedClip=sound; timelineActive=true;
          MW.selectLine(sound.line,{seek:false});
          findSelectedClipEl()?.scrollIntoView({block:'nearest',inline:'nearest'});
        }});
    }
    return items.length > (sections.sound(s) ? 1 : 0) ? { label:'选择声音小节', icon:'music', children:items } : null;
  }
  function duplicateSelection() {
    if (selectedClip && !sections.lineEdit(selectedClip)) return sections.copy(selectedClip);
    const line = Number(selectedClip?.line || MW.S.selection?.line || 0);
    if (line > 0) MW.duplicateLine(line);
    else MW.toast('请先选中一个片段', 'warn');
  }

  function countItemsForLane(laneId) {
    const tl = MW.S.tl;
    if (!tl) return 0;
    if (laneId === 'main') return (tl.stmts || []).filter((s) => s.track === 0 && s.frames > 0).length;
    if (laneId.startsWith('trk:')) {
      const t = Number(laneId.slice(4));
      const st = TrackState.get(t);
      if (st.custom) return (tl.cues || []).filter((c) => (c.track || 0) === t && ['image', 'audio', 'video'].includes(c.kind)).length;
      return (tl.stmts || []).filter((s) => s.track === t && s.frames > 0).length;
    }
    if (laneId === 'event') return (tl.cues || []).filter((c) => c.kind !== 'video' && !c.id.startsWith('global.')).length;
    if (laneId === 'video') return (tl.cues || []).filter((c) => c.kind === 'video' && !c.id.startsWith('global.')).length;
    if (laneId === 'music') return (tl.segments || []).filter((s) => s.scene?.music).length;
    if (laneId === 'sfx') return (tl.segments || []).filter((s) => (s.audio || []).length > 0).length;
    if (laneId === 'bg') return (tl.segments || []).filter((s) => s.scene?.background).length;
    if (laneId === 'voice') return (tl.segments || []).filter((s) => { const si = soundInfo(s); return si.recorded || si.pending; }).length;
    if (laneId === 'cast') return (tl.segments || []).filter((s) => (s.scene?.sprites || []).some((sp) => (sp.alpha ?? 100) > 0)).length;
    if (laneId.startsWith('layer:')) {
      const key = laneId.slice(6);
      let n = 0;
      for (const seg of tl.segments || []) if (seg.frames && layerContent(seg.scene, key)) n++;
      return n;
    }
    return 0;
  }

  const quickJumpCtrl = MW.Features?.Timeline?.createQuickJump
    ? MW.Features.Timeline.createQuickJump({
        $: MW.$, esc, clamp,
        getScrollEl: () => scrollEl,
        getLanesEl: () => lanesEl,
        getGutterEl: () => gutterEl,
        buildHierarchy, nodeExpanded, expandedNodes,
        readLayerMode, writeLayerMode, isAuxLayerKey,
        TrackState, countItemsForLane, render: (...a) => render(...a),
        onAddCustomTrack: () => MW.Timeline.addCustomTrack?.(),
      })
    : { updateFoldHint() {}, open() { return false; }, close() {}, jumpToLane() { return false; }, flashLane() {}, dispose() {} };

  const clipEditorCtrl = MW.Features?.Timeline?.createClipEditor
    ? MW.Features.Timeline.createClipEditor({
        $: MW.$, esc, clamp, fmtTime, lineLabel,
        TRACK_LIMIT, TrackState,
        findSelectedClipEl, trimLine, moveLineStart, setLineTrack, independentClip, editIndependent,
        sections, getSelectedClip: () => selectedClip,
        onDeleteClip: s => sections.remove(s),
      })
    : { open() { return false; }, close() {}, dispose() {} };

  const updateFoldHint = () => quickJumpCtrl.updateFoldHint();
  const openQuickJump = (query = '') => quickJumpCtrl.open(query);
  const quickJump = (target) => (typeof target === 'string' && target.trim() ? quickJumpCtrl.jumpToLane(target) : quickJumpCtrl.open(''));
  const openClipEditor = (lineNo, anchorEl = null) => clipEditorCtrl.open(lineNo, anchorEl);
  const toolRailCtrl = MW.Features?.Timeline?.createToolRail
    ? MW.Features.Timeline.createToolRail({
        $: MW.$, esc, icon,
        onSplitPlayhead: () => addEditAtPlayhead(false),
        onSplitAll: () => addEditAtPlayhead(true),
        onToggleSnap: () => { const btn = MW.$('#snapBtn'); if (btn) btn.click(); toolRailCtrl.sync(); },
        isSnapOn: () => !!MW.S.ui?.snap,
        onAddMarker: () => addMarkerAt(MW.S.time),
        onQuickJump: () => openQuickJump(),
        onFit: () => fit(),
        onFocusSeg: () => MW.$('#tlFocus')?.click(),
        onAddVideo: () => openAddVideo(),
        onAddTrack: () => MW.Timeline.addCustomTrack?.(),
        onOpenSequence: () => MW.$('#tlSequence')?.click(),
        onDuplicate: duplicateSelection,
        onDelete: () => deleteSelectedClip(),
        onPerfEdit: () => {
          const ln = Number(selectedClip?.line || MW.S.selection?.line || 0);
          if (ln > 0 && MW.Perf?.editLine) MW.Perf.editLine(ln);
          else MW.toast?.('请先选中一个片段', 'warn');
        },
        onUndo: () => MW.undo?.(),
        onRedo: () => MW.redo?.(),
        onTogglePlay: () => (MW.S.playing ? MW.pause?.() : MW.play?.()),
        isPlaying: () => !!MW.S.playing,
        onExport: () => MW.Dialogs?.openExport?.('video'),
      })
    : { init() {}, sync() {}, getTool: () => 'select', setTool() {}, openCustomizeMenu() {}, tools: () => [], dispose() {} };
  /* ---------------- 片段裁切/删除（已抽离至 features/timeline/clip-split.js） ---------------- */
  const clipSplitCtrl = MW.Features.Timeline.createClipSplit({
    TrackState, isVideoLine, replaceVideoInParam, selectedTimeSpan, clamp,
    lineEdit: sections.lineEdit, remove: sections.remove,
    getSelectedClip: () => selectedClip, setSelectedClip: (v) => { selectedClip = v; },
    setTimelineActive: (v) => { timelineActive = v; },
  });
  const { lineTimeSpan, splittableLinesAt, splitSpecForLine, applySplitSpecs, splitSelectedClip, deleteSelectedClip } = clipSplitCtrl;

  /** PR 的「添加编辑点」：选中片段在播放头下就切它，否则切播放头穿过的所有片段；forceAll 强制多轨全切。 */
  /* ---------------- 素材箱拖入（落点/插入点/行生成已抽离至 features/timeline/timeline-drop.js） ---------------- */
  const timelineDropCtrl = MW.Features.Timeline.createTimelineDrop({
    getDropHintEl: () => dropHintEl, getContentEl: () => contentEl, getLanesEl: () => lanesEl,
    frameToX: (...a) => frameToX(...a), clamp, fmtTime, expandedNodes, render: (...a) => render(...a), TrackState,
    dropOnCustomTrack: (...a) => dropOnCustomTrack(...a), dialogSegmentAtFrame, videoAssetPrefs: (...a) => videoAssetPrefs(...a),
  });
  const { clearDropHint, showDropHint, inferDropGroup, insertionPoint, startOffsetAt, insertDroppedScript, dropLibraryAsset } = timelineDropCtrl;

  /** 视频素材保存的超级键参数 → 剧本视频行参数（含边缘收缩/羽化）；未启用返回空对象。 */

  let previousHit=null, refreshTicks=null, followOnOpen=false, clipWindow=null, manualPan=false;
  const tlState = {
    get contentEl() { return contentEl; }, set contentEl(v) { contentEl = v; },
    get dragging() { return dragging; }, set dragging(v) { dragging = v; },
    get gutterEl() { return gutterEl; }, set gutterEl(v) { gutterEl = v; },
    get lanesEl() { return lanesEl; }, set lanesEl(v) { lanesEl = v; },
    get markListSig() { return markListSig; }, set markListSig(v) { markListSig = v; },
    get playheadEl() { return playheadEl; }, set playheadEl(v) { playheadEl = v; },
    get previousHit() { return previousHit; }, set previousHit(v) { previousHit = v; },
    get refreshTicks() { return refreshTicks; }, set refreshTicks(v) { refreshTicks = v; },
    get followOnOpen() { return followOnOpen; }, set followOnOpen(v) { followOnOpen = v; },
    get clipWindow() { return clipWindow; }, set clipWindow(v) { clipWindow = v; },
    get manualPan() { return manualPan; }, set manualPan(v) { manualPan = v; },
    get rulerEl() { return rulerEl; }, set rulerEl(v) { rulerEl = v; },
    get scrollEl() { return scrollEl; }, set scrollEl(v) { scrollEl = v; },
    get selectedClip() { return selectedClip; }, set selectedClip(v) { selectedClip = v; },
    get sequenceScope() { return sequenceScope; }, set sequenceScope(v) { sequenceScope = v; },
    get suppressClipClick() { return suppressClipClick; }, set suppressClipClick(v) { suppressClipClick = v; },
    get timelineActive() { return timelineActive; }, set timelineActive(v) { timelineActive = v; },
    get tlLastObj() { return tlLastObj; }, set tlLastObj(v) { tlLastObj = v; },
    get tlLastSig() { return tlLastSig; }, set tlLastSig(v) { tlLastSig = v; },
    get tlRenderRev() { return tlRenderRev; }, set tlRenderRev(v) { tlRenderRev = v; },
    get zoom() { return zoom; }, set zoom(v) { zoom = v; },
  };
  const { totalFrames, pxPerFrame, frameToX, xToFrame, contentWidth, snapFrames, showSnapLine, hideSnapLine, chooseStep, rulerWindow, inWindow, refreshWindow, updateMarkerSelect, layoutChanged, refreshRuler, refreshTiming, refreshLane, refreshLook, onCompiled, render, fmtTick, clipsFor } = MW.Features.Timeline.createTimelineRender({
    MW,
    getReview: () => review,
    getReviewTools: () => reviewTools,
    st: tlState,
    LAYER_FOCUS_KEY,
    LAYER_MODE_KEY,
    TrackState,
    audioTools,
    clamp,
    cleanSoundName,
    esc,
    fmtTime,
    isAdjustEmpty,
    isVoiceSound,
    markCutSelection,
    markSelected,
    markTimeline,
    renderLane,
    scrollToSelection,
    showViewport,
    soundLength,
    trimHandleHTML,
    updateFoldHint,
    updateMap,
    lineLabel: (...a) => lineLabel(...a),
    markerFlagHTML: (...a) => markerFlagHTML(...a),
    markersOf: (...a) => markersOf(...a),
    soundBoxes: (...a) => soundBoxes(...a),
    soundInfo: (...a) => soundInfo(...a),
    soundSeconds: (...a) => soundSeconds(...a),
    tick: (...a) => tick(...a),
    applyLayerModeNode: (...a) => applyLayerModeNode(...a),
    buildGutterHTML: (...a) => buildGutterHTML(...a),
    buildHierarchy: (...a) => buildHierarchy(...a),
    collectRows: (...a) => collectRows(...a),
    filterTokens: (...a) => filterTokens(...a),
    filterTreeNode: (...a) => filterTreeNode(...a),
    laneMatchesFilter: (...a) => laneMatchesFilter(...a),
    layerLaneVisible: (...a) => layerLaneVisible(...a),
    previousLineMatching: (...a) => previousLineMatching(...a),
    readLayerMode: (...a) => readLayerMode(...a),
    spriteLayerKey: (...a) => spriteLayerKey(...a),
    syncLayerModeControl: (...a) => syncLayerModeControl(...a),
  });
  const { addEditAtPlayhead, tick, scrollToTime, locate, jump, videoKeyScriptParams, videoAssetPrefs, videoAssetPrefsAsync, dropOnCustomTrack, reviewTools, review } = MW.Features.Timeline.createTimelineHelpers({
    MW,
    st: tlState,
    applySplitSpecs,
    audioTools,
    clamp,
    fmtTime,
    frameToX,
    insertDroppedScript,
    insertionPoint,
    render,
    sections,
    selectedTimeSpan,
    splitSpecForLine,
    splittableLinesAt,
    startOffsetAt,
    lineLabel: (...a) => lineLabel(...a),
    markersOf: (...a) => markersOf(...a),
    maxMarkerFrame: (...a) => maxMarkerFrame(...a),
    refreshWindow: (...a) => refreshWindow(...a),
    replayLabel: (...a) => replayLabel(...a),
    soundBoxes: (...a) => soundBoxes(...a),
    soundInfo: (...a) => soundInfo(...a),
    totalFrames: (...a) => totalFrames(...a),
    expandedNodes,
  });
  const { bind } = MW.Features.Timeline.createTimelineBind({
    MW,
    getReviewTools: () => reviewTools,
    st: tlState,
    CUSTOM_LAYERS,
    TRACK_LIMIT,
    TrackState,
    applySplitSpecs,
    atBefore,
    audioTools,
    beginFlowSession,
    bindMap,
    clamp,
    clearDropHint,
    computeFlowTargets,
    dropLibraryAsset,
    editIndependent,
    endFlowSession,
    flowMoveLineStart,
    fmtTime,
    frameToX,
    icon,
    independentClip,
    inferDropGroup,
    moveLineStart,
    multi,
    openClipEditor,
    render,
    sections,
    selectedTimeSpan,
    setLineTrack,
    showDropHint,
    showTip,
    splitSelectedClip,
    splitSpecForLine,
    toolRailCtrl,
    trimClipLeft,
    trimLine,
    xToFrame: (...a) => xToFrame(...a),
    addMarkerAt: (...a) => addMarkerAt(...a),
    appendSoundBox: (...a) => appendSoundBox(...a),
    dialogSegmentAtFrame: (...a) => dialogSegmentAtFrame(...a),
    duplicateClipLineAt: (...a) => duplicateClipLineAt(...a),
    editMarker: (...a) => editMarker(...a),
    enterSequence: (...a) => enterSequence(...a),
    fit: (...a) => fit(...a),
    fmtDurationFrames: (...a) => fmtDurationFrames(...a),
    hideSnapLine: (...a) => hideSnapLine(...a),
    hideTip: (...a) => hideTip(...a),
    jump: (...a) => jump(...a),
    jumpToMarker: (...a) => jumpToMarker(...a),
    layoutChanged: (...a) => layoutChanged(...a),
    markerById: (...a) => markerById(...a),
    maxMarkerFrame: (...a) => maxMarkerFrame(...a),
    pxPerFrame: (...a) => pxPerFrame(...a),
    removeMarker: (...a) => removeMarker(...a),
    removeSoundBox: (...a) => removeSoundBox(...a),
    scrollToTime: (...a) => scrollToTime(...a),
    setZoom: (...a) => setZoom(...a),
    sliderToZoom: (...a) => sliderToZoom(...a),
    snapFrames: (...a) => snapFrames(...a),
    soundBoxes: (...a) => soundBoxes(...a),
    soundChoices: (...a) => soundChoices(...a),
    soundSeconds: (...a) => soundSeconds(...a),
    totalFrames: (...a) => totalFrames(...a),
    updateSoundBoxDelay: (...a) => updateSoundBoxDelay(...a),
    updateZoomLabel: (...a) => updateZoomLabel(...a),
    zoomToSlider: (...a) => zoomToSlider(...a),
    expandedNodes,
    lanes,
    isVideoLine: (...a) => isVideoLine(...a),
    replaceTimelineClipFromLibrary: (...a) => replaceTimelineClipFromLibrary(...a),
    toggleExpand: (...a) => toggleExpand(...a),
    toggleLayerFocus: (...a) => toggleLayerFocus(...a),
    writeLayerMode: (...a) => writeLayerMode(...a),
  });
  const { openAddVideo } = MW.Features.Timeline.createTimelineVideoDialog({
    MW,
    clamp,
    esc,
    insertionPoint,
    videoAssetPrefsAsync: (...a) => videoAssetPrefsAsync(...a),
    videoKeyScriptParams: (...a) => videoKeyScriptParams(...a),
  });
  function showTip(el, text) {
    hideTip();
    const t = document.createElement('div');
    t.className = 'tl-tip'; t.textContent = text;
    if (text && (text.includes('只挪本句') || text.includes('自由'))) t.classList.add('tl-mode-free');
    else if (text && (text.includes('顺延') || text.includes('后句'))) t.classList.add('tl-mode-flow');
    document.body.appendChild(t);
    const r = el.getBoundingClientRect();
    const tw = t.offsetWidth || 120, th = t.offsetHeight || 22;
    const left = clamp(r.left, 8, Math.max(8, window.innerWidth - tw - 8));
    const top = r.top > th + 10 ? r.top - th - 4 : clamp(r.bottom + 4, 8, Math.max(8, window.innerHeight - th - 8));
    t.style.left = left + 'px';
    t.style.top = top + 'px';
    window.__tlTip = t;
  }
  function hideTip() {
    if (window.__tlTip) { window.__tlTip.remove(); window.__tlTip = null; }
    // 拖拽中 showTip 会先调 hideTip，这时不能把吸附线一起收掉
    if (!dragging) hideSnapLine();
  }
  function fmtDurationFrames(f) { return (f / (MW.S.tl ? MW.S.tl.fps : 30)).toFixed(2) + 's / ' + Math.round(f) + 'f'; }
  function updateZoomLabel(){
    const el=MW.$('#tlZoomVal');
    el.textContent=zoom<.1?zoom.toFixed(3):zoom<1?zoom.toFixed(2):zoom<10?zoom.toFixed(1):String(Math.round(zoom));
    el.title=`每秒 ${el.textContent} 像素`;
  }
  const ZOOM_MIN = 0.001, ZOOM_MAX = 220, ZOOM_STEPS = 1000;
  function zoomToSlider(z) {
    const v = clamp(Number(z) || 1, ZOOM_MIN, ZOOM_MAX);
    return Math.round(clamp(Math.log(v / ZOOM_MIN) / Math.log(ZOOM_MAX / ZOOM_MIN), 0, 1) * ZOOM_STEPS);
  }
  function sliderToZoom(pos) {
    return ZOOM_MIN * Math.pow(ZOOM_MAX / ZOOM_MIN, clamp(Number(pos) || 0, 0, ZOOM_STEPS) / ZOOM_STEPS);
  }
  function setZoom(z,anchor) {
    const frame=anchor==null?null:(scrollEl.scrollLeft+anchor)/pxPerFrame();
    zoom = clamp(Number(z) || 1, ZOOM_MIN, ZOOM_MAX);
    localStorage.setItem('mw.tlZoom', zoom);
    MW.$('#tlZoom').value = String(zoomToSlider(zoom));
    updateZoomLabel();
    render();
    if(frame==null)scrollToTime(true);else scrollEl.scrollLeft=frameToX(frame)-anchor;refreshTicks?.();showViewport();refreshWindow();
  }
  function fit() {
    if (!scrollEl || !MW.S.tl || !MW.S.tl.totalFrames) return;
    const sec = MW.S.tl.totalFrames / MW.S.tl.fps;
    setZoom(Math.max(1,scrollEl.clientWidth - 90) / Math.max(1, sec));scrollEl.scrollLeft=0;showViewport();
  }

  /* ---------------- 片段复制/粘贴/Alt 拖拽复制（已抽离至 features/timeline/clip-clipboard.js） ---------------- */
  const clipClipboardCtrl = MW.Features.Timeline.createClipClipboard({
    TrackState, showAction, showTime, setShowTime, atBefore, atTokens, atTime,
    lineTimeSpan, selectedTimeSpan,
    getSelectedClip: () => selectedClip, setSelectedClip: (v) => { selectedClip = v; },
    setTimelineActive: (v) => { timelineActive = v; },
    getClipboard: () => clipClipboard, setClipboard: (v) => { clipClipboard = v; },
    render,
  });
  function duplicateClipLineAt(line, opts = {}) { return clipClipboardCtrl.duplicateClipLineAt(line, opts); }
  function copySelectedClip() {
    if (!sections.lineEdit(selectedClip)) return sections.copy(selectedClip);
    const before = clipClipboard;
    clipClipboardCtrl.copySelectedClip();
    return before !== clipClipboard;
  }
  async function pasteTimelineClip() { return clipClipboard?.media ? sections.paste(clipClipboard) : clipClipboardCtrl.pasteTimelineClip(); }

  /* ---------------- 加视频 ---------------- */

  MW.Timeline = {
    init, render, tick, setZoom, fit, enterSequence, layoutChanged, rulerWindow, openAddVideo, trimLine, moveLineStart, flowMoveLineStart, setLineTrack,
    TrackState,
    splitSelectedClip, deleteSelectedClip, addEditAtPlayhead, duplicateSelection,
    finishReview: review.finish,prReport:reviewTools.prReport,
    rippleDelete: () => sections.ripple(),
    resetSection: () => sections.reset(),
    selectedSection(line) { return MW.S.mode === 'pro' && selectedClip?.line === line ? sections.label(selectedClip) : ''; },
    ownsDelete: () => MW.S.mode === 'pro' && (timelineActive || !!selectedClip),
    markers: markersOf, addMarkerAt, jumpToMarker, jumpMarker, editMarker, updateMarker, removeMarker,
    quickJump, openClipEditor, registerLaneProvider,
    toolRail: toolRailCtrl,
    review, reviewTools,
    getDragging: () => dragging,
    manualPanActive: () => manualPan,
    clearManualPan: () => { manualPan = false; scrollToTime(false); },
    invalidateLanes: () => { if (lanesEl) lanesEl._content = null; },
    get zoom() { return zoom; },
  };
})();
