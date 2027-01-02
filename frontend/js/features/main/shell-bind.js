/* Layer: feature (main)
 * Responsibility: Main shell DOM setup, middle-button guard, and global shell event bindings (`bindAll`).
 * Depends on: injected ctx from main.js controller.
 * Exposes: MW.Features.Main.createShellBind(ctx) -> { setupShell, bindMiddleButtonGuard, bindAll }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Main = MW.Features.Main || {};

  function createShellBind(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, clamp, fmtTime, historyTarget, a11yToggles, bindTimelineAnchor, bindWindowControls, buildProToolbar,
      clearFocus, onKey, paintRange, scheduleLayout, setDockCollapsed, setInspFold, toggleFocus, toggleView,
      updateChrome, updateSound, updateTransport,
      $, $$,
    } = ctx;

    function setupShell() {
      document.body.dataset.mode = MW.S.mode;
      const v = MW.S.volume;
      const vol = $('#volSlider'); if (vol) { vol.value = Math.round(v * 100); paintRange(vol); }
      // 恢复检查器折叠 / 剧本坞上次高度（不改时间轴 188px，由 CSS 固定）
      const inspCollapsed = false;
      document.body.dataset.focusInsp = inspCollapsed ? '1' : '';
      MW.S.ui.focusInsp = inspCollapsed;
      const inspFold = $('#inspFold');
      if (inspFold) {
        inspFold.setAttribute('aria-pressed', inspCollapsed ? 'true' : 'false');
        inspFold.dataset.tip = inspCollapsed ? '展开检查器 Alt+I' : '折叠检查器 Alt+I';
      }
      st.dockExpandedH = Math.max(112, Math.min(260, Number(localStorage.getItem('mw.dockH') || 144)));
      if (st.dockExpandedH !== 144) { const d = $('#scriptDock'); if (d) d.style.height = st.dockExpandedH + 'px'; }
      updateSound();
      updateChrome();
    }

    /* 鼠标中键（滚轮键）只用来拖动平移，不让系统/内核把它当成「自动滚动」或整页拉到最底。
       捕获阶段拦下默认行为；auxclick 也拦住，避免中键松开时触发浏览器默认动作。 */
    function bindMiddleButtonGuard() {
      window.addEventListener('mousedown', (e) => {
        if (e.button !== 1) return;
        e.preventDefault();
      }, true);
      window.addEventListener('auxclick', (e) => {
        if (e.button !== 1) return;
        e.preventDefault();
        e.stopPropagation();
      }, true);
    }

    function bindAll() {
      bindMiddleButtonGuard();
      // 模式
      $$('#modeSwitch button').forEach((b) => b.onclick = () => MW.setMode(b.dataset.mode));
      // 顶栏
      $('#projectChip').onclick = () => MW.Dialogs.openProject();
      $('#problemsBtn').onclick = () => MW.Dialogs.openProblems();
      $('#historyBtn').onclick = () => MW.Dialogs.openHistory();
      $('#undoBtn').onclick = () => historyTarget().undo();
      $('#redoBtn').onclick = () => historyTarget().redo();
      $('#aiBtn').onclick = () => MW.Dialogs.openAI();
      $('#mcpBtn').onclick = () => MW.Dialogs.openAI();
      $('#settingsBtn').onclick = () => MW.Dialogs.openSettings();
      $('#exportBtn').onclick = () => MW.Dialogs.openExport();
      $('#importBtn').onclick = () => MW.S.ui.libTab==='video' ? $('#libBody [data-upload]')?.click() : MW.Dialogs.openImport();
      $('#workshopBtn').onclick = () => MW.Dialogs.openWorkshop();
      bindWindowControls();

      // 舞台工具
      $('#gridBtn').onclick = () => toggleView('grid');
      $('#safeBtn').onclick = () => toggleView('safe');
      $('#subtitleBtn').onclick = () => toggleView('subtitles');
      $('#fullscreenBtn').onclick = () => toggleFocus();
      $('#fitChip').onclick = () => { MW.setStageZoom(1); };
      $$('[data-hud]').forEach((b) => b.onclick = () => {
        const k = b.dataset.hud;
        if (k === 'zoomIn') MW.setStageZoom((MW.S.view.zoom || 1) * 1.1);
        else if (k === 'zoomOut') MW.setStageZoom((MW.S.view.zoom || 1) / 1.1);
        else if (k === 'grid') toggleView('grid');
        else if (k === 'safe') toggleView('safe');
        else if (k === 'full') toggleFocus();
      });

      // 走带
      $('#playBtn').onclick = () => MW.togglePlay();
      $('#prevBtn').onclick = (e) => {
        if (e.shiftKey) { MW.pause(); MW.seekFrame(MW.S.time - 1); }
        else MW.gotoSeg(-1);
      };
      $('#nextBtn').onclick = (e) => {
        if (e.shiftKey) { MW.pause(); MW.seekFrame(MW.S.time + 1); }
        else MW.gotoSeg(1);
      };
      const promptTimeJump = async () => {
        const fps = MW.S.tl ? MW.S.tl.fps : 30;
        const typed = await MW.native.prompt('输入目标时间（如 01:23.5）或帧号（如 150f 或 150）', fmtTime(MW.S.time, fps), '跳转时间点');
        if (typed == null) return;
        const raw = String(typed).trim();
        if (!raw) return;
        let target = null;
        if (/^\d+(?:\.\d+)?f$/i.test(raw)) target = Number(raw.slice(0, -1));
        else if (/^\d+$/.test(raw)) target = Number(raw);
        else {
          const parts = raw.split(':').map(Number);
          if (parts.every((x) => Number.isFinite(x) && x >= 0)) {
            if (parts.length === 2) target = (parts[0] * 60 + parts[1]) * fps;
            else if (parts.length === 3) target = (parts[0] * 3600 + parts[1] * 60 + parts[2]) * fps;
          }
        }
        if (target == null || !Number.isFinite(target)) return MW.toast('无法识别时间格式，示例：01:23.5 或 150f', 'warn');
        MW.pause();
        MW.seekFrame(Math.max(0, Math.round(target)));
      };
      for (const sel of ['#timeCur', '#frameTag']) {
        const el = $(sel);
        if (!el) continue;
        el.onclick = promptTimeJump;
        el.onkeydown = (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); promptTimeJump(); } };
      }
      $('#loopBtn').onclick = () => { MW.S.loop = !MW.S.loop; MW.pref('loop', MW.S.loop ? '1' : '0'); updateTransport(); };
      const speeds = [0.5, 1, 1.5, 2, 2.5, 3];
      $('#speedChip').title = '播放速度：0.5× → 1× → 1.5× → 2× → 2.5× → 3×（Shift+点击倒切，右键直选）';
      $('#speedChip').onclick = (e) => {
        const i = speeds.indexOf(MW.S.speed);
        const step = e.shiftKey ? -1 : 1;
        MW.S.speed = speeds[(i + step + speeds.length) % speeds.length];
        updateTransport();
      };
      $('#speedChip').oncontextmenu = (e) => {
        e.preventDefault(); e.stopPropagation();
        MW.showContext?.(e.clientX, e.clientY, [
          ...speeds.map((sp) => ({
            label: `${Math.abs(MW.S.speed - sp) < 1e-4 ? '✓ ' : '　 '}${sp.toFixed(1)}×`,
            icon: sp === 1 ? 'refresh' : 'play',
            action: () => { MW.S.speed = sp; updateTransport(); },
          })),
          { sep: true },
          { label: '重置为 1.0×', icon: 'refresh', action: () => { MW.S.speed = 1; updateTransport(); } },
        ]);
      };
      $$('#qualitySeg button').forEach((b) => b.onclick = () => {
        $$('#qualitySeg button').forEach((x) => {
          const on = x === b;
          x.classList.toggle('active', on);
          x.setAttribute('aria-pressed', String(on));
        });
        MW.S.view.quality = b.dataset.q;
        MW.Stage.invalidate();
        MW.Stage.draw?.(MW.S.time);
      });
      $('#soundBtn').onclick = () => {
        MW.S.sound = !MW.S.sound;
        localStorage.setItem('mw.sound', MW.S.sound ? '1' : '0');
        if (MW.S.sound) { MW.Sound.unlock(); MW.Sound.setVolume(MW.S.volume); MW.Sound.restart(); }
        else MW.Sound.setPlaying(false);
        updateSound();
        MW.toast(MW.S.sound ? '声音已打开（真实 BGM / 语音 / 音效）' : '声音已静音', 'ok', 1600);
      };
      $('#volSlider').oninput = (e) => {
        MW.S.volume = Number(e.target.value) / 100;
        MW.Sound.setVolume(MW.S.volume);
        MW.pref('volume', MW.S.volume);
        const pct = Math.round(MW.S.volume * 100) + '%';
        e.target.title = '音量 ' + pct;
        e.target.setAttribute('aria-valuetext', pct);
        if (MW.S.volume > 0 && !MW.S.sound) {
          MW.S.sound = true;
          localStorage.setItem('mw.sound', '1');
          MW.Sound.unlock();
          MW.Sound.restart();
        }
        updateSound();
        paintRange(e.target);
      };
      $('#shotBtn').onclick = () => MW.Stage.screenshot();

      // 时间轴模式与吸附
      $$('#tlModeSeg button').forEach((b) => b.onclick = () => {
        MW.S.ui.timelineMode = b.dataset.tl;
        $$('#tlModeSeg button').forEach((x) => {
          const on = x === b;
          x.classList.toggle('active', on);
          x.setAttribute('aria-pressed', String(on));
        });
        MW.Timeline.render();
      });
      $('#snapBtn').onclick = () => {
        MW.S.ui.snap = !MW.S.ui.snap;
        const sb = $('#snapBtn');
        sb.classList.toggle('active', MW.S.ui.snap);
        sb.setAttribute('aria-pressed', String(MW.S.ui.snap));
        MW.pref('snap', MW.S.ui.snap ? 'on' : 'off');
        MW.emit('snap');
        MW.Timeline?.toolRail?.sync?.();
      };
      const rippleBtn = $('#rippleBtn');
      if (rippleBtn) {
        rippleBtn.title = rippleBtn.dataset.tip = '波纹删除选中的主轨大节（Shift+Delete）';
        rippleBtn.setAttribute('aria-label',rippleBtn.title);
        rippleBtn.onclick = () => MW.Timeline.rippleDelete();
      }
      $('#snapBtn').classList.toggle('active', MW.S.ui.snap);

      // 编译失败时点「编译失败」直接进问题清单（只绑一次）
      const compileStateEl = $('#compileState');
      if (compileStateEl) compileStateEl.addEventListener('click', () => {
        if (MW.S.ui.compileError || (MW.S.diags.errors || []).length) {
          try { MW.Dialogs.openProblems(); } catch (e) {}
        }
      });

      // 剧本坞拖高：112–260px，松手写回 mw.dockH；focus-script 下禁用；时间轴高度由 CSS 固定不受影响
      const res = $('#dockResizer'), dock = $('#scriptDock');
      res.addEventListener('pointerdown', (e) => {
        if (st.dockCollapsed || document.body.dataset.focus === 'script') return;
        e.preventDefault();
        const startY = e.clientY, startH = dock.getBoundingClientRect().height;
        res.setPointerCapture(e.pointerId);
        const move = (ev) => {
          const h = clamp(startH + (startY - ev.clientY), 112, 260);
          dock.style.height = h + 'px';
          MW.S.ui.dockH = h;
          scheduleLayout();
        };
        const up = () => {
          res.releasePointerCapture(e.pointerId);
          window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up);
          st.dockExpandedH = Math.round(dock.getBoundingClientRect().height);
          try { localStorage.setItem('mw.dockH', String(st.dockExpandedH)); } catch (err) {}
          scheduleLayout();
        };
        window.addEventListener('pointermove', move); window.addEventListener('pointerup', up);
      });
      $('#dockToggle').addEventListener('click', () => setDockCollapsed(!st.dockCollapsed));
      const inspFoldBtn = $('#inspFold');
      if (inspFoldBtn) inspFoldBtn.addEventListener('click', () => setInspFold(document.body.dataset.focusInsp !== '1'));

      // focus-script 下时间轴收成 34px 头部；点击头部临时展开（tl-peek），再点收起。
      // 只在剧本焦点态生效，其它状态点击 .tl-head 不拦截。
      const tlHead = $('.tl-head');
      if (tlHead) tlHead.addEventListener('click', () => {
        if (document.body.dataset.focus !== 'script') return;
        document.body.classList.toggle('tl-peek');
        scheduleLayout();
      });

      buildProToolbar();
      bindTimelineAnchor();

      // 切工程 / 开模态自动清除焦点态
      MW.on('doc', () => {
        const name = (MW.S.doc && MW.S.doc.meta && MW.S.doc.meta.name) || '';
        if (st.lastProjectName && name && name !== st.lastProjectName) clearFocus();
        st.lastProjectName = name;
        if (document.body.dataset.focusInsp === '1') document.body.dataset.inspHint = '1';
      });
      const origLoad = MW.loadProject;
      MW.loadProject = async (...args) => { clearFocus(); return origLoad.apply(MW, args); };
      const modalRoot = $('#modalRoot');
      if (modalRoot && window.MutationObserver) {
        new MutationObserver(() => { if (modalRoot.classList.contains('open')) clearFocus(); })
          .observe(modalRoot, { attributes: true, attributeFilter: ['class', 'aria-hidden'] });
      }
      window.addEventListener('resize', () => { scheduleLayout(); });

      // 快捷键
      document.addEventListener('keydown', onKey);
      // 开关是用 div 画的：补上键盘可达性（见 a11yToggles）。业务 JS 随时重绘，所以盯着 DOM 变化
      new MutationObserver(records=>{
        // 播放头、时间码和帧率每帧变化，不为文本节点或普通 class 重新扫描全站。
        for(const m of records){
          if(m.type==='attributes'){
            if(m.target.classList.contains('toggle')){a11yToggles();return;}
          }else for(const el of m.addedNodes){
            if(el.nodeType===1&&(el.classList.contains('toggle')||el.querySelector('.toggle'))){a11yToggles();return;}
          }
        }
      }).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['class'] });
      a11yToggles();
      // 播放事件
      MW.on('playing', () => { if(MW.S.playing)st.lastLine=-1;updateTransport(); MW.Sound.setPlaying(MW.S.playing); });
      MW.on('compiled', () => { updateChrome(); MW.autosave(); });
      MW.on('compile-state', () => { if(MW.S.ui.compileError)updateChrome(); });
      MW.on('preview-ready', () => {
        const {S,Stage}=MW;
        // 暂停编辑不必再等一个屏幕刷新周期。每个周期最多提前提交一次，连发仍由主循环合帧。
        if(st.editPresented||document.hidden||S.playing||S.ui.compileBusy||!Stage.dirty||MW.Composer?.active
            ||(S.mode!=='pro'&&S.mode!=='avg'))return;
        st.editPresented=true;Stage.clearDirty();Stage.draw(S.time);
      });
      MW.on('selection', () => {
        updateChrome();
        // 检查器收起态的提示圆点：有选中行时亮起（与 CSS data-insp-sel=1 样式位联动）
        document.body.dataset.inspSel = MW.S.selection && MW.S.selection.line ? '1' : '';
      });
      MW.on('history', () => updateChrome());
      MW.on('save-state', () => updateChrome());
      MW.on('meta', () => { const pn = $('#projectName'); if (pn) { pn.textContent = MW.S.doc.meta.name; pn.title = MW.S.doc.meta.name; } document.title = (new URLSearchParams(location.search).get('desktop') === '1' ? 'TRPG-Replay-Generator-M · ' : '') + MW.S.doc.meta.name + ' · 回声工坊：M'; });
      let allowUnload = false;
      window.addEventListener('beforeunload', (e) => {
        if (allowUnload) return;
        const dirty = MW.hasUnsavedDocChanges ? MW.hasUnsavedDocChanges() : !!(MW.S.ui.dirty || MW.Composer?.unsaved);
        if (dirty || MW.BattleWorkspace.unsaved) { e.preventDefault(); e.returnValue = ''; }
      });
      window.__mwAllowUnload = (v) => { allowUnload = !!v; };
    }


    return { setupShell, bindMiddleButtonGuard, bindAll };
  }

  MW.Features.Main.createShellBind = createShellBind;
})();
