/* 摸工坊 · 回声工坊图层顺序（前端适配层）
 * 层序真值在 Rust `crates/kernel/src/domain/layers.rs`，经 `layers.*` 规则 op 同时提供给
 * 浏览器 WASM 与原生 `/api/rules`。本文件只做三件事：按 zorder 文本缓存结果、保留 DOM 叠放预览、
 * 把文档里的 config.zorder 归一后交给内核。不再在 JS 里手抄 effective_zorder / 槽位解析。
 * 依据回声工坊源码：
 * - ProjConfig：默认 Zorder = BG2,BG1,Am3,Am2,Am1,AmS,Bb,BbS
 * - GUI_PreviewCanvas.CTBPreviewCanvas.preview：角色预览按 zorder 逐层，Am1 画立绘、Bb 画默认气泡
 * - OutputType.render：舞台/导出按 zorder 从下到上逐层叠放
 * 扩展槽位（摸工坊）：同屏最多 10 个角色 Am1…Am10；常驻立绘 AmS1…AmS8；常驻气泡 BbS1…BbS8。
 * 旧的 AmS / BbS 保留为兼容别名：未显式写编号时展开为 8 个槽位，写了编号时等同 1 号槽。 */
(function (MW) {
  'use strict';
  const call = (op, args) => MW.Rules.call(op, args);
  const clean = (raw) => (Array.isArray(raw) ? raw : [])
    .map((s) => String(s == null ? '' : s).trim()).filter(Boolean);

  /* ---------------- 内核目录（默认层序与槽位上限）：只取一次 ---------------- */
  let catalogCache = null;
  function catalog() {
    if (!catalogCache) catalogCache = call('layers.catalog');
    return catalogCache;
  }
  function defaultZorder() { return catalog().default.slice(); }

  /* ---------------- 文档 zorder 归一 ---------------- */
  function list(docOrCfg) {
    const cfg = docOrCfg && (docOrCfg.config && typeof docOrCfg.config === 'object' ? docOrCfg.config : docOrCfg);
    const z = clean(cfg && cfg.zorder);
    return z.length ? z : defaultZorder();
  }

  // 空或缺失的 zorder 补成回声工坊默认值，避免保存/导出时写出空 Zorder 让回声工坊读成空图层。
  function ensure(doc) {
    if (!doc) return doc;
    if (!doc.config || typeof doc.config !== 'object') doc.config = {};
    const z = clean(doc.config.zorder);
    doc.config.zorder = z.length ? z : defaultZorder();
    return doc;
  }

  /* ---------------- 整本结果缓存：同一份 zorder 文本只问内核一次 ---------------- */
  const effectiveCache = new Map(), phaseCache = new Map(), previewCache = new Map();
  function cached(cache, zorder, op) {
    const key = zorder.join(',');
    let hit = cache.get(key);
    if (!hit) { hit = call(op, { zorder }); cache.set(key, hit); }
    return hit;
  }

  // 实际绘制/发轨顺序（扩展后的 zorder）。返回新数组，调用方可自由改动。
  function effective(docOrCfg) {
    return cached(effectiveCache, list(docOrCfg), 'layers.effective').slice();
  }

  // 角色页默认预览：只认 Am1 与 Bb，按 zorder 顺序决定叠放；都没写时内核回退 ['char','bubble']。
  function previewLayers(docOrCfg) {
    return cached(previewCache, list(docOrCfg), 'layers.preview').slice();
  }

  // 立绘/气泡的图层槽位：优先用内核编译真值 `layer`，旧编译产物再按 persistent/slot 回退。
  function spriteLayer(sp) {
    const declared = String((sp && sp.layer) || '').trim();
    if (declared) return declared;
    const slot = Math.max(0, Math.floor(Number(sp && sp.slot) || 0));
    if (sp && sp.persistent) return 'AmS' + Math.min(catalog().maxPersistentSprites, slot + 1);
    return 'Am' + Math.min(catalog().maxDynamic, slot + 1);
  }

  function bubbleLayer(b) {
    const declared = String((b && b.layer) || '').trim();
    if (declared) return declared;
    if (b && b.persistent) {
      const slot = Math.max(0, Math.floor(Number(b && b.slot) || 0));
      return 'BbS' + Math.min(catalog().maxPersistentBubbles, slot + 1);
    }
    return 'Bb';
  }

  // 舞台各图层的叠放顺序：按扩展后的 zorder 从下到上返回每个可渲染层。
  // 返回 [{ key, index }]；zorder 里没有写的层不参与绘制（同回声工坊 OutputType.render）。
  function stagePhases(docOrCfg) {
    return cached(phaseCache, list(docOrCfg), 'layers.stagePhases').map((p) => ({ key: p.key, index: p.index }));
  }

  /* ---------------- 单层分类：内核一次算全，这里按层名缓存 ---------------- */
  const kindCache = new Map();
  function kindOf(layer) {
    const key = String(layer == null ? '' : layer).trim();
    let k = kindCache.get(key);
    if (!k) { k = call('layers.classify', { layers: [key] })[0]; kindCache.set(key, k); }
    return k;
  }
  function dynamicActorLayer(layer) { return kindOf(layer).dynamic; }
  function persistentActorLayer(layer) { return kindOf(layer).persistentActor; }
  function persistentBubbleLayer(layer) { return kindOf(layer).persistentBubble; }
  function isActorLayer(layer) { return kindOf(layer).actor; }
  function isPersistentActor(layer) { return kindOf(layer).persistentActor > 0; }
  function isBubbleLayer(layer) { return kindOf(layer).bubble; }
  function isKnownStageLayer(layer) { return kindOf(layer).known; }

  const _esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  function describeLayer(raw, tokens) {
    const key = String(raw || '').trim();
    const all = Array.isArray(tokens) ? tokens : [];
    const kind = kindOf(key);
    const hasExplicitAms = all.some((l) => persistentActorLayer(l) > 0 && l !== 'AmS');
    const hasExplicitBbs = all.some((l) => persistentBubbleLayer(l) > 0 && l !== 'BbS');
    if (key === 'BG2') return { key, kind: 'bg', role: '背景 2（远景）', note: '' };
    if (key === 'BG1') return { key, kind: 'bg', role: '背景 1（近景）', note: '' };
    if (kind.dynamic > 0) return { key, kind: 'actor', role: kind.dynamic === 1 ? '主角立绘' : `动态立绘 ${kind.dynamic}`, note: '' };
    if (key === 'AmS') return { key, kind: 'pactor', role: '常驻立绘', note: hasExplicitAms ? '=AmS1' : '展开×8' };
    if (kind.persistentActor > 0) return { key, kind: 'pactor', role: `常驻立绘 ${kind.persistentActor}`, note: '' };
    if (key === 'Bb') return { key, kind: 'bubble', role: '发言气泡', note: '' };
    if (key === 'BbS') return { key, kind: 'bubble', role: '常驻气泡', note: hasExplicitBbs ? '=BbS1' : '展开×8' };
    if (kind.persistentBubble > 0) return { key, kind: 'bubble', role: `常驻气泡 ${kind.persistentBubble}`, note: '' };
    if (kind.custom) return { key, kind: 'custom', role: `自定义层 ${key.slice(1)}`, note: '' };
    return { key, kind: 'unknown', role: '未识别（区分大小写）', note: '' };
  }

  function analyzeZorder(tokens) {
    const seen = new Set();
    const dupes = [];
    const unknown = [];
    const warns = [];
    let maxBg = -1, minFg = Infinity, idxBb = -1, idxAm1 = -1;
    tokens.forEach((tok, i) => {
      if (seen.has(tok)) dupes.push(tok);
      seen.add(tok);
      if (!isKnownStageLayer(tok)) { unknown.push(tok); return; }
      if (tok === 'BG1' || tok === 'BG2') { if (i > maxBg) maxBg = i; }
      else if (i < minFg) minFg = i;
      if (tok === 'Bb' && idxBb < 0) idxBb = i;
      if (tok === 'Am1' && idxAm1 < 0) idxAm1 = i;
    });
    if (unknown.length) warns.push({ tone: 'danger', text: `未识别图层：${[...new Set(unknown)].join('、')}（区分大小写，不会参与绘制）` });
    if (dupes.length) warns.push({ tone: 'warn', text: `存在重复项：${[...new Set(dupes)].join('、')}（只保留首次出现的位置）` });
    if (maxBg >= 0 && minFg < maxBg) warns.push({ tone: 'warn', text: '背景层 BG1/BG2 位于人物或气泡上方，会遮挡前面的内容。' });
    if (idxBb >= 0 && idxAm1 >= 0 && idxBb < idxAm1) warns.push({ tone: 'warn', text: '发言气泡 Bb 在立绘 Am1 下方，角色立绘会盖住对话气泡。' });
    return { unknown: new Set(unknown), warns };
  }

  function parseInput(raw) {
    return String(raw || '').split(',').map((s) => s.trim()).filter(Boolean);
  }

  function mountZorderPreview(inputEl, mountEl) {
    if (!inputEl || !mountEl) return null;
    mountEl.classList.add('zpv');
    mountEl.innerHTML = `<div class="zpv-head">
        <span class="zpv-title">图层叠放预览<small>越靠右 = 越靠上（覆盖左侧图层）</small></span>
        <button type="button" class="zpv-reset" data-zpv-reset>恢复默认</button>
      </div>
      <div class="zpv-body">
        <div class="zpv-stage-wrap">
          <div class="zpv-stage" data-zpv-stage aria-label="画布图层前后遮挡预览"></div>
          <div class="zpv-stage-cap" data-zpv-cap></div>
        </div>
        <div class="zpv-stack" data-zpv-stack aria-label="图层从上到下顺序"></div>
      </div>
      <div class="zpv-notes" data-zpv-notes></div>`;
    const stageEl = mountEl.querySelector('[data-zpv-stage]');
    const stackEl = mountEl.querySelector('[data-zpv-stack]');
    const capEl = mountEl.querySelector('[data-zpv-cap]');
    const notesEl = mountEl.querySelector('[data-zpv-notes]');
    let hoverIdx = -1;

    function applyHover(idx) {
      hoverIdx = idx;
      const has = idx >= 0;
      stageEl.classList.toggle('is-hover', has);
      stackEl.classList.toggle('is-hover', has);
      stageEl.querySelectorAll('[data-idx]').forEach((el) => el.classList.toggle('on', Number(el.dataset.idx) === idx));
      stackEl.querySelectorAll('[data-idx]').forEach((el) => el.classList.toggle('on', Number(el.dataset.idx) === idx));
    }

    function cardClassAndStyle(info, slotIdx, knownTokens) {
      const k = info.key;
      if (k === 'BG2') return { cls: 'zpv-card zpv-bg2', body: '<span class="zpv-tag">BG2</span><em class="zpv-bg-sun" aria-hidden="true"></em>' };
      if (k === 'BG1') return { cls: 'zpv-card zpv-bg1', body: '<span class="zpv-tag">BG1</span><em class="zpv-bg-hill" aria-hidden="true"></em>' };
      if (info.kind === 'actor') {
        const n = dynamicActorLayer(k);
        const pos = n === 1 ? 'zpv-am1' : (n === 2 ? 'zpv-am2' : (n === 3 ? 'zpv-am3' : 'zpv-amn'));
        const offset = n > 3 ? `left:${14 + ((n - 1) % 6) * 12}%;` : '';
        return { cls: `zpv-card zpv-actor ${pos}`, style: offset, body: `<span class="zpv-tag">${_esc(k)}</span><svg viewBox="0 0 24 28" aria-hidden="true"><circle cx="12" cy="7.5" r="4.5"/><path d="M4.5 26c0-5 3.4-9 7.5-9s7.5 4 7.5 9"/></svg>` };
      }
      if (info.kind === 'pactor') {
        return { cls: 'zpv-card zpv-pactor', body: `<span class="zpv-tag">${_esc(k)}</span><svg viewBox="0 0 24 28" aria-hidden="true"><circle cx="12" cy="7.5" r="4"/><path d="M5 25c0-4.6 3.1-8.4 7-8.4s7 3.8 7 8.4"/></svg>` };
      }
      if (k === 'Bb') {
        return { cls: 'zpv-card zpv-bb', body: '<span class="zpv-tag">Bb</span><div class="zpv-lines" aria-hidden="true"><i></i><i></i></div>' };
      }
      if (info.kind === 'bubble') {
        return { cls: 'zpv-card zpv-bbs', body: `<span class="zpv-tag">${_esc(k)}</span><div class="zpv-lines" aria-hidden="true"><i></i></div>` };
      }
      if (info.kind === 'custom') {
        const ci = knownTokens.slice(0, slotIdx).filter((t) => isKnownStageLayer(t) && describeLayer(t, knownTokens).kind === 'custom').length;
        return { cls: 'zpv-card zpv-custom', style: `top:${22 + (ci % 4) * 11}%;left:${24 + (ci % 4) * 10}%`, body: `<span class="zpv-tag">${_esc(k)}</span>` };
      }
      return null;
    }

    function draw() {
      const tokens = parseInput(inputEl.value);
      const isEmpty = tokens.length === 0;
      const shown = isEmpty ? defaultZorder() : tokens;
      const { unknown, warns } = analyzeZorder(shown);
      const seenRender = new Set();

      stageEl.innerHTML = shown.map((tok, i) => {
        if (unknown.has(tok) || seenRender.has(tok)) return '';
        seenRender.add(tok);
        const info = describeLayer(tok, shown);
        const spec = cardClassAndStyle(info, i, shown);
        if (!spec) return '';
        return `<div class="${spec.cls}" data-idx="${i}" style="z-index:${i + 1};${spec.style || ''}" title="${_esc(tok + ' · ' + info.role)}">${spec.body}</div>`;
      }).join('') || '<div class="zpv-stage-empty">暂无可显示的图层</div>';

      const topTok = shown[shown.length - 1];
      const botTok = shown[0];
      capEl.textContent = isEmpty
        ? '留空时按默认顺序渲染（底 BG2 → 顶 BbS）'
        : `底层 ${botTok} → 顶层 ${topTok}（共 ${shown.length} 项）`;

      const rows = [];
      for (let i = shown.length - 1; i >= 0; i--) {
        const tok = shown[i];
        const info = describeLayer(tok, shown);
        const isTop = i === shown.length - 1;
        const isBot = i === 0;
        const edge = isTop ? '<em class="zpv-edge top">顶</em>' : (isBot ? '<em class="zpv-edge bot">底</em>' : `<em class="zpv-edge">${i + 1}</em>`);
        const isFirst = shown.indexOf(tok) === i;
        const dupTag = !isFirst ? '<span class="zpv-pill dup">重复</span>' : '';
        const noteTag = info.note ? `<span class="zpv-pill">${_esc(info.note)}</span>` : '';
        rows.push(`<div class="zpv-row" data-kind="${_esc(info.kind)}" data-idx="${i}">
          ${edge}
          <i class="zpv-dot" aria-hidden="true"></i>
          <code class="zpv-code">${_esc(tok)}</code>
          <span class="zpv-role">${_esc(info.role)}</span>
          ${dupTag}${noteTag}
          <span class="zpv-acts">
            <button type="button" data-move="up" data-idx="${i}" ${isTop ? 'disabled' : ''} title="上移（压住上一层）" aria-label="${_esc(tok)} 上移">↑</button>
            <button type="button" data-move="down" data-idx="${i}" ${isBot ? 'disabled' : ''} title="下移（放到下一层下面）" aria-label="${_esc(tok)} 下移">↓</button>
          </span>
        </div>`);
      }
      stackEl.innerHTML = rows.join('');

      const noteHtml = warns.map((w) => `<div class="zpv-note ${w.tone}">${_esc(w.text)}</div>`).join('');
      notesEl.innerHTML = noteHtml;
      notesEl.hidden = !noteHtml;
      if (hoverIdx >= shown.length) hoverIdx = -1;
      applyHover(hoverIdx);
    }

    function move(idx, dir) {
      const tokens = parseInput(inputEl.value);
      const arr = tokens.length ? tokens : defaultZorder();
      const target = dir === 'up' ? idx + 1 : idx - 1;
      if (target < 0 || target >= arr.length) return;
      [arr[idx], arr[target]] = [arr[target], arr[idx]];
      inputEl.value = arr.join(',');
      inputEl.dispatchEvent(new Event('input', { bubbles: true }));
      hoverIdx = target;
      draw();
    }

    inputEl.addEventListener('input', draw);
    mountEl.addEventListener('click', (e) => {
      if (e.target.closest('[data-zpv-reset]')) {
        inputEl.value = defaultZorder().join(',');
        inputEl.dispatchEvent(new Event('input', { bubbles: true }));
        hoverIdx = -1;
        draw();
        return;
      }
      const btn = e.target.closest('[data-move]');
      if (btn && !btn.disabled) move(Number(btn.dataset.idx), btn.dataset.move);
    });
    mountEl.addEventListener('mouseover', (e) => {
      const t = e.target.closest('.zpv-stack [data-idx]');
      if (t && mountEl.contains(t)) applyHover(Number(t.dataset.idx));
      else applyHover(-1);
    });
    mountEl.addEventListener('mouseleave', () => applyHover(-1));
    draw();
    return { refresh: draw };
  }

  const api = {
    list, effective, ensure, previewLayers, spriteLayer, bubbleLayer, stagePhases,
    dynamicActorLayer, persistentActorLayer, persistentBubbleLayer,
    isActorLayer, isPersistentActor, isBubbleLayer, isKnownStageLayer,
    describeLayer, analyzeZorder, mountZorderPreview,
  };
  // 默认层序与槽位上限来自内核目录；做成惰性只读属性，避免模块加载时内核尚未就绪。
  Object.defineProperties(api, {
    DEFAULT_ZORDER: { enumerable: true, get: () => defaultZorder() },
    MAX_DYNAMIC: { enumerable: true, get: () => catalog().maxDynamic },
    MAX_PERSISTENT_SPRITES: { enumerable: true, get: () => catalog().maxPersistentSprites },
    MAX_PERSISTENT_BUBBLES: { enumerable: true, get: () => catalog().maxPersistentBubbles },
  });
  MW.EchoOrder = api;
})(window.MW);
