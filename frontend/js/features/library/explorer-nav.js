/* Layer: feature (library)
 * Responsibility: File explorer sorting, filtering, directory history navigation, places sidebar, breadcrumbs, chrome/status updates.
 * Depends on: injected ctx from file-explorer.js controller.
 * Exposes: MW.Features.Library.createExplorerNav(ctx) -> { sortEntries, visibleEntries, setSort, setView, selectedEntries, setError, fetchList, loadDir, goTo, goBack, goForward, goUp, renderAll, renderPlaces, renderCrumbs, updateChrome, renderChrome, updateStatus }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Library = MW.Features.Library || {};

  function createExplorerNav(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, a, dirOnly, kind, multiple, p, parts, sep,
      disconnectThumbObserver, renderList, renderPreview,
      SORT_LABELS, esc, icon, baseName, cleanPath, getRecent, pushRecent, rememberDir, savePref,
    } = ctx;

      function sortEntries(arr) {
        const mul = st.sortDir === 'desc' ? -1 : 1;
        const cmpName = (a, b) => String(a.name || '').localeCompare(String(b.name || ''), 'zh-CN', { numeric: true, sensitivity: 'base' });
        return arr.slice().sort((a, b) => {
          const dirDiff = (b.dir ? 1 : 0) - (a.dir ? 1 : 0);
          if (dirDiff !== 0) return dirDiff;
          if (st.sortBy === 'mtime') {
            const diff = (Number(a.mtime) || 0) - (Number(b.mtime) || 0);
            if (diff !== 0) return diff * mul;
            return cmpName(a, b);
          }
          if (st.sortBy === 'size') {
            if (!a.dir && !b.dir) {
              const diff = (Number(a.size) || 0) - (Number(b.size) || 0);
              if (diff !== 0) return diff * mul;
            }
            return cmpName(a, b);
          }
          return cmpName(a, b) * mul;
        });
      }
      function visibleEntries() {
        const terms = st.search ? st.search.split(/\s+/).filter(Boolean) : [];
        const filtered = st.entries.filter((e) => {
          if (dirOnly && !e.dir) return false;
          if (!e.dir) {
            if (st.filterInfo && st.filterInfo.exts && !st.showAll && !st.filterInfo.exts.includes(String(e.ext || '').toLowerCase())) return false;
          }
          if (terms.length) {
            const name = String(e.name || '').toLowerCase();
            if (!terms.every((t) => name.includes(t))) return false;
          }
          return true;
        });
        return sortEntries(filtered);
      }
      function setSort(by, dir) {
        const nextBy = ['name', 'mtime', 'size'].includes(by) ? by : 'name';
        let nextDir = dir;
        if (!nextDir) {
          if (nextBy === st.sortBy) nextDir = st.sortDir === 'asc' ? 'desc' : 'asc';
          else nextDir = nextBy === 'name' ? 'asc' : 'desc';
        }
        st.sortBy = nextBy;
        st.sortDir = nextDir === 'desc' ? 'desc' : 'asc';
        savePref('mw.explorer.sortBy', st.sortBy);
        savePref('mw.explorer.sortDir', st.sortDir);
        updateChrome();
        renderList();
      }
      function setView(mode) {
        const next = mode === 'grid' ? 'grid' : 'list';
        if (st.view === next) return;
        st.view = next;
        savePref('mw.explorer.view', next);
        updateChrome();
        renderList();
      }
      function selectedEntries() {
        return st.entries.filter((e) => !e.dir && st.selected.has(e.path));
      }
      function setError(msg) { st.error = msg || ''; }

      async function fetchList(dir) {
        if (!MW.api || typeof MW.api.fsList !== 'function') throw new Error('当前环境没有内置文件浏览接口');
        return await MW.api.fsList(dir || '', kind);
      }

      async function loadDir(target, { push = true, fallback = true } = {}) {
        const seq = ++st.reqSeq;
        st.loading = true;
        st.error = '';
        if (!st.dir) renderList();
        updateStatus();
        let r = null;
        try {
          r = await fetchList(target);
        } catch (e) {
          if (seq !== st.reqSeq) return false;
          if (fallback && target) {
            try {
              r = await fetchList('');
            } catch (e2) {
              if (seq !== st.reqSeq) return false;
              st.loading = false;
              setError('无法读取文件夹：' + ((e2 && e2.message) || e2));
              if (st.dir) { renderAll(); } else { renderList(); renderPreview(); updateStatus(); }
              return false;
            }
          } else {
            st.loading = false;
            setError('无法打开文件夹：' + ((e && e.message) || e));
            if (st.path) st.path.value = st.dir;
            updateChrome();
            updateStatus();
            return false;
          }
        }
        if (seq !== st.reqSeq) return false;
        st.thumbEpoch++;
        disconnectThumbObserver();
        st.dir = r.dir || target || '';
        st.parent = r.parent || null;
        st.entries = Array.isArray(r.entries) ? r.entries : [];
        st.roots = Array.isArray(r.roots) ? r.roots : [];
        st.drives = Array.isArray(r.drives) ? r.drives : [];
        st.truncated = !!r.truncated;
        st.loading = false;
        st.error = '';
        st.selected.clear();
        st.active = '';
        st.lastClicked = '';
        st.dirPick = '';
        st.preview = null;
        st.search = '';
        if (st.el.search) st.el.search.value = '';
        if (push) {
          st.history = st.history.slice(0, st.histIndex + 1);
          st.history.push(st.dir);
          st.histIndex = st.history.length - 1;
        }
        rememberDir(kind, st.dir);
        pushRecent(st.dir);
        st.recent = getRecent();
        renderAll();
        return true;
      }

      function goTo(dir) {
        const target = cleanPath(dir || '');
        if (!target) return;
        if (target.toLowerCase() === String(st.dir || '').toLowerCase()) return;
        loadDir(target, { push: true, fallback: false }).then((ok) => {
          if (!ok && st.el.path) st.el.path.value = st.dir;
        });
      }
      function goBack() {
        if (st.histIndex <= 0) return;
        st.histIndex--;
        loadDir(st.history[st.histIndex], { push: false, fallback: false });
      }
      function goForward() {
        if (st.histIndex < 0 || st.histIndex >= st.history.length - 1) return;
        st.histIndex++;
        loadDir(st.history[st.histIndex], { push: false, fallback: false });
      }
      function goUp() {
        if (st.parent) goTo(st.parent);
      }

      function renderAll() {
        renderPlaces();
        renderCrumbs();
        renderChrome();
        renderList();
        renderPreview();
        updateStatus();
      }

      function renderPlaces() {
        if (!st.el.places) return;
        st.el.places.innerHTML = st.roots.map((r) => `<button type="button" class="fx-place" data-fx-go="${esc(r.path)}" title="${esc(r.path)}">${icon(r.icon || 'folder')}<span>${esc(r.label || baseName(r.path))}</span></button>`).join('') || '<div class="fx-side-empty">没有可用的快速位置</div>';
        st.el.places.querySelectorAll('[data-fx-go]').forEach((b) => { b.onclick = () => goTo(b.dataset.fxGo); });
        if (st.el.recentTitle) st.el.recentTitle.hidden = !st.recent.length;
        if (st.el.recent) {
          st.el.recent.innerHTML = st.recent.map((p) => `<button type="button" class="fx-place" data-fx-go="${esc(p)}" title="${esc(p)}">${icon('clock')}<span>${esc(baseName(p))}</span></button>`).join('');
          st.el.recent.querySelectorAll('[data-fx-go]').forEach((b) => { b.onclick = () => goTo(b.dataset.fxGo); });
        }
        if (st.el.drivesTitle) st.el.drivesTitle.hidden = !st.drives.length;
        if (st.el.drives) {
          st.el.drives.innerHTML = st.drives.map((r) => `<button type="button" class="fx-place" data-fx-go="${esc(r.path)}" title="${esc(r.path)}">${icon(r.icon || 'monitor')}<span>${esc(r.label || r.path)}</span></button>`).join('');
          st.el.drives.querySelectorAll('[data-fx-go]').forEach((b) => { b.onclick = () => goTo(b.dataset.fxGo); });
        }
      }

      function renderCrumbs() {
        if (!st.el.crumbs) return;
        const dir = st.dir;
        if (!dir) { st.el.crumbs.innerHTML = ''; return; }
        const parts = [];
        if (/^[A-Za-z]:[\\/]/.test(dir)) {
          const root = dir.slice(0, 3);
          parts.push({ label: root, path: root });
          const sep = dir.includes('\\') ? '\\' : '/';
          let cur = root.replace(/[\\/]+$/, '');
          for (const seg of dir.slice(3).split(/[\\/]+/).filter(Boolean)) {
            cur += sep + seg;
            parts.push({ label: seg, path: cur });
          }
        } else if (/^\/\//.test(dir)) {
          parts.push({ label: dir, path: dir });
        } else if (dir.startsWith('/')) {
          parts.push({ label: '/', path: '/' });
          let cur = '';
          for (const seg of dir.split('/').filter(Boolean)) {
            cur += '/' + seg;
            parts.push({ label: seg, path: cur });
          }
        } else {
          parts.push({ label: dir, path: dir });
        }
        st.el.crumbs.innerHTML = parts.map((p, i) => i === parts.length - 1
          ? `<span class="fx-crumb current" title="${esc(p.path)}">${esc(p.label)}</span>`
          : `<button type="button" class="fx-crumb" data-fx-go="${esc(p.path)}" title="${esc(p.path)}">${esc(p.label)}</button><span class="fx-crumb-sep">›</span>`).join('');
        st.el.crumbs.querySelectorAll('[data-fx-go]').forEach((b) => { b.onclick = () => goTo(b.dataset.fxGo); });
      }

      function updateChrome() {
        if (!st.el.path) return;
        st.el.path.value = st.dir || '';
        st.el.back.disabled = st.histIndex <= 0;
        st.el.forward.disabled = st.histIndex < 0 || st.histIndex >= st.history.length - 1;
        st.el.up.disabled = !st.parent;
        st.el.refresh.disabled = st.loading;
        st.el.system.disabled = st.busy;
        if (st.el.showAllWrap) st.el.showAllWrap.hidden = dirOnly || !st.filterInfo.exts;
        if (st.el.showAll) st.el.showAll.checked = st.showAll;
        if (st.el.listhead) st.el.listhead.hidden = st.view === 'grid';
        if (st.el.list) st.el.list.classList.toggle('is-grid', st.view === 'grid');
        if (st.el.sortSelect && st.el.sortSelect.value !== st.sortBy) st.el.sortSelect.value = st.sortBy;
        if (st.el.sortDirBtn) {
          const asc = st.sortDir === 'asc';
          st.el.sortDirBtn.innerHTML = icon(asc ? 'arrow-up' : 'arrow-down');
          const label = SORT_LABELS[st.sortBy] || '名称';
          const tip = `当前按${label}${asc ? '升序' : '降序'}，点击切换`;
          st.el.sortDirBtn.title = tip;
          st.el.sortDirBtn.setAttribute('aria-label', tip);
        }
        if (st.el.viewBtns) {
          for (const b of st.el.viewBtns) {
            const on = b.dataset.fxView === st.view;
            b.classList.toggle('active', on);
            b.setAttribute('aria-pressed', String(on));
          }
        }
        if (st.el.sortBtns) {
          for (const b of st.el.sortBtns) {
            const active = b.dataset.fxSort === st.sortBy;
            b.classList.toggle('is-sorted', active);
            b.setAttribute('aria-sort', active ? (st.sortDir === 'asc' ? 'ascending' : 'descending') : 'none');
            const ind = b.querySelector('.fx-sort-ind');
            if (ind) ind.textContent = active ? (st.sortDir === 'asc' ? '▲' : '▼') : '';
          }
        }
        if (st.el.root) st.el.root.classList.toggle('is-loading', st.loading);
      }
      function renderChrome() { updateChrome(); }

      function updateStatus() {
        if (!st.el.status) return;
        if (st.error) {
          st.el.status.textContent = st.error;
          st.el.status.classList.add('is-error');
        } else {
          st.el.status.classList.remove('is-error');
          if (st.loading) st.el.status.textContent = st.dir ? '正在读取文件夹…' : '正在打开资源管理器…';
          else if (st.truncated) st.el.status.textContent = '文件较多，只显示前 3000 项；可用筛选或路径栏缩小范围';
          else st.el.status.textContent = '';
        }
        const n = selectedEntries().length;
        if (dirOnly) {
          if (st.el.count) st.el.count.textContent = '文件夹：' + (st.dirPick || st.dir || '尚未读取');
          if (st.el.ok) {
            st.el.ok.disabled = !(st.dirPick || st.dir) || st.busy;
            st.el.ok.textContent = '选择此文件夹';
          }
        } else {
          if (st.el.count) {
            if (n === 1) st.el.count.textContent = '已选：' + selectedEntries()[0].name;
            else if (n > 1) st.el.count.textContent = '已选 ' + n + ' 个文件';
            else st.el.count.textContent = st.loading ? '正在准备…' : '未选择文件';
          }
          if (st.el.ok) {
            st.el.ok.disabled = n === 0 || st.busy;
            st.el.ok.textContent = multiple && n > 1 ? '选择 ' + n + ' 个' : '选择';
          }
        }
        if (st.el.all) {
          const files = st.visible.filter((e) => !e.dir);
          const chosen = files.filter((e) => st.selected.has(e.path)).length;
          st.el.all.checked = files.length > 0 && chosen === files.length;
          st.el.all.indeterminate = chosen > 0 && chosen < files.length;
        }
      }


    return { sortEntries, visibleEntries, setSort, setView, selectedEntries, setError, fetchList, loadDir, goTo, goBack, goForward, goUp, renderAll, renderPlaces, renderCrumbs, updateChrome, renderChrome, updateStatus };
  }

  MW.Features.Library.createExplorerNav = createExplorerNav;
})();
