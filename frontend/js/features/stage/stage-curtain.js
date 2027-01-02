/* Layer: feature (stage)
 * Responsibility: Timeline cue interpolation, camera/curtain evaluation, and theatrical curtain transitions (`liveCues`, `cameraAt`, `curtainAt`, `drawCurtain`).
 * Depends on: injected ctx from stage.js controller.
 * Exposes: MW.Features.Stage.createStageCurtain(ctx) -> { interpCue, liveCues, cameraAt, curtainAt, drawCurtain }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStageCurtain(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { H, NO_CUES, W, clamp, ease, num } = ctx;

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

    return { interpCue, liveCues, cameraAt, curtainAt, drawCurtain };
  }

  MW.Features.Stage.createStageCurtain = createStageCurtain;
})();
