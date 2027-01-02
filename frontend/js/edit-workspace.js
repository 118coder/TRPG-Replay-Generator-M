/* Two editable sources, one compiler. The inactive source travels with project metadata.
 * No generated track names or effect slots are used as source identities. */
(function(MW){
  'use strict';
  const bindings=new WeakMap(),marker='\n[mw-edit-workspace-v1]\n',maxBytes=12*1024*1024;
  const clone=x=>structuredClone(x),valid=x=>x&&typeof x.rgl==='string'&&x.overrides&&typeof x.overrides==='object'&&!Array.isArray(x.overrides);
  const cleanDescribe=doc=>String(doc.meta?.describe||'');
  function state(doc=MW.S.doc){return doc&&bindings.get(doc);}
  function ensure(doc=MW.S.doc){
    let s=state(doc);if(!s&&doc){if(String(doc.meta?.describe||'').includes(marker))throw Error('独立编排数据需要先修复，请保留备份');s={active:'script',sources:{script:{rgl:doc.rgl,overrides:clone(doc.overrides||{})}},history:{}};bindings.set(doc,s);}return s;
  }
  function capture(doc,s){
    const old=s.sources[s.active]||{};
    s.sources[s.active]={...old,rgl:doc.rgl,overrides:clone(doc.overrides||{}),time:MW.S.doc===doc?MW.S.time:old.time||0,line:MW.S.doc===doc?MW.S.selection.line:old.line||0};
  }
  function payloadFor(s,sources){
    const payload=JSON.stringify({version:1,active:s.active,sources,battleLibrary:s.battleLibrary});
    if(new TextEncoder().encode(payload).length>maxBytes)throw Error('剧本与自由编排合计超过 12 MB，请拆分剧集后保存');
    return payload;
  }
  function encode(doc){
    if(doc===MW.S.doc)MW.Composer?.persistDraft?.();
    const s=state(doc);
    if(!s)return doc;
    if(s===state())capture(MW.S.doc,s);
    const sources=clone(s.sources);sources[s.active]={...sources[s.active],rgl:doc.rgl,overrides:clone(doc.overrides||{})};
    // 工程卡库独立于剧本和自由编排。两边新建时都只取一份副本。
    const payload=payloadFor(s,sources);
    return {...doc,meta:{...doc.meta,describe:cleanDescribe(doc)+marker+payload}};
  }
  function restore(doc){
    if(!doc||bindings.has(doc))return doc;
    const text=String(doc.meta?.describe||''),at=text.lastIndexOf(marker);
    if(at<0)return doc;
    try{
      const raw=text.slice(at+marker.length);if(new TextEncoder().encode(raw).length>maxBytes)throw Error();
      const data=JSON.parse(raw);
      if(data.version!==1||!['script','timeline'].includes(data.active)||!valid(data.sources?.script)||!valid(data.sources[data.active])||(data.sources?.timeline&&!valid(data.sources.timeline)))throw Error();
      const s={active:data.active,sources:data.sources,history:{},battleLibrary:data.battleLibrary};
      // The outer document is authoritative for the source that was saved.
      s.sources[s.active]={...s.sources[s.active],rgl:doc.rgl,overrides:clone(doc.overrides||{})};
      doc.meta={...doc.meta,describe:text.slice(0,at)};bindings.set(doc,s);
    }catch{MW.toast?.('独立编排数据暂时无法读取，已保留原始数据，请另存备份','warn');}
    return doc;
  }
  let changing=false;
  async function switchTo(target){
    const {S}=MW,owner=S.doc;if(!owner||changing||!['script','timeline'].includes(target))return;
    if(S.ui.previewDoc||MW.Atelier?.practicing)return MW.toast('请先退出示例或练习','warn');
    changing=true;render();
    try{
      document.activeElement?.blur();MW.pause();
      if(MW.Perf?.pending)await MW.Perf.pending;
      if(MW.Composer?.pending)await MW.Composer.pending;
      if(S.doc!==owner)return;
      if((state(owner)?.active||'script')===target)return;
      const s=ensure(owner);
      MW.emit('edit-source-before');
      capture(owner,s);s.history[s.active]={undo:S.undo,redo:S.redo,refs:MW.takeLineRefs(owner)};
      if(!s.sources[target]){
        const {rgl,overrides,time,line}=s.sources[s.active];s.sources[target]={rgl,overrides:clone(overrides),time,line};
      }
      const next=s.sources[target];s.active=target;MW.restoreLineRefs(owner,s.history[target]?.refs);
      owner.rgl=next.rgl;owner.overrides=clone(next.overrides);
      S.undo=s.history[target]?.undo||[];S.redo=s.history[target]?.redo||[];
      S.time=Math.max(0,Number(next.time)||0);S.selection.line=Math.max(0,Number(next.line)||0);
      S.ui.dirty=true;S.ui.libPick=null;S.ui.selectedClip=null;
      MW.emit('edit-source');MW.emit('doc',{workspace:true,willCompile:true});MW.emit('history');MW.emit('save-state');
      await MW.compileNow();if(S.doc!==owner)return;MW.Stage?.invalidate();if(S.mode==='stage')await MW.Composer?.enter();
      if(S.mode==='battle')MW.BattleWorkspace.enter();
    }finally{changing=false;render();}
  }
  function signature(doc){const s=state(doc);if(!s)return '';return JSON.stringify([s.active,s.battleLibrary,s.sources[s.active]?.draft,s.sources[s.active]?.rehearsal,s.sources[s.active==='script'?'timeline':'script']]);}
  function render(){
    const bar=document.getElementById('editSourceBar');if(!bar)return;
    const s=state(),source=s?.active||'script';bar.dataset.source=source;
    const back=document.getElementById('backToScript');if(back){back.hidden=source!=='timeline';back.disabled=changing;}
    bar.querySelectorAll('[data-edit-source]').forEach(b=>{b.setAttribute('aria-pressed',String(b.dataset.editSource===source));b.disabled=changing;});
    const text=bar.querySelector('[data-source-note]');if(text)text.textContent=source==='timeline'?'自由编排独立保存 · 修改不会覆盖原剧本':s?.sources.timeline?'正在编辑剧本 · 自由编排已保留':'建立自由编排后，剧本与时间轴可分别修改';
    const label=document.getElementById('tlSourceLabel');if(label)label.textContent=source==='timeline'?'自由编排':'剧本时间轴';
    const fb=document.getElementById('tlFreedomBanner');if(fb)fb.hidden=!(MW.S.mode==='pro'&&source==='timeline');
  }
  function pushUndoSafe(label){try{MW.pushUndo?.(label);}catch(_){}}
  MW.EditWorkspace={ensure,restorePosition(doc){const s=state(doc),row=s?.sources[s.active];if(!row)return;
    MW.S.time=Math.max(0,Number(row.time)||0);MW.S.selection.line=Math.min(doc.rgl.split('\n').length,Math.max(0,Math.trunc(row.line)||0));},
    get battleLibrary(){return state()?.battleLibrary;},
    get rehearsal(){const s=state();return s?.sources[s.active]?.rehearsal;},
    saveRehearsal(value){
      const s=ensure();if(!s)throw Error('请先打开工程。');
      capture(MW.S.doc,s);
      const row={...s.sources[s.active]};
      if(value)row.rehearsal=clone(value);else delete row.rehearsal;
      // Check the same byte limit as an actual save before replacing the slot.
      if(value)payloadFor(s,{...s.sources,[s.active]:row});
      s.sources[s.active]=row;
      MW.S.ui.dirty=true;MW.emit('save-state');MW.autosave();
      return row.rehearsal;
    },
    saveBattleLibrary(cards){
      const s=ensure();if(!s)throw Error('请先打开工程。');
      s.battleLibrary=clone(cards);MW.S.ui.dirty=true;MW.emit('save-state');MW.autosave();
    },
    saveDraft(draft){const s=ensure();if(!s)return;const row=s.sources[s.active];if(JSON.stringify(row.draft)!==JSON.stringify(draft)){row.draft=clone(draft);MW.S.ui.dirty=true;}},get draft(){const s=state();return s?.sources[s.active]?.draft;},pack:encode,restore,switchTo,state,signature,get active(){return state()?.active||'script';},
    // 把当前自由编排内容写回原剧本（可撤销，一条 undo 同时恢复两份来源），并切回剧本来源
    async mergeToScript(opts={}) {
      const {S}=MW,owner=S.doc;if(!owner)return false;
      const s=state(owner);
      if(!s||s.active!=='timeline'){MW.toast('当前已在剧本编辑状态','info');return false;}
      // 先捕获当前内存编辑到 timeline 来源，再确认写回
      capture(owner,s);
      const merged=clone(s.sources.timeline);
      if(opts.confirm!==false){
        const ok=await MW.native.confirm(`将把自由编排的改动写回主剧本（原剧本会被替换，可用 Ctrl+Z 撤销这一步）。

确定合并回剧本并退出自由编排吗？`,'合并自由编排到剧本');
        if(!ok)return false;
      }
      const scriptBackup=clone(s.sources.script);
      pushUndoSafe('合并自由编排到剧本');
      // 写回 doc.rgl 与 doc.overrides，并把剧本来源同步为合并结果
      // 整段按位替换：旧行 i 对应新行 i，覆盖层行号保持不变（与原先的恒等迁移一致）。
      const mergedLines=merged.rgl.split(String.fromCharCode(10));let count=0;
      MW.mutateScript(arr=>{count=arr.length;arr.splice(0,arr.length,...mergedLines);return arr;},'合并自由编排到剧本',{forceMove:true,edits:()=>[count?{op:'replace',from:0,to:count-1,lines:mergedLines}:{op:'insert',at:0,lines:mergedLines}]});
      s.sources.script={...merged};s.sources.timeline=null;s.active='script';
      s.history.script={undo:S.undo,redo:S.redo,refs:MW.takeLineRefs(owner)};
      S.ui.dirty=true;
      MW.emit('edit-source');MW.emit('doc',{workspace:true,willCompile:true});MW.emit('history');MW.emit('save-state');
      await MW.compileNow();MW.Stage?.invalidate();
      render();
      return true;
    },
    // 从原剧本重新复制一份覆盖当前自由编排（丢弃自由编排上的改动）
    async resetFromScript(opts={}) {
      const {S}=MW,owner=S.doc;if(!owner)return false;
      const s=state(owner);
      if(!s||s.active!=='timeline'){MW.toast('当前已在剧本编辑状态','info');return false;}
      if(opts.confirm!==false){
        const ok=await MW.native.confirm('确定放弃当前自由编排里的修改，从原剧本重新复制一份过来吗？（原剧本不受影响）','从剧本重置自由编排');
        if(!ok)return false;
      }
      const src=clone(s.sources.script);
      s.sources.timeline=src;
      owner.rgl=src.rgl;owner.overrides=clone(src.overrides);
      S.undo=[];S.redo=[];
      s.history.timeline={undo:[],redo:[],refs:MW.takeLineRefs(owner)};
      S.ui.dirty=true;
      MW.emit('edit-source');MW.emit('doc',{workspace:true,willCompile:true});MW.emit('history');MW.emit('save-state');
      await MW.compileNow();MW.Stage?.invalidate();
      render();
      return true;
    },
    bindCopy(copy,from){const s=state(from);if(s)bindings.set(copy,s);},
    transport(path,body){
      if(!body?.doc)return body;
      if((path==='/api/export'&&body.format==='rgpj')||path==='/api/media/relink'||/\/api\/(?:project\/(?:save|pack)|rgpj\/save|export\/save)/.test(path))return {...body,doc:encode(body.doc)};
      return body;
    }};
  document.addEventListener('click',e=>{const b=e.target.closest('[data-edit-source]');if(b)switchTo(b.dataset.editSource).catch(e=>MW.toast(e.message,'warn'));});
  MW.on('project',()=>{restore(MW.S.doc);MW.EditWorkspace.restorePosition(MW.S.doc);});
  for(const event of ['project','doc','edit-source'])MW.on(event,render);
})(window.MW);
