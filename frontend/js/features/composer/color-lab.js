/* Layer: feature (composer)
 * Responsibility: DaVinci 式调色工作台（Color Lab）：在演出台选中 cine.lut 时提供可折叠的三向色轮
 *                 （Lift 阴影 / Gamma 中间调 / Gain 高光）、对比度/饱和度/色温/色调滑块、
 *                 Rust/WASM 矢量示波器（含肤色线）、一键自动白平衡、A/B 分屏对比滑条与
 *                 自定义调色预设管理（localStorage 持久化），实时烘焙为 17³ 3D LUT（导出可升至 33³ .cube）。
 * Depends on: window.MW.{FilmColor, Rules, toast}.
 * Exposes: MW.Features.Composer.ColorLab = { html(esc), hydrate(root, sourceCanvas, opts), PRESETS_KEY, defaultState }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  const PRESETS_KEY = 'mw.colorPresets.v1';
  const STATE_KEY = 'mw.colorLab.open';

  function defaultState() {
    return {
      lift: [0, 0],
      gamma: [0, 0],
      gain: [0, 0],
      contrast: 1.0,
      saturation: 1.0,
      warmth: 0.0,
      tint: 0.0,
    };
  }

  let curState = defaultState();
  let splitOn = false;
  let splitPos = 0.5;

  function readPresets() {
    try {
      const raw = JSON.parse(localStorage.getItem(PRESETS_KEY) || '[]');
      return Array.isArray(raw) ? raw.filter((x) => x && typeof x.name === 'string' && x.state) : [];
    } catch (_) { return []; }
  }
  function savePresets(list) {
    try { localStorage.setItem(PRESETS_KEY, JSON.stringify(list.slice(0, 24))); } catch (_) {}
  }

  // Convert wheel polar puck offset (x,y in [-1,1]) to RGB directional bias
  function wheelToRgb(xy, scale) {
    const x = xy[0], y = -xy[1]; // up = red/yellow bias, right = cyan/blue rotated cleanly
    const r = x * 0.0 + y * 0.85;
    const g = -x * 0.72 - y * 0.42;
    const b = x * 0.72 - y * 0.42;
    return [r * scale, g * scale, b * scale];
  }

  function cdlParamsFrom(st, size = 17) {
    const lf = wheelToRgb(st.lift, 0.24);
    const gm = wheelToRgb(st.gamma, 0.65);
    const gn = wheelToRgb(st.gain, 0.48);
    return {
      size,
      liftR: lf[0], liftG: lf[1], liftB: lf[2],
      gammaR: Math.max(0.35, 1 + gm[0]),
      gammaG: Math.max(0.35, 1 + gm[1]),
      gammaB: Math.max(0.35, 1 + gm[2]),
      gainR: Math.max(0.35, 1 + gn[0]),
      gainG: Math.max(0.35, 1 + gn[1]),
      gainB: Math.max(0.35, 1 + gn[2]),
      contrast: st.contrast,
      pivot: 0.5,
      saturation: st.saturation,
      warmth: st.warmth,
      tint: st.tint,
    };
  }

  function drawWheel(canvas, xy) {
    const g = canvas.getContext('2d');
    const w = canvas.width, h = canvas.height, cx = w / 2, cy = h / 2, rad = Math.min(cx, cy) - 3;
    g.clearRect(0, 0, w, h);
    // Crisp chromatic ring derived directly from wheelToRgb so displayed hue matches RGB push 1:1
    for (let deg = 0; deg < 360; deg += 4) {
      const a0 = (deg - 2) * Math.PI / 180;
      const a1 = (deg + 3) * Math.PI / 180;
      const amid = deg * Math.PI / 180;
      const vec = wheelToRgb([Math.cos(amid), Math.sin(amid)], 1.0);
      const mn = Math.min(vec[0], vec[1], vec[2]);
      const mx = Math.max(vec[0], vec[1], vec[2]);
      const span = Math.max(0.001, mx - mn);
      const cr = Math.round(70 + ((vec[0] - mn) / span) * 168);
      const cg = Math.round(70 + ((vec[1] - mn) / span) * 168);
      const cb = Math.round(70 + ((vec[2] - mn) / span) * 168);
      g.beginPath();
      g.moveTo(cx, cy);
      g.arc(cx, cy, rad, a0, a1);
      g.closePath();
      g.fillStyle = `rgb(${cr},${cg},${cb})`;
      g.fill();
    }
    const inner = g.createRadialGradient(cx, cy, 0, cx, cy, rad);
    inner.addColorStop(0, 'rgba(28,32,42,0.94)');
    inner.addColorStop(0.75, 'rgba(28,32,42,0.52)');
    inner.addColorStop(1, 'rgba(28,32,42,0.08)');
    g.fillStyle = inner;
    g.beginPath(); g.arc(cx, cy, rad, 0, Math.PI * 2); g.fill();
    g.strokeStyle = 'rgba(255,255,255,0.28)'; g.lineWidth = 1;
    g.beginPath(); g.arc(cx, cy, rad, 0, Math.PI * 2); g.stroke();
    g.beginPath(); g.moveTo(cx - rad, cy); g.lineTo(cx + rad, cy); g.moveTo(cx, cy - rad); g.lineTo(cx, cy + rad); g.stroke();
    // Indicator puck
    const px = cx + xy[0] * (rad - 4), py = cy + xy[1] * (rad - 4);
    g.fillStyle = '#ffffff';
    g.strokeStyle = '#11151d';
    g.lineWidth = 1.5;
    g.beginPath(); g.arc(px, py, 4.2, 0, Math.PI * 2); g.fill(); g.stroke();
  }

  function drawVectorscope(host, src) {
    const cv = host?.querySelector('.cm-cl-vs');
    if (!cv || !MW.FilmColor?.vectorscope || !MW.Rules?.ready) return;
    try {
      const mini = document.createElement('canvas'); mini.width = 64; mini.height = 36;
      const mg = mini.getContext('2d');
      mg.drawImage(src, 0, 0, 64, 36);
      const vs = MW.FilmColor.vectorscope(mg.getImageData(0, 0, 64, 36).data);
      const w = cv.width, h = cv.height, cx = w / 2, cy = h / 2, r = Math.min(cx, cy) - 4;
      const g = cv.getContext('2d');
      g.clearRect(0, 0, w, h);
      g.fillStyle = '#10141c';
      g.beginPath(); g.arc(cx, cy, r, 0, Math.PI * 2); g.fill();
      g.strokeStyle = 'rgba(180,200,224,0.22)'; g.lineWidth = 1;
      g.beginPath(); g.arc(cx, cy, r, 0, Math.PI * 2); g.stroke();
      g.beginPath(); g.arc(cx, cy, r * 0.5, 0, Math.PI * 2); g.stroke();
      // Skin-tone axis line (~123 deg in Cb/Cr plane)
      g.strokeStyle = 'rgba(255,196,138,0.45)';
      g.beginPath();
      g.moveTo(cx, cy);
      g.lineTo(cx + Math.cos(-2.147) * r, cy + Math.sin(-2.147) * r);
      g.stroke();
      // Plot 32×32 density cells
      const n = vs.size || 32, grid = vs.grid || [];
      const cw = (r * 2) / n, ch = (r * 2) / n;
      for (let y = 0; y < n; y++) {
        for (let x = 0; x < n; x++) {
          const val = grid[y * n + x] || 0;
          if (!val) continue;
          const a = Math.min(1, 0.22 + (val / 1000) * 0.78);
          g.fillStyle = `rgba(110, 232, 200, ${a.toFixed(3)})`;
          g.fillRect(cx - r + x * cw, cy - r + y * ch, Math.max(1.8, cw), Math.max(1.8, ch));
        }
      }
      // BT.709 target labels
      const marks = [['R', -0.11, -0.5, '#ff6868'], ['B', 0.5, 0.04, '#6aa8ff'], ['G', -0.38, 0.45, '#68e28e']];
      g.font = 'bold 8px sans-serif'; g.textAlign = 'center'; g.textBaseline = 'middle';
      for (const [lbl, cb, cr, col] of marks) {
        g.fillStyle = col;
        g.fillText(lbl, cx + cb * r * 1.48, cy - cr * r * 1.48);
      }
      const meta = host.querySelector('[data-cl-vs-meta]');
      if (meta) meta.textContent = `饱 ${(vs.avgSat / 10).toFixed(0)}% · 肤 ${(vs.skinRatio / 10).toFixed(0)}%`;
    } catch (_) {}
  }

  function html(esc) {
    const safe = esc || ((s) => String(s == null ? '' : s));
    const isOpen = (() => { try { return localStorage.getItem(STATE_KEY) === '1'; } catch (_) { return false; } })();
    const presets = readPresets();
    return `<details class="cm-color-lab" data-color-lab="1"${isOpen ? ' open' : ''}>
      <summary class="cm-cl-sum"><b>专业调色盘 · CDL / 矢量示波器</b><small>${presets.length ? `${presets.length} 预设` : '三向色轮'}</small></summary>
      <div class="cm-cl-body">
        <div class="cm-cl-wheels">
          <div class="cm-cl-wheel-box"><canvas class="cm-cl-wheel" data-cl-wheel="lift" width="68" height="68" title="拖动调节阴影色偏，双击归零"></canvas><span>阴影</span></div>
          <div class="cm-cl-wheel-box"><canvas class="cm-cl-wheel" data-cl-wheel="gamma" width="68" height="68" title="拖动调节中间调色偏，双击归零"></canvas><span>中间</span></div>
          <div class="cm-cl-wheel-box"><canvas class="cm-cl-wheel" data-cl-wheel="gain" width="68" height="68" title="拖动调节高光色偏，双击归零"></canvas><span>高光</span></div>
        </div>
        <div class="cm-cl-sliders">
          <label><span>对比</span><input type="range" min="0.4" max="2.0" step="0.02" data-cl-slider="contrast" value="${curState.contrast.toFixed(2)}"></label>
          <label><span>饱和</span><input type="range" min="0" max="2.2" step="0.02" data-cl-slider="saturation" value="${curState.saturation.toFixed(2)}"></label>
          <label><span>色温</span><input type="range" min="-1" max="1" step="0.02" data-cl-slider="warmth" value="${curState.warmth.toFixed(2)}"></label>
          <label><span>色调</span><input type="range" min="-1" max="1" step="0.02" data-cl-slider="tint" value="${curState.tint.toFixed(2)}"></label>
        </div>
        <div class="cm-cl-actions">
          <button type="button" class="cm-cl-btn" data-cl-awb="1" title="按 Rust/WASM 灰世界算法自动校准色温与色调">自动白平衡</button>
          <button type="button" class="cm-cl-btn${splitOn ? ' is-active' : ''}" data-cl-split="1" aria-pressed="${splitOn}" title="在舞台画布上开启左原图 / 右调色 A/B 分屏对比">分屏对比</button>
          <button type="button" class="cm-cl-btn" data-cl-reset="1" title="重置色轮与滑块">归零</button>
        </div>
        <div class="cm-cl-split-row" data-cl-split-row${splitOn ? '' : ' hidden'}>
          <span>原图 | 调色</span>
          <input type="range" min="0.05" max="0.95" step="0.01" data-cl-split-range value="${splitPos.toFixed(2)}" aria-label="分屏对比位置">
        </div>
        <div class="cm-cl-scope-row">
          <canvas class="cm-cl-vs" width="84" height="84" aria-label="矢量示波器"></canvas>
          <div class="cm-cl-vs-info">
            <b>矢量示波器</b>
            <small data-cl-vs-meta>饱 -- · 肤 --</small>
            <button type="button" class="cm-cl-btn" data-cl-export33="1" title="将当前三向色轮烘焙为 33 阶 Adobe .cube 导出">导出 33 阶 .cube</button>
          </div>
        </div>
        <div class="cm-cl-presets">
          <div class="cm-cl-preset-save">
            <input type="text" class="cm-cl-preset-name" placeholder="保存当前调色为预设…" maxlength="24" aria-label="调色预设名称">
            <button type="button" class="cm-cl-btn" data-cl-save="1">保存</button>
          </div>
          <div class="cm-cl-preset-list" data-cl-preset-list>${presets.map((p, i) =>
            `<span class="cm-cl-preset-chip"><button type="button" data-cl-preset-use="${i}">${safe(p.name)}</button><button type="button" class="cm-cl-preset-del" data-cl-preset-del="${i}" aria-label="删除预设：${safe(p.name)}">×</button></span>`
          ).join('')}</div>
        </div>
      </div>
    </details>`;
  }

  function hydrate(root, sourceCanvas, opts = {}) {
    const host = root?.querySelector('[data-color-lab="1"]');
    if (!host) return;
    host.addEventListener('toggle', () => {
      try { localStorage.setItem(STATE_KEY, host.open ? '1' : '0'); } catch (_) {}
    });

    const bake = (commit) => {
      if (!MW.FilmColor?.cdlTable || !MW.Rules?.ready) return;
      try {
        const res = MW.FilmColor.cdlTable(cdlParamsFrom(curState, 17));
        if (res?.raw && typeof opts.onApplyRaw === 'function') opts.onApplyRaw(res.raw, !!commit);
      } catch (err) { MW.toast?.(err?.message || '调色烘焙失败', 'warn', 1800); }
    };

    const syncUi = () => {
      host.querySelectorAll('[data-cl-wheel]').forEach((cv) => {
        drawWheel(cv, curState[cv.dataset.clWheel] || [0, 0]);
      });
      host.querySelectorAll('[data-cl-slider]').forEach((inp) => {
        const k = inp.dataset.clSlider;
        if (curState[k] != null) inp.value = String(curState[k].toFixed(2));
      });
    };

    host.querySelectorAll('[data-cl-wheel]').forEach((cv) => {
      const zone = cv.dataset.clWheel;
      let dragging = false;
      const update = (e, commit) => {
        const rect = cv.getBoundingClientRect();
        const cx = rect.left + rect.width / 2, cy = rect.top + rect.height / 2;
        const maxR = Math.max(12, Math.min(rect.width, rect.height) / 2 - 4);
        let dx = (e.clientX - cx) / maxR, dy = (e.clientY - cy) / maxR;
        const dist = Math.hypot(dx, dy);
        if (dist > 1) { dx /= dist; dy /= dist; }
        curState[zone] = [dx, dy];
        drawWheel(cv, curState[zone]);
        bake(commit);
      };
      cv.addEventListener('pointerdown', (e) => {
        e.stopPropagation(); dragging = true;
        cv.setPointerCapture?.(e.pointerId);
        update(e, false);
      });
      cv.addEventListener('pointermove', (e) => { if (dragging) update(e, false); });
      cv.addEventListener('pointerup', (e) => { if (dragging) { dragging = false; update(e, true); } });
      cv.addEventListener('pointercancel', () => { dragging = false; });
      cv.addEventListener('dblclick', (e) => {
        e.stopPropagation();
        curState[zone] = [0, 0];
        drawWheel(cv, [0, 0]);
        bake(true);
      });
    });

    host.querySelectorAll('[data-cl-slider]').forEach((inp) => {
      const k = inp.dataset.clSlider;
      inp.addEventListener('input', () => { curState[k] = +inp.value; bake(false); });
      inp.addEventListener('change', () => { curState[k] = +inp.value; bake(true); });
    });

    host.querySelector('[data-cl-awb]')?.addEventListener('click', (e) => {
      e.stopPropagation();
      if (!MW.FilmColor?.autoWhiteBalance || !MW.Rules?.ready) return;
      try {
        const src = typeof opts.getRawCanvas === 'function' ? opts.getRawCanvas() : sourceCanvas;
        const mini = document.createElement('canvas'); mini.width = 96; mini.height = 54;
        const mg = mini.getContext('2d');
        if (src && src.width > 0) mg.drawImage(src, 0, 0, 96, 54);
        const wb = MW.FilmColor.autoWhiteBalance(mg.getImageData(0, 0, 96, 54).data);
        if (!wb?.pixels) return MW.toast?.('当前帧无有效中间调像素', 'warn', 1800);
        curState.warmth = Math.max(-1, Math.min(1, wb.warmth || 0));
        curState.tint = Math.max(-1, Math.min(1, wb.tint || 0));
        syncUi();
        bake(true);
        MW.toast?.(`已自动白平衡（色温 ${curState.warmth.toFixed(2)} / 色调 ${curState.tint.toFixed(2)}）`, 'ok', 2000);
      } catch (err) { MW.toast?.(err?.message || '自动白平衡失败', 'warn', 1800); }
    });

    const splitBtn = host.querySelector('[data-cl-split]');
    const splitRow = host.querySelector('[data-cl-split-row]');
    const splitRange = host.querySelector('[data-cl-split-range]');
    splitBtn?.addEventListener('click', (e) => {
      e.stopPropagation();
      splitOn = !splitOn;
      splitBtn.classList.toggle('is-active', splitOn);
      splitBtn.setAttribute('aria-pressed', String(splitOn));
      if (splitRow) splitRow.hidden = !splitOn;
      opts.onSplitChange?.(splitOn, splitPos);
    });
    splitRange?.addEventListener('input', () => {
      splitPos = +splitRange.value;
      opts.onSplitChange?.(splitOn, splitPos);
    });

    host.querySelector('[data-cl-reset]')?.addEventListener('click', (e) => {
      e.stopPropagation();
      curState = defaultState();
      syncUi();
      bake(true);
    });

    host.querySelector('[data-cl-export33]')?.addEventListener('click', (e) => {
      e.stopPropagation();
      if (!MW.FilmColor?.cdlTable || !MW.FilmColor?.exportCube) return;
      try {
        const res33 = MW.FilmColor.cdlTable(cdlParamsFrom(curState, 33));
        const cube = MW.FilmColor.exportCube({ look: '自定义', lutdata: res33.raw }, 'ColorLab_Grade');
        const blob = new Blob([cube.text], { type: 'text/plain;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a'); a.href = url; a.download = cube.filename || 'ColorLab_Grade.cube';
        document.body.appendChild(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(url), 1500);
        MW.toast?.(`已导出 33 阶色表「${cube.filename}」`, 'ok', 2000);
      } catch (err) { MW.toast?.(err?.message || '导出失败', 'warn', 2000); }
    });

    const renderPresets = () => {
      const box = host.querySelector('[data-cl-preset-list]');
      if (!box) return;
      const list = readPresets();
      box.innerHTML = '';
      list.forEach((p, i) => {
        const chip = document.createElement('span'); chip.className = 'cm-cl-preset-chip';
        const useBtn = document.createElement('button'); useBtn.type = 'button'; useBtn.textContent = p.name;
        useBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          curState = { ...defaultState(), ...p.state };
          syncUi();
          bake(true);
        });
        const delBtn = document.createElement('button'); delBtn.type = 'button'; delBtn.className = 'cm-cl-preset-del'; delBtn.textContent = '×';
        delBtn.setAttribute('aria-label', `删除预设：${p.name}`);
        delBtn.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const cur = readPresets(); cur.splice(i, 1); savePresets(cur); renderPresets();
        });
        chip.append(useBtn, delBtn);
        box.appendChild(chip);
      });
    };
    host.querySelector('[data-cl-save]')?.addEventListener('click', (e) => {
      e.stopPropagation();
      const inp = host.querySelector('.cm-cl-preset-name');
      const name = String(inp?.value || '').trim();
      if (!name) return MW.toast?.('请先输入预设名称', 'warn', 1600);
      const list = readPresets().filter((p) => p.name !== name);
      list.unshift({ name, state: structuredClone(curState) });
      savePresets(list);
      if (inp) inp.value = '';
      renderPresets();
      MW.toast?.(`已保存调色预设「${name}」`, 'ok', 1600);
    });

    syncUi();
    renderPresets();
    if (sourceCanvas && sourceCanvas.width > 0) drawVectorscope(host, sourceCanvas);
  }

  MW.Features.Composer.ColorLab = { html, hydrate, PRESETS_KEY, defaultState };
})();
