/* Layer: feature (library)
 * Responsibility: File explorer list/grid rendering, preview pane, selection confirmation, system picker fallback, and keyboard grid movement.
 * Depends on: injected ctx from file-explorer.js controller.
 * Exposes: MW.Features.Library.createExplorerList(ctx) -> { renderList, updateRows, renderPreview, toggleFile, confirmSelection, openSystemPicker, gridColumns, moveActive, onEnterActive }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Library = MW.Features.Library || {};

  function createExplorerList(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, cat, d, dirOnly, kind, multiple, thumbCache, title,
      closeOverlay, disconnectThumbObserver, goTo, loadDir, observeGridThumbs, renderChrome, selectedEntries, setError,
      thumbKeyOf, updateChrome, updateStatus, visibleEntries,
      MAX_GRID_THUMB_BYTES, esc, icon, fileCat, fileIconName, fmtMtime, fmtMtimeShort, fmtSize, lastDir, typeLabel,
    } = ctx;

      function renderList() {
        if (!st.el.list) return;
        disconnectThumbObserver();
        const prevTop = st.el.list.scrollTop;
        st.visible = visibleEntries();
        if (st.loading && !st.entries.length) {
          st.el.list.innerHTML = '<div class="fx-empty">正在读取文件夹…</div>';
          updateStatus();
          return;
        }
        if (!st.dir && st.error) {
          st.el.list.innerHTML = `<div class="fx-empty fx-error-state"><div>${esc(st.error)}</div><div class="fx-empty-actions"><button type="button" class="btn small" data-fx-retry>重试</button><button type="button" class="btn small ghost" data-fx-empty-system>系统选择框</button></div></div>`;
          st.el.list.querySelector('[data-fx-retry]').onclick = () => loadDir(lastDir(kind), { push: true, fallback: true });
          st.el.list.querySelector('[data-fx-empty-system]').onclick = () => openSystemPicker();
          updateStatus();
          return;
        }
        if (!st.visible.length) {
          const msg = st.search ? '没有匹配「' + esc(st.search) + '」的文件' : (st.filterInfo.exts && !st.showAll ? '这里没有可选的' + (kind === 'image' ? '图片' : kind === 'audio' ? '音频' : kind === 'font' ? '字体' : '文件') + '；可勾选「显示其他文件」' : '这个文件夹是空的');
          st.el.list.innerHTML = `<div class="fx-empty">${msg}</div>`;
          updateStatus();
          return;
        }
        if (st.view === 'grid') {
          st.el.list.innerHTML = st.visible.map((e, i) => {
            const checked = dirOnly ? (e.dir && st.dirPick === e.path) : (!e.dir && st.selected.has(e.path));
            const active = st.active === e.path;
            const cat = fileCat(e);
            const mtimeFull = fmtMtime(e.mtime);
            const mtimeShort = fmtMtimeShort(e.mtime);
            const canThumb = !e.dir && cat === 'image' && (Number(e.size) || 0) <= MAX_GRID_THUMB_BYTES;
            const tKey = canThumb ? thumbKeyOf(e) : '';
            const cached = canThumb ? thumbCache.get(tKey) : null;
            const hasImg = !!(cached && cached.dataUrl);
            const extTag = !e.dir && e.ext ? `<span class="fx-thumb-ext">${esc(String(e.ext).toUpperCase().slice(0, 6))}</span>` : '';
            const thumbInner = hasImg
              ? `<img src="${cached.dataUrl}" alt="${esc(e.name)}" decoding="async">`
              : `<span class="fx-thumb-ico fx-cat-${cat}">${icon(fileIconName(e))}</span>${extTag}`;
            const metaText = e.dir ? (mtimeShort || '文件夹') : ([mtimeShort, fmtSize(e.size)].filter(Boolean).join(' · ') || typeLabel(e));
            const tip = [e.path, mtimeFull ? '修改时间：' + mtimeFull : ''].filter(Boolean).join('\n');
            return `<div class="fx-row fx-tile${checked ? ' is-selected' : ''}${active ? ' is-active' : ''}${e.dir ? ' is-dir' : ''}" data-fx-row="${i}"${canThumb && !hasImg ? ` data-fx-thumb-key="${esc(tKey)}"` : ''} role="option" aria-selected="${checked ? 'true' : 'false'}" title="${esc(tip)}">
              ${multiple && !e.dir ? `<span class="fx-checkcol"><input type="checkbox" data-fx-check="${i}" ${checked ? 'checked' : ''} aria-label="选择 ${esc(e.name)}"></span>` : ''}
              <div class="fx-thumb${hasImg ? ' has-img' : ''}">${thumbInner}</div>
              <div class="fx-tile-info">
                <span class="fx-filename">${esc(e.name)}</span>
                <span class="fx-tile-meta">${esc(metaText)}</span>
              </div>
            </div>`;
          }).join('');
          st.el.list.scrollTop = prevTop;
          observeGridThumbs();
          updateStatus();
          return;
        }
        st.el.list.innerHTML = st.visible.map((e, i) => {
          const checked = dirOnly ? (e.dir && st.dirPick === e.path) : (!e.dir && st.selected.has(e.path));
          const active = st.active === e.path;
          const cat = fileCat(e);
          const mtimeText = fmtMtime(e.mtime) || '—';
          return `<div class="fx-row${checked ? ' is-selected' : ''}${active ? ' is-active' : ''}${e.dir ? ' is-dir' : ''}" data-fx-row="${i}" role="option" aria-selected="${checked ? 'true' : 'false'}" title="${esc(e.path)}">
            <span class="fx-checkcol">${multiple && !e.dir ? `<input type="checkbox" data-fx-check="${i}" ${checked ? 'checked' : ''} aria-label="选择 ${esc(e.name)}">` : ''}</span>
            <span class="fx-namecol"><span class="fx-fileicon fx-cat-${cat}">${icon(fileIconName(e))}</span><span class="fx-filename">${esc(e.name)}</span></span>
            <span class="fx-sizecol">${e.dir ? '' : fmtSize(e.size)}</span>
            <span class="fx-timecol" title="${esc(mtimeText)}">${esc(mtimeText)}</span>
          </div>`;
        }).join('');
        st.el.list.scrollTop = prevTop;
        updateStatus();
      }

      function updateRows() {
        if (!st.el.list) return;
        st.el.list.querySelectorAll('[data-fx-row]').forEach((row) => {
          const entry = st.visible[Number(row.dataset.fxRow)];
          if (!entry) return;
          const checked = dirOnly ? (entry.dir && st.dirPick === entry.path) : (!entry.dir && st.selected.has(entry.path));
          row.classList.toggle('is-selected', checked);
          row.classList.toggle('is-active', st.active === entry.path);
          row.setAttribute('aria-selected', checked ? 'true' : 'false');
          const cb = row.querySelector('[data-fx-check]');
          if (cb) cb.checked = checked;
        });
      }

      function renderPreview() {
        if (!st.el.preview) return;
        if (dirOnly) {
          const chosen = st.dirPick || st.dir;
          st.el.preview.innerHTML = `<div class="fx-pv-empty"><div class="fx-pv-icon">${icon('folder')}</div><div>${st.dirPick ? '已选文件夹' : '当前文件夹'}</div><div class="fx-pv-hint">${esc(chosen || '')}</div></div>`;
          return;
        }
        const items = selectedEntries();
        if (items.length > 1) {
          st.el.preview.innerHTML = `<div class="fx-pv-empty"><div class="fx-pv-icon">${icon('layers')}</div><div>已选择 ${items.length} 个文件</div><div class="fx-pv-hint">点右侧「选择」一次导入</div></div>`;
          return;
        }
        if (!items.length) {
          const activeDir = st.visible.find((e) => e.dir && e.path === st.active);
          if (activeDir) {
            st.el.preview.innerHTML = `<div class="fx-pv-head"><div class="fx-pv-name" title="${esc(activeDir.name)}">${esc(activeDir.name)}</div><div class="fx-pv-meta">文件夹</div><div class="fx-pv-when">${esc(fmtMtime(activeDir.mtime) ? '修改时间：' + fmtMtime(activeDir.mtime) : '')}</div></div><div class="fx-pv-file"><div class="fx-pv-icon fx-cat-dir">${icon('folder')}</div><div class="fx-pv-hint">${esc(activeDir.path)}</div><div class="fx-pv-hint">双击打开此文件夹</div></div>`;
            return;
          }
          st.el.preview.innerHTML = `<div class="fx-pv-empty"><div class="fx-pv-icon">${icon('search')}</div><div>选一个文件查看预览</div><div class="fx-pv-hint">双击文件可直接选中并导入</div></div>`;
          return;
        }
        const entry = items[0];
        const cat = fileCat(entry);
        const head = `<div class="fx-pv-head"><div class="fx-pv-name" title="${esc(entry.name)}">${esc(entry.name)}</div><div class="fx-pv-meta">${esc(typeLabel(entry))} · ${esc(fmtSize(entry.size) || '0 B')}</div><div class="fx-pv-when">${esc(fmtMtime(entry.mtime))}</div></div>`;
        if (!st.preview || st.preview.path !== entry.path) {
          const token = ++st.previewToken;
          if (cat === 'image' || cat === 'audio') {
            st.preview = { path: entry.path, status: 'loading' };
            st.el.preview.innerHTML = head + '<div class="fx-pv-loading">正在加载预览…</div>';
            const load = MW.api && typeof MW.api.fsPreview === 'function' ? MW.api.fsPreview(entry.path) : Promise.reject(new Error('当前环境不支持预览'));
            load.then((d) => {
              if (token !== st.previewToken) return;
              st.preview = { path: entry.path, status: 'ok', data: d };
              renderPreview();
            }).catch((e) => {
              if (token !== st.previewToken) return;
              st.preview = { path: entry.path, status: 'error', error: (e && e.message) || '无法预览' };
              renderPreview();
            });
            return;
          }
          st.preview = { path: entry.path, status: 'ok', data: { kind: 'file' } };
        }
        const pv = st.preview;
        if (pv.status === 'loading') {
          st.el.preview.innerHTML = head + '<div class="fx-pv-loading">正在加载预览…</div>';
          return;
        }
        if (pv.status === 'error') {
          st.el.preview.innerHTML = head + `<div class="fx-pv-error">${esc(pv.error || '无法预览')}</div>`;
          return;
        }
        const d = pv.data || {};
        if (d.kind === 'image' && d.dataUrl) {
          st.el.preview.innerHTML = head + `<div class="fx-pv-media"><img src="${d.dataUrl}" alt="${esc(entry.name)}"></div>`;
          return;
        }
        if (d.kind === 'audio' && d.dataUrl) {
          st.el.preview.innerHTML = head + `<div class="fx-pv-audio-wrap"><div class="fx-pv-icon">${icon('music')}</div><audio class="fx-pv-audio" controls preload="metadata" src="${d.dataUrl}"></audio></div>`;
          return;
        }
        st.el.preview.innerHTML = head + `<div class="fx-pv-file"><div class="fx-pv-icon">${icon(fileIconName(entry))}</div><div>${esc(typeLabel(entry))}</div><div class="fx-pv-hint">此类型暂无内置预览，可直接选择导入</div></div>`;
      }

      function toggleFile(entry, additive) {
        if (!entry || entry.dir) return;
        if (!multiple) {
          st.selected.clear();
          st.selected.add(entry.path);
        } else if (additive) {
          if (st.selected.has(entry.path)) st.selected.delete(entry.path);
          else st.selected.add(entry.path);
        } else {
          st.selected.clear();
          st.selected.add(entry.path);
        }
        st.lastClicked = entry.path;
        updateRows();
        renderPreview();
        updateStatus();
      }

      function confirmSelection() {
        if (st.busy) return;
        if (dirOnly) {
          const dir = st.dirPick || st.dir;
          if (!dir) return;
          st.result = [dir];
          closeOverlay();
          return;
        }
        const items = selectedEntries();
        if (!items.length) return;
        st.result = (multiple ? items : items.slice(0, 1)).map((e) => e.path);
        closeOverlay();
      }

      async function openSystemPicker() {
        if (st.busy) return;
        st.busy = true;
        updateChrome();
        updateStatus();
        try {
          const paths = await MW.native.pickFiles(kind, multiple, {
            title, filter: opts.filter || '', initialDir: st.dir || opts.initialDir || '', native: true,
          });
          if (paths && paths.length) {
            st.result = paths;
            st.busy = false;
            closeOverlay();
            return;
          }
        } catch (e) {
          setError('系统选择框不可用：' + ((e && e.message) || e));
        }
        st.busy = false;
        renderChrome();
        updateStatus();
      }

      function gridColumns() {
        if (st.view !== 'grid' || !st.el.list) return 1;
        const tiles = st.el.list.querySelectorAll('.fx-row');
        if (tiles.length < 2) return 1;
        const top0 = tiles[0].getBoundingClientRect().top;
        let cols = 0;
        for (const t of tiles) {
          if (Math.abs(t.getBoundingClientRect().top - top0) > 4) break;
          cols++;
        }
        return Math.max(1, cols);
      }
      function moveActive(delta) {
        if (!st.visible.length) return;
        const files = st.visible;
        let i = files.findIndex((e) => e.path === st.active);
        if (i < 0) i = delta > 0 ? -1 : files.length;
        i = Math.max(0, Math.min(files.length - 1, i + delta));
        st.active = files[i].path;
        updateRows();
        const row = st.el.list.querySelector('[data-fx-row="' + i + '"]');
        if (row) row.scrollIntoView({ block: 'nearest' });
      }

      function onEnterActive() {
        if (st.loading) return;
        const entry = st.visible.find((e) => e.path === st.active);
        if (!entry) {
          const one = selectedEntries();
          if (one.length === 1) confirmSelection();
          return;
        }
        if (entry.dir) { goTo(entry.path); return; }
        if (!st.selected.has(entry.path)) toggleFile(entry, false);
        confirmSelection();
      }


    return { renderList, updateRows, renderPreview, toggleFile, confirmSelection, openSystemPicker, gridColumns, moveActive, onEnterActive };
  }

  MW.Features.Library.createExplorerList = createExplorerList;
})();
