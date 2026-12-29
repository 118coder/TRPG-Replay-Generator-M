/* Layer: feature (stage)
 * Responsibility: Cue-driven actor actions (actFor), emotion badges and particle systems (front/back layers).
 * Depends on: injected ctx { W, H, MW, clamp, seeded, smooth, num, mod, ease, getImage }.
 * Exposes: MW.Features.Stage.createSceneEffects(ctx) -> { actFor, drawEmo, drawParticles }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createSceneEffects(ctx = {}) {
    const W = Number(ctx.W) || 1920, H = Number(ctx.H) || 1080;
    const MW = ctx.MW || window.MW;
    const clamp = ctx.clamp || MW.clamp || ((v, a, b) => Math.max(a, Math.min(b, v)));
    const seeded = ctx.seeded;
    const smooth = ctx.smooth;
    const num = ctx.num;
    const mod = ctx.mod;
    const ease = ctx.ease;
    const getImage = ctx.getImage;

    /** 立绘此刻的小动作：位移、缩放、旋转、闪白、头顶的情绪符号 */
    function actFor(name, live, primaryName) {
      let a = null;
      for (const { c, p, lt } of live) {
        if (c.kind !== 'act') continue;
        if (c.params?.box === '1') continue;
        if ((c.target || primaryName) !== name) continue;
        if (!a) a = { dx: 0, dy: 0, scale: 1, rot: 0, flash: 0, emo: null };
        const k = c.params.preset || (c.id === 'act.shake' ? 'shake' : ''), s = num(c.params.strength, 1), fade = 1 - p;
        switch (k) {
          case 'shake': {
            const amp = num(c.params.amp, 12) * s * fade;
            a.dx += (seeded(lt, 31) - .5) * 2 * amp;
            a.dy += (seeded(lt, 32) - .5) * 1.4 * amp;
            break;
          }
          case 'mirror': break;
          case 'jump': a.dy += -46 * s * Math.abs(Math.sin(p * Math.PI * 2)) * (1 - p * .3); break;          // 蹦两下
          case 'sway': a.dx += 26 * s * Math.sin(p * Math.PI * 4) * fade; a.rot += .035 * s * Math.sin(p * Math.PI * 4) * fade; break;
          case 'tremble': a.dx += (seeded(lt, 21) - .5) * 9 * s; a.dy += (seeded(lt, 22) - .5) * 6 * s; break;
          case 'hit': a.dx += -70 * s * Math.exp(-5 * p) * Math.cos(9 * p) * Math.min(1, p / .05); a.rot += -.05 * s * Math.exp(-4 * p); break;
          case 'nod': a.dy += 16 * s * Math.abs(Math.sin(p * Math.PI * 3)) * fade; break;
          case 'tilt': a.rot += .14 * s * Math.sin(p * Math.PI); break;
          case 'lean': a.scale *= 1 + .07 * s * Math.sin(p * Math.PI); a.dy += 14 * s * Math.sin(p * Math.PI); break;
          case 'pop': a.scale *= 1 + .2 * s * Math.sin(p * Math.PI) * (1 - p); break;
          case 'zoom': a.scale *= 1 + .55 * s * Math.min(1, p * 4) * (1 - smooth(p, .72, 1)); break;
          case 'flash': a.flash = Math.max(a.flash, Math.sin(p * Math.PI)*num(c.params.opacity,1)); break;
          case 'emo': a.emo = { kind: c.params.emo || 'sweat', p,opacity:num(c.params.opacity,1) }; break;
          case 'breathe': {
            const b = Math.sin(p * Math.PI * 2);
            a.scale *= 1 + .028 * s * b;
            a.dy += -8 * s * b;
            break;
          }
          case 'shiver': {
            const dec = Math.exp(-3.6 * p);
            a.dx += Math.sin(p * Math.PI * 14) * 18 * s * dec;
            break;
          }
          case 'float': {
            a.dy += -28 * s * Math.sin(p * Math.PI * 2);
            a.dx += 12 * s * Math.sin(p * Math.PI * 2 + .8);
            a.rot += .022 * s * Math.cos(p * Math.PI * 2);
            break;
          }
          case 'spin': {
            a.rot += ease('inout', p) * Math.PI * 2 * (s >= 0 ? 1 : -1);
            a.scale *= 1 + .1 * Math.abs(s) * Math.sin(p * Math.PI);
            break;
          }
          case 'shake_head': {
            const dec = Math.exp(-3.0 * p);
            a.dx += Math.sin(p * Math.PI * 8) * 26 * s * dec;
            a.rot += Math.sin(p * Math.PI * 8) * .045 * s * dec;
            break;
          }
          case 'bounce': {
            const hop = Math.abs(Math.sin(p * Math.PI * 3));
            const dec = 1 - p * 0.6;
            a.dy += -42 * s * hop * dec;
            a.scale *= 1 + 0.04 * s * (1 - hop) * dec;
            break;
          }
          case 'recoil': {
            const snap = Math.min(1, p / 0.14) * (1 - smooth(p, 0.35, 1));
            a.dx += -46 * s * snap;
            a.rot += -0.09 * s * snap;
            a.scale *= 1 - 0.05 * s * snap;
            break;
          }
          case 'bow': {
            const dip = smooth(p, 0, 0.3) * (1 - smooth(p, 0.65, 1));
            a.dy += 56 * s * dip;
            a.rot += 0.08 * s * dip;
            a.scale *= 1 - 0.03 * s * dip;
            break;
          }
          default: break;
        }
      }
      return a;
    }

    const EMO = {
      sweat: { glyph: '💧', color: '#8FD1F5' }, anger: { glyph: '💢', color: '#FF7A7A' }, heart: { glyph: '❤', color: '#FF8FB8' },
      surprise: { glyph: '！', color: '#FFE08A' }, question: { glyph: '？', color: '#C9B8FF' }, exclaim: { glyph: '！', color: '#FFB36B' }, zzz: { glyph: 'Z z z', color: '#B9C6E8' },
    };
    function drawEmo(g, emo, x, y, pal) {
      const def = EMO[emo.kind] || EMO.sweat;
      const inK = smooth(emo.p, 0, .18), outK = 1 - smooth(emo.p, .78, 1);
      g.save();
      g.translate(x, y - 26 * ease('out', inK));
      g.globalAlpha = clamp(inK * outK * (emo.opacity??1), 0, 1);
      const s = .6 + .4 * ease('snap', inK);
      g.scale(s, s);
      g.fillStyle = 'rgba(8,10,14,.55)';
      g.beginPath(); g.arc(0, 0, 44, 0, 7); g.fill();
      g.fillStyle = def.color; g.textAlign = 'center'; g.textBaseline = 'middle';
      g.font = `700 ${/[！？]/.test(def.glyph) ? 54 : 38}px "PingFang SC","Segoe UI Emoji",sans-serif`;
      g.fillText(def.glyph, 0, 2);
      g.restore();
    }

    /* ---------------- 粒子 ---------------- */
    const PETAL = { sakura: ['#FFB7D5', '#FF9CC4', '#FFD3E4'], petal: ['#F7C6D9', '#F4D6E6', '#EFC3CF'], leaf: ['#E0A040', '#C9802E', '#B8702A'] };
    function drawParticles(g, live, t, layer, pal, screenMatrix, worldMatrix) {
      for (const cu of live) {
        if (cu.c.kind !== 'particle') continue;
        const P = cu.c.params;
        if ((P.layer || 'front') !== layer) continue;
        g.save();
        g.setTransform(P.follow==='1' || (P.follow!=='0' && layer==='back') ? worldMatrix : screenMatrix);
        if (num(P.fade,0)>0) g.globalAlpha*=clamp(cu.lt/num(P.fade,1),0,1);
        try {
        const kind = P.preset || 'dust';
        const n = Math.min(600, Math.round(num(P.amount, 40)));
        const size = num(P.size, 1), speed = num(P.speed, 1), wind = num(P.wind, 0);
        const base = cu.c.line * 97 + (layer === 'back' ? 5000 : 0);
        const areas = { full: [0, H], top: [0, H * .55], bottom: [H * .45, H], center: [H * .2, H * .8] };
        const [y0, y1] = areas[P.area || 'full'] || areas.full;
        const span = y1 - y0;
        const tt = cu.lt * speed;
        const tex=P.tex && getImage(MW.S.summary?.mediaAssets?.[P.tex] || P.tex);
        if(tex?.ready){
          const rain=kind.startsWith('rain'), rising=['bubble','firefly','smoke','dandelion','lantern','rune','spores','magic'].includes(kind);
          for(let i=0;i<n;i++){
            const a=seeded(i+base,1), b=seeded(i+base,2), c=seeded(i+base,3);
            const x=mod(a*W+wind*tt*(rain?45:3)+Math.sin(tt*.021+i)*(rain?0:40),W);
            const dy=mod(b*span+tt*(rain?38:1.6)*(.6+c),span);
            const y=rising ? y1-dy : y0+dy;
            const w=(12+18*c)*size,h=w*tex.img.height/Math.max(1,tex.img.width);
            g.drawImage(tex.img,x-w/2,y-h/2,w,h);
          }
          continue;
        }
        if (kind === 'smoke') {
          for (let i = 0; i < n; i++) {
            const r1 = seeded(i + base, 1), r2 = seeded(i + base, 2), r3 = seeded(i + base, 3);
            const x = mod(r1 * W + Math.sin(tt * .01 + i) * 90 + tt * wind * 6, W + 500) - 250;
            const y = H + 200 - mod(r2 * (H + 400) + tt * (1.1 + r3), H + 400);
            const r = (140 + r3 * 200) * size;
            const grad = g.createRadialGradient(x, y, 0, x, y, r);
            grad.addColorStop(0, `rgba(190,195,205,${.16 * (.5 + r1 * .5)})`); grad.addColorStop(1, 'rgba(190,195,205,0)');
            g.fillStyle = grad; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill();
          }
          continue;
        }
        if (kind === 'light') {
          for (let i = 0; i < n; i++) {
            const r1 = seeded(i + base, 1), r2 = seeded(i + base, 2), r3 = seeded(i + base, 3);
            const x = mod(r1 * W + tt * 14 * (.4 + r2), W + 400) - 200;
            const y = y0 + mod(r2 * span + Math.sin(tt * .006 + i) * 120, span);
            const r = (40 + r3 * 90) * size;
            const grad = g.createRadialGradient(x, y, 0, x, y, r);
            grad.addColorStop(0, `rgba(255,240,210,${.14 * (.4 + r1 * .6)})`); grad.addColorStop(1, 'rgba(255,240,210,0)');
            g.fillStyle = grad; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill();
          }
          continue;
        }
        for (let i = 0; i < n; i++) {
          const r1 = seeded(i + base, 1), r2 = seeded(i + base, 2), r3 = seeded(i + base, 3), r4 = seeded(i + base, 4);
          let x, y;
          if (/^rain/.test(kind)) {                       // 雨丝
            x = mod(r1 * (W + 400) + tt * (wind * 70 + 50), W + 400) - 200;
            y = y0 + mod(r2 * span + tt * (34 + r3 * 22), span);
            const len = (26 + r3 * 30) * size;
            g.strokeStyle = `rgba(176,204,230,${.2 + r4 * .3})`; g.lineWidth = (kind === 'rain_l' ? 2 : 1.4) * size;
            g.beginPath(); g.moveTo(x, y); g.lineTo(x - len * .28, y + len); g.stroke();
          } else if (/^snow(?:_[sml])?$/.test(kind)) {
            x = mod(r1 * W + Math.sin(tt * .01 * (.6 + r3) + i) * 40 * size + tt * wind * 12, W);
            y = y0 + mod(r2 * span + tt * (0.9 + r3 * 1.6) * 1.6, span);
            const r = (1.4 + r3 * 3.2) * size;
            g.fillStyle = `rgba(246,249,252,${.3 + r4 * .5})`;
            g.beginPath(); g.arc(x, y, r, 0, 7); g.fill();
          } else if (PETAL[kind]) {
            x = mod(r1 * W + tt * wind * 10 + Math.sin(tt * .02 + i) * 60, W);
            y = y0 + mod(r2 * span + tt * (1.2 + r3) * 1.5, span);
            const rot = tt * .05 * (r4 > .5 ? 1 : -1) + i;
            g.save(); g.translate(x, y); g.rotate(rot);
            g.fillStyle = PETAL[kind][i % 3]; g.globalAlpha = .55 + r4 * .4;
            const w = (kind === 'leaf' ? 15 : 11) * size;
            g.beginPath(); g.ellipse(0, 0, w, w * .48, 0, 0, 7); g.fill();
            g.restore();
          } else if (kind === 'ember' || kind === 'magic') {
            x = r1 * W + Math.sin(tt * .03 + i) * 50;
            y = y1 - mod(r2 * span + tt * (1.5 + r3 * 2), span);
            const r = (1.6 + r3 * 2.6) * size;
            const hue = kind === 'ember' ? (18 + r4 * 18) : (r4 * 360);
            const sat = kind === 'ember' ? 100 : 85;
            const lit = 60 + r1 * 15;
            const a = .4 + r4 * .5;
            // 用双层半透明圆代替高开销 shadowBlur，Canvas2D 帧耗时可降低 10 倍以上。
            g.fillStyle = `hsla(${hue},${sat}%,${lit}%,${(a * .28).toFixed(3)})`;
            g.beginPath(); g.arc(x, y, r * 3.4, 0, 7); g.fill();
            g.fillStyle = `hsla(${hue},${sat}%,${Math.min(92, lit + 14)}%,${a.toFixed(3)})`;
            g.beginPath(); g.arc(x, y, r, 0, 7); g.fill();
          } else if (kind === 'feather') {
            x = mod(r1 * W + tt * wind * 9 + Math.sin(tt * .025 + i * 1.3) * 85, W + 200) - 100;
            y = y0 + mod(r2 * span + tt * (.9 + r3 * .85), span);
            const rot = Math.sin(tt * .03 + i) * .55 + (r4 > .5 ? .2 : -.2);
            const fw = (16 + r3 * 12) * size;
            g.save(); g.translate(x, y); g.rotate(rot);
            g.fillStyle = `rgba(246,250,255,${.48 + r4 * .4})`;
            g.beginPath(); g.ellipse(0, 0, fw, fw * .34, 0, 0, 7); g.fill();
            g.strokeStyle = `rgba(205,222,245,${.35 + r4 * .35})`; g.lineWidth = Math.max(1, 1.3 * size);
            g.beginPath(); g.moveTo(-fw * 1.1, 0); g.lineTo(fw * .9, 0); g.stroke();
            g.restore();
          } else if (kind === 'blood') {
            x = mod(r1 * (W + 400) + tt * (wind * 75 + 56), W + 400) - 200;
            y = y0 + mod(r2 * span + tt * (38 + r3 * 24), span);
            const len = (24 + r3 * 34) * size;
            g.strokeStyle = `rgba(${180 + Math.round(r4 * 55)},22,34,${.35 + r4 * .42})`;
            g.lineWidth = (1.6 + r3 * 1.2) * size;
            g.beginPath(); g.moveTo(x, y); g.lineTo(x - len * .26, y + len); g.stroke();
            if (r4 > .65) {
              g.fillStyle = `rgba(255,96,108,${.35 + r4 * .35})`;
              g.beginPath(); g.arc(x - len * .26, y + len, 1.7 * size, 0, 7); g.fill();
            }
          } else if (kind === 'snow_crystal') {
            x = mod(r1 * W + Math.sin(tt * .014 + i) * 52 * size + tt * wind * 10, W);
            y = y0 + mod(r2 * span + tt * (.75 + r3 * 1.1), span);
            const r = (9 + r3 * 12) * size;
            g.save(); g.translate(x, y); g.rotate(tt * .02 * (r4 > .5 ? 1 : -1) + i);
            g.strokeStyle = `rgba(220,244,255,${.58 + r4 * .38})`; g.lineWidth = Math.max(1.4, 2 * size); g.lineCap = 'round';
            g.beginPath();
            for (let k = 0; k < 3; k++) {
              const ang = k * Math.PI / 3;
              const cx = Math.cos(ang) * r, cy = Math.sin(ang) * r;
              g.moveTo(-cx, -cy); g.lineTo(cx, cy);
              for (const sgn of [-1, 1]) {
                const bx = sgn * cx * .62, by = sgn * cy * .62;
                g.moveTo(bx, by); g.lineTo(bx + Math.cos(ang + .7) * r * .28 * sgn, by + Math.sin(ang + .7) * r * .28 * sgn);
                g.moveTo(bx, by); g.lineTo(bx + Math.cos(ang - .7) * r * .28 * sgn, by + Math.sin(ang - .7) * r * .28 * sgn);
              }
            }
            g.stroke();
            g.fillStyle = `rgba(255,255,255,${.72 + r4 * .25})`;
            g.beginPath(); g.arc(0, 0, r * .2, 0, 7); g.fill();
            g.restore();
          } else if (kind === 'matrix') {
            const colX = Math.floor((r1 * W) / 28) * 28 + 14;
            const streamY = y0 + mod(r2 * (span + 320) + tt * (10 + r3 * 14), span + 320) - 160;
            const segs = 6 + Math.floor(r4 * 6);
            const step = 16 * size;
            for (let k = 0; k < segs; k++) {
              const alpha = (1 - k / segs) * (.55 + r3 * .4);
              g.fillStyle = k === 0 ? `rgba(215,255,235,${alpha.toFixed(3)})` : `rgba(42,242,152,${(alpha * .78).toFixed(3)})`;
              const w = (2 + (k === 0 ? 1.5 : 0)) * size;
              g.fillRect(colX - w * .5, streamY - k * step, w, step * .68);
            }
          } else if (kind === 'dandelion') {
            x = mod(r1 * W + tt * wind * 8 + Math.sin(tt * .018 + i * 1.1) * 70, W + 120) - 60;
            y = y1 - mod(r2 * span + tt * (.6 + r3 * .85), span);
            const r = (9 + r3 * 11) * size;
            g.save(); g.translate(x, y); g.rotate(Math.sin(tt * .02 + i) * .35);
            g.fillStyle = `rgba(255,255,245,${.18 + r4 * .14})`;
            g.beginPath(); g.arc(0, -r * .15, r * 1.15, 0, 7); g.fill();
            g.strokeStyle = `rgba(252,253,255,${.65 + r4 * .3})`; g.lineWidth = Math.max(1.2, 1.6 * size);
            g.beginPath(); g.moveTo(0, r * 1.25); g.lineTo(0, -r * .15);
            for (let k = -3; k <= 3; k++) {
              const ang = -Math.PI / 2 + k * .32;
              g.moveTo(0, -r * .15); g.lineTo(Math.cos(ang) * r, -r * .15 + Math.sin(ang) * r);
            }
            g.stroke();
            g.fillStyle = `rgba(255,246,214,${.88})`;
            g.beginPath(); g.arc(0, r * 1.28, 2.2 * size, 0, 7); g.fill();
            g.restore();
          } else if (kind === 'note') {
            x = mod(r1 * W + tt * wind * 6 + Math.sin(tt * .03 + i) * 44, W);
            y = y1 - mod(r2 * span + tt * (.9 + r3 * .9), span);
            const r = (6 + r3 * 5) * size;
            const col = r4 > .5 ? `rgba(255,214,120,${.5 + r3 * .4})` : `rgba(176,220,255,${.5 + r3 * .4})`;
            g.save(); g.translate(x, y); g.rotate(Math.sin(tt * .04 + i) * .18);
            g.fillStyle = col; g.strokeStyle = col; g.lineWidth = Math.max(1.2, 2.2 * size);
            g.beginPath(); g.ellipse(0, 0, r * .85, r * .6, -.35, 0, 7); g.fill();
            g.beginPath(); g.moveTo(r * .65, -r * .1); g.lineTo(r * .65, -r * 2.7); g.lineTo(r * 1.8, -r * 2.1); g.stroke();
            g.restore();
          } else if (kind === 'bat') {
            x = mod(r1 * (W + 300) + tt * (5.2 + r3 * 4.5) * (wind < 0 ? -1 : 1), W + 300) - 150;
            y = y0 + mod(r2 * span * .72 + Math.sin(tt * .08 + i * 1.9) * 58, span);
            const flap = Math.sin(tt * .36 + i * 2.1);
            const s = (16 + r3 * 18) * size;
            g.save(); g.translate(x, y); if (wind < 0) g.scale(-1, 1);
            g.fillStyle = `rgba(38,28,50,${(.82 + r4 * .16).toFixed(3)})`;
            g.beginPath();
            g.moveTo(0, -s * .28);
            g.lineTo(s * .14, -s * .46); g.lineTo(s * .22, -s * .24);
            g.quadraticCurveTo(s * .58, -s * (.58 + flap * .55), s * 1.32, s * (.06 - flap * .46));
            g.quadraticCurveTo(s * .92, s * .14, s * .72, s * .34);
            g.quadraticCurveTo(s * .46, s * .16, s * .24, s * .38);
            g.lineTo(0, s * .22);
            g.lineTo(-s * .24, s * .38);
            g.quadraticCurveTo(-s * .46, s * .16, -s * .72, s * .34);
            g.quadraticCurveTo(-s * .92, s * .14, -s * 1.32, s * (.06 - flap * .46));
            g.quadraticCurveTo(-s * .58, -s * (.58 + flap * .55), -s * .22, -s * .24);
            g.lineTo(-s * .14, -s * .46);
            g.closePath(); g.fill();
            // 月光轮廓线让暗夜背景下的蝠翼清晰可读，无需 shadowBlur
            g.strokeStyle = `rgba(178,156,220,${(.36 + r4 * .18).toFixed(3)})`;
            g.lineWidth = Math.max(1, s * .055);
            g.beginPath();
            g.moveTo(-s * 1.24, s * (.04 - flap * .42));
            g.quadraticCurveTo(-s * .56, -s * (.52 + flap * .52), 0, -s * .24);
            g.quadraticCurveTo(s * .56, -s * (.52 + flap * .52), s * 1.24, s * (.04 - flap * .42));
            g.stroke();
            if (s > 16) {
              g.fillStyle = 'rgba(255,96,96,.85)';
              g.beginPath(); g.arc(-s * .07, -s * .1, s * .045, 0, 7); g.arc(s * .07, -s * .1, s * .045, 0, 7); g.fill();
            }
            g.restore();
          } else if (kind === 'butterfly') {
            x = mod(r1 * W + tt * wind * 6 + Math.sin(tt * .035 + i * 1.7) * 95, W + 160) - 80;
            y = y0 + mod(r2 * span + Math.cos(tt * .028 + i) * 65 - tt * .45, span);
            const flap = .26 + .74 * Math.abs(Math.sin(tt * .24 + i * 1.4));
            const s = (12 + r3 * 10) * size;
            const hue = 195 + Math.round(r4 * 78);
            g.save(); g.translate(x, y); g.rotate(Math.sin(tt * .04 + i) * .35);
            const halo = g.createRadialGradient(0, 0, 0, 0, 0, s * 2.1);
            halo.addColorStop(0, `hsla(${hue},95%,84%,.32)`);
            halo.addColorStop(0.45, `hsla(${hue},90%,72%,.12)`);
            halo.addColorStop(1, `hsla(${hue},90%,68%,0)`);
            g.fillStyle = halo; g.beginPath(); g.arc(0, 0, s * 2.1, 0, 7); g.fill();
            for (const dir of [-1, 1]) {
              g.fillStyle = `hsla(${hue},94%,82%,.88)`;
              g.beginPath(); g.ellipse(dir * s * .56 * flap, -s * .22, s * .68 * flap, s * .42, dir * -.38, 0, 7); g.fill();
              g.fillStyle = `hsla(${hue + 14},90%,74%,.78)`;
              g.beginPath(); g.ellipse(dir * s * .42 * flap, s * .34, s * .46 * flap, s * .31, dir * .34, 0, 7); g.fill();
              g.fillStyle = 'rgba(255,255,255,.45)';
              g.beginPath(); g.ellipse(dir * s * .48 * flap, -s * .24, s * .28 * flap, s * .14, dir * -.38, 0, 7); g.fill();
            }
            g.fillStyle = `hsla(${hue},45%,24%,.85)`;
            g.fillRect(-Math.max(.8, s * .05), -s * .38, Math.max(1.6, s * .1), s * .78);
            g.restore();
          } else if (kind === 'spores') {
            x = mod(r1 * W + tt * (wind * 7 + 1.2) + Math.sin(tt * .018 + i) * 68, W + 120) - 60;
            y = y1 - mod(r2 * span + tt * (.45 + r3 * .65), span);
            const pulse = .38 + .62 * Math.abs(Math.sin(tt * .045 + i * 1.5));
            const r = (4.2 + r3 * 6.5) * size;
            const sg = g.createRadialGradient(x, y, 0, x, y, r * 3.4);
            sg.addColorStop(0, `rgba(226,255,232,${(pulse * .95).toFixed(3)})`);
            sg.addColorStop(0.24, `rgba(132,255,186,${(pulse * .62).toFixed(3)})`);
            sg.addColorStop(0.55, `rgba(62,226,154,${(pulse * .18).toFixed(3)})`);
            sg.addColorStop(1, 'rgba(42,190,128,0)');
            g.fillStyle = sg; g.beginPath(); g.arc(x, y, r * 3.4, 0, 7); g.fill();
            g.fillStyle = `rgba(242,255,244,${(pulse * .92).toFixed(3)})`;
            g.beginPath(); g.arc(x, y, Math.max(1.2, r * .46), 0, 7); g.fill();
          } else if (kind === 'confetti') {
            x = mod(r1 * W + tt * wind * 9 + Math.sin(tt * .045 + i * 1.7) * 72, W + 120) - 60;
            y = y0 + mod(r2 * span + tt * (2.6 + r3 * 2.2), span);
            const flip = Math.abs(Math.sin(tt * .16 + i));
            const cw = (10 + r3 * 11) * size, ch = cw * (.3 + .48 * flip);
            const cols = ['#ff5c7a', '#ffd166', '#56e39f', '#62b6ff', '#c78cff', '#ff9f5a'];
            g.save(); g.translate(x, y); g.rotate(tt * .09 * (r4 > .5 ? 1 : -1) + i);
            g.fillStyle = cols[Math.floor(r4 * cols.length) % cols.length];
            g.fillRect(-cw * .5, -ch * .5, cw, ch);
            if (flip > .74) {
              g.fillStyle = 'rgba(255,255,255,.32)';
              g.fillRect(-cw * .5, -ch * .5, cw, ch * .35);
            }
            g.restore();
          } else if (kind === 'lantern') {
            x = mod(r1 * W + tt * wind * 4 + Math.sin(tt * .02 + i * 1.9) * 52, W + 160) - 80;
            y = y1 - mod(r2 * span + tt * (.65 + r3 * .85), span);
            const s = (16 + r3 * 22) * size;
            const flick = .86 + .14 * Math.sin(tt * .12 + i * 2.7);
            const lg = g.createRadialGradient(x, y, s * .15, x, y, s * 2.7 * flick);
            lg.addColorStop(0, 'rgba(255,236,162,.62)');
            lg.addColorStop(.38, 'rgba(255,152,58,.24)');
            lg.addColorStop(1, 'rgba(255,112,32,0)');
            g.fillStyle = lg; g.beginPath(); g.arc(x, y, s * 2.7 * flick, 0, 7); g.fill();
            g.save(); g.translate(x, y); g.rotate(Math.sin(tt * .03 + i) * .09);
            const bg = g.createLinearGradient(0, -s * .95, 0, s * .65);
            bg.addColorStop(0, '#fff2bc'); bg.addColorStop(.45, '#ffba52'); bg.addColorStop(1, '#d45a28');
            g.fillStyle = bg;
            g.beginPath();
            g.moveTo(-s * .52, -s * .85);
            g.quadraticCurveTo(0, -s * 1.05, s * .52, -s * .85);
            g.quadraticCurveTo(s * .66, 0, s * .36, s * .62);
            g.lineTo(-s * .36, s * .62);
            g.quadraticCurveTo(-s * .66, 0, -s * .52, -s * .85);
            g.closePath(); g.fill();
            g.fillStyle = 'rgba(255,248,220,.9)';
            g.beginPath(); g.arc(0, s * .42, s * .14 * flick, 0, 7); g.fill();
            g.restore();
          } else if (kind === 'ash') {
            x = mod(r1 * W + tt * (wind * 11 + 1.4) + Math.sin(tt * .03 + i * 2.1) * 44, W + 100) - 50;
            y = y0 + mod(r2 * span + tt * (1.2 + r3 * 1.8), span);
            const s = (3.5 + r3 * 6.5) * size;
            g.save(); g.translate(x, y); g.rotate(tt * .05 * (r4 > .5 ? 1 : -1) + i);
            const glowing = r4 > .82;
            if (glowing) {
              const eg = g.createRadialGradient(0, 0, 0, 0, 0, s * 2.1);
              eg.addColorStop(0, 'rgba(255,168,84,.85)');
              eg.addColorStop(.45, 'rgba(220,76,34,.32)');
              eg.addColorStop(1, 'rgba(180,40,18,0)');
              g.fillStyle = eg; g.beginPath(); g.arc(0, 0, s * 2.1, 0, 7); g.fill();
              g.fillStyle = '#ffd59a';
            } else {
              g.fillStyle = `rgba(${132 + Math.round(r3 * 55)},${126 + Math.round(r3 * 50)},${124 + Math.round(r3 * 45)},${(.38 + r4 * .42).toFixed(3)})`;
            }
            g.beginPath(); g.ellipse(0, 0, s, s * (.35 + .35 * Math.abs(Math.sin(tt * .09 + i))), 0, 0, 7); g.fill();
            g.restore();
          } else if (kind === 'bubble') {
            x = mod(r1 * W + tt * wind * 5 + Math.sin(tt * .026 + i * 1.6) * 58, W + 120) - 60;
            y = y1 - mod(r2 * span + tt * (.75 + r3 * 1.15), span);
            const r = (9 + r3 * 22) * size * (.92 + .08 * Math.sin(tt * .08 + i));
            const hue = 185 + Math.round(r4 * 125);
            const bg = g.createRadialGradient(x - r * .28, y - r * .3, r * .1, x, y, r);
            bg.addColorStop(0, 'rgba(255,255,255,.26)');
            bg.addColorStop(.68, `hsla(${hue},80%,82%,.08)`);
            bg.addColorStop(.92, `hsla(${hue + 40},92%,84%,.42)`);
            bg.addColorStop(1, `hsla(${hue - 30},90%,88%,.05)`);
            g.fillStyle = bg; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill();
            g.strokeStyle = `hsla(${hue},90%,88%,.52)`; g.lineWidth = Math.max(1, r * .07);
            g.beginPath(); g.arc(x, y, r, 0, 7); g.stroke();
            g.fillStyle = 'rgba(255,255,255,.78)';
            g.beginPath(); g.ellipse(x - r * .34, y - r * .34, r * .22, r * .11, -.75, 0, 7); g.fill();
          } else if (kind === 'rune') {
            x = mod(r1 * W + tt * wind * 3 + Math.sin(tt * .022 + i * 2.1) * 42, W + 120) - 60;
            y = y1 - mod(r2 * span + tt * (.48 + r3 * .65), span);
            const s = (12 + r3 * 14) * size;
            const pulse = .35 + .65 * Math.abs(Math.sin(tt * .05 + i * 1.7));
            const warm = r4 > .48;
            const rgb = warm ? '255,214,122' : '116,232,255';
            const rg = g.createRadialGradient(x, y, 0, x, y, s * 2.1);
            rg.addColorStop(0, `rgba(${rgb},${(pulse * .34).toFixed(3)})`);
            rg.addColorStop(1, `rgba(${rgb},0)`);
            g.fillStyle = rg; g.beginPath(); g.arc(x, y, s * 2.1, 0, 7); g.fill();
            g.save(); g.translate(x, y); g.rotate(tt * .018 * (warm ? 1 : -1) + i);
            g.strokeStyle = `rgba(${rgb},${(pulse * .88).toFixed(3)})`; g.lineWidth = Math.max(1.4, s * .09);
            g.beginPath(); g.arc(0, 0, s, 0, 7); g.stroke();
            g.beginPath(); g.moveTo(0, -s * .78); g.lineTo(s * .78, 0); g.lineTo(0, s * .78); g.lineTo(-s * .78, 0); g.closePath(); g.stroke();
            g.fillStyle = `rgba(255,252,240,${(pulse * .92).toFixed(3)})`;
            g.beginPath(); g.arc(0, 0, Math.max(1.5, s * .14), 0, 7); g.fill();
            g.restore();
          } else if (kind === 'thunder_spark') {
            const tick = Math.floor(tt * .42) + i * 11;
            const active = seeded(tick, 601) > .42;
            if (active) {
              x = mod(r1 * W + tt * wind * 6 + (seeded(tick, 602) - .5) * 260, W);
              y = y0 + mod(r2 * span + (seeded(tick, 603) - .5) * 180, span);
              const s = (16 + r3 * 28) * size;
              const ang = seeded(tick, 604) * Math.PI * 2;
              const bg = g.createRadialGradient(x, y, 0, x, y, s * 1.4);
              bg.addColorStop(0, 'rgba(182,234,255,.55)');
              bg.addColorStop(1, 'rgba(80,170,255,0)');
              g.fillStyle = bg; g.beginPath(); g.arc(x, y, s * 1.4, 0, 7); g.fill();
              g.strokeStyle = 'rgba(220,248,255,.94)'; g.lineWidth = Math.max(1.8, s * .09); g.lineCap = 'round'; g.lineJoin = 'round';
              g.beginPath(); g.moveTo(x, y);
              let cx = x, cy = y;
              for (let seg = 1; seg <= 3; seg++) {
                const jag = (seeded(tick * 7 + seg, 605) - .5) * s * .65;
                cx += Math.cos(ang) * (s * .48) - Math.sin(ang) * jag;
                cy += Math.sin(ang) * (s * .48) + Math.cos(ang) * jag;
                g.lineTo(cx, cy);
              }
              g.stroke();
            }
          } else if (kind === 'meteor') {
            const cycle = 75 + r3 * 65;
            const localT = mod(tt + i * 29.7, cycle);
            const p = localT / Math.min(26, cycle * .55);
            if (p <= 1.2) {
              const sx = r1 * (W + 300) + 120 - p * (520 + r3 * 460);
              const sy = r2 * (H * .58) - 40 + p * (260 + r4 * 210);
              const len = (140 + r3 * 180) * size;
              const fade = Math.sin(Math.min(1, p) * Math.PI);
              const tx = sx + len * .88, ty = sy - len * .48;
              const mg = g.createLinearGradient(sx, sy, tx, ty);
              mg.addColorStop(0, `rgba(255,250,232,${(.95 * fade).toFixed(3)})`);
              mg.addColorStop(.32, `rgba(176,220,255,${(.58 * fade).toFixed(3)})`);
              mg.addColorStop(1, 'rgba(140,180,255,0)');
              g.strokeStyle = mg; g.lineWidth = (2.6 + r3 * 2.8) * size; g.lineCap = 'round';
              g.beginPath(); g.moveTo(sx, sy); g.lineTo(tx, ty); g.stroke();
              const hg = g.createRadialGradient(sx, sy, 0, sx, sy, 14 * size);
              hg.addColorStop(0, `rgba(255,255,244,${(.95 * fade).toFixed(3)})`);
              hg.addColorStop(1, 'rgba(180,225,255,0)');
              g.fillStyle = hg; g.beginPath(); g.arc(sx, sy, 14 * size, 0, 7); g.fill();
            }
          } else if (kind === 'talisman') {
            x = mod(r1 * W + tt * wind * 8 + Math.sin(tt * .045 + i * 1.9) * 86, W + 120) - 60;
            y = y0 + mod(r2 * span + tt * (1.8 + r3 * 1.8), span);
            const tw = (12 + r3 * 7) * size, th = tw * 2.6;
            const twist = Math.cos(tt * .08 + i * 1.7);
            g.save(); g.translate(x, y); g.rotate(Math.sin(tt * .04 + i) * .55); g.scale(Math.max(.22, Math.abs(twist)), 1);
            g.fillStyle = '#f4cf66'; g.fillRect(-tw / 2, -th / 2, tw, th);
            g.strokeStyle = '#9c221e'; g.lineWidth = Math.max(1, tw * .12);
            g.strokeRect(-tw * .36, -th * .42, tw * .72, th * .84);
            g.beginPath(); g.moveTo(0, -th * .32); g.lineTo(0, th * .3);
            g.moveTo(-tw * .24, -th * .12); g.lineTo(tw * .24, -th * .12);
            g.moveTo(-tw * .2, th * .1); g.lineTo(tw * .2, th * .1); g.stroke();
            g.restore();
          } else if (kind === 'gold_coin') {
            x = mod(r1 * W + tt * wind * 7 + Math.sin(tt * .05 + i) * 32, W + 80) - 40;
            y = y0 + mod(r2 * span + tt * (5.2 + r3 * 4.2), span);
            const cr = (9 + r3 * 7) * size;
            const flip = Math.cos(tt * .18 + i * 2.3);
            g.save(); g.translate(x, y); g.rotate(tt * .06 * (r4 > .5 ? 1 : -1) + i);
            g.fillStyle = flip > 0 ? '#ffd85c' : '#d69824';
            g.beginPath(); g.ellipse(0, 0, cr * Math.max(.2, Math.abs(flip)), cr, 0, 0, 7); g.fill();
            g.strokeStyle = '#fff5bd'; g.lineWidth = Math.max(1, cr * .16); g.stroke();
            if (Math.abs(flip) > .45) {
              g.fillStyle = 'rgba(130,80,10,.55)';
              g.fillRect(-cr * .22 * Math.abs(flip), -cr * .22, cr * .44 * Math.abs(flip), cr * .44);
            }
            g.restore();
          } else if (kind === 'glass_shard') {
            x = mod(r1 * W + tt * (wind * 12 + 2.5) + Math.sin(tt * .06 + i) * 40, W + 100) - 50;
            y = y0 + mod(r2 * span + tt * (4.6 + r3 * 4.5), span);
            const s = (10 + r3 * 18) * size;
            const glint = .55 + .45 * Math.abs(Math.sin(tt * .16 + i * 2.9));
            g.save(); g.translate(x, y); g.rotate(tt * .11 * (r4 > .5 ? 1 : -1) + i);
            g.fillStyle = `rgba(218,244,255,${(.32 + glint * .48).toFixed(3)})`;
            g.strokeStyle = `rgba(255,255,255,${(.72 + glint * .25).toFixed(3)})`;
            g.lineWidth = Math.max(1, s * .08);
            g.beginPath();
            g.moveTo(-s * .8, -s * .18); g.lineTo(s * .15, -s * .65);
            g.lineTo(s * .95, s * .25); g.lineTo(-s * .25, s * .42); g.closePath();
            g.fill(); g.stroke();
            g.restore();
          } else if (kind === 'ink_petal') {
            x = mod(r1 * W + tt * (wind * 10 - 2.6) + Math.sin(tt * .045 + i * 1.6) * 58, W + 100) - 50;
            y = y0 + mod(r2 * span + tt * (1.8 + r3 * 1.9), span);
            const s = (9 + r3 * 9) * size;
            g.save(); g.translate(x, y); g.rotate(tt * .065 + i * 1.3);
            g.fillStyle = r4 > .4 ? 'rgba(26,18,34,.92)' : 'rgba(64,16,32,.9)';
            g.strokeStyle = 'rgba(220,56,92,.58)'; g.lineWidth = Math.max(1, s * .11);
            g.beginPath(); g.ellipse(0, 0, s, s * .48, 0, 0, 7); g.fill(); g.stroke();
            g.restore();
          } else if (kind === 'maple') {
            x = mod(r1 * W + tt * (wind * 9 + 1.8) + Math.sin(tt * .038 + i * 2.2) * 76, W + 120) - 60;
            y = y0 + mod(r2 * span + tt * (2.0 + r3 * 1.8), span);
            const s = (11 + r3 * 11) * size;
            g.save(); g.translate(x, y); g.rotate(tt * .055 * (r4 > .5 ? 1 : -1) + i);
            g.fillStyle = ['#d62828', '#e84a28', '#c41e3a', '#f07138'][Math.floor(r4 * 4) % 4];
            g.beginPath();
            for (let k = 0; k < 10; k++) {
              const a = (k / 10) * Math.PI * 2 - Math.PI / 2;
              const rad = k % 2 === 0 ? s : s * .46;
              if (k === 0) g.moveTo(Math.cos(a) * rad, Math.sin(a) * rad);
              else g.lineTo(Math.cos(a) * rad, Math.sin(a) * rad);
            }
            g.closePath(); g.fill();
            g.restore();
          } else if (kind === 'snow_storm') {
            const dx = (wind >= 0 ? 1 : -1) * (10 + Math.abs(wind) * 8);
            x = mod(r1 * W + tt * dx * (0.9 + r3 * .8), W + 80) - 40;
            y = y0 + mod(r2 * span + tt * (9 + r3 * 7), span);
            const r = (2.4 + r3 * 4.2) * size;
            g.strokeStyle = `rgba(232,246,255,${(.32 + r4 * .42).toFixed(3)})`;
            g.lineWidth = Math.max(1, r * .65); g.lineCap = 'round';
            g.beginPath(); g.moveTo(x, y); g.lineTo(x - dx * 1.15, y - 14 * size); g.stroke();
            g.fillStyle = `rgba(255,255,255,${(.65 + r4 * .35).toFixed(3)})`;
            g.beginPath(); g.arc(x, y, r, 0, 7); g.fill();
          } else if (kind === 'firefly') {
            x = r1 * W + Math.sin(tt * .013 * (.7 + r3) + i * 1.7) * 140;
            y = y0 + mod(r2 * span + Math.cos(tt * .017 * (.6 + r4) + i) * 70, span);
            const a = .12 + .88 * Math.abs(Math.sin(tt * .05 * (.6 + r3) + i));
            g.fillStyle = `rgba(214,255,150,${a * .35})`; g.beginPath(); g.arc(x, y, 9 * size, 0, 7); g.fill();
            g.fillStyle = `rgba(240,255,200,${a})`; g.beginPath(); g.arc(x, y, 2.6 * size, 0, 7); g.fill();
          } else if (kind === 'sparkle' || kind === 'star') {
            x = r1 * W; y = y0 + r2 * span;
            const a = .1 + .9 * Math.abs(Math.sin(tt * .09 * (.6 + r3) + i));
            const r = (kind === 'star' ? 2.2 : 3.4) * size * (.6 + r4 * .8);
            g.strokeStyle = `rgba(255,250,225,${a})`; g.lineWidth = 1.6; g.lineCap = 'round';
            g.beginPath(); g.moveTo(x - r * 2.6, y); g.lineTo(x + r * 2.6, y); g.moveTo(x, y - r * 2.6); g.lineTo(x, y + r * 2.6); g.stroke();
            g.fillStyle = `rgba(255,255,255,${a})`; g.beginPath(); g.arc(x, y, r * .7, 0, 7); g.fill();
          } else {                                        // dust：光束里慢慢浮动的细屑
            x = mod(r1 * W + tt * wind * 8 + Math.sin(tt * .01 + i) * 30, W);
            y = y0 + mod(r2 * span + tt * .18 * (0.6 + r3), span);
            g.fillStyle = `rgba(255,226,180,${.12 + r4 * .3})`;
            g.beginPath(); g.arc(x, y, (.9 + r3 * 2) * size, 0, 7); g.fill();
          }
        }
        } finally {g.restore();}
      }
    }

    return { actFor, drawEmo, drawParticles };
  }

  MW.Features.Stage.createSceneEffects = createSceneEffects;
})();
