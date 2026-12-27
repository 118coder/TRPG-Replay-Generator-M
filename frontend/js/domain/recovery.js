/* Layer: domain
 * Responsibility: Pure rules for local recovery-point identity, fingerprints, retention and restoration naming.
 * Depends on: window.MW namespace only (no DOM, no IndexedDB, no app state).
 * Exposes: MW.RecoveryDomain = { LIMITS, PACKAGE_FORMAT, PACKAGE_VERSION, normalizePath, projectKey, fingerprint, utf8Length, lineCount, validDoc, validMeta, validRecord, kindLabel, formatAge, formatDate, formatBytes, copyName, packageName, snapshotDigest, makePackage, parsePackage, retentionPlan }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});

  const LIMITS = Object.freeze({
    perProjectMax: 20,
    recentKeep: 8,
    hourlyKeep: 6,
    dailyKeep: 6,
    minPerProject: 2,
    perProjectBytes: 48 * 1024 * 1024,
    globalBytes: 96 * 1024 * 1024,
    maxSnapshotBytes: 12 * 1024 * 1024,
    maxPackageBytes: 16 * 1024 * 1024,
  });
  const PACKAGE_FORMAT = 'moworkshop-recovery';
  const PACKAGE_VERSION = 1;
  const HOUR = 60 * 60 * 1000;
  const DAY = 24 * HOUR;

  function normalizePath(value) {
    return String(value || '').trim().replace(/\\/g, '/').replace(/\/+/g, '/').replace(/\/+$/, '').toLowerCase();
  }

  function projectKey(values) {
    const v = values || {};
    const source = v.source || null;
    const episode = String(v.episode || source?.episode || '').trim();
    if (source && source.kind === 'rgpj' && source.path) {
      return 'origin:' + normalizePath(source.path) + '\n' + episode;
    }
    return 'local:' + String(v.title || '').trim() + '\n' + episode;
  }

  // Two independent 32-bit lanes plus text length. It is an identity hint for de-duplication,
  // never a security hash.
  function fingerprint(text) {
    const s = String(text == null ? '' : text);
    let a = 2166136261;
    let b = 0x9e3779b9;
    for (let i = 0; i < s.length; i++) {
      const c = s.charCodeAt(i);
      a = Math.imul(a ^ c, 16777619);
      b = Math.imul(b ^ c, 2246822519);
    }
    return (s.length >>> 0).toString(36) + '-' + (a >>> 0).toString(36) + '-' + (b >>> 0).toString(36);
  }

  function utf8Length(text) {
    const s = String(text == null ? '' : text);
    let n = 0;
    for (let i = 0; i < s.length; i++) {
      const c = s.charCodeAt(i);
      if (c < 0x80) n += 1;
      else if (c < 0x800) n += 2;
      else if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length) {
        const d = s.charCodeAt(i + 1);
        if (d >= 0xdc00 && d <= 0xdfff) { n += 4; i++; } else n += 3;
      } else n += 3;
    }
    return n;
  }

  function lineCount(rgl) {
    const s = String(rgl || '');
    if (!s) return 0;
    let n = 1;
    for (let i = 0; i < s.length; i++) if (s.charCodeAt(i) === 10) n++;
    return n;
  }

  function validDoc(doc) {
    return !!(doc && typeof doc === 'object' && !Array.isArray(doc)
      && doc.meta && typeof doc.meta === 'object' && !Array.isArray(doc.meta)
      && typeof doc.rgl === 'string');
  }

  function validMeta(record) {
    return !!(record && typeof record === 'object'
      && typeof record.id === 'string' && record.id.length > 0 && record.id.length <= 160
      && typeof record.key === 'string' && record.key.length > 0
      && Number.isFinite(record.at) && record.at > 0);
  }

  function validRecord(record) {
    return validMeta(record) && validDoc(record.doc);
  }

  const KIND_LABELS = Object.freeze({
    manual: '手动保存',
    auto: '自动保存',
    draft: '定时草稿',
    switch: '切换前留存',
    'before-restore': '恢复前保护',
    'before-overwrite': '覆盖前留存',
    'before-delete': '删除前留存',
    imported: '导入恢复包',
  });
  function kindLabel(kind) {
    return KIND_LABELS[kind] || '安全快照';
  }

  function pad2(n) { return String(n).padStart(2, '0'); }

  function formatDate(at, now) {
    const d = new Date(Number(at) || 0);
    const n = new Date(Number.isFinite(now) ? now : Date.now());
    if (!Number.isFinite(d.getTime())) return '时间未知';
    const hm = pad2(d.getHours()) + ':' + pad2(d.getMinutes());
    const sameDay = d.getFullYear() === n.getFullYear() && d.getMonth() === n.getMonth() && d.getDate() === n.getDate();
    if (sameDay) return '今天 ' + hm;
    const y = new Date(n.getTime() - DAY);
    if (d.getFullYear() === y.getFullYear() && d.getMonth() === y.getMonth() && d.getDate() === y.getDate()) return '昨天 ' + hm;
    if (d.getFullYear() === n.getFullYear()) return (d.getMonth() + 1) + '月' + d.getDate() + '日 ' + hm;
    return d.getFullYear() + '年' + (d.getMonth() + 1) + '月' + d.getDate() + '日 ' + hm;
  }

  function formatAge(at, now) {
    const n = Number.isFinite(now) ? now : Date.now();
    const diff = Math.max(0, n - (Number(at) || 0));
    if (diff < 60 * 1000) return '刚刚';
    if (diff < HOUR) return Math.floor(diff / 60000) + ' 分钟前';
    if (diff < DAY) return Math.floor(diff / HOUR) + ' 小时前';
    return formatDate(at, n);
  }

  function formatBytes(bytes) {
    const n = Math.max(0, Number(bytes) || 0);
    if (n < 1024) return n + ' B';
    if (n < 1024 * 1024) return (n / 1024).toFixed(n < 10 * 1024 ? 1 : 0) + ' KB';
    return (n / (1024 * 1024)).toFixed(n < 10 * 1024 * 1024 ? 1 : 0) + ' MB';
  }

  // A recovered cross-project snapshot must never be allowed to overwrite an existing project.
  function copyName(title, at) {
    const d = at instanceof Date ? at : new Date(Number.isFinite(at) ? at : Date.now());
    const stamp = String(d.getFullYear()).slice(-2) + pad2(d.getMonth() + 1) + pad2(d.getDate()) + '-' + pad2(d.getHours()) + pad2(d.getMinutes());
    const suffix = ' · 恢复 ' + stamp;
    const base = Array.from(String(title || '未命名工程').replace(/[\\/:*?"<>|\r\n]/g, '-').trim() || '未命名工程');
    const room = Math.max(8, 64 - Array.from(suffix).length);
    return base.slice(0, room).join('').replace(/[ .]+$/g, '') + suffix;
  }

  function stampToken(at) {
    const d = at instanceof Date ? at : new Date(Number.isFinite(at) ? at : Date.now());
    return String(d.getFullYear()).slice(-2) + pad2(d.getMonth() + 1) + pad2(d.getDate()) + '-' + pad2(d.getHours()) + pad2(d.getMinutes());
  }

  function cleanFilePart(value, fallback) {
    const cleaned = Array.from(String(value || '').replace(/[\\/:*?"<>|\r\n]+/g, '-').replace(/\s+/g, ' ').trim()).filter((ch) => ch.charCodeAt(0) >= 32);
    const text = cleaned.join('').replace(/^[ .]+|[ .]+$/g, '');
    return text || fallback;
  }

  function packageName(title, episode, at) {
    const stamp = stampToken(Number.isFinite(Number(at)) ? Number(at) : Date.now());
    const suffix = '-恢复' + stamp + '.mwrecovery';
    const ep = cleanFilePart(episode, '').slice(0, 24);
    const base = Array.from(cleanFilePart(title, '摸工坊工程')).slice(0, Math.max(8, 72 - Array.from(suffix).length - Array.from(ep).length)).join('');
    return (base + (ep ? '-' + ep : '') + suffix).slice(0, 112);
  }

  // Export checksum: fixed top-level field order, document content included verbatim.
  function snapshotDigest(snapshot) {
    if (!snapshot || !validDoc(snapshot.doc)) return '';
    return fingerprint(JSON.stringify([
      String(snapshot.title || ''), String(snapshot.episode || ''),
      Number(snapshot.at) || 0, String(snapshot.kind || ''),
      Math.max(0, Number(snapshot.time) || 0), snapshot.doc,
    ]));
  }

  function makePackage(record, opts) {
    if (!validRecord(record)) throw Error('恢复点内容不完整，不能导出');
    const o = opts || {};
    const snapshot = {
      title: String(record.title || record.doc.meta?.name || '未命名工程').slice(0, 180),
      episode: String(record.episode || '').slice(0, 160),
      at: Number(record.capturedAt) || Number(record.at) || 0,
      kind: String(record.originalKind || (record.kind === 'imported' ? 'manual' : record.kind) || 'manual'),
      time: Math.max(0, Number(record.time) || 0),
      lines: lineCount(record.doc.rgl),
      doc: record.doc,
    };
    const exportedAt = Number.isFinite(Number(o.exportedAt)) ? new Date(Number(o.exportedAt)) : new Date();
    return {
      format: PACKAGE_FORMAT,
      version: PACKAGE_VERSION,
      exportedAt: exportedAt.toISOString(),
      appVersion: String(o.appVersion || ''),
      snapshot,
      checksum: snapshotDigest(snapshot),
    };
  }

  function parsePackage(input) {
    let pkg;
    if (typeof input === 'string') {
      try { pkg = JSON.parse(input); }
      catch (_) { throw Error('这不是可读的摸工坊恢复包（文件内容不完整或不是 JSON）'); }
    } else pkg = input;
    if (!pkg || typeof pkg !== 'object' || Array.isArray(pkg) || pkg.format !== PACKAGE_FORMAT) {
      throw Error('这个文件不是摸工坊恢复包（.mwrecovery）');
    }
    if (Number(pkg.version) !== PACKAGE_VERSION) {
      throw Error('这个恢复包的版本暂不支持（当前支持版本 ' + PACKAGE_VERSION + '）');
    }
    const s = pkg.snapshot;
    if (!s || typeof s !== 'object' || Array.isArray(s) || !validDoc(s.doc)) {
      throw Error('恢复包里缺少完整的工程内容');
    }
    if (typeof pkg.checksum !== 'string' || pkg.checksum !== snapshotDigest(s)) {
      throw Error('恢复包内容校验不一致，文件可能已损坏或被改动');
    }
    const title = String(s.title || s.doc.meta?.name || '未命名工程').trim().slice(0, 180) || '未命名工程';
    const at = Number(s.at);
    return {
      format: PACKAGE_FORMAT,
      version: PACKAGE_VERSION,
      exportedAt: String(pkg.exportedAt || ''),
      appVersion: String(pkg.appVersion || ''),
      checksum: pkg.checksum,
      snapshot: {
        title,
        episode: String(s.episode || '').slice(0, 160),
        at: Number.isFinite(at) && at > 0 ? at : 0,
        kind: String(s.kind || 'manual'),
        time: Math.max(0, Number(s.time) || 0),
        lines: lineCount(s.doc.rgl),
        doc: s.doc,
      },
    };
  }

  // Determine which records should be retained. Newest 8 stay verbatim; older records thin
  // to hourly and then daily representatives. Byte caps prefer to drop older, less urgent records.
  function retentionPlan(records, overrides) {
    const opts = Object.assign({}, LIMITS, overrides || {});
    const rows = (Array.isArray(records) ? records : []).filter(validMeta).map((r) => ({
      id: r.id, key: r.key, at: Number(r.at), size: Math.max(0, Number(r.size) || 0),
    }));
    const groups = new Map();
    for (const row of rows) {
      if (!groups.has(row.key)) groups.set(row.key, []);
      groups.get(row.key).push(row);
    }
    const chosen = [];
    for (const list of groups.values()) {
      list.sort((a, b) => b.at - a.at || String(b.id).localeCompare(String(a.id)));
      const picked = [];
      const ids = new Set();
      const add = (row) => { if (!ids.has(row.id)) { ids.add(row.id); picked.push(row); } };
      const recent = Math.max(1, Math.min(opts.recentKeep, opts.perProjectMax));
      list.slice(0, recent).forEach(add);
      const hours = new Set();
      let addedHours = 0;
      for (const row of list.slice(recent)) {
        if (addedHours >= opts.hourlyKeep || picked.length >= opts.perProjectMax) break;
        const bucket = Math.floor(row.at / HOUR);
        if (hours.has(bucket)) continue;
        hours.add(bucket); add(row); addedHours++;
      }
      const days = new Set();
      let addedDays = 0;
      for (const row of list.slice(recent)) {
        if (addedDays >= opts.dailyKeep || picked.length >= opts.perProjectMax) break;
        if (ids.has(row.id)) continue;
        const bucket = Math.floor(row.at / DAY);
        if (days.has(bucket)) continue;
        days.add(bucket); add(row); addedDays++;
      }
      picked.sort((a, b) => b.at - a.at);
      const kept = [];
      let bytes = 0;
      for (const row of picked) {
        if (kept.length >= opts.minPerProject && bytes + row.size > opts.perProjectBytes) continue;
        kept.push(row); bytes += row.size;
      }
      chosen.push(...kept);
    }

    chosen.sort((a, b) => b.at - a.at || String(b.id).localeCompare(String(a.id)));
    const countByKey = new Map();
    for (const row of chosen) countByKey.set(row.key, (countByKey.get(row.key) || 0) + 1);
    let totalBytes = chosen.reduce((sum, row) => sum + row.size, 0);
    const dropped = new Set();
    if (totalBytes > opts.globalBytes) {
      for (let i = chosen.length - 1; i >= 0 && totalBytes > opts.globalBytes; i--) {
        const row = chosen[i];
        const count = countByKey.get(row.key) || 0;
        if (count <= opts.minPerProject) continue;
        dropped.add(row.id); countByKey.set(row.key, count - 1); totalBytes -= row.size;
      }
    }
    const keep = chosen.filter((row) => !dropped.has(row.id));
    const keepIds = new Set(keep.map((row) => row.id));
    const remove = rows.filter((row) => !keepIds.has(row.id)).map((row) => row.id);
    return { keep, remove, totalBytes: keep.reduce((sum, row) => sum + row.size, 0) };
  }

  MW.RecoveryDomain = {
    LIMITS, PACKAGE_FORMAT, PACKAGE_VERSION, normalizePath, projectKey, fingerprint, utf8Length, lineCount,
    validDoc, validMeta, validRecord, kindLabel, formatAge, formatDate, formatBytes, copyName,
    packageName, snapshotDigest, makePackage, parsePackage, retentionPlan,
  };
})();
