/* Layer: feature (stage)
 * Responsibility: Proofing context, static-frame skip bounds, main `draw()` loop, frame compositing (`paintFrame`), and lens filter strings.
 * Depends on: injected ctx from stage.js controller.
 * Exposes: MW.Features.Stage.createStagePipeline(ctx) -> { proofContext, proof, bubbleFullFrame, staticUntil, draw, beginComposite, paintFrame, lensFilterString }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStagePipeline(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, getAssets, H, LOOKS, StageDomain, W, clamp, drawGrid,
      drawSafe, drawScene, drawSubtitle, getDrag, invalidate, isDragging, layerAllowed, look,
      num, offline, paintVoid, previewStats, targetScale, updateBadges, curtainAt, drawCurtain,
      liveCues, makeCanvas, syncVideo, warmNext,
      applyChroma, aux, auxCanvas, bubblePlan, compositeTransition, drawChannels, drawFxShot, drawLens, getVideo, labelSpans, releaseVideos, stillLine, syncPostFxSize,
    } = ctx;

    function proofContext(dest, transparent){
      const target=dest.getContext('2d',{alpha:true});
      if(transparent&&target.getContextAttributes?.().alpha===false){
        throw Error('目标画布已关闭透明通道，请换用支持透明背景的画布');
      }
      return target;
    }
    function proof(dest,doc,timeline,t,withoutText=false,opts={}){
      const S=MW.S,saved={doc:S.doc,tl:S.tl,time:S.time,playing:S.playing,view:S.view},savedCtx=st.ctx,oldSeg=st.lastSeg,savedLayers=st.activeLayers,oldScale=st.renderScale;
      const previous={buf:st.buf,bctx:st.bctx,collecting:st.collecting,proofing:st.proofing,suppressText:st.suppressText,transparentMode:st.transparentMode};
      try{
        st.proofing=true;st.suppressText=withoutText;st.transparentMode=!!opts.transparent;
        st.collecting=null;
        st.activeLayers=opts.layers&&typeof opts.layers==='object'?opts.layers:null;
        Object.assign(S,{doc,tl:timeline,time:t,playing:offline,view:{...S.view,grid:false,safe:false,subtitles:false}});
        st.ctx=proofContext(dest,st.transparentMode);
        // The main editor uses an opaque backing store for fast playback.
        // Keep that buffer untouched when isolating a transparent layer.
        if(st.transparentMode&&st.bctx.getContextAttributes?.().alpha!==true){
          if(!st.alphaProofLayer)st.alphaProofLayer=makeCanvas(1,1).getContext('2d',{alpha:true});
          st.bctx=st.alphaProofLayer;st.buf=st.bctx.canvas;
        }
        return draw(t);
      }finally{
        ({buf:st.buf,bctx:st.bctx,collecting:st.collecting,proofing:st.proofing,suppressText:st.suppressText,transparentMode:st.transparentMode}=previous);
        st.ctx=savedCtx;st.renderScale=oldScale;st.lastSeg=oldSeg;st.activeLayers=savedLayers;Object.assign(S,saved);
      }
    }
    // 右键预览要看到整句：算出这句气泡的文字全部露出来的最早帧。
    // 逐字 / 逐行按「每字帧数」累加，全部显示等效果帧；排版行数取真实的 bubblePlan，量不了时退回字数。
    let measureCtx = null;
    function bubbleFullFrame(b, seg) {
      const start = b.startFrame ?? seg.stmtStart ?? seg.start;
      const effect = b.effect || '';
      if (!(effect === 'all' || effect.startsWith('w2w') || effect === 'l2l')) return start;
      const eFrames = b.effectFrames == null ? 5 : Math.max(0, Number(b.effectFrames) || 0);
      const step = Math.max(1, eFrames || 5);
      // Echo：effect='all' 是在 eFrames 帧后整句显示，不是逐字；只有 w2w/l2l 才按字数/行数累加。
      if (effect === 'all') return start + eFrames;
      let shown = 0;
      if (!measureCtx) measureCtx = makeCanvas(W, H).getContext('2d');
      try {
        const lines = bubblePlan(measureCtx, b).lines;
        shown = effect === 'l2l' ? lines.length : lines.reduce((n, l) => n + l.chars.length, 0);
      } catch (err) {
        shown = effect === 'l2l' ? String(b.text || '').split('\n').length : Array.from(MW.plain(b.text || '')).length;
      }
      return start + (b.effectDelay || 0) + Math.max(1, shown) * step;
    }
    // 只在以下条件都成立时才沿用像素。时间仍逐帧推进；动画、镜头、演出、
    // 动图、转场或依赖未知时绝不猜测。逐字/逐行只沿用至下一个显字边界。
    function staticUntil(frame, seg, t) {
      const tl = MW.S.tl;
      const hasVisualSegCue = !!(seg.cues && seg.cues.some((idx) => {
        const c = tl?.cues?.[idx];
        return c && c.kind !== 'audio';
      }));
      if (!frame || frame.rig || frame.replay.length || isDragging() || MW.S.view.subtitles || MW.DialogDesign?.current()
          || MW.Rig?.get(seg.line) || hasVisualSegCue || seg.amCross || seg.bbCross
          || seg.placementAm?.length || seg.placementBb?.length || seg.transition?.frames > 0
          || seg.amTransition?.frames > 0 || seg.bbTransition?.frames > 0) return t;
      const sc = seg.scene, cam = sc.camera || {}, lens = sc.lens || {};
      if (sc.title || sc.shake || sc.flash || sc.glitch || sc.dice || sc.props?.length || Object.keys(sc.hp || {}).length
          || Object.values(sc.weather || {}).some(Boolean) || cam.shake || cam.pulse || cam.handheld
          || lens.film || lens.scan || lens.speed || lens.godray) return t;
      const isStatic = (key) => {
        if (!key) return true;
        if (offline && getAssets()?.isStaticImage) return getAssets().isStaticImage(key);
        return MW.isBuiltinMedia(key) || /\.(?:jpe?g|bmp)$/i.test(key) || /^(?:bai|hei)(?:-[a-z]+)?$/.test(key);
      };
      const bg = sc.background?.key || '';
      if (sc.background && !/^(?:bg:)?(?:black|white|greenscreen|notetext|empty|transparent|none|na|street|hall)$/i.test(bg)
          && !isStatic(bg)) return t;
      // 离线出片会通过 Range 探测 PNG/WebP 文件头（acTL/VP8X），仅在确认为静态图时复用。
      const movable = key => key && !isStatic(key);
      for (const sp of sc.sprites || []) {
        if (sp.interactive || sp.slide || sp.spriteMeta || sp.curvePath || movable(sp.portrait)
            || sp.layers?.some(l => movable(l.portrait))) return t;
      }
      let until = seg.end;
      if (tl?.cues?.length) {
        for (const c of tl.cues) {
          if (!c || c.kind === 'audio') continue;
          const cs = c.start || 0, ce = cs + (c.frames || 0);
          if (cs <= t && ce > t) return t;
          if (cs > t && cs < until) until = cs;
        }
      }
      for (const b of frame.bubbles) {
        if (b.curvePath || b.chatHistory != null || b.mainHpStyle || movable(b.image) || b.headers?.some(h => h.hpStyle)
            || Object.values(b.glyphs || {}).some(movable)) return t;
        const start = b.startFrame ?? seg.stmtStart ?? seg.start, ef = b.effectFrames ?? 5;
        if (t < start) { until = Math.min(until, start); continue; }
        if (b.effect === 'all') {
          if (t < start + ef) until = Math.min(until, start + ef);
        } else if (b.effect?.startsWith('w2w') || b.effect === 'l2l') {
          const first = start + (b.effect === 'l2l' ? 0 : b.effectDelay || 0), step = Math.max(1, ef || 5);
          const index = Math.floor((t - first) / step);
          until = Math.min(until, first + Math.max(0, index + 1) * step);
        } else if (b.effect) return t;
      }
      return until;
    }

    // 不在可见画布上逐层清空和拼图。素材未就绪不发布、不切覆盖层，只等当下
    // 所需资源通知主循环重算最新帧。校样、截图、离线影片仍走原输出管线。
    function draw(t = MW.S.time, playback = false) {
      if (!st.ctx) return;
      if (st.proofing) return paintFrame(t);
      const preview = !offline && !st.forceFullRes;
      const activeDrag = getDrag();
      // 暂停态同帧同输入复用：显式 invalidate 会清掉 lastPausedKey；切模式/重复 seek 同一时刻不重复画整幅舞台
      const staticKey = preview ? [t, MW.S.tl, MW.S.selection.line, MW.S.view.subtitles?1:0, MW.S.view.grid?1:0, MW.S.view.safe?1:0, MW.S.ui.cleanPreview?1:0, MW.S.view.zoom||1, st.transparentMode?1:0, st.canvas.width, st.canvas.height].join('|') : '';
      if (!playback && preview && !activeDrag && st.lastPausedKey && st.lastPausedKey === staticKey) {
        updateBadges(st.lastSeg, t, false);
        return true;
      }
      const reuse = preview && playback && MW.S.playing && !activeDrag;
      if (reuse && st.still && t >= st.still.from && t < st.still.until && st.still.tl === MW.S.tl && st.still.seg === MW.segAt(t)) {
        previewStats.reused++;
        updateBadges(st.still.seg, t, false);
        return true;
      }
      st.still = null;
      const visible = st.ctx, deps = { images: new Set(), wait: Infinity, stalled: false, buffered: false };
      if (preview) st.collecting = deps;
      let result;
      // 拖动坐标只在本次同步绘制内临时投影，不污染编译缓存和下一版增量的基线。
      const moving = preview && activeDrag?.kind === 'move' && activeDrag.moved ? activeDrag.targets : [];
      try {
        for (const m of moving) { m.source.x = m.finalX; m.source.y = m.finalY; }
        result = paintFrame(t);
      } finally {
        for (const m of moving) { m.source.x = m.originX; m.source.y = m.originY; }
        st.collecting = null; st.ctx = visible;
      }
      const { seg, frame } = result;
      if (preview) {
        clearTimeout(st.retryTimer);
        st.visibleImages = deps.images;
        if (deps.wait !== Infinity) {
          previewStats.held++;
          st.retryTimer = setTimeout(invalidate, Math.ceil(deps.wait) + 1);
          return false;
        }
        if (deps.buffered) {
          const back = st.staging.canvas;
          if (st.canvas.width !== back.width || st.canvas.height !== back.height) { st.canvas.width = back.width; st.canvas.height = back.height; }
          visible.save(); visible.setTransform(1, 0, 0, 1, 0, 0);
          visible.globalCompositeOperation = 'copy'; visible.drawImage(back, 0, 0); visible.restore();
        }
        previewStats.painted++;
        if (reuse && !deps.stalled) {
          const until = staticUntil(frame, seg, t);
          if (until > t) st.still = {tl: MW.S.tl, seg, from:t, until};
        }
        if (seg !== st.lastSeg) warmNext(seg);
      }
      st.rigView = frame; st.lastSeg = seg;
      st.lastPausedKey = (preview && !playback) ? staticKey : '';
      updateBadges(seg, t);
      MW.StagePro?.render?.(frame, seg);
      MW.emit('stage-drawn', t);
      return true;
    }

    // drawScene 已在独立 buf/abuf 上画完。只有合成后段还可能取新素材时，才需要第二张背板。
    // 最后一步为同步 Canvas 操作，连画布尺寸也延迟到依赖齐全后再切换，避免缩放时黑一帧。
    function beginComposite(rw, rh, isTransparent, lateAssets) {
      if (st.collecting && lateAssets) {
        if (!st.staging) st.staging = makeCanvas(1, 1).getContext('2d', {alpha: !!MW.S.movieAlpha});
        st.ctx = st.staging; st.collecting.buffered = true;
      }
      const dest = st.ctx.canvas;
      if (!st.proofing && (dest.width !== rw || dest.height !== rh)) { dest.width = rw; dest.height = rh; }
      st.ctx.save();
      st.ctx.setTransform(rw / W, 0, 0, rw / W, 0, 0);
      if (isTransparent || !layerAllowed('bg')) st.ctx.clearRect(0, 0, W, H);
      else { st.ctx.fillStyle = '#000000'; st.ctx.fillRect(0, 0, W, H); }
    }

    function paintFrame(t) {
      const S = MW.S;
      const isTransparent = st.transparentMode && st.proofing;
      const destCanvas = st.ctx.canvas;
      let rw, rh;
      if (st.proofing && destCanvas) {
        rw = destCanvas.width || W; rh = destCanvas.height || H;
      } else {
        const sc = targetScale();
        rw = Math.round(W * sc); rh = Math.round(H * sc);
      }
      const rScale = rw / W;
      st.renderScale = rScale;
      if (st.buf.width !== rw || st.buf.height !== rh) { st.buf.width = rw; st.buf.height = rh; }
      syncPostFxSize(rw, rh);
      const seg = MW.segAt(t);
      if (!seg || !S.tl) {
        beginComposite(rw, rh, isTransparent, false);
        if (!isTransparent) {
          const pal = look();
          paintVoid(st.ctx, t, pal, '');
          st.ctx.font = '500 44px "Songti SC",serif'; st.ctx.fillStyle = 'rgba(237,231,218,.5)'; st.ctx.textAlign = 'center';
          st.ctx.fillText('舞台就绪', W / 2, H / 2 - 10);
          st.ctx.font = '400 18px "PingFang SC",sans-serif'; st.ctx.fillStyle = 'rgba(237,231,218,.28)';
          st.ctx.fillText('在下方写第一句台词，画面会立刻出现', W / 2, H / 2 + 36);
        }
        st.ctx.restore();
        releaseVideos();
        return { seg: null, frame: null };
      }
      const pal = LOOKS[seg.scene.style] || look();
      const scene = seg.scene;
      const live = liveCues(seg, t);

      const tr = seg.transition;
      const transStart = seg.transStart ?? seg.start;
      // Echo Formulas 把 method_dur 帧采样为 dur 个端点（含 0 与 1），分母用 frames-1。
      const transP = !stillLine(seg,t) && tr && tr.frames > 0 ? clamp((t - transStart) / Math.max(1, tr.frames - 1), 0, 1) : 1;
      const fromSeg = seg.transFrom != null ? S.tl.segments[seg.transFrom] : (S.tl.segments[seg.index - 1] || null);
      // 摸工坊的 22 种转场：出发画面和到达画面各画一张，再按转场方式合成
      const fancy = tr && tr.effect && transP < 1 && fromSeg && fromSeg.scene;

      st.bctx.save();
      st.bctx.setTransform(rScale, 0, 0, rScale, 0, 0);
      if (isTransparent || !layerAllowed('bg')) st.bctx.clearRect(0, 0, W, H);
      else { st.bctx.fillStyle = '#000000'; st.bctx.fillRect(0, 0, W, H); }
      const frame=drawScene(st.bctx, scene, seg, t, pal, fancy ? null : (fromSeg ? fromSeg.scene : null), fromSeg, transP, { live, transparent: isTransparent });
      st.bctx.restore();
      let fancyBuf = null;
      if (fancy) {
        const ax = auxCanvas();
        fancyBuf = ax.abuf;
        ax.actx.save();
        ax.actx.setTransform(rScale, 0, 0, rScale, 0, 0);
        if (isTransparent || !layerAllowed('bg')) ax.actx.clearRect(0, 0, W, H);
        else { ax.actx.fillStyle = '#000000'; ax.actx.fillRect(0, 0, W, H); }
        drawScene(ax.actx, fromSeg.scene, fromSeg, t, pal, null, null, 1, { transparent: isTransparent });
        ax.actx.restore();
      }

      const dialogueStyle=MW.DialogDesign?.current();
      const lateAssets = st.collecting && (live.length || frame.plans.size || scene.lens?.mask || dialogueStyle ||
        (S.view.subtitles && seg.dialogue?.text && labelSpans(seg.dialogue.text).some(s=>s.icon)));
      if (st.collecting && st.collecting.wait !== Infinity && !lateAssets) {
        releaseVideos();
        return { seg, frame };
      }
      beginComposite(rw, rh, isTransparent, lateAssets);
      // 合成 + 调色 + 滤镜（色差排在最前面：先错开通道，再叠颗粒、泛光这些）
      const caAmt = num((scene.lens || {}).ca, 0);
      let base = st.buf;
      if (!fancy && caAmt > .01) base = applyChroma(st.buf, caAmt * 5, rScale);
      st.ctx.save();
      st.ctx.filter = lensFilterString(scene);
      const beat=frame.beat;
      if (beat !== 1) { st.ctx.translate(W / 2, H / 2); st.ctx.scale(beat, beat); st.ctx.translate(-W / 2, -H / 2); }
      if (fancy) compositeTransition(st.ctx, fancyBuf, st.buf, tr, transP, t);
      else st.ctx.drawImage(base, 0, 0, W, H);
      st.ctx.filter = 'none';
      st.ctx.restore();

      // 急推模糊：把画面一层层往外放大叠出拖影；色彩抖动：红蓝瞬间错开
      for (const { c, p } of live) {
        if (c.kind !== 'fx') continue;
        const k = c.params.preset, s = num(c.params.strength, .6);
        if (k === 'zoomblur') {
          st.ctx.save(); st.ctx.globalAlpha = s * (1 - p) * .5;
          for (let i = 1; i <= 6; i++) {
            const sc = 1 + i * .03 * s * (1 - p);
            st.ctx.setTransform(rScale * sc, 0, 0, rScale * sc, W / 2 * (1 - sc) * rScale, H / 2 * (1 - sc) * rScale);
            st.ctx.drawImage(st.buf, 0, 0, W, H);
          }
          st.ctx.restore();
        } else if (k === 'rgb') {
          aux();
          st.ctx.save(); st.ctx.globalAlpha = 1 - p; drawChannels(st.ctx, st.buf, s * 26 * (1 - p)); st.ctx.restore();
        }
      }

      if(layerAllowed('fx')) drawLens(st.ctx, scene, t, seg, st.buf);
      for (const cu of live) if (cu.c.kind === 'fx' && layerAllowed('fx')) drawFxShot(st.ctx, cu.c, cu.p, cu.lt, t, scene);

      if(!st.suppressText&&dialogueStyle&&seg.dialogue&&layerAllowed('bb')){
        const ms=stillLine(seg,t)?Infinity:(t-(seg.stmtStart??seg.start))*1000/Math.max(1,S.tl.fps);
        MW.DialogDesign.paint(st.ctx,dialogueStyle,seg.dialogue,ms);
      }
      // 幕布盖在画面最上面（字幕除外）
      if(layerAllowed('fx')) drawCurtain(st.ctx, curtainAt(scene, live));

      if(layerAllowed('fx')) for(const [item,plan] of frame.plans)MW.SceneEngine.playCue(st.ctx,item,S.playing,plan);
      for(const {c,lt} of live){
        if(c.id==='global.music'&&!offline)syncVideo(getVideo(c.params.src,'作品'+c.line),c,lt,S.playing);
        if(c.id==='global.subtitle'&&!st.suppressText&&layerAllowed('subtitle')){
          st.ctx.save();st.ctx.font='bold 44px "Microsoft YaHei",sans-serif';st.ctx.textAlign='center';st.ctx.lineWidth=7;st.ctx.strokeStyle='#111';st.ctx.fillStyle='#fff';
          st.ctx.strokeText(c.params.text,W/2,H-115,W-120);st.ctx.fillText(c.params.text,W/2,H-115,W-120);st.ctx.restore();
        }
      }
      // 字幕烧录
      if (!st.suppressText && layerAllowed('subtitle') && S.view.subtitles && seg.dialogue && seg.dialogue.text) {
        drawSubtitle(st.ctx, seg, t, pal);
      }
      // 构图辅助
      if (!S.ui.cleanPreview && S.view.grid) drawGrid(st.ctx);
      if (!S.ui.cleanPreview && S.view.safe) drawSafe(st.ctx);
      st.ctx.restore();
      releaseVideos();
      return { seg, frame };
    }

    function lensFilterString(scene) {
      return StageDomain.lensFilterString(scene);
    }



    return { proofContext, proof, bubbleFullFrame, staticUntil, draw, beginComposite, paintFrame, lensFilterString };
  }

  MW.Features.Stage.createStagePipeline = createStagePipeline;
})();
