/* Layer: feature (echo-normal)
 * Responsibility: DOM event binding for the Echo Normal mode workspace (`bind`).
 * Depends on: injected callbacks/state ctx from echo-normal.js controller.
 * Exposes: MW.Features.EchoNormal.createBindEvents(ctx) -> { bind }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createBindEvents(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      S, TYPE_META, MEDIA_DEFAULTS, EDITORS, NEW_BUTTONS, Folders, getRoot,
      openTab, openEpisode, openEpisodeMenu, syncLeftState, render,
      mediaOf, shownMediaOf, diffsOf, closeTab, openTabMenu, act, batchCharacters,
      activeTab, doSwap, mediaPreviewActive, stopAllPlayback, previewSound,
      openCardMenu, bindDiffCards, bindVideo, INLINE_VALUE_ACT,
      startInlineValueEdit, editAction, copyText, setCharMedia, patchMedia,
      fxStrokesOf, fxRgba, audioMagicFor, stepValue, batchAdd,
      openSpine, openLive2D, filePickerSpec, importMediaPaths, addMedia,
      refocus, bindCanvas, revealInlineOnly,
    } = ctx;

    /* ---------------- 交互绑定 ---------------- */
    function bind() {
      const root = getRoot();
      if (!root) return;
      root.querySelectorAll('[data-open]').forEach((b) => {
        b.onclick = () => {
          const id = b.dataset.open;
          if (id.indexOf('media-') === 0) openTab({ id, kind: 'media', type: id.slice(6) });
          else if (id.indexOf('char-') === 0) openTab({ id, kind: 'char', name: id.slice(5) });
          else if (id.indexOf('script-') === 0) openEpisode(id.slice(7));
        };
        if (b.classList.contains('en-file') && b.dataset.scriptFile) {
          b.oncontextmenu = (e) => {
            e.preventDefault(); e.stopPropagation();
            openEpisodeMenu(e, b.dataset.scriptFile);
          };
        }
      });
      root.querySelectorAll('[data-fold]').forEach((b) => {
        b.onclick = () => {
          const k = b.dataset.fold;
          S.fold[k] = !S.fold[k];
          syncLeftState();
        };
      });
      root.querySelectorAll('[data-gfold]').forEach((b) => {
        b.onclick = () => {
          const k = b.dataset.gfold;
          S.groupFold[k] = !S.groupFold[k];
          render();
        };
      });
      const tabMemo = S._tabMemo || (S._tabMemo = new Map());
      root.querySelectorAll('[data-tab]').forEach((b) => {
        b.onclick = (e) => {
          if (e.target.closest('[data-close]')) return;
          if (S.active) tabMemo.set(S.active, { selName: S.sel?.name || '', selDiff: S.selDiff ? { ...S.selDiff } : null, multi: [...(S.multi || [])] });
          const nextId = b.dataset.tab;
          S.active = nextId; S.menu = null;
          const memo = tabMemo.get(nextId);
          const tab = S.tabs.find((x) => x.id === nextId);
          if (memo && tab?.kind === 'media') {
            S.sel = S.media.find((m) => m.name === memo.selName) || mediaOf(tab)[0] || null;
            S.multi = (memo.multi || []).filter((n) => S.media.some((m) => m.name === n));
            S.selDiff = null;
          } else if (memo && tab?.kind === 'char') {
            S.selDiff = memo.selDiff && diffsOf(tab.name).includes(memo.selDiff.diff) ? memo.selDiff : null;
            S.sel = null;
          } else if (tab?.kind === 'media') {
            S.sel = mediaOf(tab)[0] || null; S.selDiff = null;
          } else {
            S.sel = null; S.selDiff = null;
          }
          render();
        };
        b.addEventListener('auxclick', (e) => {
          if (e.button === 1) { e.preventDefault(); e.stopPropagation(); closeTab(b.dataset.tab); }
        });
        b.oncontextmenu = (e) => {
          e.preventDefault(); e.stopPropagation();
          openTabMenu(e, b.dataset.tab);
        };
      });
      root.querySelectorAll('.en-type[data-open^="media-"]').forEach((b) => {
        b.oncontextmenu = (e) => {
          e.preventDefault(); e.stopPropagation();
          const typeKey = b.dataset.open.slice(6);
          const ed = EDITORS.find((x) => x.key === typeKey);
          const news = (NEW_BUTTONS[typeKey] || []).map((v) => ({
            label: `新增${v.n}`, icon: 'plus',
            action: () => {
              openTab({ id: 'media-' + typeKey, kind: 'media', type: typeKey });
              const btn = root.querySelector(`[data-newmedia="${v.t}"]`);
              if (btn) btn.click();
            },
          }));
          MW.showContext(e.clientX, e.clientY, [
            { label: `打开「${ed?.label || typeKey}」`, icon: ed?.icon || 'layers', action: () => openTab({ id: 'media-' + typeKey, kind: 'media', type: typeKey }) },
            ...(news.length ? [{ sep: true }, ...news] : []),
          ]);
        };
      });
      root.querySelectorAll('.en-char[data-open^="char-"]').forEach((b) => {
        b.oncontextmenu = (e) => {
          e.preventDefault(); e.stopPropagation();
          const cname = b.dataset.open.slice(5);
          MW.showContext(e.clientX, e.clientY, [
            { label: `打开角色「${cname}」`, icon: 'user', action: () => openTab({ id: 'char-' + cname, kind: 'char', name: cname }) },
            { label: '新增角色差分', icon: 'plus', action: () => { openTab({ id: 'char-' + cname, kind: 'char', name: cname }); void act('newDiff'); } },
            { label: '跨角色总表', icon: 'list-checks', action: () => batchCharacters(null) },
            { sep: true },
            { label: '删除角色', icon: 'trash', danger: true, action: () => { openTab({ id: 'char-' + cname, kind: 'char', name: cname }); void act('delChar'); } },
          ]);
        };
      });
      root.querySelectorAll('.en-grid-wrap').forEach((gw) => {
        gw.oncontextmenu = (e) => {
          if (e.target.closest('.en-card, .en-video-card')) return;
          const t = activeTab();
          if (!t || t.kind !== 'media') return;
          e.preventDefault(); e.stopPropagation();
          const curFolder = Folders ? Folders.currentFolder(t.type) : null;
          const items = [];
          if (Folders) {
            items.push({ label: '新建文件夹', icon: 'folder', action: () => void Folders.createFolder(t.type) });
            items.push({ label: '智能整理文件夹…', icon: 'sparkle', action: () => act('smartFolders') });
            if (curFolder) {
              items.push({ label: '返回上一级', icon: 'chevron-left', action: () => Folders.closeFolder(t.type) });
              items.push({ label: '重命名当前文件夹', icon: 'pencil-line', action: () => void Folders.renameFolder(t.type, curFolder.id) });
              items.push({ label: '解散当前文件夹（保留立绘）', icon: 'boxes', action: () => void Folders.dissolveFolder(t.type, curFolder.id) });
              items.push({ label: `删除当前文件夹（含 ${curFolder.items.length} 项引用）`, icon: 'trash', danger: true, action: () => void Folders.deleteFolder(t.type, curFolder.id) });
            }
            items.push({ sep: true });
          }
          items.push(
            { label: '按名称排序', icon: 'filter', action: () => act('sortByName') },
            { label: '按类型排序', icon: 'filter', action: () => act('sortByType') },
            { label: '按标签色排序', icon: 'filter', action: () => act('sortByLabel') },
            { sep: true },
            { label: '刷新媒体库', icon: 'refresh', action: () => act('reload') },
            { label: '新开媒体页签', icon: 'plus', action: () => act('newTab') },
          );
          MW.showContext(e.clientX, e.clientY, items);
        };
      });
      root.querySelectorAll('[data-folder-back]').forEach((b) => {
        b.onclick = () => Folders?.closeFolder(b.dataset.folderBack);
      });
      root.querySelectorAll('[data-folder-act]').forEach((b) => {
        b.onclick = () => {
          const t = activeTab();
          if (!t || !Folders) return;
          const fid = b.dataset.folderId;
          const fa = b.dataset.folderAct;
          if (fa === 'rename') void Folders.renameFolder(t.type, fid);
          else if (fa === 'dissolve') void Folders.dissolveFolder(t.type, fid);
          else if (fa === 'delete') void Folders.deleteFolder(t.type, fid);
        };
      });
      root.querySelectorAll('[data-folder-card]').forEach((b) => {
        const fid = b.dataset.folderCard;
        const typeKey = b.dataset.folderType;
        b.onclick = () => {
          S.selFolder = fid;
          S.sel = null;
          S.multi = [];
          render();
        };
        b.ondblclick = () => Folders?.openFolder(typeKey, fid);
        b.oncontextmenu = (e) => {
          e.preventDefault();
          e.stopPropagation();
          Folders?.openFolderMenu(e, typeKey, fid);
        };
        b.ondragover = (e) => {
          if (!e.dataTransfer?.types?.includes('application/x-mw-en-media')) return;
          e.preventDefault();
          e.dataTransfer.dropEffect = 'move';
          b.classList.add('drop-over');
        };
        b.ondragleave = () => b.classList.remove('drop-over');
        b.ondrop = (e) => {
          b.classList.remove('drop-over');
          const raw = e.dataTransfer?.getData('application/x-mw-en-media');
          if (!raw || !Folders) return;
          e.preventDefault();
          e.stopPropagation();
          let names = [];
          try { names = JSON.parse(raw); } catch { return; }
          if (Array.isArray(names) && names.length) Folders.moveToFolder(typeKey, names, fid);
        };
      });
      root.querySelectorAll('[data-open-anim-picker]').forEach((b) => {
        b.onclick = (e) => {
          e.stopPropagation();
          Folders?.openAnimPicker(b, {
            charName: b.dataset.char || '',
            diff: b.dataset.diff || 'default',
            currentAnim: b.dataset.cur || 'NA',
          });
        };
      });
      root.querySelectorAll('[data-close]').forEach((b) => {
        b.onclick = (e) => { e.stopPropagation(); closeTab(b.dataset.close); };
      });
      root.querySelectorAll('[data-card]').forEach((b) => {
        const i = Number(b.dataset.card);
        const t = activeTab();
        const visibleList = () => (typeof shownMediaOf === 'function' ? shownMediaOf(t) : mediaOf(t));
        b.ondragstart = (e) => {
          const picked = visibleList()[i] || null;
          if (!picked || !e.dataTransfer) return;
          const names = (Array.isArray(S.multi) && S.multi.length > 1 && S.multi.includes(picked.name))
            ? S.multi.slice()
            : [picked.name];
          e.dataTransfer.setData('application/x-mw-en-media', JSON.stringify(names));
          e.dataTransfer.effectAllowed = 'move';
        };
        b.onclick = (e) => {
          const list = visibleList();
          const picked = list[i] || null;
          S.selFolder = null;
          // 官方容器多选：Ctrl/⌘ 加减选，Shift 连选
          if ((e.ctrlKey || e.metaKey) && picked) {
            const ix = S.multi.indexOf(picked.name);
            if (ix >= 0) S.multi.splice(ix, 1); else S.multi.push(picked.name);
            S.sel = picked; S.selDiff = null; render();
            return;
          }
          if (e.shiftKey && picked && S.multi.length) {
            const names = list.map((m) => m.name);
            const start = names.indexOf(S.multi[S.multi.length - 1]);
            const end = names.indexOf(picked.name);
            if (start >= 0 && end >= 0) {
              S.multi = names.slice(Math.min(start, end), Math.max(start, end) + 1);
            }
            S.sel = picked; render();
            return;
          }
          S.multi = picked ? [picked.name] : [];
          S.sel = picked; S.selDiff = null; S.pickPos = false;
          if (S.swapFrom && S.swapFrom !== S.sel) doSwap(S.swapFrom, S.sel);
          render();
        };
        // 双击媒体库卡片=预览试听/预览画面，不往剧本里插入任何行；再双击停止当前所有播放。
        b.ondblclick = () => {
          if (mediaPreviewActive()) { stopAllPlayback(); MW.toast('已停止所有播放', 'ok', 1400); return; }
          const m = visibleList()[i] || null;
          S.selFolder = null;
          S.sel = m; S.selDiff = null;
          if (m && (m.type === 'Audio' || m.type === 'BGM')) { render(); previewSound(); return; }
          render();
        };
        b.oncontextmenu = (e) => {
          e.preventDefault();
          const m = visibleList()[i] || null;
          S.selFolder = null;
          S.sel = m;
          openCardMenu(e);
        };
      });
      bindDiffCards(root);
      bindVideo();
      root.querySelectorAll('[data-edit]').forEach((b) => {
        b.onclick = () => {
          const action = b.dataset.edit;
          if (INLINE_VALUE_ACT(action)) {
            const row = b.closest('.en-row');
            const val = row && row.querySelector('.val[data-val-act]');
            if (val) { startInlineValueEdit(val, action); return; }
          }
          editAction(action);
        };
      });
      root.querySelectorAll('.en-row .val[data-val-act], .en-row .val[data-copy-val]').forEach((vEl) => {
        vEl.onclick = (e) => {
          if ((e.altKey || !vEl.dataset.valAct) && vEl.dataset.copyVal !== undefined) {
            copyText(vEl.dataset.copyVal);
            return;
          }
          if (vEl.dataset.valAct) {
            if (INLINE_VALUE_ACT(vEl.dataset.valAct)) startInlineValueEdit(vEl, vEl.dataset.valAct);
            else editAction(vEl.dataset.valAct);
          }
        };
      });
      root.querySelectorAll('[data-set]').forEach((sel) => {
        sel.onchange = () => {
          const tC = activeTab();
          if (tC && tC.kind === 'char' && sel.dataset.kind === 'charmedia') {
            const d = S.selDiff ? S.selDiff.diff : 'default';
            setCharMedia(tC.name, d, sel.dataset.set, sel.value);
            render();
            return;
          }
          const m = S.sel;
          if (!m) return;
          const k = sel.dataset.set;
          let v = sel.value;
          if (sel.dataset.kind === 'bool') v = v === 'true';
          else if (sel.dataset.kind === 'num') v = Number(v);
          else if (sel.dataset.kind === 'ref') v = v ? v : null;
          if (JSON.stringify(m.args[k]) === JSON.stringify(v)) return;
          patchMedia(m.name, { [k]: v }, '设置' + k);
          render();
        };
      });
      /* 混合选项：下拉框切换面板 + 多重描边/投影/外发光/混合模式编辑 */
      root.querySelectorAll('[data-mix-panel]').forEach((sel) => {
        sel.onchange = () => {
          const m = S.sel; if (!m) return;
          S.mixPanel[m.name] = sel.value;
          render();
        };
      });
      const mixPatch = (patch, label) => {
        const m = S.sel; if (!m) return;
        patchMedia(m.name, patch, label || '修改混合选项');
        render();
      };
      root.querySelectorAll('[data-mix-stroke-color]').forEach((el) => {
        el.onchange = () => {
          const m = S.sel; if (!m) return;
          const strokes = fxStrokesOf(m.args), i = Number(el.dataset.mixStrokeColor);
          if (!strokes[i]) return;
          const hex = el.value.replace('#', ''), rgb = [parseInt(hex.slice(0, 2), 16), parseInt(hex.slice(2, 4), 16), parseInt(hex.slice(4, 6), 16)];
          strokes[i][0] = rgb.concat([strokes[i][0][3] == null ? 255 : strokes[i][0][3]]);
          mixPatch({ fx_strokes: strokes }, '设置描边颜色');
        };
      });
      const mixStrokeNum = (attr, idx) => {
        root.querySelectorAll(`[${attr}]`).forEach((el) => {
          el.onchange = () => {
            const m = S.sel; if (!m) return;
            const strokes = fxStrokesOf(m.args), i = Number(el.getAttribute(attr));
            if (!strokes[i]) return;
            const n = Number(el.value);
            if (!Number.isFinite(n)) { render(); return; }
            strokes[i][idx] = idx === 1 ? Math.max(0, Math.min(128, n)) : Math.max(0, Math.min(100, n));
            mixPatch({ fx_strokes: strokes }, '调整多重描边');
          };
        });
      };
      mixStrokeNum('data-mix-stroke-width', 1);
      mixStrokeNum('data-mix-stroke-opacity', 3);
      root.querySelectorAll('[data-mix-stroke-proj]').forEach((el) => {
        el.onchange = () => {
          const m = S.sel; if (!m) return;
          const strokes = fxStrokesOf(m.args), i = Number(el.dataset.mixStrokeProj);
          if (!strokes[i]) return;
          strokes[i][2] = el.value;
          mixPatch({ fx_strokes: strokes }, '调整描边方向');
        };
      });
      root.querySelectorAll('[data-mix-stroke-del]').forEach((b) => {
        b.onclick = () => {
          const m = S.sel; if (!m) return;
          const strokes = fxStrokesOf(m.args), i = Number(b.dataset.mixStrokeDel);
          strokes.splice(i, 1);
          mixPatch({ fx_strokes: strokes.length ? strokes : null }, '删除描边');
        };
      });
      root.querySelectorAll('[data-mix-stroke-add]').forEach((b) => {
        b.onclick = () => {
          const m = S.sel; if (!m) return;
          const a = m.args || {}, strokes = fxStrokesOf(a);
          if (strokes.length >= 8) return MW.toast('最多叠加 8 层描边', 'warn');
          const col = fxRgba(a.edge_color, [255, 255, 255, 255]);
          strokes.push([col, Math.max(2, Number(a.edge_width) || 4), 'C', 100]);
          mixPatch({ fx_strokes: strokes }, '添加描边');
        };
      });
      root.querySelectorAll('[data-mix-reset]').forEach((b) => {
        b.onclick = () => {
          const m = S.sel; if (!m) return;
          mixPatch({ fx_strokes: null, fx_shadow: null, fx_glow: null, fx_blend: null, fx_opacity: null }, '重置混合选项');
        };
      });
      root.querySelectorAll('[data-mix-shadow-toggle]').forEach((el) => {
        el.onchange = () => {
          const m = S.sel; if (!m) return;
          mixPatch({ fx_shadow: el.checked ? [[0, 0, 0, 180], 4, 4, 6, 100] : null }, '切换投影');
        };
      });
      root.querySelectorAll('[data-mix-shadow-color]').forEach((el) => {
        el.onchange = () => {
          const m = S.sel; if (!m) return;
          const cur = Array.isArray(m.args.fx_shadow) ? [...m.args.fx_shadow] : [[0, 0, 0, 180], 4, 4, 6, 100];
          const hex = el.value.replace('#', ''), rgb = [parseInt(hex.slice(0, 2), 16), parseInt(hex.slice(2, 4), 16), parseInt(hex.slice(4, 6), 16)];
          cur[0] = rgb.concat([fxRgba(cur[0], [0, 0, 0, 180])[3]]);
          mixPatch({ fx_shadow: cur }, '设置投影颜色');
        };
      });
      root.querySelectorAll('[data-mix-shadow]').forEach((el) => {
        el.onchange = () => {
          const m = S.sel; if (!m) return;
          const cur = Array.isArray(m.args.fx_shadow) ? [...m.args.fx_shadow] : [[0, 0, 0, 180], 4, 4, 6, 100];
          const n = Number(el.value);
          if (!Number.isFinite(n)) { render(); return; }
          const idx = Number(el.dataset.mixShadow);
          cur[idx] = idx === 3 ? Math.max(0, Math.min(128, n)) : idx === 4 ? Math.max(0, Math.min(100, n)) : n;
          mixPatch({ fx_shadow: cur }, '调整投影');
        };
      });
      root.querySelectorAll('[data-mix-glow-toggle]').forEach((el) => {
        el.onchange = () => {
          const m = S.sel; if (!m) return;
          mixPatch({ fx_glow: el.checked ? [[255, 255, 255, 200], 8, 100] : null }, '切换外发光');
        };
      });
      root.querySelectorAll('[data-mix-glow-color]').forEach((el) => {
        el.onchange = () => {
          const m = S.sel; if (!m) return;
          const cur = Array.isArray(m.args.fx_glow) ? [...m.args.fx_glow] : [[255, 255, 255, 200], 8, 100];
          const hex = el.value.replace('#', ''), rgb = [parseInt(hex.slice(0, 2), 16), parseInt(hex.slice(2, 4), 16), parseInt(hex.slice(4, 6), 16)];
          cur[0] = rgb.concat([fxRgba(cur[0], [255, 255, 255, 200])[3]]);
          mixPatch({ fx_glow: cur }, '设置发光颜色');
        };
      });
      root.querySelectorAll('[data-mix-glow]').forEach((el) => {
        el.onchange = () => {
          const m = S.sel; if (!m) return;
          const cur = Array.isArray(m.args.fx_glow) ? [...m.args.fx_glow] : [[255, 255, 255, 200], 8, 100];
          const n = Number(el.value);
          if (!Number.isFinite(n)) { render(); return; }
          const idx = Number(el.dataset.mixGlow);
          cur[idx] = idx === 1 ? Math.max(0, Math.min(128, n)) : Math.max(0, Math.min(100, n));
          mixPatch({ fx_glow: cur }, '调整外发光');
        };
      });
      root.querySelectorAll('[data-mix-blend]').forEach((el) => {
        el.onchange = () => mixPatch({ fx_blend: el.value }, '设置混合模式');
      });
      root.querySelectorAll('[data-mix-opacity]').forEach((el) => {
        el.onchange = () => {
          const n = Number(el.value);
          if (!Number.isFinite(n)) { render(); return; }
          mixPatch({ fx_opacity: Math.max(0, Math.min(100, Math.round(n))) }, '设置不透明度');
        };
      });
      root.querySelectorAll('[data-audio-magic]').forEach((sel) => {
        sel.onchange = () => {
          const am = audioMagicFor(S.sel?.name || '');
          am[sel.dataset.audioMagic] = sel.value;
          render();
        };
      });
      root.querySelectorAll('[data-step]').forEach((b) => {
        b.onclick = () => stepValue(b.dataset.step, Number(b.dataset.dir) * Number(b.dataset.by || 1));
      });
      root.querySelectorAll('[data-batch-media]').forEach((b) => b.onclick = () => batchAdd(b.dataset.batchMedia));
      root.querySelectorAll('[data-sp-edit]').forEach((b) => b.onclick = () => openSpine(S.sel));
      root.querySelectorAll('[data-l2d-edit]').forEach((b) => b.onclick = () => openLive2D(S.sel));
      root.querySelectorAll('[data-newmedia]').forEach((b) => {
        if (b.dataset.newmedia === 'Spine') {
          b.onclick = () => openSpine(); b.oncontextmenu = (e) => { e.preventDefault(); openSpine(); }; return;
        }
        if (b.dataset.newmedia === 'Live2D') {
          b.onclick = () => openLive2D(); b.oncontextmenu = (e) => { e.preventDefault(); openLive2D(); }; return;
        }
        b.onclick = async () => {
          const type = b.dataset.newmedia;
          const meta = TYPE_META[type] || {};
          // 文件类素材：弹系统资源管理器选择本机文件并导入（回声工坊原生交互）。
          // 位置类（Pos/Grid/Curve）没有文件，仍走新建默认对象。
          const hasFile = (MEDIA_DEFAULTS[type] || []).some(([k]) => ['filepath', 'fontfile'].includes(k));
          if (hasFile) {
            // 直接弹系统资源管理器选择本机文件（浏览器版与桌面版共用同一套原生选择器）。
            const spec = filePickerSpec(type, meta.editor === 'Text' ? 'fontfile' : 'filepath');
            try {
              const paths = await MW.native.pickFiles(spec.kind, true, { title: spec.title, filter: spec.filter });
              if (paths.length) return importMediaPaths(type, paths);
              return;
            } catch (e) { return MW.toast('未能打开文件选择框：' + (e && e.message ? e.message : e), 'warn'); }
          }
          const nm = addMedia(type);
          if (!nm) return;
          const made = S.media.find((m) => m.name === nm);
          if (made) S.sel = made;
          render();
          MW.toast(`已新建「${nm}」`, 'ok', 1600);
        };
        b.oncontextmenu = (e) => { e.preventDefault(); batchAdd(b.dataset.newmedia); };
      });
      root.querySelectorAll('[data-act]').forEach((b) => {
        b.onclick = (e) => { e.stopPropagation(); act(b.dataset.act); };
      });
      const filter = root.querySelector('#enFilter');
      if (filter) filter.onchange = () => { S.filter = filter.value; render(); };
      const search = root.querySelector('#enSearch');
      if (search) {
        search.oninput = (e) => {
          if (e.isComposing) return;
          S.q = search.value;
          const pos = [search.selectionStart, search.selectionEnd];
          render(); refocus('#enSearch', pos);
        };
        search.oncompositionend = () => {
          S.q = search.value;
          render(); refocus('#enSearch');
        };
        search.onkeydown = (e) => {
          if (e.isComposing || e.keyCode === 229) return;
          if (e.key === 'Enter') render();
          else if (e.key === 'Escape' && search.value) {
            e.preventDefault(); e.stopPropagation();
            S.q = '';
            render(); refocus('#enSearch');
          }
        };
      }
      const clearCharQ = root.querySelector('[data-clear-charq]');
      if (clearCharQ) clearCharQ.onclick = () => { S.charQ = ''; render(); refocus('#enCharQ'); };
      const cq = root.querySelector('#enCharQ');
      if (cq) {
        cq.oninput = (e) => {
          if (e.isComposing) return;
          S.charQ = cq.value;
          const pos = [cq.selectionStart, cq.selectionEnd];
          render(); refocus('#enCharQ', pos);
        };
        cq.oncompositionend = () => {
          S.charQ = cq.value;
          render(); refocus('#enCharQ');
        };
        cq.onkeydown = (e) => {
          if (e.isComposing || e.keyCode === 229) return;
          if (e.key === 'Escape' && cq.value) {
            e.preventDefault(); e.stopPropagation();
            S.charQ = ''; render(); refocus('#enCharQ');
          }
        };
      }
      // 画布
      bindCanvas();
      const activeTabEl = root.querySelector('.en-tab.active');
      const tabKey = activeTabEl ? activeTabEl.dataset.tab : '';
      if (activeTabEl && S._lastBoundTabId !== tabKey) revealInlineOnly(activeTabEl);
      S._lastBoundTabId = tabKey;
    }

    return { bind };
  }

  MW.Features.EchoNormal.createBindEvents = createBindEvents;
})();
