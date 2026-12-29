/* Layer: feature (composer)
 * Responsibility: 28 款 Rust/WASM 3D LUT 色表可视化预览图库：在演出台检查器选中 cine.lut 时，
 *                 从当前合成画布（或内置明暗样图）生成 160×90 缩略底图，分帧通过 WebGL2/WASM 渲染全部
 *                 28 款色表；提供分类筛选（全部/收藏/电影/悬疑/自然/复古/风格）、实时关键词搜索、
 *                 收藏星标（localStorage 持久化）、网格方向键导航、按住对比原图与 .cube / .png 色表导入导出。
 * Depends on: window.MW.{FilmColor, LensPixels, Rules}.
 * Exposes: MW.Features.Composer.LutGallery = { html(currentLook, esc), hydrate(root, sourceCanvas, opts), CATEGORIES, LOOK_CAT }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  const FAV_KEY = 'mw.lutFavorites.v1';
  let renderToken = 0;
  let activeCat = 'all';
  let activeQuery = '';

  function readFavs() {
    try {
      const raw = JSON.parse(localStorage.getItem(FAV_KEY) || '[]');
      return new Set(Array.isArray(raw) ? raw.filter((v) => typeof v === 'string') : []);
    } catch (_) { return new Set(); }
  }
  function saveFavs(set) {
    try { localStorage.setItem(FAV_KEY, JSON.stringify(Array.from(set))); } catch (_) {}
  }

  const CATEGORIES = [
    ['all', '全部'],
    ['fav', '收藏'],
    ['cinema', '电影'],
    ['thriller', '悬疑'],
    ['nature', '自然'],
    ['vintage', '复古'],
    ['style', '风格'],
  ];

  const LOOK_CAT = {
    '原始色彩': 'cinema', '室内暖调': 'cinema', '冷夜色调': 'cinema', '青橙电影': 'cinema',
    '黄昏金调': 'cinema', '月夜蓝调': 'cinema', '胶片高感': 'cinema', '梦境柔光': 'cinema',
    '克苏鲁幽绿': 'thriller', '猩红警戒': 'thriller', '深海幽影': 'thriller', '阴郁冷灰': 'thriller', '暮紫幻境': 'thriller',
    '雪国冰蓝': 'nature', '清新日系': 'nature', '樱花粉调': 'nature', '森林绿调': 'nature', '翡翠森林': 'nature',
    '棕褐回忆': 'vintage', '胶片暖黄': 'vintage', '褪色回忆': 'vintage', '复古港风': 'vintage',
    '经典黑白': 'vintage', '高反差黑白': 'vintage', '老报纸泛黄': 'vintage',
    '赛博霓虹': 'style', '蒸汽波紫青': 'style', '和风浮世绘': 'style',
  };

  function makeFallbackSource(w, h) {
    const c = document.createElement('canvas'); c.width = w; c.height = h;
    const g = c.getContext('2d');
    const sky = g.createLinearGradient(0, 0, 0, h);
    sky.addColorStop(0, '#13213e'); sky.addColorStop(0.58, '#465889'); sky.addColorStop(1, '#f1a074');
    g.fillStyle = sky; g.fillRect(0, 0, w, h);
    g.fillStyle = '#fff3cf'; g.beginPath(); g.arc(w * 0.74, h * 0.28, h * 0.14, 0, Math.PI * 2); g.fill();
    g.fillStyle = '#182136'; g.fillRect(0, h * 0.56, w * 0.28, h * 0.44); g.fillRect(w * 0.7, h * 0.62, w * 0.3, h * 0.38);
    g.fillStyle = '#202436'; g.beginPath(); g.ellipse(w * 0.48, h * 0.88, w * 0.08, h * 0.24, 0, 0, Math.PI * 2); g.fill();
    g.fillStyle = '#f5dac8'; g.beginPath(); g.arc(w * 0.48, h * 0.54, h * 0.11, 0, Math.PI * 2); g.fill();
    g.fillStyle = '#ff3858'; g.fillRect(w * 0.22, h * 0.72, w * 0.08, h * 0.05);
    g.fillStyle = '#38f0ff'; g.fillRect(w * 0.31, h * 0.72, w * 0.08, h * 0.05);
    return c;
  }

  function captureSource(sourceCanvas) {
    const w = 160, h = 90;
    if (sourceCanvas && sourceCanvas.width > 0 && sourceCanvas.height > 0) {
      try {
        const c = document.createElement('canvas'); c.width = w; c.height = h;
        const g = c.getContext('2d');
        g.drawImage(sourceCanvas, 0, 0, w, h);
        const probe = g.getImageData(w >> 1, h >> 1, 1, 1).data;
        if (probe[3] > 0) return c;
      } catch (_) {}
    }
    return makeFallbackSource(w, h);
  }

  function matches(name, cat, q, favs) {
    if (cat === 'fav') { if (!favs.has(name)) return false; }
    else if (cat !== 'all' && (LOOK_CAT[name] || 'style') !== cat) return false;
    if (!q) return true;
    return name.toLowerCase().includes(q);
  }

  function scopeHtml(showAutoBtn = false) {
    return `<div class="cm-lut-scope" aria-label="画面直方图">
      <canvas class="cm-lut-hist" width="256" height="44" aria-hidden="true"></canvas>
      <div class="cm-lut-scope-meta"><span data-lut-scope-luma>均亮 --</span><span data-lut-scope-clip>暗/亮溢 --</span><span data-lut-scope-auto>建议 --</span></div>
      ${showAutoBtn ? '<button type="button" class="cm-lut-auto" data-lut-auto="1" title="按 Rust/WASM 0.5%/99.5% 分位自动填入黑场/白场/伽马（单次撤销）">应用自动色阶</button>' : ''}
    </div>`;
  }

  function html(currentLook, esc) {
    const safe = esc || ((s) => String(s == null ? '' : s));
    const looks = MW.FilmColor?.looks || [];
    if (!looks.length) return '';
    const favs = readFavs();
    return `<div class="cm-lut-gallery" role="group" aria-label="28 款内置色表预览" data-lut-drop="1">
      <div class="cm-lut-gallery-head"><b>色表预览</b><small class="cm-lut-count">${looks.length} 款</small><button type="button" class="cm-lut-export" data-lut-export="1" title="将当前色表导出为 Adobe .cube（可用于 Premiere / DaVinci）">导出 .cube</button></div>
      ${scopeHtml(false)}
      <div class="cm-lut-tools">
        <div class="cm-lut-search-row">
          <input type="search" class="cm-lut-search" placeholder="搜索色表 · 可拖入 .cube" aria-label="搜索色表" value="${safe(activeQuery)}">
          <button type="button" class="cm-lut-compare" data-lut-compare="1" title="按住查看关闭当前色表后的原图（不修改工程或撤销记录）" aria-label="按住对比原图">对比原图</button>
        </div>
        <div class="cm-lut-cats" role="tablist" aria-label="色表分类">${CATEGORIES.map(([id, label]) =>
          `<button type="button" role="tab" aria-selected="${id === activeCat}" class="cm-lut-cat${id === activeCat ? ' on' : ''}" data-lut-cat="${id}">${id === 'fav' && favs.size ? `${label} ${favs.size}` : label}</button>`
        ).join('')}</div>
      </div>
      <div class="cm-lut-grid">${looks.map((name) => {
        const on = name === currentLook;
        const fav = favs.has(name);
        const cat = LOOK_CAT[name] || 'style';
        const hidden = !matches(name, activeCat, activeQuery.trim().toLowerCase(), favs);
        return `<div class="cm-lut-card" data-lut-card="${safe(name)}" data-lut-cat-item="${cat}"${hidden ? ' hidden' : ''}><button type="button" class="cm-lut-item${on ? ' on' : ''}" data-cm="lutPick:${safe(name)}" data-lut-look="${safe(name)}" aria-pressed="${on}" title="应用色表：${safe(name)}"><canvas width="160" height="90" aria-hidden="true"></canvas><span>${safe(name)}</span></button><button type="button" class="cm-lut-fav${fav ? ' is-fav' : ''}" data-lut-fav="${safe(name)}" aria-pressed="${fav}" aria-label="${fav ? '取消收藏' : '收藏'}色表：${safe(name)}" title="${fav ? '取消收藏' : '收藏'}">${fav ? '★' : '☆'}</button></div>`;
      }).join('')}</div>
      <p class="cm-lut-empty" hidden>没有匹配的色表</p>
    </div>`;
  }

  function applyFilter(host) {
    const favs = readFavs();
    const q = activeQuery.trim().toLowerCase();
    const cards = host.querySelectorAll('[data-lut-card]');
    let shown = 0;
    cards.forEach((card) => {
      const ok = matches(card.dataset.lutCard || '', activeCat, q, favs);
      card.hidden = !ok;
      if (ok) shown++;
    });
    const favTab = host.querySelector('[data-lut-cat="fav"]');
    if (favTab) favTab.textContent = favs.size ? `收藏 ${favs.size}` : '收藏';
    const cnt = host.querySelector('.cm-lut-count');
    if (cnt) cnt.textContent = shown === cards.length ? `${cards.length} 款` : `${shown} / ${cards.length} 款`;
    const empty = host.querySelector('.cm-lut-empty');
    if (empty) {
      empty.hidden = shown > 0;
      empty.textContent = activeCat === 'fav' && !favs.size ? '暂无收藏色表，点卡片右上角 ☆ 添加' : '没有匹配的色表';
    }
  }

  function bindControls(host, opts) {
    const search = host.querySelector('.cm-lut-search');
    if (search) {
      search.addEventListener('input', () => {
        activeQuery = search.value;
        applyFilter(host);
      });
      search.addEventListener('keydown', (e) => {
        if (e.key === 'Escape' && search.value) {
          e.stopPropagation();
          search.value = '';
          activeQuery = '';
          applyFilter(host);
        }
      });
    }
    host.querySelectorAll('[data-lut-cat]').forEach((tab) => {
      tab.addEventListener('click', (e) => {
        e.stopPropagation();
        activeCat = tab.dataset.lutCat || 'all';
        host.querySelectorAll('[data-lut-cat]').forEach((b) => {
          const on = b === tab;
          b.classList.toggle('on', on);
          b.setAttribute('aria-selected', String(on));
        });
        applyFilter(host);
      });
    });
    host.querySelectorAll('[data-lut-fav]').forEach((favBtn) => {
      favBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        const name = favBtn.dataset.lutFav || '';
        if (!name) return;
        const favs = readFavs();
        const next = !favs.has(name);
        if (next) favs.add(name); else favs.delete(name);
        saveFavs(favs);
        favBtn.classList.toggle('is-fav', next);
        favBtn.setAttribute('aria-pressed', String(next));
        favBtn.setAttribute('aria-label', `${next ? '取消收藏' : '收藏'}色表：${name}`);
        favBtn.title = next ? '取消收藏' : '收藏';
        favBtn.textContent = next ? '★' : '☆';
        applyFilter(host);
      });
    });
    const grid = host.querySelector('.cm-lut-grid');
    if (grid) {
      grid.addEventListener('keydown', (e) => {
        const delta = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowDown' ? 2 : e.key === 'ArrowUp' ? -2 : 0;
        if (!delta) return;
        const visible = Array.from(grid.querySelectorAll('.cm-lut-card:not([hidden]) .cm-lut-item'));
        const cur = visible.indexOf(document.activeElement);
        if (cur < 0 || !visible.length) return;
        e.preventDefault();
        e.stopPropagation();
        const nextIdx = Math.max(0, Math.min(visible.length - 1, cur + delta));
        visible[nextIdx].focus();
      });
    }
    const exportBtn = host.querySelector('[data-lut-export]');
    if (exportBtn && typeof opts?.onExportCube === 'function') {
      exportBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        opts.onExportCube();
      });
    }
    const compareBtn = host.querySelector('[data-lut-compare]');
    if (compareBtn && typeof opts?.onCompare === 'function') {
      let comparing = false;
      const setCompare = (on) => {
        if (comparing === on) return;
        comparing = on;
        compareBtn.classList.toggle('is-active', on);
        compareBtn.setAttribute('aria-pressed', String(on));
        opts.onCompare(on);
      };
      compareBtn.addEventListener('pointerdown', (e) => {
        e.stopPropagation();
        setCompare(true);
      });
      compareBtn.addEventListener('pointerup', () => setCompare(false));
      compareBtn.addEventListener('pointerleave', () => setCompare(false));
      compareBtn.addEventListener('pointercancel', () => setCompare(false));
      compareBtn.addEventListener('blur', () => setCompare(false));
      compareBtn.addEventListener('keydown', (e) => {
        if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); setCompare(true); }
      });
      compareBtn.addEventListener('keyup', (e) => {
        if (e.key === ' ' || e.key === 'Enter') setCompare(false);
      });
    }
    if (typeof opts?.onDropFile === 'function') {
      const toggle = (on) => host.classList.toggle('is-drop-over', on);
      host.addEventListener('dragover', (e) => {
        if (!e.dataTransfer?.types?.includes('Files')) return;
        e.preventDefault();
        toggle(true);
      });
      host.addEventListener('dragleave', (e) => {
        if (!host.contains(e.relatedTarget)) toggle(false);
      });
      host.addEventListener('drop', (e) => {
        const file = e.dataTransfer?.files?.[0];
        if (!file) return;
        e.preventDefault();
        e.stopPropagation();
        toggle(false);
        if (!/\.(cube|png)$/i.test(file.name)) {
          MW.toast?.('请拖入 .cube 或 PNG 色表文件', 'warn', 2000);
          return;
        }
        opts.onDropFile(file);
      });
    }
    applyFilter(host);
  }

  function drawScope(host, src) {
    const canvas = host?.querySelector('.cm-lut-hist');
    if (!canvas || !MW.FilmColor?.histogram || !MW.Rules?.ready) return;
    try {
      const mini = document.createElement('canvas'); mini.width = 80; mini.height = 45;
      const mg = mini.getContext('2d');
      mg.drawImage(src, 0, 0, 80, 45);
      const px = mg.getImageData(0, 0, 80, 45).data;
      const hist = MW.FilmColor.histogram(px);
      if (!hist || !hist.pixels) return;
      const w = canvas.width, h = canvas.height;
      const g = canvas.getContext('2d');
      g.clearRect(0, 0, w, h);
      const plot = (vals, color, fill) => {
        g.beginPath();
        g.moveTo(0, h);
        for (let i = 0; i < vals.length; i++) {
          const x = (i / (vals.length - 1)) * w;
          const y = h - (vals[i] / 1000) * (h - 3) - 1;
          g.lineTo(x, y);
        }
        g.lineTo(w, h);
        g.closePath();
        if (fill) { g.fillStyle = fill; g.fill(); }
        g.strokeStyle = color;
        g.lineWidth = 1.25;
        g.stroke();
      };
      g.globalCompositeOperation = 'source-over';
      plot(hist.luma, 'rgba(104,116,136,0.72)', 'rgba(128,140,160,0.18)');
      plot(hist.r, 'rgba(218,58,58,0.84)', 'rgba(224,68,68,0.13)');
      plot(hist.g, 'rgba(32,162,86,0.84)', 'rgba(40,176,96,0.12)');
      plot(hist.b, 'rgba(42,118,228,0.86)', 'rgba(52,130,240,0.13)');
      const lEl = host.querySelector('[data-lut-scope-luma]');
      const cEl = host.querySelector('[data-lut-scope-clip]');
      const aEl = host.querySelector('[data-lut-scope-auto]');
      if (lEl) lEl.textContent = `均亮 ${hist.meanLuma}`;
      if (cEl) cEl.textContent = `溢 ${(hist.shadowClip / 10).toFixed(1)}%/${(hist.highlightClip / 10).toFixed(1)}%`;
      if (aEl) aEl.textContent = `建议 ${hist.autoBlack.toFixed(2)}-${hist.autoWhite.toFixed(2)} γ${hist.autoGamma.toFixed(2)}`;
    } catch (_) {}
  }

  function hydrate(root, sourceCanvas, opts = {}) {
    const host = root?.querySelector('.cm-lut-gallery');
    if (!host) return;
    bindControls(host, opts);
    if (!MW.FilmColor || !MW.LensPixels || !MW.Rules?.ready) return;
    const token = ++renderToken;
    const buttons = Array.from(host.querySelectorAll('[data-lut-look]'));
    const src = captureSource(sourceCanvas);
    drawScope(host, src);
    let idx = 0;

    function step() {
      if (token !== renderToken || !host.isConnected) return;
      const end = Math.min(buttons.length, idx + 4);
      for (; idx < end; idx++) {
        const btn = buttons[idx];
        const look = btn.dataset.lutLook;
        const canvas = btn.querySelector('canvas');
        if (!canvas) continue;
        const g = canvas.getContext('2d');
        g.setTransform(1, 0, 0, 1, 0, 0);
        g.clearRect(0, 0, 160, 90);
        g.drawImage(src, 0, 0, 160, 90);
        g.save();
        g.scale(160 / 1920, 90 / 1080);
        try {
          MW.LensPixels.draw(g, src, 'lut', { look, amount: 0.92, cx: 0.5, cy: 0.5 }, 0);
        } catch (_) {}
        g.restore();
      }
      if (idx < buttons.length) requestAnimationFrame(step);
      else host.dataset.hydrated = '1';
    }
    requestAnimationFrame(step);
  }

  function hydrateScope(root, sourceCanvas, opts = {}) {
    const scope = root?.querySelector('.cm-lut-scope');
    if (!scope) return;
    const src = captureSource(sourceCanvas);
    drawScope(scope, src);
    const autoBtn = scope.querySelector('[data-lut-auto]');
    if (autoBtn && typeof opts?.onAutoLevels === 'function') {
      autoBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        opts.onAutoLevels();
      });
    }
  }

  MW.Features.Composer.LutGallery = { html, scopeHtml, hydrate, hydrateScope, CATEGORIES, LOOK_CAT };
})();
