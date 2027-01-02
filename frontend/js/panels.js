/* 摸工坊 · 素材库 + 检查器 */
(function () {
  'use strict';
  const MW = window.MW;
  const { $, $$, esc, clamp, fmtTime } = MW;
  const ICO = { background: 'image', animation: 'user', bubble: 'bubble', music: 'music', prop: 'wand' };
  let textBaseline = null;
  let lastChar = null;

  /* ---------------- 角色资料 ---------------- */
  MW.charInfo = (name, subtype) => {
    const all = (MW.S.summary && MW.S.summary.characters) || [];
    const rows = all.filter((c) => c.name === name);
    const row = rows.find((c) => c.subtype === (subtype || 'default')) || rows.find((c) => c.subtype === 'default') || rows[0];
    if (!row) return null;
    const pmap = row.portraits || (MW.S.doc.portraits && MW.S.doc.portraits[name]) || {};
    // 与舞台一致：优先指定差分、默认立绘；缺省则查角色绑定的 Animation 媒体。
    const media = MW.S.summary.mediaAssets || {};
    const animation = row.animation?.trim();
    const bound = animation && animation !== 'NA' && Object.hasOwn(media, animation) ? media[animation] : '';
    const key = pmap[subtype || 'default'] || pmap.default || Object.values(pmap)[0] || bound || '';
    const normKey = key && !MW.isBuiltinMedia?.(key) ? key.replace(/^char:/, '').replace(/^(bai|hei)$/, '$1-normal') : '';
    return {
      ...row,
      color: row.color || '#7FB3D5',
      portraitKey: normKey,
      portraitPath: normKey && !MW.hasWildcard?.(normKey) ? MW.assetURL(normKey) : '',
      variants: rows.map((r) => r.subtype),
    };
  };
  MW.uniqueCharNames = () => {
    const out = [];
    ((MW.S.summary && MW.S.summary.characters) || []).forEach((c) => { if (!out.includes(c.name)) out.push(c.name); });
    return out;
  };
  MW.variantsOf = (name) => {
    const s = new Set();
    ((MW.S.summary && MW.S.summary.characters) || []).forEach((c) => { if (c.name === name) s.add(c.subtype); });
    return [...s];
  };

  /* ---------------- 库 ---------------- */
  function init() {
    $('#libRoot').onclick=()=>{
      const tree=$('#libTabs');tree.hidden=!tree.hidden;
      $('#libRoot').setAttribute('aria-expanded',String(!tree.hidden));renderLibrary();
    };
    $$('#libTabs .lib-tab').forEach((b) => b.addEventListener('click', () => {
      const content=$('#libBody');
      content.hidden=MW.S.ui.libTab===b.dataset.tab && !content.hidden;
      if(MW.S.ui.libTab!==b.dataset.tab)content.scrollTop=0;
      MW.S.ui.libTab = b.dataset.tab;
      renderLibrary();
    }));
    $('#libBody').addEventListener('click', onLibClick);
    $('#libBody').addEventListener('dblclick', onLibDblClick);
    $('#libBody').addEventListener('contextmenu', onLibContext);
    $('#libBody').addEventListener('dragstart', onLibDragStart);
    $('#libBody').addEventListener('dragend', onLibDragEnd);
    $('#libFoot').addEventListener('click', onLibFoot);
    // 从资源管理器把文件拖进素材库：落在哪个文件夹就按那个文件夹的规矩收（音频文件夹不收图片…）
    const lib = $('#library');
    lib.addEventListener('dragenter', onLibFileDrag);
    lib.addEventListener('dragover', onLibFileDrag);
    lib.addEventListener('dragleave', onLibFileLeave);
    lib.addEventListener('drop', onLibFileDrop);
    $('#inspTabs').addEventListener('click', (e) => {
      const t = e.target.closest('.insp-tab');
      if (!t) return;
      MW.S.ui.inspTab = t.dataset.itab;
      renderInspector();
    });
    $('#inspBody').addEventListener('click', onInspClick);
    $('#inspBody').addEventListener('change', onInspChange);
    $('#inspBody').addEventListener('input', onInspInput);
    $('#inspBody').addEventListener('focusin', onInspFocusIn);
    $('#inspBody').addEventListener('focusout', onInspFocusOut);
    $('#inspFoot').addEventListener('click', onInspClick);

    // 同一轮 JS（如 setMode 内 mode + selection 连环事件）合并到微任务只画一次检查器/素材库
    let inspQueued = false, libQueued = false, libSkipQueued = true;
    function flushPanelsRender() {
      inspQueued = false;
      const doLib = libQueued, skipLib = libSkipQueued;
      libQueued = false; libSkipQueued = true;
      if (MW.S.mode !== 'pro') return;
      if (doLib) renderLibrary({ skipIfUnchanged: skipLib });
      renderInspector();
    }
    function queuePanelsRender(lib, skipLib) {
      if (lib) { libQueued = true; if (!skipLib) libSkipQueued = false; }
      if (!inspQueued) { inspQueued = true; queueMicrotask(flushPanelsRender); }
    }
    ['compiled', 'doc', 'mode', 'selection', 'overrides'].forEach((ev) => MW.on(ev, change => {
      if(change?.willCompile)return;
      // cast/scene/audio/style 页签不依赖 S.selection；selection 事件只重算 layers 页签，避免点一行剧本白拼一次 527 项库 HTML
      const needLib = ev !== 'selection' || MW.S.ui.libTab === 'layers';
      const doLib = needLib && ((change?.kind!=='text'&&change?.kind!=='appearance')||MW.S.ui.libTab==='layers');
      if(change?.kind==='text'&&change.segments[0]?.line===MW.S.selection.line&&MW.S.mode==='pro'){
        $('#inspTitle').textContent=change.segments[0].label;
      }
      if (ev === 'mode' && MW.scheduleModeRender) {
        MW.scheduleModeRender(() => {
          if (MW.S.mode !== 'pro') return;
          if (doLib) renderLibrary({ skipIfUnchanged: true });
          renderInspector();
        });
      } else queuePanelsRender(doLib, ev === 'mode');
    }));
    // 素材解码完成只重绘画布缩略图；不要整块重写列表 DOM，否则所有 <img> 会被销毁重建，首开时角色/立绘会长时间空白
    MW.on('asset-loaded', MW.debounce(() => {
      if (MW.S.mode !== 'pro') return;
      redrawLibCanvases();
    }, 260));
    MW.on('command-language', renderInspector);
    MW.on('insp-tab', () => { MW.S.ui.inspTab = MW.S.ui.inspTab || 'content'; renderInspector(); });

    // 检查器右上角「更多」：原来只有 tooltip，没有事件
    const more = $('#inspMore');
    if (more) {
      if (typeof MW.showContext === 'function') {
        more.addEventListener('click', () => {
          try { openInspMore(more); } catch (e) { MW.toast('菜单打开失败', 'err'); }
        });
      } else {
        more.disabled = true;
        more.title = '更多（规划中）';
        more.dataset.tip = '更多（规划中）';
      }
    }
    renderLibrary(); renderInspector();
  }

  /** 四步引导已随简易模式移除；保留空实现，兼容仍调用它的动作代码 */
  function markDone() {}
  MW.markSimpleDone = markDone;

  /** 检查器「更多」菜单 */
  function openInspMore(anchor) {
    const line = MW.S.selection.line;
    const items = [];
    if (line) {
      items.push({ label: '复制本行 AI 描述', icon: 'sparkle', action: () => copyLineDesc(line) });
      items.push({ label: '打开源码视图', icon: 'code', action: () => MW.Editor.setMode('code') });
      items.push({ sep: true });
      items.push({ label: '在时间轴里定位', icon: 'film', action: () => { MW.selectLine(line, { seek: true }); MW.Timeline.render(); } });
      items.push({ label: '删除这一行', icon: 'trash', danger: true, action: () => MW.deleteLine(line) });
    } else {
      items.push({ label: '打开源码视图', icon: 'code', action: () => MW.Editor.setMode('code') });
      items.push({ label: '打开工程', icon: 'folder', action: () => MW.Dialogs.openProject() });
    }
    items.push({ sep: true });
    items.push({ label: '导出…', icon: 'export', action: () => MW.Dialogs.openExport() });
    const r = anchor.getBoundingClientRect();
    MW.showContext(r.left, r.bottom + 4, items);
  }

  function copyLineDesc(line) {
    const raw = MW.getLine(line);
    const p = MW.parseLine(raw);
    const seg = MW.segmentOfLine(line);
    const who = (p.speakers || []).map((s) => s.name + (s.subtype && s.subtype !== 'default' ? '.' + s.subtype : '')).join('、');
    const when = seg ? `${seg.start}-${seg.end}f（${MW.fmtTime(seg.start, MW.S.tl ? MW.S.tl.fps : 30)}）` : '';
    const text = [`第 ${line} 行`, p.type === 'dialog' ? `说话人：${who}` : `类型：${p.type}`, when, `原文：${raw}`].filter(Boolean).join('\n');
    const done = () => MW.toast('本行描述已复制', 'ok', 1600);
    const fail = () => MW.toast('复制失败，可手动选中原文', 'warn');
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) navigator.clipboard.writeText(text).then(done, fail);
      else fail();
    } catch (e) { fail(); }
  }

  function bgs() { return ((MW.S.summary && MW.S.summary.mediaByType && MW.S.summary.mediaByType.Background) || []); }
  function bubbles() { return ((MW.S.summary && MW.S.summary.mediaByType && MW.S.summary.mediaByType.Bubble) || []); }
  function musics() { return ((MW.S.summary && MW.S.summary.mediaByType && MW.S.summary.mediaByType.BGM) || []); }
  function audios() { return ((MW.S.summary && MW.S.summary.mediaByType && MW.S.summary.mediaByType.Audio) || []); }
  function assetPath(name) { return (MW.S.summary && MW.S.summary.mediaAssets && MW.S.summary.mediaAssets[name]) || name; }

  /* 素材库分组折叠：状态存 localStorage；头部用按钮以便键盘操作。 */
  const LIB_COLLAPSE_KEY = 'mw.libCollapsed';
  function libCollapsedMap() {
    const v = MW.Shared.readJSON(LIB_COLLAPSE_KEY, {});
    return v && typeof v === 'object' ? v : {};
  }
  function libSection(id, title, count, body, tools = '') {
    const collapsed = !!libCollapsedMap()[id];
    const n = count == null || count === '' ? '' : `<span class="n">${esc(String(count))}</span>`;
    return `<section class="lib-section${collapsed ? ' is-collapsed' : ''}" data-lib-sec="${esc(id)}">
      <div class="lib-section-head">
        <button type="button" class="lib-sec-toggle" data-lib-toggle="${esc(id)}" aria-expanded="${!collapsed}"><span class="t">${esc(title)}</span></button>
        ${tools}<span class="sp"></span>${n}
      </div>
      <div class="lib-section-body"${collapsed ? ' hidden' : ''}>${body}</div></section>`;
  }
  function toggleLibSection(id) {
    if (!id) return;
    const map = libCollapsedMap();
    const collapsed = !map[id];
    if (collapsed) map[id] = 1; else delete map[id];
    try { localStorage.setItem(LIB_COLLAPSE_KEY, JSON.stringify(map)); } catch (e) {}
    const sec = $('#libBody [data-lib-sec="' + String(id).replace(/"/g, '\\"') + '"]');
    if (!sec) return;
    sec.classList.toggle('is-collapsed', collapsed);
    const btn = $('[data-lib-toggle]', sec), body = $('.lib-section-body', sec);
    if (btn) btn.setAttribute('aria-expanded', String(!collapsed));
    if (body) body.hidden = collapsed;
  }

  function renderLibrary(opts = {}) {
    if(MW.S.mode!=='pro')return;
    const tab = MW.S.ui.libTab;
    // mode 事件若库内容输入（文档/页签/summary）都没变，只同步页签按钮态，不重拼 527 项 HTML
    if (opts.skipIfUnchanged) {
      const body0 = $('#libBody');
      if (body0 && body0._lastLibrary != null && body0._lastLibTab === tab && body0._lastLibDoc === MW.S.doc && body0._lastLibSummary === MW.S.summary) {
        $$('#libTabs .lib-tab').forEach(b => { const on = b.dataset.tab === tab; b.classList.toggle('active', on && !body0.hidden); b.setAttribute('aria-expanded', String(on && !body0.hidden)); });
        $('#libEffects').hidden = tab !== 'style' || body0.hidden || $('#libTabs').hidden;
        return;
      }
    }
    $('#libEffects').hidden=tab!=='style'||$('#libBody').hidden||$('#libTabs').hidden;
    const body = $('#libBody');
    $$('#libTabs .lib-tab').forEach(b=>{
      const current=b.dataset.tab===tab;
      b.classList.toggle('active',current && !body.hidden);
      b.setAttribute('aria-expanded',String(current && !body.hidden));
      b.setAttribute('aria-controls','libBody');
      if(current && b.nextElementSibling!==body)b.after(body);
    });
    if (!body || !MW.S.summary) return;
    let html = '';
    if (tab === 'cast') html += castHTML();
    else if (tab === 'scene') html += sceneHTML();
    else if (tab === 'audio') html += audioHTML();
    else if (tab === 'video') html = MW.VideoLibrary.html;
    else if (tab === 'style') html += styleHTML();
    else if (tab === 'layers') html += layersHTML();
    const changed = body._lastLibrary !== html;
    if (changed) { const y = body.scrollTop; body.innerHTML = html; body._lastLibrary = html; body.scrollTop = y; if (tab === 'video') MW.VideoLibrary.mount(body); MW.hydrateWildcardImgs?.(body); }
    // 场景缩略图（已画过的画布跳过重置，避免清空重分配后备缓冲）
    redrawLibCanvases(body);
    body._lastLibTab = tab; body._lastLibDoc = MW.S.doc; body._lastLibSummary = MW.S.summary;
    const foot = $('#libFoot');
    if (foot) {
      const src = MW.S.source;
      const footHtml = `<span class="tiny ellipsis" style="flex:1">${src ? '回声工坊工程 · ' + esc(src.episode) : '内置示例工程'}</span>
        <button class="btn small ghost" data-act="open-rgpj">${src ? '换一集' : '打开工程'}</button>`;
      if (foot._lastFootHtml !== footHtml) { foot.innerHTML = footHtml; foot._lastFootHtml = footHtml; }
    }
  }
  let libThumbToken = 0;
  function redrawLibCanvases(body) {
    const root = body || $('#libBody');
    if (!root) return;
    const pending = $$('[data-bg-thumb]', root).filter((cv) => cv._drawnKey !== cv.dataset.bgThumb || cv.width !== 160 || cv.height !== 90);
    if (!pending.length) return;
    const token = ++libThumbToken;
    let idx = 0;
    // 分帧绘制 28 款场景缩略图（首帧立绘先画 4 张），避免点击「场景」页签阻塞主线程
    const step = () => {
      if (token !== libThumbToken || !root.isConnected || MW.S.mode !== 'pro') return;
      const end = Math.min(pending.length, idx + 4);
      for (; idx < end; idx++) {
        const cv = pending[idx];
        const key = cv.dataset.bgThumb;
        if (cv._drawnKey === key && cv.width === 160 && cv.height === 90) continue;
        const thumb = MW.Stage.backgroundThumb(key, 160, 90);
        if (cv.width !== 160) cv.width = 160;
        if (cv.height !== 90) cv.height = 90;
        cv.getContext('2d').drawImage(thumb, 0, 0);
        cv._drawnKey = key;
      }
      if (idx < pending.length) requestAnimationFrame(step);
    };
    step();
  }

  /** 素材箱选中态：点击/选中只做选择，不直接替换图片或时间轴内容。 */
  function libPick() { return (MW.S.ui && MW.S.ui.libPick) || null; }
  function selectLibAsset(pick) {
    MW.S.ui.libPick = pick || null;
    lastChar = pick && pick.kind === 'cast' ? pick.name : lastChar;
    renderLibrary();
    MW.emit('lib-pick', pick || null);
  }
  MW.libPick = libPick;
  MW.selectLibAsset = selectLibAsset;

  /* 角色卡立绘类型：Spine立绘 / 简易精灵立绘 / 普通立绘；无绑定立绘返回空串 */
  function castArtKind(info) {
    if (!info) return '';
    const anim = String(info.animation || '').trim();
    const mbt = (MW.S.summary && MW.S.summary.mediaByType) || {};
    const assets = (MW.S.summary && MW.S.summary.mediaAssets) || {};
    const path = (anim && anim !== 'NA' ? assets[anim] : '') || info.portraitKey || info.portraitPath || '';
    if (anim && anim !== 'NA') {
      if ((mbt.Sprite || []).includes(anim)) return '简易精灵立绘';
      if ((mbt.GroupedAnimation || []).includes(anim)) return '组合立绘';
      if ((mbt.BuiltInAnimation || []).includes(anim)) return '内置动画';
      if ((mbt.Animation || []).includes(anim)) return MW.Live2D?.is?.(path) ? 'Live2D立绘' : MW.Spine?.is?.(path) ? 'Spine立绘' : '普通立绘';
    }
    if (path && MW.Live2D?.is?.(path)) return 'Live2D立绘';
    if (path && MW.Spine?.is?.(path)) return 'Spine立绘';
    return path ? '普通立绘' : '';
  }

  /* 角色总立绘折叠状态（本地记忆） */
  const CAST_OPEN_KEY = 'mw.castOpen';
  let castOpenSet = (() => {
    const v = MW.Shared.readJSON(CAST_OPEN_KEY, []);
    return new Set(Array.isArray(v) ? v.map(String) : []);
  })();
  function castOpen(name) { return castOpenSet.has(String(name)); }
  function setCastOpen(name, on) {
    const key = String(name);
    if (on) castOpenSet.add(key); else castOpenSet.delete(key);
    try { localStorage.setItem(CAST_OPEN_KEY, JSON.stringify([...castOpenSet])); } catch (e) {}
  }

  /* 常驻演出特效目录：来自内核演出目录，不额外写死 */
  function persistEffects() {
    const cat = (MW.Perf && MW.Perf.catalog) || MW.S.perfCatalog || null;
    return ((cat && cat.effects) || []).filter((e) => e && e.timing === 'persist' && !['reset', 'clear', 'stop'].includes(e.kind));
  }

  let materialView = null;
  function materialPanels() {
    if (!materialView) {
      materialView = MW.Features.Library.createMaterialPanels({
        MW, esc, libSection, libPick, castArtKind, bgs, bubbles, musics, audios, assetPath,
        castOpen, persistEffects,
      });
    }
    return materialView;
  }
  function castHTML() { return materialPanels().castHTML(); }
  function sceneHTML() { return materialPanels().sceneHTML(); }
  function audioHTML() { return materialPanels().audioHTML(); }
  function styleHTML() { return materialPanels().styleHTML(); }
  function layersHTML() { return materialPanels().layersHTML(); }

  /* ---------------- 库交互 ---------------- */
  function castPick(name, subtype) {
    const info = MW.charInfo(name, subtype);
    const anim = info && info.animation && info.animation !== 'NA' ? info.animation : '';
    return { kind: 'cast', name, subtype: subtype || 'default', animation: anim };
  }

  /** 点击【演出特效】里的常驻效果：用内核按默认参数生成指令，插入到当前句旁边。 */
  async function insertPersistEffect(id) {
    const def = persistEffects().find((e) => e.id === id);
    if (!def) return MW.toast('这个特效不在当前演出目录里', 'warn');
    if (!MW.Perf || !MW.api || !MW.api.perfRender) return MW.toast('演出台尚未就绪，稍后再试', 'warn');
    if (def.tag === 'video' && id !== 'video.stop') return MW.Timeline.openAddVideo(id);
    try {
      const params = {};
      [...(def.macroParams || []), ...(def.params || [])].forEach((p) => { if (p.default != null && p.default !== '') params[p.key] = p.default; });
      if (def.tag === 'at') params.at = 0;
      const r = await MW.api.perfRender(def.id, params);
      if (!r || !r.line) throw Error('无法生成指令');
      const ok = await MW.Perf.quickInsert([r.line], '演出特效：' + def.name);
      if (ok) MW.toast('已插入演出特效「' + def.name + '」', 'ok', 1800);
    } catch (e) { MW.toast('插入失败：' + ((e && e.message) || e), 'warn', 3600); }
  }

  /* ---------------- 素材箱拖拽源（仅写入 pick，不触发选中重绘、不改剧本） ---------------- */
  const ASSET_DRAG_MIME = 'application/x-mw-asset';
  const DRAG_SOURCE_SEL = '.asset-card[data-act="bg"], .cast-var[data-sub], .cast-card[data-char], .audio-item[data-act="bgm"], .audio-item[data-act="sfx"], .pill[data-act="bubble"]';
  let dragSourceEl = null;
  let dragPickRef = null;

  function dragLabel(pick) {
    if (MW.LibraryDrop && typeof MW.LibraryDrop.assetLabel === 'function') {
      const label = MW.LibraryDrop.assetLabel(pick);
      if (label) return label;
    }
    const names = { bg: '背景', cast: '角色', bgm: 'BGM', sfx: '音效', bubble: '气泡' };
    return `${names[pick.kind] || '素材'}：${pick.name || pick.path || ''}`;
  }

  function writeAssetDrag(e, pick) {
    const dt = e && e.dataTransfer;
    if (!dt || !pick) return false;
    try { dt.setData(ASSET_DRAG_MIME, JSON.stringify(pick)); } catch (_) {}
    try { dt.setData('text/plain', dragLabel(pick)); } catch (_) {}
    try { dt.effectAllowed = 'copy'; } catch (_) {}
    if (MW.S.ui) MW.S.ui.dragAsset = pick;
    return true;
  }

  function libDragSource(target) {
    return target && target.closest ? target.closest(DRAG_SOURCE_SEL) : null;
  }

  function libDragPick(el) {
    if (!el) return null;
    if (el.matches('.asset-card[data-act="bg"]')) return { kind: 'bg', name: el.dataset.name };
    if (el.matches('.cast-card[data-char],.cast-var[data-sub]')) return castPick(el.dataset.char, el.dataset.sub);
    if (el.matches('.audio-item[data-act="bgm"]')) return { kind: 'bgm', name: el.dataset.name };
    if (el.matches('.audio-item[data-act="sfx"]')) return { kind: 'sfx', name: el.dataset.name };
    if (el.matches('.pill[data-act="bubble"]')) return { kind: 'bubble', name: el.dataset.name };
    return null;
  }

  function onLibDragStart(e) {
    const src = libDragSource(e.target);
    if (!src) return;
    const pick = libDragPick(src);
    if (!pick || !writeAssetDrag(e, pick)) return;
    dragSourceEl = src;
    dragPickRef = pick;
    src.classList.add('is-dragging');
  }

  function onLibDragEnd(e) {
    const src = dragSourceEl || libDragSource(e.target);
    if (src) src.classList.remove('is-dragging');
    const pick = dragPickRef;
    dragSourceEl = null;
    dragPickRef = null;
    if (!pick) return;
    // drop 先于 dragend；延迟清空，避免同步 drop 处理器读不到回退值，也不误清下一次拖拽。
    setTimeout(() => {
      if (MW.S.ui && MW.S.ui.dragAsset === pick) MW.S.ui.dragAsset = null;
    }, 80);
  }

  function onLibClick(e) {
    const toggle = e.target.closest('[data-lib-toggle]');
    if (toggle) { toggleLibSection(toggle.dataset.libToggle); return; }
    const el = e.target.closest('[data-act]');
    if (!el) {
      const card = e.target.closest('[data-char]');
      if (card) { setCastOpen(card.dataset.char, true); selectLibAsset(castPick(card.dataset.char)); }
      return;
    }
    const act = el.dataset.act;
    if(act==='magic')return MW.SoundStudio.open();
    if (act === 'cast-toggle') { const n = el.dataset.char; setCastOpen(n, !castOpen(n)); renderLibrary(); return; }
    if (act === 'perf-fx') { insertPersistEffect(el.dataset.id); return; }
    if (act === 'speaker') applySpeaker(el.dataset.char);
    else if (act === 'variant') { setCastOpen(el.dataset.char, true); selectLibAsset(castPick(el.dataset.char, el.dataset.sub)); }
    else if (act === 'bg') selectLibAsset({ kind: 'bg', name: el.dataset.name });
    else if (act === 'bgm') selectLibAsset({ kind: 'bgm', name: el.dataset.name });
    else if (act === 'sfx') selectLibAsset({ kind: 'sfx', name: el.dataset.name });
    else if (act === 'preview') previewAudio(el.dataset.name);
    else if (act === 'look') { MW.mark('换风格包'); MW.S.doc.meta.look = el.dataset.id; MW.S.ui.dirty = true; MW.compileNow(); MW.toast('风格已切换'); }
    else if (act === 'bubble') selectLibAsset({ kind: 'bubble', name: el.dataset.name });
    else if (act === 'insert-weather') { MW.insertLineBefore(MW.S.selection.line || 1, '<fx:weather.rain>:amount=(1,1)', '插入天气'); markDone('fx'); }
    else if (act === 'insert-camera') { MW.insertLineBefore(MW.S.selection.line || 1, '<fx:camera.push>:time=(0,30),amount=(1.12,1.12)', '插入镜头'); markDone('fx'); }
    else if (act === 'insert-fx') (MW.Perf && MW.Perf.openAt ? MW.Perf.openAt(MW.S.selection.line) : MW.Dialogs.openFxPalette(MW.S.selection.line));
    else if (act === 'insert-dice') MW.insertLine(MW.S.selection.line, '<dice>:(侦查,100,45,17)', '插入骰子');
    else if (act === 'insert-hp') MW.insertLine(MW.S.selection.line, '<hitpoint>:(角色,12,11,7)', '插入血量');
    else if (act === 'goto') { MW.selectLine(Number(el.dataset.line), { seek: true }); MW.Stage.invalidate(); }
    else if (act === 'open-rgpj') MW.Dialogs.openRgpj();
  }

  /** 双击是明确的“快速应用”动作；单纯单击/选中只改变素材箱选中态。 */
  function onLibDblClick(e) {
    if (e.target.closest('[data-act="preview"]') || e.target.closest('[data-act="speaker"]') || e.target.closest('[data-act="cast-toggle"]')) return;
    const variant = e.target.closest('.var-dot[data-act="variant"]');
    if (variant) return applyVariant(variant.dataset.char, variant.dataset.sub);
    const bg = e.target.closest('.asset-card[data-act="bg"]');
    if (bg) return applyBackground(bg.dataset.name);
    const cast = e.target.closest('.cast-card');
    if (cast) return applySpeaker(cast.dataset.char);
    const audio = e.target.closest('.audio-item[data-act]');
    if (audio) return audio.dataset.act === 'bgm' ? applyMusic(audio.dataset.name) : applySfx(audio.dataset.name);
    const bub = e.target.closest('[data-act="bubble"]');
    if (bub) {
      const line = MW.S.selection.line;
      if (!line) return MW.toast('先选中一句台词', 'warn');
      return MW.setOv(line, { bubble: bub.dataset.name }, { label: '换气泡' });
    }
  }

  function onLibContext(e) {
    const card = e.target.closest('.cast-card');
    if (card) {
      e.preventDefault();
      const name = card.dataset.char;
      selectLibAsset(castPick(name));
      MW.showContext(e.clientX, e.clientY, [
        { label: '设为说话人', icon: 'plus', action: () => applySpeaker(name) },
        { label: '表情管理', icon: 'user', action: () => MW.CharStage && MW.CharStage.openCharStudio(name) },
        { label: '绑定立绘', icon: 'image', action: () => MW.Dialogs.portrait(name, 'default') },
        { label: '在角色表里查看', icon: 'note', action: () => MW.Dialogs.openChars() },
      ]);
      return;
    }
    const bg = e.target.closest('.asset-card[data-act="bg"]');
    if (bg) {
      e.preventDefault();
      const name = bg.dataset.name;
      selectLibAsset({ kind: 'bg', name });
      MW.showContext(e.clientX, e.clientY, [
        { label: '已选中：背景素材', icon: 'image', disabled: true, action: () => {} },
        { label: '应用到当前句（插入或替换背景）', icon: 'plus', action: () => applyBackground(name) },
        { sep: true },
        { label: '重命名', icon: 'pencil-line', action: () => renameAsset(name) },
        { label: '移除引用', icon: 'trash', danger: true, action: () => deleteAsset(name) },
      ]);
      return;
    }
    const audio = e.target.closest('.audio-item[data-act]');
    if (audio) {
      e.preventDefault();
      const kind = audio.dataset.act, name = audio.dataset.name;
      selectLibAsset({ kind, name });
      MW.showContext(e.clientX, e.clientY, [
        { label: kind === 'bgm' ? '已选中：BGM' : '已选中：音效', icon: 'music', disabled: true, action: () => {} },
        { label: kind === 'bgm' ? '插入/替换当前 BGM' : '加到当前台词音效', icon: 'plus', action: () => kind === 'bgm' ? applyMusic(name) : applySfx(name) },
        { sep: true },
        { label: '重命名', icon: 'pencil-line', action: () => renameAsset(name) },
        { label: '移除引用', icon: 'trash', danger: true, action: () => deleteAsset(name) },
      ]);
      return;
    }
    const bub = e.target.closest('.pill[data-act="bubble"]');
    if (bub) {
      e.preventDefault();
      const name = bub.dataset.name;
      selectLibAsset({ kind: 'bubble', name });
      MW.showContext(e.clientX, e.clientY, [
        { label: '已选中：气泡', icon: 'bubble', disabled: true, action: () => {} },
        { label: '用到当前句', icon: 'plus', action: () => useBubble(name) },
        { sep: true },
        { label: '重命名', icon: 'pencil-line', action: () => renameAsset(name) },
        { label: '移除引用', icon: 'trash', danger: true, action: () => deleteAsset(name) },
      ]);
    }
  }

  const libState = {
    get lastChar() { return lastChar; }, set lastChar(v) { lastChar = v; },
    get lastInspLine() { return lastInspLine; }, set lastInspLine(v) { lastInspLine = v; },
    get textBaseline() { return textBaseline; }, set textBaseline(v) { textBaseline = v; },
  };
  const { managedContext, mediaPathOf, renameAsset, deleteAsset, useBubble, isExternalFilesDrag, dropFolder, showDropHint, hideDropHint, onLibFileDrag, onLibFileLeave, onLibFileDrop, importDroppedVideos, importDroppedMedia, onLibFoot, applySpeaker, applyVariant, applyBackground, applyMusic, applySfx, previewAudio } = MW.Features.Library.createLibDropActions({
    MW,
    st: libState,
    clamp,
    assetPath: (...a) => assetPath(...a),
    markDone: (...a) => markDone(...a),
    $,
  });
  const { renderInspector, projectHTML, videoHTML, setVideoParams, replayEditor, changeReplay, contentHTML, methodOptions, fadeTrack, fxHTML, audioInspHTML, moreHTML, fxAmount, fxName, fxIcon } = MW.Features.Library.createInspRender({
    MW,
    st: libState,
    esc,
    assetPath: (...a) => assetPath(...a),
    audios: (...a) => audios(...a),
    bgs: (...a) => bgs(...a),
    bubbles: (...a) => bubbles(...a),
    musics: (...a) => musics(...a),
    $,
    $$,
  });
  const { onInspClick, onInspChange, onInspInput, onInspFocusIn, onInspFocusOut, liveDialogue, wrapRich, updateMeta, updateRaw, addFx, removeFx, upsertFx, applyGrade, applyPreset } = MW.Features.Library.createInspEvents({
    MW,
    st: libState,
    applySfx: (...a) => applySfx(...a),
    bubbles: (...a) => bubbles(...a),
    changeReplay: (...a) => changeReplay(...a),
    markDone: (...a) => markDone(...a),
    previewAudio: (...a) => previewAudio(...a),
    renderInspector: (...a) => renderInspector(...a),
    renderLibrary: (...a) => renderLibrary(...a),
    setVideoParams: (...a) => setVideoParams(...a),
    $,
    $$,
  });
  /* ---------------- 检查器 ---------------- */
  let lastInspLine = -1;
  /* ---------------- 检查器交互 ---------------- */

  MW.Panels = { init, renderLibrary, renderInspector };
})();
