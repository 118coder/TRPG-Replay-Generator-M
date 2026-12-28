/* Layer: feature
 * Responsibility: Persistent local recovery points (IndexedDB), safe restore / open-as-copy actions and history-panel rendering.
 * Depends on: MW.S / api / Dialogs / native.confirm / EditWorkspace.pack+restore, MW.RecoveryDomain.
 * Exposes: MW.Recovery = { checkpoint, captureCurrent, scheduleDraft, list, get, restore, remove, clear, exportPackage, importPackageText, importPackageFile, backupStoredProject, clearAll, openAll, renderInto, renderDiskBackups, currentKey, currentContext }.
 */
(function (MW) {
  'use strict';
  const D = MW.RecoveryDomain;
  if (!D) return;
  const DB_NAME = 'mw-recovery';
  const DB_VERSION = 1;
  const STORE = 'snapshots';
  let dbPromise = null;
  let dbBroken = false;
  let draftTimer = 0;
  let draftDeferredAt = 0;
  let lastWarnText = '';
  let lastWarnAt = 0;
  let persistAsked = false;
  const lastAutoAt = new Map();

  const $ = (sel, root = document) => root.querySelector(sel);
  const esc = (v) => String(v == null ? '' : v).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const clone = (v) => (typeof structuredClone === 'function' ? structuredClone(v) : JSON.parse(JSON.stringify(v)));

  function warn(message) {
    const text = String(message || '');
    const now = Date.now();
    if (text === lastWarnText && now - lastWarnAt < 30000) return;
    lastWarnText = text; lastWarnAt = now;
    console.warn('[recovery]', text);
    try { MW.toast?.(text, 'warn', 4200); } catch (_) {}
  }

  function requestResult(req) {
    return new Promise((resolve, reject) => {
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error || new Error('本机数据库请求失败'));
    });
  }

  function transactionDone(tx) {
    return new Promise((resolve, reject) => {
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error || new Error('本机数据库事务失败'));
      tx.onabort = () => reject(tx.error || new Error('本机数据库事务已中止'));
    });
  }

  function openDB() {
    if (dbBroken || typeof window.indexedDB === 'undefined') {
      return Promise.reject(new Error('当前窗口不能使用本机恢复点存储'));
    }
    if (dbPromise) return dbPromise;
    dbPromise = new Promise((resolve, reject) => {
      let req;
      try { req = window.indexedDB.open(DB_NAME, DB_VERSION); }
      catch (e) { dbBroken = true; dbPromise = null; reject(e); return; }
      req.onupgradeneeded = () => {
        const db = req.result;
        const store = db.objectStoreNames.contains(STORE)
          ? req.transaction.objectStore(STORE)
          : db.createObjectStore(STORE, { keyPath: 'id' });
        if (!store.indexNames.contains('by_key')) store.createIndex('by_key', 'key', { unique: false });
        if (!store.indexNames.contains('by_at')) store.createIndex('by_at', 'at', { unique: false });
      };
      req.onsuccess = () => {
        const db = req.result;
        db.onversionchange = () => { try { db.close(); } catch (_) {} dbPromise = null; };
        if (!persistAsked && navigator.storage?.persist) {
          persistAsked = true;
          navigator.storage.persist().catch(() => {});
        }
        resolve(db);
      };
      req.onerror = () => { dbBroken = true; dbPromise = null; reject(req.error || new Error('打不开本机恢复点存储')); };
      req.onblocked = () => { dbPromise = null; reject(new Error('本机恢复点存储正被其他窗口占用，请稍后再试')); };
    });
    return dbPromise;
  }

  async function dbGet(db, id) {
    return new Promise((resolve, reject) => {
      let tx;
      try { tx = db.transaction(STORE, 'readonly'); } catch (e) { reject(e); return; }
      const req = tx.objectStore(STORE).get(id);
      requestResult(req).then((row) => resolve(row || null), reject);
    });
  }

  function slimRecord(row) {
    const doc = row.doc || {};
    return {
      id: row.id, schema: Number(row.schema) || 1, key: row.key,
      title: String(row.title || doc.meta?.name || '未命名工程'),
      episode: String(row.episode || ''), at: Number(row.at), kind: row.kind || 'auto',
      fingerprint: String(row.fingerprint || ''), size: Number(row.size) || 0,
      lines: Number(row.lines) || D.lineCount(doc.rgl || ''), time: Number(row.time) || 0,
      sourcePath: String(row.sourcePath || ''), capturedAt: Number(row.capturedAt) || 0,
      originalKind: String(row.originalKind || ''), importedAt: Number(row.importedAt) || 0,
    };
  }

  // Cursor scan retains only lists in memory. Full documents are loaded one at a time,
  // so opening the all-project recovery list does not materialise every snapshot at once.
  async function dbScan(db, key) {
    return new Promise((resolve, reject) => {
      let tx;
      try { tx = db.transaction(STORE, 'readonly'); } catch (e) { reject(e); return; }
      const store = tx.objectStore(STORE);
      const source = key == null ? store : store.index('by_key');
      const range = key == null ? null : window.IDBKeyRange.only(key);
      const req = source.openCursor(range);
      const good = [], bad = [];
      req.onsuccess = () => {
        const cur = req.result;
        if (!cur) { resolve({ good, bad }); return; }
        const row = cur.value;
        if (D.validRecord(row)) good.push(slimRecord(row));
        else if (row && typeof row.id === 'string') bad.push(row.id);
        cur.continue();
      };
      req.onerror = () => reject(req.error || new Error('读取恢复点失败'));
    });
  }

  async function dbPut(db, record) {
    const tx = db.transaction(STORE, 'readwrite');
    tx.objectStore(STORE).put(record);
    await transactionDone(tx);
  }

  async function dbDelete(db, ids) {
    const list = [...new Set((ids || []).filter(Boolean))];
    if (!list.length) return;
    const tx = db.transaction(STORE, 'readwrite');
    const store = tx.objectStore(STORE);
    for (const id of list) store.delete(id);
    await transactionDone(tx);
  }

  function sortRows(rows) {
    return rows.sort((a, b) => b.at - a.at || String(b.id).localeCompare(String(a.id)));
  }

  async function list(key) {
    const db = await openDB();
    const scan = await dbScan(db, key == null ? null : key);
    if (scan.bad.length) dbDelete(db, scan.bad).catch(() => {});
    return sortRows(scan.good);
  }

  async function get(id) {
    if (!id) return null;
    const db = await openDB();
    const row = await dbGet(db, id);
    if (!D.validRecord(row)) {
      if (row) dbDelete(db, [id]).catch(() => {});
      return null;
    }
    return row;
  }

  function context(doc) {
    const s = MW.S || {};
    const d = doc || s.doc;
    if (!D.validDoc(d)) return null;
    const source = s.source || null;
    const episode = String(source?.episode || (MW.currentEpisode ? MW.currentEpisode() : '') || s.localBundle?.episode || '').trim();
    const title = String(d.meta?.name || s.localBundle?.name || '未命名工程').trim();
    return { doc: d, title, episode, source };
  }

  function projectKey(values) {
    return D.projectKey(values || {});
  }

  function currentKey() {
    const ctx = context();
    return ctx ? projectKey({ title: ctx.title, source: ctx.source, episode: ctx.episode }) : '';
  }

  // The packed form carries independent timeline / battle-library data that lives outside
  // doc.rgl in EditWorkspace's WeakMap, so snapshots must store this encoded document.
  function packedDoc(raw, nameOverride) {
    if (!D.validDoc(raw)) return null;
    let doc;
    try {
      if (raw === MW.S?.doc && MW.EditWorkspace?.pack) doc = MW.EditWorkspace.pack(raw);
      else doc = clone(raw);
    } catch (e) {
      warn('当前内容暂时无法生成安全快照：' + (e?.message || e));
      return null;
    }
    if (!D.validDoc(doc)) return null;
    if (nameOverride && doc.meta?.name !== nameOverride) {
      doc = { ...doc, meta: { ...doc.meta, name: String(nameOverride) } };
    }
    return doc;
  }

  async function checkpoint(opts = {}) {
    try {
      const source = opts.source || null;
      const raw = opts.doc || MW.S?.doc;
      if (!D.validDoc(raw)) return { ok: false, reason: 'invalid-doc' };
      const title = String(opts.title || raw.meta?.name || '未命名工程').trim() || '未命名工程';
      const episode = String(opts.episode || source?.episode || '').trim();
      const key = opts.key || projectKey({ title, source, episode });
      if (!key || key === 'local:\n') return { ok: false, reason: 'invalid-key' };
      const kind = opts.kind || 'auto';
      const force = !!opts.force;
      const now = Number.isFinite(opts.at) ? Number(opts.at) : Date.now();
      const cooldown = Number.isFinite(opts.cooldownMs) ? Number(opts.cooldownMs) : (kind === 'draft' ? 10000 : 45000);
      const cooldownKey = kind === 'draft' ? key + '#draft' : key;
      if (!force && kind !== 'manual' && now - (lastAutoAt.get(cooldownKey) || 0) < cooldown) {
        return { ok: true, saved: false, skipped: 'cooldown' };
      }
      const doc = opts.packed ? raw : packedDoc(raw, opts.nameOverride || '');
      if (!D.validDoc(doc)) return { ok: false, reason: 'pack-failed' };
      const text = JSON.stringify(doc);
      const size = D.utf8Length(text);
      if (size > D.LIMITS.maxSnapshotBytes) {
        warn('这次内容超过 12 MB，未写入本机恢复点；请及时手动保存或拆分剧集');
        return { ok: false, reason: 'too-large', size };
      }
      const fp = D.fingerprint(text);
      const db = await openDB();
      const scanKey = await dbScan(db, key);
      const newest = sortRows(scanKey.good)[0];
      if (newest && newest.fingerprint === fp) {
        lastAutoAt.set(cooldownKey, now);
        if (force && newest.kind !== kind) {
          const full = await dbGet(db, newest.id);
          if (D.validRecord(full)) {
            full.kind = kind;
            full.at = now;
            await dbPut(db, full);
            newest.kind = kind; newest.at = now;
          }
        }
        return { ok: true, saved: false, duplicate: true, record: newest };
      }
      const record = {
        id: now.toString(36) + '-' + Math.random().toString(36).slice(2, 10),
        schema: 1, key, title: title.slice(0, 180), episode: episode.slice(0, 160),
        at: now, kind, fingerprint: fp, size, lines: D.lineCount(doc.rgl),
        time: Math.max(0, Number(opts.time) || 0),
        sourcePath: String(source?.path || '').slice(0, 2048),
        doc: JSON.parse(text),
      };
      await dbPut(db, record);
      lastAutoAt.set(cooldownKey, now);
      const scanAll = await dbScan(db, null);
      const plan = D.retentionPlan(scanAll.good);
      const drop = [...new Set([...scanAll.bad, ...plan.remove])];
      if (drop.length) await dbDelete(db, drop);
      return { ok: true, saved: true, record: slimRecord(record), pruned: plan.remove.length };
    } catch (e) {
      warn('本机恢复点暂时不可用：' + (e?.message || e));
      return { ok: false, reason: 'error', error: String(e?.message || e) };
    }
  }

  async function captureCurrent(opts = {}) {
    const s = MW.S || {};
    if (!s.doc || s.ui?.previewDoc || MW.Atelier?.practicing) return { ok: true, saved: false, skipped: 'no-doc' };
    const ctx = context();
    if (!ctx) return { ok: false, reason: 'invalid-doc' };
    return checkpoint({
      doc: ctx.doc, title: opts.title || ctx.title, source: ctx.source, episode: ctx.episode,
      time: s.time, kind: opts.kind || 'draft', force: !!opts.force, key: opts.key,
    });
  }

  function scheduleDraft(delay = 12000) {
    const s = MW.S || {};
    if (!s.doc || s.ui?.previewDoc || MW.Atelier?.practicing) return;
    const now = Date.now();
    if (!draftDeferredAt) draftDeferredAt = now;
    // Quiet edits wait 12s; continuous typing still gets a snapshot within 30s max.
    const wait = Math.max(200, Math.min(Math.max(1500, Number(delay) || 12000), 30000 - (now - draftDeferredAt)));
    clearTimeout(draftTimer);
    draftTimer = setTimeout(() => {
      draftTimer = 0; draftDeferredAt = 0;
      const cur = MW.S || {};
      if (!cur.doc || !cur.ui?.dirty || cur.ui?.previewDoc || MW.Atelier?.practicing) return;
      captureCurrent({ kind: 'draft', force: false }).catch(() => {});
    }, wait);
  }

  async function remove(id) {
    if (!id) return;
    const db = await openDB();
    await dbDelete(db, [id]);
  }

  async function clear(key) {
    const db = await openDB();
    const scan = await dbScan(db, key == null ? null : key);
    const ids = [...scan.good.map((row) => row.id), ...scan.bad];
    await dbDelete(db, ids);
    return { removed: ids.length };
  }

  async function exportPackage(id, opts = {}) {
    const record = await get(id);
    if (!D.validRecord(record)) throw new Error('恢复点不存在、已损坏或已被删除');
    const pkg = D.makePackage(record, {
      appVersion: MW.PRODUCT_VERSION || '',
      exportedAt: Number.isFinite(Number(opts.exportedAt)) ? Number(opts.exportedAt) : Date.now(),
    });
    const text = JSON.stringify(pkg, null, 2);
    if (D.utf8Length(text) > D.LIMITS.maxPackageBytes) throw new Error('恢复包超过 16 MB，无法导出');
    const filename = D.packageName(record.title, record.episode, Number(record.capturedAt) || record.at);
    if (opts.download !== false) {
      if (!MW.Dialogs?.download) throw new Error('下载组件尚未准备好');
      MW.Dialogs.download(filename, text, 'application/json;charset=utf-8');
    }
    return { filename, text, package: pkg };
  }

  async function importPackageText(input, opts = {}) {
    const text = typeof input === 'string' ? input : JSON.stringify(input);
    if (D.utf8Length(text) > D.LIMITS.maxPackageBytes) throw new Error('恢复包超过 16 MB，无法导入');
    const pkg = D.parsePackage(text);
    const snap = pkg.snapshot;
    const docText = JSON.stringify(snap.doc);
    const size = D.utf8Length(docText);
    if (size > D.LIMITS.maxSnapshotBytes) throw new Error('恢复包里的工程超过 12 MB，未导入；请拆分剧集或改用完整工程打包');
    const fp = D.fingerprint(docText);
    const key = 'imported:' + D.fingerprint([snap.title, snap.episode, snap.at, snap.kind, fp].join('|'));
    const now = Number.isFinite(Number(opts.at)) ? Number(opts.at) : Date.now();
    const db = await openDB();
    const scanKey = await dbScan(db, key);
    const newest = sortRows(scanKey.good)[0];
    if (newest && newest.fingerprint === fp) {
      const full = await dbGet(db, newest.id);
      if (D.validRecord(full)) {
        full.at = now; full.kind = 'imported';
        full.capturedAt = snap.at || full.capturedAt || now;
        full.originalKind = snap.kind || full.originalKind || 'manual';
        full.importedAt = now;
        await dbPut(db, full);
        return { ok: true, duplicate: true, record: slimRecord(full), package: pkg };
      }
    }
    const record = {
      id: now.toString(36) + '-' + Math.random().toString(36).slice(2, 10),
      schema: 1, key, title: snap.title, episode: snap.episode, at: now,
      capturedAt: snap.at || 0, originalKind: snap.kind || 'manual', kind: 'imported',
      fingerprint: fp, size, lines: D.lineCount(snap.doc.rgl), time: snap.time || 0,
      sourcePath: '', exportVersion: pkg.version, importedAt: now, doc: snap.doc,
    };
    await dbPut(db, record);
    let pruned = 0;
    try {
      const scanAll = await dbScan(db, null);
      const plan = D.retentionPlan(scanAll.good);
      const drop = [...new Set([...scanAll.bad, ...plan.remove])];
      if (drop.length) await dbDelete(db, drop);
      pruned = plan.remove.length;
    } catch (_) { /* 已导入成功，回收旧快照失败不反悔这次导入 */ }
    return { ok: true, duplicate: false, record: slimRecord(record), package: pkg, pruned };
  }

  async function importPackageFile(file, opts = {}) {
    if (!file) throw new Error('请选择一个 .mwrecovery 恢复包');
    if (Number(file.size) > D.LIMITS.maxPackageBytes) throw new Error('恢复包超过 16 MB，无法导入');
    const text = typeof file.text === 'function' ? await file.text() : await new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result || ''));
      reader.onerror = () => reject(reader.error || new Error('读取恢复包失败'));
      reader.readAsText(file, 'utf-8');
    });
    return importPackageText(text, opts);
  }

  // Before deleting or overwriting an existing local project, read the stored copy without
  // switching the server's active project, then keep every episode as a guarded recovery point.
  async function backupStoredProject(name, kind = 'before-delete', opts = {}) {
    const target = String(name || '').trim();
    if (!target) return { ok: false, count: 0, failed: [{ episode: '', error: '缺少工程名' }], docs: [] };
    if (!MW.api?.load) return { ok: false, count: 0, failed: [{ episode: '', error: '读取接口尚未准备好' }], docs: [] };
    let root;
    try { root = await MW.api.load(target, '', true); }
    catch (e) { return { ok: false, count: 0, failed: [{ episode: '', error: String(e?.message || e) }], docs: [] }; }
    if (!D.validDoc(root?.doc)) {
      return { ok: false, count: 0, failed: [{ episode: '', error: '工程内容为空或无法读取' }], docs: [] };
    }
    const listed = Array.isArray(root.episodes) && root.episodes.length ? root.episodes : [String(root.episode || '')];
    const episodes = [...new Set(listed.map((ep) => String(ep || '')))];
    const docs = [], failed = [];
    for (const ep of episodes) {
      try {
        let doc, episode = ep;
        if (!ep) doc = root.doc;
        else if (root.episode && ep === String(root.episode)) doc = root.doc;
        else {
          const one = await MW.api.load(target, ep, true);
          doc = one?.doc;
        }
        if (!D.validDoc(doc)) throw new Error('工程内容为空或无法读取');
        const title = String(doc.meta?.name || opts.title || target);
        const logical = D.projectKey({ title, source: null, episode });
        const key = 'guarded:' + D.fingerprint([target, kind, logical].join('|'));
        const r = await checkpoint({
          doc, title, nameOverride: title, source: null, episode,
          time: 0, kind, force: true, key,
        });
        if (!r?.ok) throw new Error(r?.reason === 'too-large' ? '工程超过 12 MB，未写恢复点' : (r?.error || '恢复点写入失败'));
        docs.push({ episode, title, id: r.record?.id || '', duplicate: !!r.duplicate });
      } catch (e) { failed.push({ episode: ep, error: String(e?.message || e) }); }
    }
    return { ok: failed.length === 0 && docs.length > 0, count: docs.length, failed, docs };
  }

  async function restore(record, opts = {}) {
    if (record && !record.doc && record.id) record = await get(record.id);
    if (!D.validRecord(record)) throw new Error('恢复点内容不完整，无法恢复');
    const copy = !!opts.copy;
    const s = MW.S || {};
    const insideCurrent = !copy && !!s.doc && currentKey() === record.key;
    const unpack = () => {
      const raw = clone(record.doc);
      let doc = raw;
      try { if (MW.EditWorkspace?.restore) doc = MW.EditWorkspace.restore(raw); } catch (_) {}
      if (!D.validDoc(doc)) throw new Error('恢复点里的工程内容不完整');
      const packedWorkspace = String(doc.meta?.describe || '').includes('\n[mw-edit-workspace-v1]\n');
      if (packedWorkspace && MW.EditWorkspace?.state && !MW.EditWorkspace.state(raw)) {
        throw new Error('恢复点里的自由编排数据已损坏，已停止恢复；请尝试其他恢复点');
      }
      return { raw, doc };
    };

    if (insideCurrent) {
      const safety = await captureCurrent({ kind: 'before-restore', force: true });
      if (safety && safety.ok === false) {
        const why = safety.reason === 'too-large' ? '当前内容太大' : (safety.error || '本机存储暂不可用');
        const go = await MW.native.confirm('当前版本没能先存成恢复点（' + why + '）。仍然继续恢复吗？', '恢复前提醒');
        if (!go) return { cancelled: true };
      }
      const { raw, doc } = unpack();
      const prevBundle = s.localBundle || null;
      const prevSource = s.source || null;
      const episode = prevSource?.episode || prevBundle?.episode || record.episode || '';
      const episodes = [...(s.episodes || prevSource?.episodes || prevBundle?.episodes || [])];
      const name = prevBundle?.name || doc.meta?.name || record.title || '未命名工程';
      const out = await MW.replaceProject(async () => ({
        doc: raw, bundle: !!prevBundle, episodes, episode, name,
        path: prevBundle?.path || s.mediaSource || '',
        mediaSource: prevBundle?.path || s.mediaSource || '',
        summary: null, diagnostics: null, kind: 'emprojects',
      }), { dirty: true, keepSource: true, focus: false });
      if (!out) throw new Error('未能切回所选恢复点');
      MW.toast('已切回所选恢复点；恢复前的版本已自动留成新恢复点，当前内容尚未写入磁盘。', 'ok', 5400);
      return { copy: false };
    }

    if (s.doc && !(await MW.confirmReplace())) return { cancelled: true };
    const { raw } = unpack();
    const name = D.copyName(record.title || raw.meta?.name || '未命名工程', record.at || Date.now());
    raw.meta = { ...(raw.meta || {}), name };
    const out = await MW.replaceProject(async () => ({
      doc: raw, episodes: [], bundle: false, summary: null, diagnostics: null, kind: 'emprojects',
    }), { dirty: true, focus: false });
    if (!out) throw new Error('未能打开恢复副本');
    MW.toast('已作为「' + name + '」打开恢复副本；保存前不会覆盖任何原工程。', 'ok', 5400);
    return { copy: true, name };
  }

  function rowHTML(row, inPlace, now) {
    const title = row.title || '未命名工程';
    const episode = row.episode ? `<span class="rec-episode">${esc(row.episode)}</span>` : '';
    const lines = Number(row.lines) || 0;
    const imported = row.kind === 'imported';
    const when = imported && row.capturedAt ? '原快照 ' + D.formatDate(row.capturedAt, now) : D.formatDate(row.at, now);
    const kindTitle = imported && row.originalKind ? ` title="${esc('导入恢复包 · 原类型：' + D.kindLabel(row.originalKind))}"` : '';
    return `<div class="rec-row${imported ? ' imported' : ''}" data-rec-id="${esc(row.id)}" data-rec-key="${esc(row.key)}">
      <div class="rec-icon"><svg><use href="${imported ? '#i-import' : '#i-clock'}"/></svg></div>
      <div class="rec-main">
        <div class="rec-title"><strong>${esc(title)}</strong>${episode}<span class="rec-kind"${kindTitle}>${esc(D.kindLabel(row.kind))}</span></div>
        <div class="rec-meta"><span title="${esc(D.formatDate(row.at, now))}">${esc(D.formatAge(row.at, now))}</span><span>${esc(when)}</span><span>${esc(lines)} 行</span><span>${esc(D.formatBytes(row.size))}</span></div>
      </div>
      <div class="rec-actions">
        <button type="button" class="btn small ghost rec-restore" data-rec-action="restore">${inPlace ? '恢复到这个版本' : '作为副本打开'}</button>
        <button type="button" class="icon-btn rec-export" data-rec-action="export" aria-label="导出恢复包" title="导出恢复包 (.mwrecovery)"><svg><use href="#i-save"/></svg></button>
        <button type="button" class="icon-btn rec-delete" data-rec-action="delete" aria-label="删除此恢复点" title="删除此恢复点"><svg><use href="#i-trash"/></svg></button>
      </div>
    </div>`;
  }

  async function renderInto(container, opts = {}) {
    if (!container) return { rows: 0 };
    const allMode = !!opts.all;
    const key = allMode ? null : (opts.key || currentKey());
    container.innerHTML = '<div class="rec-loading"><span class="rec-spin"></span>正在读取恢复点…</div>';
    let rows = [];
    try { rows = await list(key); }
    catch (e) {
      container.innerHTML = `<div class="empty rec-empty"><strong>本机恢复点暂时打不开</strong>${esc(e?.message || e)}。工程和素材不受影响。</div>`;
      opts.onChanged?.(0, 0);
      return { rows: 0, error: e };
    }
    const now = Date.now();
    const totalBytes = rows.reduce((sum, row) => sum + (Number(row.size) || 0), 0);
    const inPlace = !allMode && !!MW.S?.doc && currentKey() === key;
    let body = '';
    if (!rows.length) {
      body = `<div class="empty rec-empty"><strong>还没有自动恢复点</strong>${allMode ? '保存工程或继续编辑后，摸工坊会在这里留住最近版本。' : '这个工程保存或继续编辑后，会自动留下最近版本。'}</div>`;
    } else if (allMode) {
      const groups = new Map();
      for (const row of rows) {
        if (!groups.has(row.key)) groups.set(row.key, []);
        groups.get(row.key).push(row);
      }
      body = [...groups.values()].map((group) => {
        const first = group[0];
        const title = first.title || '未命名工程';
        return `<section class="rec-group" aria-label="${esc(title)}">
          <header class="rec-group-head"><strong>${esc(title)}</strong><span>${group.length} 个 · 最近 ${esc(D.formatAge(group[0].at, now))}</span></header>
          ${group.map((row) => rowHTML(row, false, now)).join('')}
        </section>`;
      }).join('');
    } else {
      body = rows.map((row) => rowHTML(row, inPlace, now)).join('');
    }
    container.innerHTML = `<div class="rec-summary"><span><b>${rows.length}</b> 个恢复点 · 占用 ${esc(D.formatBytes(totalBytes))}</span><span class="rec-local-note">只保存在这台电脑，不会上传</span></div>
      <div class="rec-list">${body}</div>`;
    container.onclick = async (ev) => {
      const btn = ev.target.closest('[data-rec-action]');
      const line = btn?.closest('[data-rec-id]');
      if (!btn || !line) return;
      const id = line.dataset.recId;
      const action = btn.dataset.recAction;
      const row = rows.find((item) => item.id === id);
      if (!row) return;
      if (action === 'export') {
        btn.disabled = true;
        try {
          const out = await exportPackage(id);
          if (!MW.native?.isNative?.()) MW.toast('已导出恢复包：' + out.filename, 'ok', 3600);
        } catch (e) { MW.toast('导出失败：' + (e?.message || e), 'err'); }
        finally { btn.disabled = false; }
        return;
      }
      if (action === 'delete') {
        if (!await MW.native.confirm('删除这个恢复点？工程本身不会被删除，但删除后不能再从这里找回。', '删除恢复点')) return;
        try { await remove(id); await renderInto(container, opts); } catch (e) { MW.toast('删除失败：' + (e?.message || e), 'err'); }
        return;
      }
      if (action === 'restore') {
        const when = D.formatDate(row.at, Date.now());
        const msg = inPlace
          ? '将切换到 ' + when + ' 的「' + (row.title || '未命名工程') + '」。\n\n当前版本会先自动留成一个恢复点，再切换；所选版本在你再次保存前不会写入磁盘。'
          : '把 ' + when + ' 的「' + (row.title || '未命名工程') + '」作为一个新副本打开。\n\n不会覆盖原工程；打开后需要按 Ctrl+S 才会保存为本地工程。';
        if (!await MW.native.confirm(msg, inPlace ? '恢复这个版本' : '打开恢复副本')) return;
        btn.disabled = true;
        try {
          const result = await restore(row, { copy: !inPlace });
          if (result && !result.cancelled) opts.onDone?.();
        } catch (e) {
          MW.toast('恢复失败：' + (e?.message || e), 'err');
        } finally { btn.disabled = false; }
      }
    };
    opts.onChanged?.(rows.length, totalBytes);
    return { rows: rows.length, bytes: totalBytes };
  }

  async function renderDiskBackups(container, opts = {}) {
    if (!container) return { rows: 0 };
    container.innerHTML = '<div class="rec-loading"><span class="rec-spin"></span>正在读取磁盘备份…</div>';
    if (!MW.api?.projectBackups) {
      container.innerHTML = '<div class="empty rec-empty"><strong>当前接口不支持磁盘备份</strong>本机恢复点仍可正常使用。</div>';
      return { rows: 0, unsupported: true };
    }
    let projects = [];
    try { projects = (await MW.api.projects()).projects || []; }
    catch (e) {
      container.innerHTML = '<div class="empty rec-empty"><strong>读取工程列表失败</strong>' + esc(e?.message || e) + '</div>';
      return { rows: 0, error: e };
    }
    const local = projects.filter((p) => p && p.format === 'emprojects' && p.name);
    let unsupported = false;
    const groups = await Promise.all(local.map(async (p) => {
      try { const r = await MW.api.projectBackups(p.name); return { p, backups: r.backups || [] }; }
      catch (e) { if (Number(e?.status) === 404) unsupported = true; return { p, backups: [] }; }
    }));
    if (unsupported) {
      container.innerHTML = '<div class="empty rec-empty"><strong>当前运行的内核还没有磁盘备份接口</strong>更新到包含第 113 轮服务端的版本后，这里会列出自动留存的服务端旧版本；本机恢复点不受影响。</div>';
      opts.onChanged?.(0, 0);
      return { rows: 0, unsupported: true };
    }
    const now = Date.now();
    const withRows = groups.filter((g) => g.backups.length).sort((a, b) => (b.backups[0]?.created || 0) - (a.backups[0]?.created || 0));
    const rows = withRows.flatMap((g) => g.backups.map((b) => ({ ...b, projectName: g.p.name, title: g.p.title || g.p.name })));
    const totalBytes = rows.reduce((sum, b) => sum + (Number(b.bytes) || 0), 0);
    let body = '';
    if (!rows.length) {
      body = '<div class="empty rec-empty"><strong>还没有服务端磁盘备份</strong>每个工程第二次覆盖保存前，会自动在 projects/.moworkshop-backups 留一份旧版；再保存一次后回来就能看到。</div>';
    } else {
      body = withRows.map((g) => {
        const title = g.p.title || g.p.name;
        return `<section class="rec-group" aria-label="${esc(title)} 磁盘备份">
          <header class="rec-group-head"><strong>${esc(title)}</strong><span>${g.backups.length} 个 · 最近 ${esc(D.formatAge((g.backups[0]?.created || 0) * 1000, now))}</span></header>
          ${g.backups.map((b) => {
            const at = (Number(b.created) || 0) * 1000;
            return `<div class="rec-row disk-backup" data-disk-id="${esc(b.id)}" data-disk-project="${esc(g.p.name)}">
              <div class="rec-icon"><svg><use href="#i-save"/></svg></div>
              <div class="rec-main"><div class="rec-title"><strong>${esc(title)}</strong><span class="rec-episode">磁盘备份</span><span class="rec-kind">服务端留存</span></div>
                <div class="rec-meta"><span title="${esc(D.formatDate(at, now))}">${esc(D.formatAge(at, now))}</span><span>${esc(D.formatDate(at, now))}</span><span>${esc(D.formatBytes(b.bytes))}</span></div></div>
              <div class="rec-actions"><button type="button" class="btn small ghost rec-restore" data-disk-action="restore">打开为副本</button></div></div>`;
          }).join('')}
        </section>`;
      }).join('');
    }
    container.innerHTML = `<div class="rec-summary"><span><b>${rows.length}</b> 个磁盘备份 · 占用 ${esc(D.formatBytes(totalBytes))}</span><span class="rec-local-note">来自 projects/.moworkshop-backups · 只读恢复</span></div><div class="rec-list">${body}</div>`;
    container.onclick = async (ev) => {
      const btn = ev.target.closest('[data-disk-action="restore"]');
      const line = btn?.closest('[data-disk-id]');
      if (!btn || !line) return;
      btn.disabled = true;
      const oldText = btn.textContent;
      btn.textContent = '恢复中…';
      try {
        const r = await MW.api.projectRestoreBackup(line.dataset.diskProject, line.dataset.diskId, '');
        opts.onRestore?.(r);
      } catch (e) {
        MW.toast('恢复磁盘备份失败：' + (e?.message || e), 'err', 6200);
        btn.disabled = false; btn.textContent = oldText;
      }
    };
    opts.onChanged?.(rows.length, totalBytes);
    return { rows: rows.length, bytes: totalBytes };
  }

  function openAll() {
    if (!MW.Dialogs?.open) { MW.toast?.('恢复点界面尚未准备好', 'warn'); return; }
    MW.Dialogs.open({
      title: '恢复点', eyebrow: 'Recovery', size: 'wide',
      sub: '本机恢复点可导出 .mwrecovery；「磁盘备份」来自 projects/.moworkshop-backups；「打开完整归档」可直接导入含素材 ZIP。所有恢复都先开副本，不覆盖原工程。',
      body: `<div class="seg recovery-source-tabs" id="recSourceTabs" role="tablist" aria-label="恢复点来源">
          <button type="button" class="active" role="tab" aria-selected="true" data-rec-source="local">本机恢复点</button>
          <button type="button" role="tab" aria-selected="false" data-rec-source="disk">磁盘备份</button>
        </div>
        <div id="recAllPanel" class="recovery-panel" data-rec-scope="all"><div class="rec-loading">正在读取恢复点…</div></div>
        <div id="recDiskPanel" class="recovery-panel" data-rec-scope="disk" hidden><div class="rec-loading">正在读取磁盘备份…</div></div>`,
      footer: '<button class="btn ghost" id="recImportBtn" type="button">导入恢复包</button><input type="file" id="recImportFile" accept=".mwrecovery,.json,application/json" hidden><button class="btn ghost" id="recArchiveBtn" type="button" title="打开由「工程打包（含素材）」生成的 ZIP，自动生成新副本">打开完整归档</button><input type="file" id="recArchiveFile" accept=".zip,application/zip" hidden><button class="btn ghost danger" id="recClearAll" disabled>清空全部恢复点</button><div class="right"><button class="btn primary" data-close="1">关闭</button></div>',
      mount(box) {
        const panel = box.querySelector('#recAllPanel');
        const diskPanel = box.querySelector('#recDiskPanel');
        const tabs = [...box.querySelectorAll('[data-rec-source]')];
        const clearBtn = box.querySelector('#recClearAll');
        const importBtn = box.querySelector('#recImportBtn');
        const importFile = box.querySelector('#recImportFile');
        const archiveBtn = box.querySelector('#recArchiveBtn');
        const archiveFile = box.querySelector('#recArchiveFile');
        let diskLoaded = false;
        const drawDisk = () => renderDiskBackups(diskPanel, {
          onRestore: async (r) => {
            MW.Dialogs.close();
            const before = MW.S.doc;
            await MW.loadProject(r.name);
            if (!MW.S.doc || MW.S.doc === before) return;
            if (MW.S.doc.meta.name !== r.name) {
              MW.S.doc.meta.name = r.name;
              MW.S.ui.dirty = false;
              MW.Home?.remember?.({ name: r.name, title: r.name });
              MW.emit('meta'); MW.emit('doc'); MW.emit('save-state');
            }
          },
        }).catch((e) => { diskPanel.innerHTML = '<div class="empty rec-empty">读取磁盘备份失败：' + esc(e?.message || e) + '</div>'; });
        const showSource = (source) => {
          tabs.forEach((b) => { const on = b.dataset.recSource === source; b.classList.toggle('active', on); b.setAttribute('aria-selected', String(on)); });
          panel.hidden = source !== 'local'; diskPanel.hidden = source !== 'disk';
          importBtn.hidden = clearBtn.hidden = source !== 'local';
          if (source === 'disk' && !diskLoaded) { diskLoaded = true; drawDisk(); }
        };
        tabs.forEach((b) => b.onclick = () => showSource(b.dataset.recSource));
        const draw = () => renderInto(panel, {
          all: true,
          onDone: () => MW.Dialogs.close(),
          onChanged: (count) => { clearBtn.disabled = !count; },
        });
        clearBtn.onclick = async () => {
          if (!await MW.native.confirm('确认清空本机全部恢复点？这不会删除工程和素材，但清空后无法再从恢复点找回旧版本。', '清空恢复点')) return;
          try {
            const r = await clear(null);
            MW.toast('已清空 ' + (r.removed || 0) + ' 个恢复点');
            await draw();
          } catch (e) { MW.toast('清空失败：' + (e?.message || e), 'err'); }
        };
        importBtn.onclick = () => importFile.click();
        archiveBtn.onclick = () => archiveFile.click();
        archiveFile.onchange = async () => {
          const file = archiveFile.files && archiveFile.files[0];
          archiveFile.value = '';
          if (!file) return;
          if (!MW.DropOpen?.handleFiles) { MW.toast('归档导入组件尚未准备好', 'warn'); return; }
          MW.Dialogs.close();
          await MW.DropOpen.handleFiles([file]);
        };
        importFile.onchange = async () => {
          const file = importFile.files && importFile.files[0];
          importFile.value = '';
          if (!file) return;
          importBtn.disabled = true;
          try {
            const r = await importPackageFile(file);
            MW.toast(r.duplicate ? '这份恢复包已经导入过，已更新到最新时间' : '已导入恢复包「' + r.record.title + '」；点“作为副本打开”不会覆盖原工程', 'ok', 5200);
            await draw();
          } catch (e) { MW.toast('导入失败：' + (e?.message || e), 'err', 6200); }
          finally { importBtn.disabled = false; }
        };
        draw().catch((e) => { panel.innerHTML = '<div class="empty rec-empty">读取恢复点失败：' + esc(e?.message || e) + '</div>'; });
      },
    });
  }

  if (typeof document !== 'undefined') {
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState !== 'hidden') return;
      const s = MW.S || {};
      if (!s.doc || !s.ui?.dirty || s.ui?.previewDoc || MW.Atelier?.practicing) return;
      clearTimeout(draftTimer); draftTimer = 0; draftDeferredAt = 0;
      captureCurrent({ kind: 'draft', force: false }).catch(() => {});
    });
  }

  MW.Recovery = {
    checkpoint, captureCurrent, scheduleDraft, list, get, restore, remove, clear,
    exportPackage, importPackageText, importPackageFile, backupStoredProject,
    clearAll: () => clear(null), openAll, renderInto, renderDiskBackups, currentKey, currentContext: context,
    projectKey,
    get available() { return !dbBroken && typeof window.indexedDB !== 'undefined'; },
  };
})(window.MW);
