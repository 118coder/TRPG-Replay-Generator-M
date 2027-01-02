/* Layer: feature (stage)
 * Responsibility: Scene frame compositor (`drawScene`) respecting config.zorder phases, transitions, cross-blends, actor/bubble layers, mattes, overlays, and foreground weather/particles.
 * Depends on: injected ctx from stage.js controller.
 * Exposes: MW.Features.Stage.createStageScene(ctx) -> { drawScene }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStageScene(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      W, H, StageDomain, clamp, num,
      getProofing, getBctx, getSuppressText, getDrag,
      liveCues, frameAt,
      hasSeparateDialogTransitions, dialogLayerTransition, crossBlendFactors,
      placementAlphaFor, stillLine, transitionAlphaAt,
      layerAllowed, layerAllowedFor, spriteLayer, bubbleLayer, isActorLayer, isPersistentActor,
      paintBg, paintBlurredBackground, videoLayer, imageLayer,
      drawParticles, drawWeather, drawSprite, drawEmo, drawProp, drawBubble,
      drawReplay, drawTitleFx, drawTitle, paintMattes,
    } = ctx;

    /* ---------------- 组合一帧（舞台内的画面） ---------------- */
    function drawScene(g, scene, seg, t, pal, prevScene, prevSeg, transP, fx) {
      const proofing = getProofing(), bctx = getBctx(), suppressText = getSuppressText();
      const live = fx && fx.live ? fx.live : liveCues(seg, t);
      const main = !proofing && g === bctx;
      const activeDrag = getDrag();
      const frame = frameAt(seg, t, live, main && activeDrag?.seg === seg ? activeDrag : null);
      const { rig, arranged, primary, bubbles, camera, bgShake } = frame, t0 = seg.stmtStart ?? seg.start;
      const lineStart = seg.stmtStart ?? seg.start, lineEnd = seg.stmtEnd ?? seg.end;
      const separateTr = hasSeparateDialogTransitions(seg);
      const amTr = dialogLayerTransition(seg, 'am');
      const bbTr = dialogLayerTransition(seg, 'bb');
      const tlSegs = MW.S.tl?.segments || [];
      const partnerFrameCache = new Map();
      const partnerFrameAt = (cross) => {
        const ps = tlSegs[cross?.partner];
        if (!ps || !ps.scene) return null;
        if (!partnerFrameCache.has(cross.partner)) partnerFrameCache.set(cross.partner, frameAt(ps, t, liveCues(ps, t)));
        return { seg: ps, frame: partnerFrameCache.get(cross.partner) };
      };
      const crossDataFor = (cross, kind) => {
        if (!cross || t < (cross.start ?? 0) || t >= (cross.end ?? 0)) return null;
        const partner = partnerFrameAt(cross);
        if (!partner) return null;
        const selfIsNew = cross.role === 'to';
        const oldSeg = selfIsNew ? partner.seg : seg;
        const newSeg = selfIsNew ? seg : partner.seg;
        const oldFrame = selfIsNew ? partner.frame : frame;
        const newFrame = selfIsNew ? frame : partner.frame;
        const newTr = cross.transition || dialogLayerTransition(newSeg, kind) || {};
        const oldTr = dialogLayerTransition(oldSeg, kind) || {};
        const factors = crossBlendFactors(cross, oldTr, newTr, t);
        return { cross, oldSeg, newSeg, oldFrame, newFrame, oldFactor: factors.old, newFactor: factors.new };
      };
      const amCross = crossDataFor(seg.amCross, 'am');
      const bbCross = crossDataFor(seg.bbCross, 'bb');
      const screenMatrix = g.getTransform();
      g.save(); g.setTransform(screenMatrix.multiply(camera));

      const lens = scene.lens || {};
      const bgblur = Math.max(num(lens.bgblur, 0) > .01 ? num(lens.bgblur, 0) : 0, (rig?.bgBlur || 0) / 9);
      const paint = (bg, s) => {
        if (bgblur > 0) {                                  // 背景虚化：背景单独画一层再模糊，立绘保持清楚
          paintBlurredBackground(g, bgblur, bg, t, pal, s, paintBg);
        } else paintBg(g, bg, t, pal, s);
      };

      // 背景已改由 zorder 的 BG2/BG1 阶段绘制：BG2=当前/起始背景，BG1=转场叠化中的新背景（与 Echo 时间轴一致）。
      // 只有真正的 <background> 切换或显式转场效果才触发背景过渡，避免对白行的立绘/气泡过渡劫持背景引起闪烁。
      const isBgTransitionSeg = (seg.kind === 'place' && /^<background\b/i.test(String(seg.raw || '').trim())) || !!(seg.transition && seg.transition.effect);
      const bgChanged = !!(isBgTransitionSeg && prevScene && transP < 1 && prevScene.background && scene.background && prevScene.background.key !== scene.background.key);
      let worldMatrix = screenMatrix.multiply(camera);
      const withWorldTransform = (fn, baseMatrix = null) => {
        g.save(); g.setTransform(baseMatrix || screenMatrix.multiply(camera));
        if (rig) g.transform(rig.bz, 0, 0, rig.bz, rig.bx, rig.by);
        try { fn(); } finally { g.restore(); }
      };
      // 只震背景时，只有背景层带位移，立绘/气泡保持不动。
      const bgCamera = bgShake ? screenMatrix.translate(bgShake.dx, bgShake.dy).multiply(camera) : null;
      const trInfo = seg.transition || {};
      const trMethod = String(trInfo.method || 'replace');
      const trMode = (() => {
        const head = trMethod.split('_')[0].toLowerCase();
        if (head === 'white' || head === 'push' || head === 'cover') return head;
        const am = String(trInfo.alphaMode || '').toLowerCase();
        if (am === 'replace' || am === 'delay' || am === 'black' || am === 'cross') return am;
        return head || 'replace';
      })();
      const trE = bgChanged ? StageDomain.echoEase(trInfo.formula, transP) : 1;
      const paintBgLayer = (key) => withWorldTransform(() => {
        const oldBg = prevScene && prevScene.background;
        const newBg = scene.background;
        if (bgChanged) {
          // Echo ScriptParser.py:1972-2015：按 alphaMode/方法主类决定 BG2(旧)/BG1(新或色层) 的绘制，兼容复合方法名（如 black_static、replace_static）。
          switch (trMode) {
            case 'replace':
              if (key === 'BG2' && newBg) paint(newBg, seg);
              break;
            case 'delay':
              if (key === 'BG2' && oldBg) paint(oldBg, prevSeg);
              break;
            case 'black':
            case 'white':
              if (key === 'BG2') {
                // 按缓动后的进度 trE 在遮罩不透明度恰达 1.0 时切图，避免非线性缓动造成跳闪。
                const useNew = trE >= .5;
                const bg = useNew ? newBg : oldBg;
                if (bg) paint(bg, useNew ? seg : prevSeg);
              } else if (key === 'BG1') {
                const v = -100 + 200 * trE;
                g.globalAlpha = clamp((100 - Math.abs(v)) / 100, 0, 1);
                paint({ key: trMode }, seg);
                g.globalAlpha = 1;
              }
              break;
            case 'push':
              if (key === 'BG2' && oldBg) { g.save(); g.translate(-W * trE, 0); paint(oldBg, prevSeg); g.restore(); }
              else if (key === 'BG1' && newBg) { g.save(); g.translate(W * (1 - trE), 0); paint(newBg, seg); g.restore(); }
              break;
            case 'cover':
              if (key === 'BG2' && oldBg) paint(oldBg, prevSeg);
              else if (key === 'BG1' && newBg) { g.save(); g.translate(W * (1 - trE), 0); paint(newBg, seg); g.restore(); }
              break;
            default:
              if (key === 'BG2' && oldBg) paint(oldBg, prevSeg);
              else if (key === 'BG1' && newBg) { g.globalAlpha = trE; paint(newBg, seg); g.globalAlpha = 1; }
          }
        } else if (key === 'BG2' && newBg) {
          paint(newBg, seg);
        }
      }, bgCamera);
      const drawBackEffects = () => withWorldTransform(() => {
        // 立绘后面的视频和粒子 / 天气
        videoLayer(g, live, t, 'back');
        worldMatrix = g.getTransform();
        drawParticles(g, live, t, 'back', pal, screenMatrix, worldMatrix);
        drawWeather(g, scene.weather, t, pal);
      });

      const fixed = frame.beat === 1 ? screenMatrix : screenMatrix.multiply(frame.pulse.inverse());
      const actorBase = screenMatrix.multiply(camera);
      const showBg = layerAllowed('bg');
      const showFx = layerAllowed('fx');
      // 立绘 / 表情按 Am1…Am10 / AmS1…AmS8 逐槽位绘制
      const paintActorList = (list, srcSeg, layer, opts = {}) => {
        const srcSpeakers = srcSeg?.dialogue?.speakers || [];
        const srcPrimary = srcSpeakers[0]?.name || primary;
        list.forEach((sp) => {
          if (layer && spriteLayer(sp) !== layer) return;
          const iv = MW.FrameLayout.ivState ? MW.FrameLayout.ivState(sp, t) : { alphaMul: 1, dim: 1, blur: 0, portrait: sp.portrait };
          let alpha = sp.alpha * iv.alphaMul;
          const ivManages = !!(sp.interactive && (sp.interactive.enterDur > 0 || sp.interactive.role === 'exiting'));
          if (!opts.cross) {
            for (const { c, lt } of live) {
              if (c.kind === 'alpha' && c.id === 'line.fade' && c.line === seg.line && c.target === sp.name && c.frames > 0) {
                alpha *= MW.fadeOpacity(c, lt);
              }
            }
            if (!ivManages) {
              if (sp.persistent) {
                // 常驻立绘 (AmS) 的放置切换区间在等待/背景等非对白段同样生效。
                if (Array.isArray(seg.placementAm)) {
                  alpha *= placementAlphaFor(seg, 'am', Number(sp.slot) || 0, t);
                } else if (!separateTr && prevScene && transP < 1) {
                  const inPrev = (prevScene.sprites || []).some((p) => p.name === sp.name && p.portrait === (iv.portrait || sp.portrait));
                  if (!inPrev) alpha *= transP;
                }
              } else if (separateTr) {
                if (amTr && (amTr.frames || 0) > 0 && !stillLine(seg, t)) {
                  alpha *= transitionAlphaAt(amTr, t, lineStart, lineEnd);
                }
              } else if (prevScene && transP < 1) {
                const inPrev = (prevScene.sprites || []).some((p) => p.name === sp.name && p.portrait === (iv.portrait || sp.portrait));
                if (!inPrev) alpha *= transP;
              }
            }
          }
          if (opts.alphaScale != null) alpha *= opts.alphaScale;
          const featured = sp.interactive ? sp.interactive.role === 'active' : (srcSpeakers.length > 1 && srcSpeakers.some((s) => s.name === sp.name) ? sp.name === srcPrimary : sp.primary);
          const soft = rig?.soften(sp.name);
          g.save(); g.setTransform(g.getTransform().multiply(sp.local));
          const filters = [];
          const totalBlur = (soft || 0) + (iv.blur || 0);
          if (totalBlur > 0.05) filters.push(`blur(${totalBlur.toFixed(1)}px)`);
          if (iv.dim < 0.995) filters.push(`brightness(${iv.dim.toFixed(3)})`);
          if (filters.length) g.filter = filters.join(' ');
          const srcLine = srcSeg?.line ?? seg.line;
          const srcStart = srcSeg?.stmtStart ?? srcSeg?.start ?? lineStart;
          drawSprite(g, { ...sp, portrait: iv.portrait || sp.portrait, alpha, primary: featured }, pal, t, srcLine, srcLine === MW.S.selection.line, sp.act, srcStart);
          g.restore();
        });
      };
      const paintActorEmos = (list, layer) => {
        for (const sp of list) if ((!layer || spriteLayer(sp) === layer) && sp.act?.emo) {
          const b = sp.moving; drawEmo(g, sp.act.emo, b.x + b.w * .8, b.y + 20, pal);
        }
      };
      const drawActors = (layer) => {
        if (layer && !layerAllowedFor(isPersistentActor(layer) ? 'ams' : 'am', layer)) return;
        g.save(); g.setTransform(actorBase);
        if (rig) g.transform(rig.z, 0, 0, rig.z, rig.tx, rig.ty);
        const crossLayer = !!(amCross && layer && isActorLayer(layer) && !isPersistentActor(layer));
        if (crossLayer) {
          // 回声 cross_mark：前半旧 -> 新、后半新 <- 旧，两半都先画旧画面再叠新画面。
          paintActorList(amCross.oldFrame.arranged, amCross.oldSeg, layer, { cross: true, alphaScale: amCross.oldFactor });
          paintActorList(amCross.newFrame.arranged, amCross.newSeg, layer, { cross: true, alphaScale: amCross.newFactor });
          paintActorEmos(amCross.newFrame.arranged, layer);
        } else {
          paintActorList(arranged, seg, layer, { alphaScale: 1 });
          paintActorEmos(arranged, layer);
        }
        g.restore();
      };
      const drawProps = () => {
        if (!(scene.props || []).length) return;
        g.save(); g.setTransform(actorBase);
        if (rig) g.transform(rig.z, 0, 0, rig.z, rig.tx, rig.ty);
        (scene.props || []).forEach((p) => drawProp(g, p, pal));
        g.restore();
      };
      const bubbleMatchesLayer = (b, layer) => {
        if (layer === 'Bb') return !b.persistent;
        if (layer === 'BbS') return !!b.persistent;
        return bubbleLayer(b) === layer;
      };
      const drawBubbles = (layer) => {
        if (suppressText) return;
        if (!layerAllowedFor(layer === 'Bb' ? 'bb' : 'bbs', layer)) return;
        g.save(); g.setTransform(fixed);
        if (bbCross && layer === 'Bb') {
          (bbCross.oldFrame.bubbles || []).filter((b) => bubbleMatchesLayer(b, layer)).forEach((b) => drawBubble(g, b, bbCross.oldSeg, pal, t, bbCross.oldFactor));
          (bbCross.newFrame.bubbles || []).filter((b) => bubbleMatchesLayer(b, layer)).forEach((b) => drawBubble(g, b, bbCross.newSeg, pal, t, bbCross.newFactor));
        } else {
          bubbles.filter((b) => bubbleMatchesLayer(b, layer)).forEach((b) => drawBubble(g, b, seg, pal, t));
        }
        g.restore();
      };
      // 回声工坊 OutputType.render：严格按 config.zorder 从下到上逐层绘制。
      // BG2/BG1、Am1…Am10、AmS1…AmS8、Bb、BbS1…BbS8 各占独立阶段，任意排列都按顺序执行。
      const phases = MW.EchoOrder?.stagePhases?.(MW.S.doc) || [
        { key: 'BG2' }, { key: 'BG1' }, { key: 'Am3' }, { key: 'Am2' }, { key: 'Am1' }, { key: 'AmS' }, { key: 'Bb' }, { key: 'BbS' }];
      const hasBgPhase = phases.some((p) => p.key === 'BG2' || p.key === 'BG1');
      if (showBg && (!scene.background || !hasBgPhase) && !fx?.transparent) withWorldTransform(() => {
        g.fillStyle = '#000000'; g.fillRect(0, 0, W, H);
      });
      let lastBgPos = -1, lastActorPos = -1, lastEnabledPersistentActorPos = -1, lastEnabledActorPos = -1;
      phases.forEach((p, i) => {
        if (p.key === 'BG2' || p.key === 'BG1') lastBgPos = i;
        if (isActorLayer(p.key)) {
          lastActorPos = i;
          if (layerAllowedFor(isPersistentActor(p.key) ? 'ams' : 'am', p.key)) {
            lastEnabledActorPos = i;
            if (isPersistentActor(p.key)) lastEnabledPersistentActorPos = i;
          }
        }
      });
      if (showFx && lastBgPos < 0) drawBackEffects();
      if (showFx && lastActorPos < 0) drawProps();
      const mattesAt = lastEnabledPersistentActorPos >= 0 ? lastEnabledPersistentActorPos : lastEnabledActorPos;
      phases.forEach((ph, i) => {
        if (ph.key === 'BG2' || ph.key === 'BG1') { if (showBg) paintBgLayer(ph.key); }
        else if (isActorLayer(ph.key)) {
          drawActors(ph.key);
          if (i === mattesAt) paintMattes(g, frame.mattes, fixed, null, prevScene, transP);
        }
        else if (ph.key === 'Bb' || ph.key === 'BbS' || ph.key.startsWith('BbS')) drawBubbles(ph.key);
        else if (/^X\d+$/.test(ph.key)) {
          if (showFx) { imageLayer(g, live, t, ph.key); videoLayer(g, live, t, ph.key); }
        }
        if (i === lastBgPos && showFx) drawBackEffects();
        if (i === lastActorPos && showFx) drawProps();
      });
      g.setTransform(fixed); // 气泡与界面层按 config.zorder 叠放，不随镜头移出画面

      if (showFx && frame.replay.length) drawReplay(g, scene, t, frame.replay);
      if (showFx && scene.title) { if (!drawTitleFx(g, scene, seg, t, pal)) drawTitle(g, scene.title, t, seg, pal); }

      // 额外一次性效果
      if (showFx && scene.flash > 0) {
        const k = 1 - clamp((t - t0) / 14, 0, 1);
        const c = scene.flashColor || '#fff8eb';
        g.globalAlpha = clamp(scene.flash * k, 0, 1);
        g.fillStyle = c; g.fillRect(-W, -H, W * 3, H * 3);
        g.globalAlpha = 1;
      }
      g.restore();

      // 天气的前景雨/雪再叠一层（增强纵深）
      if (showFx) {
        g.save(); g.globalAlpha = .5;
        drawWeather(g, { rain: (scene.weather.rain || 0) * .6, snow: (scene.weather.snow || 0) * .5 }, t + 40, pal);
        g.restore();
      }

      // 暗角：仅在工程显式设置 vignette 时叠加；回声工坊默认没有暗角，透明底场景保持全透明。
      const bgKeyNow = String(scene.background?.key || '').toLowerCase();
      const transparentBg = !scene.background || ['empty', 'none', 'na', 'transparent'].includes(bgKeyNow);
      if (showBg && showFx && (scene.vignette || 0) > 0 && !transparentBg) {
        const vg = g.createRadialGradient(W / 2, H / 2, H * .35, W / 2, H / 2, H * .9);
        vg.addColorStop(0, 'transparent'); vg.addColorStop(1, `rgba(0,0,0,${clamp((scene.vignette || 0) * .4, 0, .8)})`);
        g.fillStyle = vg; g.fillRect(0, 0, W, H);
      }
      if (showBg && showFx && (scene.dim || 0) > 0) { g.fillStyle = `rgba(0,0,0,${clamp(scene.dim, 0, .9)})`; g.fillRect(0, 0, W, H); }

      // 立绘前面的视频和粒子
      if (showFx) {
        videoLayer(g, live, t, 'front');
        drawParticles(g, live, t, 'front', pal, screenMatrix, worldMatrix);
      }
      return frame;
    }

    return { drawScene };
  }

  MW.Features.Stage.createStageScene = createStageScene;
})();
