/* ============================================================
   摸工坊 · 普通模式（回声工坊 1:1 复刻）
   ------------------------------------------------------------
   复刻原版交互模型：
     左：项目卡 → 媒体库（6 类）→ 角色配置（+新增）→ 剧本文件（+新增）
     中：多页签工作区
         媒体-类型（卡片网格 + 搜索/筛选/调换/正常）
         角色-某角色（差分卡片）
         剧本-某集（代码编辑器 + 右侧工具条）
     右：带刻度的编辑画布（可点选/拖拽定位）+ 属性面板
         属性行带 [帮助]/[输入]/[选择]/[数值]/[浏览] 操作
     底：按类型变化的变体条（位置/字体/气泡/立绘/背景/音频）

   写入统一走 MW.insertLine / MW.compileNow，与专业模式共享一份剧本。
   媒体定义直接改 doc.media 文本，可撤销。
   ============================================================ */
(function () {
  'use strict';

  /* ---------------- 元数据 ---------------- */
  /* 官方 20 类媒体（回声工坊源码 Medias.py + 内核 SUPPORTED_MEDIA_TYPES）1:1 对齐 */
  const TYPE_META = {
    Pos:        { label: '位置',     color: '#d4529c', icon: 'pin',    editor: 'Pos' },
    FreePos:    { label: '位置',     color: '#d4529c', icon: 'pin',    editor: 'Pos' },
    PosGrid:    { label: '点网格',   color: '#d4529c', icon: 'pin',    editor: 'Pos' },
    BezierCurve:{ label: '贝塞尔曲线', color: '#d4529c', icon: 'pin',   editor: 'Pos' },
    Text:       { label: '字体',     color: '#7a5cc0', icon: 'text',   editor: 'Text' },
    RichText:   { label: '富文本',   color: '#7a5cc0', icon: 'text',   editor: 'Text' },
    StrokeText: { label: '描边字体', color: '#7a5cc0', icon: 'text',   editor: 'Text' },
    HPLabel:    { label: '血条标签', color: '#7a5cc0', icon: 'text',   editor: 'Text' },
    Bubble:     { label: '气泡',     color: '#d4529c', icon: 'bubble', editor: 'Bubble' },
    Balloon:    { label: '气球',     color: '#d4529c', icon: 'bubble', editor: 'Bubble' },
    DynamicBubble:{ label: '动态气泡', color: '#d4529c', icon: 'bubble', editor: 'Bubble' },
    ChatWindow: { label: '聊天窗',   color: '#d4529c', icon: 'bubble', editor: 'Bubble' },
    Animation:  { label: '立绘',     color: '#d4529c', icon: 'user',   editor: 'Animation' },
    Sprite:     { label: '简易精灵立绘',     color: '#d4529c', icon: 'user',   editor: 'Animation' },
    GroupedAnimation:{ label: '组合立绘', color: '#d4529c', icon: 'user', editor: 'Animation' },
    // 注意：HitPoint/Dice 是原版 execute() 按 <hitpoint>/<dice> 动态生成的，
    // 不能写进媒体库（RE_mediadef 白名单不含），故此处不提供。
    BuiltInAnimation:{ label: '内置动画', color: '#d4529c', icon: 'user', editor: 'Animation' },
    Background: { label: '背景',     color: '#d4529c', icon: 'image',  editor: 'Background' },
    Audio:      { label: '音效',     color: '#2fa36b', icon: 'volume', editor: 'Audio' },
    BGM:        { label: '背景音乐', color: '#2fa36b', icon: 'music',  editor: 'Audio' },
  };
  const EDITORS = [
    { key: 'Pos',        label: '位置', hint: 'Pos',        icon: 'pin',    types: ['Pos', 'FreePos', 'PosGrid', 'BezierCurve'] },
    { key: 'Text',       label: '字体', hint: 'Text',       icon: 'text',   types: ['Text', 'RichText', 'StrokeText', 'HPLabel'] },
    { key: 'Bubble',     label: '气泡', hint: 'Bubble',     icon: 'bubble', types: ['Bubble', 'Balloon', 'DynamicBubble', 'ChatWindow'] },
    { key: 'Animation',  label: '立绘', hint: 'Animation',  icon: 'user',   types: ['Animation', 'Sprite', 'GroupedAnimation', 'BuiltInAnimation'] },
    { key: 'Background', label: '背景', hint: 'Background', icon: 'image',  types: ['Background'] },
    { key: 'Audio',      label: '音频', hint: 'Audio',      icon: 'volume', types: ['Audio', 'BGM'] },
    { key: 'Video',      label: '视频', hint: 'Video',      icon: 'film', types: [] },
  ];
  const VARIANTS = {
    Pos:        [{ t: 'FreePos', n: '位置' }, { t: 'PosGrid', n: '点网格' }, { t: 'BezierCurve', n: '曲线' }],
    Text:       [{ t: 'Text', n: '字体' }, { t: 'StrokeText', n: '描边字体' }, { t: 'RichText', n: '富文本' }, { t: 'HPLabel', n: '血条标签' }],
    Bubble:     [{ t: 'Bubble', n: '气泡' }, { t: 'Balloon', n: '气球' }, { t: 'DynamicBubble', n: '动态气泡' }, { t: 'ChatWindow', n: '聊天窗' }],
    Animation:  [{ t: 'Animation', n: '立绘' }, { t: 'Sprite', n: '简易精灵立绘' }, { t: 'GroupedAnimation', n: '组合立绘' }, { t: 'BuiltInAnimation', n: '内置动画' }],
    Background: [{ t: 'Background', n: '背景' }],
    Audio:      [{ t: 'Audio', n: '音效' }, { t: 'BGM', n: '背景音乐' }],
  };
  /* 官方 NewElementCommand 的按钮表（GUI_TableStruct_ZH.py:3558-3668） */
  const NEW_BUTTONS = {
    Pos: [{ t: 'Pos', n: '固定点' }, { t: 'FreePos', n: '自由点' }, { t: 'PosGrid', n: '点网格' }, { t: 'BezierCurve', n: '曲线' }],
    Text: [{ t: 'Text', n: '字体' }, { t: 'StrokeText', n: '描边字体' }, { t: 'RichText', n: '富文本' }, { t: 'HPLabel', n: '血条标签' }],
    Bubble: [{ t: 'Bubble', n: '气泡' }, { t: 'Balloon', n: '气球' }, { t: 'DynamicBubble', n: '动态气泡' }, { t: 'ChatWindow', n: '聊天窗' }],
    Animation: [{ t: 'Animation', n: '立绘' }, { t: 'Sprite', n: '简易精灵立绘' }, { t: 'Spine', n: 'Spine立绘' }, { t: 'Live2D', n: 'Live2D立绘' }],
    Background: [{ t: 'Background', n: '背景' }],
    Audio: [{ t: 'Audio', n: '音效' }, { t: 'BGM', n: '背景音乐' }],
  };

  const S = {
    media: [], q: '', charQ: '',
    tabs: [], active: '', sel: null, selDiff: null,
    filter: '', swapFrom: null,
    audioMagic: {},
    pickPos: false, pickKey: 'pos', lineSel: 0,
    charOpen: {}, fold: {}, groupFold: {}, openFolder: {}, selFolder: null, menu: null, ready: false,
    ipwSel: null, multi: [], attrClip: null, clipMedia: [], fixed: [], canvasFull: false,
    fitRestore: {},
    videos: [], videoSel: '', videoDoc: null, videoPending: null, videoKeyDraft: {},
    mixPanel: {},
  };
  let root = null;
  let drag = null;
  let previewAudio = null;
  let normEditor = null;
  let normRenderTimer = null;

  const esc = MW.esc || MW.Shared.esc;
  const icon = (id, cls) => `<svg class="${cls || ''}"><use href="#i-${id}"/></svg>`;

  /* ---------------- 媒体定义解析（domain/media-codec.js 纯逻辑；前端直读，改完即时生效） ---------------- */
  const MediaCodec = MW.MediaCodec;
  const MEDIA_DEFAULTS = MediaCodec.MEDIA_DEFAULTS;
  const { parseMediaText, ser, patchMediaText } = MediaCodec;
  function groupMedia() { return MediaCodec.groupMedia(S.media, TYPE_META); }

  const CanvasFit = MW.CanvasFit;
  const IPW = MW.Features.EchoNormal.createIPW({
    viewport: () => ({ width: (MW.S.tl && MW.S.tl.width) || 1920, height: (MW.S.tl && MW.S.tl.height) || 1080 }),
    isBuiltinMedia: (src) => MW.isBuiltinMedia?.(src),
    getImage: (src) => MW.Stage?.compositeTools?.getImage?.(src),
    localPoint: (p, off) => MW.Coordinates.localPoint(p, off),
  });
  const { vec, ipwBoxCornerPatch, ipwBoxCorner, ipwPatch } = IPW;
  // 缓存仅属于当前素材文本；编辑即失效，不把预览的默认值写回工程。
  let geometrySource,geometrySize;
  const bubbleGeometries=new Map();
  function bubbleGeometry(obj){
    if(!obj||!['Bubble','Balloon','DynamicBubble'].includes(obj.type)||!MW.Rules?.ready)return null;
    const media=MW.S.doc?.media||'',config=MW.S.doc?.config||{};
    const size=`${config.width}/${config.height}`;
    if(geometrySource!==media||geometrySize!==size){bubbleGeometries.clear();geometrySource=media;geometrySize=size;}
    if(!bubbleGeometries.has(obj.name)){
      const geom=MW.Rules.call('bubbleGeometry',{media,name:obj.name,config:{width:config.width,height:config.height}});
      if(bubbleGeometries.size>=32)bubbleGeometries.clear();
      bubbleGeometries.set(obj.name,geom);
    }
    return bubbleGeometries.get(obj.name);
  }
  function positioned(obj){
    const g=bubbleGeometry(obj);
    if(!g)return obj;
    const headers=Array.isArray(g.headers)?g.headers:[];
    return {...obj,geom:g,args:{...obj.args,pos:[g.x,g.y],mt_pos:[g.textX,g.textY],scale:g.imageScale,
      ht_pos:obj.type==='Balloon'?headers.map(h=>[h.x,h.y]):(headers.length?[g.headerX,g.headerY]:null)}};
  }
  const ipwDots=obj=>IPW.ipwDots(positioned(obj));

  const MediaOps = MW.Features.EchoNormal.createMediaOps({
    MW, S, TYPE_META, codec: MediaCodec,
    syncMedia: (...args) => syncMedia(...args),
    render: (...args) => render(...args),
    activeTab: (...args) => activeTab(...args),
    mediaOf: (...args) => mediaOf(...args),
  });
  const {
    uniqueMediaName, samplePath, sampleFont, sampleRef, makeMediaLine, addMedia,
    importMediaPaths, fileStem, duplicateMedia, deleteMedia, patchMedia,
    reorderDocMedia, sortMedia, moveMedia,
  } = MediaOps;

  const CharOps = MW.Features.EchoNormal.createCharOps({
    MW, S,
    charsRows: (...args) => charsRows(...args),
  });
  const {
    charTableLines, charTableHead, commitChars, charRowIndex, ensureCharHead,
    setCharCell, addChar, addDiff, deleteCharOrDiff, addCustomColumn, deleteCustomColumn,
  } = CharOps;

  /* ---------------- 子模块 ---------------- */
  const CharPage = MW.Features.EchoNormal.createCharPage({
    MW, S, esc, icon,
    charTableLines, charTableHead, commitChars, ensureCharHead, setCharCell, deleteCharOrDiff,
    copyText: (...a) => copyText(...a),
    diffSyntax: (...a) => diffSyntax(...a),
    doApplyDiff: (...a) => doApplyDiff(...a),
    act: (...a) => act(...a),
    render: (...a) => render(...a),
    activeTab: (...a) => activeTab(...a),
    displayImage: (...a) => displayImage(...a),
    spriteCompositeHTML: (...a) => spriteCompositeHTML(...a),
    getRoot: () => root,
  });
  const {
    charGroups, diffsOf, setCharMedia, portraitOf, animMediaOf, charsRows, charField, animNameOf, scrollCharToActive,
    pickedDiffs, diffId, syncDiffSelection, clearDiffPicks, pickDiff, batchCharacters, selectedDiffList, diffRowOf,
    copyDiffRows, pasteDiffRows, pasteDiffAttrs, deleteDiffs, sortDiffs, openDiffMenu, charBody, diffCardHTML,
    bindDiffCards, validCharName, renameChar, renameDiff, openVoiceChooser,
  } = CharPage;

  const Folders = MW.Features.EchoNormal.createMediaFolders({
    MW,
    S,
    esc,
    icon,
    syncMedia: (...a) => syncMedia(...a),
    render: (...a) => render(...a),
    activeTab: (...a) => activeTab(...a),
    deleteMedia: (...a) => deleteMedia(...a),
    setCharMedia: (...a) => setCharMedia(...a),
    displayImage: (...a) => displayImage(...a),
    spriteCompositeHTML: (...a) => spriteCompositeHTML(...a),
    getRoot: () => root,
  });

  const SmartFolders = MW.Features.EchoNormal.createSmartFolders({
    MW,
    S,
    Folders,
    EDITORS,
    esc,
    icon,
    charNames: () => charGroups(true).map((g) => g.name),
    syncMedia: (...a) => syncMedia(...a),
    render: (...a) => render(...a),
  });

  const MediaTools = MW.Features.EchoNormal.createMediaTools({
    MW, S, esc, TYPE_META, EDITORS, NEW_BUTTONS, MEDIA_DEFAULTS,
    fileStem, makeMediaLine, ser,
    syncMedia: (...a) => syncMedia(...a),
    render: (...a) => render(...a),
    activeTab: (...a) => activeTab(...a),
    patchMedia: (...a) => patchMedia(...a),
    refreshVideoList: (...a) => refreshVideoList(...a),
    renameFolderMember: (...a) => Folders.renameMember(...a),
    getRoot: () => root,
  });
  const {
    batchAdd, onFileDragOver, onFileDrop, hideFileDropHint, copyElements, pasteElements,
    renameMedia, copyAttributes, pasteAttributes, bindAttrDialog,
  } = MediaTools;

  const PropsForm = MW.Features.EchoNormal.createPropsForm({
    MW, S, esc,
    render: (...a) => render(...a),
    activeTab: (...a) => activeTab(...a),
    patchMedia: (...a) => patchMedia(...a),
    setCharCell,
    audioMagicFor: (...a) => audioMagicFor(...a),
    renameMedia: (...a) => renameMedia(...a),
    animSelectOptionsHTML: (...a) => Folders.animSelectOptionsHTML(...a),
    charsRows, diffsOf, portraitOf, animMediaOf, charField, charTableHead,
  });
  const {
    group, row, btn, labelColorRow, selectRow, boolRow, refRow, listRow, normalizePropertyPath, pathRow, iconListRow, colorRow, posRow,
    fxRgba, fxHex, fxStrokesOf, mixOptionsHTML, propsHTML, diffPropsHTML, INLINE_VALUE_ACT, applyInlineValue, startInlineValueEdit,
    numRow, fmtPos, fmtColor,
  } = PropsForm;

  const VideoPage = MW.Features.EchoNormal.createVideoPage({
    MW, S, TYPE_META, esc, icon, cardKindTag: (...a) => cardKindTag(...a), toolbarHTML: (...a) => toolbarHTML(...a), group, row,
    copyText: (...a) => copyText(...a),
    mediaPreviewActive: (...a) => mediaPreviewActive(...a),
    stopAllPlayback: (...a) => stopAllPlayback(...a),
    render: (...a) => render(...a),
    activeTab: (...a) => activeTab(...a),
    getRoot: () => root,
  });
  const {
    refreshVideoList, videoList, selectedVideo, videoURL, videoBody, videoFooterHTML, videoRightHTML,
    bindVideo, handleVideoKey, deleteVideo,
  } = VideoPage;

  const Episodes = MW.Features.EchoNormal.createEpisodes({
    MW, S,
    render: (...a) => render(...a),
    openTab: (...a) => openTab(...a),
    syncMedia: (...a) => syncMedia(...a),
    currentEp: (...a) => currentEp(...a),
  });
  const { activateScript, newEpisode, openEpisodeMenu, moveEpisode, deleteEpisode, openEpisode } = Episodes;

  const DialogsIO = MW.Features.EchoNormal.createDialogsIO({
    MW, S, esc, icon,
    render: (...a) => render(...a),
    syncMedia: (...a) => syncMedia(...a),
    projName: (...a) => projName(...a),
    normalizePropertyPath,
    patchMedia: (...a) => patchMedia(...a),
    getRoot: () => root,
  });
  const {
    openProjectSettings, exportScripts, filePickerSpec, pickNativePath, pickPathFor, openPathPicker,
    checkMediaMissing, openRelocateDialog, maybeRelocate,
  } = DialogsIO;

  const { editAction, typeHelp } = MW.Features.EchoNormal.createEditActions({
    MW, S, activeTab: (...a) => activeTab(...a), patchMedia: (...a) => patchMedia(...a),
    render: (...a) => render(...a), pickPathFor, charField, setCharCell, normalizePropertyPath,
    openVoiceChooser: (...a) => openVoiceChooser(...a), addCustomColumn, deleteCustomColumn, charTableHead,
    renameMedia: (...a) => renameMedia(...a), renameChar: (...a) => renameChar(...a),
    renameDiff: (...a) => renameDiff(...a), addDiff, diffsOf, animMediaOf, deleteCharOrDiff,
    pickNativePath, filePickerSpec, portraitOf,
  });

  /** 每个音频素材各自的“音效魔术师用途”草稿；默认不定义，由玩家按需选择。 */
  function audioMagicFor(name) {
    const map = S.audioMagic && !('mode' in S.audioMagic) ? S.audioMagic : (S.audioMagic = {});
    if (!name) return { mode: 'none', fx: '机器人' };
    if (!map[name] || typeof map[name] !== 'object') map[name] = { mode: 'none', fx: '机器人' };
    return map[name];
  }

  /* ---------------- 数据同步 ---------------- */
  let _mediaParseSrc, _mediaParseSummary;
  function syncMedia() {
    const srcText = MW.S.doc && MW.S.doc.media;
    if (!S.media.length || srcText !== _mediaParseSrc || MW.S.summary !== _mediaParseSummary) {
      _mediaParseSrc = srcText; _mediaParseSummary = MW.S.summary;
      S.media = parseMediaText(srcText);
      if (!S.media.length && MW.S.summary && MW.S.summary.mediaAssets) {
        // 兜底：老工程 media 文本解析失败时，退回服务端解析结果
        S.media = Object.keys(MW.S.summary.mediaAssets).map((n) => ({ name: n, type: 'Background', args: {} }));
      }
    }
    if (S.sel) {
      const again = S.media.find((m) => m.name === S.sel.name);
      S.sel = again || null;
    }
    if (Array.isArray(S.fixed)) {
      S.fixed = S.fixed.filter((n) => S.media.some((m) => m.name === n && m.type !== 'Audio' && m.type !== 'BGM'));
    }
  }
  async function load() {
    try {
      if (MW.S.source?.path && !MW.S.episodes?.length) {
        try { const e = await MW.api.episodes(); if (e && e.episodes) MW.S.episodes = e.episodes; } catch (_) { /* ignore */ }
      }
      if (!MW.S.doc) {
        const r = await MW.api.bootstrap();
        MW.S.doc = r.doc; MW.S.summary = r.summary; MW.S.catalog = r.catalog;
        MW.markSaved?.(MW.S.doc);
        MW.EchoOrder?.ensure?.(MW.S.doc);
      }
      syncMedia();
      S.ready = true;
      setTimeout(maybeRelocate, 700);
      ensureTab();
      if (!S.dbgDone) {
        // 调试参数只应用一次：applyDebug 即使返回 false 也可能改过选中页签/行
        const handled = applyDebug();
        S.dbgDone = true;
        if (handled) { render(); return; }
      }
      render();
    } catch (e) {
      if (root) {
        root.innerHTML = MW.UIState ? MW.UIState.errorHTML({ className: 'en-load-error', title: '加载失败', message: e.message || e, hint: '请检查素材是否完整、本地服务是否在运行，再点「重试」。', actions: [{ html: '<button type="button" class="btn small" data-en-retry>重试</button>' }] }) : `<div class="en-load-error">加载失败：${esc(e.message)}</div>`;
        root.querySelector('[data-en-retry]')?.addEventListener('click', () => { if (root) root.innerHTML = MW.UIState?.loadingHTML?.({ text: '正在重新加载…' }) || ''; load(); });
      }
    }
  }

  /* ---------------- 页签 ---------------- */
  function tabTitle(t) {
    if (t.kind === 'media') return '媒体-' + (EDITORS.find((e) => e.key === t.type) || {}).label;
    if (t.kind === 'char') return '角色-' + t.name;
    return t.ep ? '剧本-' + t.ep : '当前剧本';
  }
  function tabIcon(t) {
    if (t.kind === 'media') return (EDITORS.find((e) => e.key === t.type) || {}).icon || 'layers';
    if (t.kind === 'char') return 'user';
    return 'note';
  }
  function ensureTab() {
    if(!S.tabs.length&&currentEp())activateScript(currentEp());
    if (!S.tabs.length) {
      const tab = { id: 'media-Pos', kind: 'media', type: 'Pos' };
      S.tabs.push(tab);
      S.active = 'media-Pos';
      const first = mediaOf(tab)[0];
      if (first) S.sel = first;
    }
    if (!S.active) S.active = S.tabs[0].id;
  }
  function openTab(tab) {
    const ex = S.tabs.find((t) => t.id === tab.id);
    if (!ex) S.tabs.push(tab);
    S.active = tab.id;
    S.sel = null; S.selDiff = null; S.menu = null;
    if (tab.kind === 'char') {
      const d = diffsOf(tab.name)[0] || 'default';
      S.selDiff = { name: tab.name, diff: d };
      S.sel = animMediaOf(tab.name, d);
    } else if (tab.kind === 'media') {
      // 原版打开页签即选中第一项，右侧属性与画布立刻有内容
      const first = mediaOf(tab)[0];
      if (first) S.sel = first;
    }
    render();
  }
  function closeTab(id) {
    const i = S.tabs.findIndex((t) => t.id === id);
    if (i < 0) return;
    S.tabs.splice(i, 1);
    if (S.active === id) S.active = S.tabs.length ? S.tabs[Math.max(0, i - 1)].id : '';
    if (!S.tabs.length) ensureTab();
    render();
  }
  function activeTab() {
    return S.tabs.find((t) => t.id === S.active) || null;
  }

  /* ---------------- 渲染 ---------------- */
  const IPW_COLORS = {
    green: '#00aa00', blue: '#0000bb', purple: '#aa00aa',
    magenta: '#dd00aa', orange: '#ddaa00', red: '#aa0000',
    control: '#00aaaa', anchor: '#00aaaa',
  };
  const IPW_HELP = {
    green: '位置 + 缩放', blue: '文本位置', purple: '聊天窗子区',
    magenta: '动态气泡文本范围', orange: '点网格起止', red: '动画左右界',
    control: '曲线控制点', anchor: '曲线锚点',
  };
  const ECHO_BG_SOLID = {
    black: '#000000',
    white: '#ffffff',
    greenscreen: 'rgb(0,177,64)',
    notetext: 'rgb(118,185,0)',
  };
  const ECHO_EMPTY_KEYS = new Set(['', 'empty', 'none', 'na', 'transparent']);
  const enState = {
    get drag() { return drag; }, set drag(v) { drag = v; },
    get normEditor() { return normEditor; }, set normEditor(v) { normEditor = v; },
    get previewAudio() { return previewAudio; }, set previewAudio(v) { previewAudio = v; },
    get root() { return root; }, set root(v) { root = v; },
  };
  const { captureScroll, restoreScroll, leftContentKey, syncLeftState, revealInlineOnly, normalRenderSig, render, projName, currentEp, sourceLabel, leftHTML } = MW.Features.EchoNormal.createRenderLeft({
    MW,
    st: enState,
    EDITORS,
    S,
    bind: (...a) => bind(...a),
    esc,
    icon,
    openEpisode,
    activeTab: (...a) => activeTab(...a),
    centerHTML: (...a) => centerHTML(...a),
    footerHTML: (...a) => footerHTML(...a),
    groupMedia: (...a) => groupMedia(...a),
    rightHTML: (...a) => rightHTML(...a),
    pickedDiffs,
    bindAttrDialog: (...a) => bindAttrDialog(...a),
    charGroups: (...a) => charGroups(...a),
    refreshVideoList: (...a) => refreshVideoList(...a),
    scrollCharToActive: (...a) => scrollCharToActive(...a),
    syncDiffSelection: (...a) => syncDiffSelection(...a),
  });
  const { centerHTML, toolbarHTML, filterOptions, mediaOf, shownMediaOf, openRigStudio, openLive2D, openSpine, mediaBody, displayImage, isImagePath, groupedPreviewPath, spriteCompositeHTML, cardKindLabel, cardKindTag, cardHTML } = MW.Features.EchoNormal.createCardsView({
    MW,
    ECHO_BG_SOLID,
    ECHO_EMPTY_KEYS,
    EDITORS,
    MediaCodec,
    S,
    TYPE_META,
    Folders,
    esc,
    icon,
    parseMediaText,
    render: (...a) => render(...a),
    syncMedia: (...a) => syncMedia(...a),
    tabIcon: (...a) => tabIcon(...a),
    tabTitle: (...a) => tabTitle(...a),
    charBody: (...a) => charBody(...a),
    charTableLines: (...a) => charTableLines(...a),
    charsRows: (...a) => charsRows(...a),
    diffsOf: (...a) => diffsOf(...a),
    ensureCharHead: (...a) => ensureCharHead(...a),
    portraitOf: (...a) => portraitOf(...a),
    videoBody: (...a) => videoBody(...a),
  });
  const { rightHTML, fixedMedia, fixPreview, unfixPreview, canvasTarget, ipwHTML, ipwRefine, rgbaOf, textAppearanceCSS, bubbleTestTextHTML, bubbleSampleLines, previewContent, canvasObjBox } = MW.Features.EchoNormal.createPreviewView({
    MW,
    ECHO_BG_SOLID,
    ECHO_EMPTY_KEYS,
    IPW_COLORS,
    IPW_HELP,
    S,
    TYPE_META,
    esc,
    icon,
    ipwBoxCorner,
    ipwBoxCornerPatch,
    ipwDots,
    ipwPatch,
    vec,
    bubbleGeometry: (...a) => bubbleGeometry(...a),
    canvasHTML: (...a) => canvasHTML(...a),
    displayImage: (...a) => displayImage(...a),
    isImagePath: (...a) => isImagePath(...a),
    positioned: (...a) => positioned(...a),
    render: (...a) => render(...a),
    spriteCompositeHTML: (...a) => spriteCompositeHTML(...a),
    animMediaOf: (...a) => animMediaOf(...a),
    patchMedia: (...a) => patchMedia(...a),
    portraitOf: (...a) => portraitOf(...a),
    propsHTML: (...a) => propsHTML(...a),
    videoRightHTML: (...a) => videoRightHTML(...a),
  });
  const { canvasHTML, fitSnapshot, clearFitRestore, bindFitUndoGuard, fitCanvasObject, restoreFitCanvas, footerHTML } = MW.Features.EchoNormal.createCanvasView({
    MW,
    st: enState,
    CanvasFit,
    ECHO_BG_SOLID,
    ECHO_EMPTY_KEYS,
    IPW_COLORS,
    IPW_HELP,
    MEDIA_DEFAULTS,
    NEW_BUTTONS,
    S,
    TYPE_META,
    esc,
    icon,
    ipwDots,
    vec,
    activeTab: (...a) => activeTab(...a),
    bubbleGeometry: (...a) => bubbleGeometry(...a),
    canvasObjBox: (...a) => canvasObjBox(...a),
    canvasTarget: (...a) => canvasTarget(...a),
    displayImage: (...a) => displayImage(...a),
    fixedMedia: (...a) => fixedMedia(...a),
    ipwHTML: (...a) => ipwHTML(...a),
    positioned: (...a) => positioned(...a),
    previewContent: (...a) => previewContent(...a),
    render: (...a) => render(...a),
    charsRows: (...a) => charsRows(...a),
    patchMedia: (...a) => patchMedia(...a),
    videoFooterHTML: (...a) => videoFooterHTML(...a),
  });
  const { refocus, refreshCanvasOnly, bindCanvas, onDragMove, onDragEnd, menuItem, openTabMenu, openCardMenu, openCanvasMenu, lineOrOne, openSoundStudioWithAudio } = MW.Features.EchoNormal.createCanvasDrag({
    MW,
    st: enState,
    S,
    Folders,
    activeTab: (...a) => activeTab(...a),
    canvasHTML: (...a) => canvasHTML(...a),
    act: (...a) => act(...a),
    audioMagicFor: (...a) => audioMagicFor(...a),
    canvasTarget: (...a) => canvasTarget(...a),
    closeTab: (...a) => closeTab(...a),
    ipwBoxCorner: (...a) => ipwBoxCorner(...a),
    ipwBoxCornerPatch: (...a) => ipwBoxCornerPatch(...a),
    ipwDots: (...a) => ipwDots(...a),
    ipwPatch: (...a) => ipwPatch(...a),
    IPW_HELP,
    patchMedia: (...a) => patchMedia(...a),
    pickNewTab: (...a) => pickNewTab(...a),
    positioned: (...a) => positioned(...a),
    render: (...a) => render(...a),
    vec: (...a) => vec(...a),
  });
  const { act, firstOf, insertLine, pickNewTab, toggleSwap, doSwap, switchVariant, stepValue, doApply, doApplyDiff, syntaxFor, diffSyntax, mediaPreviewActive, stopAllPlayback, previewSound, copyText, onKey } = MW.Features.EchoNormal.createNormalActions({
    MW,
    st: enState,
    EDITORS,
    S,
    TYPE_META,
    VARIANTS,
    Folders,
    SmartFolders,
    newEpisode,
    activeTab: (...a) => activeTab(...a),
    fitCanvasObject: (...a) => fitCanvasObject(...a),
    fixPreview: (...a) => fixPreview(...a),
    ipwRefine: (...a) => ipwRefine(...a),
    lineOrOne: (...a) => lineOrOne(...a),
    load: (...a) => load(...a),
    mediaOf: (...a) => mediaOf(...a),
    shownMediaOf: (...a) => shownMediaOf(...a),
    openSoundStudioWithAudio: (...a) => openSoundStudioWithAudio(...a),
    openTab: (...a) => openTab(...a),
    refocus: (...a) => refocus(...a),
    refreshCanvasOnly: (...a) => refreshCanvasOnly(...a),
    render: (...a) => render(...a),
    restoreFitCanvas: (...a) => restoreFitCanvas(...a),
    unfixPreview: (...a) => unfixPreview(...a),
    pickedDiffs,
    addChar: (...a) => addChar(...a),
    addDiff: (...a) => addDiff(...a),
    animMediaOf: (...a) => animMediaOf(...a),
    batchCharacters: (...a) => batchCharacters(...a),
    charField: (...a) => charField(...a),
    charGroups: (...a) => charGroups(...a),
    clearDiffPicks: (...a) => clearDiffPicks(...a),
    copyAttributes: (...a) => copyAttributes(...a),
    copyDiffRows: (...a) => copyDiffRows(...a),
    copyElements: (...a) => copyElements(...a),
    deleteCharOrDiff: (...a) => deleteCharOrDiff(...a),
    deleteDiffs: (...a) => deleteDiffs(...a),
    deleteMedia: (...a) => deleteMedia(...a),
    diffId: (...a) => diffId(...a),
    diffsOf: (...a) => diffsOf(...a),
    duplicateMedia: (...a) => duplicateMedia(...a),
    exportScripts: (...a) => exportScripts(...a),
    handleVideoKey: (...a) => handleVideoKey(...a),
    moveMedia: (...a) => moveMedia(...a),
    openProjectSettings: (...a) => openProjectSettings(...a),
    openRelocateDialog: (...a) => openRelocateDialog(...a),
    pasteAttributes: (...a) => pasteAttributes(...a),
    pasteDiffAttrs: (...a) => pasteDiffAttrs(...a),
    pasteDiffRows: (...a) => pasteDiffRows(...a),
    pasteElements: (...a) => pasteElements(...a),
    patchMedia: (...a) => patchMedia(...a),
    pickDiff: (...a) => pickDiff(...a),
    selectedDiffList: (...a) => selectedDiffList(...a),
    setCharCell: (...a) => setCharCell(...a),
    sortMedia: (...a) => sortMedia(...a),
    syncDiffSelection: (...a) => syncDiffSelection(...a),
    validCharName: (...a) => validCharName(...a),
  });
  /* ---------------- 中：页签 + 主体 ---------------- */
  /* ---------------- 右：画布 + 属性 ---------------- */
  /* ---------------- 交互绑定（实现见 features/echo-normal/bind-events.js） ---------------- */
  const { bind } = MW.Features.EchoNormal.createBindEvents({
    MW, S, TYPE_META, MEDIA_DEFAULTS, EDITORS, NEW_BUTTONS,
    Folders,
    getRoot: () => root,
    openTab: (...a) => openTab(...a),
    openEpisode: (...a) => openEpisode(...a),
    openEpisodeMenu: (...a) => openEpisodeMenu(...a),
    syncLeftState: (...a) => syncLeftState(...a),
    render: (...a) => render(...a),
    mediaOf: (...a) => mediaOf(...a),
    shownMediaOf: (...a) => shownMediaOf(...a),
    diffsOf: (...a) => diffsOf(...a),
    closeTab: (...a) => closeTab(...a),
    openTabMenu: (...a) => openTabMenu(...a),
    act: (...a) => act(...a),
    batchCharacters: (...a) => batchCharacters(...a),
    activeTab: (...a) => activeTab(...a),
    doSwap: (...a) => doSwap(...a),
    mediaPreviewActive: (...a) => mediaPreviewActive(...a),
    stopAllPlayback: (...a) => stopAllPlayback(...a),
    previewSound: (...a) => previewSound(...a),
    openCardMenu: (...a) => openCardMenu(...a),
    bindDiffCards: (...a) => bindDiffCards(...a),
    bindVideo: (...a) => bindVideo(...a),
    INLINE_VALUE_ACT: (...a) => INLINE_VALUE_ACT(...a),
    startInlineValueEdit: (...a) => startInlineValueEdit(...a),
    editAction: (...a) => editAction(...a),
    copyText: (...a) => copyText(...a),
    setCharMedia: (...a) => setCharMedia(...a),
    patchMedia: (...a) => patchMedia(...a),
    fxStrokesOf: (...a) => fxStrokesOf(...a),
    fxRgba: (...a) => fxRgba(...a),
    audioMagicFor: (...a) => audioMagicFor(...a),
    stepValue: (...a) => stepValue(...a),
    batchAdd: (...a) => batchAdd(...a),
    openSpine: (...a) => openSpine(...a),
    openLive2D: (...a) => openLive2D(...a),
    filePickerSpec: (...a) => filePickerSpec(...a),
    importMediaPaths: (...a) => importMediaPaths(...a),
    addMedia: (...a) => addMedia(...a),
    refocus: (...a) => refocus(...a),
    bindCanvas: (...a) => bindCanvas(...a),
    revealInlineOnly: (...a) => revealInlineOnly(...a),
  });

  /* ---------------- 动作 ---------------- */
  /* ---------------- 无头测试入口 ---------------- */
  function applyDebug() {
    let q;
    try { q = new URLSearchParams(location.search); } catch (_) { return false; }
    const tab = q.get('tab');
    if (tab === 'script') {
      const ep = q.get('ep') || (MW.S.source && MW.S.source.episode) || '';
      if (ep) {
        if (!S.tabs.some((x) => x.id === 'script-' + ep)) S.tabs.push({ id: 'script-' + ep, kind: 'script', ep });
        S.active = 'script-' + ep;
      }
    }
    const ln = parseInt(q.get('line'), 10);
    if (ln > 0) { S.lineSel = ln; if (MW.S.selection) MW.S.selection.line = ln; }
    const mt = q.get('media');
    if (mt && EDITORS.some((e) => e.key === mt)) {
      const id = 'media-' + mt;
      if (!S.tabs.some((x) => x.id === id)) S.tabs.push({ id, kind: 'media', type: mt });
      S.active = id;
      if (!q.get('sel')) {
        const first = mediaOf({ kind: 'media', type: mt })[0];
        S.sel = first || null;
        S.multi = first ? [first.name] : [];
      }
    }
    const ch = q.get('char');
    if (ch) {
      const id = 'char-' + ch;
      if (!S.tabs.some((x) => x.id === id)) S.tabs.push({ id, kind: 'char', name: ch });
      S.active = id;
      const d = q.get('diff') || diffsOf(ch)[0] || 'default';
      S.selDiff = { name: ch, diff: d };
      S.sel = animMediaOf(ch, d);
    }
    if (q.get('sel')) {
      const m = S.media.find((x) => x.name === q.get('sel'));
      if (m) S.sel = m;
    }
    const rglmenu = q.get('rglmenu');
    if (rglmenu) {
      setTimeout(() => { const ed = MW.RGLEditor && MW.RGLEditor.getInstance && MW.RGLEditor.getInstance(); if (ed) MW.RGLEditor.debugMenu(rglmenu); }, 500);
    }
    const seq = q.get('epseq');
    if (seq) {
      const list = seq.split(',').map((s) => s.trim()).filter(Boolean);
      setTimeout(async () => { for (const e2 of list) await openEpisode(e2); render(); }, 0);
      return true;
    }
    return false;
  }

  /* ---------------- 挂载 ---------------- */
  function mount() {
    root = document.getElementById('echoNormal');
    if (!root) return;
    bindFitUndoGuard();
    const tryLoad = () => {
      if (MW.S && MW.S.doc) load();
      else if(!MW.S.ready)setTimeout(tryLoad, 300);
    };
    tryLoad();
    document.addEventListener('keydown', onKey);
    document.addEventListener('click', onDocClick);
    document.addEventListener('pointermove', onDragMove);
    document.addEventListener('pointerup', onDragEnd);
    document.addEventListener('pointercancel', () => {
      if (!drag) return;
      if (drag.el) drag.el.classList.remove('dragging');
      drag = null; refreshCanvasOnly();
    });
    window.addEventListener('blur', () => {
      if (!drag) return;
      if (drag.el) drag.el.classList.remove('dragging');
      drag = null; refreshCanvasOnly();
    });
    document.addEventListener('dragover', onFileDragOver);
    document.addEventListener('drop', onFileDrop);
    document.addEventListener('dragleave', (e) => { if (!e.relatedTarget) hideFileDropHint(); });
    window.addEventListener('blur', hideFileDropHint);
    if (MW.on) {
      MW.on('project',({keepTabs}={})=>{
        S._normRev = (S._normRev || 0) + 1;
        stopAllPlayback();
        if(!S.ready)S.ready=true;
        if(!keepTabs){S.tabs=[];S.active='';}
        S.lineSel=0;S.sel=S.selDiff=null;S.menu=null;S.audioMagic={};
        S.openFolder={};S.selFolder=null;Folders.closeAnimPicker();
        S.fitRestore={};S.videos=[];S.videoSel='';S.videoDoc=null;S.videoPending=null;
        if(currentEp())activateScript(currentEp());
        syncMedia();ensureTab();
        // 首次打开工程：立即用新 doc 重绘左树/卡片/角色，不等后续 compiled/doc 的延迟刷新
        if (MW.S.mode === 'normal' && S.ready) requestAnimationFrame(() => { try { syncMedia(); render(); } catch (e) { console.error(e); } });
      });
      MW.on('video-detached', (path) => {
        if (S.videoSel === path) S.videoSel = '';
        delete S.videoKeyDraft[path];
        S.videoDoc = null;
        if (MW.S.mode === 'normal' && activeTab()?.type === 'Video') refreshVideoList(true);
      });
      MW.on('mode', () => {
        clearTimeout(normRenderTimer);
        if (MW.S.mode!=='normal' || !S.ready) return;
        syncMedia(); S.lineSel=MW.S.selection.line;
        // 切出普通模式期间 DOM 一直在（只是 CSS 隐藏）：若文档/页签/选中项都没变，只原位同步左栏状态即可秒切
        if (root && S._lastRenderSig && S._lastRenderSig === normalRenderSig() && root.querySelector('.en-left')) {
          syncLeftState(); S._lastBoundTabId = S.active || '';
          const ed = normEditor;
          if (ed && MW.S.selection.line && ed.getLine() !== MW.S.selection.line && !ed.el.contains(document.activeElement)) {
            ed.setLine(MW.S.selection.line);
          }
          return;
        }
        render();
      });
      MW.on('doc', () => {
        S._normRev = (S._normRev || 0) + 1;
        if (MW.S.mode !== 'normal' || !S.ready) return;
        syncMedia();
        // 打开另一个真实工程后重新检测脱机素材（同一工程只弹一次）
        setTimeout(maybeRelocate, 500);
        // 普通模式左树/页签/属性必须跟随 doc 更新（导入、改名、切集后不再停在旧数据）；
        // 若用户正在内联输入数值/名称（.val-inline-input），先延后重绘以免打断输入。
        const deferDocRender = () => {
          clearTimeout(normRenderTimer);
          normRenderTimer = setTimeout(() => {
            if (root && root.querySelector('.val-inline-input')) { deferDocRender(); return; }
            try { render(); } catch (e) { console.error(e); }
          }, 120);
        };
        deferDocRender();
      });
      MW.on('asset-loaded', MW.debounce(() => {
        if (MW.S.mode !== 'normal' || !S.ready) return;
        const tab = activeTab();
        // 只局部刷新当前预览画布（IPW 绿点按原图尺寸重算），不重建卡片与剧本编辑器 DOM。
        if (!tab || (tab.kind !== 'media' && tab.kind !== 'char')) return;
        for(const img of document.querySelectorAll('#echoNormal [data-font-card]')){
          const media=S.media.find(m=>m.name===img.dataset.fontCard);if(!media)continue;
          const sample=MW.Stage.textSample(media,'测试文本 Aa 123');
          img.src=sample.url;img.width=sample.width;img.height=sample.height;
        }
        const obj = canvasTarget();
        if (!obj) return;
        if (['Animation', 'Sprite', 'Background', 'Bubble', 'Balloon', 'DynamicBubble', 'ChatWindow', 'GroupedAnimation',
             'Text', 'RichText', 'StrokeText', 'HPLabel'].includes(obj.type)) {
          try { refreshCanvasOnly(); } catch (e) { /* 忽略单次重绘异常 */ }
        }
      }, 120));
      MW.on('compiled', (change) => {
        if (MW.S.mode !== 'normal'||change?.kind==='text'||change?.kind==='appearance'||change?.kind==='same') return;
        syncMedia();
        const t = activeTab();
        if (t && t.kind === 'script' && normEditor && normEditor.setDiagnostics) {
          normEditor.setDiagnostics((MW.S.diags && MW.S.diags.errors) || []);
        }
      });
    }
  }
  function onDocClick(e) {
    if (!S.menu) return;
    if (e.target && e.target.closest && e.target.closest('.en-menu')) return;
    S.menu = null;
    const m = root && root.querySelector('.en-menu');
    if (m) m.remove();
  }

  // 跨模块只经公开入口访问普通模式编辑器与会话（不直接读写内部字段）。
  MW.echoNormalEditor = () => normEditor;
  MW.closeEchoNormal = () => {
    const ed = normEditor;
    normEditor = null;
    clearTimeout(normRenderTimer);
    normRenderTimer = null;
    try { ed?.destroy(); } catch (e) { /* 忽略销毁期异常 */ }
    const host = document.getElementById('echoNormal');
    if (host) host.replaceChildren();
  };

  window.MWEcho = {
    reload: () => load(),
    locateMedia: () => openRelocateDialog(),
    state: S,
    open: (t) => openTab(t),
    openScript: (ep) => openEpisode(ep || currentEp() || '当前剧本'),
    openEpisode: (ep) => openEpisode(ep),
    // 官方交互复刻调试接口（供无头验收使用）
    debug: {
      ipwDots: () => ipwDots(canvasTarget()),
      copyAttrs: copyAttributes,
      pasteAttrs: pasteAttributes,
      sortByName: () => sortMedia('name'),
      moveMedia: moveMedia,
      rename: renameMedia,
      attrDlg: () => S.attrDlg,
      multi: () => S.multi.slice(),
      addMedia: (type, path, name) => addMedia(type, path, name),
      deleteMedia: (name) => deleteMedia(name),
      duplicateMedia: (name) => duplicateMedia(name),
      makeMediaLine: (type, name, path) => makeMediaLine(type, name, path),
      patchMedia: (name, patch, label) => patchMedia(name, patch, label),
      sync: () => syncMedia(),
      parseMediaText: (text) => parseMediaText(text),
      ser: ser,
      batchAdd: batchAdd,
      checkMedia: () => checkMediaMissing(),
      relocate: (preset) => openRelocateDialog(preset),
      openTab: (t) => openTab(t),
      openVoice: (name, subtype) => openVoiceChooser(name, subtype),
    },
  };

  // 先挂载公开调试接口，再启动界面挂载；即使首屏挂载出现异常也不会丢掉 MWEcho。
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mount);
  else mount();
})();
