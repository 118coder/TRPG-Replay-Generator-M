/* Layer: feature (stage)
 * Responsibility: Cue-driven actor actions (actFor), emotion badges and particle systems (front/back layers).
 * Depends on: injected ctx { W, H, MW, clamp, seeded, smooth, num, ease, getImage }.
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
    function drawParticles(g, live, t, layer, pal, screenMatrix, worldMatrix) {
      for (const cu of live) {
        if (cu.c.kind !== 'particle') continue;
        const P = cu.c.params;
        if ((P.layer || 'front') !== layer) continue;
        const fade = num(P.fade, 0), alpha = fade > 0 ? clamp(cu.lt / fade, 0, 1) : 1;
        if (alpha <= 0) continue;
        const tex = P.tex && getImage(MW.S.summary?.mediaAssets?.[P.tex] || P.tex);
        g.save();
        try {
          g.setTransform(P.follow === '1' || (P.follow !== '0' && layer === 'back') ? worldMatrix : screenMatrix);
          g.globalAlpha *= alpha;
          MW.Rules.particleFrame(g, W, H, P.preset || 'dust', num(P.amount, 40), num(P.size, 1),
            num(P.wind, 0), cu.lt * num(P.speed, 1), cu.c.line * 97 + (layer === 'back' ? 5000 : 0),
            P.area, tex?.ready ? tex.img : null);
        } finally {
          g.restore();
        }
      }
    }

    return { actFor, drawEmo, drawParticles };
  }

  MW.Features.Stage.createSceneEffects = createSceneEffects;
})();
