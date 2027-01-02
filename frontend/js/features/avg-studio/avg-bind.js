/* Layer: feature (avgstudio)
 * Responsibility: AVG workspace DOM event bindings (`bind`).
 * Depends on: injected ctx from avg-studio.js controller.
 * Exposes: MW.Features.AvgStudio.createAvgBind(ctx) -> { bind }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.AvgStudio = MW.Features.AvgStudio || {};

  function createAvgBind(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, A, S, applyProp, closeTab, copyProps, duplicateSelected, events,
      followLine, moveBlock, newFragment, openInsertMenu, openTab, paintPreviewCaption, pasteProps, renderSoon, rebuildSoon,
      renderTree, selectBlock, setDebug, setLayout, setPerf, setView, showHelp, treeMenu,
      writeRaw, writeText, blockByLine, blockMenu, blockOf, buildModel, followPlayback, fragmentOf,
      gapContextInfo, locateHit, openGapMenu, playSelected, renderInspector, renderTabs, startTextEditAvg, togglePreviewPlayback,
      $, $$,
    } = ctx;

    function bind() {
      st.treeEl.addEventListener('click', (e) => {
        const act = e.target.closest('[data-avg-act]');
        if(act?.dataset.avgAct==='new-fr') return newFragment(A.chapterId || st.chapters[0]?.id);
        if (act && act.dataset.avgAct === 'debug-stop') { setDebug(false); return; }
        const fold = e.target.closest('[data-avg-act="tree-fold"]');
        if (fold) { st.treeCollapsed = !st.treeCollapsed; try { localStorage.setItem('mw.avgTreeCollapsed', st.treeCollapsed ? '1' : '0'); } catch (err) {} renderTree(); return; }
        if (e.target.closest('[data-avg-act="help"]')) { showHelp(); return; }
        if (e.target.closest('[data-avg-act="search-clear"]')) { st.searchText = ''; renderTabs();renderTree(); return; }
        if (e.target.closest('[data-avg-act="insert"]')) { const r = st.treeEl.getBoundingClientRect(); openInsertMenu(r.left + 12, r.top + 90); return; }
        if (e.target.closest('[data-avg-act="new-chapter"]')) {
          const at = (S.doc.rgl || '').split('\n').length;
          MW.insertLine(at, '#s 新剧本', '新建剧本').then(() => { buildModel();const ch=st.chapters.at(-1);openTab('chapter',ch.id,ch.title); MW.toast('已新建剧本，可在检查器里改名', 'ok', 1600); });
          return;
        }
        if (e.target.closest('[data-avg-act="stage"]')) {
          const line = (A.selected[0] && blockOf(A.selected[0]) || {}).line || S.selection.line;
          if (MW.Perf && MW.Perf.openAt) MW.Perf.openAt(line); else MW.toast('演出台还没装好', 'warn');
          return;
        }
        const x = e.target.closest('[data-close]');
        if (x) { closeTab(x.dataset.close); return; }
        const fr = e.target.closest('[data-fr]');
        if (fr) { st.searchText=''; openTab('fragment', fr.dataset.fr, fragmentOf(fr.dataset.fr).title); return; }
        const sc = e.target.closest('[data-script]');
        if (sc) {
          const name = sc.dataset.script;
          const epName = (MW.currentEpisode && MW.currentEpisode()) || (S.source && S.source.episode) || (S.localBundle && S.localBundle.episode) || (S.doc && S.doc.meta && S.doc.meta.name) || '当前剧本';
          if (name === epName) {
            if (e.target.closest('.avg-caret')) {
              st.treeCollapsed = !st.treeCollapsed;
              try { localStorage.setItem('mw.avgTreeCollapsed', st.treeCollapsed ? '1' : '0'); } catch (_) {}
              renderTree();
              return;
            }
            if (st.treeCollapsed) {
              st.treeCollapsed = false;
              try { localStorage.setItem('mw.avgTreeCollapsed', '0'); } catch (_) {}
            }
            const ch = st.chapters[0];
            if (ch) openTab('chapter', ch.id, ch.title);
            else renderTree();
          } else if (window.MWEcho && window.MWEcho.openScript) {
            st.treeCollapsed = false;
            try { localStorage.setItem('mw.avgTreeCollapsed', '0'); } catch (_) {}
            S.ui.pendingScriptReveal = name;
            // 立即给被点行一个选中反馈；切换完成后 replaceProject -> setMode 已执行一次 AVG.enter，这里不再重复 enter（取消切换也不应重置当前选择）
            document.querySelectorAll('#avgStudio [data-script].selected').forEach((el) => el.classList.remove('selected'));
            sc.classList.add('selected');
            Promise.resolve(window.MWEcho.openScript(name));
          } else {
            MW.toast('请在普通模式里切换到该剧本', 'warn');
          }
          return;
        }
        const ch = e.target.closest('[data-ch]');
        if (ch) {
          if (e.shiftKey || e.ctrlKey || e.metaKey) { ch.classList.toggle('selected'); return; }
          openTab('chapter', ch.dataset.ch, ch.querySelector('b') ? ch.querySelector('b').textContent : ch.textContent.trim());
        }
      });
      st.treeEl.addEventListener('contextmenu', (e) => {
        const el = e.target.closest('[data-ch],[data-fr]'); if (!el) return;
        e.preventDefault(); treeMenu(e.clientX, e.clientY, el.dataset.fr || el.dataset.ch);
      });
      st.treeEl.addEventListener('keydown', (e) => {
        if (e.key !== 'Enter') return;
        const fr = e.target.closest('[data-fr]'); const ch = e.target.closest('[data-ch]'); const sc = e.target.closest('[data-script]');
        if (fr) openTab('fragment', fr.dataset.fr, fr.textContent.trim());
        else if (sc) sc.click();
        else if (ch) openTab('chapter', ch.dataset.ch, ch.textContent.trim());
      });

      st.blocksEl.addEventListener('wheel',()=>{st.revealBlock=false;},{passive:true});
      st.blocksEl.addEventListener('pointerdown', (e) => {
        const blk = e.target.closest('[data-blk]'); if (!blk) return;
        const id = blk.dataset.blk, now = Date.now();
        // 双击的第二次按下沿用第一次按下前的选中态：双击未选中卡=进入编辑，双击已选中卡=取消选中。
        if (st.lastSelectWasSelected && st.lastSelectWasSelected.id === id && now - st.lastSelectWasSelected.at < 450) {
          st.lastSelectWasSelected.at = now;
        } else {
          st.lastSelectWasSelected = { id, selected: A.selected.includes(id), at: now };
        }
      });
      st.blocksEl.addEventListener('click', (e) => {
        if(e.target.id==='avgDebugMirror')return MW.togglePlay();
        if(e.target.closest('#avgFollowBtn'))return MW.FollowPlay?.toggle();
        const cardAct = e.target.closest('[data-avg-card-act]');
        if (cardAct) {
          e.preventDefault(); e.stopPropagation();
          if (A.debug) return;
          const blk = cardAct.closest('[data-blk]');
          const b = blk && blockByLine(Number(blk.dataset.line));
          if (!b) return;
          if (!A.selected.includes(b.id)) {
            A.selected = [b.id]; A.anchor = A.preview.blockId = b.id;
            if (!st.searchText) followLine(b);
            MW.selectLine(b.line, { seek: false });
            renderSoon();
          }
          const kind = cardAct.dataset.avgCardAct;
          if (kind === 'up') moveBlock(-1);
          else if (kind === 'down') moveBlock(1);
          else { const r = cardAct.getBoundingClientRect(); blockMenu(r.left, r.bottom || r.top); }
          return;
        }
        const act = e.target.closest('[data-avg-act]');
        if (act) {
          const k = act.dataset.avgAct;
          if (k === 'insert') { const r = act.getBoundingClientRect(); openInsertMenu(r.left, r.bottom + 4); }
          else if (k === 'preview') togglePreviewPlayback();
          else if (k === 'debug') setDebug(!A.debug);
          else if (k === 'debug-stop') setDebug(false);
          else if (k === 'layout') setLayout(A.layout === 'advanced' ? 'basic' : 'advanced');
          else if (k === 'help') showHelp();
          else if (k === 'perf') setPerf(true);
          else if (k === 'perf-exit') setPerf(false);
          else if (k === 'duplicate') duplicateSelected();
          else if (k === 'copy-prop') copyProps();
          else if (k === 'paste-prop') pasteProps();
          else if (k === 'play-selected') playSelected();
          else if (k === 'cont-exit') { st.continuous = null; MW.toast('已退出连续对话'); renderSoon(); }
          else if (k === 'search-clear') { st.searchText = ''; renderTabs(); renderTree(); }
          return;
        }
        const view = e.target.closest('[data-view]');
        if (view) { setView(view.dataset.view); return; }
        const tab = e.target.closest('[data-open]');
        if (tab) { const t = A.openTabs.find((x) => x.id === tab.dataset.open); if (t) openTab(t.kind, t.id, t.title); return; }
        const close=e.target.closest('[data-close]'); if(close){closeTab(close.dataset.close);return;}
        const blk = e.target.closest('[data-blk]');
        if (e.target.closest('.bt-ln')) return;
        if (blk && !e.target.matches('input,textarea,button,summary,pre')) selectBlock(blk.dataset.blk, { add: e.ctrlKey || e.metaKey, range: e.shiftKey });
      });
      st.blocksEl.addEventListener('focusin',e=>{
        const line=Number(e.target.dataset.edit||e.target.dataset.editRaw||e.target.dataset.avgRaw);if(!line)return;
        const b=blockByLine(line);if(!b)return;
        A.selected=[b.id];A.anchor=A.preview.blockId=b.id;
        if(S.selection.line!==line)MW.selectLine(line);
        $$('[data-blk]',st.blocksEl).forEach(el=>el.classList.toggle('selected',el.dataset.blk===b.id));renderInspector();
      });
      st.blocksEl.addEventListener('focusout',e=>{if(e.target.dataset.edit||e.target.dataset.editRaw||e.target.dataset.avgRaw) rebuildSoon()});
      function editDialogue(e) {
        if (e.isComposing) return;
        const rawEl = e.target.closest('[data-edit-raw]');
        if (rawEl) {
          if (A.debug) return;
          const line = Number(rawEl.dataset.editRaw);
          const b = blockByLine(line); if (!b) return;
          if (rawEl.value !== MW.getLine(line)) {
            MW.replaceLine(line, rawEl.value, '编辑原文');
            rebuildSoon();
          }
          return;
        }
        const el = e.target.closest('[data-edit]'); if (!el) return;
        const b = blockByLine(Number(el.dataset.edit)); if (!b) return;
        if(/[\r\n]/.test(el.value)){const at=el.selectionStart;el.value=el.value.replace(/\r?\n/g,'^');el.setSelectionRange(at,at);}
        if(MW.dialogParts(MW.getLine(b.line))?.text!==el.value)writeText(b.line, el.value);
        MW.AvgTools.refreshMeter(b.line,el.value);
      }
      st.blocksEl.addEventListener('input', editDialogue);
      st.blocksEl.addEventListener('compositionend', editDialogue);
      // 空白卡片：输入后离开 / 回车才写成一句旁白，避免每敲一个字就重渲染掉焦点
      st.blocksEl.addEventListener('change', (e) => {
        const srcEl = e.target.closest('[data-avg-raw]');
        if (srcEl) {
          if (A.debug) return;
          const line = Number(srcEl.dataset.avgRaw);
          const next = MW.CommandZh.read(srcEl.value);
          if (next !== MW.getLine(line)) {
            MW.replaceLine(line, next, '编辑源码');
            rebuildSoon();
          }
          return;
        }
        const el = e.target.closest('[data-blank]');
        if (el && el.value.trim()) writeRaw(Number(el.dataset.blank), `[旁白]:${el.value.trim()}`);
      });
      st.blocksEl.addEventListener('keydown', (e) => {
        if (e.isComposing || e.keyCode===229) return;
        if (e.key === 'Enter' && (e.target.matches('[data-blank]') || e.target.matches('[data-edit-raw]') || e.target.matches('[data-avg-raw]'))) { e.preventDefault(); e.target.blur(); }
      });
      st.blocksEl.addEventListener('dblclick', (e) => {
        const lnHit = e.target.closest('.bt-ln');
        if (lnHit) {
          e.preventDefault();
          e.stopPropagation();
          const lineNo = Number(lnHit.dataset.avgLn || lnHit.textContent?.trim());
          const b = blockByLine(lineNo);
          if (!b) return;
          const list = $('.avg-block-list', st.blocksEl);
          const prevTop = list?.scrollTop || 0, prevLeft = list?.scrollLeft || 0;
          st.locateMark = { from: b.line, to: b.line };
          st.locateDoc = S.doc && S.doc.rgl;
          A.selected = [b.id]; A.anchor = A.preview.blockId = b.id;
          MW.selectLine(b.line, { seek: true });
          $$('.avg-blk-text', st.blocksEl).forEach((el) => {
            const isSel = el.dataset.blk === b.id;
            el.classList.toggle('selected', isSel);
            el.setAttribute('aria-selected', String(isSel));
            el.classList.toggle('locate', locateHit(Number(el.dataset.line)));
          });
          renderInspector();
          if (list) {
            if (list.scrollTop !== prevTop) list.scrollTop = prevTop;
            if (list.scrollLeft !== prevLeft) list.scrollLeft = prevLeft;
          }
          return;
        }
        if(e.target.closest('input,textarea,button,summary,details'))return;
        const blk = e.target.closest('[data-blk]'); if (!blk) return;
        const b = blockOf(blk.dataset.blk); if (!b) return;
        // 已选中的卡片再次双击（未双击进入编辑）：取消选中。
        const wasSelected = !!st.lastSelectWasSelected && st.lastSelectWasSelected.id === b.id
          && st.lastSelectWasSelected.selected && Date.now() - st.lastSelectWasSelected.at < 900;
        if (wasSelected) {
          A.selected = A.selected.filter((x) => x !== b.id);
          if (A.anchor === b.id) A.anchor = A.selected[0] || '';
          if (A.preview.blockId === b.id) A.preview.blockId = A.selected[0] || '';
          st.lastSelectWasSelected = null;
          renderSoon();
          return;
        }
        const txt = e.target.closest('.mw-card-text');
        if (txt && (b.kind === 'dialog' || b.kind === 'narration')) { startTextEditAvg(txt, b); return; }
        if (b.parsed?.cmd === 'compose') MW.Composer.edit(b.line);
        else if (b.kind === 'perf') setPerf(true);
      });
      st.blocksEl.addEventListener('contextmenu', (e) => {
        const blk = e.target.closest('[data-blk]');
        if (blk) {
          e.preventDefault();
          if (!A.selected.includes(blk.dataset.blk)) selectBlock(blk.dataset.blk, { noSeek: true });
          blockMenu(e.clientX, e.clientY);
          return;
        }
        // 卡片之间的间隔/留白：像专业模式那样直接插入台词或演出。
        if (!e.target.closest('.avg-block-list') || !['card', 'text'].includes(A.view)) return;
        const gap = gapContextInfo(e.clientX, e.clientY);
        if (!gap) return;
        e.preventDefault();
        openGapMenu(e.clientX, e.clientY, gap.afterLine);
      });

      st.inspectorEl.addEventListener('click', (e) => {
        const b = blockOf(A.selected[0]);
        const posReset = e.target.closest('[data-pos-reset]');
        if (posReset && b && !A.debug) { MW.CharStage.PosState.clear(b.line).then(()=>{ if(S.mode==='avg') MW.AVG.enter(true); }); return; }
        const pos = e.target.closest('[data-pos-dist]');
        if (pos && b && !A.debug) { MW.CharStage.PosState.setBoth(b.line, pos.dataset.posDist, pos.dataset.posKey).then(()=>{ if(S.mode==='avg') MW.AVG.enter(true); }); return; }
        const act = e.target.closest('[data-avg-act]');
        if (!act) return;
        const k = act.dataset.avgAct;
        if (k === 'play-selected') return playSelected();
        if(k==='magic'&&b&&!A.debug){
          const rows=A.selected.map(blockOf).filter(Boolean).map(item=>item.line);
          return MW.SoundStudio.open(Math.min(...rows),Math.max(...rows),null,new Set(rows));
        }
        if(k==='edit-fx' && b && !A.debug)return MW.Perf.editLine(b.line);
        if (k === 'expression' && b && !A.debug) { MW.selectLine(b.line, { seek: false }); MW.CharStage.openCharStudio(b.parsed.speakers[0]?.name); }
        else if (k === 'debug-stop') setDebug(false);
        else if (k === 'duplicate') duplicateSelected();
        else if (k === 'copy-prop') copyProps();
        else if (k === 'paste-prop') pasteProps();
      });
      st.inspectorEl.addEventListener('change', (e) => {
        const tune=e.target.closest('[data-pos-tune]');
        if(tune){const b=blockOf(A.selected[0]);if(b&&!A.debug){try{tune.blur();}catch(_){}if(MW.CharStage.applyStationInput(b.line,tune.dataset.posTune,tune.value)&&S.mode==='avg')MW.AVG.enter(true);}return;}
        const fade=e.target.closest('[data-avg-fade]');
        if(fade){
          const b=blockOf(A.selected[0]);
          if(b&&!A.debug){
            const raw=Number(fade.value);
            const clamped=Number.isFinite(raw)?Math.max(0,Math.min(600,Math.round(raw))):0;
            if(!Number.isFinite(raw)||raw!==clamped){MW.toast?.('淡入帧数已限制为 0–600 帧','warn',1800);}
            fade.value=String(clamped);
            MW.setLineFade(b.line,clamped);
          }
          return;
        }
        const el = e.target.closest('[data-prop]'); if (!el) return;
        applyProp(el.dataset.prop, el.value);
      });
      st.previewEl.addEventListener('click', (e) => {
        if(e.target.matches('canvas'))return MW.togglePlay();
        const act = e.target.closest('[data-avg-act]');
        if (!act) return;
        if (act.dataset.avgAct === 'perf') setPerf(true);
        if (act.dataset.avgAct === 'perf-exit') setPerf(false);
      });

      events.bindHead();
      MW.on('playhead-line', seg => {
        if (S.mode !== 'avg' || !seg) return;
        if (A.preview.playing) paintPreviewCaption(seg.line);
        followPlayback(seg.line);
      });
      events.bindTail();
    }


    return { bind };
  }

  MW.Features.AvgStudio.createAvgBind = createAvgBind;
})();
