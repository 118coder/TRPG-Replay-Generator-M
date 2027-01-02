/* Layer: feature (stage)
 * Responsibility: Dynamic/standard bubble rendering, Echo MotionMethod per-frame transition/cross-blend helpers, bubble visibility filtering, and text layout planning (`bubblePlan`, `headerBubble`).
 * Depends on: injected ctx from stage.js controller.
 * Exposes: MW.Features.Stage.createStageBubbles(ctx) -> { drawDynamicNineSlice, drawDynamicBubble, stillLine, hasSeparateDialogTransitions, dialogLayerTransition, transitionAlphaAt, placementTransitionFor, placementAlphaFor, crossBlendFactors, visibleBubbles, echoWrapModeOf, bubblePlan, headerBubble, drawBubble, clearFontCenters }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStageBubbles(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      W, clamp, num, seeded, bubblePath,
      getProofing, getOffline, getRenderScale, getTransparentMode,
      customFontFamily, baselineOffset, labelSpans, layoutText, drawRichChars,
      drawDynamicNineSlice: drawNineSlice, dynamicBubbleMetrics, dynamicHeaderMetrics,
      drawHpLabel, drawChatWindow, curveOffsetAt, liveCues, gifFrame, getImage, readyImg,
    } = ctx;

    // Echo DynamicBubble 九宫切片由 features/stage/bubble-dynamic.js 提供。
    function drawDynamicNineSlice(g, img, dx, dy, lay, fillMode) {
      return drawNineSlice(g, img, dx, dy, lay, fillMode);
    }
    function drawDynamicBubble(g, b, bImg, seg, pal, t, appear) {
      const proofing = getProofing();
      const lay = dynamicBubbleMetrics(g, b, bImg);
      const isCurrent = !b.persistent && seg?.line === MW.S.selection.line;
      drawDynamicNineSlice(g, bImg, b.x, b.y, lay, b.fillMode || 'stretch');
      g.save();
      g.beginPath(); g.rect(b.x, b.y, lay.W, lay.H); g.clip();
      const start = b.startFrame ?? seg.stmtStart ?? seg.start;
      const totalChars = lay.lines.reduce((n, l) => n + l.chars.length, 0);
      let revealed = null;
      if (proofing || MW.S.playing || t > start) {
        const eFrames = b.effectFrames == null ? 5 : b.effectFrames;
        if (b.effect === 'all') revealed = eFrames <= 0 ? totalChars : (t - start >= eFrames ? totalChars : 0);
        else if (b.effect && b.effect.startsWith('w2w')) {
          const elapsed = t - start - (b.effectDelay || 0);
          revealed = elapsed < 0 ? 0 : Math.floor(elapsed / Math.max(1, eFrames || 5)) + 1;
        } else if (b.effect === 'l2l') {
          const per = Math.max(1, Math.floor((t - start) / Math.max(1, eFrames || 5)));
          revealed = lay.lines.slice(0, per).reduce((n, l) => n + l.chars.length, 0);
        } else revealed = totalChars;
      }
      if (t < start) revealed = 0;
      if (!(b.mainHpStyle && drawHpLabel(g, b.mainHpStyle, b.text, b.x + lay.x1, b.y + lay.y1, b.align || 'left'))) {
        let before = 0;
        for (const row of lay.rows) {
          drawRichChars(g, row.line, b.x + row.x, b.y + row.baseline, revealed, before, {
            color: b.textColor || '#221E1A', textStyle: b.textStyle, family: lay.family,
            emerge: b.effect === 'emerge' ? appear : 0, shake: b.effect === 'shake' ? 1.2 : 0, t,
          });
          before += row.line.chars.length;
        }
      }
      const hd = dynamicHeaderMetrics(g, b, lay);
      if (hd) {
        if (hd.h.hpStyle && drawHpLabel(g, hd.h.hpStyle, hd.h.text, b.x + hd.hx, b.y + hd.hy, hd.h.align || 'left')) {
          // HPLabel 头文本按自身尺寸绘制
        } else {
          drawRichChars(g, hd.line, b.x + hd.hx, b.y + hd.baseline, null, 0, {
            color: hd.h.color || b.headerColor || pal.warm, textStyle: hd.h.textStyle, family: hd.family,
          });
        }
      }
      g.restore();
      if (!proofing && isCurrent && !MW.S.playing && !MW.S.ui.cleanPreview) {
        g.strokeStyle = 'rgba(228,180,95,.85)'; g.lineWidth = 2; g.setLineDash([6, 6]);
        g.strokeRect(b.x - 2, b.y - 2, lay.W + 4, lay.H + 4);
        g.setLineDash([]);
      }
    }

    // 停在对白起始帧时展示完整构图，播放、录制和帧内拖动仍按真实过渡进度。
    const stillLine = (seg, t) => !getProofing() && !MW.S.playing && !!seg.dialogue && t === (seg.stmtStart ?? seg.start);

    /* ---------------- 回声 MotionMethod 逐帧 alpha / 交叉溶解真值 ---------------- */
    // Echo ScriptParser 给 Am(立绘) 与 Bb(气泡) 各自独立的切换方法；旧编译产物缺字段时才回退
    // 到单一 seg.transition。内核新字段：amTransition / bbTransition / placementAm / placementBb /
    // amCross / bbCross（serde camelCase）。
    function hasSeparateDialogTransitions(seg) {
      return !!seg && (seg.amTransition !== undefined || seg.bbTransition !== undefined);
    }
    function dialogLayerTransition(seg, kind) {
      if (!seg) return null;
      if (hasSeparateDialogTransitions(seg)) {
        return kind === 'am' ? (seg.amTransition || null) : (seg.bbTransition || null);
      }
      if (seg.kind !== 'dialog') return null;
      return seg.transition || null;
    }
    // 时间轴只提供时段和模式，随机取帧和批量生成共用 Rust 透明度规则。
    function transitionAlphaAt(tr, t, start, end) {
      return MW.Rules.echoAlpha(tr, t - start, end - start);
    }
    function placementTransitionFor(seg, kind, slot, t) {
      const list = seg && (kind === 'am' ? seg.placementAm : seg.placementBb);
      if (!Array.isArray(list)) return null;
      for (const pt of list) {
        if (!pt || Number(pt.slot) !== Number(slot)) continue;
        if (t >= (pt.start ?? 0) && t < (pt.end ?? 0)) return pt;
      }
      return null;
    }
    function placementAlphaFor(seg, kind, slot, t) {
      const pt = placementTransitionFor(seg, kind, slot, t);
      if (!pt || !pt.transition) return 1;
      if (stillLine(seg, t)) return 1;
      return clamp(transitionAlphaAt(pt.transition, t, pt.start ?? 0, pt.end ?? 0), 0, 1);
    }
    function crossBlendFactors(cross, oldTr, newTr, t) {
      const dur = Math.max(0, Number(cross?.frames) || Number(newTr?.frames) || Number(oldTr?.frames) || 0);
      if (dur <= 0) return { dur: 0, old: 1, new: 1 };
      const k = clamp(Math.floor(t - (cross.start ?? 0)), 0, dur * 2 - 1);
      const oldF = MW.Rules.echoSample(oldTr?.formula || 'linear', 1, 0, dur * 2, k);
      const newF = MW.Rules.echoSample(newTr?.formula || 'linear', 0, 1, dur * 2, k);
      return { dur, old: clamp(oldF, 0, 1), new: clamp(newF, 0, 1) };
    }
    function visibleBubbles(seg, arranged, covered = false, replay = covered ? [] : MW.FrameLayout.replay(seg.scene, arranged)) {
      const all = seg.scene?.bubbles || [], d = seg.dialogue;
      const custom = MW.DialogDesign?.current();
      return MW.FrameLayout.bubbles(seg, all.filter((b) => {
        if (b.persistent) return true;
        if (covered || !d || custom) return false;
        if (b.chatHistory != null) {
          const window = b.media?.split(':')[0];
          return !d.speakers?.length || d.speakers.some((s) => s.bubble?.split(':')[0] === window);
        }
        return !d.speakers?.length || b.header === d.speakers[0].name;
      }), arranged, replay, covered);
    }
    // 坐标契约：pos 是底图原点；mt_pos 是行框原点，不是字母基线。
    // 文字使用工程像素。底图 scale、视口缩放和设备像素比都不能再乘到偏移上。
    const fontCenters = new Map();
    function clearFontCenters() { fontCenters.clear(); }
    function echoWrapModeOf(b) {
      const rich = !!(b && (b.isRichText || (b.glyphs && Object.keys(b.glyphs).length)
        || (b.spans || []).some((s) => s.icon || s.bold || s.italic || s.underline || s.strike || s.fg || s.bg || s.font_size || s.fs)));
      return rich ? 'echoRich' : 'echoPlain';
    }
    function bubblePlan(g, b) {
      const fontSize = b.fontSize || 34;
      const imageMode = !!(b.image && !MW.isBuiltinMedia?.(b.image));
      const noBox = b.shape === 'none' && !imageMode;
      const customMargins = imageMode || noBox;
      const margin = customMargins ? 0 : Math.min(b.w * .08, b.persistent ? 16 : 36);
      const padY = customMargins ? 0 : Math.min(b.h * .12, b.persistent ? 9 : 20);
      const origin = customMargins && MW.Coordinates.textOrigin(b);
      let left = customMargins ? origin.x : margin;
      const echoBoxW = (customMargins && b.lineLimit > 0) ? fontSize * b.lineLimit : 0;
      if (b.align === 'right' && echoBoxW <= 0) left = Math.min(left, Math.max(margin, b.w - margin - (Array.from(b.text).length + 1) * fontSize));
      const innerW = echoBoxW > 0 ? echoBoxW : Math.max(1, b.w - left - margin);
      const top = customMargins ? origin.y : padY;
      const available = Math.max(1, b.h - top - padY);
      const family = customFontFamily(b.font), angle = (b.textRotate || 0) * Math.PI / 180;
      const ld = customMargins ? (b.lineDistance > 0 ? b.lineDistance : 1.5) : clamp(b.lineDistance || 1.42, b.persistent ? 1.32 : 1.42, 2.5);
      let scale = 1, lines, heights, totalH;
      const wrapMode = customMargins ? echoWrapModeOf(b) : 'width';
      for (let pass = 0; pass < 6; pass++) {
        lines = layoutText(g, MW.displaySpans(b), fontSize, innerW / scale, b.lineLimit || 0, b.glyphScale || 1, family, wrapMode, typeof b.text === 'string' && b.text.startsWith('^'));
        heights = lines.map((l) => (customMargins ? fontSize : Math.max(fontSize, ...l.chars.map((c) => c.size))) * ld);
        totalH = heights.reduce((a, h) => a + h, 0);
        if (customMargins) break;
        const fit = Math.min(available / Math.max(1, totalH), innerW / Math.max(1, ...lines.map((l) => l.width)));
        if (fit >= scale) break;
        scale = pass === 5 ? fit : Math.sqrt(fit * scale);
      }
      const spare = (b.lineNumEst || lines.length) * fontSize * ld - totalH;
      const vShift = !customMargins ? (available - totalH * scale) / 2 : b.verticalAlign === 'center' ? Math.floor(spare / 2) : b.verticalAlign === 'bottom' ? spare : 0;
      let y = vShift / scale;
      const rows = lines.map((line, i) => {
        const h = heights[i], free = innerW / scale - line.width;
        const x = b.align === 'right' ? free : b.align === 'center' ? (customMargins ? Math.floor(free / 2) : free / 2) : 0;
        const size = customMargins ? Math.max(fontSize, ...line.chars.map((c) => c.size)) : fontSize;
        const row = { line, x, y, h, baseline: y + (customMargins ? baselineOffset(g, family, size) : h * .72) };
        y += h; return row;
      });
      return { rows, lines, angle, left, top, scale, innerW, available, totalH, vShift, fontSize, customMargins, family };
    }
    function headerBubble(h, b) {
      const fs = h.fontSize || b.headerFontSize || 42;
      return {
        shape: 'none', fontSize: fs, lineLimit: h.lineLimit || 0, lineDistance: 1.5,
        w: Math.max(1, b.w - (h.x || 0) - 12), h: b.h, align: h.align || 'left', text: h.text || '', font: h.font || '', spans: labelSpans(h.text || ''),
      };
    }
    function drawBubble(g, b, seg, pal, t, alphaOverride) {
      const proofing = getProofing(), offline = getOffline();
      const renderScale = getRenderScale(), transparentMode = getTransparentMode();
      const isCurrent = !b.persistent && seg.line === MW.S.selection.line;
      const start = b.startFrame ?? seg.stmtStart ?? seg.start;
      const lineStart = seg.stmtStart ?? seg.start, lineEnd = seg.stmtEnd ?? seg.end;
      let p = 1;
      if (b.persistent) {
        p = placementAlphaFor(seg, 'bb', Number(b.slot) || 0, t);
      } else if (stillLine(seg, t)) {
        p = 1;
      } else if (dialogLayerTransition(seg, 'bb') && (dialogLayerTransition(seg, 'bb').frames || 0) > 0) {
        p = transitionAlphaAt(dialogLayerTransition(seg, 'bb'), t, lineStart, lineEnd);
      } else if (!hasSeparateDialogTransitions(seg) && seg.transition?.frames > 0) {
        // 旧编译产物回退：保持原线性淡入行为。
        p = clamp((t - start) / Math.max(1, seg.transition.frames), 0, 1);
      }
      // 互动对话里切角色时每句都是新气泡，淡入会造成「对话框狂切/闪烁」。
      // 互动段禁用气泡淡入，气泡稳定显示；是否更换气泡由剧本/玩家决定，不由淡入动画干扰。
      const hasInteractive = !!(seg.scene?.sprites || []).some((s) => s.interactive);
      const appear = alphaOverride != null
        ? clamp(alphaOverride, 0, 1)
        : ((!hasInteractive) ? clamp(p, 0, 1) : 1);
      if (b.chatHistory != null && (MW.S.tl?.chatWindows?.[b.chatHistory] || b.chatData)) {
        drawChatWindow(g, b, seg, pal, t, appear);
        return;
      }
      const imageMode = !!(b.image && !MW.isBuiltinMedia?.(b.image));
      // 透明底气泡(shape=none)绝不画旁白字幕渐变，只保留文本。
      const caption = b.caption && !imageMode && b.shape !== 'none';
      const radius = caption ? 6 : b.shape === 'sharp' ? 3 : 18;
      const tailSize = 26;
      g.save();
      g.globalAlpha = appear * (b.alpha == null ? 1 : b.alpha / 100);
      for (const { c, p, lt } of liveCues(seg, t)) {
        if (c.kind === 'act' && c.id === 'act.shake' && c.params?.box === '1') {
          const amp = num(c.params.amp, 10) * (1 - p);
          g.translate((seeded(lt, 41) - 0.5) * 2 * amp, (seeded(lt, 42) - 0.5) * 2 * amp);
        }
      }
      g.textBaseline = 'alphabetic';

      const bCurve = curveOffsetAt(b, t);
      const origBx = b.x, origBy = b.y;
      if (bCurve) { b = { ...b, x: bCurve[0], y: bCurve[1] }; }
      let imageReady = false;
      if (imageMode) {
        const gifImg = gifFrame(b.image, t, null);
        const rec = gifImg ? null : getImage(b.image);
        const bImg = gifImg || (readyImg(rec) && rec.img);
        if (bImg) {
          imageReady = true;
          if (b.isDynamic && b.mtEnd && !gifImg) {
            drawDynamicBubble(g, b, bImg, seg, pal, t, appear);
            g.restore();
            return;
          }
          g.drawImage(bImg, b.x, b.y, b.w, b.h);
        } else if (rec && rec.error && !proofing && !offline) {
          const label = String(b.image).split(/[\\/]/).pop() || b.image;
          g.fillStyle = 'rgba(32,14,14,.84)';
          g.fillRect(b.x || 0, b.y || 0, b.w || W, b.h || 255);
          g.fillStyle = 'rgba(255,196,196,.92)'; g.font = '600 20px "PingFang SC",sans-serif'; g.textAlign = 'center';
          g.fillText(`对话框图片缺失或损坏：${label}`, (b.x || 0) + (b.w || W) / 2, (b.y || 0) + 46);
        } else {
          g.fillStyle = 'rgba(10,12,15,.72)';
          g.fillRect(b.x || 0, b.y || 0, b.w || W, b.h || 255);
          g.fillStyle = 'rgba(237,231,218,.3)'; g.font = '400 16px "PingFang SC",sans-serif'; g.textAlign = 'center';
          g.fillText('正在读取对话框…', (b.x || 0) + (b.w || W) / 2, (b.y || 0) + 40);
        }
      } else if (caption) {
        const grad = g.createLinearGradient(b.x, b.y, b.x, b.y + b.h);
        grad.addColorStop(0, 'rgba(8,10,14,.18)'); grad.addColorStop(.5, 'rgba(8,10,14,.55)'); grad.addColorStop(1, 'rgba(8,10,14,.2)');
        g.fillStyle = grad; g.fillRect(b.x, b.y, b.w, b.h);
        g.fillStyle = pal.accent; g.fillRect(b.x, b.y + 8, 3, b.h - 16);
      } else if (b.shape === 'line') {
        g.strokeStyle = (b.color || '#EDE7DA'); g.lineWidth = 2.4; bubblePath(g, b, radius, 0); g.stroke();
      } else if (b.shape === 'none') {
        // 无框
      } else {
        g.save();
        if (renderScale >= 1 && !(transparentMode && proofing)) {
          g.shadowColor = 'rgba(0,0,0,.45)'; g.shadowBlur = 30; g.shadowOffsetY = 12;
          g.fillStyle = b.color || '#F6F0E2';
          bubblePath(g, b, radius, tailSize); g.fill();
        } else if (!(transparentMode && proofing)) {
          g.translate(0, 8);
          g.fillStyle = 'rgba(0,0,0,.18)';
          bubblePath(g, b, radius, tailSize); g.fill();
        }
        g.restore();
        const grad = g.createLinearGradient(b.x, b.y, b.x + b.w, b.y + b.h);
        grad.addColorStop(0, '#fbf6ea'); grad.addColorStop(.65, b.color || '#F6F0E2'); grad.addColorStop(1, '#e8dfcc');
        g.fillStyle = grad; bubblePath(g, b, radius, tailSize); g.fill();
        g.strokeStyle = 'rgba(230,220,200,.9)'; g.lineWidth = 2; g.stroke();
      }

      // 回声气泡文字绘制在缩放后的底图表面内（Bubble/ Balloon 的 temp = 缩放后底图大小），
      // 超出底图边界的字形会被裁掉；这里用同一矩形裁剪文字层（透明底气泡=1920×1080 舞台表面）。
      const textClip = (imageMode ? imageReady : b.shape === 'none') && b.w > 0 && b.h > 0;
      if (textClip) { g.save(); g.beginPath(); g.rect(b.x, b.y, b.w, b.h); g.clip(); }
      // 名字 / Balloon 多头文本 / HPLabel
      const headerSlots = Array.isArray(b.headers) && b.headers.length ? b.headers : null;
      if (headerSlots && (imageMode || b.isDynamic || b.shape === 'none' || headerSlots.length > 1 || headerSlots[0]?.hpStyle)) {
        for (const h of headerSlots) {
          if (!h.text && !h.hpStyle) continue;
          g.save();
          g.translate(b.x + (h.x || 0), b.y + (h.y || 0));
          if (h.rotate) g.rotate((h.rotate * Math.PI) / 180);
          if (h.hpStyle && drawHpLabel(g, h.hpStyle, h.text, 0, 0, h.align || 'left')) {
            g.restore();
            continue;
          }
          const plan = bubblePlan(g, headerBubble(h, b));
          g.textAlign = 'left';
          let before = 0;
          // Echo draw_headtext 只取 Header.draw()[0]：头文本永远只画第一行。
          for (const { line, x, baseline } of plan.rows.slice(0, 1)) {
            drawRichChars(g, line, x, baseline, null, before, { family: plan.family, color: h.color || b.headerColor || pal.warm, textStyle: h.textStyle });
            before += line.chars.length;
          }
          g.restore();
        }
      } else if (imageMode && headerSlots && b.header) {
        const hf = b.headerFontSize || 46;
        const hfamily = customFontFamily(b.font);
        g.font = `400 ${hf}px ${hfamily}`;
        g.fillStyle = b.headerColor || pal.warm;
        g.textAlign = 'left';
        const hx = b.headerX ?? 0;
        g.fillText(b.header, b.x + hx, b.y + (b.headerY ?? 0) + baselineOffset(g, hfamily, hf), Math.max(1, b.w - hx - 12));
      } else if (b.namePlate && b.header) {
        g.font = '600 24px "Songti SC",serif';
        const nw = Math.min(b.w - 24, g.measureText(b.header).width + 34);
        const nx = b.tail === 'right' ? b.x + b.w - nw - 6 : b.x + 18;
        const ny = Math.max(0, b.y - 30);
        g.fillStyle = 'rgba(18,20,24,.94)';
        g.beginPath(); g.roundRect(nx, ny, nw, 36, 6); g.fill();
        g.fillStyle = pal.accent; g.fillRect(nx, ny, 4, 36);
        g.fillStyle = '#EDE7DA'; g.textAlign = 'left'; g.textBaseline = 'middle';
        g.fillText(b.header, nx + 16, ny + 19, Math.max(1, nw - 28));
        g.textBaseline = 'alphabetic';
      }

      // 文本排版 / HPLabel 主文本
      const { rows, lines, angle, left, top, scale, family } = bubblePlan(g, b);
      g.save(); g.translate(b.x + left, b.y + top);
      if (angle) g.rotate(angle);
      g.scale(scale, scale); g.textAlign = 'left';
      if (b.mainHpStyle && drawHpLabel(g, b.mainHpStyle, b.text, 0, 0, b.align || 'left')) {
        g.restore(); if (textClip) g.restore(); g.restore(); return;
      }
      let totalChars = 0;
      lines.forEach((l) => (totalChars += l.chars.length));

      let revealed = null;
      const eFrames = b.effectFrames == null ? 5 : b.effectFrames;
      if (proofing || MW.S.playing || t > start) {
        if (b.effect === 'all') {
          revealed = eFrames <= 0 ? totalChars : (t - start >= eFrames ? totalChars : 0);
        } else if (b.effect && b.effect.startsWith('w2w')) {
          const elapsed = t - start - (b.effectDelay || 0);
          revealed = elapsed < 0 ? 0 : Math.floor(elapsed / Math.max(1, eFrames || 5)) + 1;
        } else if (b.effect === 'l2l') {
          const per = Math.max(1, Math.floor((t - start) / Math.max(1, eFrames || 5)));
          revealed = lines.slice(0, per).reduce((a, l) => a + l.chars.length, 0);
        } else revealed = totalChars;
      }
      if (t < start) revealed = 0;

      let before = 0;
      rows.forEach(({ line: l, x, baseline }) => {
        drawRichChars(g, l, x, baseline, revealed, before, {
          color: b.textColor || '#221E1A',
          textStyle: b.textStyle,
          family,
          emerge: b.effect === 'emerge' ? p : 0,
          shake: b.effect === 'shake' ? 1.2 : 0,
          t,
        });
        before += l.chars.length;
      });
      g.restore();
      if (textClip) g.restore();

      if (!proofing && isCurrent && !MW.S.playing && !MW.S.ui.cleanPreview) {
        g.strokeStyle = 'rgba(228,180,95,.85)'; g.lineWidth = 2; g.setLineDash([6, 6]);
        if (imageMode) g.strokeRect(b.x - 2, b.y - 2, b.w + 4, b.h + 4);
        else { bubblePath(g, { ...b, x: b.x - 3, y: b.y - 3, w: b.w + 6, h: b.h + 6 }, radius + 2, 0); g.stroke(); }
        g.setLineDash([]);
      }
      g.restore();
    }

    return {
      drawDynamicNineSlice, drawDynamicBubble, stillLine,
      hasSeparateDialogTransitions, dialogLayerTransition, transitionAlphaAt,
      placementTransitionFor, placementAlphaFor, crossBlendFactors,
      visibleBubbles, echoWrapModeOf, bubblePlan, headerBubble, drawBubble,
      clearFontCenters,
    };
  }

  MW.Features.Stage.createStageBubbles = createStageBubbles;
})();
