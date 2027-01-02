/* Layer: feature (library)
 * Responsibility: Inspector DOM event handlers, live dialogue updates, rich-tag wrapping, metadata/raw updates, FX mutation, grade and preset apply.
 * Depends on: injected ctx from panels.js controller.
 * Exposes: MW.Features.Library.createInspEvents(ctx) -> { onInspClick, onInspChange, onInspInput, onInspFocusIn, onInspFocusOut, liveDialogue, wrapRich, updateMeta, updateRaw, addFx, removeFx, upsertFx, applyGrade, applyPreset }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Library = MW.Features.Library || {};

  function createInspEvents(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, applySfx, bubbles, changeReplay, markDone, previewAudio, renderInspector, renderLibrary,
      setVideoParams,
      $, $$,
    } = ctx;

    function onInspClick(e) {
      const edit=e.target.closest('[data-roll]');if(edit)return changeReplay(edit,edit.dataset.roll);
      // 站位网格 / 统一设置栏（以媒体库坐标为基准，写在剧本注释里，跨模式同步）
      const posReset = e.target.closest('[data-pos-reset]');
      if (posReset && MW.CharStage) {
        const ln = Number(posReset.dataset.posReset) || MW.S.selection.line;
        if (!ln) return;
        MW.CharStage.PosState.clear(ln).then(renderInspector);
        return;
      }
      const posCell = e.target.closest('[data-pos-key]');
      if (posCell && MW.CharStage) {
        const ln = Number(posCell.closest('.pos-sec')?.dataset.posLine) || MW.S.selection.line;
        if (!ln) return MW.toast('先选中一句对白', 'warn');
        MW.CharStage.PosState.setBoth(ln, posCell.dataset.posDist, posCell.dataset.posKey).then(renderInspector);
        renderInspector();
        return;
      }
      const rich = e.target.closest('[data-rich]');
      if (rich) { wrapRich(rich.dataset.rich); return; }
      const grade = e.target.closest('[data-act="grade"]');
      if (grade) { applyGrade(grade.dataset.grade); return; }
      const el = e.target.closest('[data-act]');
      if (!el) {
        const card = e.target.closest('.cast-card');
        return;
      }
      const act = el.dataset.act;
      const line = MW.S.selection.line;
      if(act==='magic')return MW.SoundStudio.open(line);
      if(['fade-insert','fade-remove','fade-reset'].includes(act)){
        const fade=MW.getOv(line).fade;if(!fade)return;
        let keys=MW.fadeKeys(fade);
        if(act==='fade-reset')keys=MW.fadeKeys({frames:fade.frames});
        else if(act==='fade-remove')keys.splice(Number(el.dataset.index),1);
        else {
          let pos=0,gap=1;
          for(let i=1;i<keys.length;i++)if(keys[i].t-keys[i-1].t>gap){pos=i;gap=keys[i].t-keys[i-1].t;}
          if(!pos)return;
          const t=keys[pos-1].t+Math.floor(gap/2),k=MW.SceneEngine.pose({keys},t);
          keys.splice(pos,0,{t,o:Math.max(0,Math.min(100,Math.round(k.o))),e:k.e});
        }
        MW.S.ui.opacityLine=line;MW.setFadeKeys(line,keys);renderInspector();return;
      }
      if (act==='compose') return MW.Composer.edit(line);
      if (act==='video-trim') {
        const c=MW.S.tl.cues.find(c=>c.kind==='video' && c.line===line);
        const frames=c && Math.round(MW.S.time-c.start);
        if (!c || frames<1 || frames>=c.frames) return MW.toast('先点视频片段中间，选好保留到哪里','warn');
        return MW.Timeline.trimLine(line,frames);
      }
      if (act === 'reset') {
        if (MW.Timeline?.selectedSection?.(line)) return MW.Timeline.resetSection();
        if (line) MW.resetOv(line);
      }
      else if (act === 'delete') {
        if (MW.Timeline?.selectedSection?.(line)) return MW.Timeline.deleteSelectedClip();
        if (line) MW.deleteLine(line);
      }
      else if (act === 'duplicate' && MW.Timeline?.selectedSection?.(line)) return MW.Timeline.duplicateSelection();
      else if (act === 'duplicate' || act === 'copy-line') { if (line) MW.duplicateLine(line); }
      else if (act === 'hide') { if (line) MW.setOv(line, { hidden: !MW.getOv(line).hidden }, { label: '隐藏/显示' }); }
      else if (act === 'open-code') { MW.Editor.setMode('code'); }
      else if (act === 'media') MW.Dialogs.openMedia();
      else if (act === 'open-rgpj') MW.Dialogs.openRgpj();
      else if (act === 'episodes') MW.Dialogs.openEpisodes();
      else if (act === 'save') MW.saveProject();
      else if (act === 'export') MW.Dialogs.openExport();
      else if (act === 'toggle-subtitles') { if (MW.toggleView) MW.toggleView('subtitles'); else { MW.S.view.subtitles = !MW.S.view.subtitles; MW.emit('view'); } renderInspector(); }
      else if (act === 'toggle-safe') { if (MW.toggleView) MW.toggleView('safe'); else { MW.S.view.safe = !MW.S.view.safe; MW.emit('view'); } renderInspector(); }
      else if (act === 'sfx-more') { MW.S.ui.libTab = 'audio'; $$('#libTabs button').forEach((x) => x.classList.toggle('active', x.dataset.tab === 'audio')); renderLibrary(); }
      else if (act === 'toggle-autosave') { const off = localStorage.getItem('mw.autosave') === 'off'; MW.pref('autosave', off ? 'on' : 'off'); renderInspector(); }
      else if (act === 'add-portrait') {
        const p = MW.parseLine(MW.getLine(line)); const sp = p.speakers && p.speakers[0];
        if (sp) MW.Dialogs.portrait(sp.name, sp.subtype);
      }
      else if (act === 'char-studio') {
        const p = MW.parseLine(MW.getLine(line)); const sp = p.speakers && p.speakers[0];
        if (MW.CharStage) MW.CharStage.openCharStudio(sp && sp.name);
      }
      else if (act === 'add-sfx') { if (line) applySfx(el.dataset.name); }
      else if (act === 'preview') previewAudio(el.dataset.name);
      else if (act === 'add-fx') { addFx(line, el.dataset.kind); }
      else if (act === 'line-fade-clear') MW.setLineFade(line,0);
      else if (act === 'remove-fx') { removeFx(line, Number(el.dataset.index)); }
      else if (act === 'preset') { applyPreset(line, el.dataset.id); }
      else if (act === 'goto') MW.selectLine(Number(el.dataset.line), { seek: true });
    }

    function onInspChange(e) {
      if(e.target.matches('.replay-editor input[data-value]'))return changeReplay(e.target,'change');
      const el = e.target;
      const line = MW.S.selection.line;
      const tuneEl = el.closest && el.closest('[data-pos-tune]');
      if (tuneEl && MW.CharStage) {
        const ln = Number(tuneEl.closest('.pos-sec')?.dataset.posLine) || line;
        if (ln && MW.CharStage.applyStationInput(ln, tuneEl.dataset.posTune, tuneEl.value)) {
          try { el.blur(); } catch (_) {}
          renderInspector();
        }
        return;
      }
      if (!line) {
        if (el.dataset.bind) updateMeta(el);
        return;
      }
      if (liveInput?.el===el) {
        // input 已写入原稿并建立一次撤销点。change 不能把 range 再写成字符串或重复记历史。
        liveInput=null;MW.emit('overrides',{line});return;
      }
      if (el.dataset.videoField) {
        const field=el.dataset.videoField;
        const n=Number(el.closest('[data-video-line]').dataset.videoLine);
        if (n!==line || el.value==='' || !el.checkValidity()) { el.reportValidity(); renderInspector(); return; }
        const c=MW.S.tl.cues.find(c=>c.kind==='video' && c.line===n);
        if (!c || MW.TrackState.isLocked(c.track)) return;
        if(field==='dur') return MW.Timeline.trimLine(n,Math.round(+el.value*MW.S.tl.fps));
        if(field==='track') return MW.Timeline.setLineTrack(n,Number(el.value));
        const numeric=['in','rate','volume','scale','x','y','tolerance','softness','spill','edge','feather'].includes(field);
        const value = numeric ? String(+el.value) : String(el.value);
        return setVideoParams(n, {[field]: value});
      }
      if(el.hasAttribute('data-fade-anchor')){
        MW.setOv(line,{fade:{...MW.getOv(line).fade,anchor:el.value}},{label:'修改淡入时间锚点'});return;
      }
      if(el.dataset.opacity){
        const keys=MW.fadeKeys(MW.getOv(line).fade),i=Number(el.closest('[data-opacity-index]').dataset.opacityIndex);
        if(el.value && el.checkValidity()){
          keys[i][el.dataset.opacity]=el.dataset.opacity==='e'?el.value:Number(el.value);
          MW.setFadeKeys(line,keys);
        }
        MW.S.ui.opacityLine=line;el.blur();renderInspector();return;
      }
      if (el.hasAttribute('data-line-fade')) { MW.setLineFade(line,Number(el.value)); el.blur();renderInspector();return; }
      if (el.dataset.bind) {
        const k = el.dataset.bind;
        if (k === 'meta.name' || k === 'meta.look' || k.startsWith('config.')) { updateMeta(el); return; }
        const v = el.type === 'number' || el.type === 'range' ? Number(el.value) : el.type === 'checkbox' ? el.checked : el.value;
        const patch = {};
        if (k === 'duration' || k === 'offset' || k === 'alpha' || k === 'textSpeed' || k === 'volume') {
          if (el.value === '' && k === 'duration') patch.duration = null;
          else patch[k] = v;
        } else patch[k] = v === '' ? null : v;
        MW.setOv(line, patch, { label: '修改参数' });
        return;
      }
      if (el.dataset.speaker) {
        const p = MW.parseLine(MW.getLine(line));
        const sp = p.speakers && p.speakers[0];
        if (!sp) return;
        if (el.dataset.speaker === 'name') MW.fixChar(line, el.value);
        else MW.fixSubtype(line, sp.name, el.value);
        return;
      }
      if (el.dataset.rawTarget || el.hasAttribute('data-raw-method') || el.dataset.rawBody) {
        updateRaw(line, el);
        return;
      }
      if (el.dataset.cam) {
        const ov = MW.getOv(line);
        const cam = { ...(ov.camera || {}) };
        cam[el.dataset.cam] = el.value === '' ? 0 : Number(el.value);
        MW.setOv(line, { camera: cam }, { label: '调镜头' });
        return;
      }
      if (el.dataset.weather) {
        const k = el.dataset.weather;
        const amount = Number(el.value);
        upsertFx(line, k, amount);
        return;
      }
      if (el.dataset.fxColor != null) {
        const fxs = [...(MW.getOv(line).fx || [])];
        const idx = Number(el.dataset.fxColor), value = el.value.trim();
        if (!fxs[idx]) return;
        if (!/^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(value) && !/^(?:rgb|rgba|hsl|hsla)\([^)]*\)$/i.test(value) && !/^[a-z]+$/i.test(value)) {
          MW.toast('请填写颜色代码，例如 #fff8ea 或 #ff0000', 'warn');
          renderInspector();
          return;
        }
        fxs[idx].color = value;
        MW.setOv(line, { fx: fxs }, { label: '改闪白颜色' });
        markDone('fx');
        return;
      }
      if (el.dataset.fxIndex != null) {
        const fxs = [...(MW.getOv(line).fx || [])];
        const idx = Number(el.dataset.fxIndex);
        if (fxs[idx]) { fxs[idx].amount = Number(el.value); MW.setOv(line, { fx: fxs }, { label: '调效果强度' }); }
      }
    }

    let liveInput=null;
    function onInspInput(e) {
      const el=e.target,line=MW.S.selection.line,k=el.dataset;
      if(!line||e.isComposing||(!k.live&&!k.cam&&!k.weather&&k.fxIndex==null))return;
      if(!liveInput||liveInput.el!==el||liveInput.doc!==MW.S.doc||liveInput.line!==line){
        MW.mark(k.cam?'调镜头':k.live?'修改参数':'调效果强度');
        liveInput={el,line,doc:MW.S.doc};
      }
      const ov=MW.ensureOv(line),n=Number(el.value),lab=el.previousElementSibling?.querySelector('.v');
      if(k.live&&(k.bind==='alpha'||k.bind==='volume')){
        ov[k.bind]=n;
        if(lab)lab.textContent=(k.bind==='volume'?Math.round(n*100):n)+'%';
      }else if(k.cam){
        (ov.camera||={})[k.cam]=n;
        if(lab)lab.textContent=k.cam==='push'?n.toFixed(2)+'×':el.value;
      }else if(k.weather){
        upsertFx(line,k.weather,n);return;
      }else if(k.fxIndex!=null){
        const fx=ov.fx?.[Number(k.fxIndex)];if(!fx)return;
        fx.amount=n;
        if(el.nextElementSibling?.classList.contains('fx-amt'))el.nextElementSibling.textContent=n.toFixed(2);
      }
      MW.S.ui.dirty=true;MW.scheduleCompile();
    }

    function onInspFocusIn(e) {
      const ta = e.target.closest('[data-role="dlgtext"]');
      if (ta) { st.textBaseline = { doc: MW.S.doc, line: Number(ta.dataset.line), rgl: MW.S.doc.rgl }; return; }
    }
    function onInspFocusOut(e) {
      const ta = e.target.closest('[data-role="dlgtext"]');
      if(liveInput?.el===e.target)liveInput=null;
      if (ta && st.textBaseline?.doc===MW.S.doc && st.textBaseline.line === Number(ta.dataset.line)) {
        const changed = MW.S.doc.rgl !== st.textBaseline.rgl;
        if (changed) {
          MW.S.undo.push({ doc: Object.assign(MW.historyDoc(), { rgl: st.textBaseline.rgl }), time: MW.S.time, sel: MW.S.selection.line, label: '改台词', at: Date.now() });
          MW.S.redo.length = 0;
          MW.emit('history');
          if(MW.S.ui.compileBusy)MW.compileNow();
          else queueMicrotask(renderInspector);
          markDone('line');
        }
        st.textBaseline = null;
      }
    }

    // 台词 textarea 的实时输入（事件委托在主面板监听）
    function liveDialogue(e){
      if(e.isComposing)return;
      const ta=e.target.closest('[data-role="dlgtext"]');if(!ta)return;
      const line=Number(ta.dataset.line),raw=MW.getLine(line),parts=MW.dialogParts(raw);
      if(!parts)return;
      const next=parts.prefix+ta.value.replace(/\r?\n/g,'^')+parts.suffix;
      const cc=$('#inspCharCount');if(cc)cc.textContent=ta.value.replace(/\r?\n/g,'^').length+' 字';
      if(next===raw)return;
      const arr=MW.lines();arr[line-1]=next;
      MW.S.doc.rgl=arr.join('\n');MW.S.ui.dirty=true;MW.scheduleCompile();
    }
    document.addEventListener('input',liveDialogue);
    document.addEventListener('compositionend',liveDialogue);
    // 点击富文本格式按钮时不抢焦点，保留台词输入框选区与撤销基线
    document.addEventListener('mousedown', (e) => {
      if (e.target.closest?.('[data-rich]')) e.preventDefault();
    });
    document.addEventListener('keydown', (e) => {
      if (e.isComposing || e.keyCode === 229) return;
      const ta = e.target.closest && e.target.closest('[data-role="dlgtext"]');
      if (!ta) return;
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        ta.blur();
      }
    });

    function wrapRich(tag) {
      const ta = $('[data-role="dlgtext"]');
      if (!ta) return;
      const s = ta.selectionStart, en = ta.selectionEnd;
      const val = ta.value;
      const sel = val.slice(s, en) || '文字';
      let ins;
      if (tag === 'a') {
        if (s === en) ins = '[a]';
        else ins = '[a]' + sel + '[/a]';
      } else if (tag.startsWith('fg:') || tag.startsWith('fs:')) {
        ins = '[' + tag + ']' + sel + '[/' + tag.split(':')[0] + ']';
      } else {
        ins = '[' + tag + ']' + sel + '[/' + tag + ']';
      }
      ta.value = val.slice(0, s) + ins + val.slice(en);
      ta.focus();
      ta.setSelectionRange(s + ins.length, s + ins.length);
      ta.dispatchEvent(new Event('input', { bubbles: true }));
    }

    function updateMeta(el) {
      const k = el.dataset.bind;
      const v = el.type === 'number' ? Number(el.value) : el.value;
      if (!k) return;
      if (k === 'meta.name') { MW.mark('改工程名'); MW.S.doc.meta.name = v; MW.emit('meta'); MW.S.ui.dirty = true; }
      else if (k === 'meta.look') { MW.mark('换风格包'); MW.S.doc.meta.look = v; MW.S.ui.dirty = true; MW.compileNow(); }
      else if (k === 'config.width') {
        const n = Math.round(Number(v));
        if (!Number.isFinite(n) || n < 2 || n % 2 !== 0) return MW.toast('画布宽度需为正偶数（如 1920）', 'warn', 2400);
        MW.mark('改画布宽度'); MW.S.doc.config.width = n; MW.scheduleCompile(120);
      }
      else if (k === 'config.height') {
        const n = Math.round(Number(v));
        if (!Number.isFinite(n) || n < 2 || n % 2 !== 0) return MW.toast('画布高度需为正偶数（如 1080）', 'warn', 2400);
        MW.mark('改画布高度'); MW.S.doc.config.height = n; MW.scheduleCompile(120);
      }
      else if (k === 'config.frameRate') {
        const n = Math.round(Number(v));
        if (!Number.isFinite(n) || n < 1 || n > 120) return MW.toast('帧率需在 1–120 之间', 'warn', 2400);
        MW.mark('改帧率'); MW.S.doc.config.frameRate = n; MW.compileNow();
      }
      const pn = $('#projectName'); if (pn) { pn.textContent = MW.S.doc.meta.name; pn.title = MW.S.doc.meta.name; }
      MW.S.ui.dirty = true;
    }

    function updateRaw(line, el) {
      const raw = MW.getLine(line);
      let next = raw;
      if (el.dataset.rawTarget) {
        const target = el.dataset.rawTarget === 'bg' ? 'background' : 'bubble';
        const m = raw.match(new RegExp(`^<${target}>(<[^>]+>)?:[\\s\\S]*$`));
        const method = m && m[1] ? m[1] : '';
        next = `<${target}>${method}:${el.value}`;
      } else if (el.hasAttribute('data-raw-method')) {
        const token = el.value;
        next = raw.replace(/^(<(?:background|animation|bubble)>)(<[^>]+>)?:/, (m0, tag) => `${tag}${token ? '<' + token + '>' : ''}:`);
        if (!/^<(background|animation|bubble)>/.test(raw)) {
          const dm = raw.match(/^(\[[^\]]+\])(<[^>]+>)?:/);
          if (dm) next = dm[1] + (token ? '<' + token + '>' : '') + ':' + raw.slice(dm[0].length);
        }
      } else if (el.dataset.rawBody) {
        const kind = el.dataset.rawBody;
        if (kind === 'comment') next = '#' + el.value;
        else if (kind === 'wait') next = `<wait>:${el.value}`;
        else if (kind === 'music') {
          next = `<BGM>:${el.value}`;
        } else if (kind === 'extension') {
          const m = raw.match(/^<(\w+)>:/);
          next = m ? MW.CommandZh.read(`<${m[1]}>:${el.value}`) : raw;
        } else if (kind === 'showline') {
          next = MW.CommandZh.read(el.value);
        } else if (kind === 'animation') {
          const m = raw.match(/^<animation>(<[^>]+>)?:/);
          next = `<animation>${m && m[1] ? m[1] : ''}:${el.value}`;
        } else next = MW.CommandZh.read(el.value);
      }
      if (next !== raw) MW.replaceLine(line, next, '改原文');
    }

    function addFx(line, kind) {
      const fxs = [...(MW.getOv(line).fx || [])];
      fxs.push({ kind, amount: kind === 'shake' ? 8 : kind === 'flash' ? 0.6 : 0.4 });
      MW.setOv(line, { fx: fxs }, { label: '加效果' });
      markDone('fx');
    }
    function removeFx(line, idx) {
      const fxs = [...(MW.getOv(line).fx || [])];
      fxs.splice(idx, 1);
      MW.setOv(line, { fx: fxs }, { label: '删效果' });
    }
    function upsertFx(line, kind, amount) {
      const fxs = [...(MW.getOv(line).fx || [])];
      const f = fxs.find((x) => x.kind === kind);
      if (f) f.amount = amount; else fxs.push({ kind, amount });
      MW.ensureOv(line);
      MW.S.doc.overrides.lines[String(line)] = { ...(MW.getOv(line)), fx: fxs };
      MW.S.ui.dirty = true;
      if (amount > 0) markDone('fx');
      MW.scheduleCompile();
    }
    function applyGrade(grade) {
      const line = MW.S.selection.line;
      if (!line) return;
      const ov = MW.getOv(line);
      const cam = { ...(ov.camera || {}), grade };
      MW.setOv(line, { camera: cam }, { label: '调色' });
      markDone('fx');
    }
    function applyPreset(line, id) {
      const preset = ((MW.S.catalog && MW.S.catalog.presets) || []).find((p) => p.id === id);
      if (!preset) return;
      const fxs = [...(MW.getOv(line).fx || [])];
      (preset.fx || []).forEach(([kind, amount, color]) => {
        const f = fxs.find((x) => x.kind === kind);
        if (f) { f.amount = amount; if (color) f.color = color; }
        else fxs.push({ kind, amount, color: color || undefined });
      });
      const cam = { ...(MW.getOv(line).camera || {}), ...(preset.camera || {}) };
      MW.setOv(line, { fx: fxs, camera: cam }, { label: '应用预设' });
      markDone('fx');
      MW.toast(`已应用「${preset.name}」`);
    }

    return { onInspClick, onInspChange, onInspInput, onInspFocusIn, onInspFocusOut, liveDialogue, wrapRich, updateMeta, updateRaw, addFx, removeFx, upsertFx, applyGrade, applyPreset };
  }

  MW.Features.Library.createInspEvents = createInspEvents;
})();
