/* Layer: feature (echonormal)
 * Responsibility: Echo Normal actions (`act`), variant switching, value stepping, line insertion, sound preview, clipboard copy, and keyboard handler (`onKey`).
 * Depends on: injected ctx from echo-normal.js controller.
 * Exposes: MW.Features.EchoNormal.createNormalActions(ctx) -> { act, firstOf, insertLine, pickNewTab, toggleSwap, doSwap, switchVariant, stepValue, doApply, doApplyDiff, syntaxFor, diffSyntax, mediaPreviewActive, stopAllPlayback, previewSound, copyText, onKey }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createNormalActions(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, EDITORS, S, TYPE_META, VARIANTS, Folders, SmartFolders, newEpisode, activeTab, fitCanvasObject,
      fixPreview, ipwRefine, lineOrOne, load, mediaOf, shownMediaOf, openSoundStudioWithAudio, openTab, refocus,
      refreshCanvasOnly, render, restoreFitCanvas, unfixPreview,
      pickedDiffs, addChar, addDiff, animMediaOf, batchCharacters, charField, charGroups, clearDiffPicks, copyAttributes, copyDiffRows, copyElements, deleteCharOrDiff, deleteDiffs, deleteMedia, diffId, diffsOf, duplicateMedia, exportScripts, handleVideoKey, moveMedia, openProjectSettings, openRelocateDialog, pasteAttributes, pasteDiffAttrs, pasteDiffRows, pasteElements, patchMedia, pickDiff, selectedDiffList, setCharCell, sortMedia, syncDiffSelection, validCharName,
    } = ctx;

    async function act(name) {
      const t = activeTab();
      switch (name) {
        case 'save': MW.saveProject(); break;
        case 'settings': openProjectSettings(); break;
        case 'import': MW.Dialogs && MW.Dialogs.openImport && MW.Dialogs.openImport(); break;
        case 'export': MW.Dialogs && MW.Dialogs.openExport && MW.Dialogs.openExport(); break;
        case 'exportScripts': exportScripts(); break;
        case 'relocate': openRelocateDialog(); break;
        case 'closeProj': await MW.Home.close();break;
        case 'pro': MW.setMode('pro'); break;
        case 'reload': load(); break;
        case 'newTab': pickNewTab(); break;
        case 'newChar': {
          const v = await MW.native.prompt('新角色名', '新角色', '新增角色');
          if (!v) break;
          if (charGroups().some((g) => g.name === v)) return MW.toast('同名角色已存在', 'warn');
          if (!validCharName(v)) return MW.toast('名字只能用文字/数字/空格/下划线/连字符/点', 'warn');
          addChar(v);
          const id = 'char-' + v;
          if (!S.tabs.some((x) => x.id === id)) S.tabs.push({ id, kind: 'char', name: v });
          S.active = id;
          S.selDiff = { name: v, diff: 'default' };
          S.sel = animMediaOf(v, 'default');
          render();
          MW.toast(`已新增角色「${v}」`, 'ok', 1600);
          break;
        }
        case 'newEp': newEpisode(); break;
        case 'allDiffs': batchCharacters(null);break;
        case 'batchDiff': if(t?.kind==='char')batchCharacters(t.name);break;
        case 'search': render(); break;
        case 'smartFolders': if (t?.kind === 'media' && SmartFolders) SmartFolders.openSmartDialog(t.type); break;
        case 'clear-filter': S.q = ''; S.filter = ''; render(); refocus('#enSearch'); break;
        case 'swap': toggleSwap(); break;
        case 'apply': doApply(); break;
        case 'applyDiff': doApplyDiff(); break;
        case 'preview': previewSound(); break;
        case 'stopPreview': stopAllPlayback(); render(); MW.toast('已停止试听', 'ok', 1200); break;
        case 'openSoundStudio': openSoundStudioWithAudio(); break;
        case 'openAudioMagic': openSoundStudioWithAudio(); break;
        case 'copyName': copyText(S.sel && S.sel.name); break;
        case 'copyPath': {
          const ar = (S.sel && S.sel.args) || {};
          const val = ar.filepath || ar.image || ar.fontfile || ar.eyepath || ar.mouthpath || ar.fg_path || ar.bg_path
            || (Array.isArray(ar.sub_icon) ? ar.sub_icon.join('\n') : ar.sub_icon) || '';
          copyText(String(val || ''));
          break;
        }
        case 'copySyntax': copyText(syntaxFor(S.sel)); break;
        case 'copyAttrs': copyAttributes(); break;
        case 'pasteAttrs': pasteAttributes(); break;
        case 'deleteMedia': {
          const m = S.sel;
          if (!m) return MW.toast('先选一个材料', 'warn');
          if (!await MW.native.confirm(`移除素材「${m.name}」？\n只移除工程里的素材定义，不会删除原文件。引用它的剧本行不会自动改写。`, '移除引用')) return;
          if (deleteMedia(m.name)) {
            S.sel = null;
            render();
            MW.toast(`已移除「${m.name}」的引用，原文件已保留`, 'ok', 1800);
          }
          break;
        }
        case 'dupMedia': {
          const m = S.sel;
          if (!m) return MW.toast('先选一个材料', 'warn');
          const nm = duplicateMedia(m.name);
          if (nm) {
            S.sel = S.media.find((x) => x.name === nm) || null;
            render();
            MW.toast(`已复制为「${nm}」`, 'ok', 1600);
          }
          break;
        }
        case 'newDiff': {
          if (!t || t.kind !== 'char') return;
          const sub = addDiff(t.name, '新建差分');
          if (sub) {
            S.selDiff = { name: t.name, diff: sub };
            S.sel = animMediaOf(t.name, sub);
            render();
            MW.toast(`已新增差分「${sub}」`, 'ok', 1600);
          }
          break;
        }
        case 'delDiff': {
          if (!t || t.kind !== 'char') return;
          const d = S.selDiff ? S.selDiff.diff : 'default';
          if (d === 'default') return MW.toast('默认差分不能删除', 'warn');
          if (!await MW.native.confirm(`删除差分「${t.name}.${d}」？台词引用不会自动删除。`, '删除差分')) return;
          if (deleteCharOrDiff(t.name, d, false)) {
            S.selDiff = { name: t.name, diff: diffsOf(t.name)[0] || 'default' };
            S.sel = animMediaOf(t.name, S.selDiff.diff);
            render();
            MW.toast('差分已删除', 'ok', 1500);
          }
          break;
        }
        case 'delChar': {
          if (!t || t.kind !== 'char') return;
          if (!await MW.native.confirm(`删除整个角色「${t.name}」及其全部差分？台词引用不会自动删除。`, '删除角色')) return;
          if (deleteCharOrDiff(t.name, null, true)) {
            S.tabs = S.tabs.filter((x) => x.id !== 'char-' + t.name);
            S.active = S.tabs.length ? S.tabs[S.tabs.length - 1].id : '';
            S.sel = null; S.selDiff = null;
            render();
            MW.toast('角色已删除', 'ok', 1500);
          }
          break;
        }
        case 'sortByName': sortMedia('name'); break;
        case 'sortByType': sortMedia('type'); break;
        case 'sortByLabel': sortMedia('label'); break;
        case 'fitCanvas': await fitCanvasObject('contain'); break;
        case 'fitCover': await fitCanvasObject('cover'); break;
        case 'fitRestore': await restoreFitCanvas(); break;
        case 'fixPreview': fixPreview(S.sel && S.sel.name); break;
        case 'unfixPreview': unfixPreview(); break;
        case 'canvasFull': S.canvasFull = !S.canvasFull; render(); break;
        case 'moveUp': moveMedia(-1); break;
        case 'moveDown': moveMedia(1); break;
        case 'copyDiff': copyText(diffSyntax()); break;
        case 'undo': MW.undo && MW.undo(); break;
        case 'redo': MW.redo && MW.redo(); break;
        case 'find': { const el = st.root.querySelector('#enSearch'); if (el) el.focus(); break; }
        case 'insertSay': insertLine('[旁白]:新台词'); break;
        case 'insertBg': insertLine('<background>:' + firstOf('Background')); break;
        case 'insertSfx': insertLine('{' + firstOf('Audio') + '}'); break;
        case 'insertWait': insertLine('<wait>:30'); break;
        case 'insertChapter': insertLine('#s 新章节'); break;
        case 'delLine': if (S.lineSel) MW.deleteLine(S.lineSel); break;
        case 'dupLine': if (S.lineSel) MW.duplicateLine(S.lineSel); break;
        case 'copyLine': copyText(MW.CommandZh.show(MW.getLine(S.lineSel || 1) || '')); break;
        case 'charPortrait': MW.setMode('pro'); MW.toast('差分立绘映射在专业模式的角色检查器里配置', 'ok', 1800); break;
        default: break;
      }
    }
    function firstOf(type) {
      const m = S.media.find((x) => x.type === type);
      return m ? m.name : (type === 'Audio' ? '音效' : '背景');
    }
    function insertLine(text) {
      if (!text) return;
      const at = S.lineSel || lineOrOne();
      MW.insertLine(at, text, '插入');
      MW.toast('已插入第 ' + ((MW.S.selection && MW.S.selection.line) || at + 1) + ' 行', 'ok', 1600);
      setTimeout(render, 150);
    }
    function pickNewTab() {
      const opened = S.tabs.filter((x) => x.kind === 'media').map((x) => x.type);
      const next = EDITORS.find((e) => opened.indexOf(e.key) < 0) || EDITORS[0];
      openTab({ id: 'media-' + next.key, kind: 'media', type: next.key });
    }

    function toggleSwap() {
      if (S.swapFrom) { S.swapFrom = null; MW.toast('已取消调换', 'ok', 1200); render(); return; }
      if (!S.sel) return MW.toast('先选第一个材料，再点调换', 'warn');
      S.swapFrom = S.sel;
      MW.toast('已选「' + S.sel.name + '」，再点另一个材料完成调换', 'ok', 2200);
      render();
    }
    function doSwap(a, b) {
      S.swapFrom = null;
      if (!a || !b || a.name === b.name) return;
      const pa = a.args.pos, pb = b.args.pos;
      const sa = a.args.scale, sb = b.args.scale;
      patchMedia(a.name, { pos: pb || [0, 0], scale: sb == null ? 1 : sb }, '调换');
      patchMedia(b.name, { pos: pa || [0, 0], scale: sa == null ? 1 : sa }, '调换');
      MW.toast('已调换「' + a.name + '」与「' + b.name + '」的位置', 'ok', 2000);
    }

    function switchVariant(type, label) {
      if (!type) return MW.toast(`「${label}」在当前内核里还没有对应类型`, 'warn', 2200);
      if (!S.sel) return MW.toast('先选一个材料', 'warn');
      const t = activeTab();
      const list = (VARIANTS[t && t.type]) || [];
      const sameType = list.length && list.every((v) => v.t === list[0].t);
      if (sameType) {
        patchMedia(S.sel.name, { anchor: label }, '切换' + label);
        MW.toast('已切换到「' + label + '」', 'ok', 1500);
        render();
        return;
      }
      if (S.sel.type === type) return MW.toast('已经是' + label, 'ok', 1200);
      const old = S.sel.type;
      const keepName = S.sel.name;
      patchMedia(keepName, { __type: type }, `改为${label}`);
      // 类型变了 → 切到目标页签，选中保持
      const ed = (TYPE_META[type] || {}).editor;
      if (ed) {
        const id = 'media-' + ed;
        if (!S.tabs.some((x) => x.id === id)) S.tabs.push({ id, kind: 'media', type: ed });
        S.active = id;
        S.sel = S.media.find((m) => m.name === keepName) || null;
      }
      MW.toast(`已从 ${old} 改为 ${type}`, 'ok', 1800);
      render();
    }

    function stepValue(key, delta) {
      const t = activeTab();
      if (t && t.kind === 'char' && ['SpeechRate', 'PitchRate'].includes(key)) {
        const d = S.selDiff ? S.selDiff.diff : 'default';
        const cur = Number(charField(t.name, d, key) || 0);
        const next = Math.max(-500, Math.min(500, Math.round(cur + delta)));
        setCharCell(t.name, d, key, String(next));
        render();
        return;
      }
      const m = S.sel;
      if (!m) return;
      const def = key === 'interactive_scale' ? 1 : 0;
      const cur = Number(m.args[key] == null ? def : m.args[key]);
      let next = Math.round((cur + delta) * 1000) / 1000;
      if (key === 'interactive_scale') next = Math.max(0.02, next);
      patchMedia(m.name, { [key]: next }, '调整' + key);
      render();
    }




    function doApply() {
      const m = S.sel;
      if (!m) return;
      const cmd = syntaxFor(m);
      if (!cmd) {
        if (m.type === 'FreePos') return MW.toast('位置材料可在专业模式绑定给角色', 'ok', 1800);
        if (TYPE_META[m.type] && TYPE_META[m.type].label === '字体') {
          return MW.toast('字体材料在专业模式的检查器里设为主文本', 'ok', 2000);
        }
        return MW.toast('这个类型不支持一键插入', 'warn');
      }
      if (m.type === 'Audio') previewSound();
      const at = S.lineSel || lineOrOne();
      MW.insertLine(at, cmd, '插入' + (TYPE_META[m.type] || {}).label);
      S.lineSel = (MW.S.selection && MW.S.selection.line) || at + 1;
      MW.toast(`已插入第 ${S.lineSel} 行：${cmd}`, 'ok', 2200);
      setTimeout(render, 150);
    }
    function doApplyDiff() {
      if (!S.selDiff) return;
      const cmd = diffSyntax();
      const at = S.lineSel || lineOrOne();
      MW.insertLine(at, cmd, '插入立绘差分');
      S.lineSel = (MW.S.selection && MW.S.selection.line) || at + 1;
      MW.toast(`已插入第 ${S.lineSel} 行：${cmd}`, 'ok', 2200);
      setTimeout(render, 150);
    }
    function syntaxFor(m) {
      if (!m) return '';
      if (m.type === 'Background') return `<background>:${m.name}`;
      if (m.type === 'Animation') return `<animation>:${m.name}`;
      if (m.type === 'Bubble') return `<bubble>:${m.name}`;
      if (m.type === 'BGM') return `<BGM>:${m.name}`;
      if (m.type === 'Audio') return `{${m.name}}`;
      return '';
    }
    function diffSyntax() {
      if (!S.selDiff) return '';
      const m = animMediaOf(S.selDiff.name, S.selDiff.diff);
      return `<animation>:${m ? m.name : S.selDiff.name + '_' + S.selDiff.diff}`;
    }

    function mediaPreviewActive() {
      if (st.previewAudio && !st.previewAudio.paused && !st.previewAudio.ended) return true;
      if (st.root && [...st.root.querySelectorAll('video')].some((v) => !v.paused && !v.ended)) return true;
      return !!(MW.S && MW.S.playing);
    }
    function stopAllPlayback() {
      if (st.previewAudio) {
        try { st.previewAudio.pause(); st.previewAudio.currentTime = 0; } catch (e) {}
        st.previewAudio = null;
      }
      if (st.root) st.root.querySelectorAll('video').forEach((v) => {
        if (!v.paused) { try { v.pause(); v.currentTime = 0; } catch (e) {} }
      });
      if (MW.S && MW.S.playing) { try { MW.pause?.(); } catch (e) {} }
      try { MW.Sound?.stopAudition?.(); } catch (e) {}
      try { MW.Sound?.cancelSpeak?.(); } catch (e) {}
      try { MW.Sound?.setPlaying?.(false); } catch (e) {}
    }
    function previewSound() {
      const p = S.sel && (S.sel.args.filepath || S.sel.args.audio);
      if (!p) return MW.toast('这个材料没有音频文件', 'warn');
      const url = MW.assetURL(p) || MW.assetURL(S.sel.name);
      const playable = /^(?:blob:|https?:|data:|\/api\/asset)/i.test(url) || /\.(wav|mp3|ogg|opus|flac|aac|m4a|wma|aiff|aif|m4b)$/i.test(p) || MW.isFilePath(p);
      if (!url || !playable) return MW.toast('这个素材没有可播放文件', 'warn');
      if (st.previewAudio) { try { st.previewAudio.pause(); } catch (e) {} st.previewAudio = null; }
      const a = new Audio(url);
      st.previewAudio = a;
      a.addEventListener('ended', () => { if (st.previewAudio === a) st.previewAudio = null; }, { once: true });
      const mediaGain = MW.mediaVolumeGain ? MW.mediaVolumeGain(S.sel.name) : 1;
      a.volume = Math.max(0, Math.min(1, (MW.S.volume != null ? MW.S.volume : 0.7) * mediaGain));
      a.play().catch(() => {
        if (st.previewAudio === a) st.previewAudio = null;
        MW.toast('浏览器拦截了播放，先点一下页面再试', 'warn');
      });
      MW.toast('正在试听：' + S.sel.name, 'ok', 1400);
    }

    function copyText(text) {
      if (!text) return MW.toast('没有可复制的内容', 'warn');
      MW.Shared.copyText(text).then((ok) => {
        if (ok) MW.toast('已复制：' + (text.length > 28 ? text.slice(0, 28) + '…' : text), 'ok', 1400);
        else MW.toast('复制失败', 'err');
      });
    }


    /* ---------------- 键盘 ---------------- */
    async function onKey(e) {
      if (e.defaultPrevented || e.isComposing || e.keyCode===229 || document.body.dataset.guide==='1' || e.target.closest?.('.rgl-rail,.rgl-popup,.rgl-findbar')) return;
      if (!st.root || MW.Home.active || MW.S.mode !== 'normal') return;
      if(document.querySelector('#modalRoot.open, #nativeDialogRoot .native-dialog, #attrDlgHost:not([hidden]):not(:empty), #mwRelink[open], [data-modal-overlay]'))return;
      const t0 = activeTab();
      const tag = (e.target && e.target.tagName) || '';
      if (e.key === 'Escape' && st.drag) {
        e.preventDefault(); e.stopPropagation();
        if (st.drag.el) st.drag.el.classList.remove('dragging');
        st.drag = null; refreshCanvasOnly(); return;
      }
      if (handleVideoKey(e, t0)) return;
      if (tag === 'INPUT' || tag === 'TEXTAREA' || (e.target && e.target.isContentEditable)) return;
      if (e.key === 'F2' && !e.ctrlKey && !e.altKey && !e.metaKey) {
        if (t0?.kind === 'media' && S.selFolder && Folders) { e.preventDefault(); void Folders.renameFolder(t0.type, S.selFolder); return; }
        if (t0?.kind === 'media' && S.sel) { e.preventDefault(); void act('rename'); return; }
        if (t0?.kind === 'char' && S.selDiff) { e.preventDefault(); void act('renameDiff'); return; }
      }
      if (e.key === 'Escape') {
        if(t0?.kind==='char' && pickedDiffs.size){clearDiffPicks();render();return;}
        if(t0?.kind==='media' && Array.isArray(S.multi) && S.multi.length > 1){S.multi=S.sel?[S.sel.name]:[];render();return;}
        if (S.canvasFull) { S.canvasFull = false; render(); return; }
        if (S.pickPos) { S.pickPos = false; render(); }
        if (S.swapFrom) { S.swapFrom = null; render(); }
        return;
      }
      // 官方 IPW：方向键微调选中交互点（Shift=100 / Ctrl=10 / 默认=1）
      if(t0?.kind==='char'&&(e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='a'){
        e.preventDefault();syncDiffSelection();
        for(const d of diffsOf(t0.name))pickedDiffs.add(diffId(t0.name,d));
        render();return;
      }
      if (S.ipwSel && ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.key)) {
        const multi = e.shiftKey ? 100 : (e.ctrlKey || e.metaKey ? 10 : 1);
        const dv = { ArrowUp: [0, -multi], ArrowDown: [0, multi], ArrowLeft: [-multi, 0], ArrowRight: [multi, 0] }[e.key];
        if (ipwRefine(dv)) { e.preventDefault(); return; }
      }
      if (e.metaKey || e.ctrlKey || e.altKey) {
        if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 's') { e.preventDefault(); MW.saveProject(); return; }
        if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'z') { e.preventDefault(); if (e.shiftKey) MW.redo && MW.redo(); else MW.undo && MW.undo(); return; }
        if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'y') { e.preventDefault(); MW.redo && MW.redo(); return; }
        const mediaTab = t0 && t0.kind === 'media';
        // 固定预览统一使用 Ctrl+Alt+E / Ctrl+Alt+Q，不再占用全局导出键 Ctrl+E
        if (mediaTab && (e.ctrlKey || e.metaKey) && e.altKey && String(e.key).toLowerCase() === 'e') {
          e.preventDefault();
          fixPreview(S.sel && S.sel.name);
          return;
        }
        if (mediaTab && (e.ctrlKey || e.metaKey) && e.altKey && String(e.key).toLowerCase() === 'q') {
          e.preventDefault();
          unfixPreview();
          return;
        }
        if (e.altKey && !e.ctrlKey && String(e.key).toLowerCase() === 'v') {
          e.preventDefault();
          if (t0?.kind === 'char') pasteDiffAttrs(t0.name, selectedDiffList(t0.name));
          else pasteAttributes();
          return;
        }
        if ((e.ctrlKey || e.metaKey) && String(e.key).toLowerCase() === 'c' && t0?.kind === 'char') { e.preventDefault(); copyDiffRows(t0.name); return; }
        if ((e.ctrlKey || e.metaKey) && String(e.key).toLowerCase() === 'v' && t0?.kind === 'char') {
          e.preventDefault();
          const cur = S.selDiff && S.selDiff.name === t0.name ? S.selDiff.diff : (diffsOf(t0.name)[0] || 'default');
          pasteDiffRows(t0.name, cur, false);
          return;
        }
        if ((e.ctrlKey || e.metaKey) && String(e.key).toLowerCase() === 'c' && mediaTab) { e.preventDefault(); copyElements(); return; }
        if ((e.ctrlKey || e.metaKey) && String(e.key).toLowerCase() === 'v' && mediaTab) { e.preventDefault(); pasteElements(); return; }
        if ((e.ctrlKey || e.metaKey) && String(e.key).toLowerCase() === 'a' && mediaTab) {
          e.preventDefault(); S.multi = (shownMediaOf ? shownMediaOf(t0) : mediaOf(t0)).map((m) => m.name); render(); return;
        }
        if (e.ctrlKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown') && mediaTab) {
          e.preventDefault(); moveMedia(e.key === 'ArrowUp' ? -1 : 1); return;
        }
        return;
      }
      const t = activeTab();
      if (e.key === 'Delete' && t && t.kind === 'char') {
        e.preventDefault();
        void deleteDiffs(t.name, selectedDiffList(t.name));
        return;
      }
      if (e.key === 'Delete' && t && t.kind === 'media' && S.selFolder && Folders) {
        e.preventDefault();
        void Folders.deleteFolder(t.type, S.selFolder);
        return;
      }
      if (e.key === 'Delete' && t && t.kind === 'media' && (S.sel || (S.multi && S.multi.length))) {
        e.preventDefault();
        const targets = (Array.isArray(S.multi) && S.multi.length > 1) ? [...new Set(S.multi)] : (S.sel ? [S.sel.name] : []);
        if (!targets.length) return;
        const msg = targets.length > 1 ? `删除选中的 ${targets.length} 个素材？` : `删除素材「${targets[0]}」？`;
        if (await MW.native.confirm(msg + '\n只移除工程里的素材定义，不会删除原文件。引用它们的剧本行不会自动改写。', '移除引用')) {
          let removed = 0;
          for (const nm of targets) if (deleteMedia(nm)) removed++;
          S.sel = null; S.multi = [];
          render();
          if (removed) MW.toast(`已移除 ${removed} 个素材引用，原文件已保留`, 'ok', 1600);
        }
        return;
      }
      if (e.key === 'Tab' && t && t.kind === 'media') {
        e.preventDefault(); S.canvasFull = !S.canvasFull;
        render();
        return;
      }
      if (e.key === '/') { e.preventDefault(); const s = st.root.querySelector('#enSearch'); if (s) s.focus(); return; }
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        if (t && t.kind === 'script') {
          const ed = st.normEditor;
          if (!ed || e.target.closest?.('button,select,[role=tab]')) return;
          ed.selectLine((ed.getLine()||1)+(e.key==='ArrowDown'?1:-1));
          e.preventDefault(); return;
        }
        const list = t && t.kind === 'char' ? diffsOf(t.name) : (shownMediaOf ? shownMediaOf(t) : mediaOf(t));
        if (!list || !list.length) return;
        const curName = S.sel ? S.sel.name : '';
        let idx = 0;
        if (t.kind === 'char') idx = Math.max(0, diffsOf(t.name).indexOf(S.selDiff ? S.selDiff.diff : ''));
        else idx = Math.max(0, list.findIndex((m) => m.name === curName));
        const nx = Math.max(0, Math.min(list.length - 1, idx + (e.key === 'ArrowDown' ? 1 : -1)));
        if (t.kind === 'char') {
          pickDiff(t.name,nx,e);e.preventDefault();return;
        } else {
          S.sel = list[nx];
          S.multi = S.sel ? [S.sel.name] : [];
        }
        render();
        st.root.querySelector(`[data-card="${nx}"]`)?.scrollIntoView({ block: 'nearest' });
        e.preventDefault();
        return;
      }
      if (e.key === 'Enter') { if (t && t.kind === 'char') doApplyDiff(); else doApply(); e.preventDefault(); }
    }


    return { act, firstOf, insertLine, pickNewTab, toggleSwap, doSwap, switchVariant, stepValue, doApply, doApplyDiff, syntaxFor, diffSyntax, mediaPreviewActive, stopAllPlayback, previewSound, copyText, onKey };
  }

  MW.Features.EchoNormal.createNormalActions = createNormalActions;
})();
