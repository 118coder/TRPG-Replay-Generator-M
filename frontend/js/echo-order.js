/* 摸工坊 · 回声工坊图层顺序（唯一顺序来源）
 * 依据回声工坊源码：
 * - ProjConfig：默认 Zorder = BG2,BG1,Am3,Am2,Am1,AmS,Bb,BbS
 * - GUI_PreviewCanvas.CTBPreviewCanvas.preview：角色预览按 zorder 逐层，Am1 画立绘、Bb 画默认气泡
 * - OutputType.render：舞台/导出按 zorder 从下到上逐层叠放
 * 扩展槽位（摸工坊）：同屏最多 10 个角色 Am1…Am10；常驻立绘 AmS1…AmS8；常驻气泡 BbS1…BbS8。
 * 旧的 AmS / BbS 保留为兼容别名：未显式写编号时展开为 8 个槽位，写了编号时等同 1 号槽。
 * 内核编译产物给每个立绘/气泡写入 layer 槽位，普通/专业/AVG/演出台/缩略图/出片共用这一份规则。 */
(function (MW) {
  'use strict';
  const DEFAULT_ZORDER = ['BG2', 'BG1', 'Am3', 'Am2', 'Am1', 'AmS', 'Bb', 'BbS'];
  const MAX_DYNAMIC = 10, MAX_PERSISTENT_SPRITES = 8, MAX_PERSISTENT_BUBBLES = 8;
  const clean = (raw) => (Array.isArray(raw) ? raw : [])
    .map((s) => String(s == null ? '' : s).trim()).filter(Boolean);

  function dynamicActorLayer(layer) {
    const m = /^Am([1-9]|10)$/.exec(String(layer || '').trim());
    return m ? Number(m[1]) : 0;
  }
  function persistentActorLayer(layer) {
    const s = String(layer || '').trim();
    if (s === 'AmS') return 1;
    const m = /^AmS([1-8])$/.exec(s);
    return m ? Number(m[1]) : 0;
  }
  function persistentBubbleLayer(layer) {
    const s = String(layer || '').trim();
    if (s === 'BbS') return 1;
    const m = /^BbS([1-8])$/.exec(s);
    return m ? Number(m[1]) : 0;
  }
  function isActorLayer(layer) {
    return dynamicActorLayer(layer) > 0 || persistentActorLayer(layer) > 0;
  }
  function isPersistentActor(layer) {
    return persistentActorLayer(layer) > 0;
  }
  function isBubbleLayer(layer) {
    const s = String(layer || '').trim();
    return s === 'Bb' || persistentBubbleLayer(s) > 0 || s === 'BbS';
  }
  function isKnownStageLayer(layer) {
    return layer === 'BG2' || layer === 'BG1' || isActorLayer(layer) || isBubbleLayer(layer) || /^X\d+$/.test(String(layer || ''));
  }

  function list(docOrCfg) {
    const cfg = docOrCfg && (docOrCfg.config && typeof docOrCfg.config === 'object' ? docOrCfg.config : docOrCfg);
    const z = clean(cfg && cfg.zorder);
    return z.length ? z : DEFAULT_ZORDER.slice();
  }

  // 空或缺失的 zorder 补成回声工坊默认值，避免保存/导出时写出空 Zorder 让回声工坊读成空图层。
  function ensure(doc) {
    if (!doc) return doc;
    if (!doc.config || typeof doc.config !== 'object') doc.config = {};
    const z = clean(doc.config.zorder);
    doc.config.zorder = z.length ? z : DEFAULT_ZORDER.slice();
    return doc;
  }

  // 实际绘制/发轨顺序：与内核 effective_zorder 逐条一致。
  function effective(docOrCfg) {
    const base = list(docOrCfg);
    const explicitAms = base.some((l) => persistentActorLayer(l) > 0 && l !== 'AmS');
    const explicitBbs = base.some((l) => persistentBubbleLayer(l) > 0 && l !== 'BbS');
    const explicitDynamic = new Set(base.map(dynamicActorLayer).filter((n) => n > 0));
    const anyDynamic = explicitDynamic.size > 0;
    const out = [];
    const push = (layer) => { if (!out.includes(layer)) out.push(layer); };
    let pushedExtraDynamic = false;
    for (const layer of base) {
      if (anyDynamic && !pushedExtraDynamic && dynamicActorLayer(layer) > 0) {
        for (let n = MAX_DYNAMIC; n >= 4; n--) {
          if (!explicitDynamic.has(n)) push('Am' + n);
        }
        pushedExtraDynamic = true;
      }
      if (layer === 'AmS') {
        if (explicitAms) push('AmS1');
        else for (let n = 1; n <= MAX_PERSISTENT_SPRITES; n++) push('AmS' + n);
      } else if (layer === 'BbS') {
        if (explicitBbs) push('BbS1');
        else for (let n = 1; n <= MAX_PERSISTENT_BUBBLES; n++) push('BbS' + n);
      } else {
        push(layer);
      }
    }
    return out;
  }

  // 角色页默认预览：对齐 CTBPreviewCanvas.preview —— 只认 Am1 与 Bb，按 zorder 顺序决定叠放。
  function previewLayers(docOrCfg) {
    const out = [];
    for (const layer of list(docOrCfg)) {
      if (layer === 'Am1' && !out.includes('char')) out.push('char');
      else if (layer === 'Bb' && !out.includes('bubble')) out.push('bubble');
    }
    // 两项都没写时保留一个可用的默认顺序，避免整页空白；写了的按原版只画写到的层。
    return out.length ? out : ['char', 'bubble'];
  }

  // 立绘/气泡的图层槽位：优先用内核编译真值 `layer`，旧编译产物再按 persistent/slot 回退。
  function spriteLayer(sp) {
    const declared = String((sp && sp.layer) || '').trim();
    if (declared) return declared;
    const slot = Math.max(0, Math.floor(Number(sp && sp.slot) || 0));
    if (sp && sp.persistent) return 'AmS' + Math.min(MAX_PERSISTENT_SPRITES, slot + 1);
    return 'Am' + Math.min(MAX_DYNAMIC, slot + 1);
  }

  function bubbleLayer(b) {
    const declared = String((b && b.layer) || '').trim();
    if (declared) return declared;
    if (b && b.persistent) {
      const slot = Math.max(0, Math.floor(Number(b && b.slot) || 0));
      return 'BbS' + Math.min(MAX_PERSISTENT_BUBBLES, slot + 1);
    }
    return 'Bb';
  }

  // 舞台各图层的叠放顺序：按扩展后的 zorder 从下到上返回每个可渲染层。
  // 返回 [{ key, index }]；zorder 里没有写的层不参与绘制（同回声工坊 OutputType.render）。
  function stagePhases(docOrCfg) {
    const z = effective(docOrCfg);
    const out = [];
    for (let i = 0; i < z.length; i++) {
      if (isKnownStageLayer(z[i])) out.push({ key: z[i], index: i });
    }
    return out;
  }

  const _esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  function describeLayer(raw, tokens) {
    const key = String(raw || '').trim();
    const all = Array.isArray(tokens) ? tokens : [];
    const hasExplicitAms = all.some((l) => persistentActorLayer(l) > 0 && l !== 'AmS');
    const hasExplicitBbs = all.some((l) => persistentBubbleLayer(l) > 0 && l !== 'BbS');
    if (key === 'BG2') return { key, kind: 'bg', role: '背景 2（远景）', note: '' };
    if (key === 'BG1') return { key, kind: 'bg', role: '背景 1（近景）', note: '' };
    const dyn = dynamicActorLayer(key);
    if (dyn > 0) return { key, kind: 'actor', role: dyn === 1 ? '主角立绘' : `动态立绘 ${dyn}`, note: '' };
    if (key === 'AmS') return { key, kind: 'pactor', role: '常驻立绘', note: hasExplicitAms ? '=AmS1' : '展开×8' };
    const pa = persistentActorLayer(key);
    if (pa > 0) return { key, kind: 'pactor', role: `常驻立绘 ${pa}`, note: '' };
    if (key === 'Bb') return { key, kind: 'bubble', role: '发言气泡', note: '' };
    if (key === 'BbS') return { key, kind: 'bubble', role: '常驻气泡', note: hasExplicitBbs ? '=BbS1' : '展开×8' };
    const pb = persistentBubbleLayer(key);
    if (pb > 0) return { key, kind: 'bubble', role: `常驻气泡 ${pb}`, note: '' };
    if (/^X\d+$/.test(key)) return { key, kind: 'custom', role: `自定义层 ${key.slice(1)}`, note: '' };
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
        const ci = knownTokens.slice(0, slotIdx).filter((t) => /^X\d+$/.test(t)).length;
        return { cls: 'zpv-card zpv-custom', style: `top:${22 + (ci % 4) * 11}%;left:${24 + (ci % 4) * 10}%`, body: `<span class="zpv-tag">${_esc(k)}</span>` };
      }
      return null;
    }

    function draw() {
      const tokens = parseInput(inputEl.value);
      const isEmpty = tokens.length === 0;
      const shown = isEmpty ? DEFAULT_ZORDER.slice() : tokens;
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
      const arr = tokens.length ? tokens : DEFAULT_ZORDER.slice();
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
        inputEl.value = DEFAULT_ZORDER.join(',');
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

  MW.EchoOrder = {
    DEFAULT_ZORDER, MAX_DYNAMIC, MAX_PERSISTENT_SPRITES, MAX_PERSISTENT_BUBBLES,
    list, effective, ensure, previewLayers, spriteLayer, bubbleLayer, stagePhases,
    dynamicActorLayer, persistentActorLayer, persistentBubbleLayer,
    isActorLayer, isPersistentActor, isBubbleLayer, isKnownStageLayer,
    describeLayer, analyzeZorder, mountZorderPreview,
  };
})(window.MW);
