/* Layer: feature (library)
 * Responsibility: Asset rename/delete, external file drag/drop import, and quick apply actions for speakers, backgrounds, music, and SFX.
 * Depends on: injected ctx from panels.js controller.
 * Exposes: MW.Features.Library.createLibDropActions(ctx) -> { managedContext, mediaPathOf, renameAsset, deleteAsset, useBubble, isExternalFilesDrag, dropFolder, showDropHint, hideDropHint, onLibFileDrag, onLibFileLeave, onLibFileDrop, importDroppedVideos, importDroppedMedia, onLibFoot, applySpeaker, applyVariant, applyBackground, applyMusic, applySfx, previewAudio }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Library = MW.Features.Library || {};

  function createLibDropActions(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, clamp, assetPath, markDone, $ } = ctx;

    /* ---------------- 素材改名 / 移除：仅改名可改受管文件；移除只改素材定义 ---------------- */
    function managedContext() {
      const src = MW.S.source && MW.S.source.path ? String(MW.S.source.path).replace(/\\/g, '/') : '';
      return { projectsDir: (MW.S.server && MW.S.server.projectsDir) || '', projectRoot: src.includes('/') ? src.slice(0, src.lastIndexOf('/')) : '' };
    }
    function mediaPathOf(name) {
      const path = assetPath(name);
      return MW.isBuiltinMedia && MW.isBuiltinMedia(path) ? '' : path;
    }
    async function renameAsset(oldName) {
      const doc = MW.S.doc;
      if (!doc || !MW.Features.Library) return;
      const typed = await MW.native.prompt(`给素材「${oldName}」换个名字\n剧本、角色表里用到它的地方会一起改。`, oldName, '重命名素材');
      if (typed == null) return;
      const check = MW.Features.Library.renameCheck(oldName, typed, MW.MediaCodec.parseMediaText(doc.media).map((m) => m.name));
      if (!check.ok) { if (!check.same) MW.toast(check.message, 'warn', 2600); return; }
      const path = mediaPathOf(oldName);
      const media = MW.MediaCodec.parseMediaText(doc.media).find((m) => m.name === oldName);
      let r;
      try { r = await MW.api.rename(doc, 'media', oldName, check.name, { mediaType: media ? media.type : '' }); }
      catch (e) {
        const msg = String(e && e.message ? e.message : e);
        return MW.toast('更名失败：' + msg + (/未做任何修改/.test(msg) ? '' : '（未做任何修改）'), 'err', 4200);
      }
      if (MW.S.doc !== doc) return MW.toast('工程已切换，这次改名没有写入', 'warn', 3200);
      MW.mark('重命名素材');
      doc.media = r.media; doc.rgl = r.rgl; doc.chars = r.chars;
      // 立绘映射（doc.portraits）是摸工坊扩展数据，内核广播不知道，前端自己跟着改
      Object.values(doc.portraits || {}).forEach((m) => { Object.keys(m).forEach((d) => { if (m[d] === oldName) m[d] = check.name; }); });
      MW.S.ui.dirty = true;
      if (MW.S.ui.libPick && MW.S.ui.libPick.name === oldName) MW.S.ui.libPick = { ...MW.S.ui.libPick, name: check.name };
      // 工程内 / 上传库里的文件跟着改名；只替换媒体参数里恰好等于旧路径的值，避免误伤同名子串。
      let note = '';
      if (path && MW.Features.Library.isManagedPath(path, managedContext())) {
        try {
          const f = await MW.api.assetFileRename(path, check.name);
          if (!f.unchanged && f.path && f.path !== path) {
            const norm = (s) => MW.Shared.normPath(s, true);
            const oldNorm = norm(path);
            const rep = MW.Features.Library.replaceMediaPathExact(String(doc.media || ''), path, f.path);
            if (rep.changed) doc.media = rep.text;
            Object.values(doc.portraits || {}).forEach((m) => { Object.keys(m).forEach((d) => { if (norm(m[d]) === oldNorm) m[d] = f.path; }); });
            note = `，文件改名为 ${f.name}`;
          }
        } catch (e) { note = `；文件没有改名（${e && e.message ? e.message : e}）`; }
      }
      MW.compileNow();
      MW.emit('doc');
      MW.toast(`已改名为「${check.name}」${note}`, note.startsWith('；') ? 'warn' : 'ok', 3000);
    }
    async function deleteAsset(name) {
      const doc = MW.S.doc;
      if (!doc || !MW.Features.Library) return;
      if (!await MW.native.confirm(`移除素材「${name}」？\n只移除工程里的素材定义，不会删除原文件。使用它的剧本和角色可能会提示缺少素材。`, '移除引用')) return;
      if (MW.S.doc !== doc) return;
      const lines = String(doc.media || '').split('\n');
      const idx = lines.findIndex((l) => { const m = l.match(/^([^=]+?)\s*=/); return m && m[1].trim() === name; });
      if (idx < 0) return MW.toast('找不到这个素材的定义', 'warn');
      MW.mark('移除素材引用');
      lines.splice(idx, 1);
      doc.media = lines.join('\n');
      MW.S.ui.dirty = true;
      if (MW.S.ui.libPick && MW.S.ui.libPick.name === name) MW.S.ui.libPick = null;
      MW.compileNow();
      MW.emit('doc');
      MW.toast(`已移除「${name}」的引用，原文件已保留`, 'ok', 2200);
    }
    function useBubble(name) {
      const line = MW.S.selection.line;
      if (!line) return MW.toast('先选中一句台词', 'warn');
      return MW.setOv(line, { bubble: name }, { label: '换气泡' });
    }

    /* ---------------- 从窗口外拖文件进素材库：落在哪个文件夹就按那个文件夹的规矩收 ---------------- */
    function isExternalFilesDrag(e) {
      const dt = e && e.dataTransfer;
      if (!dt) return false;
      const types = Array.from(dt.types || []);
      if (types.includes('application/x-mw-asset') || types.includes('application/mw-tile')) return false;
      return types.includes('Files') || !!(dt.files && dt.files.length);
    }
    /** 指针下的目标文件夹：落在背景音乐 / 音效哪个分组里，或哪个页签上；都没有就按当前页签算 */
    function dropFolder(e) {
      const sec = e.target.closest('[data-lib-sec]');
      const sub = sec && /^audio-(bgm|sfx)$/.test(sec.dataset.libSec) ? sec.dataset.libSec.slice(6) : '';
      const tabEl = e.target.closest('#libTabs .lib-tab');
      return { tab: tabEl ? tabEl.dataset.tab : (MW.S.ui.libTab || ''), sub, switchTo: !!tabEl };
    }
    let dropHint = null, dropTarget = null;
    function showDropHint(info) {
      if (!dropHint || !dropHint.isConnected) {
        dropHint = document.createElement('div');
        dropHint.id = 'libDropHint';
        dropHint.className = 'lib-drop-hint';
        dropHint.setAttribute('aria-live', 'polite');
        dropHint.innerHTML = '<div class="box"><b></b><small></small></div>';
        $('#library').appendChild(dropHint);
      }
      dropHint.classList.toggle('is-blocked', !info.ok);
      dropHint.querySelector('b').textContent = info.title;
      dropHint.querySelector('small').textContent = info.sub;
      dropHint.hidden = false;
    }
    function hideDropHint() {
      if (dropHint) dropHint.hidden = true;
      if (dropTarget) { dropTarget.removeAttribute('data-drop-target'); dropTarget = null; }
    }
    function onLibFileDrag(e) {
      if (!isExternalFilesDrag(e) || MW.S.mode !== 'pro' || !MW.S.doc || e.defaultPrevented) return;
      const L = MW.Features.Library;
      if (!L) return;
      e.preventDefault();
      e.stopPropagation();
      const folder = dropFolder(e);
      const rule = L.folderRule(folder.tab, folder.sub);
      if (e.dataTransfer) { try { e.dataTransfer.dropEffect = 'copy'; } catch (_) {} }
      const target = e.target.closest('#libTabs .lib-tab, [data-lib-sec]');
      if (dropTarget && dropTarget !== target) dropTarget.removeAttribute('data-drop-target');
      dropTarget = rule.ok ? target : null;
      if (dropTarget) dropTarget.setAttribute('data-drop-target', '1');
      // 悬停时只知道拖来的是图片还是音频：类型不对就提前把提示变红
      const pre = rule.ok ? L.previewCheck(rule, L.dragKinds(e.dataTransfer)) : { ok: false, rejected: [] };
      if (!rule.ok) showDropHint({ ok: false, title: '这里不接收文件', sub: rule.message });
      else if (!pre.ok && !pre.unknown) showDropHint({ ok: false, title: `不接收${pre.rejected.map((k) => L.KIND_NAME[k] || k).join('、')}`, sub: `「${rule.label}」是${rule.noun}文件夹，只收：${rule.acceptText}` });
      else showDropHint({ ok: true, title: `松开即可导入到「${rule.label}」`, sub: `只收：${rule.acceptText}` });
    }
    function onLibFileLeave(e) {
      const lib = $('#library');
      if (!lib || !lib.contains(e.relatedTarget)) hideDropHint();
    }
    async function onLibFileDrop(e) {
      const L = MW.Features.Library;
      if (!L || !isExternalFilesDrag(e) || MW.S.mode !== 'pro' || !MW.S.doc) return;
      e.preventDefault();
      e.stopPropagation();
      const folder = dropFolder(e);
      hideDropHint();
      const files = Array.from(e.dataTransfer?.files || []);
      if (!files.length) return;
      const rule = L.folderRule(folder.tab, folder.sub);
      if (!rule.ok) return MW.toast(rule.message, 'warn', 4200);
      const check = L.checkFiles(rule, files);
      if (check.message) MW.toast(check.message, 'warn', 5600);
      const good = files.filter((f) => check.accepted.some((a) => a.name === f.name));
      if (!good.length) return;
      if (MW.S.ui.previewDoc || MW.Atelier?.practicing) return MW.toast('正在看示例画面或练习中，不能导入素材。请先切回自己的工程。', 'warn', 3400);
      if (rule.video) return importDroppedVideos(rule, good);
      return importDroppedMedia(rule, good, folder);
    }
    async function importDroppedVideos(rule, files) {
      let done = 0; const failed = [];
      for (const file of files) {
        try { await MW.VideoLibrary.upload(file); done++; }
        catch (err) { failed.push(`${file.name}（${(err && err.message) || err}）`); }
      }
      MW.VideoLibrary.refresh();
      if (done) MW.toast(`已导入 ${done} 个视频`, 'ok', 2200);
      if (failed.length) MW.toast(`部分视频导入失败：${failed.slice(0, 2).join('、')}${failed.length > 2 ? ` 等 ${failed.length} 个` : ''}`, 'warn', 4200);
    }
    async function importDroppedMedia(rule, files, folder) {
      const L = MW.Features.Library;
      const doc = MW.S.doc;
      const taken = MW.MediaCodec.parseMediaText(doc.media).map((m) => m.name);
      const made = [], rejected = [];
      const pickOf = (type) => (type === 'BGM' ? 'bgm' : type === 'Audio' ? 'sfx' : type === 'Background' ? 'bg' : type === 'Bubble' ? 'bubble' : '');
      for (const file of files) {
        const type = rule.kinds[L.kindOfName(file.name)];
        if (!type) { rejected.push({ name: file.name, why: '不支持新建这类素材' }); continue; }
        // 损坏的图片不入库：先在本地解一遍
        if (/\.(?:png|jpe?g|webp|gif|bmp)$/i.test(file.name)) {
          try { const bm = await createImageBitmap(file); bm.close(); }
          catch { rejected.push({ name: file.name, why: '图片内容无效' }); continue; }
        }
        if (MW.S.doc !== doc) return MW.toast('工程已切换，已取消本次拖入导入', 'warn', 3200);
        let path;
        try {
          const res = await fetch('/api/media/upload?name=' + encodeURIComponent(file.name), { method: 'POST', headers: { 'X-MW-Video': '1' }, body: file });
          const r = await res.json().catch(() => ({}));
          if (!res.ok || !r.ok) throw new Error((r.error && (r.error.message || r.error.code)) || ('复制失败（HTTP ' + res.status + '）'));
          path = r.path;
        } catch (err) { rejected.push({ name: file.name, why: (err && err.message) || String(err) }); continue; }
        const line = L.makeMediaLine(MW.MediaCodec, type, L.uniqueName(L.fileStem(file.name), taken), path);
        if (!line) { rejected.push({ name: file.name, why: '不支持新建这类素材' }); continue; }
        taken.push(line.name);
        made.push({ ...line, pick: pickOf(type) });
      }
      if (made.length) {
        MW.mark('拖入导入' + rule.label.replace(' · ', ''));
        doc.media = [String(doc.media || '').trimEnd(), ...made.map((m) => m.text)].filter(Boolean).join('\n');
        MW.S.ui.dirty = true;
        // 拖到别的页签头上：导完切过去，直接看到结果
        if (folder.switchTo && MW.S.ui.libTab !== folder.tab) MW.S.ui.libTab = folder.tab;
        const last = made[made.length - 1];
        MW.S.ui.libPick = last.pick ? { kind: last.pick, name: last.name } : null;
        MW.compileNow();
        MW.emit('doc');
        const extra = folder.tab === 'cast' ? '，在角色上右键「绑定立绘」就能用' : '';
        MW.toast(`已导入 ${made.length} 个「${rule.label}」素材${extra}`, 'ok', 2600);
      }
      if (rejected.length) MW.toast(`已跳过 ${rejected.length} 个文件：${rejected.slice(0, 3).map((x) => `${x.name}（${x.why}）`).join('、')}${rejected.length > 3 ? ' 等' : ''}`, 'warn', 4600);
    }

    function onLibFoot(e) {
      if (e.target.closest('[data-act="open-rgpj"]')) MW.Dialogs.openRgpj();
    }

    function applySpeaker(name) {
      const line = MW.S.selection.line;
      const raw = line ? MW.getLine(line) : '';
      const p = raw ? MW.parseLine(raw) : null;
      if (p && p.type === 'dialog') {
        const first = p.speakers[0];
        const sub = first && MW.variantsOf(name).includes(first.subtype) ? '.' + first.subtype : '';
        const next = raw.replace(/^\[[^\]]+\]/, `[${name}${sub}]`);
        MW.replaceLine(line, next, '换说话人');
      } else {
        MW.insertLine(line, `[${name}]:新台词`, '插入台词');
      }
      st.lastChar = name;
      markDone('cast');
      MW.toast(`说话人：${name}`);
    }

    function applyVariant(name, sub) {
      const line = MW.S.selection.line;
      if (!line) return MW.toast('先选中一句台词', 'warn');
      MW.fixSubtype(line, name, sub === 'default' ? 'default' : sub);
      MW.toast(`差分：${sub === 'default' ? '默认' : sub}`);
    }

    function applyBackground(name) {
      const line = MW.S.selection.line;
      const raw = line ? MW.getLine(line) : '';
      const p = raw ? MW.parseLine(raw) : null;
      if (p && p.type === 'place' && p.what === 'background') {
        const next = raw.replace(/^<background>(<[^>]+>)?:[\s\S]*$/, (m0, mm) => `<background>${mm || ''}:${name}`);
        MW.replaceLine(line, next, '换背景');
      } else if (line) {
        MW.insertLineBefore(line, `<background>:${name}`, '插入背景');
      } else {
        MW.insertLine(0, `<background>:${name}`, '插入背景');
      }
      markDone('cast');
      MW.toast(`背景：${name}`);
    }

    function applyMusic(name) {
      const line = MW.S.selection.line;
      const raw = line ? MW.getLine(line) : '';
      if (raw && /^<BGM>:/i.test(raw.trim())) MW.replaceLine(line, `<BGM>:${name}`, '换 BGM');
      else MW.insertLineBefore(line || 1, `<BGM>:${name}`, '插入 BGM');
      MW.toast(`BGM：${name}`);
    }
    function applySfx(name) {
      const line = MW.S.selection.line;
      if (!line) return MW.toast('先选中一句台词', 'warn');
      const raw = MW.getLine(line);
      MW.replaceLine(line, `${raw}{${name}}`, '加音效');
    }

    let activePreviewAudio = null, activePreviewKey = '';
    function previewAudio(name) {
      const key = String(name || '').replace(/^(['"])(.*)\1$/, '$2');
      if (activePreviewAudio && activePreviewKey === key && !activePreviewAudio.paused) {
        activePreviewAudio.pause();
        activePreviewAudio = null; activePreviewKey = '';
        return;
      }
      if (activePreviewAudio) { try { activePreviewAudio.pause(); } catch (_) {} activePreviewAudio = null; activePreviewKey = ''; }
      const p = assetPath(key);
      const url = p && MW.assetURL ? MW.assetURL(p) : '';
      const playable = /\.(wav|mp3|ogg|opus|flac|aac|m4a|wma|aiff|aif|m4b)$/i.test(p) || MW.isFilePath(p) || /^(?:blob:|https?:|data:|\/api\/asset)/i.test(url);
      if (!p || !url || !playable) return MW.toast('这个素材没有可播放文件', 'warn');
      try {
        const a = new Audio(url);
        const mediaGain = MW.mediaVolumeGain ? MW.mediaVolumeGain(key) : 1;
        a.volume = clamp((MW.S.volume || 0) * mediaGain, 0, 1);
        activePreviewAudio = a; activePreviewKey = key;
        a.onended = a.onerror = () => { if (activePreviewAudio === a) { activePreviewAudio = null; activePreviewKey = ''; } };
        a.play().catch(() => { if (activePreviewAudio === a) { activePreviewAudio = null; activePreviewKey = ''; } MW.toast('浏览器拦截了播放，先打开声音开关', 'warn'); });
      } catch (e) { MW.toast('试听失败', 'err'); }
    }


    return { managedContext, mediaPathOf, renameAsset, deleteAsset, useBubble, isExternalFilesDrag, dropFolder, showDropHint, hideDropHint, onLibFileDrag, onLibFileLeave, onLibFileDrop, importDroppedVideos, importDroppedMedia, onLibFoot, applySpeaker, applyVariant, applyBackground, applyMusic, applySfx, previewAudio };
  }

  MW.Features.Library.createLibDropActions = createLibDropActions;
})();
