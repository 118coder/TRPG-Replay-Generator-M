/* 回声工坊：M · 弹窗：导入 / 导出 / 问题 / 历史 / 设置 / AI / MCP / 工程 / 引导 */
(function () {
  'use strict';
  const MW = window.MW;
  const { $, $$, esc, clamp, fmtTime } = MW;
  let modal = { root: null, box: null, resolve: null };
  /** 录制/出片运行态：弹窗框架与 features/dialogs 模块共享（由工厂注入）。 */
  const state = { recording: false, exportingMovie: false, activeRec: null, recordCancelled: false };

  /* ---------------- 基础 ---------------- */
  function init() {
    modal.root = $('#modalRoot');
    modal.box = $('#modalBox');
    modal.root.addEventListener('click', (e) => {
      if (e.target.closest('[data-close]')) close();
    });
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && modal.root.classList.contains('open')) close();
    });
    // 键盘：弹窗开着时 Tab 只在弹窗里绕圈，不会跑到弹窗后面被遮住的界面上
    document.addEventListener('keydown', (e) => {
      if (e.key !== 'Tab' || !modal.root.classList.contains('open')) return;
      const list = focusables();
      if (!list.length) { e.preventDefault(); return; }
      const i = list.indexOf(document.activeElement);
      if (i === -1) { e.preventDefault(); (e.shiftKey ? list[list.length - 1] : list[0]).focus(); }
      else if (e.shiftKey && i === 0) { e.preventDefault(); list[list.length - 1].focus(); }
      else if (!e.shiftKey && i === list.length - 1) { e.preventDefault(); list[0].focus(); }
    });
    window.addEventListener('resize', () => { if (MW.Stage) MW.Stage.resize(); });
    installNativeContextMenu();
  }

  /** 弹窗里现在能聚焦的控件（隐藏的分页、禁用的、没有 tabindex 的不算） */
  function focusables() {
    return Array.from(modal.box.querySelectorAll('a[href], button, input, select, textarea, [tabindex]:not([tabindex="-1"])'))
      .filter((el) => !el.disabled && !el.closest('[hidden]') && el.getClientRects().length);
  }

  /** 官方未保存守卫：打开/切换/新建/删工程前先确认丢弃改动 */
  async function confirmDiscard() { return await MW.confirmReplace(); }

  function open(opts) {
    if(!modal.root) init();
    if(state.exportingMovie)return MW.toast('请等出片结束，或先停止出片','warn');
    MW.NativeChrome?.closeTransientPopups?.();
    MW.Stage?.hideLinePreview?.();
    const ctxRoot = $('#ctxRoot'); if (ctxRoot) ctxRoot.innerHTML = '';
    const { title, sub, eyebrow, size = '', body = '', footer = '', mount, onClose, beforeClose } = opts;
    // 记住弹窗打开前焦点在哪，关掉后回去；弹窗套弹窗时别把「弹窗里的东西」记成去处
    if (!modal.root.contains(document.activeElement)) modal.prevFocus = document.activeElement;
    // 以另一个弹窗替换时，同样释放原弹窗的预览、计时器和监听。
    if (modal.onClose) { const release = modal.onClose; modal.onClose = null; release(); }
    modal.box.className = 'modal ' + size;
    modal.box.innerHTML = `
      <div class="modal-head">
        <div class="mh-body">${eyebrow ? `<div class="eyebrow">${esc(eyebrow)}</div>` : ''}
          <div class="modal-title" id="modalTitle">${esc(title || '')}</div>
          ${sub ? `<div class="modal-sub">${sub}</div>` : ''}
        </div>
        <button class="modal-close" data-close="1" aria-label="关闭"><svg><use href="#i-close"/></svg></button>
      </div>
      <div class="modal-body ${opts.noPad ? 'no-pad' : ''}">${body}</div>
      ${footer ? `<div class="modal-foot">${footer}</div>` : ''}`;
    modal.onClose = onClose || null;
    modal.beforeClose = beforeClose || null;
    modal.root.classList.add('open');
    document.body.dataset.modalOpen = '1';
    modal.root.setAttribute('aria-hidden', 'false');
    if (mount) mount(modal.box);
    MW.hydrateWildcardImgs?.(modal.box);
    const first = modal.box.querySelector('input, textarea, button.primary');
    if (first) setTimeout(() => {
      // 弹出动画期间可能已点进其他栏，或打开了下一张表单；不能再抢走输入焦点。
      if (modal.root.classList.contains('open') && modal.box.contains(first)
          && !modal.box.contains(document.activeElement)) first.focus();
    }, 60);
    return modal.box;
  }

  let closingModal = false;
  function close(force = false) {
    if (!modal.root?.classList.contains('open') || closingModal) return;
    if (state.exportingMovie) return MW.toast('出片中，可用「停止出片」取消','warn');
    if (state.recording) return MW.toast('正在录制，完成后再关闭', 'warn');
    if (!force && modal.beforeClose) {
      closingModal = true;
      Promise.resolve(modal.beforeClose()).then((ok) => {
        closingModal = false;
        if (ok !== false) close(true);
      }).catch(() => { closingModal = false; });
      return;
    }
    modal.beforeClose = null;
    modal.root.classList.remove('open');
    delete document.body.dataset.modalOpen;
    modal.root.setAttribute('aria-hidden', 'true');
    // 焦点回到打开弹窗之前的位置（键盘用户关掉弹窗后不会「不知道自己在哪」）
    const back = modal.prevFocus;
    modal.prevFocus = null;
    if (back && back !== document.body && document.contains(back) && back.getClientRects().length) back.focus({ preventScroll: true });
    if (modal.onClose) { try { modal.onClose(); } catch (e) {} }
    modal.onClose = null;
  }
  MW.closeModal = close;


  /** 复制文本到剪贴板；统一委托 MW.Shared.copyText（含隐藏 textarea 降级）。 */
  function copyText(text) { return MW.Shared.copyText(text); }

  /** 导出/演出完成回调：四步引导已移除，保留空壳以兼容调用点 */
  function exportDone() {}

  async function applyRgl(newRgl, label = '应用修改') {
    if (!MW.S.doc || newRgl == null || newRgl === MW.S.doc.rgl) return false;
    MW.mark(label);
    MW.applyScript(newRgl);
    MW.emit('doc');
    await MW.compileNow();
    return true;
  }
  MW.applyRgl = applyRgl;

  /* ---------------- 打开工程（摸工坊 .emprojects / 回声工坊 .rgpj 统一入口） ---------------- */
  function openRgpj(initial) {
    const fileName = (s) => (MW.cleanPath ? MW.cleanPath(s) : String(s || '').trim().replace(/^["“](.*)["”]$/, '$1').trim());
    const picked = typeof initial === 'string' ? fileName(initial) : '';
    const cur = MW.S.source || {};
    const def = fileName(picked || cur.path || MW.Atelier?.pref('lastRgpj','') || '');
    const episodes = picked?[]:MW.S.episodes || [];
    open({
      title: '打开工程文件', eyebrow: '回声工坊：M · .emprojects / 回声工坊 · .rgpj', size: 'wide',
      sub: '两种工程都支持，按文件内容自动识别。读取剧本、媒体、角色表与立绘路径；只读原文件。',
      body: `
        <div class="field"><label>工程文件路径（.emprojects / .rgpj）</label>
          <div style="display:flex;gap:8px;align-items:center">
            <input class="input mono" id="rgpjPath" value="${esc(def)}" placeholder="D:/.../工程.emprojects 或 工程.rgpj" spellcheck="false" style="flex:1">
            <button type="button" class="btn small" id="rgpjBrowse">浏览…</button>
          </div></div>
        <div class="form-note">点「浏览…」选择摸工坊工程（.emprojects）或回声工坊工程（.rgpj），也可以直接拖文件进窗口；粘贴路径后按回车查看剧集。</div>
        <div class="section-label">剧集<span class="line"></span></div>
        <div class="pill-row" id="rgpjEps">${episodes.length ? episodes.map((e) => `<button class="pill ${cur.episode === e ? 'active' : ''}" data-ep="${esc(e)}">${esc(e)}</button>`).join('') : '<span class="dim">输入路径后点「读取剧集」</span>'}</div>
        <div class="error-banner dlg-error-inline" id="rgpjErr" hidden></div>
        <div class="section-label">会发生什么<span class="line"></span></div>
        <div class="kv-table"><table>
          <tr><td>识别</td><td>摸工坊工程 .emprojects 与回声工坊工程 .rgpj 都可以直接打开，不再看后缀猜格式</td></tr>
          <tr><td>剧本</td><td>按集读取，保留注释、演出方法、音效与语音时间</td></tr>
          <tr><td>媒体</td><td>保留原参数（位置、缩放、字体、颜色），背景与立绘仍用原文件</td></tr>
          <tr><td>角色</td><td>角色表差分、显示名、语速等列全部保留</td></tr>
          <tr><td>保存</td><td>摸工坊工程打开后保存到 projects 目录下的 .emprojects；回声工坊工程保留原文件，只有确认「写回」才会改原 .rgpj。</td></tr>
        </table></div>`,
      footer: `<button class="btn small ghost" data-close="1">取消</button>
        <div class="right"><button class="btn ghost" id="rgpjList">读取剧集</button>
        <button class="btn primary" id="rgpjOpen">打开工程</button></div>`,
      mount(box) {
        const pathEl = box.querySelector('#rgpjPath');
        const err = box.querySelector('#rgpjErr');
        let seq=0;
        const pathValue=()=>{const path=fileName(pathEl.value);pathEl.value=path;return path;};
        pathEl.oninput=()=>{seq++;err.hidden=true;box.querySelector('#rgpjEps').textContent='读取剧集后可指定打开哪一集';};
        const kindText = (kind) => kind === 'rgpj' ? '回声工坊工程' : '摸工坊工程';
        pathEl.onpaste=()=>{setTimeout(()=>{const cleaned=fileName(pathEl.value);if(cleaned!==pathEl.value)pathEl.value=cleaned;},0);};
        pathEl.onblur=()=>{const cleaned=fileName(pathEl.value);if(cleaned!==pathEl.value)pathEl.value=cleaned;};
        pathEl.onkeydown=e=>{if(e.key==='Enter'&&!e.isComposing){e.preventDefault();box.querySelector('#rgpjList').click();}};
        const list = async (ep) => {
          const path=pathValue();if(!path){pathEl.focus();return MW.toast('请先填写工程文件路径（.emprojects 或 .rgpj）','warn');}
          if (!await confirmDiscard()) return;
          err.hidden = true;
          try {
            const r = await MW.replaceProject(()=>MW.api.rgpjOpen(path,ep||null),{source:true});
            if(!r)return;
            if(r.kind === 'rgpj') MW.Atelier?.save('lastRgpj',r.sourcePath||path);
            else MW.Home?.remember({name:r.name||r.doc.meta.name,title:r.doc.meta.name||r.name,episode:r.episode||'',kind:'local',path:path});
            close();
            const pt = r.portability;
            const healed = pt && pt.autoRelinked > 0
              ? `（已自动找回 ${pt.autoRelinked} 个素材${pt.relinkedByFingerprint > 0 ? `，其中 ${pt.relinkedByFingerprint} 个按内容指纹识别` : ''}）`
              : (pt && pt.missing > 0 ? `（仍有 ${pt.missing} 个素材待定位）` : '');
            MW.toast(`已打开${kindText(r.kind)}「${r.doc.meta.name}」${healed}`, pt && pt.missing > 0 ? 'warn' : 'ok');
          } catch (e) {
            err.hidden = false;
            err.innerHTML = `<svg><use href="#i-warning"/></svg><span>${esc(e.message)}</span>`;
          }
        };
        box.querySelector('#rgpjList').onclick = async () => {
          err.hidden = true;
          try {
            const path=pathValue();if(!path){pathEl.focus();return MW.toast('请先填写工程文件路径（.emprojects 或 .rgpj）','warn');}
            const n=++seq;const r=await MW.api.rgpjOpen(path,null,true);
            if(n!==seq||!pathEl.isConnected||fileName(pathEl.value)!==path)return;
            const found = r.episodes || [];
            box.querySelector('#rgpjEps').innerHTML = found.map((e) => `<button class="pill ${r.episode === e ? 'active' : ''}" data-ep="${esc(e)}">${esc(e)}</button>`).join('');
            bindEps();
            MW.toast(`找到 ${found.length} 集 · ${kindText(r.kind)}`);
          } catch (e) { err.hidden = false; err.innerHTML = `<svg><use href="#i-warning"/></svg><span>${esc(e.message)}</span>`; }
        };
        box.querySelector('#rgpjBrowse')?.addEventListener('click', async () => {
          try {
            const paths = await MW.native.pickFiles('any', false, { title: '选择工程文件（.emprojects / .rgpj）', initialDir: pathValue(), filter: '工程文件 (*.emprojects;*.rgpj)|*.emprojects;*.rgpj|摸工坊工程 (*.emprojects)|*.emprojects|回声工坊工程 (*.rgpj)|*.rgpj|所有文件 (*.*)|*.*' });
            if (paths && paths[0] && pathEl.isConnected) { pathEl.value = fileName(paths[0]); box.querySelector('#rgpjList')?.click(); }
          } catch (e) { MW.toast('未能调用系统选择器：' + (e && e.message ? e.message : e), 'warn'); }
        });
        box.querySelector('#rgpjOpen').onclick = () => list(null);
        function bindEps() {
          box.querySelectorAll('#rgpjEps [data-ep]').forEach((b) => b.onclick = () => list(b.dataset.ep));
        }
        bindEps();
        if(picked)box.querySelector('#rgpjList').click();
      },
    });
  }



  /* ---------------- 导出 ---------------- */
  /* ---------------- 右键菜单 / 命令面板 / 引导 ---------------- */
  /* ---------------- 功能模块装配（features/dialogs/*.js 需在 dialogs.js 之前加载） ---------------- */
  const dialogFeatures = (MW.Features && MW.Features.Dialogs) || {};
  const exportIO = dialogFeatures.createExportIO({ MW, state, exportDone });
  const fieldClip = dialogFeatures.createFieldClipboard({ MW });
  const settings = dialogFeatures.createSettings({ MW, openConsole: (...a) => openConsole(...a) });
  const aiMcp = dialogFeatures.createAIMcp({ MW, open, close, applyRgl, openSettings: (...a) => openSettings(...a), copyText });
  const documents = dialogFeatures.createDocuments({ MW, open, close });
  const projectExtra = dialogFeatures.createProjectExtra({ MW, open, close, confirmDiscard, openRgpj });
  const historyProblems = dialogFeatures.createHistoryProblems({ MW, open, close, openConsole: (...a) => openConsole(...a) });
  const importDialog = dialogFeatures.createImport({ MW, open, close, openRgpj });
  const { saveExportFiles, exportStampNow, download, recordWebm } = exportIO;
  const { fieldTarget, fieldSelected, copyToClipboard, cutFieldText, pasteFieldText } = fieldClip;
  const openEpisodes = projectExtra.openEpisodes;
  const openNewProject = projectExtra.openNewProject;
  const openTour = projectExtra.openTour;
  const openAbout = projectExtra.openAbout;
  const openWorkshop = projectExtra.openWorkshop;
  const openSuperKey = projectExtra.openSuperKey;
  const openProblems = historyProblems.openProblems;
  const openHistory = historyProblems.openHistory;
  const openImport = importDialog.openImport;
  const openPortrait = documents.openPortrait;
  const openMedia = documents.openMedia;
  const openChars = documents.openChars;
  const openFxPalette = documents.openFxPalette;
  const openAI = aiMcp.openAI;
  const openMCP = aiMcp.openMCP;
  settings.applyReading();

  const { mountMovie } = MW.Features.Dialogs.createMovieExport({
    MW,
    esc,
    state,
    ansi: (...a) => ansi(...a),
    copyText: (...a) => copyText(...a),
    exportDone: (...a) => exportDone(...a),
    logTask: (...a) => logTask(...a),
  });
  const { openExport } = MW.Features.Dialogs.createExportDialog({
    MW,
    exportIO,
    exportStampNow,
    recordWebm,
    saveExportFiles,
    state,
    copyText: (...a) => copyText(...a),
    exportDone: (...a) => exportDone(...a),
    logTask: (...a) => logTask(...a),
    mountMovie: (...a) => mountMovie(...a),
    open: (...a) => open(...a),
  });
  const { logTask, ansi, openConsole, openSettings, resolveSaveConflict, openProject } = MW.Features.Dialogs.createSettingsDialogs({
    MW,
    download,
    esc,
    openEpisodes,
    openNewProject,
    settings,
    state,
    close: (...a) => close(...a),
    copyText: (...a) => copyText(...a),
    open: (...a) => open(...a),
    openRgpj: (...a) => openRgpj(...a),
  });
  const { showContext, installNativeContextMenu, openCmdk, openShortcuts } = MW.Features.Dialogs.createContextCmdk({
    MW,
    copyToClipboard,
    cutFieldText,
    esc,
    fieldSelected,
    fieldTarget,
    openFxPalette,
    openHistory,
    openImport,
    openProblems,
    pasteFieldText,
    open: (...a) => open(...a),
    openConsole: (...a) => openConsole(...a),
    openExport: (...a) => openExport(...a),
    openRgpj: (...a) => openRgpj(...a),
    openSettings: (...a) => openSettings(...a),
    $,
  });
  MW.Dialogs = {
    init, open, close, resolveSaveConflict, openNewProject, openRgpj, openEpisodes, openImport, openExport, openProblems, openHistory,
    openSettings, openPortrait, openMedia, openChars, openFxPalette, openAI, openMCP, openProject,
    openConsole, openCmdk, openShortcuts, openTour, openAbout, openWorkshop, openSuperKey, download, copyText,
    /** 收起新手引导（别的模式要抢用屏幕时用；收过一次就不再自动弹） */
    closeTour: () => { const r = $('#tourRoot'); if (r && r.innerHTML) { r.innerHTML = ''; MW.pref('tourDone', '1'); } },
  };
})();
