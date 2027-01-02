/* Layer: feature (main)
 * Responsibility: Mode URL sync, pane/position persistence across mode switches, first-segment auto-select, and URL state restore (`applyURL`).
 * Depends on: injected ctx from main.js controller.
 * Exposes: MW.Features.Main.createShellModes(ctx) -> { autoSelectFirstSeg, syncModeURL, rememberPanes, restorePanes, rememberModePosition, restoreModePosition, applyURL }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Main = MW.Features.Main || {};

  function createShellModes(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, MODES, clearFocus, reorderCenter, scheduleLayout, setInspFold, toggleFocus, toggleView,
      updateChrome,
      $, $$,
    } = ctx;

    function autoSelectFirstSeg() {
      if (MW.S.selection && MW.S.selection.line) return;
      const segs = (MW.S.tl && MW.S.tl.segments) || [];
      // 优先落在「有背景 + 有台词」的一句上；没有就退到第一句台词，再退到第一段有长度的片段
      const pick =
        segs.find((s) => (s.frames || 0) > 0 && s.kind === 'dialog' && s.scene && s.scene.background) ||
        segs.find((s) => (s.frames || 0) > 0 && s.kind === 'dialog') ||
        segs.find((s) => (s.frames || 0) > 0);
      if (pick) { try { MW.selectLine(pick.line, { seek: true }); } catch (e) {} }
    }

    /** 地址栏只带 mode 参数时把当前模式写回，刷新/分享还能停在同一档 */
    let syncUrlTimer = 0;
    function syncModeURL(mode) {
      if (syncUrlTimer) clearTimeout(syncUrlTimer);
      syncUrlTimer = setTimeout(() => {
        syncUrlTimer = 0;
        try {
          const q = new URLSearchParams(location.search);
          const rest = [...q.keys()].filter((k) => k !== 'mode');
          if (rest.length || !history.replaceState) return;
          history.replaceState(null, '', '?mode=' + mode);
        } catch (e) {}
      }, 0);
    }

    // 窗格换父节点或隐藏时浏览器可能清零滚动量。只在返回同一选中行时恢复一次。
    const panePositions=new Map();
    MW.on('project',()=>panePositions.clear());
    function rememberPanes(mode){
      const selectors=mode==='pro'?['#scriptList','#codeInput','#tlScroll','#libBody','#inspBody']:
        mode==='avg'?['.avg-block-list','.avg-tree','.avg-tabs','#avgInspector']:[];
      if(!selectors.length)return;
      const offsets=selectors.flatMap(selector=>{
        const el=$(selector);return el?.clientHeight?[[selector,el.scrollLeft,el.scrollTop]]:[];
      });
      if(offsets.length)panePositions.set(mode,{line:MW.S.selection.line,offsets});
    }
    function restorePanes(mode){
      const saved=panePositions.get(mode);panePositions.delete(mode);
      if(!saved||saved.line!==MW.S.selection.line)return;
      for(const [selector,x,y] of saved.offsets){
        const el=$(selector);if(el){el.scrollLeft=x;el.scrollTop=y;}
      }
    }
    let switchRequest = 0;
    // 每个编辑页面（普通 / 专业 / AVG）记住自己的位置：切走时记下停在哪一行、哪一帧，切回来回到那里，而不是跟着别的模式改过的选中行。
    // 例：专业模式停在第 100 句 → 去普通模式改第 1 句 → 切回专业模式仍在第 100 句（普通模式再切回来也仍在第 1 句）。
    // 演出台不记：它始终跟着进来时选中的那一句（「加效果」就是给当前这句加）。
    // 换了工程 / 剧集就作废；上次那一行已经被删掉时不动，沿用当前选中行。
    const modeMemory = new Map();
    const MEMORY_MODES = ['normal', 'pro', 'avg'];
    MW.on('project', () => modeMemory.clear());
    const projectKey = () => `${(MW.S.source && MW.S.source.path) || ''}|${(MW.S.source && MW.S.source.episode) || (MW.S.doc && MW.S.doc.meta && MW.S.doc.meta.name) || ''}`;
    function rememberModePosition(mode) {
      if (!MEMORY_MODES.includes(mode) || !MW.S.doc) return;
      const line = Number(MW.S.selection.line) || 0;
      // 行锚跟着剧本增删迁移：在别的模式里删了几行，回来还落在原来那一句上
      modeMemory.set(mode, { line, time: Number(MW.S.time) || 0, project: projectKey(), ref: line && MW.lineRef ? MW.lineRef(line) : null });
    }
    /** 回到这个模式上次停的位置（只改状态，不在这里发事件：随后统一的 mode 事件会让各模式按新位置重画）；返回是否回去了 */
    function restoreModePosition(mode) {
      const mem = modeMemory.get(mode);
      if (!mem || mem.project !== projectKey() || !(mem.line > 0)) return false;
      // 记着行锚的按行锚找：找不到 = 那一句已经被删（或换了剧本），就不回，沿用当前选中行
      const line = mem.ref && MW.locateRef ? MW.locateRef(mem.ref) : mem.line;
      if (!(line > 0) || MW.getLine(line) == null) return false;
      MW.S.selection.line = line;
      if (MW.S.tl) MW.seekFrame(mem.time, { select: false });
      return true;
    }
    MW.ModeMemory = {
      remember: rememberModePosition, restore: restoreModePosition, get: (mode) => modeMemory.get(mode) || null, clear: () => modeMemory.clear(),
      // 跟练会发出 project 事件。浅拷贝保留原稿行锚的身份，不让练习里的行号覆盖它们。
      suspend() {
        const {doc,mode}=MW.S;
        if(doc){rememberModePosition(mode);rememberPanes(mode);}
        const positions=new Map(modeMemory), panes=new Map(panePositions);
        return ()=>{
          if(doc!==MW.S.doc)return;
          modeMemory.clear();panePositions.clear();
          if(!doc)return;
          positions.forEach((v,k)=>modeMemory.set(k,v));panes.forEach((v,k)=>panePositions.set(k,v));
          requestAnimationFrame(()=>{if(doc===MW.S.doc&&mode===MW.S.mode)restorePanes(mode);});
        };
      }
    };
    MW.setMode = (mode, opts = {}) => {
      if (!MODES.includes(mode)) return;
      const prev = MW.S.mode;
      const contentOnly = !!opts.contentOnly && prev === mode;
      const request = ++switchRequest;
      if (prev==='stage' && MW.Perf?.pending) {
        return MW.Perf.pending.then(() => { if (request===switchRequest) return MW.setMode(mode, opts); });
      }
      // 同模式内容刷新（如切集后重进）：面板没挪动，无需读 clientHeight 强排再恢复
      if (!contentOnly) rememberPanes(prev);
      if (prev !== mode && MEMORY_MODES.includes(prev)) rememberModePosition(prev);
      if(prev==='avg'&&MW.Composer?.active)MW.Composer.exit();
      if (prev === 'avg' && mode !== 'avg' && MW.AVG) MW.AVG.exit();
      if (prev === 'battle' && mode !== 'battle') MW.BattleWorkspace.exit();
      if (prev === 'stage' && mode !== 'stage') { MW.Composer.exit(); MW.Perf.exit(); }
      // 切模式清除所有焦点态；暂停播放。位置按模式记忆：回得到就回到这个模式上次停的那一行、那一帧
      // 切模式时收起悬着的行预览：它是某一行在某个模式里的临时浮窗，跟着模式走不会串到别的界面
      try { MW.Stage?.hideLinePreview?.(); } catch (e) {}
      clearFocus();
      MW.pause();
      MW.S.mode = mode;
      if (prev !== mode && MEMORY_MODES.includes(mode)) restoreModePosition(mode);
      localStorage.setItem('mw.mode', mode);
      document.body.dataset.mode = mode;
      $$('#modeSwitch button').forEach((b) => {
        const on = b.dataset.mode === mode;
        b.classList.toggle('active', on);
        b.setAttribute('aria-selected', String(on));
      });
      const ws = $('#workspace');
      ws.classList.toggle('no-library', false);
      // 专业模式时间轴默认显示层级普通轨道（点击父轨展开）；选「全轨道」时才展开全部。
      MW.S.ui.timelineMode ??= 'normal';
      $$('#tlModeSeg button').forEach((b) => b.classList.toggle('active', b.dataset.tl === MW.S.ui.timelineMode));
      // 真重排 DOM（Tab 焦点序与视觉序一致）
      reorderCenter(mode);
      MW.emit('mode');
      if (mode === 'pro') {if(document.body.dataset.focusInsp==='1')setInspFold(false);autoSelectFirstSeg();}
      if (mode === 'avg' && MW.AVG){
        const saved=panePositions.get(mode);
        MW.scheduleModeRender(() => { if (MW.S.mode === 'avg') MW.AVG.enter(saved?.line===MW.S.selection.line); });
      }
      const entering = mode === 'stage' ? MW.Composer.enter() : undefined;
      if (mode === 'battle') MW.BattleWorkspace.enter();
      if (mode === 'battle' || prev === 'battle') updateChrome();
      // 只在用户没调过缩放时给专业模式一个默认值，切模式不再覆盖用户的选择
      if (mode === 'pro' && !st.S_tlZoomChecked) { st.S_tlZoomChecked = true; if (!localStorage.getItem('mw.tlZoom')) MW.Timeline.setZoom(74); }
      // 工作台自己有 MW.on('mode', request) 的 rAF refresh（先于本 scheduleLayout 注册），同步阶段不再重复 sync 触发强排
      // 布局调整与滚动恢复放进同一帧 rAF 在绘制前完成，避免在工作台改完样式后同步读写 scrollTop 触发强制重排
      MW.afterLayoutOnce(() => {
        if (MW.S.mode !== mode) return;
        try { if (mode === 'pro') MW.Timeline?.layoutChanged(); } catch (e) {}
        try { if (mode === 'avg' && MW.AVG?.layoutChanged) MW.AVG.layoutChanged(); } catch (e) {}
        if (!contentOnly) restorePanes(mode);
      });
      syncModeURL(mode);
      return entering;
    };
    MW.toggleView = toggleView;

    /* ---------------- URL 状态（截图/验收用） ---------------- */
    function applyURL() {
      const q = new URLSearchParams(location.search);
      const shot = q.get('shot');
      const desiredMode = q.get('mode') || (MODES.includes(shot) ? shot : null);
      if (desiredMode && MODES.includes(desiredMode)) MW.S.mode = desiredMode;
      if (MODES.includes(MW.S.mode)) {
        document.body.dataset.mode = MW.S.mode;
        $$('#modeSwitch button').forEach((b) => {
          const on = b.dataset.mode === MW.S.mode;
          b.classList.toggle('active', on);
          b.setAttribute('aria-selected', String(on));
        });
        if (MW.S.mode === 'pro' || MW.S.mode === 'avg') { MW.S.ui.timelineMode = 'normal'; $$('#tlModeSeg button').forEach((b) => b.classList.toggle('active', b.dataset.tl === 'normal')); }
        if (MW.S.mode === 'pro') reorderCenter('pro');
        if (MW.S.mode === 'avg') reorderCenter('avg');
        if (MW.S.mode === 'stage') MW.Composer.enter();
        MW.emit('mode'); MW.Timeline.render();
        // ?shot=pro / ?mode=pro / ?shot=avg 走的是这条路径（不经过 setMode），这里也要补齐
        if (MW.S.mode === 'pro') autoSelectFirstSeg();
        if (MW.S.mode === 'avg' && MW.AVG) MW.AVG.enter();
      }
      if (MW.S.mode === 'avg' && MW.AVG) {
        const layout = q.get('avglayout');
        if (layout === 'basic' || layout === 'advanced') MW.AVG.setLayout(layout);
        if (q.get('avgview') === 'debug') MW.AVG.setDebug(true);
      }
      if (q.get('line')) { const l = Number(q.get('line')); if (l) MW.selectLine(l, { seek: true }); }
      if (q.get('frame')) MW.seekFrame(Number(q.get('frame')));
      if (q.get('time')) MW.seekFrame(Number(q.get('time')) * (MW.S.tl ? MW.S.tl.fps : 30));
      if (q.get('grid') === '1') toggleView('grid');
      if (q.get('safe') === '1') toggleView('safe');
      if (q.get('subtitles') === '1') toggleView('subtitles');
      if (q.get('focus') === '1') toggleFocus();
      if (q.get('dock')) MW.Editor.setMode(q.get('dock'));
      // AVG 调试参数：?avgmenu=1 自动打开 Block 插入菜单（按官方 7 大分类）
      if (q.get('avgmenu') === '1' && MW.AVG && MW.AVG.openInsertMenu) {
        setTimeout(() => MW.AVG.openInsertMenu(300, 160), 700);
      }
      if (shot) {
        setTimeout(() => {
          if (shot === 'import') MW.Dialogs.openImport();
          else if (shot === 'export') MW.Dialogs.openExport();
          else if (shot === 'problems') MW.Dialogs.openProblems();
          else if (shot === 'mcp') MW.Dialogs.openMCP();
          else if (shot === 'ai') MW.Dialogs.openAI();
          else if (shot === 'rgpj') MW.Dialogs.openRgpj();
          else if (shot === 'settings') MW.Dialogs.openSettings();
          else if (shot === 'ai-settings') MW.Dialogs.openSettings('ai');
          else if (shot === 'appearance-settings') MW.Dialogs.openSettings('appearance');
          else if (shot === 'project') MW.Dialogs.openProject();
          else if (shot === 'portrait') {
            const sp = MW.S.selection.line ? (MW.parseLine(MW.getLine(MW.S.selection.line)).speakers || [])[0] : null;
            MW.Dialogs.openPortrait(sp && sp.name, sp && sp.subtype);
          } else if (shot === 'tour') MW.Dialogs.openTour();
          else if (shot === 'fx') MW.Dialogs.openFxPalette(MW.S.selection.line || 5);
          else if (shot === 'history') MW.Dialogs.openHistory();
          MW.Stage.draw(MW.S.time);
          // 界面审计（?audit=1）等这个标记再开始量，避免在初始加载/弹窗还没开出来时抢跑
          document.documentElement.dataset.mwShot = '1';
        }, 500);
      }
      setTimeout(() => { scheduleLayout(); }, 200);
    }


    return { autoSelectFirstSeg, syncModeURL, rememberPanes, restorePanes, rememberModePosition, restoreModePosition, applyURL };
  }

  MW.Features.Main.createShellModes = createShellModes;
})();
