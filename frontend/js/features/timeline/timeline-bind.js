/* Layer: feature (timeline)
 * Responsibility: Timeline DOM event binding (`bind`): ruler scrub, clip click/trim/drag/alt-copy, track reorder, zoom slider, and wheel pan/zoom.
 * Depends on: injected ctx from timeline.js controller.
 * Exposes: MW.Features.Timeline.createTimelineBind(ctx) -> { bind }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Timeline = MW.Features.Timeline || {};

  function createTimelineBind(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, getReviewTools, CUSTOM_LAYERS, TRACK_LIMIT, TrackState, applySplitSpecs, atBefore, audioTools, beginFlowSession,
      bindMap, clamp, clearDropHint, computeFlowTargets, dropLibraryAsset, editIndependent, endFlowSession, flowMoveLineStart,
      fmtTime, frameToX, icon, independentClip, inferDropGroup, moveLineStart, multi, openClipEditor,
      render, sections, selectedTimeSpan, setLineTrack, showDropHint, showTip, splitSelectedClip, splitSpecForLine,
      toolRailCtrl, trimClipLeft, trimLine, xToFrame, addMarkerAt, appendSoundBox, dialogSegmentAtFrame, duplicateClipLineAt,
      editMarker, enterSequence, fit, fmtDurationFrames, hideSnapLine, hideTip, jump, jumpToMarker,
      layoutChanged, markerById, maxMarkerFrame, pxPerFrame, removeMarker, removeSoundBox, scrollToTime, setZoom,
      sliderToZoom, snapFrames, soundBoxes, soundChoices, soundSeconds, totalFrames, updateSoundBoxDelay, updateZoomLabel,
      zoomToSlider,
      expandedNodes, lanes, isVideoLine, replaceTimelineClipFromLibrary, toggleExpand, toggleLayerFocus, writeLayerMode,
    } = ctx;

    function bind() {
      audioTools.bind();multi.bind();
      st.lanesEl.addEventListener('click',e=>{const b=e.target.closest('[data-global-line]');if(!b)return;if(st.suppressClipClick){st.suppressClipClick=false;return;}MW.Sequences.globalEditor(+b.dataset.globalLine);});
      MW.$('#tlFilter').onchange=render;
      const layerModeSel=MW.$('#tlLayerMode');
      if(layerModeSel)layerModeSel.onchange=()=>{
        const v=layerModeSel.value||'all';
        if(v.startsWith('focus:'))writeLayerMode('focus',v.slice(6));
        else if(v==='hide')writeLayerMode('hide','');
        else writeLayerMode('all','');
        render();
      };
      MW.$('#tlSequence').onclick=()=>MW.Sequences.open();
      MW.$('#tlSequenceScope').onclick=()=>{if(st.sequenceScope==='all'){st.sequenceScope=null;render();}else enterSequence(0);};
      st.lanesEl.addEventListener('click',e=>{const b=e.target.closest('[data-sequence]');if(!b)return;if(st.suppressClipClick){st.suppressClipClick=false;return;}enterSequence(+b.dataset.sequence);});
      // 层级父行：点击右侧分组行/根行空白处展开或收起（片段本身不触发）
      st.lanesEl.addEventListener('click',(e)=>{
        const g=e.target.closest('[data-group-toggle]');
        if(!g||e.target.closest('.clip,.tl-gap')||e.target.closest('[data-global-line]')||e.target.closest('[data-sequence]'))return;
        toggleExpand(g.dataset.groupToggle);
      });
      st.lanesEl.addEventListener('keydown',(e)=>{
        if(e.key!=='Enter'&&e.key!==' ')return;
        const g=e.target.closest('.lane-group[data-group-toggle]');
        if(!g||e.target.closest('.tl-gap'))return;
        e.preventDefault();e.stopPropagation();
        toggleExpand(g.dataset.groupToggle);
      });
      // 素材箱 → 时间轴拖入
      // 提示和松手共用同一落点。遮罩、片段子元素和折叠分组都不能把自定义轨道误判成主轨。
      MW.Features.Timeline.dropGuide({scroll:st.scrollEl,content:st.contentEl,lanes:st.lanesEl,frameToX,xToFrame,expandedNodes,TrackState,render,clearDropHint,
        showDropHint,dropLibraryAsset,laneItems:multi.laneItems,filtered:multi.filtered,inferDropGroup,soundSeconds,dialogSegmentAtFrame,removeSoundBox,appendSoundBox,atBefore});
      const jumpBox=MW.$('#tlJump');
      jumpBox.oninput=()=>{st.previousHit=null;};
      jumpBox.onkeydown=e=>{
        e.stopPropagation();if(e.isComposing||e.keyCode===229)return;
        if(e.key==='Escape'){
          e.preventDefault();st.previousHit=null;
          if(jumpBox.value)jumpBox.value='';else jumpBox.blur();
        }else if(e.key==='Enter'){e.preventDefault();jump(jumpBox.value.trim(),e.shiftKey);}
      };
      MW.$('#tlMarkBtn').onclick=()=>addMarkerAt(MW.S.time);
      MW.$('#tlFocus').onclick=()=>{
        const span=selectedTimeSpan(), stmt=MW.stmtOfLine(MW.S.selection.line);
        const frames=span ? span.end-span.start : stmt?.frames;
        if(!frames)return MW.toast('请先选一段有时长的内容','warn');
        setZoom(st.scrollEl.clientWidth*.76*MW.S.tl.fps/frames);
        st.scrollEl.scrollLeft=Math.max(0,frameToX(span?.start ?? stmt.start)-st.scrollEl.clientWidth*.1);
      };
      bindMap();
      let pan=null;
      st.scrollEl.addEventListener('pointerdown',e=>{
        if(e.button!==1)return;
        e.preventDefault();e.stopPropagation();
        try{st.scrollEl.setPointerCapture(e.pointerId);}catch(err){}
        pan={x:e.clientX,y:e.clientY,l:st.scrollEl.scrollLeft,t:st.scrollEl.scrollTop};
        st.scrollEl.classList.add('is-panning');
      },true);
      st.scrollEl.addEventListener('pointermove',e=>{
        if(!pan)return;
        e.preventDefault();
        st.scrollEl.scrollLeft=pan.l+pan.x-e.clientX;
        st.scrollEl.scrollTop=pan.t+pan.y-e.clientY;
      });
      const endPan=()=>{if(!pan)return;pan=null;st.scrollEl.classList.remove('is-panning');};
      st.scrollEl.addEventListener('pointerup',endPan);
      st.scrollEl.addEventListener('pointercancel',endPan);
      st.scrollEl.addEventListener('lostpointercapture',endPan);
      st.rulerEl.addEventListener('pointercancel',()=>{st.dragging=null;});
      st.rulerEl.addEventListener('lostpointercapture',()=>{if(st.dragging?.kind==='seek')st.dragging=null;});
      st.gutterEl.addEventListener('wheel',e=>{if(st.scrollEl.scrollHeight>st.scrollEl.clientHeight){e.preventDefault();st.scrollEl.scrollTop+=e.deltaY}},{passive:false});
      // 标尺：点击/拖动定位
      st.rulerEl.addEventListener('pointerdown', (e) => {
        if (e.button!==0) return;
        if (e.target.closest('.tl-mark')) return; // 标记单独处理单击/双击/右键，不拖动播放头
        // ruler 是 sticky，left 已在 content 内；改用 content 坐标
        const cx = e.clientX - st.contentEl.getBoundingClientRect().left;
        const frame = clamp(xToFrame(cx), 0, Math.max(0, totalFrames() - 1));
        MW.pause();
        MW.seekFrame(frame);
        st.dragging = { kind: 'seek' };
        st.rulerEl.setPointerCapture(e.pointerId);
      });
      st.rulerEl.addEventListener('click', (e) => {
        const mark = e.target.closest('.tl-mark');
        if (!mark) return;
        e.preventDefault(); e.stopPropagation();
        jumpToMarker(mark.dataset.markerId);
      });
      st.rulerEl.addEventListener('dblclick', (e) => {
        const mark = e.target.closest('.tl-mark');
        if (mark) {
          e.preventDefault(); e.stopPropagation();
          editMarker(mark.dataset.markerId);
          return;
        }
        if (!MW.S.doc || !totalFrames()) return;
        const cx = e.clientX - st.contentEl.getBoundingClientRect().left;
        const frame = clamp(xToFrame(cx), 0, maxMarkerFrame());
        e.preventDefault();
        addMarkerAt(frame);
      });
      st.rulerEl.addEventListener('contextmenu', (e) => {
        const mark = e.target.closest('.tl-mark');
        if (!mark) return;
        e.preventDefault(); e.stopPropagation();
        const m = markerById(mark.dataset.markerId);
        if (!m) return;
        MW.showContext(e.clientX, e.clientY, [
          { label: '跳到这个标记', icon: 'crosshair', action: () => jumpToMarker(m.id) },
          { label: '编辑标记…', icon: 'pencil-line', action: () => editMarker(m.id) },
          { sep: true },
          { label: '删除标记', icon: 'trash', danger: true, action: () => removeMarker(m.id) },
        ]);
      });
      st.rulerEl.addEventListener('pointermove', (e) => {
        if (!st.dragging || st.dragging.kind !== 'seek') return;
        const cx = e.clientX - st.contentEl.getBoundingClientRect().left;
        MW.seekFrame(xToFrame(cx));
      });
      // 标尺拖动期间监听 window pointermove/pointerup，即使鼠标滑出标尺或时间轴外也能继续跟手与正常结束
      window.addEventListener('pointermove', (e) => {
        if (!st.dragging || st.dragging.kind !== 'seek') return;
        const cx = e.clientX - st.contentEl.getBoundingClientRect().left;
        MW.seekFrame(clamp(xToFrame(cx), 0, Math.max(0, totalFrames() - 1)), { select: false });
        scrollToTime(false);
      });
      window.addEventListener('pointerup', () => { if (st.dragging?.kind === 'seek') { st.dragging = null; MW.emit('tl-scrub-end', { frame: MW.S.time }); } });
      // 轨道空白区域左键按下/拖动定位播放头（非片段、非把手、非分组标题）：让「点哪儿播哪儿」跟 PR 一致
      st.lanesEl.addEventListener('pointerdown', (e) => {
        if (e.button !== 0) return;
        if (e.target.closest('.clip,.tl-mark,.tl-gap,input,button,[data-global-line],[data-sequence]')) return;
        const lane = e.target.closest('.tl-lane[data-lane]');
        if (!lane) return;
        if (st.dragging && st.dragging.kind !== 'lane-seek') return;
        e.preventDefault();
        st.timelineActive = true;
        MW.pause();
        const f = clamp(xToFrame(e.clientX - st.contentEl.getBoundingClientRect().left), 0, Math.max(0, totalFrames() - 1));
        MW.seekFrame(f, { select: true });
        st.dragging = { kind: 'lane-seek' };
      });
      window.addEventListener('pointermove', (e) => {
        if (!st.dragging || st.dragging.kind !== 'lane-seek') return;
        const f = clamp(xToFrame(e.clientX - st.contentEl.getBoundingClientRect().left), 0, Math.max(0, totalFrames() - 1));
        MW.seekFrame(f, { select: true });
        scrollToTime(false);
      });
      window.addEventListener('pointerup', () => { if (st.dragging?.kind === 'lane-seek') { st.dragging = null; MW.emit('tl-scrub-end', { frame: MW.S.time }); } });
      st.lanesEl.addEventListener('pointercancel', () => { if (st.dragging?.kind === 'lane-seek') st.dragging = null; });

      // 轨道头：小眼睛（停用）/ 锁 / 图层聚焦
      if (st.gutterEl) st.gutterEl.addEventListener('click', (e) => {
        const layerBadge = e.target.closest('[data-trk-layer-menu]');
        if (layerBadge) {
          e.preventDefault(); e.stopPropagation();
          const n = Number(layerBadge.dataset.trkLayerMenu);
          const cur = TrackState.get(n);
          const r = layerBadge.getBoundingClientRect();
          MW.showContext(r.left, r.bottom, CUSTOM_LAYERS.map(([val, label]) => ({
            label: (cur.layer === val ? '✓ ' : '') + label,
            action: () => TrackState.setMeta(n, { layer: val }),
          })));
          return;
        }
        const focusBtn = e.target.closest('.layer-focus');
        if (focusBtn) {
          e.preventDefault(); e.stopPropagation();
          toggleLayerFocus(focusBtn.dataset.layerFocus);
          return;
        }
        // 父标签（根/分组）：点击展开或收起；全轨道模式下保持全展开
        const toggleLabel = e.target.closest('.lane-label[data-group-toggle]');
        if (toggleLabel && !e.target.closest('.trk-ctl, .layer-ctl')) {
          e.preventDefault(); e.stopPropagation();
          toggleExpand(toggleLabel.dataset.groupToggle);
          return;
        }
        const layerLabel = e.target.closest('.lane-label[data-layer-key]');
        if (layerLabel && !e.target.closest('.trk-ctl, .layer-ctl') && layerLabel.dataset.layerKey) {
          e.preventDefault(); e.stopPropagation();
          toggleLayerFocus(layerLabel.dataset.layerKey);
          return;
        }
        const btn = e.target.closest('.trk-eye, .trk-lock');
        if (!btn) return;
        e.preventDefault(); e.stopPropagation();
        const n = Number(btn.dataset.trk), act = btn.dataset.act;
        if (!n) return;
        const cur = TrackState.get(n);
        TrackState.set(n, act, !cur[act]);
        MW.toast(`轨道 ${n} 已${!cur[act] ? (act === 'mute' ? '停用' : '锁定') : (act === 'mute' ? '恢复' : '解锁')}`, 'ok', 1400);
      });
      if (st.gutterEl) st.gutterEl.addEventListener('keydown', (e) => {
        if (e.key !== 'Enter' && e.key !== ' ') return;
        const label = e.target.closest('.lane-label[data-group-toggle]');
        if (!label) return;
        e.preventDefault(); e.stopPropagation();
        toggleExpand(label.dataset.groupToggle);
      });

      // 点击 clip / 右侧把手裁剪 / 专业模式拖动
      st.lanesEl.addEventListener('pointerdown', (e) => {
        const clip = e.target.closest('.clip');
        st.suppressClipClick=false;
        if (!clip || clip.hasAttribute('data-global-line') || clip.hasAttribute('data-sequence')) sections.clear();
        if (clip && clip.hasAttribute('data-global-line')) {
          if(e.button!==0)return;
          e.preventDefault();
          if (MW.S.playing) MW.pause();
          try { clip.setPointerCapture(e.pointerId); } catch (err) {}
          const line=+clip.dataset.globalLine;
          st.dragging={kind:'global',line,clip,startX:e.clientX,startY:e.clientY,moved:false,
            origStart:+clip.dataset.globalStart||0,origLeftPx:parseFloat(clip.style.left)||0,newStart:null};
          return;
        }
        if (clip && clip.hasAttribute('data-sequence')) {
          if(e.button!==0)return;
          e.preventDefault();
          if (MW.S.playing) MW.pause();
          try { clip.setPointerCapture(e.pointerId); } catch (err) {}
          st.dragging={kind:'sequence',line:+clip.dataset.sequence,clip,startX:e.clientX,startY:e.clientY,moved:false,
            origStart:+clip.dataset.seqStart||0,origTrack:+clip.dataset.seqTrack||0,origLeftPx:parseFloat(clip.style.left)||0,
            newStart:null,newTrack:+clip.dataset.seqTrack||0};
          return;
        }
        if (!clip || e.button !== 0) return;
        const line = Number(clip.dataset.line);
        if (!line) return;
        e.preventDefault();
        if (toolRailCtrl.getTool() === 'razor' && e.button === 0) {
          if (!sections.lineEdit(sections.identify(clip))) return MW.toast('小节请拖边裁剪；剃刀切整段请点主轨', 'warn');
          const rawCut = xToFrame(e.clientX - st.contentEl.getBoundingClientRect().left);
          const cutFrame = (e.ctrlKey || e.metaKey) ? rawCut : snapFrames(rawCut);
          hideSnapLine();
          if (MW.S.playing) MW.pause();
          const spec = splitSpecForLine(line, cutFrame);
          if (!spec) { MW.toast('请点击可裁切片段的中间位置', 'warn', 1600); return; }
          if (spec.locked) { MW.toast('轨道已锁定，无法裁切', 'warn', 1600); return; }
          st.selectedClip = sections.identify(clip);
          st.timelineActive = true;
          applySplitSpecs([spec], cutFrame);
          return;
        }
        // 点时间轴片段时把键盘焦点从剧本输入框/旧弹窗按钮上拿走，Ctrl+K 和 Delete 才会作用在片段上。
        if (document.activeElement && document.activeElement !== document.body) {
          try { document.activeElement.blur(); } catch (err) {}
        }
        st.timelineActive = true;
        st.selectedClip = sections.identify(clip);
        if (MW.S.playing) MW.pause();
        const clipTrack = clip.dataset.track != null ? Number(clip.dataset.track) : MW.stmtOfLine(line)?.track ?? 0;
        const locked = TrackState.isLocked(clipTrack ?? MW.stmtOfLine(line)?.track ?? 0);
        const video=MW.S.tl.cues.find(c=>c.kind==='video' && c.line===line);
        if (video) MW.S.ui.inspTab='content';
        if(MW.S.tl.cues[clip.dataset.cue]?.id==='line.fade'){
          MW.S.ui.inspTab='fx';MW.S.ui.opacityLine=line;
        }
        // 对标 Premiere：点选片段只选中，不把播放头拉回片段头；播放头由标尺/跳转控制，Ctrl+K 才能按预期位置切。
        MW.selectLine(line, {seek:false});
        if (locked) {
          MW.toast(`轨道 ${clipTrack} 已锁定，先点轨道头的锁解开`, 'warn', 1600);
          return;
        }
        const laneId = clip.closest('.tl-lane')?.dataset.lane || '';
        const trim = laneId === 'sfx' ? null : e.target.closest('.trim');
        // <animation> 放置行本身按整句 duration 占位（与卡片「时长」一致），不当作 visualTrims 独立画面轨处理；
        // 其它图层小节的独立裁剪仍走 editIndependent（visualTrims）。
        const isAnimPlaceLine = /^\s*<animation>/i.test(MW.getLine(line) || '');
        const independent = isAnimPlaceLine ? null : independentClip(clip);
        if (independent?.pending) return;
        const sfxToken = laneId === 'sfx' && clip.dataset.sfx != null ? Number(clip.dataset.sfx) : null;
        const sfxDrag = !trim && sfxToken != null && Number.isFinite(sfxToken);
        if (!independent && !sfxDrag && !sections.lineEdit(st.selectedClip)) return;
        const dragLine=Number(clip.dataset.dragLine||line)||line;
        const rect = clip.getBoundingClientRect();
        const cue = clip.dataset.cue != null ? (MW.S.tl.cues || [])[Number(clip.dataset.cue)] : null;
        const origLeftPx = parseFloat(clip.style.left) || 0;
        const origWidthPx = parseFloat(clip.style.width) || rect.width;
        const stLineInfo = MW.stmtOfLine(line);
        // 优先用内核实时语句排程的 start / frames（DOM style.left/width 是上次重绘缓存，修剪后可能未刷新），
        // 否则左裁终点 endF 会把刚右裁的时长按旧宽度算回去导致「越裁越长」。
        const origStart = independent?.start != null ? Math.max(0, Math.round(independent.start)) : (stLineInfo && stLineInfo.start != null ? Math.max(0, Math.round(stLineInfo.start)) : Math.max(0, Math.round(origLeftPx / pxPerFrame())));
        const origFrames = independent?.frames > 0 ? Math.round(independent.frames) : (stLineInfo && stLineInfo.frames > 0 ? stLineInfo.frames : (+clip.dataset.frames || cue?.frames || Math.max(1, Math.round(origWidthPx / pxPerFrame()))));
        const origLeftPxReal = frameToX(origStart);
        st.dragging = {
          kind: trim ? 'trim' : (sfxDrag ? 'sfx' : 'clip'), line, dragLine, section:st.selectedClip, clip, startX: e.clientX, startY: e.clientY,
          startLeft: rect.left, startW: rect.width, moved: false,
          trimSide: trim ? ((trim.dataset.trim === 'left' || trim.classList.contains('trim-l')) ? 'left' : 'right') : null,
          origLeftPx, origWidthPx, origStart, origFrames, independent,
          track: clip.dataset.track != null ? Number(clip.dataset.track) : null,
          cue, trackNew: null, vertical: false, frameNew: null, copy: !!e.altKey,
          sfxToken, sfxDelay: Number(clip.dataset.sfxDelay) || 0, sfxBase: Number(clip.dataset.sfxBase) || 0,
          sfxTargetLine: line, sfxNewDelay: null, sfxTargetFrame: null,rolling:!!trim&&e.shiftKey&&sections.whole(st.selectedClip),
        };
        st.dragging.pointerId = e.pointerId;
        audioTools.options(st.dragging,e);
        // 拖拽模式：Ctrl/⌘ 按住 = 自由摆放（只挪本句，不吸附）；默认 = 顺延/收拢（后句自然顺延，主轨不重叠）
        st.dragging.free = !!(e.ctrlKey || e.metaKey);
        st.dragging.flowSession = beginFlowSession(dragLine);
        // 捕获挂在 clip 本身（保持 click/dblclick 的 target 仍是片段，不劫持到 lanesEl）；
        // 若拖动中后台重绘替换 DOM 释放捕获，window 上的 move/up 监听仍会兜底收尾（不监听 lostpointercapture 取消）。
        try { clip.setPointerCapture(e.pointerId); } catch (err) {}
      });
      st.lanesEl.addEventListener('pointermove', (e) => {
        if (!st.dragging) {
          if (toolRailCtrl.getTool() === 'razor') {
            const hoverClip = e.target.closest?.('.clip');
            if (hoverClip) {
              const cr = hoverClip.getBoundingClientRect();
              let lineEl = window.__tlRazorLine;
              if (!lineEl) {
                lineEl = document.createElement('div');
                lineEl.className = 'tl-razor-line';
                document.body.appendChild(lineEl);
                window.__tlRazorLine = lineEl;
              }
              lineEl.style.left = Math.round(e.clientX) + 'px';
              lineEl.style.top = Math.round(cr.top) + 'px';
              lineEl.style.height = Math.round(cr.height) + 'px';
            } else if (window.__tlRazorLine) {
              window.__tlRazorLine.remove();
              window.__tlRazorLine = null;
            }
          } else if (window.__tlRazorLine) {
            window.__tlRazorLine.remove();
            window.__tlRazorLine = null;
          }
          return;
        }
        const dx = e.clientX - st.dragging.startX, dy = e.clientY - st.dragging.startY;
        if (Math.abs(dx) > 3 || Math.abs(dy) > 3) st.dragging.moved = true;
        if (!st.dragging.moved) return;
        if (st.dragging.kind === 'clip') st.dragging.free = !!(e.ctrlKey || e.metaKey);
        // 靠近时间轴视口左右边缘 36px 内自动横向卷屏（长剧本拖远片段不再卡住拖不动）
        const scRect = st.scrollEl.getBoundingClientRect();
        const margin = 36;
        if (e.clientX > scRect.right - margin && st.scrollEl.scrollLeft < st.scrollEl.scrollWidth - st.scrollEl.clientWidth) {
          st.scrollEl.scrollLeft = Math.min(st.scrollEl.scrollWidth - st.scrollEl.clientWidth, st.scrollEl.scrollLeft + 24);
        } else if (e.clientX < scRect.left + margin && st.scrollEl.scrollLeft > 0) {
          st.scrollEl.scrollLeft = Math.max(0, st.scrollEl.scrollLeft - 24);
        }
        if (e.altKey) hideSnapLine();
        if (e.altKey) st.dragging.copy = true;
        if (st.dragging.kind === 'sequence') {
          const ppf=pxPerFrame();
          const rawStart=Math.max(0,Math.round(st.dragging.origStart+dx/ppf));
          const bypassSnap=e.altKey;
          const newStart=Math.max(0,bypassSnap?rawStart:snapFrames(rawStart,+st.dragging.clip.dataset.seqFrames));
          const over=document.elementsFromPoint(e.clientX,e.clientY).map(el=>el.closest&&el.closest('.tl-lane')).find(Boolean);
          const laneId=over?.dataset?.lane||'';
          const newTrack=laneId.startsWith('seq:')?Number(laneId.slice(4)):st.dragging.origTrack;
          st.dragging.newStart=newStart;st.dragging.newTrack=newTrack;
          const vx=(newStart-st.dragging.origStart)*ppf,vy=newTrack!==st.dragging.origTrack?dy:0;
          st.dragging.clip.style.transform=`translate(${vx}px,${vy}px)`;
          showTip(st.dragging.clip,`作品起点 ${newStart} 帧 · 轨道 ${newTrack}`);
          return;
        }
        if (st.dragging.kind === 'global') {
          const ppf=pxPerFrame();
          const rawStart=Math.max(0,Math.round(st.dragging.origStart+dx/ppf));
          const newStart=Math.max(0,e.altKey?rawStart:snapFrames(rawStart,+st.dragging.clip.dataset.globalFrames));
          st.dragging.newStart=newStart;
          st.dragging.clip.style.transform=`translateX(${(newStart-st.dragging.origStart)*ppf}px)`;
          showTip(st.dragging.clip,`全局片段起点 ${newStart} 帧`);
          return;
        }
        if(st.dragging.operation)return audioTools.drag(st.dragging,dx);
        if(st.dragging.rolling){
          const d=st.dragging;try{
            const p=multi.roll(d,d.origStart+(d.trimSide==='left'?0:d.origFrames)+xToFrame(dx));
            showTip(d.clip,`滚动 · ${p.left} + ${p.right} = ${p.left+p.right} 帧`);multi.showPreview(d,p.cut);
          }catch(err){d.roll=null;showTip(d.clip,err.message);}return;
        }
        const c = st.dragging.independent;
        if (c) {
          const move = st.dragging.kind !== 'trim', left = st.dragging.trimSide === 'left';
          const raw = c.start + (move || left ? 0 : c.frames) + xToFrame(dx);
          const target = e.altKey ? raw : snapFrames(raw,move?c.frames:0);
          const voice = c.lane === 'voice';
          const result=MW.Rules.call('cut.trim',{clip:c,frame:target,side:move?'move':st.dragging.trimSide});
          const start=result.start,end=start+result.frames;
          st.dragging.trimStart = start;
          st.dragging.frames = end - start;
          st.dragging.clip.style.left = frameToX(start) + 'px';
          st.dragging.clip.style.width = Math.max(5, frameToX(end - start)) + 'px';
          showTip(st.dragging.clip, move && !voice && c.frames === c.span ? '先裁短小节，再在原范围内移动' :
            '起点 ' + fmtDurationFrames(start) + ' · ' + fmtDurationFrames(end - start)+(voice?audioTools.overlap(st.dragging,start,end-start):''));
          return;
        }
        if (st.dragging.kind === 'trim') {
          const ppf = pxPerFrame();
          const bypassSnap = e.altKey;
          if (st.dragging.trimSide === 'left') {
            const endF = Math.round(st.dragging.origStart + st.dragging.origFrames);
            const rawStart = Math.max(0, Math.round(st.dragging.origStart + dx / ppf));
            const snapped = clamp(bypassSnap ? rawStart : snapFrames(rawStart), 0, Math.max(0, endF - 1));
            const newLeft = snapped * ppf;
            const newEndPx = endF * ppf;
            const newW = Math.max(8, (newEndPx - newLeft));
            st.dragging.clip.style.left = newLeft + 'px';
            st.dragging.clip.style.width = newW + 'px';
            st.dragging.frames = Math.max(1, endF - snapped);
            st.dragging.trimStart = snapped;multi.showPreview(st.dragging,snapped);
            showTip(st.dragging.clip, '起点 ' + fmtDurationFrames(snapped) + ' · ' + fmtDurationFrames(st.dragging.frames));
          } else {
            const rawEnd = Math.max(st.dragging.origStart + 1, Math.round(st.dragging.origStart + (st.dragging.origFrames * ppf + dx) / ppf));
            const snappedEnd = Math.max(st.dragging.origStart + 1, bypassSnap ? rawEnd : snapFrames(rawEnd));
            const w = Math.max(8, (snappedEnd - st.dragging.origStart) * ppf);
            st.dragging.clip.style.width = w + 'px';
            st.dragging.frames = Math.max(1, snappedEnd - st.dragging.origStart);multi.showPreview(st.dragging,snappedEnd);
            showTip(st.dragging.clip, fmtDurationFrames(st.dragging.frames));
          }
          return;
        }
        if (st.dragging.kind === 'sfx') {
          st.dragging.vertical = false;
          const ppf = pxPerFrame();
          const origAbs = st.dragging.sfxBase + st.dragging.sfxDelay;
          const rawAbs = Math.max(0, Math.round((st.dragging.origLeftPx + dx) / ppf));
          const targetAbs = Math.max(0, (e.ctrlKey||e.metaKey) ? rawAbs : snapFrames(rawAbs,st.dragging.origFrames));
          const seg = dialogSegmentAtFrame(targetAbs);
          let targetLine = st.dragging.line, newDelay = st.dragging.sfxDelay, placed = targetAbs;
          if (seg) {
            targetLine = seg.line;
            const base = seg.stmtStart ?? seg.start;
            const stmt = MW.stmtOfLine(seg.line);
            const maxDelay = Math.max(0, (stmt?.frames ?? seg.frames ?? 1) - 1);
            newDelay = clamp(targetAbs - base, 0, maxDelay);
            placed = base + newDelay;
          }
          st.dragging.sfxTargetLine = targetLine;
          st.dragging.sfxNewDelay = newDelay;
          st.dragging.sfxTargetFrame = placed;
          st.dragging.clip.style.transform = `translateX(${(placed - origAbs) * ppf}px)`;
          const where = targetLine !== st.dragging.line ? ` · 第 ${targetLine} 句` : '';
          showTip(st.dragging.clip, `音效 ${fmtTime(placed, MW.S.tl.fps)}${where} · 延迟 ${newDelay}f${audioTools.overlap(st.dragging,placed,st.dragging.origFrames)}`);
          return;
        }
        if (st.dragging.kind !== 'clip' || (st.dragging.cue && !['video', 'image', 'audio'].includes(st.dragging.cue.kind))) return;
        // 上下拖：换轨道（拖到空轨上就是新建一条轨道）
        if (st.dragging.track != null && Math.abs(dy) > Math.abs(dx) + 4) {
          st.dragging.vertical = true;
          const over = document.elementsFromPoint(e.clientX, e.clientY).find(el=>el.classList.contains('tl-lane'));
          const laneEl = over && over.closest('.tl-lane');
          const id = laneEl && laneEl.dataset.lane;
          st.dragging.trackNew = id === 'main' ? 0 : (id && id.startsWith('trk:') ? Number(id.slice(4)) : null);
          st.dragging.clip.style.transform = `translateY(${dy}px)`;
          showTip(st.dragging.clip, st.dragging.trackNew == null ? '拖到某条轨道上' : st.dragging.trackNew === 0 ? '自动排轨' : '放到轨道 ' + st.dragging.trackNew);
          return;
        }
        // 左右拖：默认顺延/收拢主线（Ctrl = 自由摆放只挪这一句）；拖动过程只改视觉预览，松手一次提交
        st.dragging.vertical = false;
        const startF = st.dragging.origStart || 0;
        const rawTarget = startF + xToFrame(dx);
        const target = st.dragging.free ? rawTarget : snapFrames(rawTarget, st.dragging.origFrames);
        const delta = Math.round(target - startF);
        // 预览：先清掉上次预览加在其它片段上的位移标记，再按当前 delta 应用整链位移
        for (const c of st.lanesEl.querySelectorAll('.clip[data-flow-ghost]')) {
          c.style.transform = '';
          c.removeAttribute('data-flow-ghost');
        }
        if (st.dragging.flowSession) {
          const targets = computeFlowTargets(st.dragging.flowSession, delta);
          for (const [ln, ns] of targets) {
            if (ln === (st.dragging.dragLine || st.dragging.line)) continue;
            if (ns == null) continue;
            const origRow = st.dragging.flowSession.rows.find(r => r.line === ln);
            if (!origRow) continue;
            const shiftPx = frameToX(ns - origRow.start);
            if (Math.abs(shiftPx) < 0.5) continue;
            for (const el of st.lanesEl.querySelectorAll(`.clip[data-line="${ln}"]`)) {
              el.style.transform = `translateX(${Math.round(shiftPx)}px)`;
              el.setAttribute('data-flow-ghost', '1');
            }
          }
        }
        // 当前拖动片段自身位移
        const selfShift = frameToX(startF + delta - (MW.stmtOfLine(st.dragging.dragLine || st.dragging.line)?.start ?? startF));
        st.dragging.clip.style.transform = `translateX(${Math.round(selfShift)}px)`;
        const modeTag = st.dragging.free ? '只挪本句' : '顺延·后句跟随';
        showTip(st.dragging.clip, `${(delta >= 0 ? '+' : '') + delta}f · ${modeTag}`);
        st.dragging.frameNew = delta;
      });
      const cancelTimelineDrag = () => {
        multi.hidePreview();
        if (!st.dragging) return;
        if (st.dragging.kind === 'seek' || st.dragging.kind === 'lane-seek') { st.dragging = null; return; }
        // 用原始快照找到可能已被重绘替换的片段元素，清理视觉偏移
        const liveClip = (st.dragging.line && st.lanesEl.querySelector(`.clip[data-line="${st.dragging.line}"]`)) || st.dragging.clip;
        if (liveClip) {
          liveClip.style.transform = '';
          if (st.dragging.kind === 'trim' || st.dragging.independent) {
            liveClip.style.left = (st.dragging.origLeftPx || 0) + 'px';
            liveClip.style.width = (st.dragging.origWidthPx || liveClip.getBoundingClientRect().width) + 'px';
          }
        }
        endFlowSession(); st.dragging = null; hideTip(); hideSnapLine(); st.lanesEl._content = null; render();
      };
      // 注意：不监听 lostpointercapture 来取消拖拽！浏览器在元素重绘/释放捕获时会触发 lostpointercapture，
      // 旧实现一收到它就 cancelTimelineDrag，导致拖到一半片段「自己弹回去」。只在 pointercancel / Esc 时取消。
      st.lanesEl.addEventListener('pointercancel', cancelTimelineDrag);
      window.addEventListener('keydown', (e) => {
        if (document.body.dataset.guide === '1') return;
        if (e.shiftKey && !e.ctrlKey && !e.altKey && String(e.key).toLowerCase() === 'p' && !e.target.closest?.('input,textarea')) {
          e.preventDefault(); MW.Timeline?.clearManualPan?.(); MW.emit('tl-back-to-head'); return;
        }
        if (e.key === 'Escape' && st.dragging && st.dragging.kind !== 'seek' && st.dragging.kind !== 'lane-seek') {
          e.preventDefault(); e.stopPropagation(); cancelTimelineDrag();
        }
      }, true);
      st.lanesEl.addEventListener('pointerleave', () => {
        if (window.__tlRazorLine) { window.__tlRazorLine.remove(); window.__tlRazorLine = null; }
      });
      st.lanesEl.addEventListener('pointerup', async (e) => {
        if (!st.dragging) return;
        e.__tlHandled = true;
        const d = st.dragging; st.dragging = null;multi.hidePreview();
        for (const c of st.lanesEl.querySelectorAll('.clip[data-flow-ghost]')) { c.style.transform = ''; c.removeAttribute('data-flow-ghost'); }
        if (!d.moved) { endFlowSession(); }
        if(d.operation){endFlowSession();hideTip();hideSnapLine();return audioTools.commit(d);}
        if(d.rolling){hideTip();hideSnapLine();st.lanesEl._content=null;try{await multi.commitRoll(d);}finally{render();}return;}
        hideTip();
        hideSnapLine();
        if (!d.moved) return;
        if (d.kind === 'sequence') {
          d.clip.style.transform='';
          try {
            const raw=MW.getLine(d.line)||'';
            const m=raw.match(/^(\s*#\s*mw-sequence:)(.*)$/);
            if(!m)throw Error('序列头已变化，请重开总剪辑台');
            const spec=JSON.parse(m[2]);
            const newStart=d.newStart!=null?d.newStart:d.origStart;
            const newTrack=d.newTrack!=null?d.newTrack:d.origTrack;
            if(newStart===d.origStart&&newTrack===d.origTrack){render();return;}
            spec.start=newStart;spec.track=newTrack;
            st.suppressClipClick=true;
            await MW.replaceLine(d.line,m[1]+JSON.stringify(spec),'移动序列');
            MW.toast(`序列「${spec.name}」移到作品 ${newStart} 帧 · 轨道 ${newTrack}`,'ok',1800);
            render();return;
          } catch (err) {
            st.suppressClipClick=true;
            MW.toast('移动序列失败：'+(err?.message||err),'warn');
            render();return;
          }
        }
        if (d.kind === 'global') {
          d.clip.style.transform='';
          try {
            const raw=MW.getLine(d.line)||'';
            const m=raw.match(/^(\s*#\s*mw-global:)(.*)$/);
            if(!m)throw Error('全局片段头已变化，请重开总剪辑台');
            const entry=JSON.parse(m[2]);
            const newStart=d.newStart!=null?d.newStart:d.origStart;
            if(newStart===d.origStart){render();return;}
            entry.start=newStart;
            st.suppressClipClick=true;
            await MW.replaceLine(d.line,m[1]+JSON.stringify(entry),'移动全局片段');
            MW.toast(`全局片段移到作品 ${newStart} 帧`,'ok',1800);
            render();return;
          } catch (err) {
            st.suppressClipClick=true;
            MW.toast('移动全局片段失败：'+(err?.message||err),'warn');
            render();return;
          }
        }
        st.lanesEl._content=null;d.clip.style.transform='';
        if (d.independent) {
          if (!sections.editable(d.section)) { render(); return; }
          try { await editIndependent(d.independent, d.trimStart, d.frames, d.trimSide === 'left'); }
          finally { render(); }
          return;
        }
        if (d.kind === 'sfx') {
          try {
            const targetLine = d.sfxTargetLine || d.line;
            const newDelay = d.sfxNewDelay != null ? d.sfxNewDelay : d.sfxDelay;
            if (targetLine === d.line && newDelay === d.sfxDelay) { render(); return; }
            if (!sections.editable(d.section) || TrackState.isLocked(MW.stmtOfLine(targetLine)?.track || 0)) {
              render(); return MW.toast('音效来源已变或目标轨道已锁定', 'warn');
            }
            const rawOld = MW.getLine(d.line) || '';
            const boxes = soundBoxes(rawOld);
            const box = boxes[d.sfxToken];
            if (!box) { render(); return; }
            if (d.copy || e.altKey) {
              const text = appendSoundBox(MW.getLine(targetLine), box.nameRaw, newDelay);
              if (!text) return render();
              await MW.replaceLine(targetLine, text, '复制音效');
              sections.selectSound(targetLine,'sfx',soundBoxes(text).length-1);
              return;
            }
            if (targetLine === d.line) {
              const next = updateSoundBoxDelay(rawOld, d.sfxToken, newDelay);
              if (next !== rawOld) await MW.replaceLine(d.line, next, '调整音效时间');
              sections.selectSound(d.line,'sfx',d.sfxToken);
              MW.toast(newDelay ? `音效延后 ${newDelay} 帧` : '音效回到本句开头', 'ok', 1500);
              render();
              return;
            }
            const rawTarget = MW.getLine(targetLine) || '';
            const nextTarget = appendSoundBox(rawTarget, box.nameRaw, newDelay);
            if (!nextTarget) { render(); MW.toast('目标位置不是台词，无法放置音效', 'warn'); return; }
            const nextOld = removeSoundBox(rawOld, d.sfxToken);
            await MW.mutateScript((arr) => {
              if (targetLine > d.line) { arr[targetLine - 1] = nextTarget; arr[d.line - 1] = nextOld; }
              else { arr[d.line - 1] = nextOld; arr[targetLine - 1] = nextTarget; }
            }, '移动音效时间', { select: targetLine, edits: [{op:'replace',from:targetLine-1,to:targetLine-1,lines:[nextTarget]},{op:'replace',from:d.line-1,to:d.line-1,lines:[nextOld]}] });
            sections.selectSound(targetLine,'sfx',soundBoxes(nextTarget).length-1);
            MW.toast(`已把音效移到第 ${targetLine} 句${newDelay ? '（延迟 ' + newDelay + ' 帧）' : ''}`, 'ok', 1700);
            render();
          } catch (err) {
            MW.toast('调整音效时间失败：' + (err?.message || err), 'warn');
            render();
          }
          return;
        }
        const targetLine=d.dragLine||d.line;
        if (d.kind === 'trim') {
          const frames = d.frames || Math.round(xToFrame(d.clip.style.width));
          if (d.trimSide === 'left') {
            trimClipLeft(targetLine, d.trimStart != null ? d.trimStart : d.origStart, frames);
            MW.toast(`片段起点/时长改为 ${(frames / (MW.S.tl.fps || 30)).toFixed(2)} 秒`);
          } else {
            trimLine(targetLine,frames);
            MW.toast(`片段时长改为 ${(frames / (MW.S.tl.fps || 30)).toFixed(2)} 秒`);
          }
          return;
        }
        if (d.vertical && d.trackNew!=null && TrackState.isLocked(d.trackNew)) {render();return MW.toast('目标轨道已锁定','warn');}
        // PR 的 Alt 拖拽：原片段保留，在目标位置复制一份新片段；普通拖拽仍是移动。
        if (d.copy || e.altKey) {
          if (d.vertical && d.trackNew == null) { render(); return; }
          try {
            await duplicateClipLineAt(targetLine, {
              delta: d.vertical ? 0 : (d.frameNew || 0),
              track: d.vertical ? d.trackNew : null,
            });
            const parts = [];
            if (d.vertical && d.trackNew != null) parts.push('轨道 ' + (d.trackNew || '主线'));
            if (!d.vertical && d.frameNew) parts.push((d.frameNew > 0 ? '+' : '') + d.frameNew + ' 帧');
            MW.toast('已复制片段' + (parts.length ? ' · ' + parts.join(' · ') : '') + ' · 原片段保留', 'ok');
          } catch (err) { MW.toast('复制片段失败：' + (err?.message || err), 'warn'); }
          return;
        }
        if (d.vertical && d.trackNew != null && d.trackNew !== d.track && !TrackState.isLocked(d.trackNew)) { setLineTrack(targetLine, d.trackNew); return; }
        if (!d.vertical && d.frameNew) {
          try {
            if (d.free) await moveLineStart(targetLine, d.frameNew);
            else await flowMoveLineStart(targetLine, d.frameNew, d.flowSession || undefined);
          } catch(err) { MW.toast(err.message,'warn'); render(); }
          finally { endFlowSession(); }
          return;
        }
        render();
      });

      window.addEventListener('pointerup', (e) => {
        // 兜底：拖出时间轴区域后松手，lanesEl 收不到 pointerup 时由 window 统一收尾提交/清理
        if (e.__tlHandled || !st.dragging || st.dragging.kind === 'seek' || st.dragging.kind === 'lane-seek') return;
        st.lanesEl.dispatchEvent(new PointerEvent('pointerup', { pointerId: e.pointerId, clientX: e.clientX, clientY: e.clientY, bubbles: false, button: 0 }));
      });
      st.lanesEl.addEventListener('dblclick', (e) => {
        const clip = e.target.closest('.clip');
        if (!clip || clip.hasAttribute('data-sequence') || clip.hasAttribute('data-global-line')) return;
        const line = Number(clip.dataset.line);
        if (!line) return;
        e.preventDefault(); e.stopPropagation();
        st.selectedClip = sections.identify(clip);
        MW.selectLine(line, { seek: false });
        openClipEditor(line, clip);
      });

      st.lanesEl.addEventListener('contextmenu', (e) => {
        const clip = e.target.closest('.clip');
        if (!clip) return;
        e.preventDefault();
        if(clip.hasAttribute('data-sequence')||clip.hasAttribute('data-global-line')){
          const line=Number(clip.dataset.sequence||clip.dataset.globalLine);
          if(line&&MW.getLine(line))MW.selectLine(line,{seek:true});
          MW.showContext(e.clientX,e.clientY,[
            line?{label:'定位剧本位置',icon:'crosshair',action:()=>{if(line){MW.selectLine(line,{seek:true});MW.locateScriptLine?.(line);}}}:null,
            clip.hasAttribute('data-sequence')
              ?{label:'进入序列细调',icon:'settings',action:()=>enterSequence(+clip.dataset.sequence)}
              :{label:'编辑全局片段',icon:'settings',action:()=>MW.Sequences.globalEditor(+clip.dataset.globalLine)},
            {label:'总剪辑台',icon:'film',action:()=>MW.Sequences.open()},
          ].filter(Boolean));
          return;
        }
        const line = Number(clip.dataset.line);
        const locateLine = Number(clip.dataset.dragLine || line) || line;
        st.timelineActive = true;
        st.selectedClip = sections.identify(clip);
        MW.selectLine(line, { seek: false });
        const x = e.clientX, y = e.clientY;
        const track = clip.dataset.track != null ? Number(clip.dataset.track) : MW.stmtOfLine(line)?.track ?? null;
        const locked = TrackState.isLocked(track ?? 0);
        const rawLine = MW.getLine(line) || '';
        const isVideo = isVideoLine(rawLine);
        const pick = MW.S.ui && MW.S.ui.libPick;
        const clipLane = st.selectedClip ? st.selectedClip.lane : '';
        const replaceable = !!pick && (MW.canReplaceTimelineClip(line,pick,clipLane) || !!st.selectedClip.box&&clipLane==='sfx'&&pick.kind==='sfx'&&!!pick.name);
        if (locked) {
          MW.showContext(x, y, [
            { label: `轨道 ${track} 已锁定`, icon: 'lock', action: () => {} },
            { label: '解开这轨的锁', icon: 'unlock', action: () => TrackState.set(track, 'lock', false) },
          ]);
          return;
        }
        const replaceLabel = pick
          ? (replaceable ? `从素材箱中替换（${pick.name || pick.path || ''}）` : '从素材箱中替换（素材类型不匹配）')
          : '从素材箱中替换（先在素材箱选中素材）';
        const replaceItem = { label:replaceLabel, icon:'swap', disabled:!replaceable,
          action:()=>replaceable&&audioTools.replace(section,pick,()=>replaceTimelineClipFromLibrary(line,pick,clipLane)).catch(err=>MW.toast(err.message,'warn')) };
        const section = st.selectedClip,extras=[...audioTools.menu(section),...getReviewTools().references(section)];
        if (!sections.lineEdit(section)) {
          MW.showContext(x, y, [
            ...extras,
            {label: '编辑' + sections.label(section), icon:'pencil-line', kbd:'双击', action:()=>openClipEditor(line,clip)},
            section.lane==='voice' ? {label:'录音与人声剪辑…',icon:'audio-lines',action:()=>sections.openVoice(line)} : null,
            section.lane==='voice' && MW.getOv(line).voiceClip ? {label:'配音回到原位并恢复全长',icon:'undo',action:()=>sections.resetVoice(section)} : null,
            sections.sound(section) && section.box ? {label:'复制这个声音',icon:'copy',kbd:'Ctrl+C',action:()=>sections.copy(section)} : null,
            replaceable ? replaceItem : null,
            { label: '定位剧本位置', icon:'crosshair', action:()=>{MW.selectLine(locateLine,{seek:true});MW.locateScriptLine?.(locateLine);} },
            soundChoices(section,clip),
            {label:'选中所在大节（整段）',icon:'layers',action:()=>sections.parent(section)},
            {sep:true},
            {label:'只删除这个小节',icon:'trash',kbd:'Delete',danger:true,action:()=>sections.remove(section)},
          ].filter(Boolean));
          return;
        }
        MW.showContext(x, y, [
          line > 0 ? { label: '快捷编辑片段…', icon: 'pencil-line', kbd: '双击', action: () => openClipEditor(line, clip) } : null,
          soundChoices(section,clip),
          ...extras,
          MW.dialogParts(MW.getLine(line)) ? {label:'录音与人声剪辑…',icon:'audio-lines',action:()=>sections.openVoice(line)} : null,
          replaceItem,
          isVideo ? { label: '超级键 · 抠像与循环播放', icon: 'film', action: () => MW.Dialogs.openSuperKey?.(line) } : null,
          line > 0 ? { label: '定位剧本位置', icon: 'crosshair', action: () => { MW.selectLine(line, { seek: true }); MW.locateScriptLine?.(line); } } : null,
          { label: '在检查器里细调', icon: 'settings', action: () => { MW.S.ui.inspTab = 'content'; MW.emit('insp-tab'); } },
          { label: '在播放头裁切（Ctrl+K）', icon: 'scissors', action: () => splitSelectedClip() },
          track != null && track > 0 ? { label: '自动排轨（不指定轨道）', icon: 'arrow-up', action: () => setLineTrack(line, 0) } : null,
          track != null ? { label: '换到下一条轨道', icon: 'arrow-down', action: () => setLineTrack(line, (track || 0) + 1) } : null,
          { label: '进入演出台编辑', icon: 'wand', action: () => MW.Composer && MW.Composer.editTimeline && MW.Composer.editTimeline(line) },
          { label: '复制这一句', icon: 'copy', action: () => MW.duplicateLine(line) },
          { sep: true },
          sections.whole(section) ? { label:'波纹删除大节并收拢后段', icon:'trash',kbd:'Shift+Delete',action:()=>sections.ripple(section) } : null,
          { label: sections.whole(section) ? '删除大节（含全部小节）' : '删除独立素材', icon:'trash', kbd:'Delete', danger:true, action:()=>sections.remove(section) },
        ].filter(Boolean));
      });

      // 缩放（对数映射：让 0.001–10 px/s 长剧集区间拥有精细控制）
      MW.$('#tlZoom').value = String(zoomToSlider(st.zoom));
      updateZoomLabel();
      MW.$('#tlZoom').addEventListener('keydown',e=>{
        if(!['ArrowRight','ArrowLeft','ArrowUp','ArrowDown'].includes(e.key))return;
        e.preventDefault();e.stopPropagation();setZoom(st.zoom*(['ArrowRight','ArrowUp'].includes(e.key)?1.25:.8));
      });
      MW.$('#tlZoom').addEventListener('input', (e) => setZoom(sliderToZoom(e.target.value)));
      MW.$('#tlZoomIn').onclick = () => setZoom(st.zoom * 1.25);
      MW.$('#tlZoomOut').onclick = () => setZoom(st.zoom / 1.25);
      MW.$('#tlFit').onclick = fit;
      st.gutterEl.title='右键添加轨道';
      st.gutterEl.oncontextmenu=e=>{
        e.preventDefault();e.stopPropagation();
        const lbl = e.target.closest('.lane-label[data-custom-track]');
        if (lbl) {
          const n = Number(lbl.dataset.customTrack);
          const cur = TrackState.get(n);
          MW.showContext(e.clientX,e.clientY,[
            { label: '重命名自定义轨道', icon: 'pencil-line', action: async () => {
              const typed = await MW.native.prompt('自定义轨道名称', cur.name || ('自定义轨道 ' + n), '重命名自定义轨道');
              if (typed == null) return;
              const name = String(typed).trim();
              if (name) await TrackState.setMeta(n, { name });
            } },
            ...CUSTOM_LAYERS.map(([val, label]) => ({ label: (cur.layer === val ? '✓ ' : '') + '放到：' + label, action: () => TrackState.setMeta(n, { layer: val }) })),
            { sep: true },
            { label: '删除自定义轨道', icon: 'trash', danger: true, action: async () => {
              if (!await MW.native.confirm(`删除自定义轨道「${cur.name || n}」？\n轨道上的片段会一起删除。`, '删除自定义轨道')) return;
              await TrackState.removeCustom(n);
            } },
          ]);
          return;
        }
        MW.showContext(e.clientX,e.clientY,[
          { label: '添加轨道', icon: 'plus', action: addTrack },
          { label: '添加自定义轨道（图片 / 视频 / 音频）', icon: 'layers', action: addCustomTrack },
        ]);
      };
      async function addCustomTrack(){
        if (!MW.S.doc) return;
        const typed = await MW.native.prompt('自定义轨道名称（可放图片、视频、音频）', '自定义轨道', '添加自定义轨道');
        if (typed == null) return;
        const name = String(typed).trim() || '自定义轨道';
        MW.S.ui.timelineMode = 'pro';
        expandedNodes.set('root', true);
        const n = await TrackState.addCustom(name, 'above-bg');
        if (!n) return;
        render();
        const target = st.lanesEl.querySelector(`[data-lane="trk:${n}"]`);
        if (target) st.scrollEl.scrollTop = Math.max(0, target.offsetTop - st.scrollEl.clientHeight / 2);
        MW.toast(`已添加自定义轨道「${name}」 · 默认放在背景上方（右键轨道名可改层级）`, 'ok', 2400);
      }
      if (MW.Timeline) MW.Timeline.addCustomTrack = addCustomTrack;
      async function addTrack(){
        if (!MW.S.doc) return;
        const n = Math.max(0, ...lanes().map((l) => l.track || 0), ...Object.keys(TrackState.read()).map(Number).filter((t) => t <= TRACK_LIMIT));
        if (n >= TRACK_LIMIT) return MW.toast('最多 64 条并行轨道', 'warn');
        MW.S.ui.timelineMode = 'pro';
        await TrackState.set(n + 1, 'lock', false);
        render();
        const target = st.lanesEl.querySelector(`[data-lane="trk:${n + 1}"]`);
        if (target) st.scrollEl.scrollTop = Math.max(0, target.offsetTop - st.scrollEl.clientHeight / 2);
        MW.toast(`已加轨道 ${n + 1}`);
      };
      // 自定义轨道：在轨道头上按住上下拖动调整顺序
      let customDrag = null;
      st.gutterEl.addEventListener('pointerdown', (e) => {
        if (e.button !== 0) return;
        if (e.target.closest('button, [data-trk-layer-menu], .trk-ctl, .layer-ctl')) return;
        const lbl = e.target.closest('.lane-label[data-custom-track]');
        if (!lbl) return;
        customDrag = { n: Number(lbl.dataset.customTrack), startY: e.clientY, moved: false, lbl, target: null, after: false };
      });
      window.addEventListener('pointermove', (e) => {
        if (!customDrag) return;
        if (!customDrag.moved && Math.abs(e.clientY - customDrag.startY) < 4) return;
        customDrag.moved = true;
        const labels = [...gutterEl.querySelectorAll('.lane-label[data-custom-track]')];
        labels.forEach((l) => l.classList.remove('trk-drop-before', 'trk-drop-after'));
        const target = labels.find((l) => { const r = l.getBoundingClientRect(); return e.clientY >= r.top && e.clientY <= r.bottom; });
        if (target && target !== customDrag.lbl) {
          const r = target.getBoundingClientRect();
          customDrag.after = e.clientY >= r.top + r.height / 2;
          target.classList.add(customDrag.after ? 'trk-drop-after' : 'trk-drop-before');
          customDrag.target = target;
        } else customDrag.target = null;
        if (e.cancelable) e.preventDefault();
      }, true);
      const cancelCustomDrag = () => {
        if (!customDrag) return;
        customDrag = null;
        st.gutterEl.querySelectorAll('.lane-label').forEach((l) => l.classList.remove('trk-drop-before', 'trk-drop-after'));
      };
      window.addEventListener('pointercancel', cancelCustomDrag);
      window.addEventListener('blur',()=>{
        cancelTimelineDrag();cancelCustomDrag();endPan();clearDropHint();
      });
      window.addEventListener('keydown', (e) => {
        if (e.key !== 'Escape') return;
        if (st.dragging) { e.preventDefault(); e.stopPropagation(); cancelTimelineDrag(); }
        else if (customDrag) { e.preventDefault(); e.stopPropagation(); cancelCustomDrag(); }
      }, true);
      window.addEventListener('pointerup', async () => {
        const d = customDrag; customDrag = null;
        if (!d) return;
        st.gutterEl.querySelectorAll('.lane-label').forEach((l) => l.classList.remove('trk-drop-before', 'trk-drop-after'));
        if (!d.moved || !d.target) return;
        const cur = TrackState.customTracks().map((t) => t.n);
        const from = cur.indexOf(d.n);
        const tgtN = Number(d.target.dataset.customTrack);
        if (from < 0 || tgtN === d.n) return;
        cur.splice(from, 1);
        let to = cur.indexOf(tgtN);
        if (to < 0) to = cur.length - 1;
        if (d.after) to += 1;
        cur.splice(Math.max(0, Math.min(cur.length, to)), 0, d.n);
        await TrackState.reorderCustom(cur);
      });
      st.scrollEl.addEventListener('wheel', (e) => {
        // Ctrl / ⌘ + 滚轮 = 缩放；普通滚轮 = 横移（Shift 加速 3×）
        if (e.ctrlKey || e.metaKey) { e.preventDefault(); setZoom(st.zoom * (e.deltaY > 0 ? .9 : 1/.9), e.clientX-st.scrollEl.getBoundingClientRect().left); return; }
        if ((e.shiftKey || st.scrollEl.scrollHeight <= st.scrollEl.clientHeight) && Math.abs(e.deltaY) > Math.abs(e.deltaX)) {
          e.preventDefault();
          st.scrollEl.scrollLeft += e.deltaY * (e.shiftKey ? 3 : 1);
        }
      }, { passive: false });

      window.addEventListener('resize', layoutChanged);
    }

    return { bind };
  }

  MW.Features.Timeline.createTimelineBind = createTimelineBind;
})();
