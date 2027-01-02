/* Layer: feature (stage)
 * Responsibility: Stage typography, custom font loading/metrics, rich-text line wrapping, color alpha scaling, and glyph/stroke/shadow/glow rendering.
 * Depends on: injected ctx { MW, clamp, requireAsset, portraitImg, clearFontCenters, resetBackdrop, invalidate }.
 * Exposes: MW.Features.Stage.createStageType(ctx) -> { FONT_STACK, CJK_START, customFontFamily, fontOf, baselineOffset, bubbleFontHeight, resetType, resetFonts, labelSpans, layoutText, withAlphaColor, drawRichChars, defaultMetricsLoading }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStageType(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const clamp = ctx.clamp || MW.Shared.clamp;
    const requireAsset = ctx.requireAsset;
    const portraitImg = ctx.portraitImg;
    const clearFontCenters = ctx.clearFontCenters;
    const resetBackdrop = ctx.resetBackdrop;
    const invalidate = ctx.invalidate;

    // 对齐回声工坊：Text 默认 SourceHanSansCN-Regular（思源黑体），非宋体。
    const FONT_STACK = '"Source Han Sans CN","Noto Sans SC","Microsoft YaHei",sans-serif';
    const CJK_START = /^[，。、！？；：」』】）〉》”’…—～,.!?;:)\]]/;
    const _customFonts = new Map();
    const _metricsByFamily = new Map();
    let defaultMetricsLoading = null;

    function loadFontMetrics(url, familyKey, assign) {
      if (!MW.FontMetrics || typeof fetch !== 'function' || !url) return Promise.resolve();
      return fetch(url, { cache: 'force-cache' }).then((r) => (r.ok ? r.arrayBuffer() : null)).then((buf) => {
        const metrics = buf ? MW.FontMetrics.parse(buf) : null;
        if (metrics) { assign(metrics); _metricsByFamily.set(familyKey, metrics); }
      }).catch(() => {});
    }
    if (MW.FontMetrics && typeof fetch === 'function') {
      defaultMetricsLoading = loadFontMetrics('skins/echo/fonts/SourceHanSansCN-Regular.otf', FONT_STACK, () => {
        resetType(); invalidate(); MW.emit?.('asset-loaded', '');
      });
    }
    function customFontFamily(path) {
      if (!path || MW.isBuiltinMedia?.(path)) return FONT_STACK;
      const key = String(path);
      if (/^(?:\.\/|\/)?(?:assets\/)?SourceHanSansCN-Regular\.otf$/i.test(key.replace(/\\/g, '/'))) return FONT_STACK;
      let rec = _customFonts.get(key);
      if (!rec) {
        let hash = 0; for (let i = 0; i < key.length; i++) hash = ((hash * 33) ^ key.charCodeAt(i)) >>> 0;
        const family = 'mwFont' + hash.toString(36);
        const url = MW.assetURL(key);
        rec = { family, url, state: url ? 'loading' : 'none', metrics: null, loading: null };
        _customFonts.set(key, rec);
        if (url) {
          const familyKey = `"${family}",${FONT_STACK}`;
          const jobs = [loadFontMetrics(url, familyKey, (m) => { rec.metrics = m; })];
          if (typeof FontFace !== 'undefined') {
            try {
              const ff = new FontFace(family, `url("${url}")`);
              jobs.push(ff.load().then((loaded) => {
                if (_customFonts.get(key) !== rec) return;
                document.fonts.add(loaded); rec.face = loaded;
              }));
            } catch (_) { rec.state = 'failed'; }
          }
          if (rec.state !== 'failed') {
            rec.loading = Promise.all(jobs).then(() => {
              if (_customFonts.get(key) !== rec) return;
              rec.state = 'ready'; resetType(); MW.emit('asset-loaded', url);
            }).catch(() => {
              if (_customFonts.get(key) !== rec) return;
              rec.state = 'failed'; invalidate();
            }).finally(() => { rec.loading = null; });
          }
        }
      }
      requireAsset(rec, rec.state === 'loading');
      return rec.state === 'ready' ? `"${rec.family}",${FONT_STACK}` : FONT_STACK;
    }
    function fontOf(size, bold = 400, family, italic = false) { return `${italic ? 'italic ' : ''}${bold} ${size}px ${family || FONT_STACK}`; }
    function baselineOffset(g, family, size) {
      const m = _metricsByFamily.get(family);
      if (m) return Math.ceil(m.ascent * size - 1e-4);
      g.save(); g.font = fontOf(size, 400, family); g.textBaseline = 'alphabetic';
      const tm = g.measureText('国');
      g.restore();
      const asc = tm.fontBoundingBoxAscent;
      return Number.isFinite(asc) && asc > 0 ? asc : size * 0.88;
    }
    function bubbleFontHeight(g, family, size) {
      const m = _metricsByFamily.get(family);
      if (m) return Math.ceil((m.ascent + m.descent) * size - 1e-4);
      return Math.ceil(size * 1.2);
    }

    let layouts = new WeakMap();
    const richLabels = new Map();
    function resetFonts() {
      for (const rec of _customFonts.values()) if (rec.face) document.fonts.delete(rec.face);
      _customFonts.clear();
    }
    function resetType() {
      layouts = new WeakMap(); clearFontCenters?.(); richLabels.clear(); resetBackdrop(); invalidate();
    }
    function labelSpans(text) {
      if (richLabels.has(text)) return richLabels.get(text);
      const result = MW.parseRich(text);
      if (richLabels.size >= 256) richLabels.delete(richLabels.keys().next().value);
      richLabels.set(text, result);
      return result;
    }
    function layoutText(g, spans, fontSize, maxW, maxChars, glyphScale = 1, family, wrapMode = 'width', forceManual = false) {
      let cache = layouts.get(spans);
      if (!cache) { cache = new Map(); layouts.set(spans, cache); }
      const key = `${fontSize}/${maxW}/${maxChars}/${glyphScale}/${family || FONT_STACK}/${wrapMode}/${forceManual ? 1 : 0}`;
      const hit = cache.get(key);
      if (hit) { if (hit.font) g.font = hit.font; return hit.lines; }
      const chars = [];
      const manual = spans.some((s) => s.text.includes('\n'));
      spans.forEach((sp) => {
        const fs = sp.fs || sp.font_size || fontSize;
        const bold = sp.bold ? 700 : 400;
        if (sp.icon) {
          const iw = fs * (glyphScale || 1);
          chars.push({ ch: sp.text || '\u3000', w: iw, style: sp, size: fs, bold, icon: sp.icon, iw });
          return;
        }
        g.font = fontOf(fs, bold, family, sp.italic);
        for (const ch of sp.text) {
          chars.push({ ch, w: g.measureText(ch).width, style: sp, size: fs, bold });
        }
      });
      const lines = [];
      let line = { chars: [], width: 0 };
      const pushLine = () => { lines.push(line); line = { chars: [], width: 0 }; };
      if (wrapMode === 'echoPlain' || wrapMode === 'echoRich') {
        const rows = MW.EchoText ? MW.EchoText.lines(chars, maxChars, wrapMode === 'echoRich' ? 'rich' : 'plain', forceManual) : null;
        if (rows) {
          for (const row of rows) lines.push({ chars: row.chars, width: row.chars.reduce((w, c) => w + c.w, 0) });
        } else {
          for (let i = 0; i < chars.length; i++) {
            const c = chars[i];
            if (c.ch === '\n') { pushLine(); continue; }
            const hard = maxChars && line.chars.length >= maxChars;
            if (!manual && hard && line.chars.length) pushLine();
            line.chars.push(c); line.width += c.w;
          }
          if (line.chars.length) pushLine();
        }
      } else {
        for (let i = 0; i < chars.length; i++) {
          const c = chars[i];
          if (c.ch === '\n') { pushLine(); continue; }
          const hard = maxChars && line.chars.length >= maxChars;
          const over = maxW && line.width + c.w > maxW + 0.01;
          if (!manual && (hard || over) && line.chars.length) pushLine();
          line.chars.push(c); line.width += c.w;
        }
        if (line.chars.length) pushLine();
      }
      if (cache.size >= 6) cache.delete(cache.keys().next().value);
      cache.set(key, { lines, font: spans.some((sp) => !sp.icon) ? g.font : null });
      return lines;
    }

    function withAlphaColor(color, factor) {
      const k = clamp(Number(factor), 0, 1);
      const s = String(color == null ? '' : color).trim();
      let m = /^rgba\(\s*([^,]+),\s*([^,]+),\s*([^,]+),\s*([^)]+)\)$/i.exec(s);
      if (m) return `rgba(${m[1]},${m[2]},${m[3]},${clamp((parseFloat(m[4]) || 0) * k, 0, 1)})`;
      m = /^rgb\(\s*([^,]+),\s*([^,]+),\s*([^)]+)\)$/i.exec(s);
      if (m) return `rgba(${m[1]},${m[2]},${m[3]},${k})`;
      m = /^#([0-9a-f]{6})$/i.exec(s);
      if (m) { const n = parseInt(m[1], 16); return `rgba(${n >> 16},${(n >> 8) & 255},${n & 255},${k})`; }
      m = /^#([0-9a-f]{3})$/i.exec(s);
      if (m) { const h = m[1].split('').map((c) => c + c).join(''); const n = parseInt(h, 16); return `rgba(${n >> 16},${(n >> 8) & 255},${n & 255},${k})`; }
      return s;
    }

    function drawRichChars(g, line, x, y, revealed, totalBefore, opts = {}) {
      let idx = totalBefore;
      const appearance = opts.textStyle || {};
      for (const c of line.chars) {
        const i = idx++;
        if (revealed != null && i >= revealed) break;
        let ox = 0, oy = 0, alpha = 1;
        if (opts.emerge) { ox = (1 - opts.emerge) * (c.w * 1.5); alpha = opts.emerge; }
        if (opts.shake) { ox += Math.sin(i * 1.7 + (opts.t || 0) * 0.4) * opts.shake; oy += Math.cos(i * 2.3 + (opts.t || 0) * 0.35) * opts.shake * 0.6; }
        g.save();
        g.globalAlpha *= alpha;
        const blend = appearance.blend;
        if (blend && blend !== 'source-over') { try { g.globalCompositeOperation = blend; } catch (_) {} }
        const opacityScale = appearance.opacity == null ? 1 : clamp((+appearance.opacity || 0) / 100, 0, 1);
        g.globalAlpha *= opacityScale;
        if (c.icon) {
          const ic = portraitImg(c.icon);
          const s = c.iw || c.size;
          if (opacityScale > 0) {
            if (ic) g.drawImage(ic, x + ox, y + oy - s * 0.85, s, s);
            else { g.font = fontOf(c.size, c.bold, opts.family, c.style.italic); g.fillStyle = opts.color || '#221E1A'; g.fillText('◆', x + ox, y + oy); }
          }
          g.restore();
          x += c.w;
          continue;
        }
        g.font = fontOf(c.size, c.bold, opts.family, c.style.italic);
        g.shadowColor = 'transparent'; g.shadowBlur = 0; g.shadowOffsetX = 0; g.shadowOffsetY = 0;
        if (c.style.bg && opacityScale > 0) { g.fillStyle = c.style.bg; g.fillRect(x + ox - 1, y - c.size * 0.82 + oy, c.w + 2, c.size * 1.1); }
        if (opacityScale <= 0) { g.restore(); x += c.w; continue; }
        const fillColor = c.style.fg || opts.color || '#221E1A';
        const rawStrokes = Array.isArray(appearance.strokes) && appearance.strokes.length
          ? appearance.strokes
          : (appearance.strokeWidth > 0 ? [{ color: appearance.strokeColor, width: appearance.strokeWidth, dx: appearance.dx || 0, dy: appearance.dy || 0, opacity: 100 }] : []);
        const strokes = rawStrokes.filter((st) => (+st.width || 0) > 0).sort((a, b) => (+b.width || 0) - (+a.width || 0));
        const glow = appearance.glow;
        const glowSize = +((glow && glow.size) || 0);
        const glowOpacity = glow ? clamp((glow.opacity == null ? 100 : +glow.opacity) / 100, 0, 1) : 0;
        if (glow && glowSize > 0 && glowOpacity > 0) {
          g.save();
          g.globalAlpha *= glowOpacity;
          g.shadowColor = glow.color; g.shadowBlur = glowSize;
          g.lineJoin = 'round'; g.miterLimit = 2;
          g.lineWidth = Math.max(1, glowSize * 0.35); g.strokeStyle = glow.color;
          g.strokeText(c.ch, x + ox, y + oy);
          g.restore();
        }
        const shade = appearance.shadow;
        const shadeOn = !!(shade && (Math.abs(+shade.dx || 0) > 0.001 || Math.abs(+shade.dy || 0) > 0.001 || (+shade.blur || 0) > 0.001));
        const shadeOpacity = shade ? clamp((shade.opacity == null ? 100 : +shade.opacity) / 100, 0, 1) : 0;
        const shadowStyle = shadeOn && shadeOpacity > 0 ? {
          color: withAlphaColor(shade.color, shadeOpacity),
          blur: Math.max(0, +shade.blur || 0),
          dx: +shade.dx || 0,
          dy: +shade.dy || 0,
        } : null;
        let filled = false;
        if (strokes.length) {
          const outer = strokes[0];
          g.save();
          if (shadowStyle) {
            g.shadowColor = shadowStyle.color; g.shadowBlur = shadowStyle.blur;
            g.shadowOffsetX = shadowStyle.dx; g.shadowOffsetY = shadowStyle.dy;
          }
          g.globalAlpha *= clamp((outer.opacity == null ? 100 : +outer.opacity) / 100, 0, 1);
          g.lineJoin = 'round'; g.miterLimit = 2;
          g.lineWidth = (+outer.width || 0) * 2; g.strokeStyle = outer.color;
          g.strokeText(c.ch, x + ox + (+outer.dx || 0), y + oy + (+outer.dy || 0));
          g.restore();
          for (let si = 1; si < strokes.length; si++) {
            const st = strokes[si];
            g.save();
            g.globalAlpha *= clamp((st.opacity == null ? 100 : +st.opacity) / 100, 0, 1);
            g.lineJoin = 'round'; g.miterLimit = 2;
            g.lineWidth = (+st.width || 0) * 2; g.strokeStyle = st.color;
            g.strokeText(c.ch, x + ox + (+st.dx || 0), y + oy + (+st.dy || 0));
            g.restore();
          }
        } else if (shadowStyle) {
          g.save();
          g.shadowColor = shadowStyle.color; g.shadowBlur = shadowStyle.blur;
          g.shadowOffsetX = shadowStyle.dx; g.shadowOffsetY = shadowStyle.dy;
          g.fillStyle = fillColor; g.fillText(c.ch, x + ox, y + oy);
          g.restore();
          filled = true;
        }
        if (!filled) { g.fillStyle = fillColor; g.fillText(c.ch, x + ox, y + oy); }
        if (c.style.underline) { g.strokeStyle = fillColor; g.lineWidth = Math.max(1, c.size * 0.04); g.beginPath(); g.moveTo(x + ox, y + 4); g.lineTo(x + ox + c.w, y + 4); g.stroke(); }
        if (c.style.strike) { g.strokeStyle = fillColor; g.lineWidth = Math.max(1, c.size * 0.04); g.beginPath(); g.moveTo(x + ox, y - c.size * 0.3); g.lineTo(x + ox + c.w, y - c.size * 0.3); g.stroke(); }
        g.restore();
        x += c.w;
      }
      return x;
    }

    return { FONT_STACK, CJK_START, customFontFamily, fontOf, baselineOffset, bubbleFontHeight, resetType, resetFonts, labelSpans, layoutText, withAlphaColor, drawRichChars, defaultMetricsLoading };
  }

  MW.Features.Stage.createStageType = createStageType;
})();
