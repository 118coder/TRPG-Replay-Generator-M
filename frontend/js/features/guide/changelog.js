/* Layer: feature (guide / changelog)
 * Responsibility: 首页更新简述条、左侧历代更新预览栏与独立双栏更新公告视图（支持分类筛选、分页、本篇搜索、目录跳转、图片与 WebP 动图灯箱）。
 * Depends on: MW.esc / MW.Features.GuideIcons（可选） / guide/zh-CN/changelog.json。
 * Exposes: MW.Features.Changelog = { init, refreshHome, open, close, get isOpen }
 */
(function (MW) {
  'use strict';
  const esc = MW.esc || (s => String(s == null ? '' : s).replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c])));
  const ico = (name, size = 14, cls = '') => MW.Features?.GuideIcons?.svg ? MW.Features.GuideIcons.svg(name, size, cls) : '';
  const PER_PAGE = 10;
  const RAIL_KEY = 'mw.homeChangelogRail';
  const CATS = [
    { id: 'all', label: '全部' },
    { id: 'feature', label: '功能添加' },
    { id: 'fix', label: 'BUG修复' },
    { id: 'optimize', label: '体验优化' },
    { id: 'docs', label: '文档教程' },
  ];
  const CAT_LABEL = Object.fromEntries(CATS.map(c => [c.id, c.label]));
  const ANIM_RE = /\.(webp|gif|apng)(?:[?#].*)?$/i;

  let dataCache = null;
  let loadPromise = null;
  let view = null;

  function abs(rel) {
    return new URL(String(rel || '').replace(/^\/+/, ''), document.baseURI).href;
  }

  async function loadData() {
    if (dataCache) return dataCache;
    if (!loadPromise) {
      loadPromise = fetch(abs('guide/zh-CN/changelog.json'), { cache: 'no-cache' })
        .then(r => { if (!r.ok) throw Error('HTTP ' + r.status); return r.json(); })
        .then(json => { dataCache = json; return json; })
        .catch(err => { loadPromise = null; throw err; });
    }
    return loadPromise;
  }

  function inlineMd(text) {
    return esc(text)
      .replace(/`([^`\n]+)`/g, '<code>$1</code>')
      .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
  }

  function flatEntries(data, cat) {
    const out = [];
    for (const v of (data?.versions || [])) {
      for (let ei = 0; ei < (v.entries || []).length; ei++) {
        const e = v.entries[ei];
        if (cat && cat !== 'all' && e.category !== cat) continue;
        out.push({ version: v, entry: e, key: `${v.version}:${ei}` });
      }
    }
    return out;
  }

  function versionsForCat(data, cat) {
    const out = [];
    for (const v of (data?.versions || [])) {
      const es = (v.entries || []).map((e, ei) => ({ e, key: `${v.version}:${ei}` }))
        .filter(x => !cat || cat === 'all' || x.e.category === cat);
      if (es.length) out.push({ version: v, entries: es });
    }
    return out;
  }

  function isRailOpen() {
    try { return localStorage.getItem(RAIL_KEY) === '1'; } catch { return false; }
  }
  function setRailOpen(open) {
    try { localStorage.setItem(RAIL_KEY, open ? '1' : '0'); } catch {}
    const home = document.querySelector('#projectHome');
    if (home) home.dataset.clRail = open ? 'open' : 'closed';
  }

  function renderStripAndRail(data) {
    const strip = document.querySelector('#homeUpdateStrip');
    const rail = document.querySelector('#homeChangelogRail');
    const topBtn = document.querySelector('#homeUpdatesBtn');
    const home = document.querySelector('#projectHome');
    const versions = data?.versions || [];
    const latest = versions[0];
    if (topBtn && latest) {
      topBtn.innerHTML = `${ico('doc', 13)}<span>更新记录</span><em>${esc(latest.version)}</em>`;
      topBtn.onclick = () => open();
    }
    if (strip && latest) {
      strip.innerHTML = `<span class="cl-strip-tag">最新</span><b class="cl-strip-ver">${esc(latest.version)}</b><span class="cl-strip-date">${esc(latest.date || '')}</span><span class="cl-strip-text">${esc(latest.summary || latest.title || '')}</span><span class="cl-strip-more">查看全部 →</span>`;
      strip.hidden = false;
      strip.onclick = () => open(latest.version + ':0');
    }
    if (rail && home) {
      home.dataset.clRail = isRailOpen() ? 'open' : 'closed';
      const totalEntries = versions.reduce((n, v) => n + (v.entries || []).length, 0);
      const previewVers = versions;
      rail.innerHTML = `<button type="button" class="cl-rail-tab" data-cl-rail-open title="展开更新记录" aria-label="展开更新记录">${ico('doc', 14)}<span>更新记录</span>${ico('collapse-right', 13)}</button>
        <div class="cl-rail-panel">
          <div class="cl-rail-head">
            <span class="cl-rail-title">${ico('doc', 14)}<b>更新记录</b><small>${totalEntries} 篇</small></span>
            <button type="button" class="cl-rail-fold" data-cl-rail-toggle title="收起更新栏" aria-label="收起更新栏">${ico('collapse-left', 13)}</button>
          </div>
          <div class="cl-rail-list">${previewVers.map(v => `<div class="cl-rail-group">
            <div class="cl-rail-ver"><b>${esc(v.version)}</b>${v.current ? '<em class="cl-now">当前</em>' : ''}<span>${esc(v.date || '')}</span></div>
            ${(v.entries || []).map((e, ei) => `<button type="button" class="cl-rail-item" data-cl-open="${esc(v.version + ':' + ei)}"><span class="cl-cat" data-cat="${esc(e.category)}">${esc(CAT_LABEL[e.category] || e.category)}</span><span>${esc(e.shortTitle || v.title)}</span></button>`).join('')}
          </div>`).join('')}</div>
          <button type="button" class="cl-rail-all" data-cl-open="${esc((latest?.version || '') + ':0')}">查看全部 ${versions.length} 个版本 →</button>
        </div>`;
      rail.querySelector('[data-cl-rail-open]')?.addEventListener('click', () => setRailOpen(true));
      rail.querySelector('[data-cl-rail-toggle]')?.addEventListener('click', () => setRailOpen(false));
      rail.querySelectorAll('[data-cl-open]').forEach(btn => btn.addEventListener('click', () => open(btn.dataset.clOpen)));
    }
  }

  async function refreshHome() {
    const strip = document.querySelector('#homeUpdateStrip');
    const topBtn = document.querySelector('#homeUpdatesBtn');
    if (topBtn && !topBtn.onclick) {
      topBtn.onclick = () => {
        if (document.querySelector('#projectHome')?.dataset.clRail === 'closed') setRailOpen(true);
        open();
      };
    }
    try {
      const data = await loadData();
      renderStripAndRail(data);
    } catch {
      if (strip) strip.hidden = true;
    }
  }

  function renderArticle(entryObj, query) {
    const { version: v, entry: e } = entryObj;
    const q = String(query || '').trim().toLowerCase();
    const secs = (e.sections || []).map((s, si) => {
      const items = (s.items || []).filter(it => {
        if (!q) return true;
        const hay = [s.heading, it.sub, ...(it.bullets || []), it.caption || ''].join(' ').toLowerCase();
        return hay.includes(q);
      });
      if (!items.length && q) return null;
      return { sec: s, si, items: q ? items : (s.items || []), id: `cl-sec-${si}` };
    }).filter(Boolean);

    const mediaHtml = (m) => {
      if (!m || !m.src) return '';
      const src = abs(m.src);
      const anim = ANIM_RE.test(m.src);
      const fmt = anim ? m.src.match(/\.(webp|gif|apng)/i)[1].toUpperCase() : '';
      const cap = m.caption || m.alt || '';
      return `<figure class="cl-figure${anim ? ' is-anim' : ''}">
        <button type="button" class="cl-img-wrap" data-cl-zoom="${esc(src)}" data-cl-zoom-cap="${esc(cap)}" data-cl-zoom-fmt="${esc(fmt)}" aria-label="放大查看：${esc(cap || '更新截图')}">
          <img src="${esc(src)}" alt="${esc(m.alt || cap)}" loading="${anim ? 'eager' : 'lazy'}" decoding="async">
          ${anim ? `<span class="cl-anim-badge">${ico('anim', 12)}<span>动图 ${esc(fmt)}</span></span>` : ''}
          <span class="cl-zoom-hint">${ico('zoom', 12)} 放大</span>
        </button>
        ${cap ? `<figcaption>${esc(cap)}</figcaption>` : ''}
      </figure>`;
    };

    const mediaList = Array.isArray(e.media) ? e.media : (e.media ? [e.media] : []);
    const heroMediaHtml = !q && mediaList.length ? mediaList.map(mediaHtml).join('') : '';
    const bodyHtml = secs.length
      ? secs.map(({ sec, si, items, id }) => `<section class="cl-sec" id="${esc(id)}">
          <h2>${si + 1}. ${esc(sec.heading)}</h2>
          ${items.map(it => `<div class="cl-item">
            ${it.sub ? `<h3>${esc(it.sub)}</h3>` : ''}
            ${(it.bullets || []).length ? `<ul>${it.bullets.map(b => `<li>${inlineMd(b)}</li>`).join('')}</ul>` : ''}
            ${(it.images || []).map(mediaHtml).join('')}
          </div>`).join('')}
        </section>`).join('')
      : '<div class="cl-empty">本篇公告中没有匹配「' + esc(query) + '」的条目。</div>';

    return {
      toc: secs.map(({ sec, si, id }) => ({ id, text: `${si + 1}. ${sec.heading}` })),
      html: `<header class="cl-art-head">
          <div class="cl-art-title-row">
            <div class="cl-art-title">
              <h1>${esc(v.version)} ${esc(e.shortTitle || v.title)}</h1>
              <span class="cl-art-date">（${esc(v.date || '')}）</span>
              ${v.current ? '<em class="cl-now">当前</em>' : ''}
            </div>
          </div>
          <p class="cl-art-sub">${esc(v.summary || v.title || '')}${v.range ? ` · 涵盖 ${esc(v.range)}` : ''}</p>
          <div class="cl-art-bar">
            <span class="cl-cat cl-cat-lg" data-cat="${esc(e.category)}">${esc(CAT_LABEL[e.category] || e.category)}</span>
            <div class="cl-art-toc-wrap">
              <button type="button" class="cl-toc-btn" id="clTocBtn" aria-expanded="false">本篇目录 ${ico('chevron-down', 13)}</button>
              <div class="cl-toc-pop" id="clTocPop" hidden></div>
            </div>
          </div>
        </header>
        ${heroMediaHtml ? `<div class="cl-hero-media">${heroMediaHtml}</div>` : ''}
        <div class="cl-art-body">${bodyHtml}</div>`
    };
  }

  function close() {
    if (!view) return;
    view.cleanup();
    view = null;
    document.querySelector('#homeUpdatesBtn')?.focus?.({ preventScroll: true });
  }

  async function open(startKey) {
    if (view) { if (startKey) view.select(startKey); return; }
    let data;
    try { data = await loadData(); }
    catch (err) { MW.toast?.('更新记录加载失败：' + (err.message || err), 'err'); return; }
    if (document.querySelector('#guideView:not([hidden])')) MW.Guide?.close?.();

    const box = document.createElement('div');
    box.id = 'changelogView';
    box.className = 'cl-view';
    box.setAttribute('role', 'dialog');
    box.setAttribute('aria-modal', 'true');
    box.setAttribute('aria-label', '更新公告');
    box.innerHTML = `<section class="cl-app">
      <header class="cl-top">
        <div class="cl-top-left">
          <button type="button" class="cl-back" id="clCloseBtn">${ico('back', 14)}<span>返回首页</span></button>
          <span class="cl-sep"></span>
          <span class="cl-brand">${ico('doc', 16)}<b>更新公告</b></span>
          <span class="cl-ver-chip">${esc(data.versions?.[0]?.version || 'v0.2.0')}</span>
        </div>
        <div class="cl-searchbox">${ico('search', 14)}<input id="clSearch" type="search" placeholder="搜索本篇公告…" aria-label="搜索本篇公告"></div>
      </header>
      <div class="cl-shell">
        <aside class="cl-side" aria-label="版本列表">
          <div class="cl-side-head"><b>更新公告</b><small id="clCount"></small></div>
          <div class="cl-cats" role="tablist" aria-label="分类筛选">
            ${CATS.map(c => `<button type="button" class="cl-cat-tab${c.id === 'all' ? ' active' : ''}" data-cl-cat="${esc(c.id)}" role="tab" aria-selected="${c.id === 'all'}">${esc(c.label)}</button>`).join('')}
          </div>
          <nav class="cl-list" id="clList"></nav>
          <footer class="cl-pager" id="clPager"></footer>
        </aside>
        <main class="cl-main" id="clMain" tabindex="-1">
          <article class="cl-article" id="clArticle"></article>
          <div class="cl-nav-foot" id="clNavFoot"></div>
        </main>
      </div>
      <div class="cl-lightbox" id="clLb" hidden>
        <div class="cl-lb-bar">
          <span id="clLbCap"></span>
          <span class="cl-anim-badge" id="clLbBadge" hidden>${ico('anim', 12)}<span id="clLbFmt"></span></span>
          <button type="button" class="cl-lb-close" id="clLbClose" aria-label="关闭预览">${ico('close', 16)}</button>
        </div>
        <div class="cl-lb-stage" id="clLbStage"><img id="clLbImg" alt=""></div>
      </div>
    </section>`;
    document.body.append(box);
    document.body.dataset.changelog = '1';

    const ac = new AbortController(), opts = { signal: ac.signal };
    const listEl = box.querySelector('#clList');
    const pagerEl = box.querySelector('#clPager');
    const countEl = box.querySelector('#clCount');
    const artEl = box.querySelector('#clArticle');
    const navFootEl = box.querySelector('#clNavFoot');
    const mainEl = box.querySelector('#clMain');
    const searchEl = box.querySelector('#clSearch');
    const lb = box.querySelector('#clLb'), lbImg = box.querySelector('#clLbImg'), lbCap = box.querySelector('#clLbCap'), lbBadge = box.querySelector('#clLbBadge'), lbFmt = box.querySelector('#clLbFmt');

    let curCat = 'all';
    let curPage = 1;
    let curKey = startKey || ((data.versions?.[0]?.version || '') + ':0');
    let curQuery = '';

    function closeLb() { lb.hidden = true; lbImg.removeAttribute('src'); }
    function openLb(btn) {
      lbImg.src = btn.dataset.clZoom || '';
      lbCap.textContent = btn.dataset.clZoomCap || '';
      const fmt = btn.dataset.clZoomFmt || '';
      lbBadge.hidden = !fmt;
      lbFmt.textContent = fmt ? '动图 ' + fmt : '';
      lb.hidden = false;
    }

    function ensureKeyVisible() {
      const flat = flatEntries(data, curCat);
      if (!flat.length) { curKey = ''; return; }
      if (!flat.some(x => x.key === curKey)) curKey = flat[0].key;
      const groups = versionsForCat(data, curCat);
      const gi = groups.findIndex(g => g.entries.some(x => x.key === curKey));
      if (gi >= 0) curPage = Math.floor(gi / PER_PAGE) + 1;
    }

    function renderList() {
      const flat = flatEntries(data, curCat);
      const groups = versionsForCat(data, curCat);
      const totalPages = Math.max(1, Math.ceil(groups.length / PER_PAGE));
      curPage = Math.max(1, Math.min(totalPages, curPage));
      countEl.textContent = `${flat.length} 篇`;
      const slice = groups.slice((curPage - 1) * PER_PAGE, curPage * PER_PAGE);
      listEl.innerHTML = slice.length
        ? slice.map(({ version: v, entries }) => `<div class="cl-group">
            <div class="cl-group-head"><b>${esc(v.version)}</b>${v.current ? '<em class="cl-now">当前</em>' : ''}<span>${esc(v.date || '')}</span></div>
            ${entries.map(({ e, key }) => `<button type="button" class="cl-row${key === curKey ? ' active' : ''}" data-cl-key="${esc(key)}"><span class="cl-cat" data-cat="${esc(e.category)}">${esc(CAT_LABEL[e.category] || e.category)}</span><span class="cl-row-t">${esc(e.shortTitle || v.title)}</span></button>`).join('')}
          </div>`).join('')
        : '<div class="cl-empty">该分类下暂无更新记录</div>';

      const pages = [];
      for (let i = 1; i <= totalPages; i++) pages.push(`<button type="button" class="cl-pg${i === curPage ? ' active' : ''}" data-cl-page="${i}">${i}</button>`);
      pagerEl.innerHTML = `<button type="button" class="cl-pg" data-cl-page="1" ${curPage <= 1 ? 'disabled' : ''} title="首页">«</button>
        <button type="button" class="cl-pg" data-cl-page="${curPage - 1}" ${curPage <= 1 ? 'disabled' : ''} title="上一页">‹</button>
        ${pages.join('')}
        <button type="button" class="cl-pg" data-cl-page="${curPage + 1}" ${curPage >= totalPages ? 'disabled' : ''} title="下一页">›</button>
        <button type="button" class="cl-pg" data-cl-page="${totalPages}" ${curPage >= totalPages ? 'disabled' : ''} title="末页">»</button>
        <span class="cl-pg-jump">到 <input type="number" min="1" max="${totalPages}" value="${curPage}" aria-label="跳转页码"> 页</span>`;
    }

    function renderCurrent() {
      const flat = flatEntries(data, curCat);
      const idx = flat.findIndex(x => x.key === curKey);
      if (idx < 0) { artEl.innerHTML = '<div class="cl-empty">暂无可显示的公告</div>'; navFootEl.innerHTML = ''; return; }
      const item = flat[idx];
      const rendered = renderArticle(item, curQuery);
      artEl.innerHTML = rendered.html;
      const tocBtn = artEl.querySelector('#clTocBtn');
      const tocPop = artEl.querySelector('#clTocPop');
      if (tocBtn && tocPop) {
        tocPop.innerHTML = rendered.toc.length
          ? rendered.toc.map(t => `<button type="button" data-cl-anchor="${esc(t.id)}">${esc(t.text)}</button>`).join('')
          : '<span>暂无目录</span>';
        tocBtn.onclick = (ev) => {
          ev.stopPropagation();
          const openNow = tocPop.hidden;
          tocPop.hidden = !openNow;
          tocBtn.setAttribute('aria-expanded', String(openNow));
        };
        tocPop.onclick = (ev) => {
          const b = ev.target.closest('[data-cl-anchor]'); if (!b) return;
          tocPop.hidden = true; tocBtn.setAttribute('aria-expanded', 'false');
          const el = artEl.querySelector('#' + CSS.escape(b.dataset.clAnchor));
          if (el) el.scrollIntoView({ block: 'start', behavior: 'smooth' });
        };
      }
      const prev = flat[idx - 1], next = flat[idx + 1];
      navFootEl.innerHTML = `${prev ? `<button type="button" class="cl-nav-card" data-cl-key="${esc(prev.key)}"><small>← 较新一条</small><b>${esc(prev.version.version)} · ${esc(prev.entry.shortTitle)}</b></button>` : '<span></span>'}
        ${next ? `<button type="button" class="cl-nav-card next" data-cl-key="${esc(next.key)}"><small>较早一条 →</small><b>${esc(next.version.version)} · ${esc(next.entry.shortTitle)}</b></button>` : '<span></span>'}`;
      mainEl.scrollTop = 0;
    }

    function select(key) {
      curKey = key;
      curQuery = '';
      if (searchEl) searchEl.value = '';
      ensureKeyVisible();
      renderList();
      renderCurrent();
    }

    box.addEventListener('click', (e) => {
      const tp = artEl.querySelector('#clTocPop');
      if (tp && !tp.hidden && !e.target.closest('.cl-art-toc-wrap')) { tp.hidden = true; artEl.querySelector('#clTocBtn')?.setAttribute('aria-expanded', 'false'); }
      if (e.target.closest('#clCloseBtn')) { close(); return; }
      const zoomBtn = e.target.closest('[data-cl-zoom]'); if (zoomBtn) { openLb(zoomBtn); return; }
      if (e.target.closest('#clLbClose') || e.target === box.querySelector('#clLbStage')) { closeLb(); return; }
      const catBtn = e.target.closest('[data-cl-cat]');
      if (catBtn) {
        curCat = catBtn.dataset.clCat || 'all';
        box.querySelectorAll('[data-cl-cat]').forEach(b => { const on = b === catBtn; b.classList.toggle('active', on); b.setAttribute('aria-selected', String(on)); });
        curPage = 1;
        ensureKeyVisible();
        renderList();
        renderCurrent();
        return;
      }
      const keyBtn = e.target.closest('[data-cl-key]');
      if (keyBtn) { select(keyBtn.dataset.clKey); return; }
      const pgBtn = e.target.closest('[data-cl-page]');
      if (pgBtn && !pgBtn.disabled) {
        curPage = Number(pgBtn.dataset.clPage) || 1;
        renderList();
      }
    }, opts);

    pagerEl.addEventListener('change', (e) => {
      const inp = e.target.closest('input[type=number]');
      if (!inp) return;
      curPage = Number(inp.value) || 1;
      renderList();
    }, opts);

    searchEl.addEventListener('input', () => {
      curQuery = searchEl.value;
      renderCurrent();
    }, opts);

    document.addEventListener('keydown', (e) => {
      if (e.isComposing || e.keyCode === 229) return;
      if (e.key === 'Escape') {
        if (!lb.hidden) { e.preventDefault(); e.stopPropagation(); closeLb(); return; }
        const tp = artEl.querySelector('#clTocPop');
        if (tp && !tp.hidden) { e.preventDefault(); e.stopPropagation(); tp.hidden = true; return; }
        e.preventDefault(); e.stopPropagation(); close();
      }
    }, { signal: ac.signal, capture: true });

    ensureKeyVisible();
    renderList();
    renderCurrent();

    view = {
      select,
      cleanup() { ac.abort(); closeLb(); box.remove(); delete document.body.dataset.changelog; }
    };
  }

  MW.Features = MW.Features || {};
  MW.Features.Changelog = {
    refreshHome,
    open,
    close,
    get isOpen() { return !!view; }
  };
})(window.MW);
