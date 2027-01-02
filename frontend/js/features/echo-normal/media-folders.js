/* Layer: feature (echo-normal · media-folders)
 * Responsibility: Virtual media folders persisted as `# mw-folders: <json>` in doc.media (zero Rust/WASM changes, full undo/redo & .rgpj/.emprojects compatibility), folder CRUD/grouping/dissolve/delete, folder card/breadcrumb HTML, context menus, and collapsible thumbnail portrait picker.
 * Depends on: injected ctx { MW, S, esc, icon, syncMedia, render, activeTab, deleteMedia, setCharMedia, displayImage, spriteCompositeHTML, getRoot }.
 * Exposes: MW.Features.EchoNormal.createMediaFolders(ctx) -> { folderBaseName, readFolders, writeFolders, foldersOf, folderOf, currentFolder, openFolder, closeFolder, viewEntries, createFolder, groupIntoNamedFolder, moveToFolder, removeFromFolder, renameFolder, dissolveFolder, deleteFolder, renameMember, folderCardHTML, folderCrumbHTML, openFolderMenu, moveSubmenuItems, animSelectOptionsHTML, openAnimPicker }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  const LINE_PREFIX = '# mw-folders:';
  const FOLDER_LINE_RE = /^# mw-folders:\s*(.+)$/;

  function createMediaFolders(ctx = {}) {
    const mw = ctx.MW || MW;
    const S = ctx.S || {};
    const esc = typeof ctx.esc === 'function' ? ctx.esc : (mw.esc || mw.Shared.esc);
    const icon = typeof ctx.icon === 'function' ? ctx.icon : () => '';
    const syncMedia = (...a) => ctx.syncMedia?.(...a);
    const render = (...a) => ctx.render?.(...a);
    const activeTab = (...a) => ctx.activeTab?.(...a);
    const deleteMedia = (...a) => ctx.deleteMedia?.(...a);
    const setCharMedia = (...a) => ctx.setCharMedia?.(...a);
    const displayImage = (...a) => ctx.displayImage?.(...a);
    const spriteCompositeHTML = (...a) => ctx.spriteCompositeHTML?.(...a);
    const getRoot = () => ctx.getRoot?.() || null;

    let pickerEl = null;
    let pickerCleanup = null;

    /** 根据立绘/素材名推断同名文件夹名：优先取 `.` 前缀（小明.xxx → 小明），其次取 `_` / `-` / `－` 前缀（阿丽塔_恐惧 → 阿丽塔）。 */
    function folderBaseName(name) {
      const raw = String(name == null ? '' : name).trim();
      if (!raw) return '新建文件夹';
      const dotIdx = raw.indexOf('.');
      if (dotIdx > 0) {
        const prefix = raw.slice(0, dotIdx).trim();
        if (prefix) return prefix;
      }
      const sepMatch = raw.match(/^([^_\-－]+)[_\-－]/);
      if (sepMatch && sepMatch[1].trim()) return sepMatch[1].trim();
      return raw;
    }

    function newFolderId() {
      return 'fld_' + Date.now().toString(36) + '_' + Math.random().toString(36).slice(2, 7);
    }

    function sanitizeMap(raw) {
      const out = {};
      if (!raw || typeof raw !== 'object') return out;
      for (const [typeKey, list] of Object.entries(raw)) {
        if (!Array.isArray(list)) continue;
        const usedIds = new Set();
        const usedNames = new Set();
        const seenItems = new Set();
        const cleaned = [];
        for (const item of list) {
          if (!item || typeof item !== 'object') continue;
          const name = String(item.name == null ? '' : item.name).trim();
          if (!name || usedNames.has(name)) continue;
          let id = String(item.id || '').trim() || newFolderId();
          while (usedIds.has(id)) id = newFolderId();
          const items = [];
          if (Array.isArray(item.items)) {
            for (const mName of item.items) {
              const nm = String(mName == null ? '' : mName).trim();
              if (!nm || seenItems.has(nm)) continue;
              seenItems.add(nm);
              items.push(nm);
            }
          }
          usedIds.add(id);
          usedNames.add(name);
          cleaned.push({ id, name, items });
        }
        if (cleaned.length) out[typeKey] = cleaned;
      }
      return out;
    }

    function readFolders(mediaText) {
      const text = String(mediaText == null ? '' : mediaText);
      const lines = text.split(/\r?\n/);
      for (let i = 0; i < lines.length; i++) {
        const m = lines[i].trim().match(FOLDER_LINE_RE);
        if (!m) continue;
        try {
          return sanitizeMap(JSON.parse(m[1]));
        } catch {
          return {};
        }
      }
      return {};
    }

    function writeFolders(mediaText, rawMap) {
      const map = sanitizeMap(rawMap);
      const hasAny = Object.keys(map).length > 0;
      const lines = String(mediaText == null ? '' : mediaText).split(/\r?\n/);
      const kept = lines.filter((line) => !FOLDER_LINE_RE.test(line.trim()));
      while (kept.length && !kept[kept.length - 1].trim()) kept.pop();
      if (hasAny) {
        kept.push(LINE_PREFIX + ' ' + JSON.stringify(map));
      }
      return kept.join('\n');
    }

    function getMap() {
      return readFolders(mw.S.doc?.media || '');
    }

    function commitMap(map, label) {
      const doc = mw.S.doc;
      if (!doc) return false;
      const next = writeFolders(doc.media, map);
      if (next === doc.media) return false;
      if (mw.mark) mw.mark(label || '调整素材文件夹');
      doc.media = next;
      if (mw.S.ui) mw.S.ui.dirty = true;
      syncMedia();
      if (mw.emit) mw.emit('doc');
      return true;
    }

    function validMediaSet() {
      return new Set((S.media || []).map((m) => m.name));
    }

    function foldersOf(typeKey) {
      const list = getMap()[typeKey] || [];
      const alive = validMediaSet();
      return list.map((f) => ({
        id: f.id,
        name: f.name,
        items: f.items.filter((nm) => alive.has(nm)),
      }));
    }

    function folderOf(typeKey, mediaName) {
      if (!typeKey || !mediaName) return null;
      return foldersOf(typeKey).find((f) => f.items.includes(mediaName)) || null;
    }

    function ensureOpenState() {
      if (!S.openFolder || typeof S.openFolder !== 'object') S.openFolder = {};
      return S.openFolder;
    }

    function currentFolder(typeKey) {
      const openMap = ensureOpenState();
      const id = openMap[typeKey] || '';
      if (!id) return null;
      const hit = foldersOf(typeKey).find((f) => f.id === id) || null;
      if (!hit) delete openMap[typeKey];
      return hit;
    }

    function openFolder(typeKey, id) {
      const hit = foldersOf(typeKey).find((f) => f.id === id);
      if (!hit) return false;
      ensureOpenState()[typeKey] = hit.id;
      S.selFolder = null;
      S.sel = null;
      S.multi = [];
      render();
      return true;
    }

    function closeFolder(typeKey) {
      const openMap = ensureOpenState();
      if (!openMap[typeKey]) return false;
      delete openMap[typeKey];
      S.selFolder = null;
      S.sel = null;
      S.multi = [];
      render();
      return true;
    }

    function viewEntries(typeKey, mediaList) {
      const q = (S.q || '').trim();
      const searching = Boolean(q || S.filter);
      const allFolders = foldersOf(typeKey);
      const ownerByName = new Map();
      for (const f of allFolders) {
        for (const nm of f.items) ownerByName.set(nm, f);
      }
      if (searching) {
        return { folder: null, folders: [], items: mediaList, searching: true, ownerByName };
      }
      const cur = currentFolder(typeKey);
      if (cur) {
        const set = new Set(cur.items);
        return {
          folder: cur,
          folders: [],
          items: mediaList.filter((m) => set.has(m.name)),
          searching: false,
          ownerByName,
        };
      }
      return {
        folder: null,
        folders: allFolders,
        items: mediaList.filter((m) => !ownerByName.has(m.name)),
        searching: false,
        ownerByName,
      };
    }

    function placeItemsInFolder(map, typeKey, folderId, names) {
      const list = map[typeKey] || [];
      const cleanNames = [...new Set((names || []).map((n) => String(n || '').trim()).filter(Boolean))];
      if (!cleanNames.length) return 0;
      const moveSet = new Set(cleanNames);
      for (const f of list) {
        f.items = f.items.filter((nm) => !moveSet.has(nm));
      }
      const target = list.find((f) => f.id === folderId);
      if (!target) return 0;
      for (const nm of cleanNames) {
        if (!target.items.includes(nm)) target.items.push(nm);
      }
      return cleanNames.length;
    }

    function normalizeFolderName(raw) {
      return String(raw == null ? '' : raw).trim().replace(/[\r\n]+/g, ' ');
    }

    async function createFolder(typeKey, presetName, initialItems) {
      if (!mw.S.doc || !typeKey) return null;
      let name = normalizeFolderName(presetName);
      if (!name) {
        const input = await mw.native.prompt('输入新文件夹名称', '新建文件夹', '新建文件夹');
        if (input == null) return null;
        name = normalizeFolderName(input);
      }
      if (!name) {
        mw.toast('文件夹名称不能为空', 'warn');
        return null;
      }
      const map = getMap();
      const list = (map[typeKey] = map[typeKey] || []);
      if (list.some((f) => f.name === name)) {
        mw.toast(`已有同名文件夹「${name}」`, 'warn');
        return null;
      }
      const created = { id: newFolderId(), name, items: [] };
      list.push(created);
      const count = initialItems && initialItems.length ? placeItemsInFolder(map, typeKey, created.id, initialItems) : 0;
      commitMap(map, '新建文件夹');
      S.selFolder = created.id;
      render();
      mw.toast(count ? `已新建「${name}」文件夹并放入 ${count} 项` : `已新建文件夹「${name}」`, 'ok', 1800);
      return created;
    }

    function groupIntoNamedFolder(typeKey, names, primaryName) {
      if (!mw.S.doc || !typeKey) return null;
      const alive = validMediaSet();
      const targets = [...new Set((names || []).filter((nm) => alive.has(nm)))];
      if (!targets.length) return null;
      const baseName = folderBaseName(primaryName || targets[0]);
      const map = getMap();
      const list = (map[typeKey] = map[typeKey] || []);
      let target = list.find((f) => f.name === baseName);
      const existed = Boolean(target);
      if (!target) {
        target = { id: newFolderId(), name: baseName, items: [] };
        list.push(target);
      }
      const moved = placeItemsInFolder(map, typeKey, target.id, targets);
      if (!moved) return null;
      commitMap(map, existed ? '放入同名文件夹' : '新建同名文件夹');
      if (ensureOpenState()[typeKey] && ensureOpenState()[typeKey] !== target.id) {
        S.sel = null;
        S.multi = [];
      }
      render();
      mw.toast(
        existed
          ? `已将 ${moved} 项放入「${baseName}」文件夹`
          : `已新建「${baseName}」文件夹并放入 ${moved} 项`,
        'ok',
        2000,
      );
      return target;
    }

    function moveToFolder(typeKey, names, folderId) {
      if (!mw.S.doc || !typeKey || !folderId) return false;
      const map = getMap();
      const target = (map[typeKey] || []).find((f) => f.id === folderId);
      if (!target) return false;
      const moved = placeItemsInFolder(map, typeKey, folderId, names);
      if (!moved) return false;
      commitMap(map, '移动到文件夹');
      if (ensureOpenState()[typeKey] && ensureOpenState()[typeKey] !== folderId) {
        S.sel = null;
        S.multi = [];
      }
      render();
      mw.toast(`已将 ${moved} 项移动到「${target.name}」`, 'ok', 1800);
      return true;
    }

    function removeFromFolder(typeKey, names) {
      if (!mw.S.doc || !typeKey) return false;
      const moveSet = new Set((names || []).map((n) => String(n || '').trim()).filter(Boolean));
      if (!moveSet.size) return false;
      const map = getMap();
      const list = map[typeKey] || [];
      let changed = 0;
      for (const f of list) {
        const before = f.items.length;
        f.items = f.items.filter((nm) => !moveSet.has(nm));
        changed += before - f.items.length;
      }
      if (!changed) return false;
      commitMap(map, '移出文件夹');
      render();
      mw.toast(`已将 ${changed} 项移出文件夹`, 'ok', 1600);
      return true;
    }

    async function renameFolder(typeKey, folderId) {
      if (!mw.S.doc || !typeKey || !folderId) return false;
      const map = getMap();
      const list = map[typeKey] || [];
      const target = list.find((f) => f.id === folderId);
      if (!target) return false;
      const input = await mw.native.prompt('新的文件夹名称', target.name, '重命名文件夹');
      if (input == null) return false;
      const nextName = normalizeFolderName(input);
      if (!nextName || nextName === target.name) return false;
      if (list.some((f) => f.id !== folderId && f.name === nextName)) {
        mw.toast(`已有同名文件夹「${nextName}」`, 'warn');
        return false;
      }
      target.name = nextName;
      commitMap(map, '重命名文件夹');
      render();
      mw.toast(`文件夹已改名为「${nextName}」`, 'ok', 1600);
      return true;
    }

    async function dissolveFolder(typeKey, folderId) {
      if (!mw.S.doc || !typeKey || !folderId) return false;
      const cur = foldersOf(typeKey).find((f) => f.id === folderId);
      if (!cur) return false;
      const count = cur.items.length;
      const tip = count
        ? `解散文件夹「${cur.name}」？\n文件夹会被移除，里面的 ${count} 个立绘/素材引用全部保留在当前分类根目录。`
        : `解散空文件夹「${cur.name}」？`;
      if (!await mw.native.confirm(tip, '解散文件夹')) return false;
      const map = getMap();
      map[typeKey] = (map[typeKey] || []).filter((f) => f.id !== folderId);
      if (!map[typeKey].length) delete map[typeKey];
      commitMap(map, '解散文件夹');
      if (ensureOpenState()[typeKey] === folderId) delete ensureOpenState()[typeKey];
      if (S.selFolder === folderId) S.selFolder = null;
      render();
      mw.toast(count ? `已解散「${cur.name}」，保留了 ${count} 项引用` : `已解散「${cur.name}」`, 'ok', 1800);
      return true;
    }

    async function deleteFolder(typeKey, folderId) {
      if (!mw.S.doc || !typeKey || !folderId) return false;
      const cur = foldersOf(typeKey).find((f) => f.id === folderId);
      if (!cur) return false;
      const items = cur.items.slice();
      const msg = items.length
        ? `删除文件夹「${cur.name}」及其中的 ${items.length} 个素材引用？\n这将直接移除工程里的这些素材定义（不会删除磁盘上的原始图片文件）。引用它们的剧本行不会自动改写，可 Ctrl+Z 撤销。`
        : `删除空文件夹「${cur.name}」？`;
      if (!await mw.native.confirm(msg, '删除文件夹')) return false;
      const doc = mw.S.doc;
      if (!doc) return false;
      if (mw.mark) mw.mark('删除文件夹');
      const removeSet = new Set(items);
      if (removeSet.size) {
        const lines = String(doc.media || '').split(/\r?\n/);
        doc.media = lines.filter((line) => {
          const m = line.match(/^([^=]+?)\s*=/);
          return !(m && removeSet.has(m[1].trim()));
        }).join('\n');
      }
      const map = readFolders(doc.media);
      map[typeKey] = (map[typeKey] || []).filter((f) => f.id !== folderId);
      if (!map[typeKey].length) delete map[typeKey];
      doc.media = writeFolders(doc.media, map);
      if (S.sel && removeSet.has(S.sel.name)) S.sel = null;
      if (Array.isArray(S.multi)) S.multi = S.multi.filter((nm) => !removeSet.has(nm));
      if (ensureOpenState()[typeKey] === folderId) delete ensureOpenState()[typeKey];
      if (S.selFolder === folderId) S.selFolder = null;
      if (mw.S.ui) mw.S.ui.dirty = true;
      syncMedia();
      if (mw.compileNow) mw.compileNow();
      if (mw.emit) mw.emit('doc');
      render();
      mw.toast(
        items.length
          ? `已删除「${cur.name}」及其中 ${items.length} 项引用（原文件已保留）`
          : `已删除空文件夹「${cur.name}」`,
        'ok',
        2200,
      );
      return true;
    }

    function renameMember(oldName, newName) {
      const doc = mw.S.doc;
      if (!doc || !oldName || !newName || oldName === newName) return false;
      const map = readFolders(doc.media);
      let changed = false;
      for (const list of Object.values(map)) {
        for (const f of list) {
          f.items = f.items.map((nm) => {
            if (nm === oldName) {
              changed = true;
              return newName;
            }
            return nm;
          });
        }
      }
      if (!changed) return false;
      doc.media = writeFolders(doc.media, map);
      return true;
    }

    function folderCardHTML(folder, typeKey) {
      const aliveMap = new Map((S.media || []).map((m) => [m.name, m]));
      const thumbs = folder.items
        .map((nm) => aliveMap.get(nm))
        .filter(Boolean)
        .slice(0, 4);
      const collage = thumbs.length
        ? `<div class="en-folder-collage" data-count="${thumbs.length}">${thumbs.map((m) => {
          const src = m.args?.filepath || m.args?.image || '';
          const comp = spriteCompositeHTML(m, src, 'loading="lazy" onerror="this.style.display=\'none\'"');
          if (comp) return `<div class="en-folder-cell">${comp}</div>`;
          return `<div class="en-folder-cell en-folder-ph">${icon('user')}</div>`;
        }).join('')}</div>`
        : `<div class="en-folder-empty">${icon('folder')}<span>空文件夹</span></div>`;
      const sel = S.selFolder === folder.id ? 'sel' : '';
      return `<button type="button" class="en-card en-folder-card ${sel}" data-folder-card="${esc(folder.id)}" data-folder-type="${esc(typeKey)}" aria-pressed="${Boolean(sel)}" title="文件夹「${esc(folder.name)}」· ${folder.items.length} 项 · 双击打开 · 右键管理 · 可拖入立绘">
        <div class="head en-card-head en-folder-head">${icon('folder', 'en-folder-ico')}<span class="en-card-title">${esc(folder.name)}</span><small class="en-card-type">${folder.items.length} 项</small></div>
        <div class="body en-folder-body">${collage}</div>
      </button>`;
    }

    function folderCrumbHTML(typeKey, folder) {
      return `<div class="en-folder-crumb" data-folder-bar="${esc(folder.id)}">
        <button type="button" class="mini" data-folder-back="${esc(typeKey)}">${icon('chevron-left')}<span>返回全部</span></button>
        <span class="en-folder-crumb-name">${icon('folder')}<b>${esc(folder.name)}</b><span class="en-count">${folder.items.length}</span></span>
        <span class="en-folder-crumb-acts">
          <button type="button" class="mini" data-folder-act="rename" data-folder-id="${esc(folder.id)}">改名</button>
          <button type="button" class="mini" data-folder-act="dissolve" data-folder-id="${esc(folder.id)}" title="移除文件夹并保留里面的立绘引用">解散</button>
          <button type="button" class="mini en-danger-btn" data-folder-act="delete" data-folder-id="${esc(folder.id)}" title="删除文件夹及其中的立绘引用（不删磁盘原文件）">删除</button>
        </span>
      </div>`;
    }

    function openFolderMenu(e, typeKey, folderId) {
      const folder = foldersOf(typeKey).find((f) => f.id === folderId);
      if (!folder) return;
      S.selFolder = folderId;
      S.sel = null;
      S.multi = [];
      render();
      mw.showContext(e.clientX, e.clientY, [
        { label: '打开文件夹', icon: 'folder', action: () => openFolder(typeKey, folderId) },
        { sep: true },
        { label: '重命名', icon: 'pencil-line', kbd: 'F2', action: () => void renameFolder(typeKey, folderId) },
        { label: '解散文件夹（保留立绘）', icon: 'boxes', action: () => void dissolveFolder(typeKey, folderId) },
        { sep: true },
        { label: `删除文件夹（含 ${folder.items.length} 项引用）`, icon: 'trash', danger: true, action: () => void deleteFolder(typeKey, folderId) },
      ]);
    }

    function moveSubmenuItems(typeKey, targetNames) {
      const list = foldersOf(typeKey);
      const owner = targetNames.length === 1 ? folderOf(typeKey, targetNames[0]) : null;
      const items = list.map((f) => ({
        label: f.name + ` (${f.items.length})`,
        icon: 'folder',
        checked: owner?.id === f.id,
        action: () => moveToFolder(typeKey, targetNames, f.id),
      }));
      if (items.length) items.push({ sep: true });
      items.push({
        label: '新建文件夹并移入…',
        icon: 'plus',
        action: () => void createFolder(typeKey, '', targetNames),
      });
      if (targetNames.some((nm) => folderOf(typeKey, nm))) {
        items.push({
          label: '移出文件夹',
          icon: 'chevron-left',
          action: () => removeFromFolder(typeKey, targetNames),
        });
      }
      return items;
    }

    function animGroupsFor(charName, currentAnim, animMedia) {
      const folders = foldersOf('Animation');
      const byName = new Map(animMedia.map((m) => [m.name, m]));
      const groupedNames = new Set();
      const groups = [];
      for (const f of folders) {
        const members = f.items.map((nm) => byName.get(nm)).filter(Boolean);
        if (!members.length) continue;
        members.forEach((m) => groupedNames.add(m.name));
        groups.push({
          id: f.id,
          name: f.name,
          members,
          isCharMatch: Boolean(charName) && f.name === charName,
          hasCurrent: members.some((m) => m.name === currentAnim),
        });
      }
      groups.sort((a, b) => {
        if (a.isCharMatch !== b.isCharMatch) return a.isCharMatch ? -1 : 1;
        if (a.hasCurrent !== b.hasCurrent) return a.hasCurrent ? -1 : 1;
        return 0;
      });
      const loose = animMedia.filter((m) => !groupedNames.has(m.name));
      return { groups, loose, hasFolders: groups.length > 0 };
    }

    function animSelectOptionsHTML(charName, currentAnim, animMedia) {
      const cur = currentAnim || 'NA';
      const { groups, loose, hasFolders } = animGroupsFor(charName, cur, animMedia);
      const opt = (m) => `<option value="${esc(m.name)}" ${m.name === cur ? 'selected' : ''}>${esc(m.name)}</option>`;
      const base = `<option value="NA" ${cur === 'NA' ? 'selected' : ''}>（无）</option>`;
      if (!hasFolders) {
        return base + animMedia.map(opt).join('');
      }
      const groupHtml = groups.map((g) => `<optgroup label="${esc(g.name)} (${g.members.length})">${g.members.map(opt).join('')}</optgroup>`).join('');
      const looseHtml = loose.length ? `<optgroup label="未分组 (${loose.length})">${loose.map(opt).join('')}</optgroup>` : '';
      return base + groupHtml + looseHtml;
    }

    function closeAnimPicker() {
      if (pickerCleanup) {
        pickerCleanup();
        pickerCleanup = null;
      }
      if (pickerEl) {
        pickerEl.remove();
        pickerEl = null;
      }
    }

    function openAnimPicker(anchorEl, opts = {}) {
      closeAnimPicker();
      const charName = opts.charName || '';
      const diff = opts.diff || 'default';
      const currentAnim = opts.currentAnim || 'NA';
      const animMedia = (S.media || []).filter((m) => m.type === 'Animation' || m.type === 'Sprite');
      const { groups, loose } = animGroupsFor(charName, currentAnim, animMedia);
      const expanded = new Set();
      groups.forEach((g) => {
        if (g.isCharMatch || g.hasCurrent || groups.length <= 2) expanded.add(g.id);
      });
      let query = '';
      let looseOpen = !groups.length || loose.some((m) => m.name === currentAnim);

      const host = document.createElement('div');
      host.className = 'en-anim-picker';
      host.setAttribute('role', 'dialog');
      host.setAttribute('aria-label', '选择立绘');
      host.innerHTML = `<div class="en-ap-head">
        <input class="en-ap-search" type="search" placeholder="搜索立绘名或文件夹…">
        <button type="button" class="mini" data-ap-pick="NA" title="清除当前立绘">（无）</button>
        <button type="button" class="en-ap-close" data-ap-close aria-label="关闭">${icon('close')}</button>
      </div>
      <div class="en-ap-body"></div>`;

      const body = host.querySelector('.en-ap-body');
      const search = host.querySelector('.en-ap-search');

      function tileHTML(m) {
        const src = m.args?.filepath || m.args?.image || '';
        const comp = spriteCompositeHTML(m, src, 'loading="lazy" onerror="this.style.display=\'none\'"');
        const img = comp || (displayImage(src) ? mw.imgAttrs(displayImage(src), '', 'loading="lazy" onerror="this.style.display=\'none\'"') : `<span class="en-ap-ph">${icon('user')}</span>`);
        const active = m.name === currentAnim ? 'active' : '';
        return `<button type="button" class="en-ap-tile ${active}" data-ap-pick="${esc(m.name)}" title="${esc(m.name)}">
          <span class="en-ap-thumb">${img}</span>
          <span class="en-ap-label">${esc(m.name)}</span>
        </button>`;
      }

      function renderBody() {
        const q = query.trim().toLowerCase();
        const sections = [];
        for (const g of groups) {
          const folderHit = q && g.name.toLowerCase().includes(q);
          const matched = q && !folderHit ? g.members.filter((m) => m.name.toLowerCase().includes(q)) : g.members;
          if (q && !folderHit && !matched.length) continue;
          const isOpen = q ? true : expanded.has(g.id);
          const tag = g.isCharMatch ? '<span class="en-ap-tag">本角色</span>' : '';
          sections.push(`<div class="en-ap-group" data-ap-grp="${esc(g.id)}">
            <button type="button" class="en-ap-ghead" data-ap-toggle="${esc(g.id)}" aria-expanded="${isOpen}">
              ${icon(isOpen ? 'chevron-down' : 'chevron-right', 'en-ap-chev')}${icon('folder', 'en-ap-fico')}
              <span class="en-ap-gname">${esc(g.name)}</span>${tag}<span class="en-ap-gcnt">${matched.length}</span>
            </button>
            ${isOpen ? `<div class="en-ap-grid">${matched.map(tileHTML).join('')}</div>` : ''}
          </div>`);
        }
        const looseMatched = q ? loose.filter((m) => m.name.toLowerCase().includes(q)) : loose;
        if (looseMatched.length) {
          const isOpen = q ? true : looseOpen;
          sections.push(`<div class="en-ap-group" data-ap-grp="__loose__">
            <button type="button" class="en-ap-ghead" data-ap-toggle="__loose__" aria-expanded="${isOpen}">
              ${icon(isOpen ? 'chevron-down' : 'chevron-right', 'en-ap-chev')}
              <span class="en-ap-gname">未分组</span><span class="en-ap-gcnt">${looseMatched.length}</span>
            </button>
            ${isOpen ? `<div class="en-ap-grid">${looseMatched.map(tileHTML).join('')}</div>` : ''}
          </div>`);
        }
        body.innerHTML = sections.length ? sections.join('') : '<div class="en-ap-empty">没有匹配的立绘</div>';
        body.querySelectorAll('[data-ap-toggle]').forEach((b) => {
          b.onclick = () => {
            const id = b.dataset.apToggle;
            if (id === '__loose__') looseOpen = !looseOpen;
            else if (expanded.has(id)) expanded.delete(id);
            else expanded.add(id);
            renderBody();
          };
        });
        body.querySelectorAll('[data-ap-pick]').forEach((b) => {
          b.onclick = () => {
            const picked = b.dataset.apPick;
            setCharMedia(charName, diff, 'Animation', picked);
            closeAnimPicker();
            render();
            mw.toast(picked === 'NA' ? '已清除立绘绑定' : `已设为立绘「${picked}」`, 'ok', 1400);
          };
        });
        mw.hydrateWildcardImgs?.(body);
      }

      function place() {
        const rect = anchorEl ? anchorEl.getBoundingClientRect() : { left: 40, right: 200, top: 80, bottom: 110 };
        const w = Math.min(440, window.innerWidth - 24);
        const desiredH = Math.min(460, window.innerHeight - 24);
        const left = Math.max(12, Math.min(rect.right - w, window.innerWidth - w - 12));
        const spaceBelow = window.innerHeight - rect.bottom - 16;
        const spaceAbove = rect.top - 16;
        const openBelow = spaceBelow >= desiredH || spaceBelow >= spaceAbove;
        const h = Math.max(220, Math.min(desiredH, openBelow ? spaceBelow : spaceAbove));
        const top = openBelow
          ? Math.max(12, rect.bottom + 6)
          : Math.max(12, rect.top - h - 6);
        host.style.width = w + 'px';
        host.style.maxHeight = h + 'px';
        host.style.left = left + 'px';
        host.style.top = top + 'px';
      }

      document.body.appendChild(host);
      pickerEl = host;
      renderBody();
      place();

      host.querySelector('[data-ap-close]').onclick = closeAnimPicker;
      host.querySelector('[data-ap-pick="NA"]').onclick = () => {
        setCharMedia(charName, diff, 'Animation', 'NA');
        closeAnimPicker();
        render();
        mw.toast('已清除立绘绑定', 'ok', 1400);
      };
      search.oninput = () => {
        query = search.value;
        renderBody();
      };
      const onDown = (ev) => {
        if (!host.contains(ev.target) && (!anchorEl || !anchorEl.contains(ev.target))) closeAnimPicker();
      };
      const onKey = (ev) => {
        if (ev.key === 'Escape' && !ev.isComposing) {
          ev.preventDefault();
          ev.stopPropagation();
          closeAnimPicker();
        }
      };
      const onResize = () => { if (pickerEl === host) place(); };
      document.addEventListener('pointerdown', onDown, true);
      document.addEventListener('keydown', onKey, true);
      window.addEventListener('resize', onResize);
      pickerCleanup = () => {
        document.removeEventListener('pointerdown', onDown, true);
        document.removeEventListener('keydown', onKey, true);
        window.removeEventListener('resize', onResize);
      };
      setTimeout(() => {
        if (host.isConnected && getRoot()) search.focus({ preventScroll: true });
      }, 0);
    }

    return {
      folderBaseName,
      readFolders,
      writeFolders,
      foldersOf,
      folderOf,
      currentFolder,
      openFolder,
      closeFolder,
      viewEntries,
      createFolder,
      groupIntoNamedFolder,
      moveToFolder,
      removeFromFolder,
      renameFolder,
      dissolveFolder,
      deleteFolder,
      renameMember,
      folderCardHTML,
      folderCrumbHTML,
      openFolderMenu,
      moveSubmenuItems,
      animSelectOptionsHTML,
      openAnimPicker,
      closeAnimPicker,
    };
  }

  MW.Features.EchoNormal.createMediaFolders = createMediaFolders;
})();
