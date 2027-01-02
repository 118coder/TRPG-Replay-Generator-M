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
  function interpCue(c, p) {
    const P = c && c.params;
    if (!P) return c;
    let out = null;
    for (const k of Object.keys(P)) {
      if (!k.endsWith('To') || k.length <= 2) continue;
      const base = k.slice(0, -2);
      if (!(base in P) || P[base] === '' || P[k] === '') continue;
      const a = Number(P[base]), b = Number(P[k]);
      if (!Number.isFinite(a) || !Number.isFinite(b)) continue;
      const e = ease(c.ease || 'linear', p);
      if (!out) out = { ...c, params: { ...P } };
      out.params[base] = String(a + (b - a) * e);
    }
    return out || c;
  }

  /** 此刻正在进行的演出事件：[{ c, p, lt }]。p = 走到百分之几，lt = 事件内已经过了多少帧 */
  function liveCues(seg, t) {
    const tl = MW.S.tl;
    if (!tl || !tl.cues || !tl.cues.length || !seg.cues || !seg.cues.length) return NO_CUES;
    const out = [];
    const total = tl.totalFrames || 0;
    for (let i = 0; i < seg.cues.length; i++) {
      const c = tl.cues[seg.cues[i]];
      if (!c || c.muted || t < c.start) continue;   // 小眼睛停用的轨道：事件占时间但不播放
      const own = c.frames || 0;                       // 自己持续多少帧；0 = 不限
      let lt = t - c.start, p = 0;
      if (c.loopFrames > 0) {                           // 后台循环：每隔一阵从头再播一轮
        const span = c.end || (total - c.start);
        if (lt >= span) continue;
        lt = lt % c.loopFrames;
      }
      if (own > 0) { if (lt >= own) continue; p = lt / own; }
      out.push({ c: interpCue(c, p), p, lt });
    }
    return out;
  }

  /** 此刻的镜头：静止状态 + 正在进行的镜头补间 */
  function cameraAt(scene, live, t) {
    const sc = scene.camera || {};
    const out = { push: sc.push > 0.01 ? sc.push : 1, panX: sc.panX || 0, panY: sc.panY || 0, rot: sc.rot || 0, shake: sc.shake || 0 };
    for (const { c, p } of live) {
      if (c.kind !== 'camera') continue;
      const e = ease(c.ease, p);
      const lerp = (k, d) => { const a = num(c.from[k], d), b = num(c.to[k], d); return a + (b - a) * e; };
      out.push = lerp('push', out.push); out.panX = lerp('panX', out.panX); out.panY = lerp('panY', out.panY); out.rot = lerp('rot', out.rot);
    }
    if (sc.handheld > 0) {                              // 手持晃动
      const h = sc.handheld;
      out.panX += Math.sin(t * 0.11) * h + Math.sin(t * 0.043 + 1.7) * h * .6;
      out.panY += Math.cos(t * 0.09 + .8) * h * .7;
    }
    if (sc.pulse > 0) {                                 // 呼吸缩放
      const period = Math.max(5, sc.pulsePeriod || 60);
      out.push *= 1 + sc.pulse * (0.5 - 0.5 * Math.cos(t / period * Math.PI * 2));
    }
    return out;
  }

  /** 此刻的幕布：盖住画面的比例 0..1 */
  function curtainAt(scene, live) {
    const cu = scene.curtain || {};
    let cover = cu.closed ? 1 : 0, mode = cu.mode || 'full', color = cu.color || '#000000', soft = 0;
    for (const { c, p } of live) {
      if (c.kind !== 'curtain') continue;
      const a = c.params.action;
      mode = c.params.mode || mode;
      color = c.params.color || color;
      soft = num(c.params.soft, soft);
      cover = a === 'close' ? ease(c.ease, p) : a === 'hold' ? 1 : 1 - ease(c.ease, p);
    }
    return { cover, mode, color, size: cu.size || 0, soft };
  }

  function drawCurtain(g, cur) {
    if (!cur || (cur.cover <= .001 && !(cur.size > 0))) return;
    const c = clamp(cur.cover, 0, 1), size = cur.size || 0;
    g.save();
    g.fillStyle = cur.color || '#000';
    const edge = (y, h, flip) => {                      // 合上时留一条柔和的边
      const grad = g.createLinearGradient(0, y, 0, y + h * (flip ? -1 : 1));
      grad.addColorStop(0, cur.color || '#000'); grad.addColorStop(1, 'rgba(0,0,0,0)');
      g.fillStyle = grad; g.fillRect(0, flip ? y - h : y, W, h);
      g.fillStyle = cur.color || '#000';
    };
    switch (cur.mode) {
      case 'bars': {
        const h = H / 2 * c;
        g.fillRect(0, 0, W, h); g.fillRect(0, H - h, W, h);
        if (c > .02 && c < .98) { edge(h, 60, false); edge(H - h, 60, true); }
        break;
      }
      case 'side': {
        const w = W / 2 * c;
        g.fillRect(0, 0, w, H); g.fillRect(W - w, 0, w, H);
        break;
      }
      case 'frame': {
        const m = Math.min(W, H) / 2 * c;
        g.fillRect(0, 0, W, m); g.fillRect(0, H - m, W, m); g.fillRect(0, 0, m, H); g.fillRect(W - m, 0, m, H);
        break;
      }
      case 'eye': {                                     // 自然眨眼：柔边眼睑从上下向中间合拢，边缘带模糊过渡
        const e = ease('inout', c), color = cur.color || '#000';
        if (e >= .995) { g.fillStyle = color; g.fillRect(0, 0, W, H); break; }
        const soft = clamp(cur.soft > 0 ? cur.soft : H * (.045 + .035 * Math.sin(Math.PI * e)), 2, H * .25);
        const drawLid = (fromTop, reach, bulge) => {
          const y0 = fromTop ? 0 : H, dir = fromTop ? 1 : -1, lead = y0 + dir * reach;
          g.beginPath();
          g.moveTo(-W * .2, y0 - dir * H * .3);
          g.lineTo(W * 1.2, y0 - dir * H * .3);
          g.lineTo(W * 1.2, lead - dir * bulge * .55);
          // 中间弧顶略微前探，像真实眼睑盖下来，而不是两片圆片硬贴
          g.bezierCurveTo(W * .74, lead + dir * bulge * .9, W * .26, lead + dir * bulge * .9, -W * .2, lead - dir * bulge * .55);
          g.closePath(); g.fill();
        };
        g.save();
        g.fillStyle = color;
        if ('filter' in g) g.filter = `blur(${soft.toFixed(1)}px)`;
        drawLid(true, H * .56 * e, H * (.07 + .05 * e));
        drawLid(false, H * .50 * e, H * (.05 + .05 * e));
        if ('filter' in g) g.filter = 'none';
        // 快合上时补一层柔和暗幕，让两片眼睑融合成完整的黑场
        const veil = clamp((e - .84) / .16, 0, 1);
        if (veil > 0) { g.globalAlpha = veil; g.fillStyle = color; g.fillRect(0, 0, W, H); g.globalAlpha = 1; }
        g.restore();
        break;
      }
      case 'iris': {                                      // 圆孔收束：经典无声电影圆形光圈闭幕
        const e = ease('inout', c), color = cur.color || '#000';
        const r = Math.max(0, (1 - e) * 1120);
        g.fillStyle = color;
        if (r <= 1) { g.fillRect(0, 0, W, H); break; }
        g.beginPath(); g.rect(0, 0, W, H);
        g.arc(W / 2, H / 2, r, 0, Math.PI * 2, true);
        g.fill('evenodd');
        const rim = g.createRadialGradient(W / 2, H / 2, Math.max(0, r - 64), W / 2, H / 2, r + 4);
        rim.addColorStop(0, 'rgba(0,0,0,0)'); rim.addColorStop(1, color);
        g.fillStyle = rim; g.beginPath(); g.arc(W / 2, H / 2, r + 2, 0, Math.PI * 2); g.fill();
        break;
      }
      case 'diamond': {                                   // 菱形幕布：锐利菱窗向中心收拢
        const e = ease('inout', c), color = cur.color || '#08090f';
        const rx = (1 - e) * W * 1.04, ry = (1 - e) * H * 1.04;
        g.fillStyle = color;
        if (rx <= 1 || ry <= 1) { g.fillRect(0, 0, W, H); break; }
        g.beginPath(); g.rect(0, 0, W, H);
        g.moveTo(W / 2, H / 2 - ry); g.lineTo(W / 2 + rx, H / 2); g.lineTo(W / 2, H / 2 + ry); g.lineTo(W / 2 - rx, H / 2);
        g.closePath(); g.fill('evenodd');
        g.strokeStyle = 'rgba(255,222,164,.35)'; g.lineWidth = 4; g.stroke();
        break;
      }
      case 'shutter': {                                   // 快门遮幕：八瓣旋转机械光圈快门
        const e = ease('in', c), color = cur.color || '#0b0d14';
        const hole = Math.max(0, (1 - e) * 1160);
        if (hole <= 4) { g.fillStyle = color; g.fillRect(0, 0, W, H); break; }
        g.save();
        g.translate(W / 2, H / 2);
        g.rotate(e * 0.58);
        const blades = 8;
        g.fillStyle = color;
        g.beginPath(); g.rect(-1400, -1400, 2800, 2800);
        for (let i = blades - 1; i >= 0; i--) {
          const a = (i / blades) * Math.PI * 2;
          const px = Math.cos(a) * hole, py = Math.sin(a) * hole;
          if (i === blades - 1) g.moveTo(px, py); else g.lineTo(px, py);
        }
        g.closePath(); g.fill('evenodd');
        g.strokeStyle = 'rgba(210,224,245,.3)'; g.lineWidth = 3;
        for (let i = 0; i < blades; i++) {
          const a = (i / blades) * Math.PI * 2;
          const x0 = Math.cos(a) * hole, y0 = Math.sin(a) * hole;
          const x1 = x0 + Math.cos(a + 0.92) * 1400, y1 = y0 + Math.sin(a + 0.92) * 1400;
          g.beginPath(); g.moveTo(x0, y0); g.lineTo(x1, y1); g.stroke();
        }
        g.restore();
        break;
      }
      case 'velvet': {                                    // 红绒帷幕：褶皱舞台帷幕 + 金色滚边与束带
        const e = ease('inout', c), color = cur.color || '#5e1224';
        const w = (W / 2 + 28) * e;
        if (w <= 1) break;
        const drawPanel = (isRight) => {
          g.save();
          const x0 = isRight ? W - w : 0;
          g.fillStyle = color; g.fillRect(x0, 0, w, H);
          const folds = 9;
          for (let i = 0; i < folds; i++) {
            const fx = x0 + (i / folds) * w;
            const fw = w / folds + 1;
            const fg = g.createLinearGradient(fx, 0, fx + fw, 0);
            fg.addColorStop(0, 'rgba(0,0,0,.42)');
            fg.addColorStop(0.45, 'rgba(255,140,150,.14)');
            fg.addColorStop(0.8, 'rgba(0,0,0,.18)');
            fg.addColorStop(1, 'rgba(0,0,0,.44)');
            g.fillStyle = fg; g.fillRect(fx, 0, fw, H);
          }
          // 金色滚边与底部穗饰线
          const edgeX = isRight ? x0 : x0 + w - 10;
          g.fillStyle = '#d9b15e'; g.fillRect(edgeX, 0, 10, H);
          g.fillStyle = '#f2d98a'; g.fillRect(edgeX + (isRight ? 2 : 5), 0, 3, H);
          g.fillStyle = '#c89b46'; g.fillRect(x0, H - 18, w, 10);
          g.restore();
        };
        drawPanel(false);
        drawPanel(true);
        break;
      }
      case 'diag': {                                      // 斜裂闭幕：对角双瓣精确合拢至主对角线
        const e = ease('inout', c);
        if (e <= 0.005) break;
        g.save(); g.fillStyle = cur.color || '#0a0c12';
        g.beginPath(); g.moveTo(0, 0); g.lineTo(W * e * 1.002, 0); g.lineTo(0, H * e * 1.002); g.closePath(); g.fill();
        g.beginPath(); g.moveTo(W, H); g.lineTo(W * (1 - e * 1.002), H); g.lineTo(W, H * (1 - e * 1.002)); g.closePath(); g.fill();
        g.restore();
        break;
      }
      case 'blinds': {                                    // 百叶闭合：10 片横向百叶同步翻转闭合
        const e = ease('inout', c), n = 10, bh = H / n;
        g.save(); g.fillStyle = cur.color || '#0d1016';
        for (let i = 0; i < n; i++) {
          const sh = (bh + 1.5) * e;
          g.fillRect(0, i * bh + (bh - sh) * 0.5, W, sh);
        }
        g.restore();
        break;
      }
      case 'barndoor': {                                  // 双扉推合：带柔边暗缝的电影双门
        const e = ease('inout', c), w = (W / 2 + 24) * e;
        if (w <= 1) break;
        g.save(); g.fillStyle = cur.color || '#08090e';
        g.fillRect(0, 0, w, H); g.fillRect(W - w, 0, w, H);
        const lg = g.createLinearGradient(w - 36, 0, w + 36, 0);
        lg.addColorStop(0, cur.color || '#08090e'); lg.addColorStop(1, 'rgba(0,0,0,0)');
        g.fillStyle = lg; g.fillRect(w - 36, 0, 72, H);
        const rg = g.createLinearGradient(W - w - 36, 0, W - w + 36, 0);
        rg.addColorStop(0, 'rgba(0,0,0,0)'); rg.addColorStop(1, cur.color || '#08090e');
        g.fillStyle = rg; g.fillRect(W - w - 36, 0, 72, H);
        g.restore();
        break;
      }
      case 'heart': {                                     // 心形闭幕：经典动画心形光孔
        const e = ease('inout', c);
        const sc = Math.max(0, 1 - e) * 102;
        g.save(); g.fillStyle = cur.color || '#180a14';
        g.beginPath(); g.rect(0, 0, W, H);
        if (sc > 0.5) {
          for (let i = 0; i <= 60; i++) {
            const t = (i / 60) * Math.PI * 2;
            const hx = W / 2 + 16 * Math.pow(Math.sin(t), 3) * sc * 0.65;
            const hy = H / 2 - (13 * Math.cos(t) - 5 * Math.cos(2 * t) - 2 * Math.cos(3 * t) - Math.cos(4 * t)) * sc * 0.65;
            if (i === 0) g.moveTo(hx, hy); else g.lineTo(hx, hy);
          }
          g.closePath();
        }
        g.fill('evenodd');
        g.restore();
        break;
      }
      default: g.globalAlpha = c; g.fillRect(0, 0, W, H); g.globalAlpha = 1;
    }
    // 打开后留在边上的黑边
    if (size > 0) {
      g.fillStyle = cur.color || '#000';
      if (cur.mode === 'side') { g.fillRect(0, 0, size, H); g.fillRect(W - size, 0, size, H); }
      else if (cur.mode === 'frame') { g.fillRect(0, 0, W, size); g.fillRect(0, H - size, W, size); g.fillRect(0, 0, size, H); g.fillRect(W - size, 0, size, H); }
      else { g.fillRect(0, 0, W, size); g.fillRect(0, H - size, W, size); }
    }
    g.restore();
  }


  /** 让视频停在 / 播在时间轴对应的位置 */
  function syncVideo(rec, cue, lt, playing) {
    markVideoUsed(rec);
    const el = rec.el;
    if (!rec.ready) return;
    const P = cue.params || {};
    const fps = (MW.S.tl && MW.S.tl.fps) || 30;
    const dur = el.duration || 0;
    const timing=StageDomain.mediaTiming(P,rec.timing ||= {});
    const {rate,from,loop,loopMode,volume,fadeIn,fadeOut}=timing;
    const end=Math.max(0,dur-.025);
    // 图像取帧中心，PCM 从该帧的样本边界衔接；只有画面需要停在最后一个可解码帧。
    const sourceTime=StageDomain.mediaOffset(from,(lt+.5)*rate/fps,dur,loopMode);
    const at=loop && sourceTime<dur ? sourceTime : Math.min(sourceTime,end);
    const playbackRate = clamp(rate * (MW.S.playing && !MW.Composer?.active ? MW.S.speed || 1 : 1), .125, 8);
    if (el.playbackRate !== playbackRate) el.playbackRate = playbackRate;
    const gain=StageDomain.mediaGain(volume,lt,cue.frames,fadeIn,fadeOut);
    const vol=MW.S.sound && sourceTime<dur ? MW.S.volume*gain : 0;
    if (vol > 0) { Sound.routeElement(el); el.muted = false; el.volume = clamp(vol, 0, 1); } else { el.muted = true; }
    const drift = Math.abs((el.currentTime || 0) - at);
    // 倒退循环的返程：浏览器视频不支持负速率，暂停并逐帧跳位，形成倒放效果
    const span=dur-from, back=loopMode==='pingpong' && span>0 && ((Math.max(0,(lt+.5)*rate/fps)%(span*2))>span);
    // 视频跳到某一帧要花点时间，跳完得重画一次（拖进度条时才不会停在上一帧）
    const seek = (time) => {
      if (!el.seeking) el.currentTime = time;
    };
    if(offline){
      rec.movieAudio=cue.id==='global.video'?{volume:0}:{url:el.src,src:rec.src,from,rate,loop:loopMode,volume,elapsed:lt*rate/fps};
      if(drift>.0005&&!el.seeking)seek(at);
      return;
    }
    if(rec.proof){if(drift>.0005)seek(at);return;}
    if (playing && at < end && back) {
      if (!el.paused) el.pause();
      if (drift > .001) seek(at);
    } else if (playing && at < end) {
      if (el.paused) { if (drift > .04) seek(at); el.play().catch(() => {}); }
      else if (drift > .2) seek(at);
    } else {
      if (!el.paused) el.pause();
      if (drift > .04) seek(at);
    }
  }
  /* ---------------- 超级键（Ultra Key v2）：色度抠像 + 溢色中和 + 边缘净化 ----------------
   * 参考成熟色键 / Premiere Pro Ultra Key 的处理管线，而不是只看 RGB 差值：
   * 1) HSV 色相/饱和度抠像：色相决定是否属于幕布色，饱和度防止把中性灰/白误抠；
   *    亮度不参与判断，所以幕布上的阴影和明暗不均不会漏抠。
   * 2) 容差控制可接受色相范围与最低饱和度；柔边控制边缘半透明过渡带宽。
   * 3) 溢色中和：沿键色色度方向做保亮度去溢色，绿边变自然而不是发黑。
   * 4) 边缘收缩（edge -100..100，正值收边去除绿边，负值扩边保留发丝）与边缘羽化（feather 0..100）。
   * 5) 6bit RGB 查找表（262144 项）缓存抠像结果，预览与离线出片共用同一路径，逐帧只查表不发虚。
   * 6) 自定义近灰键色（白/灰/黑背景）自动退回 RGB 距离模式；旧工程参数 key/keycolor/tolerance/softness/spill 完全兼容。
   * 只影响绘制结果，不改视频源文件。 */
  function morphKeyAlpha(src, w, h, shrink, strength) {
    const out = new Uint8Array(src.length);
    for (let y = 0; y < h; y++) {
      const y0 = y > 0 ? y - 1 : 0, y1 = y < h - 1 ? y + 1 : h - 1;
      for (let x = 0; x < w; x++) {
        const x0 = x > 0 ? x - 1 : 0, x1 = x < w - 1 ? x + 1 : w - 1;
        const i = y * w + x;
        const v = src[i];
        let target = v;
        for (let yy = y0; yy <= y1; yy++) {
          const row = yy * w;
          for (let xx = x0; xx <= x1; xx++) {
            const q = src[row + xx];
            if (shrink) { if (q < target) target = q; }
            else if (q > target) target = q;
          }
        }
        out[i] = Math.round(v + (target - v) * strength);
      }
    }
    return out;
  }
  function videoLayer(g, live, t, layer) {
    const playing = !!MW.S.playing;
    for (const cu of live) {
      if (cu.c.kind !== 'video' || !cu.c.params || !cu.c.params.src) continue;
      const P = cu.c.params;
      // 背景视频画在立绘后面；整屏播放和画中画画在立绘前面；自定义轨道上的视频按层级阶段画
      const customTrack = (MW.S.tl?.customTracks || []).some((t) => t.track === (cu.c.track || 0));
      const want = customTrack ? ('X' + (cu.c.track || 0)) : (P.mode === 'bg' || (P.mode === 'insert' && P.layer === 'back') ? 'back' : 'front');
      if (want !== layer) continue;
      // 出片帧缓存命中：直接画已解码的 JPEG 帧，不触碰 <video> 的 seek。
      const vfCfg = videoFrameCfg(P.src);
      if (vfCfg && vfCfg.count > 0) {
        const pos = videoFramePos(vfCfg, cu.c, cu.lt);
        const fr = pos.idx >= 0 && pos.idx < vfCfg.count ? loadVideoFrame(vfCfg, pos.idx) : null;
        if (fr && fr.ready) {
          const rec = videoFrameRec(P.src);
          rec.frameStamp = pos.idx + 0.5;
          markFrameVideoUsed(rec);
          const timing = pos.timing;
          const rate = (MW.S.tl && MW.S.tl.fps) || 30;
          rec.movieAudio = cu.c.id === 'global.video' ? { volume: 0 } : {
            url: MW.movieURL ? MW.movieURL(videoURL(P.src)) : videoURL(P.src),
            src: rec.src, from: timing.from, rate: timing.rate, loop: timing.loopMode,
            volume: timing.volume, elapsed: cu.lt * timing.rate / rate,
          };
          const img = fr.img, vw = img.naturalWidth || 16, vh = img.naturalHeight || 9;
          drawVideoSource(g, P, keyedVideo(rec, img, P), vw, vh);
          continue;
        }
      }
      const rec = getVideo(P.src, cu.c.line);
      syncVideo(rec, cu.c, cu.lt, playing);
      trackVideo(rec);
      const el = rec.el;
      if (rec.error) {
        g.save(); g.fillStyle = 'rgba(8,10,14,.72)'; g.fillRect(W / 2 - 260, H / 2 - 60, 520, 120);
        g.fillStyle = 'rgba(237,231,218,.75)'; g.font = '400 26px "PingFang SC",sans-serif'; g.textAlign = 'center';
        g.fillText('视频打不开：' + String(P.src).split('/').pop(), W / 2, H / 2 + 9); g.restore();
        continue;
      }
      if (!rec.ready) continue;
      // 正在跳位置时取不到新画面：先用存下来的上一帧，画面不会闪成空白
      const fresh = el.readyState >= 2;
      const img = fresh ? el : rec.frame;
      if (!img) continue;
      if (fresh && !playing) keepFrame(rec, el);
      const vw = fresh ? (el.videoWidth || 16) : (rec.frame.width || 16), vh = fresh ? (el.videoHeight || 9) : rec.frame.height;
      drawVideoSource(g, P, keyedVideo(rec, img, P), vw, vh);
    }
  }

  /** 自定义轨道上的图片：按 x/y/scale/alpha 画在对应层级阶段。 */
  function imageLayer(g, live, t, layerKey) {
    if (!String(layerKey || '').startsWith('X')) return;
    const trackN = Number(String(layerKey).slice(1));
    for (const cu of live) {
      const c = cu.c;
      if (c.kind !== 'image' || (c.track || 0) !== trackN) continue;
      const P = c.params || {};
      const rec = P.src ? getImage(P.src) : null;
      if (!rec || !rec.ready) continue;
      const img = rec.img, iw = img.naturalWidth || img.width, ih = img.naturalHeight || img.height;
      if (!iw || !ih) continue;
      const s = Math.max(0.01, num(P.scale, 1));
      const x = num(P.x, W / 2), y = num(P.y, H / 2);
      g.save();
      g.globalAlpha *= clamp(num(P.alpha, 100) / 100, 0, 1);
      g.drawImage(img, x - iw * s / 2, y - ih * s / 2, iw * s, ih * s);
      g.restore();
    }
  }


  function frameAt(seg,t,live=liveCues(seg,t),held=null){
    const scene=seg.scene,cam=cameraAt(scene,live,t),speakers=seg.dialogue?.speakers||[];
    const primary=speakers[0]?.name||scene.sprites?.find(s=>s.primary)?.name;
    const arranged=MW.FrameLayout.animate(scene,held,primary,live,t),mattes=MW.FrameLayout.mattes(scene);
    const rig=held?.view?held.view.rig:MW.Rig?.frame(seg,t,live,arranged);
    const t0=seg.stmtStart??seg.start,t1=seg.stmtEnd??seg.end;
    const age=clamp((t-t0)/Math.max(1,t1-t0),0,1),dir=scene.fxParams?.dir||'xy';
    const sceneAge=(scene.shake||0)*(1-age),camAmp=cam.shake||0;
    const bgOnlyShake=String(scene.fxParams?.target||'')==='background'&&sceneAge>0;
    const camSx=dir!=='y'?Math.sin(t*1.7)*camAmp:0,camSy=dir!=='x'?Math.cos(t*2.3)*camAmp*.7:0;
    const scSx=dir!=='y'?Math.sin(t*1.7)*sceneAge:0,scSy=dir!=='x'?Math.cos(t*2.3)*sceneAge*.7:0;
    const sx=camSx+(bgOnlyShake?0:scSx),sy=camSy+(bgOnlyShake?0:scSy);
    const bgShake=bgOnlyShake?{dx:scSx,dy:scSy}:null;
    const camera=new DOMMatrix().translateSelf(W/2+cam.panX+sx,H/2+cam.panY+sy)
      .rotateSelf(cam.rot||0).scaleSelf(cam.push).translateSelf(-W/2,-H/2);
    // 心跳是第二次合成时的全画面变换。界面气泡反向抵消，避免出屏。
    let beat=1;
    for(const {c,lt} of live)if(c.kind==='fx'&&c.params.preset==='heartbeat'){
      const period=Math.max(1,c.frames/Math.max(1,Math.round(num(c.params.count,3)))),ph=(lt%period)/period;
      beat=clamp(1+num(c.params.strength,.04)*Math.exp(-ph*6)*Math.sin(ph*Math.PI*3),.05,6);
    }
    const pulse=new DOMMatrix([beat,0,0,beat,W/2*(1-beat),H/2*(1-beat)]);
    const world=pulse.multiply(camera);
    if(rig)world.multiplySelf(new DOMMatrix([rig.z,0,0,rig.z,rig.tx,rig.ty]));
    for(const s of arranged){
      s.viewMatrix=world;s.screen=world.multiply(s.local);s.screenBox=MW.FrameLayout.project(s.box,s.screen);
      s.head=MW.FrameLayout.project({...s.box,h:s.box.h*.32},s.screen);
    }
    const overlays=[],plans=new Map(),engine=MW.SceneEngine;
    let covered=false,groups=arranged.length?[arranged]:[];
    for(const item of live)if(item.c.kind==='compose'&&engine){
      const doc=engine.cueDoc(item.c);if(!doc)continue;
      const plan=engine.framePlan(doc,engine.cueTime(doc,item.c,item.lt));
      // 换景盖住之前的画面，底层仍照常播放，但不再抢鼠标或挤走地点框。
      if(plan.covers){covered=true;overlays.length=0;groups=[];}
      if(doc.avoid!==false&&plan.visible.length)groups.push(plan.visible);
      overlays.push(...plan.visible);plans.set(item,plan);
    }
    if(groups.length>1)MW.FrameLayout.separateScreen(groups.flat());
    const exposed=covered?overlays:overlays.length?[...arranged,...overlays]:arranged;
    const replay=covered?[]:MW.FrameLayout.replay(scene,exposed);
    const bubbles=visibleBubbles(seg,exposed,covered,replay);
    return {seg,t,replay,primary,arranged,mattes,bubbles,rig,world,inverse:world.inverse(),camera,pulse,beat,plans,overlays,covered,exposed,bgShake};
  }

  // 常驻的全屏框饰不是角色。按 AmS 相对于人物的层序画一次，不随镜头、避让和跟拍缩放。
  function paintMattes(g,items,matrix,behind,prevScene=null,progress=1){
    if(!items.length)return;
    // behind 为 null 时按调用方给出的 zorder 顺序整组绘制；传 true/false 时保留旧的前后分层判断（供缩略图等）。
    if(behind!=null){
      const z=MW.EchoOrder?.list?.(MW.S.doc)||MW.S.doc?.config?.zorder||[],am=z.indexOf('Am1'),ams=z.indexOf('AmS');
      if(behind!==(ams>=0&&am>=0&&ams<am))return;
    }
    g.save();g.setTransform(matrix);
    for(const sp of items){
      const img=portraitImg(sp.portrait);if(!img)continue;
      const fade=prevScene&&progress<1&&!prevScene.sprites?.some(p=>p.persistent&&p.portrait===sp.portrait);
      g.globalAlpha=clamp(sp.alpha/100,0,1)*(fade?progress:1);
      g.drawImage(img,sp.x,sp.y,img.naturalWidth*(sp.scale||1),img.naturalHeight*(sp.scale||1));
    }
    g.restore();
  }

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
  function proofContext(dest, transparent){
    const target=dest.getContext('2d',{alpha:true});
    if(transparent&&target.getContextAttributes?.().alpha===false){
      throw Error('目标画布已关闭透明通道，请换用支持透明背景的画布');
    }
    return target;
  }
  function proof(dest,doc,timeline,t,withoutText=false,opts={}){
    const S=MW.S,saved={doc:S.doc,tl:S.tl,time:S.time,playing:S.playing,view:S.view},savedCtx=ctx,oldSeg=lastSeg,savedLayers=activeLayers,oldScale=renderScale;
    const previous={buf,bctx,collecting,proofing,suppressText,transparentMode};
    try{
      proofing=true;suppressText=withoutText;transparentMode=!!opts.transparent;
      collecting=null;
      activeLayers=opts.layers&&typeof opts.layers==='object'?opts.layers:null;
      Object.assign(S,{doc,tl:timeline,time:t,playing:offline,view:{...S.view,grid:false,safe:false,subtitles:false}});
      ctx=proofContext(dest,transparentMode);
      // The main editor uses an opaque backing store for fast playback.
      // Keep that buffer untouched when isolating a transparent layer.
      if(transparentMode&&bctx.getContextAttributes?.().alpha!==true){
        if(!alphaProofLayer)alphaProofLayer=makeCanvas(1,1).getContext('2d',{alpha:true});
        bctx=alphaProofLayer;buf=bctx.canvas;
      }
      return draw(t);
    }finally{
      ({buf,bctx,collecting,proofing,suppressText,transparentMode}=previous);
      ctx=savedCtx;renderScale=oldScale;lastSeg=oldSeg;activeLayers=savedLayers;Object.assign(S,saved);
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
      if (offline && Assets?.isStaticImage) return Assets.isStaticImage(key);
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
    if (!ctx) return;
    if (proofing) return paintFrame(t);
    const preview = !offline && !forceFullRes;
    const activeDrag = getDrag();
    // 暂停态同帧同输入复用：显式 invalidate 会清掉 lastPausedKey；切模式/重复 seek 同一时刻不重复画整幅舞台
    const staticKey = preview ? [t, MW.S.tl, MW.S.selection.line, MW.S.view.subtitles?1:0, MW.S.view.grid?1:0, MW.S.view.safe?1:0, MW.S.ui.cleanPreview?1:0, MW.S.view.zoom||1, transparentMode?1:0, canvas.width, canvas.height].join('|') : '';
    if (!playback && preview && !activeDrag && lastPausedKey && lastPausedKey === staticKey) {
      updateBadges(lastSeg, t, false);
      return true;
    }
    const reuse = preview && playback && MW.S.playing && !activeDrag;
    if (reuse && still && t >= still.from && t < still.until && still.tl === MW.S.tl && still.seg === MW.segAt(t)) {
      previewStats.reused++;
      updateBadges(still.seg, t, false);
      return true;
    }
    still = null;
    const visible = ctx, deps = { images: new Set(), wait: Infinity, stalled: false, buffered: false };
    if (preview) collecting = deps;
    let result;
    // 拖动坐标只在本次同步绘制内临时投影，不污染编译缓存和下一版增量的基线。
    const moving = preview && activeDrag?.kind === 'move' && activeDrag.moved ? activeDrag.targets : [];
    try {
      for (const m of moving) { m.source.x = m.finalX; m.source.y = m.finalY; }
      result = paintFrame(t);
    } finally {
      for (const m of moving) { m.source.x = m.originX; m.source.y = m.originY; }
      collecting = null; ctx = visible;
    }
    const { seg, frame } = result;
    if (preview) {
      clearTimeout(retryTimer);
      visibleImages = deps.images;
      if (deps.wait !== Infinity) {
        previewStats.held++;
        retryTimer = setTimeout(invalidate, Math.ceil(deps.wait) + 1);
        return false;
      }
      if (deps.buffered) {
        const back = staging.canvas;
        if (canvas.width !== back.width || canvas.height !== back.height) { canvas.width = back.width; canvas.height = back.height; }
        visible.save(); visible.setTransform(1, 0, 0, 1, 0, 0);
        visible.globalCompositeOperation = 'copy'; visible.drawImage(back, 0, 0); visible.restore();
      }
      previewStats.painted++;
      if (reuse && !deps.stalled) {
        const until = staticUntil(frame, seg, t);
        if (until > t) still = {tl: MW.S.tl, seg, from:t, until};
      }
      if (seg !== lastSeg) warmNext(seg);
    }
    rigView = frame; lastSeg = seg;
    lastPausedKey = (preview && !playback) ? staticKey : '';
    updateBadges(seg, t);
    MW.StagePro?.render?.(frame, seg);
    MW.emit('stage-drawn', t);
    return true;
  }

  // drawScene 已在独立 buf/abuf 上画完。只有合成后段还可能取新素材时，才需要第二张背板。
  // 最后一步为同步 Canvas 操作，连画布尺寸也延迟到依赖齐全后再切换，避免缩放时黑一帧。
  function beginComposite(rw, rh, isTransparent, lateAssets) {
    if (collecting && lateAssets) {
      if (!staging) staging = makeCanvas(1, 1).getContext('2d', {alpha: !!MW.S.movieAlpha});
      ctx = staging; collecting.buffered = true;
    }
    const dest = ctx.canvas;
    if (!proofing && (dest.width !== rw || dest.height !== rh)) { dest.width = rw; dest.height = rh; }
    ctx.save();
    ctx.setTransform(rw / W, 0, 0, rw / W, 0, 0);
    if (isTransparent || !layerAllowed('bg')) ctx.clearRect(0, 0, W, H);
    else { ctx.fillStyle = '#000000'; ctx.fillRect(0, 0, W, H); }
  }

  function paintFrame(t) {
    const S = MW.S;
    const isTransparent = transparentMode && proofing;
    const destCanvas = ctx.canvas;
    let rw, rh;
    if (proofing && destCanvas) {
      rw = destCanvas.width || W; rh = destCanvas.height || H;
    } else {
      const sc = targetScale();
      rw = Math.round(W * sc); rh = Math.round(H * sc);
    }
    const rScale = rw / W;
    renderScale = rScale;
    if (buf.width !== rw || buf.height !== rh) { buf.width = rw; buf.height = rh; }
    syncPostFxSize(rw, rh);
    const seg = MW.segAt(t);
    if (!seg || !S.tl) {
      beginComposite(rw, rh, isTransparent, false);
      if (!isTransparent) {
        const pal = look();
        paintVoid(ctx, t, pal, '');
        ctx.font = '500 44px "Songti SC",serif'; ctx.fillStyle = 'rgba(237,231,218,.5)'; ctx.textAlign = 'center';
        ctx.fillText('舞台就绪', W / 2, H / 2 - 10);
        ctx.font = '400 18px "PingFang SC",sans-serif'; ctx.fillStyle = 'rgba(237,231,218,.28)';
        ctx.fillText('在下方写第一句台词，画面会立刻出现', W / 2, H / 2 + 36);
      }
      ctx.restore();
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

    bctx.save();
    bctx.setTransform(rScale, 0, 0, rScale, 0, 0);
    if (isTransparent || !layerAllowed('bg')) bctx.clearRect(0, 0, W, H);
    else { bctx.fillStyle = '#000000'; bctx.fillRect(0, 0, W, H); }
    const frame=drawScene(bctx, scene, seg, t, pal, fancy ? null : (fromSeg ? fromSeg.scene : null), fromSeg, transP, { live, transparent: isTransparent });
    bctx.restore();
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
    const lateAssets = collecting && (live.length || frame.plans.size || scene.lens?.mask || dialogueStyle ||
      (S.view.subtitles && seg.dialogue?.text && labelSpans(seg.dialogue.text).some(s=>s.icon)));
    if (collecting && collecting.wait !== Infinity && !lateAssets) {
      releaseVideos();
      return { seg, frame };
    }
    beginComposite(rw, rh, isTransparent, lateAssets);
    // 合成 + 调色 + 滤镜（色差排在最前面：先错开通道，再叠颗粒、泛光这些）
    const caAmt = num((scene.lens || {}).ca, 0);
    let base = buf;
    if (!fancy && caAmt > .01) base = applyChroma(buf, caAmt * 5, rScale);
    ctx.save();
    ctx.filter = lensFilterString(scene);
    const beat=frame.beat;
    if (beat !== 1) { ctx.translate(W / 2, H / 2); ctx.scale(beat, beat); ctx.translate(-W / 2, -H / 2); }
    if (fancy) compositeTransition(ctx, fancyBuf, buf, tr, transP, t);
    else ctx.drawImage(base, 0, 0, W, H);
    ctx.filter = 'none';
    ctx.restore();

    // 急推模糊：把画面一层层往外放大叠出拖影；色彩抖动：红蓝瞬间错开
    for (const { c, p } of live) {
      if (c.kind !== 'fx') continue;
      const k = c.params.preset, s = num(c.params.strength, .6);
      if (k === 'zoomblur') {
        ctx.save(); ctx.globalAlpha = s * (1 - p) * .5;
        for (let i = 1; i <= 6; i++) {
          const sc = 1 + i * .03 * s * (1 - p);
          ctx.setTransform(rScale * sc, 0, 0, rScale * sc, W / 2 * (1 - sc) * rScale, H / 2 * (1 - sc) * rScale);
          ctx.drawImage(buf, 0, 0, W, H);
        }
        ctx.restore();
      } else if (k === 'rgb') {
        aux();
        ctx.save(); ctx.globalAlpha = 1 - p; drawChannels(ctx, buf, s * 26 * (1 - p)); ctx.restore();
      }
    }

    if(layerAllowed('fx')) drawLens(ctx, scene, t, seg, buf);
    for (const cu of live) if (cu.c.kind === 'fx' && layerAllowed('fx')) drawFxShot(ctx, cu.c, cu.p, cu.lt, t, scene);

    if(!suppressText&&dialogueStyle&&seg.dialogue&&layerAllowed('bb')){
      const ms=stillLine(seg,t)?Infinity:(t-(seg.stmtStart??seg.start))*1000/Math.max(1,S.tl.fps);
      MW.DialogDesign.paint(ctx,dialogueStyle,seg.dialogue,ms);
    }
    // 幕布盖在画面最上面（字幕除外）
    if(layerAllowed('fx')) drawCurtain(ctx, curtainAt(scene, live));

    if(layerAllowed('fx')) for(const [item,plan] of frame.plans)MW.SceneEngine.playCue(ctx,item,S.playing,plan);
    for(const {c,lt} of live){
      if(c.id==='global.music'&&!offline)syncVideo(getVideo(c.params.src,'作品'+c.line),c,lt,S.playing);
      if(c.id==='global.subtitle'&&!suppressText&&layerAllowed('subtitle')){
        ctx.save();ctx.font='bold 44px "Microsoft YaHei",sans-serif';ctx.textAlign='center';ctx.lineWidth=7;ctx.strokeStyle='#111';ctx.fillStyle='#fff';
        ctx.strokeText(c.params.text,W/2,H-115,W-120);ctx.fillText(c.params.text,W/2,H-115,W-120);ctx.restore();
      }
    }
    // 字幕烧录
    if (!suppressText && layerAllowed('subtitle') && S.view.subtitles && seg.dialogue && seg.dialogue.text) {
      drawSubtitle(ctx, seg, t, pal);
    }
    // 构图辅助
    if (!S.ui.cleanPreview && S.view.grid) drawGrid(ctx);
    if (!S.ui.cleanPreview && S.view.safe) drawSafe(ctx);
    ctx.restore();
    releaseVideos();
    return { seg, frame };
  }

  function lensFilterString(scene) {
    return StageDomain.lensFilterString(scene);
  }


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
