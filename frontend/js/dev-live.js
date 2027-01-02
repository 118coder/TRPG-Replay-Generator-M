/* Only injected by a development server. The public application does not poll. */
(() => {
  'use strict';
  const MW=window.MW, key='mw.live.restore';
  const request=async()=>{const r=await fetch('/__live',{cache:'no-store'});if(!r.ok)throw Error();return r.json();};
  let current, switching=false, notified=false, pressed=false;
  const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
  addEventListener('pointerdown',()=>{pressed=true;},true);
  for(const event of ['pointerup','pointercancel','blur'])addEventListener(event,()=>{pressed=false;},true);
  function busy(){
    const s=MW.S;
    return !s || s.ui.compileBusy || s.playing || s.ui.saving || s.ui.previewDoc || pressed ||
      MW.hasUnsavedDocChanges?.() || MW.BattleWorkspace?.unsaved || s.mode==='battle' || MW.Composer?.unsaved || MW.Composer?.active || MW.Perf?.pending ||
      MW.Atelier?.practicing || document.querySelector('#modalRoot.open,dialog[open],#tlClipPop.open') ||
      document.activeElement?.matches('textarea,input,[contenteditable=true]');
  }
  function css(state){
    const links=[...document.querySelectorAll('link[rel=stylesheet]')].filter(x=>new URL(x.href).origin===location.origin);
    const changed=links.filter(x=>state.styles.includes(new URL(x.href).pathname.slice(1)));
    for(const old of (state.css===current.css+1 && changed.length===state.styles.length ? changed : links)){
      const copy=old.cloneNode(),url=new URL(old.href);url.searchParams.set('live',state.css);
      copy.href=url;copy.onload=()=>old.remove();copy.onerror=()=>copy.remove();old.after(copy);
    }
    current.css=state.css;
  }
  function remember(){
    const s=MW.S;
    if(!s.ready||!s.doc||MW.Home?.active){sessionStorage.removeItem(key);return;}
    // Tab-only checkpoint, never overwrite project files. Do not discard edits on quota failure.
    const {doc,mode,time,selection,source,mediaSource,episodes,localBundle}=s;
    // WeakMap 中的工程卡库、自由编排和演出草稿也要随开发页重载恢复。
    const saved={doc:MW.EditWorkspace?.pack(doc)??doc,mode,time,line:selection.line,source,mediaSource,episodes,localBundle,when:Date.now()};
    // Keep native undo history for small projects. Do not copy a giant project 60 times.
    const minimal=JSON.stringify(saved);
    if(minimal.length*(s.undo.length+s.redo.length+1)<1500000){
      try{sessionStorage.setItem(key,JSON.stringify({...saved,undo:s.undo,redo:s.redo}));return;}catch{}
    }
    sessionStorage.setItem(key,minimal);
  }
  let saved = null;
  try { saved = JSON.parse(sessionStorage.getItem(key) || 'null'); } catch { saved = null; }
  if(saved && Date.now()-saved.when<120000){
    MW.DevResume=async r=>{
      // Re-register media permissions after a Rust restart, before compiling the restored document.
      if(saved.source?.path)await MW.api.rgpjOpen(saved.source.path,saved.source.episode);
      else if(saved.localBundle?.name)await MW.api.load(saved.localBundle.name,saved.localBundle.episode);
      MW.EditWorkspace?.restore(saved.doc);
      return {...r,...saved};
    };
    MW.DevPosition=async()=>{
      if(saved.undo){MW.S.undo=saved.undo;MW.S.redo=saved.redo;MW.emit('history');}
      await MW.setMode(saved.mode);
      MW.selectLine(saved.line,{seek:false});MW.seekFrame(saved.time,{select:false});
      sessionStorage.removeItem(key);MW.toast('已更新 · 回到原来的位置','ok',1200);
      delete MW.DevResume;delete MW.DevPosition;
    };
  }
  async function poll(){
    try{
      const next=await request();
      if(!current)current=next;
      if(next.css!==current.css)css(next);
      if(next.failed&&!current.failed)MW.toast('编译失败，继续使用原版本。请看开发窗口。','warn');
      current.failed=next.failed;
      if(next.building)return;
      if(next.generation || current.page!==next.page || current.session!==next.session){
        if(busy() || document.hidden){
          if(!notified){MW.toast('有代码更新 · 保存并结束当前操作后自动刷新','warn',3600);notified=true;}
          return;
        }
        try{remember();}catch{if(!notified)MW.toast('工程过大，未自动刷新。请先保存再手动刷新。','warn');notified=true;return;}
        if(next.generation){
          const result=await fetch('/api/dev/ready',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({generation:next.generation})});
          if(!result.ok)throw Error();
          for(let i=0;i<80;i++){
            await wait(150);
            const s=await request().catch(()=>null);
            if(s&&!s.generation&&!s.building){ if(s.page===current.page && !s.failed)return; break; }
            if(i===79)return;
          }
        }
        if(busy()){sessionStorage.removeItem(key);return;}
        switching=true;location.reload();
      }
    }catch{/* the previous server is being replaced */}
    finally{if(!switching)setTimeout(poll,350);}
  }
  poll();
})();
