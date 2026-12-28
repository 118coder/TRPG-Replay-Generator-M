/* ============================================================================
 * 拖拽打开工程或导入恢复包：把 .emprojects / .rgpj 拖进窗口时交给本机服务识别；
 * 把 .mwrecovery 拖进窗口时写入本机恢复点并打开恢复点列表；素材拖拽仍走原有逻辑。
 * ========================================================================== */
(function () {
  'use strict';
  const PROJECT_RE = /\.(emprojects|rgpj|zip)$/i;
  const PACK_RE = /\.mwrecovery$/i;
  let overlay = null;
  let busy = false;
  let hideTimer = null;

  function isProjectName(name) {
    return PROJECT_RE.test(String(name || '').trim());
  }

  function isPackName(name) {
    return PACK_RE.test(String(name || '').trim());
  }

  function isArchiveZipName(name) {
    return /\.zip$/i.test(String(name || '').trim());
  }

  function bytesToBase64(bytes) {
    let binary = '';
    for (let i = 0; i < bytes.length; i += 0x8000) {
      binary += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
    }
    return btoa(binary);
  }

  async function handleArchiveZip(file) {
    if (busy) return;
    busy = true;
    let uploadId = '';
    try {
      showOverlay('正在上传完整归档…', `${file.name} · 0%`);
      const begin = await MW.api.archiveUploadBegin(file.name, file.size);
      uploadId = begin.id;
      const chunkSize = 4 * 1024 * 1024;
      let offset = 0;
      while (offset < file.size) {
        const end = Math.min(offset + chunkSize, file.size);
        const bytes = new Uint8Array(await file.slice(offset, end).arrayBuffer());
        await MW.api.archiveUploadChunk(uploadId, offset, bytesToBase64(bytes));
        offset = end;
        showOverlay('正在上传完整归档…', `${file.name} · ${Math.round(offset / file.size * 100)}%`);
      }
      const info = await MW.api.archiveUploadInspect(uploadId);
      hideOverlay();
      const dirty = !!(MW.hasUnsavedDocChanges && MW.hasUnsavedDocChanges()) || !!MW.Composer?.unsaved || !!MW.BattleWorkspace?.unsaved;
      const title = info.title || file.name;
      const msg = `识别到摸工坊完整归档「${title}」。导入会生成新的完整归档副本，不会覆盖原工程。`
        + (dirty ? '当前工程有未保存改动，打开副本后会丢弃这些改动。' : '')
        + '要现在打开吗？';
      if (!await MW.native.confirm(msg, '导入完整归档')) {
        await MW.api.archiveUploadCancel(uploadId).catch(() => {});
        uploadId = '';
        MW.toast('已取消完整归档导入');
        return;
      }
      showOverlay('正在导入完整归档…', title);
      const r = await MW.api.archiveUploadFinish(uploadId);
      uploadId = '';
      const opened = await MW.replaceProject(async () => r, { source: false });
      if (!opened) return;
      const openedTitle = (r.doc && r.doc.meta && r.doc.meta.name) || title;
      MW.Home?.remember?.({ name: r.name || openedTitle, title: openedTitle, episode: r.episode || '' });
      MW.toast(`已打开摸工坊完整归档「${openedTitle}」`, 'ok', 4200);
    } catch (e) {
      if (uploadId) await MW.api.archiveUploadCancel(uploadId).catch(() => {});
      MW.toast('无法打开工程：' + (e?.message || e), 'err', 6200);
    } finally {
      hideOverlay();
      busy = false;
    }
  }

  function kindLabel(kind) {
    if (kind === 'rgpj') return '回声工坊工程';
    if (kind === 'packzip') return '摸工坊完整归档';
    return '摸工坊工程';
  }

  function dragFilesFromDT(dt) {
    const out = [];
    const ok = (f) => f && (isProjectName(f.name) || isPackName(f.name));
    if (!dt) return out;
    try {
      for (const f of Array.from(dt.files || [])) if (ok(f)) out.push(f);
    } catch (e) {}
    if (out.length) return out;
    try {
      for (const it of Array.from(dt.items || [])) {
        if (!it || it.kind !== 'file') continue;
        const f = typeof it.getAsFile === 'function' ? it.getAsFile() : null;
        if (ok(f)) out.push(f);
      }
    } catch (e) {}
    return out;
  }

  function hasFileDrag(dt) {
    if (!dt) return false;
    try {
      const types = Array.from(dt.types || []);
      if (types.includes('Files')) return true;
    } catch (e) {}
    return !!(dt.files && dt.files.length) || !!(dt.items && dt.items.length);
  }

  function ensureOverlay() {
    if (overlay && overlay.isConnected) return overlay;
    overlay = document.createElement('div');
    overlay.id = 'mwDropOpenOverlay';
    overlay.setAttribute('aria-hidden', 'true');
    overlay.style.cssText = [
      'position:fixed', 'inset:0', 'z-index:99999', 'display:none',
      'align-items:center', 'justify-content:center', 'pointer-events:none',
      'background:color-mix(in srgb, var(--bg-app, #111) 58%, transparent)',
    ].join(';');
    const box = document.createElement('div');
    box.style.cssText = [
      'min-width:320px', 'max-width:78vw', 'padding:28px 36px',
      'border:2px dashed var(--accent, #127fae)', 'border-radius:14px',
      'background:var(--bg-surface, #fff)', 'color:var(--fg-1, #1f2329)',
      'text-align:center', 'box-shadow:0 14px 44px rgba(0,0,0,.28)',
      'font-family:inherit',
    ].join(';');
    const title = document.createElement('div');
    title.id = 'mwDropOpenTitle';
    title.style.cssText = 'font-size:18px;font-weight:700;line-height:1.4;';
    const sub = document.createElement('div');
    sub.id = 'mwDropOpenSub';
    sub.style.cssText = 'margin-top:8px;font-size:13px;line-height:1.6;color:var(--fg-2, #4a5058);word-break:break-all;';
    box.appendChild(title);
    box.appendChild(sub);
    overlay.appendChild(box);
    document.body.appendChild(overlay);
    return overlay;
  }

  function showOverlay(title, sub) {
    if (!document.body) return;
    const o = ensureOverlay();
    o.querySelector('#mwDropOpenTitle').textContent = title || '松开打开工程';
    o.querySelector('#mwDropOpenSub').textContent = sub || '支持 .emprojects / .rgpj 工程、含素材完整归档 .zip 与 .mwrecovery 恢复包';
    o.style.display = 'flex';
    o.setAttribute('aria-hidden', 'false');
  }

  function hideOverlay() {
    if (hideTimer) { clearTimeout(hideTimer); hideTimer = null; }
    if (!overlay) return;
    overlay.style.display = 'none';
    overlay.setAttribute('aria-hidden', 'true');
  }

  function readFileBase64(file) {
    return new Promise((resolve, reject) => {
      const fr = new FileReader();
      fr.onload = () => {
        const s = String(fr.result || '');
        const i = s.indexOf(',');
        resolve(i >= 0 ? s.slice(i + 1) : s);
      };
      fr.onerror = () => reject(new Error('读取拖入的文件失败'));
      fr.readAsDataURL(file);
    });
  }

  async function handlePackFiles(packs) {
    if (busy) return;
    busy = true;
    let imported = 0;
    try {
      for (let i = 0; i < packs.length; i++) {
        const file = packs[i];
        showOverlay('正在导入恢复包…', file.name);
        try {
          const r = await MW.Recovery.importPackageFile(file);
          imported++;
          MW.toast((r.duplicate ? '恢复包已存在，已更新时间：' : '已导入恢复包：') + file.name, 'ok', 3200);
        } catch (e) {
          MW.toast('恢复包「' + file.name + '」导入失败：' + (e?.message || e), 'err', 6000);
        }
      }
      hideOverlay();
      if (imported && MW.Recovery?.openAll) MW.Recovery.openAll();
    } finally {
      hideOverlay();
      busy = false;
    }
  }

  async function handleFiles(files) {
    if (busy) return;
    const list = Array.from(files || []);
    const projects = list.filter((f) => f && isProjectName(f.name));
    const packs = list.filter((f) => f && isPackName(f.name));
    const archive = projects.find((f) => isArchiveZipName(f.name));
    const ordinary = projects.filter((f) => !isArchiveZipName(f.name));
    if (!ordinary.length) {
      if (archive) return handleArchiveZip(archive);
      if (packs.length) return handlePackFiles(packs);
      return;
    }
    busy = true;
    const file = ordinary[0];
    try {
      showOverlay('正在识别工程…', file.name);
      const b64 = await readFileBase64(file);
      let info;
      try {
        info = await MW.api.projectOpenBytes(file.name, b64, null, true);
      } catch (e) {
        hideOverlay();
        MW.toast('无法打开工程：' + (e && e.message ? e.message : e), 'err');
        return;
      }
      hideOverlay();
      const kindName = kindLabel(info.kind);
      const eps = info.episodes || [];
      const title = info.title || file.name;
      const dirty = !!(MW.hasUnsavedDocChanges && MW.hasUnsavedDocChanges()) || !!MW.Composer?.unsaved || !!MW.BattleWorkspace?.unsaved;
      const more = ordinary.length > 1 ? `（一次拖入 ${ordinary.length} 个工程，先处理「${file.name}」）` : '';
      const msg = `识别到${kindName}「${title}」${eps.length > 1 ? `，共 ${eps.length} 集` : ''}${more}。`
        + (dirty ? '当前工程有未保存改动，打开后会丢弃这些改动。' : '')
        + '要现在打开吗？';
      const ok = await MW.native.confirm(msg, '拖拽打开工程');
      if (!ok) {
        MW.toast('已取消打开');
        return;
      }
      showOverlay('正在打开工程…', title);
      let r;
      try {
        r = await MW.replaceProject(
          () => MW.api.projectOpenBytes(file.name, b64, null, false),
          { source: false }
        );
      } catch (e) {
        hideOverlay();
        MW.toast('打开失败：' + (e && e.message ? e.message : e), 'err');
        return;
      }
      hideOverlay();
      if (!r) return;
      const openedTitle = (r.doc && r.doc.meta && r.doc.meta.name) || title;
      MW.Home?.remember?.({ name: r.name || openedTitle, title: openedTitle, episode: r.episode || '' });
      const pt = r.portability;
      const healed = pt && pt.autoRelinked > 0
        ? `（已自动找回 ${pt.autoRelinked} 个素材${pt.relinkedByFingerprint > 0 ? `，其中 ${pt.relinkedByFingerprint} 个按内容指纹识别` : ''}）`
        : (pt && pt.missing > 0 ? `（仍有 ${pt.missing} 个素材待定位）` : '');
      MW.toast(`已打开${kindName}「${openedTitle}」${healed}`, pt && pt.missing > 0 ? 'warn' : 'ok');
    } catch (e) {
      hideOverlay();
      MW.toast('打开失败：' + (e && e.message ? e.message : e), 'err');
    } finally {
      busy = false;
    }
  }

  function onDragOver(e) {
    if (!e.dataTransfer || !hasFileDrag(e.dataTransfer)) return;
    const files = dragFilesFromDT(e.dataTransfer);
    if (!files.length) return;
    e.preventDefault();
    e.stopPropagation();
    if (typeof e.stopImmediatePropagation === 'function') e.stopImmediatePropagation();
    try { e.dataTransfer.dropEffect = 'copy'; } catch (err) {}
    showOverlay(isPackName(files[0].name) ? '松开导入恢复包' : '松开打开工程', `识别到 ${files[0].name} · 支持 .emprojects / .rgpj / .zip 完整归档 / .mwrecovery`);
    if (hideTimer) clearTimeout(hideTimer);
    hideTimer = setTimeout(hideOverlay, 400);
  }

  function onDrop(e) {
    if (!e.dataTransfer) return;
    const files = dragFilesFromDT(e.dataTransfer);
    if (!files.length) return;
    e.preventDefault();
    e.stopPropagation();
    if (typeof e.stopImmediatePropagation === 'function') e.stopImmediatePropagation();
    hideOverlay();
    handleFiles(files);
  }

  function onDragLeave(e) {
    if (!e.relatedTarget) hideOverlay();
  }

  function init() {
    if (window.__mwDropOpenBound) return;
    window.__mwDropOpenBound = true;
    window.addEventListener('dragenter', onDragOver, true);
    window.addEventListener('dragover', onDragOver, true);
    window.addEventListener('drop', onDrop, true);
    window.addEventListener('dragleave', onDragLeave, true);
    window.addEventListener('dragend', hideOverlay, true);
  }

  MW.DropOpen = {
    init,
    isProjectName,
    isPackName,
    isArchiveZipName,
    handleFiles,
    handlePackFiles,
    handleArchiveZip,
    showOverlay,
    hideOverlay,
    get busy() { return busy; },
  };

  if (document.body) init();
  else document.addEventListener('DOMContentLoaded', init, { once: true });
})();
