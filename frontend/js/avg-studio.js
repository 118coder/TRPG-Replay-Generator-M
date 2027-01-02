/* 摸工坊 · AVG 剧本工作台（第四模式）
 * 数据全部来自 MW.S.doc / MW.S.tl.segments / MW.S.episodes；
 * 每一张卡片卡都绑定一条真实剧本行，选中时复用 MW.selectLine() 的舞台预览与声音。
 */
(function () {
  'use strict';
  const MW = window.MW;
  if (!MW) return;
  const { $, $$, esc, clamp, debounce, fmtTime } = MW;
  const S = MW.S;

  /* ---------------- 常量 ---------------- */
  const EMPTY = {
    chapter: '还没有剧本。在剧本里写一行 #s 剧本名，或先导入一本剧本。',
    fragment: '这个剧本还没有片段。场景切换（<background>）会自动分出新的片段。',
    block: '没有可编辑的卡片。写一句台词，或点「插入卡片」。',
    unselected: '未选中卡片 · 点一张卡片开始编辑，检查结果与舞台预览会同步过来。',
    preview: '预览未就绪：先选中一个有画面的卡片，右侧会复用舞台画面。',
    perf: '还没有演出轨道。给镜头 / 特效写一行指令，演出轨就会出现。',
    search: '没有匹配的剧本、片段或卡片。换个关键词试试。',
    reference: '引用来源：本卡片没有引用素材。插入 <background> / 语音后这里会显示出处。',
    resource: '持续资源：本段没有持续播放的 BGM 或效果音。',
    console: '调试控制台还没有日志。进入调试后，选一句台词即可看到变量与资源快照。',
  };
  const VIEWS = [
    { id: 'card', name: '卡片' }, { id: 'text', name: '源码' }, { id: 'json', name: 'JSON' },
  ];
  /** 菜单里默认用的角色名：取角色表里第一个非 KP 的 */
  function firstCast() {
    const t = String((window.MW.S.doc && window.MW.S.doc.chars) || '');
    for (const row of t.split(/\r?\n/).slice(1)) {
      const n = row.split(/\t/)[0].trim();
      if (n && n !== 'KP') return n;
    }
    return '角色名';
  }
  const KIND_LABEL = MW.ScriptCard.KIND_LABEL;

  /* ---------------- 状态 ---------------- */
  function freshState() {
    let view = 'card', layout = 'advanced';
    try {
      const v = localStorage.getItem('mw.avgView'); if (VIEWS.some((x) => x.id === v)) view = v;
      const l = localStorage.getItem('mw.avgLayout'); if (l === 'basic' || l === 'advanced') layout = l;
    } catch (e) {}
    return {
      chapterId: '', fragmentId: '', openTabs: [], activeTabId: '', selected: [], anchor: 0,
      view, layout, debug: false, perfFullscreen: false,
      preview: { frame: 0, blockId: '', playing: false, inherit: true, zoom: 1 },
      restoredFragment: false,
    };
  }
  if (!S.avg) S.avg = freshState();
  const A = S.avg;
  MW.on('project',()=>{
    // 切工程时旧的检查器/正文输入框会被换掉：先失焦，避免 isTypingInAvg 把新工程渲染挡住。
    const ae = document.activeElement;
    if (ae && ae.closest && ae.closest('#avgStudio') && ae.blur) ae.blur();
    paintedBlocks=[];cancelAnimationFrame(renderRAF);renderRAF=0;searchText='';continuous=null;
    cardView=null;revealBlock=false;clipboard=[];clipboardProps=null;disabledChapters.clear();lastModelKey='';Object.assign(A,freshState());
  });

  let root, treeEl, blocksEl, previewEl, inspectorEl;
  let chapters = [], fragments = [], blocks = [];
  let explicitChapters = false;
  let disabledChapters = new Set();
  let treeCollapsed = false;
  let searchText = '';
  let insertMenu = null, clipboard = [], clipboardProps = null;
  let lastSelectWasSelected = null;
  let continuous = null;
  let renderRAF = 0, paintedBlocks=[];
  let built = false, cardView=null, revealBlock=false, lastModelKey='', lastModelRgl=null, lastModelTl=null;
  let followLineNo = 0, pendingFollow = 0, previewRange = null, avgProgressLine = 0;
  // 「定位剧本位置」在 AVG 源码视图里高亮的整句；剧本一改就作废
  let locateMark = null, locateDoc = null;
  function locateHit(line) {
    if (!locateMark) return false;
    if (locateDoc !== (S.doc && S.doc.rgl)) { locateMark = null; return false; }
    return line >= locateMark.from && line <= locateMark.to;
  }
  // 只滚动目标所在的窗格。浏览器 scrollIntoView 还会带动外层工作区。
  function revealIn(box,row,horizontal=false){
    if(!row||!box)return;
    const a=box.getBoundingClientRect(),b=row.getBoundingClientRect();
    if(horizontal)box.scrollLeft+=b.left<a.left?b.left-a.left:Math.max(0,b.right-a.right);
    else if(b.bottom<=a.top||b.top>=a.bottom)box.scrollTop+=b.top-a.top-Math.max(0,(a.height-b.height)*.35);
    else if(b.height<=a.height)box.scrollTop+=b.top<a.top?b.top-a.top:Math.max(0,b.bottom-a.bottom);
  }
  try {
    const savedDisabled = MW.Shared.readJSON('mw.avgDisabled', []);
    disabledChapters = new Set(Array.isArray(savedDisabled) ? savedDisabled : []);
    treeCollapsed = localStorage.getItem('mw.avgTreeCollapsed') === '1';
  } catch (e) {}

  /* ---------------- 模型：真实剧本 → 剧本 / 片段 / 卡片 ---------------- */
  function buildModel(force=false) {
    const curRgl = (S.doc && S.doc.rgl) || '';
    const lang = MW.CommandZh?.language?.() || '';
    const mKey = `${disabledChapters.size}|${[...disabledChapters].join(',')}|${lang}`;
    if (!force && lastModelRgl === curRgl && lastModelTl === S.tl && lastModelKey === mKey && blocks.length) return;
    lastModelRgl = curRgl; lastModelTl = S.tl; lastModelKey = mKey;
    const rgl = curRgl.split('\n');
    const times = (S.tl && S.tl.stmts) || [];
    const segs = rgl.map((raw, i) => ({ ...times[i], raw, line:i+1, kind:MW.parseLine(raw).type })).filter(s=>!/^\s*[<〈]AVG分段[>〉](?:[:：].*)?\s*$/i.test(s.raw)&&!/^\s*#\s*(?:机位:|mw-(?:pos:|track:|dialog:|fragment\b))/i.test(s.raw));
    const ep = (MW.currentEpisode && MW.currentEpisode()) || (S.source && S.source.episode) || (S.localBundle && S.localBundle.episode) || (S.doc && S.doc.meta && S.doc.meta.name) || '当前工程';

    // 剧本：优先剧本里的 #s 行，其次 timeline.chapters，最后退化成单个剧本（用 episodes 命名）
    chapters = [];
    explicitChapters = false;
    rgl.forEach((line, i) => {
      const p = MW.parseLine(line);
      if (p.type === 'comment' && p.chapter) {
        const id = 'ch-' + (i + 1);
        explicitChapters = true;
        chapters.push({ id, line: i + 1, start: i + 1, end: rgl.length, title: p.title || `剧本 ${chapters.length + 1}`, episode: ep, disabled: disabledChapters.has(id) });
      }
    });
    if (chapters.length && chapters[0].start>1) chapters[0].start=1;
    if (chapters.length) chapters.forEach((c, i) => { if (i < chapters.length - 1) c.end = chapters[i + 1].line - 1; });
    else {
      const tcs = (S.tl && S.tl.chapters) || [];
      if (tcs.length) chapters = tcs.map((c, i) => ({ id: 'ch-' + (i + 1), line: c.line || 1, start: i ? c.line || 1 : 1, end: tcs[i+1] ? tcs[i+1].line-1 : rgl.length, title: c.title || `剧本 ${i + 1}`, episode: ep, disabled: false }));
      else chapters = [{ id: 'ch-current', line: 1, start: 1, end: rgl.length, title: ep, episode: ep, disabled: false }];
    }

    // #s 保留为上级剧本。每次切背景都新起一段，不按字数或行数切分。
    // 拖入转场后会在两句之间重铺当前背景（<fx:trans.*> + 同景 <background>）；
    // 同景重铺不是新场景，留在当前片段里，避免把后面的卡片切走、让刚插入的转场看起来跑到段尾。
    // 连续分段标记和紧随其后的背景合并，手动标题优先；开头的注释随首段。
    fragments = [];
    for (const ch of chapters) {
      let start=ch.start, title='', count=0, content=false, manual=false, lastBg='';
      const push=end=>{
        count++;
        fragments.push({id:`fr-${ch.id}-${start}`,chapterId:ch.id,
          title:title || (count===1?'开场':`片段 ${count}`),start,end});
      };
      for(let n=ch.start;n<=ch.end;n++){
        const raw=(rgl[n-1]||'').trim();
        if(!raw)continue;
        const line=/^[〈<＜《]/.test(raw)?MW.CommandZh.read(raw):raw;
        const marker=line.match(/^#\s*mw-fragment(?:\s+(.*))?$/i);
        const scene=/^<background>(?:<[^>]*>)?:/i.test(line);
        const sceneTarget=scene?String(MW.parseLine(line).target||'').trim().toLowerCase():'';
        const sameScene=!!scene && content && !!sceneTarget && sceneTarget===lastBg;
        if(marker || (scene && !sameScene)){
          if(content){push(n-1);start=n;title='';manual=false;content=false;lastBg='';}
          if(marker){manual=true;title=marker[1]||title;continue;}
          if(!manual || !title)title=String(MW.AvgTools.sceneTitle(MW.parseLine(line).target)||'场景').slice(0,24);
          lastBg=sceneTarget;
        } else if(sameScene){
          lastBg=sceneTarget;
          content=true;
        }
        if(!scene && !line.startsWith('#'))content=true;
      }
      if(content || !count)push(ch.end);
      else fragments.at(-1).end=ch.end;
    }
    // 重新分段后清理失效的标签页，避免仍在查看一段不存在的旧片段。
    const entries=new Map([...chapters,...fragments].map(f=>[f.id,f]));
    A.openTabs=A.openTabs.filter(tab=>entries.has(tab.id));
    for(const tab of A.openTabs)tab.title=entries.get(tab.id).title;
    if(!entries.has(A.activeTabId))A.activeTabId='';
    if(!entries.has(A.fragmentId))A.fragmentId='';

    // 卡片：一条真实 segment = 一张卡，种类 / 标题 / 角色统一走 MW.ScriptCard
    blocks = segs.map((seg) => {
      const raw = String(seg.raw || '');
      const p = MW.parseLine(raw);
      const m = MW.ScriptCard.model({ line: seg.line, raw, parsed: p, seg, ov: MW.getOv(seg.line), label: seg.label || '' });
      const ch = chapters.find((c) => seg.line >= c.start && seg.line <= c.end) || chapters[0];
      const fr = fragments.find((f) => f.chapterId === (ch && ch.id) && seg.line >= f.start && seg.line <= f.end);
      return {
        id: 'blk-' + seg.line, line: seg.line,
        kind: m.kind, kindLabel: m.kindLabel, title: m.title,
        speaker: m.speaker, speakerLabel: m.speakerLabel, speakers: m.speakers, names: m.names,
        text: m.text, arg: m.arg, icon: m.icon, raw,
        start: seg.start || 0, frames: seg.frames || 0, note: seg.note || '',
        chapterId: ch ? ch.id : '', fragmentId: fr ? fr.id : '', parsed: p, model: m,
      };
    });
  }

  function chapterOf(id) { return chapters.find((c) => c.id === id) || null; }
  function fragmentOf(id) { return fragments.find((f) => f.id === id) || null; }
  function blockOf(id) { return blocks.find((b) => b.id === id) || null; }
  function blockByLine(line) { return blocks.find((b) => b.line === line) || null; }
  function blockSearchText(b) {
    const names = Array.isArray(b.names) ? b.names : [];
    return [b.title, b.speakerLabel || '', b.speaker || '', ...names, ...names.map((n) => MW.AvgTools.initials(n)),
      MW.CommandZh.chinese(b.raw), b.raw, fragmentOf(b.fragmentId)?.title || '', chapterOf(b.chapterId)?.title || ''].join(' ');
  }
  function visibleBlocks() {
    const tab = A.openTabs.find((t) => t.id === A.activeTabId);
    let list = blocks;
    if(searchText) return blocks.filter(b=>blockSearchText(b).toLowerCase().includes(searchText.toLowerCase()));
    if (tab && tab.kind === 'fragment') list = list.filter((b) => b.fragmentId === tab.id);
    else if (tab && tab.kind === 'chapter') list = list.filter((b) => b.chapterId === tab.id);
    else if (A.fragmentId) list = list.filter((b) => b.fragmentId === A.fragmentId);
    return list.filter((b) => !(chapterOf(b.chapterId) || {}).disabled);
  }

  /* ---------------- 渲染入口 ---------------- */
  function render() {
    // 同步 render 已是最新内容：取消排队的 renderSoon，避免同一拍画两遍（重复重排/镜像拷贝/检查器闪动）
    if (renderRAF) { cancelAnimationFrame(renderRAF); renderRAF = 0; }
    if (!root) return;
    root.style.display = S.mode === 'avg' ? '' : 'none';
    document.body.dataset.avgView = A.perfFullscreen ? 'perf' : A.debug ? 'debug' : 'script';
    document.body.dataset.avgLayout = A.layout;
    if (S.mode !== 'avg') return;
    // 合帧期间用户可能已经点进正文，不能再拆掉正在输入的控件。
    const typing=isTypingInAvg();
    if (A.debug) renderDebugPanes(); else if(!typing){ renderTree(); renderTabs(); }
    if(!typing)renderInspector();
    renderPreviewChrome(); updatePreviewTime();
    updateDebugChrome();
  }
  const renderSoon = () => { if (renderRAF) return; renderRAF = requestAnimationFrame(() => { renderRAF = 0; render(); }); };

  function isTypingInAvg() {
    const el = document.activeElement;
    return !!(el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable) && el.closest && el.closest('#avgStudio'));
  }

  /* ---------------- 试播（右侧预览，只播当前选择的本段） ---------------- */
  function blockInActiveTab(b) { return playback.blockInActiveTab(b); }
  function activeSegmentRange() { return playback.activeSegmentRange(); }
  /** 多选卡片的连续播放范围：从第一张选中卡到最后一帧选中卡；用于“仅播放所选”。 */
  function selectedSegmentRange() { return playback.selectedSegmentRange(); }
  /** 有选中卡片时，试播从选中的第一张卡开始，仍播到当前本段结尾。 */
  function selectionStartRange(base) { return playback.selectionStartRange(base); }
  function previewIsOn() { return playback.previewIsOn(); }
  function syncPreviewPlayBtn() {
    const btn = blocksEl?.querySelector('#avgPreviewPlay');
    const barBtn = previewEl?.querySelector('#avgPreviewBarPlay');
    const playing = previewIsOn();
    if (btn) {
      btn.innerHTML = `${MW.Atelier.svg(playing ? 'pause' : 'play')}${playing ? '暂停试播' : '试播'}`;
      btn.setAttribute('aria-pressed', playing ? 'true' : 'false');
      btn.title = playing ? '暂停右侧画面试播（当前本段）' : '在右侧画面试播当前本段';
    }
    if (barBtn) {
      barBtn.innerHTML = MW.Atelier.svg(playing ? 'pause' : 'play');
      barBtn.setAttribute('aria-pressed', playing ? 'true' : 'false');
      barBtn.setAttribute('aria-label', playing ? '暂停试播' : '试播当前本段');
      barBtn.title = playing ? '暂停试播' : '试播当前本段';
    }
    const st = previewEl?.querySelector('#avgSyncStatus');
    if (st && !A.debug) st.textContent = playing ? '试播中' : '预览就绪';
  }
  function startPreviewPlayback(rangeOverride = null) {
    if (A.debug) setDebug(false);
    if (A.perfFullscreen) setPerf(false);
    const base = rangeOverride || activeSegmentRange();
    const range = rangeOverride ? base : selectionStartRange(base);
    if (!range) return MW.toast('当前本段没有可播放的画面', 'warn');
    previewRange = range;
    A.preview.playing = true;
    S.time = clamp(range.from, 0, Math.max(0, (S.tl?.totalFrames || 1) - 1));
    MW.Stage?.invalidate?.();
    MW.Stage?.draw?.(S.time);
    MW.play();
    syncPreviewPlayBtn();
    paintAvgFollow();
  }
  function playSelected() {
    if (A.debug) return MW.toast('调试快照中：写操作已禁用', 'warn');
    const range = selectedSegmentRange();
    if (!range) return MW.toast('选中的卡片没有可播放的画面', 'warn');
    startPreviewPlayback(range);
  }
  function togglePreviewPlayback() { return playback.togglePreviewPlayback(); }

  /* ---------------- 剧本跟随播放（AVG 卡片） ---------------- */
  /* ---------------- 插入菜单 / 右键菜单 ---------------- */
  /* ---------------- 事件绑定 ---------------- */
  /* ---------------- 特性模块装配（features/avg-studio） ---------------- */
  const F = (MW.Features && MW.Features.AvgStudio) || {};
  const insertUI = F.createInsertMenu({
    MW, S, A, $, $$, esc, clamp, firstCast,
    getRoot: () => root, getMenu: () => insertMenu, setMenu: (m) => { insertMenu = m; },
    onInsert: (ci, ri) => doInsert(ci, ri), onKey: (e) => handleKey(e),
  });
  const openInsertMenu = insertUI.openInsertMenu;
  const drawInsertMenu = insertUI.drawInsertMenu;
  const closeMenus = insertUI.closeMenus;
  const help = F.createHelp({ MW, S, esc });
  const appendShortcuts = help.appendShortcuts;
  const showHelp = help.showHelp;
  const previewView = F.createPreviewView({
    MW, S, A, $, esc, fmtTime, clamp, EMPTY, blockOf, blockByLine, previewIsOn,
    getRange: () => previewRange || activeSegmentRange(),
    togglePreviewPlayback: () => togglePreviewPlayback(),
    paintAvgProgress: () => paintAvgProgress(),
    getPreviewEl: () => previewEl, getRoot: () => root,
  });
  const paintPreviewCaption = previewView.paintPreviewCaption;
  const renderPreviewChrome = previewView.renderPreviewChrome;
  const startMirror = previewView.startMirror;
  const updatePreviewTime = previewView.updatePreviewTime;
  const setTlView = previewView.setTlView;
  const playback = F.createPlayback({ MW, S, A, blockOf, fragmentOf, chapterOf, startPreviewPlayback });
  const nav = F.createNavigation({
    MW, A, blockOf, fragmentOf, visibleBlocks, getSearchText: () => searchText,
    renderSoon, updatePreviewTime: previewView.updatePreviewTime,
  });
  const openTab = nav.openTab;
  const closeTab = nav.closeTab;
  const followLine = nav.followLine;
  const selectBlock = nav.selectBlock;
  const blockOps = F.createBlockOps({
    MW, S, A, $, esc, clamp, blockOf, blockByLine, visibleBlocks, selectBlock, revealIn,
    render, renderSoon, buildModel, rebuildSoon: (...a) => rebuildSoon(...a), getBlocksEl: () => blocksEl,
    getClipboard: () => clipboard, setClipboard: (v) => { clipboard = v; },
    getClipboardProps: () => clipboardProps, setClipboardProps: (v) => { clipboardProps = v; },
  });
  const { writeText, writeRaw, applyProp, deleteSelected, duplicateSelected, moveBlock, copyBlocks, pasteBlocks, navBlock, copyProps, pasteProps } = blockOps;
  const actions = F.createActions({
    MW, A, VIEWS, blockOf, chapterOf, fragmentOf, firstCast,
    getFragments: () => fragments, getDisabledChapters: () => disabledChapters,
    openTab: nav.openTab, render, renderSoon,
  });
  const { treeMenu, toggleChapter, newFragment, newFolder, cycleView, setView, setLayout } = actions;
  const treeView = F.createTreeView({
    MW, S, A, $, esc, EMPTY, blockSearchText, revealIn, renderTabs: (...a) => renderTabs(...a),
    getTreeEl: () => treeEl, getBlocks: () => blocks, getChapters: () => chapters, getFragments: () => fragments,
    isExplicitChapters: () => explicitChapters, getSearchText: () => searchText, setSearchText: (v) => { searchText = v; },
    getTreeCollapsed: () => treeCollapsed, setTreeCollapsed: (v) => { treeCollapsed = v; },
  });
  const renderTree = treeView.renderTree;
  const debugView = F.createDebugView({
    MW, S, A, $, esc, fmtTime, EMPTY, blockOf, chapterOf, fragmentOf,
    getTreeEl: () => treeEl, getBlocksEl: () => blocksEl, getRoot: () => root,
    getAvgLogs: () => debugActions.getAvgLogs(), startMirror: previewView.startMirror,
  });
  const renderDebugPanes = debugView.renderDebugPanes;
  const updateDebugChrome = debugView.updateDebugChrome;
  const debugActions = F.createDebugActions({
    MW, S, A, $, render, updateDebugChrome: debugView.updateDebugChrome,
    clearPreviewRange: () => { previewRange = null; },
  });
  const setDebug = debugActions.setDebug;
  const setPerf = debugActions.setPerf;
  const keyboard = F.createKeyboard({
    MW, S, A, $, blockOf, blockByLine, closeTab: nav.closeTab, duplicateSelected: blockOps.duplicateSelected,
    copyBlocks: blockOps.copyBlocks, pasteBlocks: blockOps.pasteBlocks, cycleView: actions.cycleView,
    setLayout: actions.setLayout, moveBlock: blockOps.moveBlock, openInsertMenu: insertUI.openInsertMenu,
    navBlock: blockOps.navBlock, deleteSelected: blockOps.deleteSelected,
    setDebug: debugActions.setDebug, setPerf: debugActions.setPerf,
    openCardTabMenu: (...a) => openCardTabMenuAvg(...a),
    closeMenus: insertUI.closeMenus, drawInsertMenu: insertUI.drawInsertMenu, doInsert: (...a) => doInsert(...a),
    renderSoon, getBlocks: () => blocks, getBlocksEl: () => blocksEl, getMenu: () => insertMenu,
    getContinuous: () => continuous, setContinuous: (v) => { continuous = v; },
  });
  const handleEsc = keyboard.handleEsc;
  const handleKey = keyboard.handleKey;
  const codeViews = F.createCodeViews({ esc });
  const renpyHTML = codeViews.renpyHTML;
  const jsonHTML = codeViews.jsonHTML;
  const events = F.createEvents({
    MW, S, A, blockByLine, visibleBlocks, buildModel, renderSoon, isTypingInAvg, appendShortcuts, updateDebugChrome,
    followLine: nav.followLine, updatePreviewTime: previewView.updatePreviewTime, paintAvgProgress: (...a) => paintAvgProgress(...a),
    paintMirror: previewView.paintMirror, syncAvgFollowBtn: (...a) => syncAvgFollowBtn(...a), syncPreviewPlayBtn, avgFollowReady: (...a) => avgFollowReady(...a),
    followPlayback: (...a) => followPlayback(...a), paintAvgFollow: (...a) => paintAvgFollow(...a), activeSegmentRange, followEnabled: (...a) => followEnabled(...a), clamp,
    getSearchText: () => searchText, setSearchText: (v) => { searchText = v; },
    setRevealBlock: (v) => { revealBlock = v; },
    getPreviewRange: () => previewRange, setPreviewRange: (v) => { previewRange = v; },
  });

  /* ---------------- init / public ---------------- */
  const avgState = {
    get avgProgressLine() { return avgProgressLine; }, set avgProgressLine(v) { avgProgressLine = v; },
    get blocks() { return blocks; }, set blocks(v) { blocks = v; },
    get blocksEl() { return blocksEl; }, set blocksEl(v) { blocksEl = v; },
    get built() { return built; }, set built(v) { built = v; },
    get cardView() { return cardView; }, set cardView(v) { cardView = v; },
    get chapters() { return chapters; }, set chapters(v) { chapters = v; },
    get clipboardProps() { return clipboardProps; }, set clipboardProps(v) { clipboardProps = v; },
    get continuous() { return continuous; }, set continuous(v) { continuous = v; },
    get followLineNo() { return followLineNo; }, set followLineNo(v) { followLineNo = v; },
    get insertMenu() { return insertMenu; }, set insertMenu(v) { insertMenu = v; },
    get inspectorEl() { return inspectorEl; }, set inspectorEl(v) { inspectorEl = v; },
    get lastSelectWasSelected() { return lastSelectWasSelected; }, set lastSelectWasSelected(v) { lastSelectWasSelected = v; },
    get locateDoc() { return locateDoc; }, set locateDoc(v) { locateDoc = v; },
    get locateMark() { return locateMark; }, set locateMark(v) { locateMark = v; },
    get paintedBlocks() { return paintedBlocks; }, set paintedBlocks(v) { paintedBlocks = v; },
    get pendingFollow() { return pendingFollow; }, set pendingFollow(v) { pendingFollow = v; },
    get previewEl() { return previewEl; }, set previewEl(v) { previewEl = v; },
    get revealBlock() { return revealBlock; }, set revealBlock(v) { revealBlock = v; },
    get searchText() { return searchText; }, set searchText(v) { searchText = v; },
    get treeCollapsed() { return treeCollapsed; }, set treeCollapsed(v) { treeCollapsed = v; },
    get treeEl() { return treeEl; }, set treeEl(v) { treeEl = v; },
  };
  const { followEnabled, avgFollowReady, followBtnHTML, syncAvgFollowBtn, paintAvgFollow, scrollFollowAvg, paintAvgProgress, followPlayback, renderTabs, blocksHTML, renderInspector, startTextEditAvg, rebuildSoon } = MW.Features.AvgStudio.createAvgViews({
    MW,
    st: avgState,
    A,
    EMPTY,
    KIND_LABEL,
    S,
    VIEWS,
    actions,
    clamp,
    debounce,
    esc,
    fmtTime,
    jsonHTML,
    renpyHTML,
    blockByLine: (...a) => blockByLine(...a),
    blockInActiveTab: (...a) => blockInActiveTab(...a),
    blockOf: (...a) => blockOf(...a),
    buildModel: (...a) => buildModel(...a),
    chapterOf: (...a) => chapterOf(...a),
    isTypingInAvg: (...a) => isTypingInAvg(...a),
    locateHit: (...a) => locateHit(...a),
    render: (...a) => render(...a),
    revealIn: (...a) => revealIn(...a),
    syncPreviewPlayBtn: (...a) => syncPreviewPlayBtn(...a),
    visibleBlocks: (...a) => visibleBlocks(...a),
    $,
    $$,
  });
  const { insertGap, gapContextInfo, openGapMenu, doInsert, blockMenu, openCardTabMenuAvg, locateSource } = MW.Features.AvgStudio.createAvgMenus({
    MW,
    st: avgState,
    A,
    S,
    closeMenus,
    copyProps,
    deleteSelected,
    duplicateSelected,
    followLine,
    moveBlock,
    openInsertMenu,
    pasteProps,
    showHelp,
    blockByLine: (...a) => blockByLine(...a),
    blockOf: (...a) => blockOf(...a),
    buildModel: (...a) => buildModel(...a),
    firstCast: (...a) => firstCast(...a),
    playSelected: (...a) => playSelected(...a),
    render: (...a) => render(...a),
    renderInspector: (...a) => renderInspector(...a),
    revealIn: (...a) => revealIn(...a),
    startTextEditAvg: (...a) => startTextEditAvg(...a),
    $,
  });
  const { bind } = MW.Features.AvgStudio.createAvgBind({
    rebuildSoon: (...a) => rebuildSoon(...a),
    MW,
    st: avgState,
    A,
    S,
    applyProp,
    closeTab,
    copyProps,
    duplicateSelected,
    events,
    followLine,
    moveBlock,
    newFragment,
    openInsertMenu,
    openTab,
    paintPreviewCaption,
    pasteProps,
    renderSoon,
    renderTree,
    selectBlock,
    setDebug,
    setLayout,
    setPerf,
    setView,
    showHelp,
    treeMenu,
    writeRaw,
    writeText,
    blockByLine: (...a) => blockByLine(...a),
    blockMenu: (...a) => blockMenu(...a),
    blockOf: (...a) => blockOf(...a),
    buildModel: (...a) => buildModel(...a),
    followPlayback: (...a) => followPlayback(...a),
    fragmentOf: (...a) => fragmentOf(...a),
    gapContextInfo: (...a) => gapContextInfo(...a),
    locateHit: (...a) => locateHit(...a),
    openGapMenu: (...a) => openGapMenu(...a),
    playSelected: (...a) => playSelected(...a),
    renderInspector: (...a) => renderInspector(...a),
    renderTabs: (...a) => renderTabs(...a),
    startTextEditAvg: (...a) => startTextEditAvg(...a),
    togglePreviewPlayback: (...a) => togglePreviewPlayback(...a),
    $,
    $$,
  });
  function init() {
    root = $('#avgStudio'); if (!root) return;
    treeEl = $('#avgTree'); blocksEl = $('#avgBlocks'); previewEl = $('#avgPreview');
    inspectorEl = $('#avgInspector');
    if (!treeEl || !blocksEl || !previewEl || !inspectorEl) return;
    appendShortcuts();
    buildModel();
    // 恢复上次片段
    try {
      const last = localStorage.getItem('mw.avgFragment');
      if (last && fragmentOf(last)) { A.fragmentId = last; A.chapterId = fragmentOf(last).chapterId; A.restoredFragment = true; }
    } catch (e) {}
    if (A.fragmentId) {
      const tab = { kind: 'fragment', id: A.fragmentId, title: (fragmentOf(A.fragmentId) || {}).title || '片段' };
      A.openTabs.push(tab); A.activeTabId = tab.id;
    }
    bind();
    render();
    built = true;
  }

  MW.AVG = {
    init,
    render: (opts) => { buildModel(); renderSoon(opts || {}); },
    enter: (preserve=false) => {
      if (!built) init();
      buildModel();
      if(preserve){revealBlock=false;render();return;}
      searchText='';
      const shared = blockByLine(S.selection.line);
      if (shared) {
        revealBlock=A.preview.blockId!==shared.id;
        A.selected = [shared.id]; A.anchor = shared.id; A.preview.blockId = shared.id;
        followLine(shared);
      }
      // 首次进入：自动打开第一个片段，并停在一句真正有画面的台词上（复用 boot 的选句偏好）
      if (!A.fragmentId && fragments.length) {
        const withScene = fragments.find((f) => blocks.some((b) => b.fragmentId === f.id && (MW.segmentOfLine(b.line) || {}).scene && (MW.segmentOfLine(b.line).scene.background)));
        const f = withScene || fragments[0];
        A.fragmentId = f.id; A.chapterId = f.chapterId;
        A.openTabs.push({ kind: 'fragment', id: f.id, title: f.title });
        A.activeTabId = f.id;
      }
      if (!A.selected.length && !A.preview.blockId) {
        const list = blocks.filter((b) => b.fragmentId === A.fragmentId || !A.fragmentId);
        const first = list.find((b) => { const s = MW.segmentOfLine(b.line); return s && s.frames > 0 && s.kind === 'dialog' && s.scene && s.scene.background; })
          || list.find((b) => { const s = MW.segmentOfLine(b.line); return s && s.scene && s.scene.background; })
          || list.find((b) => b.frames > 0);
        if (first) { A.selected = [first.id]; A.anchor = first.id; A.preview.blockId = first.id; MW.selectLine(first.line); }
      }
      render();
    },
    exit: () => { closeMenus(); A.perfFullscreen=false; A.debug=false;document.body.dataset.avgView='script';root.style.display='none'; },
    selectRange(start,end,chosen){
      buildModel();const first=blockByLine(start);if(!first)return;
      A.selected=blocks.filter(b=>chosen?chosen.has(b.line):b.line>=start&&b.line<=end).map(b=>b.id);
      A.anchor=A.preview.blockId=first.id;followLine(first);renderSoon();
    },
    setDebug, setPerf, setLayout, setView, cycleView, handleKey, handleEsc, locateSource,
    openInsertMenu: (x, y) => { if (S.mode === 'avg' && built) openInsertMenu(x, y); },
    setTlView,
    layoutChanged: () => { if (S.mode === 'avg' && built) { previewView.paintMirror(); updatePreviewTime(); } },
    get restoredFragment() { return !!A.restoredFragment; },
    get state() { return A; },
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
