/* 摸工坊 · 舞台渲染（Canvas 2D）
   目标：预览与出片共用同一份场景数据；所有绘制都在 1920×1080 逻辑坐标里完成。 */
(function () {
  'use strict';
  const MW = window.MW;
  const { clamp, esc, fmtTime } = MW;

  const W = 1920, H = 1080;
  /* 纯公式/纯绘制能力由 domain/stage-math.js 与 features/stage/* 提供，stage.js 只负责状态、时序与合成。 */
  const StageDomain = MW.StageDomain;
  const { seeded, smooth, num, mod } = StageDomain;
  const { paintStreet, paintHall, paintStudy, paintWindow, paintVoid, drawWeather } =
    MW.Features.Stage.createBackgroundPainters({ width: W, height: H, seeded });
  const { bubblePath } = MW.Features.Stage.createBubbleGeometry({ width: W });
  // 蒙版/透明导出图层过滤：null = 全部绘制；组级键 bg/am/ams/bb/bbs/subtitle/fx，
  // 逐槽位键 am1..am10 / ams1..ams8 / bbs1..bbs8；值为 false 时不画。
  let activeLayers = null;
  const layerAllowed = (key) => !activeLayers || activeLayers[key] !== false;
  const layerSlotKey = (layer) => {
    const s = String(layer || '').trim();
    if (!s || s === 'Bb') return '';
    if (s === 'AmS') return 'ams1';
    if (s === 'BbS') return 'bbs1';
    return s.toLowerCase();
  };
  const layerAllowedFor = (group, layer) => {
    if (!layerAllowed(group)) return false;
    if (!activeLayers) return true;
    const key = layerSlotKey(layer);
    return !key || activeLayers[key] !== false;
  };
  // 内核真值：立绘槽位 Am1…Am10 / AmS1…AmS8，气泡 Bb / BbS1…BbS8；旧编译产物按 persistent/slot 回退。
  const spriteLayer = (sp) => (MW.EchoOrder?.spriteLayer ? MW.EchoOrder.spriteLayer(sp)
    : (String(sp && sp.layer || '').trim() || (sp && sp.persistent ? 'AmS' + ((Number(sp && sp.slot) || 0) + 1) : 'Am' + ((Number(sp && sp.slot) || 0) + 1))));
  const bubbleLayer = (b) => (MW.EchoOrder?.bubbleLayer ? MW.EchoOrder.bubbleLayer(b)
    : (String(b && b.layer || '').trim() || (b && b.persistent ? 'BbS' + ((Number(b && b.slot) || 0) + 1) : 'Bb')));
  const isActorLayer = (k) => (MW.EchoOrder?.isActorLayer ? MW.EchoOrder.isActorLayer(k)
    : /^Am(?:[1-9]|10|S[1-8]?)$/.test(String(k || '')));
  const isPersistentActor = (k) => (MW.EchoOrder?.isPersistentActor ? MW.EchoOrder.isPersistentActor(k)
    : /^AmS[1-8]?$/.test(String(k || '')));
  let canvas, ctx, buf, bctx, shell, frameEl;
  let dirty = true;
  let lastPausedKey = '';
  let forceFullRes = false, renderScale = 1;
  const targetScale = () => (offline || forceFullRes || MW.S.view?.quality === 'full') ? 1 : 0.5;
  const offline = !!document.getElementById('mwMovie');
  let lastSeg = null, lastLine = -1;
  let rigView = null;
  let staging = null, still = null, collecting = null, retryTimer = 0, warmTimer = 0;
  let visibleImages = new Set();
  const previewStats = { painted: 0, reused: 0, held: 0, reusedBackgrounds: 0 };
  const invalidate = () => { still = null; lastPausedKey = ''; dirty = true; };
  /* GIF 立绘/背景：像 Spine 一样按项目全局帧取帧，跨句连续，不因下一句从头播放。 */
  const Gif = MW.Features?.Stage?.createGifFrames
    ? MW.Features.Stage.createGifFrames({
        assetURL: MW.assetURL,
        onReady: (url) => { invalidate(); MW.emit?.('asset-loaded', url); },
      })
    : null;


  function curveOffsetAt(obj, t) {
    const cp = obj?.curvePath;
    if (!cp || !Array.isArray(cp.points) || !cp.points.length) return null;
    const idx = clamp(Math.floor(t - (cp.startFrame || 0)), 0, cp.points.length - 1);
    return cp.points[idx];
  }

  const LOOKS = {
    ink:   { sky: ['#0a121c', '#1a232e'], ink: '#e9e3d6', dim: '#5e6b76', accent: '#7fb3d5', warm: '#e4b45f', paper: '#d9d4c7', bars: 0, grain: .18, mono: true },
    noir:  { sky: ['#070b0d', '#11191c'], ink: '#ded9cd', dim: '#525d60', accent: '#e3b35b', warm: '#c9954a', paper: '#c9c4b7', bars: 96, grain: .26, mono: true },
    dawn:  { sky: ['#1b1a22', '#3a3030'], ink: '#f2e8d8', dim: '#7b6d65', accent: '#c97b4a', warm: '#e8b07a', paper: '#efe2cd', bars: 0, grain: .12, mono: false },
    neon:  { sky: ['#0a0714', '#1b0f24'], ink: '#eae3ef', dim: '#5d4d6c', accent: '#e2559a', warm: '#57c9c3', paper: '#ded6e2', bars: 0, grain: .2, mono: false },
    paper: { sky: ['#16130f', '#2a241c'], ink: '#efe6d6', dim: '#7d7161', accent: '#b08968', warm: '#d9b26a', paper: '#e7ddc9', bars: 0, grain: .3, mono: false },
    mono:  { sky: ['#0a0b0d', '#15171a'], ink: '#f4f1e9', dim: '#5f6368', accent: '#8fd1c4', warm: '#e4b45f', paper: '#e9e6de', bars: 0, grain: .06, mono: true },
  };
  const look = () => LOOKS[(MW.S.doc && MW.S.doc.meta.look) || 'ink'] || LOOKS.ink;

  function makeCanvas(w, h) { const c = document.createElement('canvas'); c.width = w; c.height = h; return c; }

  /* ---------------- 初始化 / 尺寸 ---------------- */
  function init() {
    canvas = MW.$('#stageCanvas');
    const alphaOpt = !!MW.S?.movieAlpha;
    ctx = canvas.getContext('2d', { alpha: alphaOpt });
    shell = MW.$('#stageShell');
    frameEl = MW.$('#stageFrame');
    buf = makeCanvas(Math.round(W * targetScale()), Math.round(H * targetScale()));
    bctx = buf.getContext('2d', { alpha: alphaOpt });
    new ResizeObserver(() => resize()).observe(frameEl);
    resize();
    bindStage(); // feature/stage/stage-interaction.js
    MW.on('tick', () => { dirty = true; });
    let lastPlayingFlag = !!MW.S.playing;
    MW.on('playing', () => {
      // pause() 每次切模式都会发 playing；播放布尔值没翻转就不重画舞台像素
      const p = !!MW.S.playing;
      if (p !== lastPlayingFlag) { lastPlayingFlag = p; invalidate(); }
    });
    MW.on('compiled', change => {
      invalidate();
      if (change?.kind !== 'text' && change?.kind !== 'appearance' && change?.kind !== 'same') prepareVideos();
    });
    MW.on('view', resize);
    MW.on('selection', invalidate);
    MW.on('project', resetPreview);
    MW.on('asset-loaded',url=>{if(typeof url==='string'&&(url.includes('mwspine_')||url.includes('mwl2d_')))invalidate();});
    document.fonts?.addEventListener?.('loadingdone', resetType);
    document.fonts?.ready.then(resetType);
    // 首次预载立绘
    setTimeout(preload, 300);
  }

  let lastFitW = -1, lastFitH = -1, lastZoomText = '', lastFitText = '';
  function resize() {
    if (!frameEl || !shell) return;
    const fw = frameEl.clientWidth, fh = frameEl.clientHeight;
    if (fw <= 0 || fh <= 0) return;
    const pad = MW.S.view.full ? 0 : 4;
    const zoom = MW.S.view.zoom || 1;
    const fitted=MW.Coordinates.fit(Math.max(0,fw-pad*2),Math.max(0,fh-pad*2),W,H,MW.S.ui.cleanPreview?1:(MW.S.view.zoom??1));
    const sizeChanged = fitted.width !== lastFitW || fitted.height !== lastFitH;
    if (sizeChanged) {
      lastFitW = fitted.width; lastFitH = fitted.height;
      shell.style.width = fitted.width + 'px';
      shell.style.height = fitted.height + 'px';
    }
    applyShellTransform();
    const zText = Math.round(zoom * 100) + '%';
    if (zText !== lastZoomText) {
      lastZoomText = zText;
      const z = MW.$('#stageZoom'); if (z) z.textContent = zText;
    }
    const fitText = zoom === 1 ? '适应' : `${zText} · 适应`;
    if (fitText !== lastFitText) {
      lastFitText = fitText;
      const fit = MW.$('#fitChip');
      if (fit) {
        fit.textContent = fitText;
        fit.title = zoom > 1 ? '局部放大中，点击显示完整画面' : '适应窗口，显示完整画面';
      }
    }
    if (sizeChanged) invalidate();
  }

  function resetPreview() {
    clearTimeout(retryTimer); clearTimeout(warmTimer);
    rigView = lastSeg = null;
    resetInteraction();
    resetVideos();
    resetFonts(); visibleImages.clear();
    resetAssets();
    Gif?.reset?.();
    resetFrames();
    resetType();
    // 不能把上一部作品的最后一帧带到新工程里。
    if (!offline && canvas) ctx.clearRect(0, 0, canvas.width, canvas.height);
  }

  // 当前画面提交后再预取临近两段。只预热少数直用图，不展开整本素材库。
  function warmNext(seg) {
    clearTimeout(warmTimer);
    if (!seg || offline) return;
    warmTimer = setTimeout(() => {
      if (lastSeg !== seg || imageCacheSize() >= 96) return;
      const tl = MW.S.tl;
      const segs = tl?.segments || [];
      const fps = tl?.fps || 30;
      const keys = new Set();
      // 命令段（切背景/放气泡）常常连续多个 0 帧段，不能只看后面 2 个段索引；
      // 按时间向前看约 6 秒（最多 16 个段），把下一个场景的背景/立绘/气泡图提前加载并解码，
      // 切背景/换气泡时就不会因为现解码大图而停帧再“刷新”。
      const horizon = (seg.end || seg.start || 0) + fps * 6;
      let scanned = 0;
      for (let i = (seg.index || 0) + 1; i < segs.length && scanned < 16; i++) {
        const next = segs[i];
        if (!next) continue;
        if (next.start != null && next.start > horizon) break;
        scanned++;
        const sc = next.scene || {}, bg = sc.background?.key;
        if (bg && (MW.isFilePath(bg) || /\.(png|jpe?g|webp|gif|bmp)$/i.test(bg))) keys.add(bg);
        for (const sp of sc.sprites || []) {
          if (sp.portrait) keys.add(sp.portrait);
          if (sp.spriteMeta) {
            if (sp.spriteMeta.eye) keys.add(sp.spriteMeta.eye);
            if (sp.spriteMeta.mouth) keys.add(sp.spriteMeta.mouth);
          }
          for (const l of sp.layers || []) if (l.portrait) keys.add(l.portrait);
        }
        for (const b of sc.bubbles || []) {
          if (b.image) keys.add(b.image);
          Object.values(b.glyphs || {}).slice(0, 4).forEach((g) => keys.add(g));
        }
      }
      Array.from(keys).slice(0, 16).forEach(preloadAsset);
    }, 0);
  }

  /* ---------------- 素材加载 ---------------- */
  /* ---------------- 字体、度量与富文本排版（实现见 features/stage/stage-type.js） ---------------- */
  const StageType = MW.Features.Stage.createStageType({
    MW, clamp,
    requireAsset: (...a) => requireAsset(...a),
    portraitImg: (...a) => portraitImg(...a),
    clearFontCenters: () => clearFontCenters(),
    resetBackdrop: () => resetBackdrop(),
    invalidate: () => invalidate(),
  });
  const {
    FONT_STACK, customFontFamily, fontOf, baselineOffset, bubbleFontHeight,
    resetType, resetFonts, labelSpans, layoutText, drawRichChars, defaultMetricsLoading,
  } = StageType;

  /* ---------------- 气泡绘制、转场透明度与排版计划（实现见 features/stage/stage-bubbles.js） ---------------- */
  const StageBubbles = MW.Features.Stage.createStageBubbles({
    MW, W, clamp, num, seeded, bubblePath,
    getProofing: () => proofing,
    getOffline: () => offline,
    getRenderScale: () => renderScale,
    getTransparentMode: () => transparentMode,
    customFontFamily, baselineOffset, labelSpans, layoutText, drawRichChars,
    drawDynamicNineSlice: (...a) => BubbleDynamic.drawDynamicNineSlice(...a),
    dynamicBubbleMetrics: (...a) => dynamicBubbleMetrics(...a),
    dynamicHeaderMetrics: (...a) => dynamicHeaderMetrics(...a),
    drawHpLabel: (...a) => drawHpLabel(...a),
    drawChatWindow: (...a) => drawChatWindow(...a),
    curveOffsetAt: (...a) => curveOffsetAt(...a),
    liveCues: (...a) => liveCues(...a),
    gifFrame: (...a) => gifFrame(...a),
    getImage: (...a) => getImage(...a),
    readyImg: (...a) => readyImg(...a),
  });
  const {
    drawDynamicNineSlice, stillLine,
    hasSeparateDialogTransitions, dialogLayerTransition, transitionAlphaAt,
    placementAlphaFor, crossBlendFactors,
    visibleBubbles, echoWrapModeOf, bubblePlan, headerBubble, drawBubble,
    clearFontCenters,
  } = StageBubbles;


  /* ---------------- 骰子 / 血量 / 标题 / 道具 ---------------- */
  // 画面可能在同一个检定期间被并行轨切成多段。动画只依赖事件自身的时钟。

  /* ---------------- 演出：按内核编译好的结果来画 ----------------
     内核已经算好「每句指令的起止时间、此刻有哪些演出事件（cues）、各走到百分之几」，
     这里不做任何效果判断，只把正在进行的演出事件画出来。
     以后重写前端，照着同一份编译结果画就行，效果逻辑不用重写。 */
  const ease=(name,p)=>MW.Rules.ease(name,p);
  const NO_CUES = [];


  /** 统一动作语法的主数值对：参数里同时有 key 与 keyTo 时按事件进度线性/缓动插值。 */
  const stageState = {
    get activeLayers() { return activeLayers; }, set activeLayers(v) { activeLayers = v; },
    get alphaProofLayer() { return alphaProofLayer; }, set alphaProofLayer(v) { alphaProofLayer = v; },
    get bctx() { return bctx; }, set bctx(v) { bctx = v; },
    get buf() { return buf; }, set buf(v) { buf = v; },
    get canvas() { return canvas; }, set canvas(v) { canvas = v; },
    get collecting() { return collecting; }, set collecting(v) { collecting = v; },
    get ctx() { return ctx; }, set ctx(v) { ctx = v; },
    get forceFullRes() { return forceFullRes; }, set forceFullRes(v) { forceFullRes = v; },
    get lastPausedKey() { return lastPausedKey; }, set lastPausedKey(v) { lastPausedKey = v; },
    get lastSeg() { return lastSeg; }, set lastSeg(v) { lastSeg = v; },
    get proofing() { return proofing; }, set proofing(v) { proofing = v; },
    get renderScale() { return renderScale; }, set renderScale(v) { renderScale = v; },
    get retryTimer() { return retryTimer; }, set retryTimer(v) { retryTimer = v; },
    get rigView() { return rigView; }, set rigView(v) { rigView = v; },
    get staging() { return staging; }, set staging(v) { staging = v; },
    get still() { return still; }, set still(v) { still = v; },
    get suppressText() { return suppressText; }, set suppressText(v) { suppressText = v; },
    get transparentMode() { return transparentMode; }, set transparentMode(v) { transparentMode = v; },
    get visibleImages() { return visibleImages; }, set visibleImages(v) { visibleImages = v; },
  };
  const { interpCue, liveCues, cameraAt, curtainAt, drawCurtain } = MW.Features.Stage.createStageCurtain({
    MW,
    H,
    NO_CUES,
    W,
    clamp,
    ease,
    num,
  });
  const { syncVideo, morphKeyAlpha, videoLayer, imageLayer, frameAt, paintMattes } = MW.Features.Stage.createStageLayers({
    MW,
    H,
    getSound: () => Sound,
    StageDomain,
    W,
    clamp,
    keyedVideo: (...a) => keyedVideo(...a),
    num,
    offline,
    cameraAt: (...a) => cameraAt(...a),
    liveCues: (...a) => liveCues(...a),
    drawVideoSource: (...a) => drawVideoSource(...a),
    getImage: (...a) => getImage(...a),
    getVideo: (...a) => getVideo(...a),
    keepFrame: (...a) => keepFrame(...a),
    loadVideoFrame: (...a) => loadVideoFrame(...a),
    markFrameVideoUsed: (...a) => markFrameVideoUsed(...a),
    markVideoUsed: (...a) => markVideoUsed(...a),
    portraitImg: (...a) => portraitImg(...a),
    trackVideo: (...a) => trackVideo(...a),
    videoFrameCfg: (...a) => videoFrameCfg(...a),
    videoFramePos: (...a) => videoFramePos(...a),
    videoFrameRec: (...a) => videoFrameRec(...a),
    videoURL: (...a) => videoURL(...a),
    visibleBubbles: (...a) => visibleBubbles(...a),
  });
  const { proofContext, proof, bubbleFullFrame, staticUntil, draw, beginComposite, paintFrame, lensFilterString } = MW.Features.Stage.createStagePipeline({
    MW,
    st: stageState,
    getAssets: () => Assets,
    H,
    LOOKS,
    StageDomain,
    W,
    clamp,
    drawGrid: (...a) => drawGrid(...a),
    drawSafe: (...a) => drawSafe(...a),
    drawScene: (...a) => drawScene(...a),
    drawSubtitle: (...a) => drawSubtitle(...a),
    getDrag: (...a) => getDrag(...a),
    invalidate,
    isDragging: (...a) => isDragging(...a),
    layerAllowed,
    look,
    num,
    offline,
    paintVoid,
    previewStats,
    targetScale,
    updateBadges: (...a) => updateBadges(...a),
    curtainAt: (...a) => curtainAt(...a),
    drawCurtain: (...a) => drawCurtain(...a),
    liveCues: (...a) => liveCues(...a),
    makeCanvas: (...a) => makeCanvas(...a),
    syncVideo: (...a) => syncVideo(...a),
    warmNext: (...a) => warmNext(...a),
    applyChroma: (...a) => applyChroma(...a),
    aux: (...a) => aux(...a),
    auxCanvas: (...a) => auxCanvas(...a),
    bubblePlan: (...a) => bubblePlan(...a),
    compositeTransition: (...a) => compositeTransition(...a),
    drawChannels: (...a) => drawChannels(...a),
    drawFxShot: (...a) => drawFxShot(...a),
    drawLens: (...a) => drawLens(...a),
    getVideo: (...a) => getVideo(...a),
    labelSpans: (...a) => labelSpans(...a),
    releaseVideos: (...a) => releaseVideos(...a),
    stillLine: (...a) => stillLine(...a),
    syncPostFxSize: (...a) => syncPostFxSize(...a),
  });
  /* ---------------- 组合一帧（实现见 features/stage/stage-scene.js） ---------------- */
  const StageScene = MW.Features.Stage.createStageScene({
    MW, W, H, StageDomain, clamp, num,
    getProofing: () => proofing,
    getBctx: () => bctx,
    getSuppressText: () => suppressText,
    getDrag: () => getDrag(),
    liveCues, frameAt,
    hasSeparateDialogTransitions, dialogLayerTransition, crossBlendFactors,
    placementAlphaFor, stillLine, transitionAlphaAt,
    layerAllowed, layerAllowedFor, spriteLayer, bubbleLayer, isActorLayer, isPersistentActor,
    paintBg: (...a) => paintBg(...a),
    paintBlurredBackground: (...a) => paintBlurredBackground(...a),
    videoLayer, imageLayer,
    drawParticles: (...a) => drawParticles(...a),
    drawWeather,
    drawSprite: (...a) => drawSprite(...a),
    drawEmo: (...a) => drawEmo(...a),
    drawProp: (...a) => drawProp(...a),
    drawBubble,
    drawReplay: (...a) => drawReplay(...a),
    drawTitleFx: (...a) => drawTitleFx(...a),
    drawTitle: (...a) => drawTitle(...a),
    paintMattes,
  });
  const { drawScene } = StageScene;


  // 单帧校样：只在同步绘制期间借用舞台管线，不派发事件、切工程、保存或启动音频。
  let proofing=false,suppressText=false,transparentMode=false,alphaProofLayer=null;
  // The first getContext call fixes alpha for the lifetime of a canvas.
  // Ordinary proofs paint an opaque backdrop, so both modes can share a target.
  /* ---------------- 缩略图 ---------------- */
  function renderThumb(seg, w = 160, h = 90) {
    if (!seg) return null;
    const thumb=makeCanvas(w,h);
    return MW.Stage.renderFrame(thumb,Math.max(seg.start,seg.end-1)) ? thumb : null;
  }

  /* ---------------- 交互：坐标选择 / 多选 / 吸附 / 锁定保护 ---------------- */
  function stagePoint(e) {
    const r = canvas.getBoundingClientRect();
    const p=MW.Coordinates.fromClient(r,e.clientX,e.clientY,W,H)||[0,0];
    return { x:p[0], y:p[1], rect:r };
  }
  function hitTest(x, y) {
    const seg = MW.segAt(MW.S.time);
    if (!seg) return null;
    const view=rigView?.seg===seg&&rigView.t===MW.S.time?rigView:frameAt(seg,MW.S.time);
    for (const b of [...view.bubbles].reverse()) {
      if (x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h) return { kind: 'bubble', seg, bubble: b.source };
    }
    if(view.covered||view.overlays.some(s=>x>=s.screenBox.x&&x<=s.screenBox.x+s.screenBox.w&&y>=s.screenBox.y&&y<=s.screenBox.y+s.screenBox.h))return {kind:'stage',seg};
    for(const sp of [...view.arranged].reverse()){
      const b=sp.box,p=sp.screen.inverse().transformPoint({x,y});
      if(p.x>=b.x&&p.x<=b.x+b.w&&p.y>=b.y&&p.y<=b.y+b.h)return {kind:'sprite',seg,sprite:sp.source,view,layout:[sp]};
    }
    return { kind: 'stage', seg };
  }



  /* ---------------- 声音：真实素材优先，演示音兜底（实现见 features/stage/stage-sound.js） ---------------- */
  const Sound = MW.Features.Stage.createStageSound({ MW, clamp, StageDomain });
  MW.StageSound = Sound;

  let proofFrameBuf = null;

  const opacityTracks=new WeakMap();
  MW.fadeOpacity=(c,lt)=>{
    if(!c.params?.opacityKeys)return clamp(lt/c.frames,0,1);
    if(!opacityTracks.has(c))opacityTracks.set(c,{keys:JSON.parse(c.params.opacityKeys)});
    return clamp(MW.SceneEngine.pose(opacityTracks.get(c),lt).o/100,0,1);
  };

  /* ---------------- 内聚子模块装配（经典脚本，均先于 stage.js 加载） ---------------- */
  const Assets = MW.Features.Stage.createStageAssets({
    MW, gif: Gif, makeCanvas, clamp,
    getOffline: () => offline,
    getCollecting: () => collecting,
    getVisibleImages: () => visibleImages,
    invalidate,
  });
  const {
    requireAsset, trackVideo, readyImg, wildcardFrames, voiceEnvelope, spineFrame, gifFrame,
    resolveAnimAsset, getImage, portraitImg, preloadAsset, preloadSeg, preload,
    beginFrameDeps, endFrameDeps, getFrameImageRecords, imageCacheSize, reset: resetAssets,
  } = Assets;

  const Background = MW.Features.Stage.createStageBackground({
    width: W, height: H, MW,
    painters: { paintStreet, paintHall, paintStudy, paintWindow, paintVoid, seeded },
    getOffline: () => offline, getProofing: () => proofing,
    getImage, gifFrame, requireAsset, invalidate,
    getCollecting: () => collecting, getBctx: () => bctx,
    makeCanvas, previewStats,
  });
  const { paintBg, resetBackdrop } = Background;

  const Keying = MW.Features.Stage.createVideoKeying({
    MW, clamp, num, makeCanvas,
    getOffline: () => offline, getRenderScale: () => renderScale,
    morphKeyAlpha,
  });
  const { keyedVideo, sampleKeyColor, sampleKeyBorder } = Keying;

  const Frames = MW.Features.Stage.createVideoFrames({
    W, H, MW, clamp, num, StageDomain, makeCanvas,
    getOffline: () => offline, liveCues,
  });
  const {
    videoFrameCfg, videoFrameRec, videoFramePos, loadVideoFrame, prepareVideoFrames, drawVideoSource,
    markUsed: markFrameVideoUsed, rotateUsed: rotateFrameUsed, reset: resetFrames, getLastUsed: getLastUsedFrameVideos,
  } = Frames;

  const Playback = MW.Features.Stage.createVideoPlayback({
    MW, clamp, makeCanvas,
    getOffline: () => offline, getProofing: () => proofing,
    invalidate, rotateFrameUsed,
  });
  const {
    videoURL, getVideo, prepareVideos, releaseVideos, settle, keepFrame,
    markUsed: markVideoUsed, getLastUsed: getLastUsedVideos, reset: resetVideos,
  } = Playback;

  const PostFx = MW.Features.Stage.createPostFx({
    width: W, height: H, MW, clamp, seeded, mod, num, smooth, ease, makeCanvas,
    getBufSize: () => ({ w: buf ? buf.width : W, h: buf ? buf.height : H }),
    getDefaultSource: () => buf,
    getRenderScale: () => renderScale,
    isProofing: () => proofing,
    portraitImg,
  });
  const {
    aux, auxCanvas, syncSize: syncPostFxSize, paintBlurredBackground, applyChroma,
    drawChannels, drawLens, drawFxShot, compositeTransition,
  } = PostFx;

  const Effects = MW.Features.Stage.createSceneEffects({
    W, H, MW, clamp, seeded, smooth, num, mod, ease, getImage,
  });
  const { actFor, drawEmo, drawParticles } = Effects;

  const Sprites = MW.Features.Stage.createSpriteRenderer({
    clamp, StageDomain, curveOffsetAt, spineFrame, gifFrame, resolveAnimAsset, wildcardFrames, voiceEnvelope,
    getFps: () => MW.S.tl?.fps || 30,
    getRenderScale: () => renderScale,
    isTransparentMode: () => transparentMode,
    isProofing: () => proofing,
  });
  const { drawSprite, spriteBlinkTick, spriteMouthTick } = Sprites;

  const Overlays = MW.Features.Stage.createSceneOverlays({
    W, H, MW, clamp, seeded, smooth, ease, portraitImg,
    fontStack: FONT_STACK, layoutText, labelSpans, drawRichChars,
  });
  const { drawReplay, drawTitle, drawProp, drawTitleFx, drawSubtitle, drawGrid, drawSafe } = Overlays;

  const BubbleDynamic = MW.Features.Stage.createBubbleDynamic({
    W, H, MW, clamp, customFontFamily, echoWrapModeOf, labelSpans, layoutText, baselineOffset, bubbleFontHeight,
  });
  const { dynamicBubbleMetrics, dynamicHeaderMetrics } = BubbleDynamic;

  const BubbleHp = MW.Features.Stage.createBubbleHp({ clamp, portraitImg, fontStack: FONT_STACK });
  const { drawHpLabel } = BubbleHp;

  const Samples = MW.Features.Stage.createBubbleSamples({
    MW, clamp, makeCanvas, customFontFamily, layoutText, drawRichChars, drawHpLabel,
    bubblePlan, headerBubble, baselineOffset, dynamicBubbleMetrics, drawDynamicNineSlice,
  });
  const { textSample, paintBubbleSample, dynamicSample, paintDynamicSample, renderBubbleTextPng, measureBubbleText } = Samples;

  const BubbleChat = MW.Features.Stage.createBubbleChat({
    MW, clamp, getImage,
    drawBubble: (g, b, seg, pal, t, alpha) => drawBubble(g, b, seg, pal, t, alpha),
  });
  const { drawChatWindow } = BubbleChat;

  const Interaction = MW.Features.Stage.createStageInteraction({
    W, H, MW, clamp,
    getShell: () => shell, getFrameEl: () => frameEl,
    stagePoint, hitTest, frameAt, invalidate, draw,
    isDirty: () => dirty, clearDirty: () => { dirty = false; },
    setZoom,
  });
  const { bindStage, reset: resetInteraction, applyShellTransform, getDrag, isDragging, editMediaEntry, applyEdits } = Interaction;

  const Ui = MW.Features.Stage.createStageUi({ MW, clamp, getProofing: () => proofing });
  const { updateBadges } = Ui;

  // 截图与离线出片都要在素材就绪后重新取样，不能提交加载占位图。
  async function readyFrame(dest,t,opts){
    const S=MW.S,doc=S.doc,tl=S.tl;
    const seg=MW.segAt(t);
    const fps=S.tl?.fps||30;
    const waits=[];
    if (defaultMetricsLoading) waits.push(defaultMetricsLoading);
    if(!offline)waits.push(document.fonts.load('28px "Source Han Sans CN"'));
    const gifWait = (k) => { if (!k || !Gif?.isGif?.(k)) return; Gif.preload(k); const p = Gif.when(k); if (p) waits.push(p); };
    (seg?.scene?.sprites||[]).forEach(sp=>{
      gifWait(sp.portrait);
      if(sp.portrait){const wc=wildcardFrames(sp.portrait);if(wc?.loading)waits.push(wc.loading);}
      if(sp.spriteMeta){
        gifWait(sp.spriteMeta.eye); gifWait(sp.spriteMeta.mouth);
        if(sp.spriteMeta.eye){const wc=wildcardFrames(sp.spriteMeta.eye);if(wc?.loading)waits.push(wc.loading);}
        if(sp.spriteMeta.mouth){const wc=wildcardFrames(sp.spriteMeta.mouth);if(wc?.loading)waits.push(wc.loading);}
        if(sp.spriteMeta.voiceAsset){const env=voiceEnvelope(sp.spriteMeta.voiceAsset,fps,sp.spriteMeta.tick||1);if(env?.loading)waits.push(env.loading);}
      }
      (sp.layers||[]).forEach(l=>{if(l.portrait){gifWait(l.portrait);const wc=wildcardFrames(l.portrait);if(wc?.loading)waits.push(wc.loading);}});
    });
    gifWait(seg?.scene?.background?.key);
    (seg?.scene?.bubbles||[]).forEach((b)=>{
      gifWait(b.image);
      Object.values(b.glyphs||{}).slice(0,8).forEach(gifWait);
    });
    if(waits.length)await Promise.all(waits);
    if(offline)await prepareVideoFrames(t, t+1);
    for(let pass=0;pass<5;pass++){
      if(doc!==S.doc||tl!==S.tl)throw Error('工程已改变，请重新截图');
      const deps=beginFrameDeps();
      let proofRes=null;
      try{proofRes=proof(dest,S.doc,S.tl,t,false,opts);}finally{endFrameDeps();}
      // 首帧绘制才首次遇到的 GIF：等解码完成后重画，保证截图/离线出片拿到正确帧而不是占位图。
      const gifPending = Gif?.pending?.() || [];
      if(gifPending.length){await Promise.all(gifPending);continue;}
      if(deps.size){
        await Promise.all([...deps].map(r=>r.loading));
        for(const r of deps){
          if(r.loadError)throw r.loadError;
          if(r.state==='failed')throw Error('工程字体加载失败：'+r.family);
        }
        continue;
      }
      const pending=getFrameImageRecords().filter(r=>r&&!r.ready);
      const usedVideos=getLastUsedVideos();
      const bad=[...usedVideos].find(r=>r.error||r.el.error);
      if(bad)throw Error('无法解码音视频：'+bad.src+' '+(bad.el.error?.message||''));
      if(!pending.length&&[...usedVideos].every(r=>r.ready&&!r.el.seeking&&r.el.readyState>=2&&(!offline||r.movieAudio))){
        const used=[...usedVideos, ...getLastUsedFrameVideos()];
        if(opts?.trackStatic){
          let until=t;
          if(!used.length&&proofRes?.frame&&proofRes?.seg&&!MW.S.view.subtitles){
            // 仅当无视频/无动图且所有静态条件满足时返回可复用的帧边界（不包含 until）。
            const rawUntil=staticUntil(proofRes.frame,proofRes.seg,t);
            if(rawUntil>t+1)until=rawUntil;
          }
          return {used,staticUntil:until};
        }
        return used;
      }
      await Promise.all(pending.map(async r=>{try{await r.img.decode();r.ready=true;}catch{const raw=String(r.url||'').split('path=').pop()||'';let name=raw;try{name=decodeURIComponent(raw);}catch{}throw Error('图片缺失或损坏：'+name);}}));
      await settle(12000);
    }
    const stalled=[...getLastUsedVideos()].filter(r=>!r.ready||r.el.seeking||r.el.readyState<2||(offline&&!r.movieAudio));
    const names=(stalled.length?stalled:[...getLastUsedVideos()]).map(r=>r.src).slice(0,3);
    throw Error('素材定位超时，请检查：'+(names.join('、')||'当前帧的图片'));
  }
  function paintNativeBubble(canvas,geom){
    const text='测试气泡文本\nTest Bubble',pad=48;
    const w=Math.ceil(geom.w)+2*pad,h=Math.ceil(geom.h)+2*pad;
    if(!(w>0&&h>0)||w>8192||h>8192||w*h>8388608)return;
    canvas.width=w;canvas.height=h;
    canvas.style.cssText=`position:absolute;left:-${pad}px;top:-${pad}px;pointer-events:none`;
    const b={...geom,x:pad,y:pad,text,color:geom.fill,spans:[{text}],effectFrames:0};
    drawBubble(canvas.getContext('2d'),b,{start:0,end:1,line:-1,scene:{}},look(),0,1);
  }
  MW.Stage = {
    videoURL,textSample,paintBubbleSample,paintNativeBubble,headerBubble,renderBubbleTextPng,dynamicSample,paintDynamicSample,
    bubbleText: measureBubbleText,
    applyEdits,
    editMediaEntry,
    init, resize, draw, renderThumb,proof,liveCues,visibleBubbles,frameAt,hitTest,
    /** 返回可放进 font 样式的字体族栈：工程里填的 fontfile 经 FontFace 动态加载。
     *  普通模式媒体预览据此显示工程真实自定义字体，避免与舞台预览字体不一致。 */
    fontFamily: customFontFamily,
    /** 回声工坊 Sprite 眨眼时序（只读语义探针）：eyeLen 帧序列 + 正态间隔，供 parity 验收。 */
    blinkTick: (eyeLen, meanSec, stdSec, fps, localF, seedKey) =>
      spriteBlinkTick(eyeLen, meanSec, stdSec, fps, localF, seedKey),
    /** 回声工坊 Sprite 口型时序（只读语义探针）：
     *  无语音或非说话角色口型恒帧 0（core/Sprite.py:54）；供 parity 验证「仅首个角色说话」。 */
    mouthTick: (mouthLen, meta, fps, relF) =>
      spriteMouthTick(mouthLen, meta, fps, relF),
    /** 把任意时间点 t 的完整 1920×1080 场景缩放到目标 canvas（供右键剧本预览等无副作用复用） */
    renderFrame(dest, t, opts = {}) {
      if (!dest || !MW.S.doc || !MW.S.tl) return false;
      const seg = MW.segAt(t);
      if (seg) preloadSeg(seg, MW.S.tl.fps || 30);
      const sc = targetScale();
      const pw = Math.round(W * sc), ph = Math.round(H * sc);
      if (!proofFrameBuf) proofFrameBuf = makeCanvas(pw, ph);
      else if (proofFrameBuf.width !== pw || proofFrameBuf.height !== ph) { proofFrameBuf.width = pw; proofFrameBuf.height = ph; }
      proof(proofFrameBuf, MW.S.doc, MW.S.tl, t, !!opts.withoutText, opts);
      const dg = proofContext(dest,opts.transparent);
      dg.save();
      dg.setTransform(1, 0, 0, 1, 0, 0);
      dg.clearRect(0, 0, dest.width, dest.height);
      dg.drawImage(proofFrameBuf, 0, 0, dest.width, dest.height);
      dg.restore();
      return true;
    },
    prepareSeg(seg) { preloadSeg(seg, MW.S.tl?.fps || 30); },
    resolveLineFrame(lineNo) {
      const n = Math.max(1, Number(lineNo) || 1);
      let seg = MW.segmentForScriptLine ? MW.segmentForScriptLine(n) : MW.segmentOfLine?.(n);
      if (!seg) return { seg: null, frame: 0, exact: false };
      if (!(seg.frames > 0) && MW.S.tl?.segments) {
        seg = MW.S.tl.segments.find((s, i) => i >= (seg.index || 0) && (s.frames || 0) > 0)
          || [...MW.S.tl.segments].reverse().find((s) => (s.frames || 0) > 0)
          || seg;
      }
      const s0 = seg.stmtStart ?? seg.start ?? 0;
      const s1 = seg.stmtEnd ?? seg.end ?? s0;
      const span = Math.max(0, s1 - s0);
      const mid = span > 0.2 ? s0 + Math.min(18, span * 0.6) : s0;
      // frame：这句气泡文字全部露出来之后的一帧（不早于原来的行内位置，不超过句尾），预览用它。
      // start：句首帧，跳转和播放都从这里开始，不能停在预览那一帧。
      let full = -Infinity;
      for (const b of seg.scene?.bubbles || []) {
        if (!b.persistent && b.chatHistory == null && b.text) full = Math.max(full, bubbleFullFrame(b, seg));
      }
      const cap = Math.max(s0, s1 - 1 / (MW.S.tl?.fps || 30));
      const frame = Number.isFinite(full)
        ? Math.min(cap, Math.max(Math.min(mid, cap), full + 1))
        : Math.min(s1 - 0.05, mid);
      return { seg, frame, start: s0, exact: seg.line === n };
    },
    /** 右键预览本句时自动播放本句台词：只播放本句绑定的语音轨；无语音的句子保持静音，不触发系统朗读。 */
    hidePreviewVoice() {
      const snd = MW.StageSound;
      try { snd?.stopAudition?.(); snd?.cancelSpeak?.(); } catch (e) {}
    },
    playPreviewVoice(info) {
      const snd = MW.StageSound;
      if (!snd || !info?.seg || !info.exact || !info.seg.dialogue) return false;
      const seg = info.seg;
      const tracks = typeof snd.tracks === 'function' ? snd.tracks(seg) : [];
      const voices = (tracks || []).filter((c) => c && c.voice);
      if (!voices.length || tracks?.noSpeech || snd.scriptSkipsSpeech?.()) return false;
      if (!MW.S.sound || !MW.S.volume) { MW.toast?.('试听本句需要先打开声音并调高音量', 'warn', 1600); return false; }
      this.hidePreviewVoice?.();
      try {
        const fps = MW.S.tl?.fps || 30;
        const start = seg.stmtStart ?? seg.start ?? 0;
        const end = seg.stmtEnd ?? seg.end ?? start;
        const seconds = Math.max(0.2, ((end - start) || seg.frames || 0) / fps);
        const p = snd.auditionVoice(voices, seconds);
        if (p && typeof p.catch === 'function') p.catch((e) => MW.toast?.(e?.message || String(e), 'warn'));
        return true;
      } catch (e) { MW.toast?.(e?.message || String(e), 'warn'); return false; }
    },
    showLinePreview(lineNo, opts = {}) {
      let box = document.querySelector('#rglLinePreview');
      if (!box) {
        box = document.createElement('div');
        box.id = 'rglLinePreview';
        box.className = 'rgl-linepreview';
        box.hidden = true;
        document.body.appendChild(box);
      }
      if (!box._boundEvents) {
        box._boundEvents = true;
        box._offAsset = MW.on('asset-loaded', () => {
          if (box.hidden || !box._previewState) return;
          if (box._redrawRAF) return;
          box._redrawRAF = requestAnimationFrame(() => {
            box._redrawRAF = 0;
            const cv = box.querySelector('canvas.lp-canvas');
            if (cv && !box.hidden && box._previewState) MW.Stage.renderFrame(cv, box._previewState.frame);
          });
        });
        document.addEventListener('pointerdown', (ev) => {
          if (!box.hidden && box._previewState?.pinned && !ev.target.closest('#rglLinePreview')) {
            MW.Stage.hideLinePreview();
          }
        });
        document.addEventListener('keydown', (ev) => {
          if (ev.key === 'Escape' && !box.hidden) {
            ev.preventDefault(); ev.stopPropagation();
            MW.Stage.hideLinePreview();
          }
        }, true);
      }
      if (box._previewState?.voice) MW.Stage.hidePreviewVoice();
      const n = Math.max(1, Number(lineNo) || 1);
      const info = MW.Stage.resolveLineFrame(n);
      const fps = MW.S.tl?.fps || 30;
      const text = MW.getLine ? MW.getLine(n) : '';
      const metaText = info.seg
        ? `${info.exact ? '' : `延续第 ${info.seg.line} 行 · `}句首帧 ${Math.round(info.start)} · 整句预览帧 ${Math.round(info.frame)} · ${fmtTime(info.frame, fps)}`
        : '暂无画面段';
      const pinned = opts.pinned !== false;
      box._previewState = { lineNo: n, frame: info.frame, start: info.start, pinned, voice: false, onClose: opts.onClose || null };
      box.classList.toggle('pinned', pinned);
      box.innerHTML = `
        <div class="lp-head">
          <div class="lp-title"><span class="lp-no">第 ${n} 行</span><span class="lp-meta">${esc(metaText)}</span></div>
          ${pinned ? '<button type="button" class="lp-close" data-lp="close" aria-label="关闭预览">×</button>' : ''}
        </div>
        <div class="lp-stage"><canvas class="lp-canvas" width="512" height="288"></canvas></div>
        <pre>${esc(text) || '（空行）'}</pre>
        ${pinned ? `<div class="lp-foot">
          <button type="button" class="lp-btn" data-lp="stage">在舞台定位</button>
          <button type="button" class="lp-btn primary" data-lp="play">定位并播放</button>
        </div>` : ''}`;
      box.hidden = false;
      const cv = box.querySelector('canvas.lp-canvas');
      if (cv) MW.Stage.renderFrame(cv, info.frame);
      const rect = box.getBoundingClientRect();
      const x = clamp((opts.x ?? 180), 12, Math.max(12, window.innerWidth - rect.width - 12));
      const y = clamp((opts.y ?? 120), 12, Math.max(12, window.innerHeight - rect.height - 12));
      box.style.left = x + 'px';
      box.style.top = y + 'px';
      if (opts.playVoice) box._previewState.voice = !!MW.Stage.playPreviewVoice(info);
      box.querySelectorAll('[data-lp]').forEach((btn) => {
        btn.onclick = async (ev) => {
          ev.stopPropagation();
          const act = btn.dataset.lp;
          if (act === 'close') { MW.Stage.hideLinePreview(); return; }
          MW.Stage.hideLinePreview();
          if (MW.S.mode === 'normal' && MW.setMode) await MW.setMode('pro');
          MW.selectLine?.(n, { seek: false });
          // 定位与播放都从句首开始；预览那一帧只是为了看清整句。
          if (info.seg) MW.seekFrame?.(info.start ?? info.frame);
          if (act === 'play') MW.play?.();
        };
      });
      return box;
    },
    hideLinePreview() {
      const box = document.querySelector('#rglLinePreview');
      if (!box) return;
      const onClose = box._previewState?.onClose;
      if (box._previewState?.voice) MW.Stage.hidePreviewVoice();
      box.hidden = true;
      box.classList.remove('pinned');
      box._previewState = null;
      if (typeof onClose === 'function') onClose();
    },
    compositeTools:{ease,look,drawBubble,getImage,spineFrame,gifFrame,gifWhen: (key) => Gif?.when?.(key) || null,paintBg,getVideo,syncVideo,markVideoUsed,trackVideo,keepFrame,keyedVideo,sampleKeyColor,sampleKeyBorder,releaseVideos,actFor,drawEmo,drawTitleFx,
      drawParticles,drawCurtain,drawLens,drawChannels,drawFxShot,lensFilterString,aux,compositeTransition},
    propThumb(cv,key){drawProp(cv.getContext('2d'),{name:'',key,x:cv.width/2,y:cv.height/2+8,scale:cv.height/260,alpha:100},look());},
    backgroundThumb: (() => {
      const thumbCache = new Map();
      return (key, w = 160, h = 90) => {
        const ck = `${key}|${w}|${h}`;
        const hit = thumbCache.get(ck);
        if (hit) return hit;
        const c = makeCanvas(w, h);
        const g = c.getContext('2d');
        g.save(); g.scale(w / W, h / H);
        paintBg(g, key, 0, look(), null);
        g.restore();
        if (thumbCache.size < 64) thumbCache.set(ck, c);
        return c;
      };
    })(),
    invalidate,
    get previewStats() { return { ...previewStats }; },
    get dirty() { return dirty; },
    clearDirty: () => { dirty = false; },
    setZoom: (z) => setZoom(z),
    setFullRes: (on) => { forceFullRes = !!on; invalidate(); },
    async screenshot(){
      const t=Math.floor(MW.S.time),dest=makeCanvas(W,H);
      try{
        await readyFrame(dest,t,{});
        const a=document.createElement('a');
        a.href=dest.toDataURL('image/png');a.download=`moworkshop-frame-${t}.png`;a.click();
        MW.toast('当前帧已导出 PNG');
      }catch(e){MW.toast('截图失败：'+e.message,'warn');}
    },
    prepare: preload,
    // 离线时不能使用预览的旧帧占位。素材解码、视频定位完成后才提交画面。
    async movieFrame(dest,t,opts={}){
      if(!offline)throw Error('仅供离线出片页');
      return readyFrame(dest,t,opts);
    },
    settle,
  };
  function setZoom(z) {
    MW.S.view.zoom = clamp(z, 0.5, 2.2);
    resize(); MW.emit('view');
  }
  MW.setStageZoom = setZoom;
  MW.Sound = Sound;
})();
