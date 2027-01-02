/* Layer: feature (file-explorer)
 * Responsibility: 内置素材资源管理器（快速访问/路径栏/类型过滤/搜索/多选/预览/键盘操作），
 *                 零延迟替代每次冷启动 PowerShell 的系统文件选择框。
 * Depends: window.MW (core, Dialogs, api.fsList/fsPreview, native.pickFiles)。
 * Exposes: MW.FileExplorer.pickFiles(opts) -> Promise<string[]>。
 */
(function () {
  'use strict';
  const MW = window.MW;
  if (!MW) return;
  const { esc, icon, cleanPath } = MW;

  const KIND_EXTS = {
    image: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp'],
    audio: ['mp3', 'wav', 'flac', 'ogg', 'm4a', 'm4b', 'aac', 'opus', 'wma', 'aiff', 'aif'],
    font: ['ttf', 'otf', 'ttc'],
  };
  const IMAGE_EXTS = new Set(KIND_EXTS.image);
  const AUDIO_EXTS = new Set(KIND_EXTS.audio);
  const FONT_EXTS = new Set(KIND_EXTS.font);
  const VIDEO_EXTS = new Set(['mp4', 'm4v', 'webm', 'mov', 'mkv']);
  const MAX_GRID_THUMB_BYTES = 16 * 1024 * 1024;
  const MAX_THUMB_CACHE = 200;
  const LIST_VIEW_SVG = '<svg viewBox="0 0 24 24" aria-hidden="true"><g stroke="currentColor" stroke-width="1.85" stroke-linecap="round" fill="none"><line x1="4" y1="6.5" x2="20" y2="6.5"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="17.5" x2="20" y2="17.5"/></g></svg>';
  const SORT_LABELS = { name: '名称', mtime: '修改时间', size: '大小' };

  function loadPref(key, allowed, fallback) {
    try {
      const v = localStorage.getItem(key);
      return allowed.includes(v) ? v : fallback;
    } catch (e) { return fallback; }
  }
  function savePref(key, val) {
    try { localStorage.setItem(key, val); } catch (e) { /* 忽略本地存储失败 */ }
  }

  function parseFilter(filter) {
    if (!filter) return { exts: null, hasAll: false, label: '' };
    const parts = String(filter).split('|');
    const groups = [];
    let hasAll = false;
    for (let i = 0; i + 1 < parts.length; i += 2) {
      const label = parts[i].trim();
      const pats = parts[i + 1].split(';').map((s) => s.trim()).filter(Boolean);
      const exts = [];
      for (const p of pats) {
        if (p === '*.*' || p === '*') { hasAll = true; continue; }
        const m = p.match(/^\*\.([A-Za-z0-9_]+)$/);
        if (m) exts.push(m[1].toLowerCase());
      }
      if (exts.length) groups.push({ label, exts });
    }
    const first = groups[0];
    return { exts: first ? first.exts.slice() : null, hasAll, label: first ? first.label : '' };
  }

  function filterFor(kind, filter) {
    const parsed = parseFilter(filter);
    if (parsed.exts && parsed.exts.length) {
      return { exts: parsed.exts, hasAll: parsed.hasAll, label: parsed.label };
    }
    if (KIND_EXTS[kind]) return { exts: KIND_EXTS[kind].slice(), hasAll: true, label: '' };
    return { exts: null, hasAll: true, label: parsed.label || '' };
  }

  function getRecent() {
    const a = MW.Shared.readJSON('mw.explorer.recent', []);
    return Array.isArray(a) ? a.filter((x) => typeof x === 'string' && x) : [];
  }
  function pushRecent(dir) {
    if (!dir) return;
    try {
      const key = dir.toLowerCase();
      const next = [dir, ...getRecent().filter((x) => x.toLowerCase() !== key)].slice(0, 8);
      localStorage.setItem('mw.explorer.recent', JSON.stringify(next));
    } catch (e) { /* 忽略本地存储失败 */ }
  }
  function lastDir(kind) {
    try { return localStorage.getItem('mw.explorer.dir.' + kind) || localStorage.getItem('mw.explorer.dir') || ''; } catch (e) { return ''; }
  }
  function rememberDir(kind, dir) {
    if (!dir) return;
    try {
      localStorage.setItem('mw.explorer.dir.' + kind, dir);
      localStorage.setItem('mw.explorer.dir', dir);
    } catch (e) { /* 忽略 */ }
  }

  function isAbsPath(p) {
    return /^(?:[A-Za-z]:[\\/]|\\\\|\/)/.test(String(p || '').trim());
  }
  function baseName(p) {
    const s = String(p || '').replace(/[\\/]+$/, '');
    const parts = s.split(/[\\/]/);
    return parts[parts.length - 1] || s || p;
  }
  function fmtSize(n) {
    if (n == null || n === 0) return '';
    if (n < 1024) return n + ' B';
    const units = ['KB', 'MB', 'GB', 'TB'];
    let v = n, i = -1;
    do { v /= 1024; i++; } while (v >= 1024 && i < units.length - 1);
    return (v >= 10 ? v.toFixed(0) : v.toFixed(1)) + ' ' + units[i];
  }
  function fmtMtime(ms) {
    if (!ms) return '';
    const d = new Date(ms);
    if (isNaN(d.getTime())) return '';
    const p = (x) => String(x).padStart(2, '0');
    return d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate()) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes());
  }
  function fmtMtimeShort(ms) {
    if (!ms) return '';
    const d = new Date(ms);
    if (isNaN(d.getTime())) return '';
    const p = (x) => String(x).padStart(2, '0');
    const nowY = new Date().getFullYear();
    if (d.getFullYear() === nowY) return p(d.getMonth() + 1) + '-' + p(d.getDate()) + ' ' + p(d.getHours()) + ':' + p(d.getMinutes());
    return d.getFullYear() + '-' + p(d.getMonth() + 1) + '-' + p(d.getDate());
  }
  function fileCat(e) {
    if (e.dir) return 'dir';
    const ext = String(e.ext || '').toLowerCase();
    if (IMAGE_EXTS.has(ext)) return 'image';
    if (AUDIO_EXTS.has(ext)) return 'audio';
    if (FONT_EXTS.has(ext)) return 'font';
    if (VIDEO_EXTS.has(ext)) return 'video';
    return 'file';
  }
  function fileIconName(e) {
    return ({ dir: 'folder', image: 'image', audio: 'music', font: 'text', video: 'film', file: 'note' })[fileCat(e)] || 'note';
  }
  function typeLabel(e) {
    if (e.dir) return '文件夹';
    const ext = String(e.ext || '').toUpperCase();
    const cat = fileCat(e);
    const zh = ({ image: '图片', audio: '音频', font: '字体', video: '视频', file: '文件' })[cat] || '文件';
    return ext ? zh + ' · ' + ext : zh;
  }
  function joinDir(dir, name) {
    const sep = String(dir || '').includes('\\') ? '\\' : '/';
    return String(dir || '').replace(/[\\/]+$/, '') + sep + name;
  }

  let activeOverlay = null;
  function ensureOverlayHost() {
    let host = document.getElementById('fxModalRoot');
    if (!host) {
      host = document.createElement('div');
      host.id = 'fxModalRoot';
      host.className = 'modal-root fx-modal-root';
      host.setAttribute('aria-hidden', 'true');
      host.setAttribute('role', 'dialog');
      host.setAttribute('aria-modal', 'true');
      document.body.appendChild(host);
    }
    return host;
  }

  function openPicker(opts, resolve) {
    const kind = ['image', 'audio', 'font'].includes(opts.kind) ? opts.kind : 'any';
    const dirOnly = !!opts.dirOnly;
    const multiple = dirOnly ? false : !!opts.multiple;
    const title = opts.title || (dirOnly ? '选择文件夹' : kind === 'image' ? '选择图片' : kind === 'audio' ? '选择音频' : kind === 'font' ? '选择字体' : '选择文件');
    const filterInfo = dirOnly ? { exts: null, hasAll: true, label: '' } : filterFor(kind, opts.filter);
    const st = {
      dir: '', parent: null, entries: [], roots: [], drives: [],
      filterInfo, dirPick: '',
      loading: true, error: '', selected: new Set(), active: '', visible: [],
      search: '', showAll: dirOnly ? true : !filterInfo.exts, truncated: false,
      history: [], histIndex: -1, preview: null, previewToken: 0,
      lastClicked: '', busy: false, recent: getRecent(),
      sortBy: loadPref('mw.explorer.sortBy', ['name', 'mtime', 'size'], 'name'),
      sortDir: loadPref('mw.explorer.sortDir', ['asc', 'desc'], 'asc'),
      view: loadPref('mw.explorer.view', ['list', 'grid'], 'list'),
    };
    const thumbCache = new Map();
    const thumbQueue = [];
    const thumbPending = new Set();
    let thumbInflight = 0;
    let thumbEpoch = 0;
    let thumbObserver = null;
    let reqSeq = 0;
    let finished = false;
    let result = null;
    let el = {};
    let searchTimer = null;

    function thumbKeyOf(entry) { return entry.path + '@' + (entry.mtime || 0); }
    function cacheThumb(key, val) {
      if (thumbCache.has(key)) thumbCache.delete(key);
      thumbCache.set(key, val);
      while (thumbCache.size > MAX_THUMB_CACHE) {
        const oldest = thumbCache.keys().next().value;
        thumbCache.delete(oldest);
      }
    }
    function disconnectThumbObserver() {
      if (thumbObserver) { thumbObserver.disconnect(); thumbObserver = null; }
      thumbQueue.length = 0;
      thumbPending.clear();
    }
    function applyThumbToTile(tile, dataUrl, alt) {
      const box = tile.querySelector('.fx-thumb');
      if (!box) return;
      box.classList.add('has-img');
      box.classList.remove('is-loading-thumb');
      box.innerHTML = `<img src="${dataUrl}" alt="${esc(alt)}" decoding="async">`;
    }
    function drainThumbQueue() {
      if (finished || st.view !== 'grid') return;
      const myEpoch = thumbEpoch;
      while (thumbInflight < 3 && thumbQueue.length) {
        const job = thumbQueue.shift();
        if (!job || job.epoch !== myEpoch) continue;
        if (thumbCache.has(job.key)) {
          const hit = thumbCache.get(job.key);
          if (hit.dataUrl && job.tile.isConnected) applyThumbToTile(job.tile, hit.dataUrl, job.name);
          continue;
        }
        if (typeof MW.api?.fsPreview !== 'function') break;
        thumbInflight++;
        MW.api.fsPreview(job.path).then((d) => {
          if (d && d.kind === 'image' && d.dataUrl) {
            cacheThumb(job.key, { dataUrl: d.dataUrl });
            if (!finished && myEpoch === thumbEpoch && job.tile.isConnected) {
              applyThumbToTile(job.tile, d.dataUrl, job.name);
            }
          } else {
            cacheThumb(job.key, { error: true });
            if (job.tile.isConnected) job.tile.querySelector('.fx-thumb')?.classList.remove('is-loading-thumb');
          }
        }).catch(() => {
          cacheThumb(job.key, { error: true });
          if (job.tile.isConnected) job.tile.querySelector('.fx-thumb')?.classList.remove('is-loading-thumb');
        }).finally(() => {
          thumbInflight--;
          thumbPending.delete(job.key);
          drainThumbQueue();
        });
      }
    }
    function observeGridThumbs() {
      disconnectThumbObserver();
      if (st.view !== 'grid' || !el.list) return;
      const tiles = el.list.querySelectorAll('.fx-row[data-fx-thumb-key]');
      if (!tiles.length) return;
      const enqueue = (tile) => {
        const key = tile.dataset.fxThumbKey;
        const entry = st.visible[Number(tile.dataset.fxRow)];
        if (!key || !entry) return;
        const cached = thumbCache.get(key);
        if (cached) {
          if (cached.dataUrl) applyThumbToTile(tile, cached.dataUrl, entry.name);
          return;
        }
        if (thumbPending.has(key)) return;
        thumbPending.add(key);
        tile.querySelector('.fx-thumb')?.classList.add('is-loading-thumb');
        thumbQueue.push({ key, path: entry.path, name: entry.name, tile, epoch: thumbEpoch });
        drainThumbQueue();
      };
      if (typeof IntersectionObserver !== 'function') {
        tiles.forEach(enqueue);
        return;
      }
      thumbObserver = new IntersectionObserver((items) => {
        for (const it of items) {
          if (!it.isIntersecting) continue;
          const tile = it.target;
          thumbObserver?.unobserve(tile);
          enqueue(tile);
        }
      }, { root: el.list, rootMargin: '120px 0px' });
      tiles.forEach((t) => thumbObserver.observe(t));
    }

    if (activeOverlay && typeof activeOverlay.close === 'function') {
      try { activeOverlay.close(); } catch (e) { /* 忽略 */ }
    }
    const host = ensureOverlayHost();
    const prevFocus = document.activeElement;
    let overlayBox = null;
    function focusablesInOverlay() {
      if (!overlayBox) return [];
      return Array.from(overlayBox.querySelectorAll('a[href], button, input, select, textarea, [tabindex]:not([tabindex="-1"])'))
        .filter((x) => !x.disabled && !x.closest('[hidden]') && x.getClientRects().length);
    }
    function closeOverlay() {
      if (finished) return;
      finished = true;
      disconnectThumbObserver();
      document.removeEventListener('keydown', onOverlayKey, true);
      host.classList.remove('open');
      host.setAttribute('aria-hidden', 'true');
      host.innerHTML = '';
      if (activeOverlay && activeOverlay.host === host && activeOverlay.close === closeOverlay) activeOverlay = null;
      if (prevFocus && prevFocus !== document.body && document.contains(prevFocus) && prevFocus.getClientRects().length) {
        try { prevFocus.focus({ preventScroll: true }); } catch (e) { /* 忽略 */ }
      }
      resolve(result || []);
    }
    function onOverlayKey(e) {
      if (!host.classList.contains('open')) return;
      if (e.key === 'Escape') {
        const tag = (e.target && e.target.tagName || '').toLowerCase();
        if (e.target === el.path) { e.preventDefault(); e.stopImmediatePropagation(); el.path.value = st.dir || ''; el.path.blur(); return; }
        if (tag === 'input' && e.target === el.search && el.search.value) {
          e.preventDefault(); e.stopImmediatePropagation();
          el.search.value = ''; st.search = ''; st.active = ''; renderList(); renderPreview();
          return;
        }
        e.preventDefault();
        e.stopImmediatePropagation();
        closeOverlay();
        return;
      }
      if (e.key === 'Tab') {
        const list = focusablesInOverlay();
        if (!list.length) { e.preventDefault(); e.stopImmediatePropagation(); return; }
        const i = list.indexOf(document.activeElement);
        if (i === -1) { e.preventDefault(); e.stopImmediatePropagation(); (e.shiftKey ? list[list.length - 1] : list[0]).focus(); }
        else if (e.shiftKey && i === 0) { e.preventDefault(); e.stopImmediatePropagation(); list[list.length - 1].focus(); }
        else if (!e.shiftKey && i === list.length - 1) { e.preventDefault(); e.stopImmediatePropagation(); list[0].focus(); }
        else { e.stopImmediatePropagation(); }
      }
    }
    host.innerHTML = `
      <div class="modal-scrim" data-fx-close="1"></div>
      <div class="modal xwide" role="document">
        <div class="modal-head">
          <div class="mh-body">
            <div class="modal-title" id="fxModalTitle">${esc(title)}</div>
          </div>
          <button type="button" class="modal-close" data-fx-close="1" aria-label="关闭"><svg><use href="#i-close"/></svg></button>
        </div>
        <div class="modal-body no-pad"><div class="fx-explorer" data-fx-root>
        <aside class="fx-side">
          <div class="fx-side-title">快速访问</div>
          <div class="fx-places" data-fx-places></div>
          <div class="fx-side-title" data-fx-recent-title hidden>最近使用</div>
          <div class="fx-places" data-fx-recent></div>
          <div class="fx-side-title" data-fx-drives-title hidden>磁盘</div>
          <div class="fx-places" data-fx-drives></div>
        </aside>
        <section class="fx-main">
          <div class="fx-toolbar">
            <button type="button" class="fx-ico" data-fx-back title="后退" aria-label="后退">${icon('chevron-left')}</button>
            <button type="button" class="fx-ico" data-fx-forward title="前进" aria-label="前进">${icon('chevron-right')}</button>
            <button type="button" class="fx-ico" data-fx-up title="上一级（Backspace）" aria-label="上一级">${icon('arrow-up')}</button>
            <button type="button" class="fx-ico" data-fx-refresh title="刷新当前文件夹" aria-label="刷新">${icon('refresh')}</button>
            <input class="input fx-path" data-fx-path aria-label="当前文件夹路径" spellcheck="false" autocomplete="off" placeholder="输入或粘贴文件夹路径后回车">
            <button type="button" class="btn small" data-fx-go>前往</button>
            <label class="fx-search"><span>${icon('search')}</span><input class="input" data-fx-search aria-label="在当前文件夹筛选" placeholder="在当前文件夹筛选" autocomplete="off"></label>
            <button type="button" class="btn small ghost" data-fx-system title="打开系统文件选择框（桌面版为进程内原生对话框）">系统选择框</button>
          </div>
          <div class="fx-subbar">
            <div class="fx-crumbs" data-fx-crumbs aria-label="路径面包屑"></div>
            <div class="fx-viewtools" aria-label="排序与视图">
              <label class="fx-sortwrap" title="排序方式">
                <select class="fx-sort-select" data-fx-sort-select aria-label="排序字段">
                  <option value="name">名称</option>
                  <option value="mtime">修改时间</option>
                  <option value="size">大小</option>
                </select>
              </label>
              <button type="button" class="fx-ico fx-sortdir" data-fx-sort-dir title="切换升序/降序" aria-label="切换排序方向">${icon('arrow-up')}</button>
              <div class="fx-viewseg" role="group" aria-label="显示模式">
                <button type="button" class="fx-viewbtn" data-fx-view="list" title="列表视图" aria-label="列表视图" aria-pressed="${st.view === 'list'}">${LIST_VIEW_SVG}</button>
                <button type="button" class="fx-viewbtn" data-fx-view="grid" title="预览网格视图" aria-label="预览网格视图" aria-pressed="${st.view === 'grid'}">${icon('grid')}</button>
              </div>
            </div>
          </div>
          <div class="fx-body">
            <div class="fx-listwrap">
              <div class="fx-listhead" data-fx-listhead ${st.view === 'grid' ? 'hidden' : ''}>
                <span class="fx-checkcol">${multiple ? `<input type="checkbox" data-fx-all aria-label="全选当前可见文件">` : ''}</span>
                <button type="button" class="fx-namecol fx-sortbtn" data-fx-sort="name" aria-sort="none"><span>名称</span><i class="fx-sort-ind" aria-hidden="true"></i></button>
                <button type="button" class="fx-sizecol fx-sortbtn" data-fx-sort="size" aria-sort="none"><span>大小</span><i class="fx-sort-ind" aria-hidden="true"></i></button>
                <button type="button" class="fx-timecol fx-sortbtn" data-fx-sort="mtime" aria-sort="none"><span>修改时间</span><i class="fx-sort-ind" aria-hidden="true"></i></button>
              </div>
              <div class="fx-list${st.view === 'grid' ? ' is-grid' : ''}" data-fx-list role="listbox" aria-multiselectable="${multiple ? 'true' : 'false'}"></div>
              <div class="fx-status" data-fx-status role="status"></div>
            </div>
            <aside class="fx-preview" data-fx-preview aria-label="文件预览"></aside>
          </div>
        </section>
      </div></div>
        <div class="modal-foot"><div class="fx-foot">
          <label class="fx-showall" data-fx-showall-wrap ${filterInfo.exts ? '' : 'hidden'}><input type="checkbox" data-fx-showall ${st.showAll ? 'checked' : ''}> 显示其他文件</label>
          <span class="fx-count" data-fx-count>正在准备…</span>
          <span class="fx-sp"></span>
          <button type="button" class="btn ghost" data-fx-close="1">取消</button>
          <button type="button" class="btn primary" data-fx-ok disabled>选择</button>
        </div></div>
      </div>`;
    host.setAttribute('aria-labelledby', 'fxModalTitle');
    host.classList.add('open');
    host.setAttribute('aria-hidden', 'false');
    overlayBox = host.querySelector('.modal');
    activeOverlay = { host, close: closeOverlay };
    host.onclick = (e) => {
      if (e.target.closest('[data-fx-close]')) closeOverlay();
    };
    document.addEventListener('keydown', onOverlayKey, true);
    const box = overlayBox;
    el = {
      box,
      root: box.querySelector('[data-fx-root]'),
      path: box.querySelector('[data-fx-path]'),
      search: box.querySelector('[data-fx-search]'),
      go: box.querySelector('[data-fx-go]'),
      back: box.querySelector('[data-fx-back]'),
      forward: box.querySelector('[data-fx-forward]'),
      up: box.querySelector('[data-fx-up]'),
      refresh: box.querySelector('[data-fx-refresh]'),
      system: box.querySelector('[data-fx-system]'),
      crumbs: box.querySelector('[data-fx-crumbs]'),
      listhead: box.querySelector('[data-fx-listhead]'),
      sortSelect: box.querySelector('[data-fx-sort-select]'),
      sortDirBtn: box.querySelector('[data-fx-sort-dir]'),
      viewBtns: [...box.querySelectorAll('[data-fx-view]')],
      sortBtns: [...box.querySelectorAll('[data-fx-sort]')],
      list: box.querySelector('[data-fx-list]'),
      status: box.querySelector('[data-fx-status]'),
      preview: box.querySelector('[data-fx-preview]'),
      places: box.querySelector('[data-fx-places]'),
      recent: box.querySelector('[data-fx-recent]'),
      recentTitle: box.querySelector('[data-fx-recent-title]'),
      drives: box.querySelector('[data-fx-drives]'),
      drivesTitle: box.querySelector('[data-fx-drives-title]'),
      all: box.querySelector('[data-fx-all]'),
      showAllWrap: box.querySelector('[data-fx-showall-wrap]'),
      showAll: box.querySelector('[data-fx-showall]'),
      count: box.querySelector('[data-fx-count]'),
      ok: box.querySelector('[data-fx-ok]'),
    };
    bind();
    el.root.tabIndex = -1;
    el.root.focus({ preventScroll: true });
    const preferred = (isAbsPath(opts.initialDir) ? cleanPath(opts.initialDir) : '') || lastDir(kind);
    loadDir(preferred, { push: true, fallback: true }).then(() => {
      if (!finished && !el.root.contains(document.activeElement)) el.root.focus({ preventScroll: true });
    });
    const modal = overlayBox;

    const feState = {
      get el() { return el; }, set el(v) { el = v; },
      get i() { return i; }, set i(v) { i = v; },
      get reqSeq() { return reqSeq; }, set reqSeq(v) { reqSeq = v; },
      get result() { return result; }, set result(v) { result = v; },
      get thumbEpoch() { return thumbEpoch; }, set thumbEpoch(v) { thumbEpoch = v; },
    };
    const { sortEntries, visibleEntries, setSort, setView, selectedEntries, setError, fetchList, loadDir, goTo, goBack, goForward, goUp, renderAll, renderPlaces, renderCrumbs, updateChrome, renderChrome, updateStatus } = MW.Features.Library.createExplorerNav({
      MW,
    st: feState,
    a,
    dirOnly,
    kind,
    multiple,
    p,
    parts,
    sep,
    st,
    disconnectThumbObserver: (...a) => disconnectThumbObserver(...a),
    renderList: (...a) => renderList(...a),
    renderPreview: (...a) => renderPreview(...a),
      SORT_LABELS,
      esc,
      icon,
      baseName: (...a) => baseName(...a),
      cleanPath: (...a) => cleanPath(...a),
      getRecent: (...a) => getRecent(...a),
      pushRecent: (...a) => pushRecent(...a),
      rememberDir: (...a) => rememberDir(...a),
      savePref: (...a) => savePref(...a),
    });
    const { renderList, updateRows, renderPreview, toggleFile, confirmSelection, openSystemPicker, gridColumns, moveActive, onEnterActive } = MW.Features.Library.createExplorerList({
      MW,
    st: feState,
    cat,
    d,
    dirOnly,
    kind,
    multiple,
    st,
    thumbCache,
    title,
    closeOverlay: (...a) => closeOverlay(...a),
    disconnectThumbObserver: (...a) => disconnectThumbObserver(...a),
    goTo: (...a) => goTo(...a),
    loadDir: (...a) => loadDir(...a),
    observeGridThumbs: (...a) => observeGridThumbs(...a),
    renderChrome: (...a) => renderChrome(...a),
    selectedEntries: (...a) => selectedEntries(...a),
    setError: (...a) => setError(...a),
    thumbKeyOf: (...a) => thumbKeyOf(...a),
    updateChrome: (...a) => updateChrome(...a),
    updateStatus: (...a) => updateStatus(...a),
    visibleEntries: (...a) => visibleEntries(...a),
      MAX_GRID_THUMB_BYTES,
      esc,
      icon,
      fileCat: (...a) => fileCat(...a),
      fileIconName: (...a) => fileIconName(...a),
      fmtMtime: (...a) => fmtMtime(...a),
      fmtMtimeShort: (...a) => fmtMtimeShort(...a),
      fmtSize: (...a) => fmtSize(...a),
      lastDir: (...a) => lastDir(...a),
      typeLabel: (...a) => typeLabel(...a),
    });
    function bind() {
      el.path.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') { e.preventDefault(); goTo(el.path.value); }
        else if (e.key === 'Escape') { e.preventDefault(); el.path.value = st.dir || ''; el.path.blur(); }
      });
      el.go.onclick = () => goTo(el.path.value);
      el.back.onclick = goBack;
      el.forward.onclick = goForward;
      el.up.onclick = goUp;
      el.refresh.onclick = () => { if (st.dir) loadDir(st.dir, { push: false, fallback: false }); };
      el.system.onclick = openSystemPicker;
      if (el.sortSelect) el.sortSelect.addEventListener('change', () => setSort(el.sortSelect.value));
      if (el.sortDirBtn) el.sortDirBtn.onclick = () => setSort(st.sortBy, st.sortDir === 'asc' ? 'desc' : 'asc');
      for (const b of el.sortBtns || []) b.onclick = () => setSort(b.dataset.fxSort);
      for (const b of el.viewBtns || []) b.onclick = () => setView(b.dataset.fxView);
      el.search.addEventListener('input', () => {
        clearTimeout(searchTimer);
        searchTimer = setTimeout(() => {
          st.search = String(el.search.value || '').trim().toLowerCase();
          st.active = '';
          renderList();
          renderPreview();
        }, 70);
      });
      el.showAll.addEventListener('change', () => {
        st.showAll = !!el.showAll.checked;
        renderList();
        updateStatus();
      });
      if (el.all) {
        el.all.addEventListener('change', () => {
          const files = st.visible.filter((e) => !e.dir);
          if (el.all.checked) files.forEach((e) => st.selected.add(e.path));
          else files.forEach((e) => st.selected.delete(e.path));
          updateRows();
          renderPreview();
          updateStatus();
        });
      }
      el.ok.onclick = confirmSelection;
      el.list.addEventListener('click', (e) => {
        if (e.target.closest('[data-fx-retry]') || e.target.closest('[data-fx-empty-system]')) return;
        const row = e.target.closest('[data-fx-row]');
        if (!row) return;
        const entry = st.visible[Number(row.dataset.fxRow)];
        if (!entry) return;
        if (e.target.closest('[data-fx-check]')) return;
        if (entry.dir) {
          st.active = entry.path;
          st.selected.clear();
          if (dirOnly) st.dirPick = entry.path;
          updateRows();
          renderPreview();
          updateStatus();
          return;
        }
        const additive = multiple && (e.ctrlKey || e.metaKey);
        if (e.shiftKey && multiple && st.lastClicked) {
          const a = st.visible.findIndex((x) => x.path === st.lastClicked);
          const b = st.visible.indexOf(entry);
          if (a >= 0 && b >= 0) {
            const [lo, hi] = a < b ? [a, b] : [b, a];
            st.selected.clear();
            for (let i = lo; i <= hi; i++) if (!st.visible[i].dir) st.selected.add(st.visible[i].path);
            st.active = entry.path;
            updateRows();
            renderPreview();
            updateStatus();
            return;
          }
        }
        st.active = entry.path;
        toggleFile(entry, additive);
      });
      el.list.addEventListener('change', (e) => {
        const cb = e.target.closest('[data-fx-check]');
        if (!cb) return;
        const entry = st.visible[Number(cb.dataset.fxCheck)];
        if (!entry || entry.dir) return;
        if (cb.checked) st.selected.add(entry.path);
        else st.selected.delete(entry.path);
        st.lastClicked = entry.path;
        st.active = entry.path;
        updateRows();
        renderPreview();
        updateStatus();
      });
      el.list.addEventListener('dblclick', (e) => {
        const row = e.target.closest('[data-fx-row]');
        if (!row) return;
        const entry = st.visible[Number(row.dataset.fxRow)];
        if (!entry) return;
        if (entry.dir) { goTo(entry.path); return; }
        if (!st.selected.has(entry.path)) {
          st.selected.clear();
          st.selected.add(entry.path);
        }
        confirmSelection();
      });
      // 监听挂在本弹窗的根节点上，避免同一个 modalBox 复用导致旧选择器的键盘监听残留。
      el.root.addEventListener('keydown', (e) => {
        const tag = (e.target && e.target.tagName || '').toLowerCase();
        const typing = tag === 'input' || tag === 'textarea' || (e.target && e.target.isContentEditable);
        if (e.key === 'ArrowDown') { e.preventDefault(); moveActive(st.view === 'grid' ? gridColumns() : 1); return; }
        if (e.key === 'ArrowUp') { e.preventDefault(); moveActive(st.view === 'grid' ? -gridColumns() : -1); return; }
        if (st.view === 'grid' && !typing && e.key === 'ArrowRight') { e.preventDefault(); moveActive(1); return; }
        if (st.view === 'grid' && !typing && e.key === 'ArrowLeft') { e.preventDefault(); moveActive(-1); return; }
        if (typing) {
          if (e.key === 'Enter' && e.target === el.path) return;
          return;
        }
        if (e.key === 'Enter') { e.preventDefault(); onEnterActive(); }
        else if (e.key === 'Backspace') { e.preventDefault(); goUp(); }
        else if (e.key === ' ' && st.active) {
          e.preventDefault();
          const entry = st.entries.find((x) => x.path === st.active);
          if (entry && !entry.dir) toggleFile(entry, multiple);
        } else if ((e.key === 'a' || e.key === 'A') && (e.ctrlKey || e.metaKey) && multiple) {
          e.preventDefault();
          st.visible.filter((x) => !x.dir).forEach((x) => st.selected.add(x.path));
          updateRows(); renderPreview(); updateStatus();
        }
      });
    }

    // 同步占位：openPicker 只返回 Promise，外部不需要 modal。
    return modal;
  }

  function pickFiles(opts = {}) {
    return new Promise((resolve, reject) => {
      try { openPicker(opts, resolve); }
      catch (e) { reject(e); }
    });
  }

  function pickDirectory(opts = {}) {
    return pickFiles({ ...opts, kind: 'any', multiple: false, dirOnly: true, title: opts.title || '选择文件夹' });
  }

  MW.FileExplorer = {
    pickFiles,
    pickDirectory,
    _parseFilter: parseFilter,
    _filterFor: filterFor,
  };
})();
