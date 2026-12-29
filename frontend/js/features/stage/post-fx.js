/* Layer: feature (stage)
 * Responsibility: Reusable offscreen buffers, pixel/channel post effects, lens overlays, instant FX shots and 22 transition compositors.
 * Depends on: injected ctx { width, height, MW, clamp, seeded, mod, num, smooth, ease, makeCanvas, getBufSize, getDefaultSource, getRenderScale, isProofing }.
 * Exposes: MW.Features.Stage.createPostFx(ctx) -> { aux, auxCanvas, syncSize, paintBlurredBackground, applyChroma, drawChannels, drawLens, drawFxShot, compositeTransition }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createPostFx(ctx = {}) {
    const W = Number(ctx.width) || 1920, H = Number(ctx.height) || 1080;
    const QW = W / 4, QH = H / 4, HW = W / 2, HH = H / 2;
    const MW = ctx.MW || window.MW;
    const clamp = ctx.clamp || MW.clamp || ((v, a, b) => Math.max(a, Math.min(b, v)));
    const seeded = ctx.seeded;
    const mod = ctx.mod;
    const num = ctx.num;
    const smooth = ctx.smooth;
    const ease = ctx.ease;
    const makeCanvas = ctx.makeCanvas;
    const getBufSize = typeof ctx.getBufSize === 'function' ? ctx.getBufSize : () => ({ w: W, h: H });
    const getDefaultSource = typeof ctx.getDefaultSource === 'function' ? ctx.getDefaultSource : () => null;
    const getRenderScale = typeof ctx.getRenderScale === 'function' ? ctx.getRenderScale : () => 1;
    const isProofing = typeof ctx.isProofing === 'function' ? ctx.isProofing : () => false;

    // 复用的离屏画布：缩图、色差、转场、背景虚化
    let qbuf, qctx, hbuf, hctx, chan = [], abuf, actx, bgbuf, bgctx, tbuf, tctx, mbuf, mctx, noiseTile, cbuf, cctx;
    function aux() {
      if (qbuf) return;
      const { w: bw, h: bh } = getBufSize();
      qbuf = makeCanvas(QW, QH); qctx = qbuf.getContext('2d');
      hbuf = makeCanvas(HW, HH); hctx = hbuf.getContext('2d');
      chan = [0, 1, 2].map(() => makeCanvas(HW, HH).getContext('2d'));
      abuf = makeCanvas(bw, bh); actx = abuf.getContext('2d');
      bgbuf = makeCanvas(HW, HH); bgctx = bgbuf.getContext('2d');
      tbuf = makeCanvas(bw, bh); tctx = tbuf.getContext('2d');
      mbuf = makeCanvas(bw, bh); mctx = mbuf.getContext('2d');
    }
    function syncSize(rw, rh) {
      if (abuf && (abuf.width !== rw || abuf.height !== rh)) {
        abuf.width = rw; abuf.height = rh; tbuf.width = rw; tbuf.height = rh; mbuf.width = rw; mbuf.height = rh;
      }
    }
    function auxCanvas() {
      aux();
      return { abuf, actx, tbuf, tctx, mbuf, mctx };
    }
    function getNoise() {
      if (noiseTile) return noiseTile;
      const c = makeCanvas(256, 256), g = c.getContext('2d');
      const img = g.createImageData(256, 256);
      let seed=417;
      for (let i = 0; i < img.data.length; i += 4) {
        seed=seed*16807%2147483647;
        const v = Math.floor(seed/2147483647 * 255);
        img.data[i] = img.data[i + 1] = img.data[i + 2] = v; img.data[i + 3] = 255;
      }
      g.putImageData(img, 0, 0);
      noiseTile = c;
      return c;
    }

    /* 调色/镜头滤镜纯公式在 domain/stage-math.js；这里保留舞台内部包装。 */

    /* 色差：红、蓝两个通道错开一点，再把三个通道加回去（红 + 绿 + 蓝 = 原来的颜色）。
       先用一张专门的 SVG 滤镜做（画一次就够）；万一浏览器不支持 canvas 套 SVG 滤镜，退回到「三个通道各画一张再加」的老办法。
       注意不能把三路直接加在已经画好的画面上：那样亮度会翻倍，整幅发白。 */
    const SPLIT_ID = 'mwStageSplit';
    let splitState;                                     // undefined = 还没试过；false = 浏览器不支持，走老办法
    function splitFilter(d) {
      const NS = 'http://www.w3.org/2000/svg';
      let svg = document.getElementById(SPLIT_ID);
      if (!svg) {
        svg = document.createElementNS(NS, 'svg');
        svg.id = SPLIT_ID; svg.setAttribute('width', '0'); svg.setAttribute('height', '0');
        svg.setAttribute('aria-hidden', 'true');
        svg.style.cssText = 'position:fixed;left:0;top:0;width:0;height:0;pointer-events:none;overflow:hidden';
        svg.innerHTML = `<filter id="${SPLIT_ID}F" x="-4%" y="-4%" width="108%" height="108%" color-interpolation-filters="sRGB">
          <feColorMatrix in="SourceGraphic" type="matrix" values="1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0" result="r"/>
          <feOffset in="r" dx="0" dy="0" result="r2"/>
          <feColorMatrix in="SourceGraphic" type="matrix" values="0 0 0 0 0 0 1 0 0 0 0 0 0 0 0 0 0 0 1 0" result="g"/>
          <feColorMatrix in="SourceGraphic" type="matrix" values="0 0 0 0 0 0 0 0 0 0 0 0 1 0 0 0 0 0 1 0" result="b"/>
          <feOffset in="b" dx="0" dy="0" result="b2"/>
          <feComposite in="r2" in2="g" operator="arithmetic" k1="0" k2="1" k3="1" k4="0" result="rg"/>
          <feComposite in="rg" in2="b2" operator="arithmetic" k1="0" k2="1" k3="1" k4="0"/>
        </filter>`;
        document.body.appendChild(svg);
      }
      const offs = svg.querySelectorAll('feOffset');
      offs[0].setAttribute('dx', d.toFixed(2)); offs[1].setAttribute('dx', (-d).toFixed(2));
      return `url(#${SPLIT_ID}F)`;
    }
    function splitWorks() {
      // 拿「左红右蓝」的小图试一下：红右移、蓝左移之后，中间那一列应该红蓝都有（变成品红）
      try {
        const src = makeCanvas(8, 8), s = src.getContext('2d');
        s.fillStyle = '#f00'; s.fillRect(0, 0, 3, 8); s.fillStyle = '#00f'; s.fillRect(3, 0, 5, 8);
        const dst = makeCanvas(8, 8), g = dst.getContext('2d');
        g.filter = splitFilter(2); g.drawImage(src, 0, 0); g.filter = 'none';
        const px = Array.from(g.getImageData(2, 4, 1, 1).data);
        return px[0] > 200 && px[2] > 200;
      } catch (e) { return false; }
    }
    function splitFallback(g, src, d) {
      aux();
      hctx.setTransform(1, 0, 0, 1, 0, 0); hctx.globalAlpha = 1; hctx.globalCompositeOperation = 'source-over';
      hctx.clearRect(0, 0, HW, HH); hctx.drawImage(src, 0, 0, HW, HH);
      const cols = ['#f00', '#0f0', '#00f'];
      chan.forEach((c, i) => {
        c.setTransform(1, 0, 0, 1, 0, 0); c.globalAlpha = 1;
        c.globalCompositeOperation = 'source-over'; c.clearRect(0, 0, HW, HH); c.fillStyle = cols[i]; c.fillRect(0, 0, HW, HH);
        c.globalCompositeOperation = 'multiply'; c.drawImage(hbuf, 0, 0);
        c.globalCompositeOperation = 'destination-in'; c.drawImage(hbuf, 0, 0);   // 透明的地方别变成实色
        c.globalCompositeOperation = 'source-over';
      });
      if (!cbuf) { cbuf = makeCanvas(HW, HH); cctx = cbuf.getContext('2d'); }
      cctx.setTransform(1, 0, 0, 1, 0, 0); cctx.globalAlpha = 1; cctx.globalCompositeOperation = 'source-over';
      cctx.clearRect(0, 0, HW, HH); cctx.globalCompositeOperation = 'lighter';
      cctx.drawImage(chan[0].canvas, d / 2, 0); cctx.drawImage(chan[1].canvas, 0, 0); cctx.drawImage(chan[2].canvas, -d / 2, 0);
      cctx.globalCompositeOperation = 'source-over';
      g.drawImage(cbuf, 0, 0, W, H);
    }
    function drawChannels(g, src, d) {
      if (d < .3) { g.drawImage(src, 0, 0, W, H); return; }
      g.save();
      if (splitState == null) splitState = splitWorks();
      if (splitState) { g.filter = splitFilter(d); g.drawImage(src, 0, 0, W, H); g.filter = 'none'; }
      else splitFallback(g, src, d);
      g.restore();
    }

    /** 把一张图打成马赛克后盖上去 */
    function drawPixelated(g, src, n, alpha) {
      const pw = Math.max(6, Math.round(W / n)), ph = Math.max(4, Math.round(H / n));
      qctx.setTransform(1, 0, 0, 1, 0, 0); qctx.globalAlpha = 1; qctx.imageSmoothingEnabled = false;
      qctx.clearRect(0, 0, QW, QH); qctx.drawImage(src, 0, 0, pw, ph);
      g.save(); g.imageSmoothingEnabled = false; g.globalAlpha = alpha == null ? 1 : clamp(alpha, 0, 1);
      g.drawImage(qbuf, 0, 0, pw, ph, 0, 0, W, H);
      g.restore();
    }

    function drawNoise(g, alpha, t) {
      aux();
      const tile = getNoise();
      const fr = Math.floor(t / 2);
      const ox = -Math.floor(seeded(fr, 31) * 256), oy = -Math.floor(seeded(fr, 32) * 256);
      g.save(); g.globalAlpha = clamp(alpha, 0, 1);
      g.translate(ox, oy);
      const pat = g.createPattern(tile, 'repeat');
      g.fillStyle = pat; g.fillRect(-ox, -oy, W + 256, H + 256);
      g.restore();
    }

    /** 集中线 / 速度线 */
    function drawSpeedLines(g, amt, dir, t, cx, cy) {
      if (amt <= .01) return;
      const fr = Math.floor(t / 2);
      g.save(); g.strokeStyle = '#fff'; g.lineCap = 'round';
      if (dir === 'radial' || !dir) {
        const n = 64;
        for (let i = 0; i < n; i++) {
          const a = (i / n) * Math.PI * 2 + seeded(i, 71) * .1;
          const r0 = 480 + seeded(i, 72) * 300 + (fr % 2) * 46;
          const len = 140 + seeded(i + (fr % 3), 73) * 380;
          g.globalAlpha = amt * (.18 + seeded(i + (fr % 2), 75) * .4);
          g.lineWidth = 2 + seeded(i, 74) * 7;
          g.beginPath();
          g.moveTo(cx + Math.cos(a) * r0, cy + Math.sin(a) * r0 * .82);
          g.lineTo(cx + Math.cos(a) * (r0 + len), cy + Math.sin(a) * (r0 + len) * .82);
          g.stroke();
        }
      } else {
        const horiz = dir === 'left' || dir === 'right';
        for (let i = 0; i < 46; i++) {
          const len = 120 + seeded(i, 76) * 520, w = 2 + seeded(i, 77) * 6;
          const cross = seeded(i, 78) * (horiz ? H : W);
          const travel = mod(t * 46 + seeded(i, 79) * 2400, W + 700) - 350;
          const pos = dir === 'left' ? W - travel : dir === 'up' ? H - travel : travel;
          g.globalAlpha = amt * (.18 + seeded(i, 80) * .35); g.lineWidth = w;
          g.beginPath();
          if (horiz) { g.moveTo(pos, cross); g.lineTo(pos + (dir === 'left' ? len : -len), cross); }
          else { g.moveTo(cross, pos); g.lineTo(cross, pos + (dir === 'up' ? len : -len)); }
          g.stroke();
        }
      }
      g.restore();
    }

    /** 画面滤镜里 CSS filter 做不了的那些：泛光、色差、颗粒、扫描线、光束、速度线、蒙层、黑边 */
    function drawLens(g, scene, t, seg, source) {
      if (source === undefined) source = getDefaultSource();
      if (!isProofing() && MW.Preferences?.current?.performanceMode) return;
      const lens = scene.lens || {};
      const on = lens.bloom || lens.ca || lens.film || lens.scan || lens.godray || lens.speed || lens.mask || lens.bars || lens.pixel;
      if (!on) return;
      aux();
      const P = scene.lensParams || {};
      if (lens.pixel > .01) drawPixelated(g, source, 2 + lens.pixel * 46, clamp(lens.pixel * 1.5, 0, 1));
      if (lens.bloom > .01) {                              // 泛光：缩小、提亮、模糊，再用「滤色」叠回去
        qctx.setTransform(1, 0, 0, 1, 0, 0); qctx.globalAlpha = 1; qctx.imageSmoothingEnabled = true; qctx.globalCompositeOperation = 'source-over';
        qctx.clearRect(0, 0, QW, QH);
        qctx.filter = `brightness(${1 + num(P.threshold, .7) * .5}) blur(2px)`; qctx.drawImage(source, 0, 0, QW, QH); qctx.filter = 'none';
        g.save(); g.globalCompositeOperation = 'screen'; g.globalAlpha = clamp(lens.bloom * .6, 0, 1);
        g.filter = 'blur(10px)'; g.drawImage(qbuf, 0, 0, QW, QH, 0, 0, W, H); g.filter = 'none'; g.restore();
      }
      if (lens.film > .01) {                               // 老电影：颗粒、划痕、闪动（色差在 draw() 里排在最前面做）
        const grain = lens.film * num(P.grain, .6);
        g.save(); g.globalCompositeOperation = 'overlay'; drawNoise(g, grain * .42, t); g.restore();
        drawNoise(g, grain * .07, t);
        const fr = Math.floor(t / 3);
        g.save(); g.strokeStyle = `rgba(20,16,12,${lens.film * num(P.scratch, .4) * .5})`;
        for (let i = 0; i < 3; i++) {
          if (seeded(fr * 7 + i, 33) < .5) continue;
          const x = seeded(fr * 13 + i, 34) * W;
          g.lineWidth = .8 + seeded(fr + i, 35) * 1.6;
          g.beginPath(); g.moveTo(x, 0); g.lineTo(x + (seeded(fr + i, 36) - .5) * 20, H); g.stroke();
        }
        g.restore();
        const fl = lens.film * num(P.flicker, .3) * .16 * Math.sin(t * 1.7 + Math.sin(t * .37) * 3);
        if (fl > 0) { g.fillStyle = `rgba(255,244,220,${fl})`; g.fillRect(0, 0, W, H); }
        else if (fl < 0) { g.fillStyle = `rgba(0,0,0,${-fl})`; g.fillRect(0, 0, W, H); }
      }
      if (lens.scan > .01) {                               // 扫描线：隔一行暗一点，加一条慢慢下移的亮带
        g.save(); g.globalAlpha = clamp(lens.scan * .32, 0, 1);
        g.fillStyle = '#000';
        for (let y = (Math.floor(t) % 4); y < H; y += 4) g.fillRect(0, y, W, 1.6);
        g.globalAlpha = lens.scan * .12;
        const band = ((t * 3) % (H + 300)) - 150;
        const grad = g.createLinearGradient(0, band - 150, 0, band + 150);
        grad.addColorStop(0, 'rgba(255,255,255,0)'); grad.addColorStop(.5, '#fff'); grad.addColorStop(1, 'rgba(255,255,255,0)');
        g.fillStyle = grad; g.fillRect(0, band - 150, W, 300);
        g.restore();
      }
      if (lens.godray > .01) {                             // 光束
        const ang = (num(P.angle, 28) + Math.sin(t * .01) * 3) * Math.PI / 180;
        g.save(); g.globalCompositeOperation = 'screen';
        for (let i = 0; i < 4; i++) {
          const x0 = W * (.12 + i * .26) + Math.sin(t * .008 + i) * 60;
          const w0 = 60 + seeded(i, 81) * 120;
          const grad = g.createLinearGradient(x0, 0, x0 + Math.tan(ang) * H, H);
          grad.addColorStop(0, `rgba(255,240,205,${lens.godray * .2})`); grad.addColorStop(1, 'rgba(255,240,205,0)');
          g.fillStyle = grad;
          g.beginPath(); g.moveTo(x0 - w0 / 2, 0); g.lineTo(x0 + w0 / 2, 0); g.lineTo(x0 + Math.tan(ang) * H + w0 * 1.8, H); g.lineTo(x0 + Math.tan(ang) * H - w0 * 1.8, H); g.closePath(); g.fill();
        }
        g.restore();
      }
      if (lens.speed > .01) drawSpeedLines(g, lens.speed, lens.speedDir || 'radial', t, W / 2, H / 2);
      if (lens.mask > .01) {                               // 聚光蒙层：只照亮一个角色
        let mx = num(lens.maskX, W / 2), my = num(lens.maskY, H / 2);
        const target = (lens.maskTarget || '').trim();
        if (target) {
          const sp = (scene.sprites || []).find((s) => s.name === target);
          if (sp) {
            const natural = sp.fit === 'natural';
            const img = sp.portrait ? ctx.portraitImg(sp.portrait, sp.color) : null;
            const h = natural ? (img ? img.height * (sp.scale || 1) : 1300 * (sp.scale || 1)) : 1000 * (sp.scale || 1);
            const w = natural ? (img ? img.width * (sp.scale || 1) : 700 * (sp.scale || 1)) : h * .46;
            mx = natural ? sp.x + w / 2 : sp.x; my = (natural ? sp.y : sp.y - h) + h * .3;
          }
        }
        const r = num(lens.maskR, 420), soft = Math.max(20, num(lens.maskSoft, 240));
        const grad = g.createRadialGradient(mx, my, r * .55, mx, my, r + soft);
        grad.addColorStop(0, 'rgba(0,0,0,0)'); grad.addColorStop(1, `rgba(0,0,0,${clamp(lens.mask * .9, 0, .95)})`);
        g.fillStyle = grad; g.fillRect(0, 0, W, H);
      }
      if (lens.bars > .5) { g.fillStyle = '#000'; g.fillRect(0, 0, W, lens.bars); g.fillRect(0, H - lens.bars, W, lens.bars); }
    }
    const portraitImg = ctx.portraitImg || (() => null);

    /** 瞬时特效（冲击波、闪电、斩击……）：按事件走到百分之几来画 */
    function drawFxShot(g, c, p, lt, t, scene) {
      const P = c.params || {}, k = P.preset || c.id.split('.').pop();
      const s = num(P.strength, 1), fade = 1 - p;
      let cx = W / 2, cy = H / 2;
      if (P.target) {
        const sp = (scene.sprites || []).find((x) => x.name === P.target);
        if (sp) { cx = sp.x; cy = sp.fit === 'natural' ? sp.y + 400 : sp.y - 420; }
      }
      switch (k) {
        case 'shockwave': {
          const rings = Math.round(num(P.rings, 2));
          g.save(); g.strokeStyle = P.color || '#fff'; g.lineCap = 'round';
          for (let i = 0; i < rings; i++) {
            const q = clamp(p * (1 + (rings - 1) * .18) - i * .18, 0, 1);
            if (q <= 0 || q >= 1) continue;
            const e = ease('out', q);
            g.globalAlpha = (1 - e) * .9; g.lineWidth = (1 - e) * 26 + 2;
            g.beginPath(); g.ellipse(cx, cy, e * 1100 * s, e * 620 * s, 0, 0, 7); g.stroke();
          }
          g.restore();
          break;
        }
        case 'lightning': {
          const count = Math.round(num(P.count, 3)), fl = Math.floor(p * count), fq = p * count - fl;
          const a = fq < .16 ? 1 - fq / .16 : fq > .7 ? (fq - .7) / .3 * .5 : 0;
          if (a <= .01) break;
          g.save(); g.globalAlpha = clamp(a * s, 0, 1) * .85; g.fillStyle = P.color || '#fff'; g.fillRect(0, 0, W, H);
          if (fq < .3) {                                   // 第一闪带一道折线
            g.globalAlpha = .9; g.strokeStyle = '#fff'; g.lineWidth = 6; g.lineJoin = 'round';
            g.beginPath(); let x = W * (.3 + seeded(fl, 91) * .4), y = 0; g.moveTo(x, y);
            for (let i = 1; i <= 9; i++) { x += (seeded(fl * 9 + i, 92) - .5) * 190; y = H * i / 9; g.lineTo(x, y); }
            g.stroke();
          }
          g.restore();
          break;
        }
        case 'zoomblur': case 'rgb': {                     // 这两个要重画整幅画面，放在合成之后单独处理
          break;
        }
        case 'heartbeat': break;                           // 在合成时用缩放实现
        case 'slash': {
          if (p > .55) break;
          const q = p / .55, dir = P.dir || 'ltr';
          const [x0, y0, x1, y1] = dir === 'rtl' ? [0, 0, W, H] : dir === 'h' ? [-100, H * .5, W + 100, H * .48] : dir === 'v' ? [W * .5, -100, W * .52, H + 100] : [W, 0, 0, H];
          const hx = x0 + (x1 - x0) * ease('out', q), hy = y0 + (y1 - y0) * ease('out', q);
          g.save(); g.globalAlpha = (1 - q) * .95; g.lineCap = 'round';
          for (const [w, col] of [[26, 'rgba(255,255,255,.35)'], [9, '#fff']]) {
            const len = .34 + q * .2;
            g.strokeStyle = col; g.lineWidth = w;
            g.beginPath(); g.moveTo(hx - (x1 - x0) * len, hy - (y1 - y0) * len); g.lineTo(hx, hy); g.stroke();
          }
          g.restore();
          break;
        }
        case 'impact': case 'rays': {
          const burst = k === 'impact' ? 1 - smooth(p, 0, .6) : (1 - smooth(p, .25, 1));
          drawSpeedLines(g, s * burst, P.dir || 'radial', t, cx, cy);
          if (k === 'impact' && p < .14) { g.save(); g.globalAlpha = (1 - p / .14) * .55 * s; g.fillStyle = '#fff'; g.fillRect(0, 0, W, H); g.restore(); }
          break;
        }
        case 'noise': drawNoise(g, s * fade * .85, t + lt * 13); break;
        case 'scanflash': {
          const dir = P.dir || 'down', col = P.color || '#7de8ff';
          const band = 180 + s * 110;
          const pos = dir === 'up' ? H - p * (H + band) + band * .5 : dir === 'right' ? p * (W + band) - band * .5 : p * (H + band) - band * .5;
          g.save(); g.globalCompositeOperation = 'screen'; g.globalAlpha = clamp(Math.sin(p * Math.PI) * s, 0, 1);
          const grad = dir === 'right'
            ? g.createLinearGradient(pos - band, 0, pos + band, 0)
            : g.createLinearGradient(0, pos - band, 0, pos + band);
          grad.addColorStop(0, 'rgba(0,0,0,0)'); grad.addColorStop(.45, col); grad.addColorStop(.5, '#ffffff');
          grad.addColorStop(.55, col); grad.addColorStop(1, 'rgba(0,0,0,0)');
          g.fillStyle = grad; g.fillRect(0, 0, W, H); g.restore();
          break;
        }
        case 'shatter': {
          const shards = Math.max(6, Math.round(num(P.shards, 14))), col = P.color || '#e6f4ff';
          const open = ease('out', Math.min(1, p * 3.4)), alpha = clamp((1 - p) * 1.15 * s, 0, 1);
          g.save();
          if (p < .15) { g.globalAlpha = (1 - p / .15) * .6 * s; g.fillStyle = '#fff'; g.fillRect(0, 0, W, H); }
          g.globalAlpha = alpha; g.strokeStyle = col; g.lineCap = 'round'; g.lineJoin = 'round';
          const maxR = Math.hypot(W, H) * .72 * open;
          for (let i = 0; i < shards; i++) {
            const ang = (i + (seeded(i, 401) - .5) * .4) * (Math.PI * 2 / shards);
            g.lineWidth = 2 + seeded(i, 402) * 4.5;
            g.beginPath(); g.moveTo(cx, cy);
            let px = cx, py = cy;
            for (let k = 1; k <= 4; k++) {
              const dist = maxR * (k / 4);
              const jit = (seeded(i * 11 + k, 403) - .5) * .16;
              px = cx + Math.cos(ang + jit) * dist; py = cy + Math.sin(ang + jit) * dist;
              g.lineTo(px, py);
            }
            g.stroke();
          }
          g.lineWidth = 1.6;
          for (let r = 1; r <= 2; r++) {
            g.beginPath();
            for (let i = 0; i <= shards; i++) {
              const idx = i % shards;
              const ang = (idx + (seeded(idx, 401) - .5) * .4) * (Math.PI * 2 / shards);
              const dist = maxR * (r * .22 + seeded(idx, 405 + r) * .12);
              const x = cx + Math.cos(ang) * dist, y = cy + Math.sin(ang) * dist;
              if (i === 0) g.moveTo(x, y); else g.lineTo(x, y);
            }
            g.stroke();
          }
          g.restore();
          break;
        }
        case 'irisflash': {
          const rings = Math.max(1, Math.round(num(P.rings, 3))), col = P.color || '#ffd97d';
          g.save(); g.globalCompositeOperation = 'screen'; g.lineCap = 'round';
          // 柔和径向光晕与光圈刻线增强电影感，零 shadowBlur
          const aura = g.createRadialGradient(cx, cy, 40, cx, cy, 860 * s);
          aura.addColorStop(0, 'rgba(255,232,168,0)');
          aura.addColorStop(0.55, `rgba(255,217,125,${(Math.sin(p * Math.PI) * .12 * s).toFixed(3)})`);
          aura.addColorStop(1, 'rgba(255,217,125,0)');
          g.fillStyle = aura; g.fillRect(0, 0, W, H);
          g.strokeStyle = col;
          for (let i = 0; i < rings; i++) {
            const q = clamp(p * (1 + (rings - 1) * .2) - i * .2, 0, 1);
            if (q <= 0 || q >= 1) continue;
            const e = 1 - ease('in', q);
            const rr = Math.max(18, e * 960 * s);
            const a = clamp(Math.sin(q * Math.PI) * s, 0, 1);
            // 宽柔光圈外晕 + 锐利亮环
            g.globalAlpha = a * .32; g.lineWidth = 18 + (1 - e) * 34;
            g.beginPath(); g.arc(cx, cy, rr, 0, 7); g.stroke();
            g.globalAlpha = a; g.lineWidth = 3.5 + (1 - e) * 14;
            g.beginPath(); g.arc(cx, cy, rr, 0, 7); g.stroke();
            if (i === 0) {
              g.globalAlpha = a * .6; g.lineWidth = 2.5;
              for (let k = 0; k < 12; k++) {
                const ang = (k / 12) * Math.PI * 2 + q * .5;
                g.beginPath();
                g.moveTo(cx + Math.cos(ang) * (rr - 24), cy + Math.sin(ang) * (rr - 24));
                g.lineTo(cx + Math.cos(ang) * (rr + 24), cy + Math.sin(ang) * (rr + 24));
                g.stroke();
              }
            }
          }
          if (p > .72) {
            const fp = (p - .72) / .28;
            const fg = g.createRadialGradient(cx, cy, 0, cx, cy, fp * 440 * s);
            fg.addColorStop(0, `rgba(255,250,225,${(fp * .75 * s).toFixed(3)})`);
            fg.addColorStop(1, 'rgba(255,217,125,0)');
            g.globalAlpha = 1; g.fillStyle = fg; g.beginPath(); g.arc(cx, cy, fp * 440 * s, 0, 7); g.fill();
          }
          g.restore();
          break;
        }
        case 'inkburst': {
          const drops = Math.max(12, Math.round(num(P.drops, 26))), col = P.color || '#141016';
          const open = ease('out', Math.min(1, p * 2.5));
          const alpha = clamp((1 - Math.max(0, p - .35) / .65) * s, 0, 1);
          g.save(); g.fillStyle = col;
          for (let i = 0; i < drops; i++) {
            const ang = (i / drops) * Math.PI * 2 + seeded(i, 501) * .45;
            const baseR = (180 + seeded(i, 502) * 740) * open;
            const dx = Math.cos(ang), dy = Math.sin(ang);
            const x = cx + dx * baseR * 1.15;
            const y = cy + dy * baseR * .74;
            const r = (14 + seeded(i, 503) * 48) * s * (.52 + .48 * open);
            // 圆润水墨主斑（二次贝塞尔曲线消除折角多边形感）
            const lobes = 8, pts = [];
            for (let k = 0; k < lobes; k++) {
              const la = (k / lobes) * Math.PI * 2;
              const stretch = Math.cos(la - ang) > .45 ? .42 : Math.cos(la - ang) < -.6 ? .18 : 0;
              const lr = r * (.68 + .42 * seeded(i * 17 + k, 519) + stretch);
              pts.push([x + Math.cos(la) * lr, y + Math.sin(la) * lr * .92]);
            }
            const drawBlob = (ox, oy, sc) => {
              g.beginPath();
              for (let k = 0; k < lobes; k++) {
                const p0 = pts[k], p1 = pts[(k + 1) % lobes];
                const mx = (p0[0] + p1[0]) * .5, my = (p0[1] + p1[1]) * .5;
                if (k === 0) g.moveTo(x + (mx - x) * sc + ox, y + (my - y) * sc + oy);
                else g.quadraticCurveTo(x + (p0[0] - x) * sc + ox, y + (p0[1] - y) * sc + oy, x + (mx - x) * sc + ox, y + (my - y) * sc + oy);
              }
              const p0 = pts[0], p1 = pts[1];
              g.quadraticCurveTo(x + (p0[0] - x) * sc + ox, y + (p0[1] - y) * sc + oy, x + ((p0[0] + p1[0]) * .5 - x) * sc + ox, y + ((p0[1] + p1[1]) * .5 - y) * sc + oy);
              g.closePath(); g.fill();
            };
            g.globalAlpha = alpha * .16;
            drawBlob(dx * r * .12, dy * r * .12, 1.24);
            g.globalAlpha = alpha;
            drawBlob(0, 0, 1);
            // 放射甩墨泪滴（连接主斑的短尖尾 + 外抛细滴）
            g.beginPath();
            g.ellipse(x + dx * r * 1.48, y + dy * r * 1.32, r * (.34 + seeded(i, 523) * .36), r * (.13 + seeded(i, 529) * .09), ang, 0, 7);
            g.fill();
            g.beginPath();
            g.arc(x + dx * r * (2.2 + seeded(i, 533) * .9), y + dy * r * (1.95 + seeded(i, 533) * .75), r * (.1 + seeded(i, 531) * .14), 0, 7);
            g.fill();
            if (i % 3 === 0) {
              g.globalAlpha = alpha * .75;
              g.beginPath();
              g.ellipse(x - dx * r * 1.15, y - dy * r * .98, r * (.55 + seeded(i, 541) * .45), r * .09, ang, 0, 7);
              g.fill();
            }
          }
          g.restore();
          break;
        }
        case 'critical_cross': {
          const col = P.color || '#fff0a8';
          const burst = Math.sin(Math.min(1, p * 1.6) * Math.PI);
          const len = (520 + 680 * ease('out', Math.min(1, p * 2.4))) * s;
          const thick = (18 + 34 * (1 - p)) * s;
          g.save(); g.globalCompositeOperation = 'screen'; g.globalAlpha = clamp(burst * s, 0, 1);
          const glow = g.createRadialGradient(cx, cy, 4, cx, cy, len * 0.42);
          glow.addColorStop(0, '#ffffff'); glow.addColorStop(0.32, col); glow.addColorStop(1, 'rgba(255,220,120,0)');
          g.fillStyle = glow; g.beginPath(); g.arc(cx, cy, len * 0.42, 0, 7); g.fill();
          for (const ang of [0, Math.PI / 2, Math.PI / 4, -Math.PI / 4]) {
            const rl = ang % (Math.PI / 2) === 0 ? len : len * 0.58;
            const rt = ang % (Math.PI / 2) === 0 ? thick : thick * 0.45;
            g.save(); g.translate(cx, cy); g.rotate(ang);
            g.fillStyle = col;
            g.beginPath(); g.moveTo(-rl, 0); g.lineTo(0, -rt); g.lineTo(rl, 0); g.lineTo(0, rt); g.closePath(); g.fill();
            g.fillStyle = '#ffffff';
            g.beginPath(); g.moveTo(-rl * 0.72, 0); g.lineTo(0, -rt * 0.42); g.lineTo(rl * 0.72, 0); g.lineTo(0, rt * 0.42); g.closePath(); g.fill();
            g.restore();
          }
          g.restore();
          break;
        }
        case 'heartbeat_red': {
          const col = P.color || '#b81424';
          const beat1 = Math.exp(-Math.pow((p - 0.18) / 0.11, 2));
          const beat2 = 0.78 * Math.exp(-Math.pow((p - 0.44) / 0.13, 2));
          const pulse = clamp((beat1 + beat2) * 0.85 * s, 0, 1);
          if (pulse <= 0.01) break;
          g.save(); g.globalAlpha = pulse;
          const rg = g.createRadialGradient(W / 2, H / 2, Math.min(W, H) * 0.22, W / 2, H / 2, Math.hypot(W, H) * 0.54);
          rg.addColorStop(0, 'rgba(0,0,0,0)'); rg.addColorStop(0.58, col); rg.addColorStop(1, '#32040a');
          g.fillStyle = rg; g.fillRect(0, 0, W, H);
          g.restore();
          break;
        }
        case 'rune_circle': {
          const col = P.color || '#7de8ff';
          const open = ease('out', Math.min(1, p * 2.2));
          const alpha = clamp(Math.sin(p * Math.PI) * 1.15 * s, 0, 1);
          const rad = (190 + 230 * open) * s;
          g.save(); g.globalCompositeOperation = 'screen'; g.globalAlpha = alpha;
          g.translate(cx, cy); g.rotate(p * 1.4);
          g.strokeStyle = col; g.lineWidth = 6;
          g.beginPath(); g.arc(0, 0, rad, 0, 7); g.stroke();
          g.lineWidth = 3; g.beginPath(); g.arc(0, 0, rad * 0.82, 0, 7); g.stroke();
          for (const offset of [0, Math.PI / 3]) {
            g.beginPath();
            for (let k = 0; k < 3; k++) {
              const a = offset + k * (Math.PI * 2 / 3);
              const px = Math.cos(a) * rad * 0.82, py = Math.sin(a) * rad * 0.82;
              if (k === 0) g.moveTo(px, py); else g.lineTo(px, py);
            }
            g.closePath(); g.stroke();
          }
          for (let k = 0; k < 12; k++) {
            const a = (k / 12) * Math.PI * 2;
            g.beginPath(); g.arc(Math.cos(a) * rad * 0.91, Math.sin(a) * rad * 0.91, 8, 0, 7); g.stroke();
          }
          g.restore();
          break;
        }
        case 'static_burst': {
          const col = P.color || '#d6f2ff';
          const alpha = clamp((1 - p) * 1.1 * s, 0, 1);
          const fr = Math.floor(t + lt);
          g.save();
          for (let i = 0; i < 28; i++) {
            if (seeded(fr * 13 + i, 701) < 0.35) continue;
            const by = seeded(fr * 17 + i, 702) * H;
            const bh = 4 + seeded(fr * 19 + i, 703) * 34;
            g.globalAlpha = alpha * (0.25 + seeded(fr * 23 + i, 704) * 0.65);
            g.fillStyle = i % 3 === 0 ? '#ffffff' : col;
            g.fillRect(0, by, W, bh);
          }
          g.restore();
          break;
        }
        default: break;
      }
    }

    /* ---------------- 32 种转场：abuf 是出发画面，buf 是到达画面 ---------------- */
    function compositeTransition(g, A, B, tr, p, t) {
      const d = tr.dir || 'right';
      const col = tr.color || '#000';
      const e = ease('inout', p);
      const rs = getRenderScale();
      const full = (img) => g.drawImage(img, 0, 0, W, H);
      // 遮罩类：先画出发画面，再把到达画面「挖」出形状盖上去
      // 遮罩类：先把形状画在专门的遮罩画布上，再一次性「挖」出到达画面，盖在出发画面上。
      // （不能一边画形状一边挖：那样每画一个形状都会把其它的地方清掉。）
      const reveal = (mask) => {
        const mw = mbuf.width, mh = mbuf.height, tw = tbuf.width, th = tbuf.height;
        mctx.setTransform(mw / W, 0, 0, mh / H, 0, 0); mctx.globalAlpha = 1; mctx.globalCompositeOperation = 'source-over';
        mctx.clearRect(0, 0, W, H); mctx.fillStyle = '#fff'; mask(mctx);
        tctx.setTransform(1, 0, 0, 1, 0, 0); tctx.globalAlpha = 1; tctx.globalCompositeOperation = 'source-over';
        tctx.clearRect(0, 0, tw, th); tctx.drawImage(B, 0, 0, tw, th);
        tctx.globalCompositeOperation = 'destination-in'; tctx.drawImage(mbuf, 0, 0, tw, th);
        tctx.globalCompositeOperation = 'source-over';
        full(A); g.drawImage(tbuf, 0, 0, W, H);
      };
      switch (tr.effect) {
        case 'dissolve': full(A); g.globalAlpha = e; full(B); g.globalAlpha = 1; break;
        case 'fadeblack': case 'fadewhite': {
          const first = p < .5;
          if (first) { full(A); g.globalAlpha = smooth(p, 0, .5); }
          g.fillStyle = col; g.fillRect(0, 0, W, H);
          if (!first) { g.globalAlpha = smooth(p, .5, 1); full(B); }
          g.globalAlpha = 1;
          break;
        }
        case 'wipe':
          reveal((m) => {
            if (d === 'left') m.fillRect(W * (1 - e), 0, W * e + 1, H);
            else if (d === 'right') m.fillRect(0, 0, W * e + 1, H);
            else if (d === 'up') m.fillRect(0, H * (1 - e), W, H * e + 1);
            else m.fillRect(0, 0, W, H * e + 1);
          });
          break;
        case 'push': case 'slide': {
          const [ox, oy] = d === 'left' ? [-W, 0] : d === 'right' ? [W, 0] : d === 'up' ? [0, -H] : [0, H];
          g.fillStyle = col; g.fillRect(0, 0, W, H);
          if (tr.effect === 'push') { g.drawImage(A, -ox * e, -oy * e, W, H); g.drawImage(B, ox * (e - 1), oy * (e - 1), W, H); }
          else { full(A); g.drawImage(B, ox * (1 - e), oy * (1 - e), W, H); }
          break;
        }
        case 'zoom': {
          g.save(); g.globalAlpha = 1 - e; g.translate(W / 2, H / 2); const s1 = 1 + e * .6; g.scale(s1, s1); g.drawImage(A, -W / 2, -H / 2, W, H); g.restore();
          g.save(); g.globalAlpha = e; g.translate(W / 2, H / 2); const s2 = .72 + .28 * e; g.scale(s2, s2); g.drawImage(B, -W / 2, -H / 2, W, H); g.restore();
          break;
        }
        case 'blinds': {                                   // 百叶窗：一条一条翻出来
          const vertical = d === 'left' || d === 'right';
          const n = 12, step = (vertical ? W : H) / n;
          reveal((m) => {
            for (let i = 0; i < n; i++) {
              const start = (i % 2) * .3 + (i / n) * .3;
              const local = smooth(e, start, start + .4);
              if (local <= 0) continue;
              if (vertical) m.fillRect(i * step, 0, step, H * local);
              else m.fillRect(0, i * step, W * local, step);
            }
          });
          break;
        }
        case 'checker': {                                  // 棋盘：黑白格交错地冒出来
          const cols = 16, rows = 9, cw = W / cols, ch = H / rows;
          reveal((m) => {
            for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
              const local = smooth(e, (x + y) % 2 * .5, (x + y) % 2 * .5 + .5);
              if (local <= 0) continue;
              m.fillRect(x * cw + cw * (1 - local) / 2, y * ch + ch * (1 - local) / 2, cw * local, ch * local);
            }
          });
          break;
        }
        case 'iris': {                                     // 圆形：从一个圆撑开
          reveal((m) => { m.beginPath(); m.arc(W / 2, H / 2, ease('inout', e) * Math.hypot(W, H) / 2 + 1, 0, 7); m.fill(); });
          break;
        }
        case 'clock': {                                    // 时钟：像指针扫过一圈
          reveal((m) => { m.beginPath(); m.moveTo(W / 2, H / 2); m.arc(W / 2, H / 2, Math.hypot(W, H), -Math.PI / 2, -Math.PI / 2 + e * Math.PI * 2); m.closePath(); m.fill(); });
          break;
        }
        case 'blocks': {                                   // 随机方块：一块块填满
          const cols = 16, rows = 9, cw = W / cols, ch = H / rows;
          reveal((m) => {
            for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
              const rank = seeded(x * 31 + y * 7, 93);
              const local = smooth(e, rank * .85, rank * .85 + .15);
              if (local <= 0) continue;
              m.fillRect(x * cw + cw * (1 - local) / 2, y * ch + ch * (1 - local) / 2, cw * local, ch * local);
            }
          });
          break;
        }
        case 'noise': {                                    // 溶解颗粒：带噪点地溶过去
          const cols = 64, rows = 36, cw = W / cols, ch = H / rows;
          reveal((m) => {
            for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
              if (e > seeded(x * 131 + y * 17, 94)) m.fillRect(x * cw - .5, y * ch - .5, cw + 1, ch + 1);
            }
          });
          break;
        }
        case 'bands': {                                    // 条纹：横条依次展开
          const n = 9, step = H / n;
          reveal((m) => {
            for (let i = 0; i < n; i++) {
              const start = (i % 2) * .25 + Math.abs(i - n / 2) / n * .35;
              const local = smooth(e, start, start + .4);
              if (local <= 0) continue;
              if (d === 'left') m.fillRect(W * (1 - local), i * step, W * local, step);
              else m.fillRect(0, i * step, W * local, step);
            }
          });
          break;
        }
        case 'rings': {                                    // 波纹：一圈圈荡开
          const maxR = Math.hypot(W, H) / 2, n = 14, step = maxR / n;
          reveal((m) => {
            m.beginPath(); m.arc(W / 2, H / 2, Math.max(1, e * step), 0, 7); m.fill();
            m.lineWidth = step * .62; m.strokeStyle = '#fff';
            for (let i = 1; i < n; i++) { if (e * maxR >= (i + 1) * step) { m.beginPath(); m.arc(W / 2, H / 2, (i + .5) * step, 0, 7); m.stroke(); } }
          });
          break;
        }
        case 'glitch': {                                   // 故障：撕裂错位着换过去
          full(A);
          if (p >= .5) { g.globalAlpha = smooth(p, .5, .62); full(B); g.globalAlpha = 1; }
          const k = 1 - Math.abs(p - .5) * 2;
          const src = p < .5 ? A : B, fr = Math.floor(t / 2), srx = src.width / W, sry = src.height / H;
          for (let i = 0; i < 16; i++) {
            const y = seeded(i + fr, 51) * H, h = 18 + seeded(i, 52) * 90, ox = (seeded(i + fr * 3, 53) - .5) * 280 * k;
            g.drawImage(src, 0, y * sry, W * srx, h * sry, ox, y, W, h);
          }
          break;
        }
        case 'flicker': {                                  // 闪烁：忽明忽暗地换稳
          const on = seeded(Math.floor(p * 26), 61) < .1 + e * .95;
          full(on ? B : A);
          g.fillStyle = `rgba(0,0,0,${(1 - e) * .25 * (seeded(Math.floor(p * 13), 62))})`; g.fillRect(0, 0, W, H);
          break;
        }
        case 'shake': {                                    // 抖动：画面抖一下换过去
          const amp = (1 - e) * 34, dx = Math.sin(p * 70) * amp, dy = Math.cos(p * 53) * amp * .7;
          g.drawImage(A, dx, dy, W, H); g.globalAlpha = smooth(p, .15, .85); g.drawImage(B, dx, dy, W, H); g.globalAlpha = 1;
          break;
        }
        case 'pixel': {                                    // 马赛克：先糊成方块再清楚
          if (p < .5) drawPixelated(g, A, 1 + smooth(p, 0, .5) * 70);
          else drawPixelated(g, B, 1 + (1 - smooth(p, .5, 1)) * 70);
          break;
        }
        case 'ripple': {                                   // 水波：隔着水面晃着换过去
          full(A); g.globalAlpha = e;
          const amp = 44 * Math.sin(p * Math.PI), bsx = B.width / W, bsy = B.height / H;
          for (let y = 0; y < H; y += 12) g.drawImage(B, 0, y * bsy, W * bsx, 12 * bsy, Math.sin(y * .02 + p * 18) * amp, y, W, 12);
          g.globalAlpha = 1;
          break;
        }
        case 'blur': {                                     // 模糊：先虚化再对焦
          g.save();
          g.filter = `blur(${((1 - e) * 18).toFixed(1)}px)`; full(A); g.filter = 'none';
          g.globalAlpha = e; g.filter = `blur(${((1 - e) * 14).toFixed(1)}px)`; full(B); g.filter = 'none';
          g.restore();
          break;
        }
        case 'ca': {                                       // 色差：红蓝错开着换过去
          const tw = tbuf.width, th = tbuf.height;
          tctx.setTransform(tw / W, 0, 0, th / H, 0, 0); tctx.globalAlpha = 1; tctx.globalCompositeOperation = 'source-over';
          tctx.drawImage(A, 0, 0, W, H); tctx.globalAlpha = e; tctx.drawImage(B, 0, 0, W, H); tctx.globalAlpha = 1;
          drawChannels(g, tbuf, (1 - Math.abs(p - .5) * 2) * 46);
          break;
        }
        case 'diamond': {                                  // 菱形网格揭幕
          const cols = 12, rows = 7, cw = W / cols, ch = H / rows;
          reveal((m) => {
            for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
              const wave = (x / cols + y / rows) * .32;
              const local = smooth(e, wave, wave + .55);
              if (local <= 0) continue;
              const rx = cw * .72 * local, ry = ch * .72 * local;
              const cx = (x + .5) * cw, cy = (y + .5) * ch;
              m.beginPath(); m.moveTo(cx, cy - ry); m.lineTo(cx + rx, cy); m.lineTo(cx, cy + ry); m.lineTo(cx - rx, cy); m.closePath(); m.fill();
            }
          });
          break;
        }
        case 'star': {                                     // 旋转五角星光圈揭幕
          const maxR = Math.hypot(W, H) * .78 * Math.pow(e, 1.35) + 1;
          const rot = -Math.PI / 2 + e * .9;
          reveal((m) => {
            m.beginPath();
            for (let i = 0; i < 10; i++) {
              const r = i % 2 === 0 ? maxR : maxR * .44;
              const ang = rot + i * Math.PI / 5;
              const x = W / 2 + Math.cos(ang) * r, y = H / 2 + Math.sin(ang) * r;
              if (i === 0) m.moveTo(x, y); else m.lineTo(x, y);
            }
            m.closePath(); m.fill();
          });
          break;
        }
        case 'inkwipe': {                                  // 墨晕有机扩散揭幕
          const maxR = Math.hypot(W, H) * .56;
          reveal((m) => {
            for (let i = 0; i < 28; i++) {
              const bx = W * (.08 + seeded(i, 701) * .84);
              const by = H * (.08 + seeded(i, 702) * .84);
              const delay = seeded(i, 703) * .48;
              const local = smooth(e, delay, delay + .52);
              if (local <= 0) continue;
              const r = local * maxR * (.14 + seeded(i, 704) * .22);
              m.beginPath(); m.arc(bx, by, r, 0, 7); m.fill();
            }
          });
          break;
        }
        case 'tear': {                                     // 斜向锯齿撕裂滑走
          full(B);
          const pts = [];
          for (let i = 0; i <= 14; i++) {
            const y = (H * i) / 14;
            pts.push([W * .5 + (seeded(i, 721) - .5) * 110 + (y - H * .5) * .12, y]);
          }
          const shift = Math.pow(e, 1.15) * (W * .75);
          for (const side of [-1, 1]) {
            g.save();
            g.translate(side * shift, -side * shift * .06);
            g.beginPath();
            if (side < 0) { g.moveTo(-400, -200); g.lineTo(pts[0][0], -200); for (const [x, y] of pts) g.lineTo(x, y); g.lineTo(pts[pts.length - 1][0], H + 200); g.lineTo(-400, H + 200); }
            else { g.moveTo(W + 400, -200); g.lineTo(pts[0][0], -200); for (const [x, y] of pts) g.lineTo(x, y); g.lineTo(pts[pts.length - 1][0], H + 200); g.lineTo(W + 400, H + 200); }
            g.closePath(); g.clip();
            g.drawImage(A, 0, 0, W, H);
            g.restore();
          }
          if (p < .94) {
            g.save(); g.strokeStyle = `rgba(255,255,255,${((1 - p) * .85).toFixed(3)})`; g.lineWidth = 6; g.lineJoin = 'round';
            for (const side of [-1, 1]) {
              g.beginPath();
              pts.forEach(([x, y], i) => { const px = x + side * shift, py = y - side * shift * .06; if (i === 0) g.moveTo(px, py); else g.lineTo(px, py); });
              g.stroke();
            }
            g.restore();
          }
          break;
        }
        case 'prism': {                                    // 高光棱镜斜带扫过伴随色差
          const bandW = 420;
          const xCut = -bandW * .6 + (W + bandW * 1.2) * e;
          reveal((m) => {
            m.beginPath(); m.moveTo(0, 0); m.lineTo(xCut + 150, 0); m.lineTo(xCut - 150, H); m.lineTo(0, H); m.closePath(); m.fill();
          });
          const edge = 1 - Math.abs(p - .5) * 2;
          g.save(); g.globalCompositeOperation = 'screen'; g.globalAlpha = clamp(edge * .92, 0, 1);
          const grad = g.createLinearGradient(xCut - bandW * .5, 0, xCut + bandW * .5, 0);
          grad.addColorStop(0, 'rgba(0,0,0,0)'); grad.addColorStop(.28, 'rgba(255,82,120,.85)');
          grad.addColorStop(.5, col); grad.addColorStop(.72, 'rgba(82,226,255,.85)'); grad.addColorStop(1, 'rgba(0,0,0,0)');
          g.fillStyle = grad; g.fillRect(0, 0, W, H); g.restore();
          break;
        }
        case 'burn': {                                     // 胶片灼烧焦边熔穿（有机多圆）
          const spots = [];
          for (let i = 0; i < 16; i++) {
            const ang = (i / 16) * Math.PI * 2 + seeded(i, 741) * .35;
            const d = i < 4 ? seeded(i, 742) * .18 : .22 + seeded(i, 743) * .34;
            spots.push([W * (.5 + Math.cos(ang) * d), H * (.5 + Math.sin(ang) * d), seeded(i, 744) * .32, .22 + seeded(i, 745) * .22]);
          }
          const maxR = Math.hypot(W, H) * .58;
          reveal((m) => {
            for (const [bx, by, delay, scaleR] of spots) {
              const local = smooth(e, delay, delay + .62);
              if (local <= 0) continue;
              m.beginPath(); m.arc(bx, by, local * maxR * scaleR, 0, 7); m.fill();
            }
          });
          const edgeA = 1 - Math.abs(p - .5) * 2;
          if (edgeA > .02) {
            g.save(); g.globalCompositeOperation = 'screen'; g.globalAlpha = clamp(edgeA * .88, 0, 1);
            for (const [bx, by, delay, scaleR] of spots) {
              const local = smooth(e, delay, delay + .62);
              if (local <= .05 || local >= .98) continue;
              const r = local * maxR * scaleR;
              const rg = g.createRadialGradient(bx, by, Math.max(1, r * .72), bx, by, r * 1.18);
              rg.addColorStop(0, 'rgba(0,0,0,0)'); rg.addColorStop(.55, col); rg.addColorStop(.78, '#ffbe55'); rg.addColorStop(1, 'rgba(0,0,0,0)');
              g.fillStyle = rg; g.fillRect(bx - r * 1.25, by - r * 1.25, r * 2.5, r * 2.5);
            }
            g.restore();
          }
          break;
        }
        case 'curtain_lr': {                               // 双扉对开：中央向两侧滑开揭幕
          full(B);
          const half = W * .5 * (1 - ease('inout', e));
          if (half > 1) {
            g.save();
            g.drawImage(A, 0, 0, A.width * .5, A.height, half - W * .5, 0, W * .5, H);
            g.drawImage(A, A.width * .5, 0, A.width * .5, A.height, W - half, 0, W * .5, H);
            g.globalAlpha = clamp((1 - Math.abs(p - .5) * 2) * .9, 0, 1);
            g.fillStyle = col;
            g.fillRect(half - 4, 0, 8, H);
            g.fillRect(W - half - 4, 0, 8, H);
            g.restore();
          }
          break;
        }
        case 'hexgrid': {                                  // 蜂巢矩阵：六边形由中心向外绽放
          const r = 92, dx = r * 1.5, dy = r * Math.sqrt(3);
          const cols = Math.ceil(W / dx) + 2, rows = Math.ceil(H / dy) + 2;
          const maxD = Math.hypot(W * .5, H * .5);
          reveal((m) => {
            for (let row = -1; row < rows; row++) for (let cxI = -1; cxI < cols; cxI++) {
              const hx = cxI * dx, hy = row * dy + (cxI & 1 ? dy * .5 : 0);
              const delay = (Math.hypot(hx - W * .5, hy - H * .5) / maxD) * .58;
              const local = smooth(e, delay, delay + .42);
              if (local <= 0) continue;
              const hr = r * 1.18 * local;
              m.beginPath();
              for (let k = 0; k < 6; k++) {
                const ang = k * Math.PI / 3;
                const px = hx + Math.cos(ang) * hr, py = hy + Math.sin(ang) * hr;
                if (k === 0) m.moveTo(px, py); else m.lineTo(px, py);
              }
              m.closePath(); m.fill();
            }
          });
          break;
        }
        case 'slashwipe': {                                // 剑气斩切：斜向剑光劈开旧画面飞离
          full(B);
          const cutE = ease('inout', clamp((p - .12) / .88, 0, 1));
          const sx = cutE * W * .78, sy = cutE * H * .32;
          const topX = W * .68, botX = W * .32;
          for (const side of [-1, 1]) {
            g.save();
            g.translate(side * sx, side * sy);
            g.beginPath();
            if (side < 0) { g.moveTo(-400, -300); g.lineTo(topX, -300); g.lineTo(botX, H + 300); g.lineTo(-400, H + 300); }
            else { g.moveTo(W + 400, -300); g.lineTo(topX, -300); g.lineTo(botX, H + 300); g.lineTo(W + 400, H + 300); }
            g.closePath(); g.clip();
            g.drawImage(A, 0, 0, W, H);
            g.restore();
          }
          const flash = clamp(1 - Math.abs(p - .18) * 5, 0, 1);
          if (flash > .02) {
            g.save(); g.globalCompositeOperation = 'screen'; g.globalAlpha = flash;
            g.strokeStyle = col; g.lineWidth = 10 + flash * 38; g.lineCap = 'round';
            g.beginPath(); g.moveTo(topX + 90, -80); g.lineTo(botX - 90, H + 80); g.stroke();
            g.strokeStyle = '#ffffff'; g.lineWidth = 3 + flash * 10;
            g.stroke();
            g.restore();
          }
          break;
        }
        case 'swirlwipe': {                                // 漩涡卷切：旋转缩放旧景切入新景
          full(B);
          const k = 1 - ease('inout', e);
          if (k > .01) {
            g.save();
            g.globalAlpha = clamp(k * 1.15, 0, 1);
            g.translate(W / 2, H / 2);
            g.rotate((1 - k) * Math.PI * .72);
            const sc = .28 + .72 * k;
            g.scale(sc, sc);
            g.drawImage(A, -W / 2, -H / 2, W, H);
            g.restore();
          }
          const glow = clamp((1 - Math.abs(p - .5) * 2) * .45, 0, 1);
          if (glow > .02) {
            g.save(); g.globalCompositeOperation = 'screen'; g.globalAlpha = glow;
            g.strokeStyle = col; g.lineWidth = 8;
            g.beginPath(); g.arc(W / 2, H / 2, 120 + e * 680, 0, Math.PI * 1.5); g.stroke();
            g.restore();
          }
          break;
        }
        case 'pageflip': {                                 // 书页翻卷：带纸张折影与高光的翻页揭幕
          const u = ease('inout', e);
          const xEdge = W * (1 - u);
          const rev = Math.sin(u * Math.PI);
          full(B);
          // 右侧投影到新景上
          if (rev > .01) {
            const sh = g.createLinearGradient(xEdge, 0, xEdge + 180 * rev + 24, 0);
            sh.addColorStop(0, `rgba(0,0,0,${(.42 * rev).toFixed(3)})`);
            sh.addColorStop(1, 'rgba(0,0,0,0)');
            g.fillStyle = sh; g.fillRect(xEdge, 0, 210 * rev + 24, H);
          }
          // 左侧尚未翻过去的旧景
          g.save();
          g.beginPath(); g.rect(0, 0, Math.max(0, xEdge), H); g.clip();
          g.drawImage(A, 0, 0, W, H);
          g.restore();
          // 翻卷纸背与折光高光
          const curlW = 140 * rev;
          if (curlW > 2) {
            const cg = g.createLinearGradient(xEdge - curlW, 0, xEdge, 0);
            cg.addColorStop(0, 'rgba(20,16,12,0.12)');
            cg.addColorStop(0.55, col || '#f3e6cc');
            cg.addColorStop(0.88, 'rgba(255,252,240,0.92)');
            cg.addColorStop(1, 'rgba(120,96,68,0.55)');
            g.save();
            g.globalAlpha = 0.85 * Math.min(1, rev * 1.4);
            g.fillStyle = cg;
            g.fillRect(xEdge - curlW, 0, curlW, H);
            g.restore();
          }
          break;
        }
        case 'spotlight': {                                // 聚光转场：圆形光斑扫移收拢再铺满新景
          const u = e;
          if (u < 0.5) {
            const k = 1 - u * 2;
            g.fillStyle = '#08090e'; g.fillRect(0, 0, W, H);
            const r = Math.max(48, 1100 * k * k + 150 * (1 - k * k));
            const cx = W * (0.5 - 0.14 * (1 - k)), cy = H * 0.5;
            g.save(); g.beginPath(); g.arc(cx, cy, r, 0, Math.PI * 2); g.clip();
            g.drawImage(A, 0, 0, W, H);
            g.restore();
            g.save(); g.strokeStyle = col; g.globalAlpha = (1 - k) * 0.65; g.lineWidth = 10;
            g.beginPath(); g.arc(cx, cy, r, 0, Math.PI * 2); g.stroke(); g.restore();
          } else {
            const k = (u - 0.5) * 2;
            g.fillStyle = '#08090e'; g.fillRect(0, 0, W, H);
            const r = 150 + 1100 * k * k;
            const cx = W * (0.36 + 0.14 * k), cy = H * 0.5;
            g.save(); g.beginPath(); g.arc(cx, cy, r, 0, Math.PI * 2); g.clip();
            g.drawImage(B, 0, 0, W, H);
            g.restore();
            g.save(); g.strokeStyle = col; g.globalAlpha = (1 - k) * 0.65; g.lineWidth = 10;
            g.beginPath(); g.arc(cx, cy, r, 0, Math.PI * 2); g.stroke(); g.restore();
          }
          break;
        }
        case 'shatterwipe': {                              // 镜面碎裂：几何镜片飞散揭开新景
          full(B);
          const u = ease('in', e);
          const cols = 4, rows = 3, cw = W / cols, ch = H / rows;
          for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) {
            const idx = r * cols + c;
            const delay = ((idx * 7) % 12) * 0.025;
            const k = clamp((u - delay) / Math.max(0.25, 1 - delay), 0, 1);
            if (k >= 1) continue;
            const x0 = c * cw, y0 = r * ch;
            const cx = x0 + cw / 2, cy = y0 + ch / 2;
            const ang = (Math.sin(idx * 12.7) * 0.85) * k;
            const dx = (cx - W / 2) * k * 1.15;
            const dy = (cy - H / 2) * k * 0.9 + k * k * 420;
            g.save();
            g.globalAlpha = 1 - k * k;
            g.translate(cx + dx, cy + dy); g.rotate(ang); g.scale(1 - k * 0.25, 1 - k * 0.25);
            g.beginPath();
            g.moveTo(-cw / 2, -ch / 2); g.lineTo(cw / 2, -ch / 2);
            g.lineTo(cw / 2, ch / 2); g.lineTo(-cw / 2, ch / 2); g.closePath();
            g.clip();
            g.drawImage(A, -cx, -cy, W, H);
            g.strokeStyle = col; g.globalAlpha = (1 - k) * 0.65; g.lineWidth = 4; g.stroke();
            g.restore();
          }
          break;
        }
        case 'glitchbars': {                               // 信号横切：多段色差条带错位换景
          full(A);
          const bands = 14, bh = H / bands;
          for (let i = 0; i < bands; i++) {
            const seed = Math.sin(i * 19.7 + 3.1) * 0.5 + 0.5;
            const start = seed * 0.45;
            const k = clamp((e - start) / 0.5, 0, 1);
            const y = i * bh;
            if (k <= 0) continue;
            const jx = (1 - k) * ((i % 2 ? 1 : -1) * 140 * (0.4 + seed));
            g.save();
            g.beginPath(); g.rect(0, y, W, bh + 1); g.clip();
            g.drawImage(B, jx, 0, W, H);
            if (k < 0.85) {
              g.globalCompositeOperation = 'screen';
              g.globalAlpha = (1 - k) * 0.45;
              g.fillStyle = i % 2 ? col : '#ff3d6e';
              g.fillRect(0, y, W, Math.max(4, bh * 0.25));
            }
            g.restore();
          }
          break;
        }
        default: full(A); g.globalAlpha = e; full(B); g.globalAlpha = 1; break;
      }
    }

    function paintBlurredBackground(g, bgblur, bg, t, pal, s, paintBg) {
      aux();
      bgctx.setTransform(1, 0, 0, 1, 0, 0); bgctx.globalAlpha = 1; bgctx.clearRect(0, 0, HW, HH);
      bgctx.save(); bgctx.scale(HW / W, HH / H); paintBg(bgctx, bg, t, pal, s); bgctx.restore();
      g.save(); g.filter = `blur(${(bgblur * 9).toFixed(1)}px)`; g.drawImage(bgbuf, 0, 0, W, H); g.filter = 'none'; g.restore();
    }

    function applyChroma(src, amount, rScale) {
      aux();
      actx.save(); actx.setTransform(rScale, 0, 0, rScale, 0, 0); actx.globalAlpha = 1; actx.globalCompositeOperation = 'source-over';
      actx.clearRect(0, 0, W, H); drawChannels(actx, src, amount); actx.restore();
      return abuf;
    }

    return { aux, auxCanvas, syncSize, paintBlurredBackground, applyChroma, drawChannels, drawLens, drawFxShot, compositeTransition };
  }

  MW.Features.Stage.createPostFx = createPostFx;
})();
