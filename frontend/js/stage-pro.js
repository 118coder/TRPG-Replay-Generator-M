/* 摸工坊 · 专业画布编辑辅助
 * 坐标可视化 / 构图检查 / 智能吸附 / 多选与组合变换 / 图层锁定 / 跨屏浮动工作区
 * 唯一底线：检查器只读、只提示，不自动改写用户已设置的坐标；
 * 只有用户主动拖动、对齐、缩放或改锁定时才写回媒体参数。
 */
(function (MW) {
  'use strict';
  if (!MW || !MW.S) return;
  const S = MW.S, W = 1920, H = 1080;
  const clamp = MW.clamp || ((v, lo, hi) => Math.min(hi, Math.max(lo, v)));
  const fmt = (n) => {
    const v = Number(n);
    if (!Number.isFinite(v)) return '0';
    return Math.abs(v - Math.round(v)) < 0.05 ? String(Math.round(v)) : (Math.round(v * 10) / 10).toFixed(1);
  };
  const fmtS = (n) => {
    const v = Number(n);
    if (!Number.isFinite(v)) return '0';
    return String(Math.round(v * 1000) / 1000);
  };
  const esc = MW.Shared.esc;
  const icon = (id) => `<svg aria-hidden="true"><use href="#i-${id}"/></svg>`;

  /* ---------------- 状态 ---------------- */
  let sel = [];                     // 选中的对象 key
  let last = { frame: null, seg: null, line: 0, analysis: { objects: [], issues: [] } };
  let guides = null;                // 拖动吸附参考线 { x:[{pos,label}], y:[...] }
  let marquee = null;               // 框选矩形（舞台坐标）
  let dragTip = null;               // 拖动中的实时坐标提示 { x, y, text }
  let dragging = false;             // 拖动期间只重绘覆盖层，暂缓重建坐标卡片/检查面板
  let locks = {};                   // 用户覆盖的锁定表
  const ui = {};
  const listeners = [];

  const projectId = () => {
    const src = S.source || {};
    return (src.path || (S.doc && S.doc.meta && S.doc.meta.name) || 'default').replace(/\\/g, '/');
  };
  const lockStoreKey = () => 'mw.stageLocks.v1.' + projectId();
  function loadLocks() {
    const v = MW.Shared.readJSON(lockStoreKey(), {});
    locks = v && typeof v === 'object' ? v : {};
  }
  function saveLocks() {
    MW.Shared.writeJSON(lockStoreKey(), locks);
  }
  const viewOn = (k, dflt) => {
    if (S.view[k] === undefined) S.view[k] = dflt;
    return S.view[k] !== false;
  };

  /* ---------------- 对象标识与锁定 ---------------- */
  function baseKey(kind, src) {
    src = src || {};
    if (kind === 'sprite') return 'sprite:' + (src.name || '') + '|' + (src.expression || '') + '|' + (src.portrait || '');
    return 'bubble:' + (src.media || src.header || '') + '|' + (src.persistent ? 'p' : 'n');
  }
  function lockId(kind, src) { return baseKey(kind, src); }
  const DEFAULT_LOCK_HINT = '常驻气泡、装饰层默认锁定，防止误拖';
  function defaultLocked(kind, src) {
    if (!src) return false;
    if (kind === 'bubble') return !!src.persistent;
    if (kind === 'sprite') {
      if (src.persistent) return true;
      try { if (MW.FrameLayout && MW.FrameLayout.isMatte && MW.FrameLayout.isMatte(src)) return true; } catch (_) {}
    }
    return false;
  }
  function isLocked(kind, src) {
    const id = lockId(kind, src);
    return Object.prototype.hasOwnProperty.call(locks, id) ? !!locks[id] : defaultLocked(kind, src);
  }
  function setLocked(kind, src, locked) {
    locks[lockId(kind, src)] = !!locked;
    saveLocks();
  }

  /* ---------------- 分析：对象几何 + 构图问题 ---------------- */
  function analyze(frame, seg) {
    const objects = [], issues = [];
    if (!frame || !seg) return { objects, issues };
    const issue = (kind, severity, key, title, detail) => issues.push({ id: kind + ':' + key, kind, severity, key, title, detail });
    const pushObj = (obj) => { objects.push(obj); return obj; };

    // 立绘 / 常驻装饰
    const seenSprite = new Map();
    (frame.arranged || []).forEach((item, idx) => {
      const src = item.source || item;
      let key = baseKey('sprite', src);
      const n = seenSprite.get(key) || 0; seenSprite.set(key, n + 1);
      if (n) key += '#' + n;
      const sb = item.screenBox || MW.FrameLayout.project(item.box, item.screen || new DOMMatrix());
      const box = { x: sb.x, y: sb.y, w: sb.w, h: sb.h };
      let anchor = { x: item.x, y: item.y }, anchorActual = { x: item.x, y: item.y };
      try {
        if (frame.world) {
          anchor = frame.world.transformPoint({ x: Number(src.x) || 0, y: Number(src.y) || 0 });
          anchorActual = frame.world.transformPoint({ x: Number(item.x) || 0, y: Number(item.y) || 0 });
        }
      } catch (_) {}
      const obj = pushObj({
        kind: 'sprite', key, id: 'sprite-' + idx, name: src.name || '立绘', source: src, item,
        original: { x: Number(src.x) || 0, y: Number(src.y) || 0, scale: src.scale == null ? 1 : Number(src.scale) },
        actual: { x: Number(item.x) || 0, y: Number(item.y) || 0, scale: item.scale == null ? 1 : Number(item.scale) },
        anchor, anchorActual, box, text: null, locked: isLocked('sprite', src), persistent: !!src.persistent,
      });
      // 异常缩放
      const scale = Number(src.scale == null ? 1 : src.scale);
      if (!(scale > 0) || scale < 0.08 || scale > 3) {
        issue('scale', 'error', key, '异常缩放', `缩放 ${fmtS(scale)}，正常约 0.1–3；画面尺寸 ${fmt(box.w)}×${fmt(box.h)}`);
      } else if (box.w < 12 || box.h < 12) {
        issue('scale', 'warn', key, '素材过小', `实际显示仅 ${fmt(box.w)}×${fmt(box.h)}`);
      }
      // 素材越界（不处理全屏框饰）
      if (box.w > 0 && box.h > 0) {
        const full = box.x <= 1 && box.y <= 1 && box.x + box.w >= W - 1 && box.y + box.h >= H - 1;
        const outside = !full && (box.x < -0.5 || box.y < -0.5 || box.x + box.w > W + 0.5 || box.y + box.h > H + 0.5);
        if (outside) {
          if (box.x + box.w <= 0 || box.x >= W || box.y + box.h <= 0 || box.y >= H) {
            issue('out', 'error', key, '素材越界', `「${obj.name}」完全在画面外 (${fmt(box.x)}, ${fmt(box.y)})`);
          } else {
            const parts = [];
            if (box.x < -0.5) parts.push('左 ' + fmt(-box.x) + 'px');
            if (box.y < -0.5) parts.push('上 ' + fmt(-box.y) + 'px');
            if (box.x + box.w > W + 0.5) parts.push('右 ' + fmt(box.x + box.w - W) + 'px');
            if (box.y + box.h > H + 0.5) parts.push('下 ' + fmt(box.y + box.h - H) + 'px');
            issue('out', 'warn', key, '素材越界', `「${obj.name}」超出画面：${parts.join('、')}`);
          }
        }
      }
    });

    // 气泡 / 文本
    (frame.bubbles || []).forEach((b, idx) => {
      const src = b.source || b;
      const key = 'bubble:' + idx + ':' + (src.media || '');
      const box = { x: Number(b.x) || 0, y: Number(b.y) || 0, w: Number(b.w) || 0, h: Number(b.h) || 0 };
      let text = null;
      try { text = MW.Stage && MW.Stage.bubbleText ? MW.Stage.bubbleText(b) : null; } catch (_) { text = null; }
      const srcX = src.x == null ? box.x : Number(src.x), srcY = src.y == null ? box.y : Number(src.y);
      const mediaName = src.media || '';
      const obj = pushObj({
        kind: 'bubble', key, id: 'bubble-' + idx,
        name: (mediaName || b.header || (b.caption ? '旁白' : '气泡')) + (b.persistent ? ' · 常驻' : ''),
        source: src, item: b,
        original: { x: srcX, y: srcY }, actual: { x: box.x, y: box.y },
        anchor: { x: srcX, y: srcY }, anchorActual: { x: box.x, y: box.y },
        box, text, locked: isLocked('bubble', src), persistent: !!b.persistent,
      });
      if (box.w <= 0 || box.h <= 0) {
        issue('empty', 'warn', key, '气泡尺寸为零', `「${obj.name}」宽高为 ${fmt(box.w)}×${fmt(box.h)}`);
      }
      // 整屏透明底气泡（回声 shape=none）的几何框就是 1920×1080，偏移后超出画面并不代表内容越界。
      const full = (box.w >= W - 1 && box.h >= H - 1) || (box.x <= 1 && box.y <= 1 && box.x + box.w >= W - 1 && box.y + box.h >= H - 1);
      if (!full && (box.x < -0.5 || box.y < -0.5 || box.x + box.w > W + 0.5 || box.y + box.h > H + 0.5)) {
        const fully = box.x + box.w <= 0 || box.x >= W || box.y + box.h <= 0 || box.y >= H;
        const parts = [];
        if (box.x < -0.5) parts.push('左 ' + fmt(-box.x) + 'px');
        if (box.y < -0.5) parts.push('上 ' + fmt(-box.y) + 'px');
        if (box.x + box.w > W + 0.5) parts.push('右 ' + fmt(box.x + box.w - W) + 'px');
        if (box.y + box.h > H + 0.5) parts.push('下 ' + fmt(box.y + box.h - H) + 'px');
        issue('out', fully ? 'error' : 'warn', key, fully ? '气泡越界' : '气泡越界', fully ? `「${obj.name}」完全在画面外` : `「${obj.name}」超出画面：${parts.join('、')}`);
      }
      if (text && text.hasText) {
        const {overX,overY}=text;
        if (overX > 0.5 || overY > 0.5 || text.overflowX || text.overflowY) {
          const bits = [];
          if (overX > 0.5) bits.push('横向超出 ' + fmt(overX) + 'px');
          if (overY > 0.5) bits.push('纵向超出 ' + fmt(overY) + 'px');
          issue('text', 'error', key, '文字溢出', `「${obj.name}」${bits.join('、') || '文字超出文本区域'}（${text.lineCount} 行）`);
        } else if (text.scale < 0.82) {
          issue('text', 'warn', key, '文字被压缩', `「${obj.name}」为塞进气泡被自动缩到 ${Math.round(text.scale * 100)}%`);
        }
        // 文字区整块跑到画面外
        const tx = text.x, ty = text.y, tw = text.w, th = text.h;
        if (tw > 0 && th > 0 && (tx < -0.5 || ty < -0.5 || tx + tw > W + 0.5 || ty + th > H + 0.5) && !(box.x < -0.5 || box.y < -0.5 || box.x + box.w > W + 0.5 || box.y + box.h > H + 0.5)) {
          issue('text-out', 'warn', key, '文字区越界', `「${obj.name}」文字超出画布`);
        }
      }
    });
    // 去重：同一 key + kind 只留一条
    const seen = new Set();
    const unique = issues.filter((it) => { if (seen.has(it.id)) return false; seen.add(it.id); return true; });
    unique.sort((a, b) => (a.severity === 'error' ? 0 : 1) - (b.severity === 'error' ? 0 : 1));
    return { objects, issues: unique };
  }

  function ensureAnalysis(frame, seg) {
    if (last.frame === frame && last.seg === seg) return last.analysis;
    last = { frame, seg, line: seg ? seg.line : 0, analysis: analyze(frame, seg) };
    return last.analysis;
  }
  const objectMap = () => new Map(last.analysis.objects.map((o) => [o.key, o]));

  /* ---------------- 选择 ---------------- */
  function keyOf(kind, source, frame, seg) {
    if (frame) ensureAnalysis(frame, seg || (S.tl && MW.segAt ? MW.segAt(S.time) : null));
    const found = last.analysis.objects.find((o) => o.kind === kind && o.source === source);
    if (found) return found.key;
    if (kind === 'sprite') {
      const o = last.analysis.objects.find((x) => x.kind === 'sprite' && x.source && (x.source.name === source?.name) && (x.source.expression || '') === (source?.expression || ''));
      if (o) return o.key;
      return baseKey(kind, source);
    }
    const o = last.analysis.objects.find((x) => x.kind === 'bubble' && x.source === source) ||
      last.analysis.objects.find((x) => x.kind === 'bubble' && x.source && x.source.media === source?.media && !!x.source.persistent === !!source?.persistent);
    return o ? o.key : baseKey(kind, source);
  }
  function pruneSelection() {
    const keys = new Set(last.analysis.objects.map((o) => o.key));
    const next = sel.filter((k) => keys.has(k));
    if (next.length !== sel.length) sel = next;
  }
  function select(keys, opts = {}) {
    const list = (keys || []).filter(Boolean);
    if (opts.toggle) {
      const set = new Set(sel);
      for (const k of list) { if (set.has(k)) set.delete(k); else set.add(k); }
      sel = [...set];
    } else if (opts.add) {
      sel = [...new Set([...sel, ...list])];
    } else sel = [...new Set(list)];
    afterSelectionChange();
  }
  function toggleSelect(key) { select([key], { toggle: true }); }
  function clearSelection() { if (!sel.length) return false; sel = []; afterSelectionChange(); return true; }
  function afterSelectionChange() {
    S.ui.dirty = true;
    if (MW.Stage?.invalidate) MW.Stage.invalidate();
    refresh();
  }
  function resolveTargets(frame, keys, seg) {
    const a = ensureAnalysis(frame, seg || last.seg || (S.tl && MW.segAt ? MW.segAt(S.time) : null));
    const wanted = new Set(keys || sel);
    const map = new Map(a.objects.map((o) => [o.key, o]));
    return [...wanted].map((k) => map.get(k)).filter(Boolean);
  }
  function objectsInRect(rect) {
    if (!rect) return [];
    return last.analysis.objects.filter((o) => {
      const b = o.box;
      if (!b || b.w <= 0 || b.h <= 0) return false;
      return b.x < rect.x + rect.w && b.x + b.w > rect.x && b.y < rect.y + rect.h && b.y + b.h > rect.y;
    }).map((o) => o.key);
  }

  /* ---------------- 智能吸附 ---------------- */
  const floating = { win: null, mode: '', raf: 0, cleanup: [], lastTs: 0 };
  const FLOAT_CSS = `
    *{box-sizing:border-box}html,body{margin:0;height:100%;background:#0b0d11;color:#e9e5dc;font-family:"Microsoft YaHei","PingFang SC",system-ui,sans-serif;overflow:hidden}
    body{display:flex;flex-direction:column}
    .fp-top{display:flex;align-items:center;gap:10px;padding:8px 12px;background:#141821;border-bottom:1px solid #252b36;font-size:12px;flex:0 0 auto}
    .fp-top b{font-size:13px;letter-spacing:.02em}.fp-top .grow{flex:1}
    .fp-top .meta{color:#9aa3b2;font-variant-numeric:tabular-nums;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
    .fp-btn{border:1px solid #2f3846;background:#1a202b;color:#e9e5dc;border-radius:6px;padding:4px 9px;font-size:12px;cursor:pointer}
    .fp-btn:hover{background:#232b39}.fp-btn.primary{background:#127fae;border-color:#127fae;color:#fff}
    .fp-stage{flex:1 1 auto;min-height:0;display:flex;align-items:center;justify-content:center;background:#050607;padding:8px}
    #fpPreview{max-width:100%;max-height:100%;width:auto;height:auto;aspect-ratio:16/9;background:#050607;border-radius:4px;box-shadow:0 8px 30px rgba(0,0,0,.4)}
    .fp-bar{flex:0 0 auto;display:flex;align-items:center;gap:8px;padding:7px 12px;background:#141821;border-top:1px solid #252b36}
    .fp-bar .name{color:#c8d2e0;font-size:12px;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:1}
    .fp-tl{width:100%;height:96px;display:block;background:#0e1218;border-radius:4px;cursor:pointer;flex:0 0 auto}
    .fp-tlwrap{flex:0 0 auto;padding:8px 12px 10px;background:#11151d;border-top:1px solid #252b36}
    .fp-hint{color:#7c8798;font-size:11px;margin-top:5px;display:flex;gap:10px;justify-content:space-between}
  `;
  const proState = {
    get card() { return card; }, set card(v) { card = v; },
    get dragTip() { return dragTip; }, set dragTip(v) { dragTip = v; },
    get guides() { return guides; }, set guides(v) { guides = v; },
    get issuePanel() { return issuePanel; }, set issuePanel(v) { issuePanel = v; },
    get last() { return last; }, set last(v) { last = v; },
    get marquee() { return marquee; }, set marquee(v) { marquee = v; },
    get overlay() { return overlay; }, set overlay(v) { overlay = v; },
    get sel() { return sel; }, set sel(v) { sel = v; },
    get svg() { return svg; }, set svg(v) { svg = v; },
    get tags() { return tags; }, set tags(v) { tags = v; },
  };
  const { snapAdjust, screenDeltaToLocal, spriteMediaName, mediaOf, editableSelection, alignSelection, distributeSelection, scaleSelection, applyObjectEdits, toggleLocks, togglePrimaryLock } = MW.Features.Stage.createStageProEdit({
    MW,
    st: proState,
    H,
    S,
    W,
    clamp,
    afterSelectionChange: (...a) => afterSelectionChange(...a),
    resolveTargets: (...a) => resolveTargets(...a),
    setLocked: (...a) => setLocked(...a),
  });
  const { ensureDom, onIssueChange, tagHTML, rectSVG, anchorSVG, paintOverlay, objIssues, cardHTML, updateCard, onCardClick, updateIssuePanel, onIssueClick } = MW.Features.Stage.createStageProOverlay({
    MW,
    st: proState,
    H,
    S,
    W,
    clamp,
    esc,
    fmt,
    fmtS,
    icon,
    objectMap,
    ui,
    alignSelection: (...a) => alignSelection(...a),
    clearSelection: (...a) => clearSelection(...a),
    distributeSelection: (...a) => distributeSelection(...a),
    refresh: (...a) => refresh(...a),
    resolveTargets: (...a) => resolveTargets(...a),
    scaleSelection: (...a) => scaleSelection(...a),
    select: (...a) => select(...a),
    togglePrimaryLock: (...a) => togglePrimaryLock(...a),
    updateToolbar: (...a) => updateToolbar(...a),
  });
  const { floatBody, fmtClock, wireFloating, drawFloating, cleanupFloating, closeFloating, startFloatingLoop, pickSecondScreen, tryPiP, openPopupWindow, openFloating } = MW.Features.Stage.createStageProFloat({
    MW,
    FLOAT_CSS,
    S,
    clamp,
    floating,
    updateToolbar: (...a) => updateToolbar(...a),
  });
  /* ---------------- 覆盖层绘制（不进导出/截图） ---------------- */
  let overlay, svg, tags, card, issuePanel;
  /* ---------------- 工具栏按钮 ---------------- */
  function updateToolbar() {
    const coords = document.getElementById('coordsBtn');
    const inspect = document.getElementById('inspectBtn');
    const snap = document.getElementById('stageSnapBtn');
    const pop = document.getElementById('popoutBtn');
    const count = document.getElementById('inspectCount');
    if (coords) { coords.classList.toggle('active', S.view.coords !== false); coords.setAttribute('aria-pressed', S.view.coords !== false); }
    if (inspect) { inspect.classList.toggle('active', !!S.ui.issuePanel); inspect.setAttribute('aria-pressed', !!S.ui.issuePanel); }
    if (snap) { snap.classList.toggle('active', S.view.snap !== false); snap.setAttribute('aria-pressed', S.view.snap !== false); }
    if (pop) { pop.classList.toggle('active', !!(floating.win && !floating.win.closed)); pop.setAttribute('aria-pressed', !!(floating.win && !floating.win.closed)); }
    if (count) {
      const n = last.analysis.issues.length;
      count.hidden = !n;
      count.textContent = String(n);
      count.dataset.sev = last.analysis.issues.some((i) => i.severity === 'error') ? 'error' : 'warn';
    }
    const snapTip = S.view.snap !== false ? '智能吸附已开启：拖动时对齐中心线/边缘/其它对象；按住 Alt 临时关闭' : '智能吸附已关闭：点击开启';
    if (snap) { snap.title = snapTip; snap.dataset.tip = snapTip; }
  }
  function initToolbar() {
    const coords = document.getElementById('coordsBtn');
    const inspect = document.getElementById('inspectBtn');
    const snap = document.getElementById('stageSnapBtn');
    const pop = document.getElementById('popoutBtn');
    // 记住上轮开关
    try {
      if (localStorage.getItem('mw.stageCoords') === '0') S.view.coords = false;
      if (localStorage.getItem('mw.stageInspect') === '0') S.view.inspect = false;
      if (localStorage.getItem('mw.stageSnap') === '0') S.view.snap = false;
    } catch (_) {}
    if (S.view.coords === undefined) S.view.coords = true;
    if (S.view.inspect === undefined) S.view.inspect = true;
    if (S.view.snap === undefined) S.view.snap = true;
    if (coords) coords.onclick = () => {
      S.view.coords = !(S.view.coords !== false);
      try { localStorage.setItem('mw.stageCoords', S.view.coords ? '1' : '0'); } catch (_) {}
      MW.Stage?.invalidate?.(); updateToolbar(); refresh();
      MW.toast(S.view.coords ? '坐标可视化已开启：点选对象显示锚点、边界和文字区域' : '坐标可视化已关闭', 'ok', 1600);
    };
    if (inspect) inspect.onclick = () => {
      S.ui.issuePanel = !S.ui.issuePanel;
      if (S.ui.issuePanel) { S.view.inspect = true; }
      MW.Stage?.invalidate?.(); updateIssuePanel(); updateToolbar(); refresh();
    };
    if (snap) snap.onclick = () => {
      S.view.snap = !(S.view.snap !== false);
      try { localStorage.setItem('mw.stageSnap', S.view.snap ? '1' : '0'); } catch (_) {}
      updateToolbar();
      MW.toast(S.view.snap ? '智能吸附已开启，按住 Alt 拖动可临时关闭' : '智能吸附已关闭', 'ok', 1600);
    };
    if (pop) pop.onclick = () => openFloating();
  }

  /* ---------------- 主刷新入口（由 stage.js 每次真实绘制后调用） ---------------- */
  let quietMode = '';
  function render(frame, seg) {
    if (!S.view || S.doc == null) return;
    const mode = S.mode !== 'pro' ? 'hidden' : frame && seg && S.playing ? 'playing' : '';
    if (mode && mode === quietMode) return;
    quietMode = mode;
    ensureDom();
    if (S.mode !== 'pro') {
      if (svg) svg.innerHTML = '';
      if (tags) tags.innerHTML = '';
      if (card) card.hidden = true;
      if (issuePanel) issuePanel.hidden = true;
      return;
    }
    // 播放时不做构图测量，避免拖慢 60fps 预览；暂停后的下一帧会重新分析并显示。
    if (frame && seg && S.playing) { paintOverlay(); updateCard(); updateToolbar(); return; }
    if (!frame || !seg) {
      last = { frame: null, seg: null, line: 0, analysis: { objects: [], issues: [] } };
      sel = [];
    } else {
      ensureAnalysis(frame, seg);
      pruneSelection();
    }
    paintOverlay();
    if (dragging) return;             // 拖动中不重建坐标卡片、检查面板和角标，松手后再统一刷新
    updateCard();
    updateIssuePanel();
    updateToolbar();
  }
  function refresh() {
    if (last.frame && last.seg) {
      last = { frame: last.frame, seg: last.seg, line: last.line, analysis: analyze(last.frame, last.seg) };
      pruneSelection();
    }
    paintOverlay(); updateCard(); updateIssuePanel(); updateToolbar();
  }
  function setGuides(g, silent) { guides = g && ((g.x && g.x.length) || (g.y && g.y.length)) ? g : null; if (!silent) paintOverlay(); }
  function setMarquee(rect, silent) { marquee = rect || null; if (!silent) paintOverlay(); }
  function setDragTip(info, silent) { dragTip = info && info.text ? info : null; if (!silent) paintOverlay(); }
  function setDragging(on) {
    dragging = !!on;
    if (!dragging) dragTip = null;
    if (!dragging) { paintOverlay(); updateCard(); }
  }
  function clearDragVisuals() { guides = null; marquee = null; dragTip = null; dragging = false; paintOverlay(); }

  /* ---------------- 跨屏浮动工作区（副屏预览 + 时间轴） ---------------- */
  /* ---------------- 键盘（L 锁定 / 取消选择由卡片按钮） ---------------- */
  function isTyping(e) {
    const t = e.target;
    if (!t || !t.closest) return false;
    if (t.closest('input,textarea,select,[contenteditable="true"],[contenteditable=""]')) return true;
    return false;
  }
  document.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || e.isComposing || isTyping(e) || document.body.dataset.guide === '1') return;
    if (document.getElementById('modalRoot')?.classList.contains('open')) return;
    if ((e.key === 'l' || e.key === 'L') && !e.ctrlKey && !e.metaKey && !e.altKey) {
      if (S.mode !== 'pro' || !sel.length) return;
      e.preventDefault();
      togglePrimaryLock();
    }
  });

  /* ---------------- 生命周期与导出 ---------------- */
  function init() {
    loadLocks();
    ensureDom();
    initToolbar();
    MW.on('project', () => { quietMode = ''; sel = []; guides = null; marquee = null; dragTip = null; dragging = false; loadLocks(); refresh(); });
    MW.on('playing', () => { quietMode = ''; });
    MW.on('view', () => { quietMode = ''; updateToolbar(); });
    if (document.fonts?.ready) document.fonts.ready.then(() => { if (last.frame) refresh(); }).catch(() => {});
    // 默认值挂到 S.view（stage.js 已读取 coords/inspect/snap，缺省为启用）
    updateToolbar();
  }
  MW.StagePro = {
    init, render, refresh,
    keyOf, select, toggleSelect, clearSelection, keys: () => sel.slice(), isSelected: (k) => sel.includes(k),
    isLocked, setLocked, lockId, defaultLocked,
    setGuides, setMarquee, setDragTip, setDragging, clearDragVisuals,
    snapAdjust, objectsInRect, resolveTargets,
    analyze, togglePrimaryLock, toggleLocks,
    alignSelection, distributeSelection, scaleSelection,
    openFloating, closeFloating, floatMode: () => floating.mode, get floatingOpen() { return !!(floating.win && !floating.win.closed); },
    snapshot: () => ({
      selection: sel.slice(),
      issues: last.analysis.issues.map((i) => ({ kind: i.kind, severity: i.severity, key: i.key, title: i.title, detail: i.detail })),
      objects: last.analysis.objects.map((o) => ({
        kind: o.kind, key: o.key, name: o.name, original: o.original, actual: o.actual, box: o.box,
        text: o.text ? { x: o.text.x, y: o.text.y, w: o.text.w, h: o.text.h, innerW: o.text.innerW, available: o.text.available, lineCount: o.text.lineCount, scale: o.text.scale, overflowX: o.text.overflowX, overflowY: o.text.overflowY } : null,
        locked: o.locked,
      })),
      guides: guides ? { x: (guides.x || []).map((g) => ({ pos: g.pos, label: g.label })), y: (guides.y || []).map((g) => ({ pos: g.pos, label: g.label })) } : null,
      marquee: marquee ? { ...marquee } : null,
      panelOpen: !!S.ui.issuePanel,
      floatingOpen: !!(floating.win && !floating.win.closed),
    }),
    lockStoreKey,
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})(window.MW);
