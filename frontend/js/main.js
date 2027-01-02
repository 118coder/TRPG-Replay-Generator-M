/* 回声工坊：M · 启动与外壳交互 */
(function () {
  'use strict';
  const MW = window.MW;
  const { $, $$, clamp, esc, fmtTime } = MW;

  let lastLine = -1;
  let errors = [];
  window.addEventListener('error', (e) => { errors.push(e.message || String(e.error)); });
  window.addEventListener('unhandledrejection', (e) => { errors.push(String(e.reason && e.reason.message || e.reason)); });

  /* ---------------- 布局调度 / DOM 顺序 / 焦点（Phase2 共用基础设施） ---------------- */
  const MODES = ['normal', 'pro', 'avg', 'stage', 'battle'];
  const CENTER_IDS = ['stageArea', 'proQuick', 'scriptDock', 'transport', 'timelineWrap'];
  const CENTER_PRO = ['proQuick', 'stageArea', 'transport', 'scriptDock', 'timelineWrap'];
  // pro 下 .script-toolbar 被 CSS 隐藏，会把绝对定位的搜索浮层一起吞掉；
  // 这两个节点要临时 reparent 到 .dock-head > .dock-tools（#findBtn 本来就在那里，不动）
  const DOCK_TOOL_IDS = ['scriptSearchWrap', 'filterToggle'];
  const FOCUS_CLASS = { stage: 'focus-stage', script: 'focus-script', timeline: 'focus-timeline' };
  let centerOrder = null;
  let dockToolsSnapshot = null;
  let layoutRAF = 0;
  let lastProjectName = '';
  let dockExpandedH = Number(localStorage.getItem('mw.dockH') || 144);
  let dockCollapsed = false;

  const afterLayoutJobs = [];
  let S_tlZoomChecked = false;
  /** rAF 合并所有布局变更：resize → timeline → AVG 预览镜像，避免一次操作触发多次重排；
   *  afterLayoutJobs 在同一帧绘制前执行（如恢复窗格滚动），用户看不到中间态也不触发同步重排。 */
  const mainState = {
    get S_tlZoomChecked() { return S_tlZoomChecked; }, set S_tlZoomChecked(v) { S_tlZoomChecked = v; },
    get centerOrder() { return centerOrder; }, set centerOrder(v) { centerOrder = v; },
    get dockCollapsed() { return dockCollapsed; }, set dockCollapsed(v) { dockCollapsed = v; },
    get dockExpandedH() { return dockExpandedH; }, set dockExpandedH(v) { dockExpandedH = v; },
    get dockToolsSnapshot() { return dockToolsSnapshot; }, set dockToolsSnapshot(v) { dockToolsSnapshot = v; },
    get editPresented() { return editPresented; }, set editPresented(v) { editPresented = v; },
    get lastLine() { return lastLine; }, set lastLine(v) { lastLine = v; },
    get lastProjectName() { return lastProjectName; }, set lastProjectName(v) { lastProjectName = v; },
    get layoutRAF() { return layoutRAF; }, set layoutRAF(v) { layoutRAF = v; },
  };
  const { scheduleLayout, flushModeRenderJobs, focusEl, reorderCenter, applyFocus, clearFocus, toggleFocusMode, setInspFold, setDockCollapsed, buildProToolbar, updateProToolbar, bindTimelineAnchor, showWasmMismatchBanner, canTogglePlayKey, notTypingKey, goRackCommand, goAvgCommand } = MW.Features.Main.createShellLayout({
    MW,
    st: mainState,
    CENTER_IDS,
    CENTER_PRO,
    DOCK_TOOL_IDS,
    FOCUS_CLASS,
    afterLayoutJobs,
    $,
    $$,
  });
  const { setupShell, bindMiddleButtonGuard, bindAll } = MW.Features.Main.createShellBind({
    MW,
    st: mainState,
    clamp,
    fmtTime,
    historyTarget: (...a) => historyTarget(...a),
    a11yToggles: (...a) => a11yToggles(...a),
    bindTimelineAnchor: (...a) => bindTimelineAnchor(...a),
    bindWindowControls: (...a) => bindWindowControls(...a),
    buildProToolbar: (...a) => buildProToolbar(...a),
    clearFocus: (...a) => clearFocus(...a),
    onKey: (...a) => onKey(...a),
    paintRange: (...a) => paintRange(...a),
    scheduleLayout: (...a) => scheduleLayout(...a),
    setDockCollapsed: (...a) => setDockCollapsed(...a),
    setInspFold: (...a) => setInspFold(...a),
    toggleFocus: (...a) => toggleFocus(...a),
    toggleView: (...a) => toggleView(...a),
    updateChrome: (...a) => updateChrome(...a),
    updateSound: (...a) => updateSound(...a),
    updateTransport: (...a) => updateTransport(...a),
    $,
    $$,
  });
  const { bindWindowControls, a11yToggles, onKey } = MW.Features.Main.createShellWindow({
    MW,
    st: mainState,
    MODES,
    historyTarget: (...a) => historyTarget(...a),
    setDockCollapsed: (...a) => setDockCollapsed(...a),
    setInspFold: (...a) => setInspFold(...a),
    toggleFocusMode: (...a) => toggleFocusMode(...a),
    toggleView: (...a) => toggleView(...a),
    $,
  });
  const { autoSelectFirstSeg, syncModeURL, rememberPanes, restorePanes, rememberModePosition, restoreModePosition, applyURL } = MW.Features.Main.createShellModes({
    MW,
    st: mainState,
    MODES,
    clearFocus: (...a) => clearFocus(...a),
    reorderCenter: (...a) => reorderCenter(...a),
    scheduleLayout: (...a) => scheduleLayout(...a),
    setInspFold: (...a) => setInspFold(...a),
    toggleFocus: (...a) => toggleFocus(...a),
    toggleView: (...a) => toggleView(...a),
    updateChrome: (...a) => updateChrome(...a),
    $,
    $$,
  });
  const historyTarget = () => MW.S.mode === 'battle' ? MW.BattleWorkspace : MW.Composer?.active ? MW.Composer : MW;
  function registerCoreCommands() {
    if (!MW.Commands?.registerBulk) return;
    MW.Commands.registerBulk([
      { id: 'app.console', title: '打开运行日志', desc: '查看前端事件与本地服务诊断日志', category: '诊断', scope: 'global', keys: ['Ctrl+Shift+L'], run: () => MW.Dialogs?.openConsole?.() },
      { id: 'app.shortcuts', title: '查看快捷键总表', desc: '列出全部全局与工作区快捷键', category: '帮助', scope: 'global', keys: ['F1'], run: () => MW.Dialogs?.openShortcuts?.() },
      { id: 'app.cmdk', title: '命令 / 全局搜索', desc: '搜索台词、资源，或执行注册表里的命令', category: '导航', scope: 'global', keys: ['Ctrl+Shift+P'], run: () => MW.GlobalSearch?.open?.() },
      { id: 'app.save', title: '保存工程', desc: '保存当前剧本和工程设置', category: '工程', scope: 'global', keys: ['Ctrl+S'], run: () => MW.saveProject?.() },
      { id: 'app.export', title: '导出工程 / 视频', desc: '打开导出弹窗（含快捷场景预设）', category: '工程', scope: 'global', keys: ['Ctrl+E'], run: () => MW.Dialogs?.openExport?.() },
      { id: 'app.undo', title: '撤销', desc: '撤销上一步工程修改', category: '编辑', scope: 'global', keys: ['Ctrl+Z'], when: notTypingKey, run: () => historyTarget().undo() },
      { id: 'app.redo', title: '重做', desc: '重做上一步已撤销修改', category: '编辑', scope: 'global', keys: ['Ctrl+Y', 'Ctrl+Shift+Z'], when: notTypingKey, run: () => historyTarget().redo() },
      { id: 'mode.normal', title: '切到普通模式（回声兼容）', desc: '打开 .rgpj 与管理媒体/角色/剧本', category: '模式', scope: 'global', keys: ['1'], when: notTypingKey, run: () => MW.setMode?.('normal') },
      { id: 'mode.pro', title: '切到专业模式（剪辑与出片）', desc: '多轨时间轴、精细参数与导出', category: '模式', scope: 'global', keys: ['2'], when: notTypingKey, run: () => MW.setMode?.('pro') },
      { id: 'mode.avg', title: '切到 AVG 模式（写视频剧本）', desc: '线性卡片/源码编写对话', category: '模式', scope: 'global', keys: ['3'], when: notTypingKey, run: () => MW.setMode?.('avg') },
      { id: 'mode.stage', title: '切到演出台（容器与 AE 合成）', desc: '容器首页、关键帧时间轴与我的模板', category: '模式', scope: 'global', keys: ['4'], when: notTypingKey, run: () => MW.setMode?.('stage') },
      { id: 'mode.battle', title: '切到战斗剧本', desc: '角色卡、技能卡、战棋走位与对白排演', category: '模式', scope: 'global', keys: ['5'], when: notTypingKey, run: () => MW.setMode('battle') },
      { id: 'app.togglePlay', title: '播放 / 暂停', desc: '播放或暂停当前演出/预览（普通模式不触发；聚焦按钮时归按钮）', category: '播放', scope: 'global', keys: ['Space'], when: canTogglePlayKey, run: () => MW.S.mode==='battle' ? MW.BattleWorkspace.play() : MW.togglePlay?.() },
      { id: 'stage.rack.open', title: '演出台：打开容器设置', desc: '管理上场/候场容器、系统容器和素材', category: '演出台', scope: 'global', keys: [], run: goRackCommand },
      { id: 'stage.rack.density', title: '容器设置：切换大图/紧凑密度', desc: '在大图网格和紧凑列表之间切换', category: '演出台', scope: 'global', keys: [], run: async () => { await goRackCommand(); await MW.Composer.run?.('rackDensity'); } },
      { id: 'stage.rack.side', title: '容器设置：收起/展开分类栏', desc: '窄窗口下变成抽屉式分类栏', category: '演出台', scope: 'global', keys: [], run: async () => { await goRackCommand(); await MW.Composer.run?.('rackSideToggle'); } },
      { id: 'stage.rack.addCharacter', title: '容器设置：添加角色容器', desc: '新建一个候场角色容器', category: '演出台', scope: 'global', keys: [], run: async () => { await goRackCommand(); await MW.Composer.run?.('rackAdd:角色'); } },
      { id: 'stage.rack.addSystem', title: '容器设置：添加系统容器', desc: '互动、声音、画面滤镜等系统设置面板', category: '演出台', scope: 'global', keys: [], run: async () => { await goRackCommand(); await MW.Composer.run?.('rackAdd:系统'); } },
      { id: 'stage.rack.clearFilters', title: '容器设置：清除全部筛选', desc: '清空搜索、类型/状态/更多筛选', category: '演出台', scope: 'global', keys: [], run: async () => { await goRackCommand(); await MW.Composer.run?.('rackClear'); } },
      { id: 'stage.edit', title: '演出台：编辑演出时间轴', desc: '进入当前演出的舞台与时间轴', category: '演出台', scope: 'global', keys: [], run: async () => { await goRackCommand(); await MW.Composer.run?.('page:edit'); } },
      { id: 'stage.saveTemplate', title: '演出台：保存模板', desc: '保存当前草稿为演出模板', category: '演出台', scope: 'global', keys: [], run: async () => { await goRackCommand(); await MW.Composer.run?.('save'); } },
      { id: 'avg.search', title: 'AVG：聚焦左侧搜索', desc: '搜索剧本、片段或台词', category: 'AVG 模式', scope: 'global', keys: [], run: async () => { await goAvgCommand(); document.querySelector('#avgSearch')?.focus(); } },
      { id: 'avg.debug', title: 'AVG：切换调试/编辑状态', desc: '调试态下只读并显示定位信息', category: 'AVG 模式', scope: 'global', keys: [], run: async () => { await goAvgCommand(); if (MW.AVG?.setDebug) MW.AVG.setDebug(!MW.AVG.state?.debug); } },
      { id: 'avg.dialogDesign', title: 'AVG：打开对话框设计', desc: '调整对白框、字号和演出样式', category: 'AVG 模式', scope: 'global', keys: [], run: () => MW.DialogDesign?.edit?.() },
      { id: 'timeline.review', title:'设预览入点 / 出点', category:'时间轴', scope:'pro', keys:['I','O'] },
      { id: 'timeline.reviewEdges', title:'跳到预览入点 / 出点', category:'时间轴', scope:'pro', keys:['Shift+I','Shift+O'] },
      { id: 'timeline.reviewSelection', title:'范围匹配选段 / 清除范围', category:'时间轴', scope:'pro', keys:['X','Alt+X'] },
      { id: 'timeline.reviewPlay', title:'复看范围或选段一次', category:'时间轴', scope:'pro', keys:['Shift+Space'] },
      { id: 'timeline.reviewCut', title:'上一个 / 下一个剪辑点', category:'时间轴', scope:'pro', keys:['Ctrl+ArrowLeft','Ctrl+ArrowRight'] },
      { id: 'timeline.find', title:'时间轴定位和搜索', category:'时间轴', scope:'pro', keys:['/'] },
      { id: 'stage.findLayer', title:'搜索图层 · 回车切换匹配', category:'演出台', scope:'stage', keys:['/'] },
      { id: 'stage.keyEdges', title:'前一个 / 后一个关键帧（含翻转和多选层）', category:'演出台', scope:'stage', keys:['J','K'] },
      { id: 'stage.workEdges', title:'工作区首帧 / 尾帧', category:'演出台', scope:'stage', keys:['Shift+Home','Shift+End'] },
      { id: 'stage.layerCut', title:'跳到相邻图层切口', category:'演出台', scope:'stage', keys:['Ctrl+ArrowLeft','Ctrl+ArrowRight'] },
      { id: 'stage.moveKeys', title:'微调所选属性点 · 加 Shift 移动 10 帧', category:'演出台', scope:'stage', keys:['Alt+ArrowLeft','Alt+ArrowRight'] },
      { id: 'timeline.quickJump', title: '快速定位轨道', desc: '搜索并跳转至任意折叠或视口下方轨道', category: '时间轴', scope: 'pro', keys: ['Alt+G'] },
      { id: 'timeline.split', title: '在播放头裁切片段', category: '时间轴', scope: 'pro', keys: ['Ctrl+K'] },
      { id: 'timeline.splitAll', title: '多轨全切', category: '时间轴', scope: 'pro', keys: ['Ctrl+Shift+K'] },
      { id: 'timeline.marker.add', title: '在播放头打标记', category: '时间轴', scope: 'pro', keys: ['M'] },
      { id: 'timeline.marker.next', title: '下一个标记', category: '时间轴', scope: 'pro', keys: ['Shift+M'] },
      { id: 'timeline.marker.prev', title: '上一个标记', category: '时间轴', scope: 'pro', keys: ['Ctrl+Shift+M'] },
      { id: 'normal.rename', title: '重命名选中媒体/差分', category: '普通模式', scope: 'normal', keys: ['F2'] },
    ]);
  }

  async function boot() {
    // 尽早并行发起内核 bootstrap 与演出目录请求，消除串行瀑布
    const earlyBoot = MW.api.bootstrap().then((data) => ({ data }), (err) => ({ err }));
    const earlyDict = MW.api.perfCatalog().catch(() => null);
    try { await MW.Rules.init(undefined, { allowMismatch: true }); }
    catch(e){showBootFailure(e);return;}
    if (MW.Rules.mismatch) showWasmMismatchBanner(MW.Rules.mismatch);
    registerCoreCommands();
    // WebGL2 渲染器探测延迟到设置「回声偏好」页打开时执行，避免冷启动/空闲期主线程卡顿 400ms+

    const isDesktop = new URLSearchParams(location.search).get('desktop') === '1';
    setupShell();
    // 音频由播放、试听或录制入口在用户手势内解锁，普通点击不启动设备。
    MW.Stage.init();
    MW.Editor.init();
    MW.Timeline.init();
    MW.Panels.init();
    MW.Dialogs.init();
    bindAll();
    startPreviewLoop();
    try {
      MW.CommandZh.bind($('#commandLanguage'));
      const [bootWrap, dictionary] = await Promise.all([earlyBoot, earlyDict]);
      if (bootWrap.err) throw bootWrap.err;
      const initial = bootWrap.data;
      const r=MW.DevResume ? await MW.DevResume(initial).catch(e=>{
        delete MW.DevResume;delete MW.DevPosition;MW.toast('恢复工程失败：'+e.message,'warn');return initial;
      }) : initial;
      if (dictionary) { MW.CommandZh.install(dictionary); MW.S.perfCatalog = dictionary; }
      else { MW.S.perfCatalog = null; MW.toast('演出目录加载失败，部分指令暂时显示原文', 'warn'); }
      MW.S.server=r.server;
      MW.S.catalog=r.catalog;
      MW.S.projects=r.projects||[];
      if(!MW.DevResume && MW.Home.shouldStart(r)){
        await MW.Home.show(r);
        document.documentElement.dataset.mwReady = '1';
        if(isDesktop)setTimeout(()=>MW.Updater?.check({manual:false}).catch(()=>{}),4000);
        return;
      }
      MW.S.doc = r.doc;
      MW.markSaved?.(MW.S.doc);
      MW.EchoOrder?.ensure?.(MW.S.doc);
      MW.S.summary = r.summary;
      MW.S.diags = r.diagnostics || { errors: [], warnings: [] };
      MW.S.source = r.source || null;
      MW.S.mediaSource = r.mediaSource || r.localBundle?.path || r.source?.path || null;
      MW.S.episodes = r.localBundle?.episodes || r.episodes || [];
      MW.S.localBundle = r.localBundle || null;
      MW.S.ready = true;
      MW.Home.enter();

      document.title = `${isDesktop ? 'TRPG-Replay-Generator-M · ' : ''}${r.doc.meta.name} · 回声工坊：M`;
      await MW.compileNow();
      MW.Stage.prepare();
      applyURL();
      document.documentElement.dataset.mwReady = '1';
      // 没指定位置时，自动停在第一句有画面的台词上，避免打开是一片黑场
      const q0 = new URLSearchParams(location.search);
      if (!q0.has('line') && !q0.has('frame') && !q0.has('time') && !q0.has('shot')) {
        const segs = MW.S.tl?.segments || [];
        const firstSeg =
          segs.find((s) => s.scene?.background && (s.scene?.bubbles || []).length) ||
          segs.find((s) => s.scene?.background) ||
          segs.find((s) => (s.scene?.bubbles || []).length);
        if (firstSeg) MW.selectLine(firstSeg.line, { seek: true });
      }
      if (MW.S.mode === 'battle') MW.BattleWorkspace.enter();
      MW.emit('doc');
      updateChrome();
      if(MW.DevPosition){await MW.DevPosition();return;}
      if (isDesktop && r.source && MW.S.episodes.length > 1 && !['line','frame','time','shot','selftest'].some(k=>q0.has(k))) MW.Dialogs.openEpisodes();
      else if (r.source) MW.toast(`已载入回声工坊工程 · ${r.source.episode}`, 'ok', 3200);
      else MW.toast('回声工坊：M 已就绪 · 示例工程', 'ok', 2200);
      if (!r.source && !localStorage.getItem('mw.tourDone') && !/[?&](?:shot|freeze|audit|selftest)(?:=|&|$)/.test(location.search)) {
        setTimeout(() => { if (MW.S.doc===r.doc && !MW.S.ui.dirty && !localStorage.getItem('mw.tourDone') && document.activeElement === document.body && !$('#modalRoot.open')) MW.Atelier.start(); }, 650);
      }
    } catch (e) {
      fatal(e);
    }
    if (new URLSearchParams(location.search).get('selftest') === '1') setTimeout(selftest, 1800);
    // 桌面版启动后静默检查更新：发现新版本弹非模态小浮窗（可稍后），失败静默。
    if (isDesktop && window.MW.Updater && !/[?&](?:shot|freeze|audit|selftest)(?:=|&|$)/.test(location.search)) {
      setTimeout(() => { MW.Updater.check({ manual: false }).catch(() => {}); }, 4000);
    }
  }

  function showBootFailure(e) {
    const panel = document.createElement('div');
    panel.className = 'mw-boot-fail';
    panel.innerHTML = `<b>规则内核没有加载成功，工程尚未打开。</b><span>${esc(e?.message || e || '未知错误')}</span>
      <div class="mw-boot-actions"><button type="button" data-boot-retry>重新加载</button><button type="button" class="ghost" data-boot-logs>导出诊断日志</button></div>
      <span class="dim">工程内容没有被改写。可以先重试；仍失败时导出日志便于排查。</span>`;
    panel.querySelector('[data-boot-retry]').onclick = () => location.reload();
    panel.querySelector('[data-boot-logs]').onclick = () => { Promise.resolve(MW.Log?.exportLogs?.()).catch(() => {}); };
    document.body.replaceChildren(panel);
    console.error(e);
  }

  function fatal(e) {
    const raw = String(e?.message || e || '未知错误');
    const offline = e?.status === 0 || /(failed to fetch|networkerror|econnrefused|连不上|无法连接)/i.test(raw);
    const title = offline ? '没有连上回声工坊：M 内核。' : '回声工坊：M 启动时遇到问题。';
    const hint = offline
      ? '先启动：moworkshop-server.exe --port 8787，再刷新；或双击启动脚本。'
      : '工程内容没有被改写。可以先重试；如果某个工程打不开，请到「恢复点」找回之前的版本，或导出诊断日志。';
    const b = document.createElement('div');
    b.className = 'error-banner';
    b.style.cssText = 'position:fixed;inset:auto 50% 40px auto;transform:translateX(50%);max-width:680px;z-index:500;padding:14px 16px;line-height:1.7';
    const canRecover = !!(MW.Recovery?.available && MW.Rules?.ready && MW.Stage && MW.Editor && MW.Dialogs?.open);
    b.innerHTML = `<svg><use href="#i-warning"/></svg><div><b>${esc(title)}</b><br>${esc(raw)}<br>
      <span class="dim">${esc(hint)}</span><br>
      <div class="error-banner-actions"><button type="button" class="btn small ghost" data-fatal-retry>重试</button><button type="button" class="btn small ghost" data-fatal-logs>导出诊断日志</button>${canRecover ? '<button type="button" class="btn small ghost" data-fatal-recovery>打开恢复点</button>' : ''}</div></div>`;
    b.querySelector('[data-fatal-retry]').onclick = () => location.reload();
    b.querySelector('[data-fatal-logs]').onclick = () => { Promise.resolve(MW.Log?.exportLogs?.()).catch(() => {}); };
    b.querySelector('[data-fatal-recovery]')?.addEventListener('click', () => {
      const off = MW.on?.('project', () => { try { off?.(); } catch (_) {} b.remove(); });
      MW.Recovery.openAll();
    });
    document.body.appendChild(b);
  }

  /* ---------------- 外壳 ---------------- */
  /** 无边框桌面窗口（Tauri 2）控制：最小化、最大化/还原、关闭、顶栏拖拽与四边调整尺寸 */
  /* ---------------- 循环 ---------------- */
  let last = performance.now(), editPresented=false;
  let loopScheduled = false, loopFailures = 0, lastLoopErrorAt = 0, lastDrawWarnAt = 0;
  function schedulePreviewLoop() {
    if (loopScheduled) return;
    loopScheduled = true;
    requestAnimationFrame(loop);
  }
  function startPreviewLoop() {
    loopScheduled = false;
    schedulePreviewLoop();
  }
  function loop(now) {
    loopScheduled = false;
    const frameStart = performance.now();
    MW.__loopBeatAt = frameStart;
    editPresented = false;
    const dt = Math.min(0.08, Math.max(0, (now - last) / 1000));
    last = now;
    const S = MW.S;
    if (!S.doc) { schedulePreviewLoop(); return; }
    try {
      if (S.playing && S.tl && S.tl.totalFrames > 0) {
        const before = S.time;
        const preview = S.mode === 'avg' && (MW.AVG?.state.debug || MW.AVG?.state.perfFullscreen);
        const section = preview && S.tl.blocks?.find(b => !b.background && before >= b.start && before < b.end);
        S.time += dt * S.tl.fps * (section?.mustWatch ? Math.min(1, S.speed) : S.speed);
        if (section?.waitClick && S.time >= section.end) { S.time = section.end; MW.pause(); MW.toast('演出结束 · 点击预览或按空格继续'); }
        const total = S.tl.totalFrames;
        if (!(S.mode==='pro' && MW.Timeline?.finishReview?.()) && S.time >= total) {
          if (S.loop) { S.time = 0; MW.Sound.restart(); }
          else { S.time = Math.max(0, total - 1); S.playing = false; MW.emit('playing'); }
        }
        MW.emit('tick');
      }
      if (S.tl) {
        const seg = MW.segAt(S.time);
        if (S.playing && MW.Sound) {
          try { MW.Sound.onSegment(seg); }
          catch (e) {
            const ms = performance.now();
            if (ms - lastLoopErrorAt > 1200) {
              lastLoopErrorAt = ms;
              MW.Log?.warn('play', '声音同步异常（已继续画面播放）', {
                message: e?.message || String(e),
                mode: S.mode,
                time: Math.round(Number(S.time) || 0),
              });
            }
          }
        }
        if (seg && seg.line !== lastLine) {
          lastLine = seg.line;
          if (S.playing) MW.emit('playhead-line', seg);
        }
      }
      if (MW.Composer?.active) { MW.Composer.tick(now, MW.Stage.dirty); MW.Stage.clearDirty(); }
      else if (S.playing || MW.Stage.dirty) {
        const drawStart = performance.now();
        MW.Stage.clearDirty();
        MW.Stage.draw(S.time, S.playing);
        const drawMs = performance.now() - drawStart;
        if (drawMs > 800 && performance.now() - lastDrawWarnAt > 3000) {
          lastDrawWarnAt = performance.now();
          MW.Log?.warn('play', '预览单帧绘制耗时过长', {
            ms: Math.round(drawMs),
            mode: S.mode,
            time: Math.round(Number(S.time) || 0),
            playing: !!S.playing,
          });
        }
      }
      loopFailures = 0;
    } catch (e) {
      loopFailures++;
      const ms = performance.now();
      if (ms - lastLoopErrorAt > 800 || loopFailures <= 2) {
        lastLoopErrorAt = ms;
        MW.Log?.error('play', '预览主循环异常（已保护继续运行）', {
          message: e?.message || String(e),
          stack: String(e?.stack || '').slice(0, 2500),
          mode: S.mode,
          time: Math.round(Number(S.time) || 0),
          playing: !!S.playing,
          failures: loopFailures,
        });
      }
      if (S.playing && loopFailures >= 3) {
        S.playing = false;
        try { MW.emit('playing'); } catch (_) {}
        try { MW.toast('预览播放异常，已自动暂停。可在设置 → 关于 → 运行日志与导出日志里排查。', 'err', 4800); } catch (_) {}
        MW.Log?.error('play', '连续 3 次播放异常，已自动暂停', { mode: S.mode, time: Math.round(Number(S.time) || 0) });
        loopFailures = 0;
      }
    } finally {
      schedulePreviewLoop();
    }
  }
  MW.kickPreviewLoop = () => {
    loopScheduled = false;
    schedulePreviewLoop();
  };
  MW.resetPreviewClock = () => { last = performance.now(); };

  // 看门狗：主循环异常丢失或播放时间停滞时记录日志并尝试恢复，避免预览像“卡死”一样没反应。
  let lastPlayingTime = null, stalledPlayback = 0, lastStallWarn = 0;
  setInterval(() => {
    if (document.hidden || !MW.S || !MW.S.doc) {
      lastPlayingTime = null;
      stalledPlayback = 0;
      return;
    }
    const nowMs = performance.now();
    if (nowMs - (MW.__loopBeatAt || 0) > 1500) {
      MW.Log?.warn('play', '预览主循环超过 1.5 秒无响应，尝试恢复', {
        mode: MW.S.mode,
        playing: !!MW.S.playing,
        time: Math.round(Number(MW.S.time) || 0),
      });
      try { MW.kickPreviewLoop(); } catch (e) {
        MW.Log?.error('play', '恢复预览主循环失败', { message: e?.message || String(e) });
      }
      MW.__loopBeatAt = nowMs;
      last = nowMs;
    }
    if (MW.S.playing && MW.S.tl && MW.S.tl.totalFrames > 0) {
      const t = Number(MW.S.time) || 0;
      if (lastPlayingTime !== null && Math.abs(t - lastPlayingTime) < 0.01) {
        stalledPlayback++;
        if (stalledPlayback >= 2) {
          if (nowMs - lastStallWarn > 4000) {
            lastStallWarn = nowMs;
            MW.Log?.error('play', '预览播放时间超过 2 秒没有推进', {
              mode: MW.S.mode,
              time: Math.round(t),
              speed: MW.S.speed,
              fps: MW.S.tl.fps,
            });
          }
          try { MW.resetPreviewClock(); MW.kickPreviewLoop(); } catch (_) {}
          if (stalledPlayback >= 4) {
            MW.Log?.error('play', '预览播放疑似卡死，已自动暂停', { mode: MW.S.mode, time: Math.round(t) });
            try { MW.pause(); MW.toast('预览播放卡住了，已自动暂停。可在设置 → 关于 → 运行日志与导出日志里查看。', 'err', 5200); } catch (_) {}
            stalledPlayback = 0;
            lastPlayingTime = null;
          }
        }
      } else {
        stalledPlayback = 0;
        lastPlayingTime = t;
      }
    } else {
      stalledPlayback = 0;
      lastPlayingTime = null;
    }
  }, 1000);

  /* ---------------- 外壳状态 ---------------- */
  function updateChrome() {
    const S = MW.S;
    if (!S.doc) return;
    const st = S.summary ? S.summary.stats : null;
    const errs = (S.diags.errors || []).length;
    const warns = (S.diags.warnings || []).length;
    const total = errs + warns;
    const badge = $('#problemsBtn');
    badge.classList.toggle('clean', total === 0);
    badge.querySelector('.count').textContent = total > 99 ? '99+' : total;
    const cs = $('#compileState');
    cs.classList.toggle('busy', !!S.ui.compileBusy);
    cs.classList.toggle('error', !!S.ui.compileError || errs > 0);
    cs.querySelector('.txt').textContent = S.ui.compileBusy ? '编译中…' : S.ui.compileError ? '编译失败' : `编译 ${Math.max(1, Math.round(S.ui.compileMs))}ms`;
    // 编译失败时把原因挂到状态胶囊上，点了直接进问题清单
    if (S.ui.compileError || errs > 0) {
      cs.title = (S.ui.compileError || '发现 ' + errs + ' 处错误') + ' · 点击查看问题清单';
      cs.classList.add('clickable');
    } else {
      cs.removeAttribute('title');
      cs.classList.remove('clickable');
    }
    const chip = $('#projectChip');
    if (chip) chip.classList.toggle('dirty', !!S.ui.dirty);
    $('#projectName').textContent = S.doc.meta.name;
    $('#projectName').title = S.doc.meta.name;
    const stProject = $('#stProject');
    if (stProject && st) stProject.textContent = `${st.lines} 行 · ${st.dialogueCount} 句 · ${fmtTime(st.totalFrames, S.tl ? S.tl.fps : 30)}`;
    const sel = S.selection.line;
    const stSel = $('#stSel');
    if (stSel) stSel.textContent = sel ? `第 ${sel} 行 · ${MW.S.parsedKind ? MW.S.parsedKind : ''}` : '未选中';
    const stApi = $('#stApi'); if (stApi) stApi.textContent = `Rust 内核 ${S.server ? S.server.version : ''} · ${Math.round(S.ui.compileMs)}ms`;
    const save = $('#stSave');
    if (save) {
      save.textContent = S.ui.saving ? '保存中…' : S.ui.saveError ? '保存失败（点击重试）' : S.ui.dirty ? '未保存' : S.ui.lastSaved ? '已保存 ' + new Date(S.ui.lastSaved).toLocaleTimeString().slice(0, 5) : '已保存';
      save.style.color = S.ui.saveError ? 'var(--danger)' : S.ui.dirty ? 'var(--warn)' : 'var(--fg-3)';
      save.title = S.ui.saveError ? String(S.ui.saveError) + ' · 点击重试保存' : S.ui.dirty ? '有未保存修改 · 点击立即保存（Ctrl+S）' : '工程已保存';
      save.style.cursor = (S.ui.saveError || S.ui.dirty) ? 'pointer' : 'default';
      if (!save._boundRetry) {
        save._boundRetry = true;
        save.onclick = () => { if (MW.S.ui.saveError || MW.S.ui.dirty) MW.saveProject(); };
      }
    }
    const stHint = $('#stHint');
    if (stHint) {
      stHint.textContent = S.mode === 'pro'
        ? 'Space 播放 · Ctrl+Shift+P 搜索 · Ctrl+K 裁切 · V/C 工具 · ? 快捷键'
        : S.mode === 'normal'
          ? 'Ctrl+Shift+P 命令 · Ctrl+S 保存 · ? 快捷键'
          : S.mode === 'avg'
            ? 'Space 播放 · Ctrl+F 搜索 · Ctrl+Enter 调试 · ? 快捷键'
            : S.mode === 'battle' ? (MW.BattleWorkspace.started ? '暂存排演或写入剧本后，按 Ctrl+S 保存工程' : '工程数据库 · Ctrl+S 随工程保存 · 新建时复制卡片')
            : 'Space 播放 · [ ] 换锚点 · R 重播 · ? 快捷键';
    }
    const target = historyTarget();
    $('#undoBtn').disabled = target === MW ? !S.undo.length : !target.canUndo;
    $('#redoBtn').disabled = target === MW ? !S.redo.length : !target.canRedo;
    const status = $('#stStatus');
    const avgStatus = S.mode === 'avg' ? (document.body.dataset.avgStatus || '') : '';
    if (status) status.textContent = avgStatus || (S.ui.compileBusy ? '编译中' : errs ? `${errs} 个错误` : '就绪');
    updateTransport();
  }

  function updateTransport() {
    const S = MW.S;
    const btn = $('#playBtn');
    if (btn) btn.innerHTML = `<svg><use href="#i-${S.playing ? 'pause' : 'play'}"/></svg>`;
    const loop = $('#loopBtn');
    if (loop) { loop.classList.toggle('active', S.loop); loop.setAttribute('aria-pressed', String(!!S.loop)); }
    const sp = $('#speedChip'); if (sp) sp.textContent = S.speed.toFixed(1) + '×';
    const tot = $('#timeTotal');
    if (tot) tot.textContent = fmtTime(S.tl ? S.tl.totalFrames : 0, S.tl ? S.tl.fps : 30);
    const cur = $('#timeCur'); if (cur) cur.textContent = fmtTime(S.time, S.tl ? S.tl.fps : 30);
    const ft = $('#frameTag'); if (ft) ft.textContent = '帧 ' + Math.round(S.time);
  }

  function updateSound() {
    const b = $('#soundBtn');
    if (!b) return;
    const audible = !!MW.S.sound && (Number(MW.S.volume) || 0) > 0;
    b.innerHTML = `<svg><use href="#i-${audible ? 'volume' : 'mute'}"/></svg>`;
    b.classList.toggle('active', audible);
    b.setAttribute('aria-pressed', String(audible));
    b.dataset.tip = audible ? `静音（当前 ${Math.round((MW.S.volume || 0) * 100)}%）` : '打开声音';
  }

  function toggleView(k) {
    MW.S.view[k] = !MW.S.view[k];
    const map = { grid: ['#gridBtn', '[data-hud="grid"]'], safe: ['#safeBtn', '[data-hud="safe"]'], subtitles: ['#subtitleBtn'] };
    (map[k] || []).forEach((sel) => {
      const el = $(sel);
      if (el) { el.classList.toggle('active', MW.S.view[k]); el.setAttribute('aria-pressed', String(!!MW.S.view[k])); }
    });
    MW.emit('view');
    // 缩放/视图切换只走统一调度，不碰剧本滚动位置
    scheduleLayout();
    if (k === 'subtitles') MW.toast(MW.S.view.subtitles ? '字幕已烧录到画面底部' : '字幕已关闭', 'ok', 1500);
  }

  function toggleFocus() { toggleFocusMode('stage', false); }

  function paintRange(el) {
    const p = (el.value - el.min) / (el.max - el.min) * 100;
    el.style.setProperty('--fill', p + '%');
  }

  /* ---------------- 模式 ---------------- */
  /** 专业模式需要一句真正有画面的台词，否则检查器退化成「工程」、时间轴没有选中片段 */
  /* ---------------- 自检 ---------------- */
  async function selftest() {
    // 以下四个检查针对专业面板，不用其他模式下的隐藏副本代替。
    if(MW.S.mode!=='pro')await MW.setMode('pro');
    const out = [];
    const add = (name, ok, note) => out.push({ name, ok: !!ok, note: note || '' });
    add('bootstrap', !!MW.S.doc, MW.S.doc && MW.S.doc.meta.name);
    add('timeline', MW.S.tl && MW.S.tl.segments.length > 0, MW.S.tl && `${MW.S.tl.segments.length} segments / ${MW.S.tl.totalFrames}f`);
    add('editor', $$('#scriptList .srow').length > 0, $$('#scriptList .srow').length + ' rows');
    add('timeline clips', $$('#tlLanes .clip').length > 0, $$('#tlLanes .clip').length + ' clips');
    add('inspector', !!$('#inspBody').innerHTML.trim());
    add('library', $$('#libBody .cast-card, #libBody .asset-card').length > 0);
    // 画布确实画了东西：云构建首次加载图片较慢，给解码/绘制留一点重试窗口，避免误报。
    const c = $('#stageCanvas');
    let painted = false, nz = 0;
    const samplePainted = () => {
      try {
        MW.Stage.draw(MW.S.time);
        const g = c.getContext('2d');
        const d = g.getImageData(0, 0, 40, 40).data;
        nz = 0;
        for (let i = 0; i < d.length; i += 4) if (d[i] > 8 || d[i + 1] > 8 || d[i + 2] > 8) nz++;
        painted = nz > 0;
      } catch (e) {}
      return painted;
    };
    samplePainted();
    for (let i = 0; !painted && i < 40; i++) {
      await new Promise((r) => setTimeout(r, 50));
      samplePainted();
    }
    add('stage painted', painted, `非黑像素 ${nz} · 第 ${Math.round(MW.S.time)} 帧`);
    // 控件存在
    ['#playBtn', '#aiBtn', '#mcpBtn', '#exportBtn', '#problemsBtn', '#modeSwitch'].forEach((s) => add('ui ' + s, !!$(s)));
    // 快速交互：切模式/选句/开关视图
    try {
      MW.setMode('pro'); add('mode pro', document.body.dataset.mode === 'pro');
      MW.selectLine(6, { seek: true }); add('select line', MW.S.selection.line === 6);
      toggleView('grid'); add('grid toggle', MW.S.view.grid === true); toggleView('grid');
      MW.setMode('normal');
    } catch (e) { add('interaction', false, e.message); }
    // 服务端 Rust 接口：更名广播 + 三件套导出（前端只负责调用，实现在内核里）
    try {
      const list = await MW.api.media();
      const one = (list.media || []).find((m) => m.type && m.type !== 'comment' && m.type !== 'blank');
      const from = one ? one.name : '__selftest_a__';
      const to = from + '__ST';
      const r = await MW.api.rename(MW.S.doc, 'media', from, to, { mediaType: one ? one.type : '' });
      add('api rename', !!(r && r.counts && typeof r.media === 'string' && r.media.indexOf(to) >= 0),
        r ? `${from}→${to} counts=${JSON.stringify(r.counts)}` : 'no response');
    } catch (e) { add('api rename', false, e.message); }
    try {
      const [m, ch] = await Promise.all([
        MW.api.exportDoc(MW.S.doc, 'media'),
        MW.api.exportDoc(MW.S.doc, 'chars'),
      ]);
      add('api export 三件套', !!(m.content && ch.content), `${m.bytes}B / ${ch.bytes}B`);
    } catch (e) { add('api export 三件套', false, e.message); }
    try {
      const r = await MW.api.exportDoc(MW.S.doc, 'rgpj');
      add('api rgpj 导出', !!(r.content && r.content.indexOf('"logfile"') > 0 && r.content.indexOf('"config"') > 0),
        (r.bytes / 1024).toFixed(0) + ' KB');
    } catch (e) { add('api rgpj 导出', false, e.message); }
    add('no js errors', errors.length === 0, errors.slice(0, 2).join(' | '));
    const failed = out.filter((x) => !x.ok);
    const el = document.createElement('div');
    el.id = 'selftest';
    el.style.cssText = 'position:fixed;left:-9999px;top:0';
    el.textContent = out.map((x) => `${x.ok ? 'PASS' : 'FAIL'} ${x.name} ${x.note}`).join('\n');
    document.body.appendChild(el);
    document.title = (failed.length ? 'SELFTEST FAIL ' : 'SELFTEST OK ') + out.filter((x) => x.ok).length + '/' + out.length;
    console.log('[selftest]', out);
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', boot);
  else boot();
})();
