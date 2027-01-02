/* Layer: feature (perf)
 * Responsibility: Perf stage demo mode, enter/exit lifecycle, DOM layout build, trial strip, tick/click/restore/key handlers.
 * Depends on: injected ctx from perf-stage.js controller.
 * Exposes: MW.Features.Perf.createPerfShell(ctx) -> { setDemo, enter, exit, build, renderTrialStrip, renderAll, onTick, onClick, toggleRestore, handleKey }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Perf = MW.Features.Perf || {};

  function createPerfShell(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, DEMO, GROUPS, NO_TRIAL, P, S, Trial, View,
      byId, clamp, fmtTime, paint, savePref, bindMiniTimeline, computeAnchor, computeLoop,
      copyText, cur, encodeItems, endGesture, ensureCatalog, importDialog, lastEffect, loadNear,
      onParam, onRaw, pick, playFromStart, removeLines, renderLib, renderMiniTimeline, renderParams,
      renderView, saveItem, setParam, setRestore, showCode, startEdit, stepAnchor, trackEdit,
      trialItemsHTML, updateMiniPlayhead, updatePlayBtn,
      $,
    } = ctx;

    async function setDemo(on) {
      if (on) {
        if (st.savedReal) return;
        if (!st.sampleDoc) { try { st.sampleDoc = (await MW.api.sample()).doc; } catch (e) { return MW.toast('拿不到示例工程：' + e.message, 'err'); } }
        if(!st.active || S.mode!=='stage')return;
        st.savedReal = { doc: S.doc, time: S.time, sel: S.selection.line, undo: S.undo, redo: S.redo, dirty: S.ui.dirty };
        // 示例里做的改动都是一次性的：撤销栈清空，免得在示例里按撤销把真工程的内容翻出来
        S.doc = { ...MW.clone(st.sampleDoc), rgl: DEMO.join('\n') };
        S.undo = []; S.redo = []; S.ui.previewDoc = true; S.ui.dirty = false;
        P.trial = []; P.edit = null; P.sel = -1; P.anchor = 2;
      } else {
        const r = st.savedReal;
        if (!r) return;
        st.savedReal = null;
        P.trial = []; P.edit = null; P.sel = -1;
        S.doc = r.doc; S.time = r.time; S.selection.line = r.sel; S.undo = r.undo; S.redo = r.redo; S.ui.dirty = r.dirty; S.ui.previewDoc = false;
        P.anchor = computeAnchor();
      }
      P.demo = on; savePref('demo', on ? '1' : '0');
      await MW.compileNow();
      computeLoop();
      const stmt = MW.stmtOfLine(P.anchor);
      if (on && st.active && st.savedReal) { MW.seekFrame(stmt ? stmt.start : 0, { select: false }); S.selection.line = P.anchor; }
      await loadNear();
      if (st.active) renderAll();
      MW.emit('history');
    }

    /* ---------------- 进出模式 ---------------- */
    async function enter() {
      st.active = true;
      document.body.dataset.perfQuick = '1';
      // 新手引导是模态的：挡在效果库上什么也点不了，进演出台先收起
      try { if (MW.Dialogs && MW.Dialogs.closeTour && document.getElementById('tourRoot') && document.getElementById('tourRoot').innerHTML) MW.Dialogs.closeTour(); } catch (e) {}
      build();
      try { await ensureCatalog(); } catch (e) { MW.toast('读不到效果目录：' + e.message, 'err'); return; }
      if (!st.active || S.mode !== 'stage') return;
      if (!GROUPS.includes(P.group)) P.group = 'cmd';
      MW.api.perfVideos().then((r) => { P.videos = r.videos || []; }).catch(() => {});
      Trial.relink(P.trial);
      if (!P.trial.some((t, i) => i === P.sel)) P.sel = P.trial.findIndex((t) => t.id);
      if (st.savedReal) await setDemo(true);
      else {
        P.anchor = computeAnchor();
        if (!P.anchor) P.anchor=1; P.demo=false;
      }
      computeLoop();
      await loadNear();
      renderAll();
    }
    function exit() {
      delete document.body.dataset.perfQuick;
      if (!st.active) return;
      st.active = false;
      // 离开即保留，返回时不能误删其它模式已经采用的演出。
      P.trial = []; P.edit = null; P.sel = -1;
      st.gesture = false;
      View.stop();
      if (st.savedReal) setDemo(false);
    }
    function build() {
      if (st.built) return;
      const root = $('#perfStudio');
      if (!root) return;
      st.built = true;
      st.libEl = $('#perfLib'); st.viewEl = $('#perfView'); st.paramEl = $('#perfParams'); st.miniEl = $('#perfMini');
      root.addEventListener('click', onClick);
      bindMiniTimeline();
      st.paramEl.addEventListener('input', (e) => onParam(e, true));
      st.paramEl.addEventListener('change', async e=>{
        if(e.target.id==='pfRaw')return trackEdit(onRaw());
        if(e.target.id!=='pfPng')return onParam(e,false);
        const file=e.target.files[0], item=cur();if(!file)return;
        try {
          if(!/\.png$/i.test(file.name) || file.size>4194304)throw Error('请选择 4 MB 以内的 PNG 图片');
          const img=await createImageBitmap(file);const size=Math.max(img.width,img.height);img.close();
          if(size>4096)throw Error('请使用长边不超过 4096 像素的贴图');
          const r=await fetch('/api/perf/upload-texture?name='+encodeURIComponent(file.name),{method:'POST',headers:{'X-MW-Video':'1'},body:file});
          const data=await r.json();if(!data.ok)throw Error(data.error?.message||'导入失败');
          if(st.active && cur()===item){await setParam('tex',data.path,false);renderParams();}
        } catch(err) {MW.toast(err.message,'warn')}
      });
      st.paramEl.addEventListener('focusout', (e) => { if (['text', 'number'].includes(e.target.type) && e.target.dataset.pfK) endGesture(); });
      st.paramEl.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && e.target.id === 'pfRaw') { e.preventDefault(); trackEdit(onRaw()); }
        // 开关用键盘也能切：空格 / 回车落在开关上时归开关，不触发播放
        if ((e.key === ' ' || e.key === 'Enter') && e.target.closest('[data-pf-overlay]')) { e.preventDefault(); e.stopPropagation(); P.overlay = !P.overlay; savePref('overlay', P.overlay ? '1' : '0'); renderParams(); }
        if ((e.key === ' ' || e.key === 'Enter') && e.target.closest('[data-pf-restore]')) { e.preventDefault(); e.stopPropagation(); toggleRestore(); }
      });
      MW.on('command-language', renderAll);
      MW.on('tick', onTick);
      MW.on('playing', () => { if (st.active) updatePlayBtn(); });
      MW.on('compiled', () => {
        if (!st.active) return;
        Trial.relink(P.trial);
        computeLoop();
        renderMiniTimeline();
        loadNear().then(() => { if (st.active) { renderTrialStrip(); if (!cur()) renderParams(); } });
      });
    }
    function renderTrialStrip() {
      if (!st.active) return;
      const main = $('.pf-trialbar.pf-main', st.viewEl);
      if (main) main.innerHTML = P.trial.length ? trialItemsHTML() : NO_TRIAL;
      const side = $('.pf-trialbar.pf-side', st.paramEl);
      if (side) { if (P.trial.length) side.innerHTML = trialItemsHTML(); else side.remove(); }
      st.paramEl.querySelectorAll('[data-pf-sel]').forEach((b) => { const on = Number(b.dataset.pfSel) === P.sel && !P.edit; if (b.classList.contains('active') !== on) b.classList.toggle('active', on); });
      renderMiniTimeline();
    }
    function renderAll() { if (st.active) { renderLib(); renderView(); renderParams(); renderMiniTimeline(); } }

    function onTick() {
      if (!st.active) return;
      // 循环：播到这一段末尾就回到开头
      if (S.playing && P.loop && st.loopB > st.loopA + 2 && S.time >= st.loopB) { MW.seekFrame(st.loopA, { select: false }); return; }
      const t = $('#pfTime', st.viewEl), scrub = $('#pfScrub', st.viewEl);
      if (t) t.textContent = fmtTime(S.time, (S.tl && S.tl.fps) || 30);
      if (scrub && st.loopB > st.loopA && document.activeElement !== scrub) { scrub.value = clamp((S.time - st.loopA) / (st.loopB - st.loopA) * 1000, 0, 1000); paint(scrub); }
      updateMiniPlayhead();
    }

    async function onClick(e) {
      if (st.pending) await st.pending;
      if (!st.active) return;
      const pickBtn = e.target.closest('[data-pf-pick]');
      if (pickBtn) { const [kind, id] = pickBtn.dataset.pfPick.split(/:(.+)/); await pick(kind, id); return; }
      const lt = e.target.closest('[data-pf-libtab]');
      if (lt) { P.libTab = ['effects', 'presets', 'commands'].includes(lt.dataset.pfLibtab) ? lt.dataset.pfLibtab : 'effects'; P.q = ''; savePref('libTab', P.libTab); renderLib(); return; }
      const g = e.target.closest('[data-pf-group]');
      if (g) { P.libTab = 'effects'; P.group = g.dataset.pfGroup; P.q = ''; savePref('libTab', P.libTab); savePref('group', P.group); renderLib(); return; }
      const sel = e.target.closest('[data-pf-sel]');
      if (sel) {
        P.sel = Number(sel.dataset.pfSel); P.edit = null; st.gesture = false;
        renderParams(); renderTrialStrip();
        const stmt = MW.stmtOfLine((cur() || {}).line);
        if (stmt) { MW.pause(); MW.seekFrame(Math.max(stmt.start - 6, 0), { select: false }); }
        return;
      }
      const nearBtn = e.target.closest('[data-pf-near]');
      if (nearBtn) { startEdit(Number(nearBtn.dataset.pfNear)); return; }
      const del = e.target.closest('[data-pf-near-del]');
      if (del) { await removeLines([Number(del.dataset.pfNearDel)], '删除演出', true); return; }
      const item = (sel2) => st.CAT && st.CAT.items.find((i) => i.id === sel2);
      const tune = e.target.closest('[data-pf-tune]');
      if (tune) { const it = item(tune.dataset.pfTune); if (it) { P.stack = false; savePref('stack', false); await pick('preset', it.id); } return; }
      const use = e.target.closest('[data-pf-use]');
      if (use) { const it = item(use.dataset.pfUse); if (it) await pick(it.kind === 'command' ? 'command' : 'preset', it.id); return; }
      const share = e.target.closest('[data-pf-share]');
      if (share) {
        const it = item(share.dataset.pfShare);
        if (it) showCode('分享码', `「${it.name}」· 发给别人，对方点「导入分享码」就能用`, encodeItems([it]), '这是一段普通的文字，只包含这条预设或指令的内容。');
        return;
      }
      const rm = e.target.closest('[data-pf-del]');
      if (rm) {
        const it = item(rm.dataset.pfDel);
        if (it && it.builtIn) { MW.toast('内置预设不能删除', 'warn', 1800); return; }
        if (it && await MW.native.confirm(`删除「${it.name}」？`)) {
          try { const r = await MW.api.perfDelete(it.id); st.CAT.items = (r.items || []).filter(i=>i.kind!=='template'); renderLib(); } catch (err) { MW.toast('删除失败：' + err.message, 'err'); }
        }
        return;
      }
      const ovl = e.target.closest('[data-pf-overlay]');
      if (ovl) { P.overlay = !P.overlay; savePref('overlay', P.overlay ? '1' : '0'); renderParams(); return; }
      const rst = e.target.closest('[data-pf-restore]');
      if (rst) { await toggleRestore(); return; }
      const place = e.target.closest('[data-pf-place]');
      if (place) { P.place = place.dataset.pfPlace; savePref('place', P.place); renderParams(); return; }
      const simple = e.target.closest('[data-pf-simple]');
      if (simple) { P.simple = simple.dataset.pfSimple === '1'; savePref('simple', P.simple ? '1' : '0'); renderParams(); return; }
      const demo = e.target.closest('[data-pf-demo]');
      if (demo) { await setDemo(demo.dataset.pfDemo === '1'); return; }
      const act = e.target.closest('[data-pf-act]');
      if (!act) return;
      switch (act.dataset.pfAct) {
        case 'anchor-prev': stepAnchor(-1); break;
        case 'anchor-next': stepAnchor(1); break;
        case 'replay': playFromStart(); break;
        case 'stack': P.stack = !P.stack; savePref('stack', P.stack ? '1' : '0'); updatePlayBtn(); if (cur()) renderParams(); break;
        case 'trial-undo': { const last = lastEffect(); await removeLines(last ? [last.line] : [], '演出台：撤销上一条', true); break; }
        case 'trial-clear': await removeLines(P.trial.map((t) => t.line), '演出台：清空试用', false); break;
        case 'trial-keep': { const n = P.trial.length; P.trial = []; P.sel = -1; computeLoop(); await loadNear(); renderAll(); MW.toast(`已保留 ${n} 条演出指令`, 'ok'); break; }
        case 'edit-done': P.edit = null; renderParams(); renderTrialStrip(); break;
        case 'edit-del': { const line = P.edit && P.edit.line; if (line) { P.edit = null; await removeLines([line], '删除演出', true); } break; }
        case 'compose': MW.Composer.enter();break;
        case 'save-preset': await saveItem('preset'); break;
        case 'to-container': {
          const c = cur();
          const def = c && c.id ? byId.get(c.id) : null;
          if (def && MW.Composer?.openPresetContainer) {
            await MW.Composer.openPresetContainer({ id: def.id, name: c.name || def.name, def, params: c.params || {} });
          }
          break;
        }
        case 'save-command': await saveItem('command'); break;
        case 'copy-lines': { const c = cur(); if (c) copyText(MW.CommandZh.showScript(P.trial.includes(c) ? P.trial.slice().sort((x, y) => x.line - y.line).map((t) => t.text).join('\n') : c.text)); break; }
        case 'import': importDialog(); break;
        case 'export-all': {
          const shareItems = st.CAT.items.filter((i) => !i.builtIn);
          if (shareItems.length) showCode('我的分享码', `一共 ${shareItems.length} 条预设和指令`, encodeItems(shareItems), '发给别人，对方点「导入分享码」就能全部拿到。');
          break;
        }
      }
    }

    /** 参数面板里的「结尾还原」开关：管正在试用的这一条，同时作为之后新加演出的默认 */
    async function toggleRestore() {
      const c = cur();
      if (!c || c.restore || !c.id) return;
      const on = !(c.restores && c.restores.length);
      if (!(await setRestore(c, on))) { if (st.active) renderParams(); return; }
      P.restore = on; savePref('restore', on ? '1' : '0');
      if (!st.active) return;
      renderParams(); renderTrialStrip();
      if (on) playFromStart();
    }

    /** 演出台里的快捷键：返回 true 表示已经处理 */
    function handleKey(e) {
      if (!st.active) return false;
      const tag = (e.target.tagName || '').toLowerCase();
      if (['input', 'textarea', 'select'].includes(tag) || e.target.isContentEditable) return false;
      if (e.key === 'Delete' || e.key === 'Backspace') {
        const last = lastEffect();
        if (!last) return false;
        e.preventDefault(); removeLines([last.line], '演出台：撤销上一条', true);
        return true;
      }
      if (e.key === '[') { e.preventDefault(); stepAnchor(-1); return true; }
      if (e.key === ']') { e.preventDefault(); stepAnchor(1); return true; }
      if (e.key === 'r' || e.key === 'R') { e.preventDefault(); playFromStart(); return true; }
      return false;
    }


    return { setDemo, enter, exit, build, renderTrialStrip, renderAll, onTick, onClick, toggleRestore, handleKey };
  }

  MW.Features.Perf.createPerfShell = createPerfShell;
})();
