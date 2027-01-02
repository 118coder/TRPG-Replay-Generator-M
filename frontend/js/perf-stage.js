/* 摸工坊 · 演出台（第四模式）
 * ------------------------------------------------------------
 * 挑效果 → 立刻插进剧本并在舞台上循环播放那一段 → 拖滑块实时改 → 存成自己的预设或指令。
 *
 * 分工：效果有哪些、分几类、参数怎么叫、一行指令怎么写、占不占剧情时间——全部问内核（/api/perf/*）；
 * 这里只负责把目录画出来、把用户的调整送回内核、把生成的指令行写进剧本。
 * 剧本是唯一事实来源：演出指令是真实的剧本行，所以别的模式里立刻能看到，不用另外同步。
 */
(function () {
  'use strict';
  const MW = window.MW;
  if (!MW) return;
  const { $, $$, esc, clamp, debounce, fmtTime } = MW;
  const S = MW.S;

  const GROUPS = ['cmd', 'preset', 'lens', 'flash', 'mood', 'camera', 'particle', 'curtain', 'transition', 'act', 'text', 'video', 'flow'];
  const pref = (k, d) => { try { const v = localStorage.getItem('mw.pf.' + k); return v == null ? d : v; } catch (e) { return d; } };
  const savePref = (k, v) => { try { localStorage.setItem('mw.pf.' + k, String(v)); } catch (e) {} };
  const onOff = (k, d) => pref(k, d ? '1' : '0') === '1';

  const P = (S.perf = S.perf || {
    group: 'cmd', libTab: 'effects', q: '', simple: true, stack: false, place: 'auto', loop: true, demo: false, restore: false,
    trial: [],            // 试用中的剧本行：[{ line, text, id, name, params, advance, frames, advance0, restore?, restoreOf?, restores? }]
    edit: null,           // 正在修改的剧本里已有的一行演出
    anchor: 0,            // 锚点：效果插在这句台词旁边
    sel: -1,              // 参数面板正在编辑试用里的第几条
    videos: null,
  });
  if (GROUPS.includes(pref('group', 'cmd'))) P.group = pref('group', 'cmd');
  if (['effects', 'presets', 'commands'].includes(pref('libTab', 'effects'))) P.libTab = pref('libTab', 'effects');
  P.simple = onOff('simple', true);
  P.stack = onOff('stack', false);
  P.place = ['auto', 'before', 'after'].includes(pref('place', 'auto')) ? pref('place', 'auto') : 'auto';
  P.loop = onOff('loop', true);
  P.restore = onOff('restore', false);
  P.overlay = onOff('overlay', false);

  let CAT = null;                 // 内核给的目录：{ groups, effects, commands, items }
  const byId = new Map();
  /** 结尾还原：按效果目录判断要补哪些复位行、补在哪（纯逻辑在 features/perf/restore-at-end.js） */
  const Restore = MW.Features.Perf.createRestore({ find: (id) => byId.get(id) || null });
  let libEl, viewEl, paramEl, miniEl;
  let built = false, active = false;
  let loopA = 0, loopB = 0;       // 循环播放的那一段
  let gesture = false;            // 一次拖动只记一条撤销
  let near = [];                  // 锚点附近剧本里已有的演出（供内部参考，不在右栏展示）
  let sampleDoc = null, savedReal = null;
  let seq = 0;

  const GNAME = { cmd: '组合指令', preset: '预设库' };
  const GICON = { cmd: 'command', preset: 'pin', lens: 'wand', flash: 'sparkle', mood: 'image', camera: 'camera', particle: 'weather',
    curtain: 'layers', transition: 'refresh', act: 'user', text: 'text', video: 'film', flow: 'clock' };
  // 示例画面：剧本还是空的（或想看中性画面）时，拿示例工程当舞台
  const DEMO = [
    '<background>:bg_study',
    '[小白.default]:书房里没有开灯，只有桌上一盏绿罩台灯。',
    '[小黑.冷淡]:先进去吧，外面太冷了。',
    '<background>:bg_street',
    '[小白.default]:今晚的雨，下得没完没了。',
  ];
  const NO_TRIAL = '<span class="pf-hint">选好效果后会在这里循环播放；拖下面的滑块可以逐帧看。</span>';

  /* ---------------- 小工具 ---------------- */
  const paint = (el) => { const p = Number(el.max) > Number(el.min) ? (el.value - el.min) / (el.max - el.min) * 100 : 0; el.style.setProperty('--fill', p + '%'); };
  const isAnchorLine = (n) => {
    const p = MW.parseLine(MW.getLine(n));
    return p.type === 'dialog' || (p.type === 'place' && p.what === 'background');
  };
  const lineLabel = (text) => {
    const p = MW.parseLine(text);
    if (p.type === 'dialog') { const s = MW.plain(p.text || ''); return s.length > 24 ? s.slice(0, 24) + '…' : s || '（空白台词）'; }
    return p.type === 'place' ? `场景 · ${p.target || ''}` : '指令';
  };
  const svgIn = (ico) => `<svg><use href="#i-${ico}"/></svg>`;
  /** 内置组合指令里的占位名换成工程里已定义的第一个背景 / 背景音乐，避免插入后变成 W_MEDIA_404。 */
  function fillCommandPlaceholders(texts) {
    const media = (S.summary && S.summary.mediaByType) || {};
    const bg = (media.Background || [])[0] || 'black';
    const bgm = (media.BGM || [])[0] || 'stop';
    return texts.map((text) => String(text).replace(/背景名/g, bg).replace(/音乐名/g, bgm));
  }

  /* ---------------- 拆分出的功能模块（features/perf/*） ---------------- */
  const Trial = MW.Features.Perf.createTrialHelpers({ byId, stateBefore: (frame) => stateBefore(frame) });
  const Lib = MW.Features.Perf.createLibraryView({ P, byId, esc, svgIn, GICON, getCat: () => CAT, rows: () => rows() });
  const View = MW.Features.Perf.createPreviewView({
    S, P, esc, svgIn, fmtTime, paint, lineLabel, NO_TRIAL,
    getEl: () => viewEl, isActive: () => active, getRange: () => ({ a: loopA, b: loopB }),
  });
  const Mini = MW.Features.Perf.createMiniTimeline({
    S, P, byId, clamp, esc, fmtTime, lineLabel,
    getEl: () => miniEl, isActive: () => active,
    computeLoop: () => computeLoop(), retimeRestores: (entry, label) => retimeRestores(entry, label),
    renderTrialStrip: () => renderTrialStrip(), renderParams: () => renderParams(),
  });
  const Store = MW.Features.Perf.createPresetStore({
    P, byId, esc, getCat: () => CAT, cur: () => cur(),
    refreshItems: () => refreshItems(), renderLib: () => renderLib(), renderQuickbar: () => renderQuickbar(),
  });
  const Panel = MW.Features.Perf.createParamPanel({
    S, P, Restore, esc, paint,
    getEl: () => paramEl, isActive: () => active, cur: () => cur(), curDef: () => curDef(),
    restoreToggleHTML: (c, canRestore, restoreOn) => restoreToggleHTML(c, canRestore, restoreOn),
    trialItemsHTML: () => trialItemsHTML(), beginGesture: () => beginGesture(), endGesture: () => endGesture(),
    trackEdit: (job) => trackEdit(job), setParam: (k, v, live) => setParam(k, v, live),
    gesture: () => gesture, pending: () => pending, renderTrialStrip: () => renderTrialStrip(),
    restoreFixes: (c) => restoreFixes(c), framesOf: (c) => Trial.framesOf(c),
    removeLines: (lines, label, keepRest) => removeLines(lines, label, keepRest),
    computeLoop: () => computeLoop(), loadNear: () => loadNear(),
  });
  const Quickbar = MW.Features.Perf.createQuickbar({
    esc, getCat: () => CAT, ensureCatalog: () => ensureCatalog(),
    pick: (kind, id, insert) => pick(kind, id, insert), quickInsert: (lines, label) => quickInsert(lines, label),
  });
  async function ensureCatalog() {
    if (CAT) return CAT;
    const r = await MW.api.perfCatalog();
    MW.CommandZh.install(r);
    const allItems = r.items || [];
    CAT = { groups: r.groups || [], effects: r.effects || [], commands: r.commands || [], items: allItems.filter(i=>i.kind!=='template'), templates: allItems.filter(i=>i.kind==='template') };
    byId.clear();
    CAT.effects.forEach((e) => byId.set(e.id, e));
    return CAT;
  }
  async function refreshItems() {
    if (!CAT) return;
    try {
      const allItems = (await MW.api.perfCatalog()).items || [];
      CAT.items = allItems.filter(i=>i.kind!=='template');
      CAT.templates = allItems.filter(i=>i.kind==='template');
    } catch (e) {}
  }

  /* ---------------- 锚点：效果插在哪句台词旁边 ---------------- */
  function computeAnchor() {
    const lines = MW.lines();
    const cur = (S.selection && S.selection.line) | 0;
    if (cur && cur <= lines.length && isAnchorLine(cur)) return cur;
    for (let n = Math.min(cur, lines.length); n >= 1; n--) if (isAnchorLine(n)) return n;
    for (let n = cur + 1; n <= lines.length; n++) if (isAnchorLine(n)) return n;
    return 0;
  }
  function stepAnchor(dir) {
    const total = MW.lines().length;
    for (let n = (P.anchor || 0) + dir; n >= 1 && n <= total; n += dir) {
      if (isAnchorLine(n)) { P.anchor = n; onAnchorMove(); return; }
    }
  }
  function onAnchorMove() {
    P.trial = []; P.edit = null; P.sel = -1;
    computeLoop();
    MW.pause();
    const st = MW.stmtOfLine(P.anchor);
    if(active){ MW.seekFrame(st ? st.start : 0, { select: false }); S.selection.line = P.anchor; }
    renderView(); renderParams(); renderMiniTimeline();
    loadNear().then(() => { if (!cur()) renderParams(); });
  }

  /* ---------------- 试用：把指令行写进剧本 ---------------- */
  /** 自动位置：要让后面等的（闪白、幕布、镜头）放在这句台词之后；一直生效的（雨、滤镜）放在之前，这句台词就有 */
  const perfState = {
    get CAT() { return CAT; }, set CAT(v) { CAT = v; },
    get active() { return active; }, set active(v) { active = v; },
    get built() { return built; }, set built(v) { built = v; },
    get gesture() { return gesture; }, set gesture(v) { gesture = v; },
    get libEl() { return libEl; }, set libEl(v) { libEl = v; },
    get loopA() { return loopA; }, set loopA(v) { loopA = v; },
    get loopB() { return loopB; }, set loopB(v) { loopB = v; },
    get miniEl() { return miniEl; }, set miniEl(v) { miniEl = v; },
    get paramEl() { return paramEl; }, set paramEl(v) { paramEl = v; },
    get pending() { return pending; }, set pending(v) { pending = v; },
    get sampleDoc() { return sampleDoc; }, set sampleDoc(v) { sampleDoc = v; },
    get savedReal() { return savedReal; }, set savedReal(v) { savedReal = v; },
    get viewEl() { return viewEl; }, set viewEl(v) { viewEl = v; },
  };
  const { autoIndex, applyLines, insertRestoreLines, stateBefore, trialEntry, restoreFixes, retimeRestores, setRestore, removeLines, lastEffect, afterScriptChange, computeLoop, playFromStart } = MW.Features.Perf.createPerfTrial({
    MW,
    st: perfState,
    P,
    Restore,
    S,
    Trial,
    byId,
    clamp,
    computeAnchor: (...a) => computeAnchor(...a),
    loadNear: (...a) => loadNear(...a),
    renderAll: (...a) => renderAll(...a),
    rows: (...a) => rows(...a),
  });
  const { setDemo, enter, exit, build, renderTrialStrip, renderAll, onTick, onClick, toggleRestore, handleKey } = MW.Features.Perf.createPerfShell({
    MW,
    st: perfState,
    DEMO,
    GROUPS,
    NO_TRIAL,
    P,
    S,
    Trial,
    View,
    byId,
    clamp,
    fmtTime,
    paint,
    savePref,
    bindMiniTimeline: (...a) => bindMiniTimeline(...a),
    computeAnchor: (...a) => computeAnchor(...a),
    computeLoop: (...a) => computeLoop(...a),
    copyText: (...a) => copyText(...a),
    cur: (...a) => cur(...a),
    encodeItems: (...a) => encodeItems(...a),
    endGesture: (...a) => endGesture(...a),
    ensureCatalog: (...a) => ensureCatalog(...a),
    importDialog: (...a) => importDialog(...a),
    lastEffect: (...a) => lastEffect(...a),
    loadNear: (...a) => loadNear(...a),
    onParam: (...a) => onParam(...a),
    onRaw: (...a) => onRaw(...a),
    pick: (...a) => pick(...a),
    playFromStart: (...a) => playFromStart(...a),
    removeLines: (...a) => removeLines(...a),
    renderLib: (...a) => renderLib(...a),
    renderMiniTimeline: (...a) => renderMiniTimeline(...a),
    renderParams: (...a) => renderParams(...a),
    renderView: (...a) => renderView(...a),
    saveItem: (...a) => saveItem(...a),
    setParam: (...a) => setParam(...a),
    setRestore: (...a) => setRestore(...a),
    showCode: (...a) => showCode(...a),
    startEdit: (...a) => startEdit(...a),
    stepAnchor: (...a) => stepAnchor(...a),
    trackEdit: (...a) => trackEdit(...a),
    trialItemsHTML: (...a) => trialItemsHTML(...a),
    updateMiniPlayhead: (...a) => updateMiniPlayhead(...a),
    updatePlayBtn: (...a) => updatePlayBtn(...a),
    $,
  });
  /* ---------------- 参数面板 ---------------- */
  function cur() { return P.edit || (P.sel >= 0 ? P.trial[P.sel] : null); }
  function curDef() { const c = cur(); return c && c.id ? byId.get(c.id) : null; }

  function beginGesture() { if (!gesture) { gesture = true; MW.mark('调整演出'); } }
  async function endGesture() {
    if (!gesture) return;
    gesture = false;
    const c = cur();
    if (!c) return;
    if (P.trial.includes(c) && P.place === 'auto' && c.advance !== c.advance0) await ensurePlacement(c);
    await loadNear();
    renderTrialStrip();
  }
  /** 参数改到「要不要占时间」变了：这行该待的位置也变了（台词前 ↔ 台词后），挪一下；紧跟它的结尾还原行跟着走 */
  async function ensurePlacement(c) {
    if (MW.getLine(c.line) !== c.text) return;
    const after = c.line > P.anchor;
    if (after === c.advance) { c.advance0 = c.advance; return; }
    const text = c.text, line = c.line;
    const followers = (c.restores || []).filter((r) => r.restore && r.line > line && r.plan && r.plan.when === 'end')
      .sort((x, y) => x.line - y.line).map((r) => ({ r, text: r.text }));
    await MW.mutateScript((a) => {
      if (a[line - 1] !== text) return a;
      // 复位行紧挨在演出后面才一起搬；中间隔着别的东西就只搬演出这一行
      const together = followers.every((f, k) => a[line + k] === f.text) ? 1 + followers.length : 1;
      const moved = a.splice(line - 1, together);
      const anchor = P.anchor > line ? P.anchor - together : P.anchor;
      a.splice(clamp(c.advance ? anchor : anchor - 1, 0, a.length), 0, ...moved);
    }, '调整演出位置');
    const at = MW.lines().indexOf(text);
    if (at >= 0) {
      c.line = at + 1;
      followers.forEach((f, k) => { if (MW.getLine(at + 2 + k) === f.text) f.r.line = at + 2 + k; });
    }
    c.advance0 = c.advance;
    computeLoop();
  }

  /** 改一个参数：让内核重新写这一行，再写回剧本。
   *  live = 正在拖动：直接改这一行再编译，不记撤销（一次拖动只在开始时记一条） */
  // 合并快速输入的不同参数。切换工作区和保存预设时等最后一次生成完成。
  let pending = null;
  function trackEdit(job) {
    pending = job;
    const clear = () => { if (pending === job) pending = null; };
    job.then(clear, clear);
    return job;
  }
  function setParam(key,value,live) { return trackEdit(writeParam(key,value,live)); }
  async function writeParam(key, value, live) {
    const c = cur();
    if (!c || !c.id) return false;
    if (MW.getLine(c.line) !== c.text) { MW.toast('这一行已经被改动过，请重新选一次', 'warn'); return false; }
    const my = ++seq;
    const doc = S.doc;
    c.draft = { ...c.draft, [key]: String(value) };
    let r;
    try { r = await MW.api.perfRender(c.id, { ...c.params, ...c.draft }); }
    catch (e) { if(my===seq){delete c.draft;showNote(e.message);}return false; }
    if (my===seq) delete c.draft;
    if (doc!==S.doc) return false;
    if (my !== seq || cur() !== c || MW.getLine(c.line)!==c.text) return false;
    hideNote();
    c.params = r.parsed.params; c.text = r.line; c.advance = !!r.parsed.advance; c.frames = r.parsed.frames || 0;
    if (live) {
      const arr = MW.lines();
      if (arr[c.line - 1] == null) return false;
      arr[c.line - 1] = c.text; S.doc.rgl = arr.join('\n'); S.ui.dirty = true;
      MW.scheduleCompile(40);
    } else {
      const fixes = restoreFixes(c);
      await MW.mutateScript((a) => {
        if (a[c.line - 1] != null) a[c.line - 1] = c.text;
        // 结尾还原的时刻跟着新的结束时间走
        fixes.forEach((f) => { if (a[f.r.line - 1] === f.r.text) { a[f.r.line - 1] = f.text; f.r.text = f.text; } });
        return a;
      }, '调整演出');
      computeLoop(); loadNear();
    }
    updateRaw();
    return true;
  }

  function startEdit(line) {
    const text = MW.getLine(line), doc = S.doc;
    if (!text) return;
    return MW.api.perfParse([text]).then((r) => {
      if (!active || S.doc!==doc || MW.getLine(line)!==text) return;
      const it = r.items && r.items[0];
      if (!it || !it.id) return MW.toast('这一行不是效果目录里的指令', 'warn');
      P.edit = { line, text, id: it.id, name: it.name || '', params: it.params || {}, advance: !!it.advance, frames: it.frames || 0 };
      gesture = false;
      renderParams(); renderTrialStrip();
    }).catch((e) => MW.toast(e.message, 'err'));
  }

  function renderParams() { Panel.render(); }
  function restoreToggleHTML(c, canRestore, restoreOn) {
    return canRestore ? `<div class="toggle-row"><div class="tr-text"><div class="t">结尾还原</div><div class="d">${esc(Trial.restoreHint(c.id))}</div></div><div class="toggle ${restoreOn ? 'on' : ''}" role="switch" tabindex="0" aria-checked="${restoreOn}" aria-label="结尾还原" data-pf-restore></div></div>` : '';
  }
  function updateRaw() { Panel.updateRaw(); }
  function showNote(msg) { Panel.showNote(msg); }
  function hideNote() { Panel.hideNote(); }

  async function loadNear() {
    if (!S.doc) { near = []; return; }
    const total = MW.lines().length;
    const to = clamp(P.anchor || 0, 0, total);
    const slice = MW.lines().slice(Math.max(0, to - 40), to);
    if (!slice.length) { near = []; return; }
    try {
      const r = await MW.api.perfParse(slice);
      near = (r.items || []).map((it, i) => (it && it.id ? { line: to - slice.length + i + 1, name: it.name, id: it.id, text: slice[i] } : null)).filter(Boolean);
    } catch (e) { near = []; }
  }

  /* ---------------- 参数事件 ---------------- */

  function onParam(e, live) { return Panel.onParam(e, live); }
  function onRaw() { return Panel.onRaw(); }

  /* ---------------- 左栏：效果库 ---------------- */
  // 每个效果栏目后面带上基于这一类效果的预设：内置的排前面（带「内置」标），自己存的跟在后面
  function presetsOf(group) {
    return Lib.presetRows().filter((p) => p.group === group).sort((a, b) => Number(b.builtIn) - Number(a.builtIn));
  }
  function rows() {
    const q = P.q.trim().toLowerCase();
    const hit = (o) => !q || `${o.id} ${o.tag||''} ${o.name} ${o.doc || ''} ${o.category || ''}`.toLowerCase().includes(q);
    const cmds = () => CAT.commands.map((c) => ({ kind: 'cmd', id: c.id, name: c.name, doc: c.doc, category: c.category, n: c.lines.length }))
      .concat(CAT.items.filter((i) => i.kind === 'command').map((i) => ({ kind: 'command', id: i.id, name: i.name, doc: (i.lines || []).map(MW.CommandZh.show).join('  '), n: (i.lines || []).length })));
    // 预设行按所属效果归栏目（presetsOf 在左栏计数和列表里共用）
    const presets = () => Lib.presetRows().concat(Lib.templateRows());
    const fxs = (list) => list.map((e) => ({ kind: 'fx', id: e.id, name: e.name, doc: e.doc, group: e.group, frames: e.frames, advance: e.advance, timing: e.timing }));
    if (q) return fxs(CAT.effects.filter(hit)).concat(cmds().filter(hit)).concat(Lib.presetRows().filter(hit)).concat(Lib.templateRows().filter(hit));
    if (P.group === 'cmd') return cmds();
    if (P.group === 'preset') return presets();
    return fxs(CAT.effects.filter((e) => e.group === P.group)).concat(presetsOf(P.group));
  }
  function listForCurrentTab() {
    if (!CAT) return '';
    if (P.libTab === 'presets' || P.libTab === 'commands') return Lib.savedListHTML(P.libTab);
    return Lib.listHTML();
  }
  function renderLib() {
    if (!libEl || !CAT) return;
    const count = (g) => (g === 'cmd' ? CAT.commands.length + CAT.items.filter((i) => i.kind === 'command').length
      : g === 'preset' ? CAT.items.filter((i) => i.kind !== 'command').length + (CAT.templates || []).length : CAT.effects.filter((e) => e.group === g).length + presetsOf(g).length);
    const groups = [{ id: 'cmd', name: GNAME.cmd, doc: '几行搭配好的现成写法' }, { id: 'preset', name: GNAME.preset, doc: '内置与自存的效果预设' }].concat(CAT.groups);
    const savedTab = P.libTab === 'presets' || P.libTab === 'commands';
    const placeholder = P.libTab === 'commands' ? '搜我的指令…' : P.libTab === 'presets' ? '搜内置或我的预设…' : '搜效果、指令…';
    const middle = savedTab
      ? `<div class="pf-saved-actions"><button class="btn small ghost" data-pf-act="import">${svgIn('import')}导入分享码</button><button class="btn small ghost" data-pf-act="export-all" ${CAT.items.some((i) => !i.builtIn) ? '' : 'disabled'}>${svgIn('external')}导出全部</button></div>`
      : `<div class="pf-groups" role="tablist" aria-label="效果分类">${groups.map((g) => `<button class="pf-group${P.group === g.id && !P.q.trim() ? ' active' : ''}" role="tab" aria-selected="${P.group === g.id && !P.q.trim()}" data-pf-group="${g.id}" title="${esc(g.doc || '')}">
        ${svgIn(GICON[g.id] || 'wand')}<span>${esc(g.name)}</span><span class="n">${count(g.id)}</span></button>`).join('')}</div>`;
    libEl.innerHTML = `${Lib.libTabsHTML()}
      <div class="pf-search">${svgIn('search')}<input type="text" class="input" id="pfSearch" placeholder="${placeholder}" value="${esc(P.q)}" aria-label="搜索"></div>
      ${middle}
      <div class="pf-list${savedTab ? ' pf-saved-list' : ''}">${listForCurrentTab()}</div>`;
    const input = $('#pfSearch', libEl);
    if (input) input.addEventListener('input', debounce(() => {
      P.q = input.value;
      const list = $('.pf-list', libEl);
      if (list) list.innerHTML = listForCurrentTab();
      if (P.libTab === 'effects') libEl.querySelectorAll('.pf-group').forEach((b) => { const on = b.dataset.pfGroup === P.group && !P.q.trim(); b.classList.toggle('active', on); b.setAttribute('aria-selected', on); });
    }, 90));
  }
  async function pick(kind, id, insert=applyLines) {
    if (!CAT || !S.doc) return;
    const render = async (def, params) => { try { return (await MW.api.perfRender(def.id, params)).line; } catch (e) { MW.toast(e.message, 'warn'); return null; } };
    let lines = null, name = '';
    if (kind === 'template') {
      const tpl = (CAT.templates || []).find((t) => t.id === id);
      if (tpl && MW.Composer?.openTemplate) return MW.Composer.openTemplate(tpl);
      return;
    }
    if (kind === 'fx') {
      const def = byId.get(id);
      if (!def) return;
      const params = {};
      def.macroParams.concat(def.params).forEach((p) => { if (p.default != null && p.default !== '') params[p.key] = p.default; });
      if (def.tag === 'title') { params.text = def.id === 'text.float' ? '在这里写文字' : '第一章 · 标题'; }
      if (def.tag === 'video' && id!=='video.stop') return MW.Timeline.openAddVideo(id);
      if (def.tag === 'at') params.at = 0;
      const line = await render(def, params);
      if (line) { lines = [line]; name = def.name; }
    } else {
      const item = kind === 'cmd' ? CAT.commands.find((c) => c.id === id) : CAT.items.find((c) => c.id === id);
      if (!item) return;
      name = item.name;
      if (item.effectId) {
        const def = byId.get(item.effectId);
        if (!def) return MW.toast('这个预设对应的效果已经不在目录里了', 'warn');
        const line = await render(def, item.params || {});
        if (line) lines = [line];
      } else lines = fillCommandPlaceholders(item.lines || []);
    }
    if (lines && lines.length) return insert(lines, `演出台：${name}`);
  }

  /* ---------------- 中栏：预览 ---------------- */
  function trialItemsHTML() { return View.trialItemsHTML(); }
  function renderView() { View.renderView(); }
  function updatePlayBtn() { View.updatePlayBtn(); }

  /* ---------------- 下栏：本句时间轴与轨道预览 ---------------- */
  function bindMiniTimeline() { Mini.bind(); }
  function updateMiniPlayhead() { Mini.updatePlayhead(); }
  function renderMiniTimeline() { Mini.render(); }

  /* ---------------- 保存 / 分享码 / 导入 ---------------- */
  function saveItem(kind) { return Store.saveItem(kind); }
  function importDialog() { return Store.importDialog(); }
  function encodeItems(items) { return Store.encodeItems(items); }
  function showCode(title, sub, code, note) { return Store.showCode(title, sub, code, note); }
  function copyText(text) { return Store.copyText(text); }

  /* ---------------- 示例画面：临时把示例工程换上来当舞台 ---------------- */
  /* ---------------- 给别的模式用：快捷演出条、「加效果」按钮 ---------------- */
  /** 把几行演出指令插到选中台词旁边（按「占不占时间」自动决定前后），选中的那一行保持不变 */
  async function quickInsert(lines, label) {
    if (!lines || !lines.length || !S.doc) return false;
    lines = fillCommandPlaceholders(lines);
    const keep = (S.selection && S.selection.line) || 0;
    let infos = [];
    try { infos = (await MW.api.perfParse(lines)).items || []; } catch (e) {}
    const before = MW.lines().length;
    await MW.mutateScript((a) => {
      // 选中行不是台词（比如正停在一行演出上）：从它往回找最近的一句
      let anchor = clamp(keep, 0, a.length);
      while (anchor > 0 && !isAnchorLine(anchor)) anchor--;
      if (!anchor) anchor = a.length;
      const first = infos.find((x) => x && x.id);
      let idx;
      if (first && byId.get(first.id) && byId.get(first.id).tag === 'transition') {
        idx = clamp(anchor, 0, a.length);
        for (let n = Math.max(1, anchor); n <= a.length; n++) if (/^\s*<background>/i.test(a[n - 1])) { idx = n - 1; break; }
      } else idx = infos.some((x) => x && x.advance) ? clamp(anchor, 0, a.length) : clamp(anchor - 1, 0, a.length);
      a.splice(idx, 0, ...lines);
      S.selection.line = keep > idx ? keep + lines.length : keep || idx + 1;
    }, label || '快捷演出', { select: null });
    return MW.lines().length > before;
  }
  function renderQuickbar() { return Quickbar.renderQuickbar(); }

  MW.Perf = {
    enter, exit, handleKey,
    get pending() { return pending; },
    applyLines, quickInsert, renderQuickbar, ensureCatalog,
    search(q) { if(MW.Composer?.active) return MW.Composer.search(q); P.q=q; if (active && CAT) renderLib(); },
    get catalog() { return CAT; },
    /** 从别的模式进来（「加效果」按钮等）：把锚点放在这一句台词上 */
    openAt(line) {
      if (MW.getLine(line)?.trim().startsWith('<compose>:')) return MW.Composer.edit(line);
      if (savedReal) setDemo(false);
      if (line && isAnchorLine(line)) { P.anchor = line; S.selection.line = line; const st = MW.stmtOfLine(line); if (st) S.time = st.start; }
      if(active && CAT)onAnchorMove(); else MW.Composer.quick();
    },
    /** 打开演出台并直接修改剧本里的某一行演出 */
    async editLine(line) {
      if (MW.getLine(line)?.trim().startsWith('<compose>:')) return MW.Composer.edit(line);
      if (savedReal) await setDemo(false);
      P.demo = false; savePref('demo', '0');
      if (!active) await MW.Composer.quick();
      await ensureCatalog();
      if (!active || S.mode!=='stage') return;
      S.selection.line=line;P.anchor = Math.max(1, line); P.trial = []; P.sel = -1;
      computeLoop();
      await loadNear();
      if (active) renderAll();
      if (active) return startEdit(line);
    },
  };
})();
