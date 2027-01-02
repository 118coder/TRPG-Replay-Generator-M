/* Layer: feature (core)
 * Responsibility: Live editor sync polling, preview unpacking, and coalesced compile queue (`compileLatest`/`compileNow`).
 * Depends on: injected ctx from core.js controller.
 * Exposes: MW.Features.Core.createCoreCompile(ctx) -> { editorStamp, receiveReady, pullEditor, unpackPreview, compileLatest, drainCompiles, flushCompile, queueCompile, compileNow }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Core = MW.Features.Core || {};

  function createCoreCompile(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, S, getPreviewClient, request, API, applyScript, newLineIdentity, pushUndo } = ctx;

    function editorStamp(doc,options){
      if(!S.server?.editorSync)return undefined;
      if(!options||options.client!==getPreviewClient()||doc!==S.doc||S.ui.previewDoc||MW.Atelier?.practicing)return {temporary:true};
      st.live??={key:newLineIdentity(),claim:true,ack:null};
      st.live.sent=editGeneration;
      return {key:st.live.key,seq:S._seq,claim:st.live.claim,ack:st.live.ack,local:!!S.localBundle};
    }
    // 只在编辑器空闲时接收，不能把输入法、未提交的属性框或鼠标拖动截断。
    let editGeneration=0;
    // 工程打开后的 history 通知只刷新按钮，不是本地又编辑了一次。
    MW.on('history',()=>{if(!st.replacing)editGeneration++;});
    let editingField=null,composing=false;
    document.addEventListener?.('compositionstart',()=>{composing=true;},true);
    document.addEventListener?.('compositionend',()=>{composing=false;},true);
    document.addEventListener?.('input',e=>{
      st.editingUntil=performance.now()+600;
      if(e.target?.matches?.('input:not([type=range]):not([type=checkbox]):not([type=radio]),[contenteditable=true]'))editingField=e.target;
    },true);
    for(const type of ['change','focusout'])document.addEventListener?.(type,e=>{
      if(e.target===editingField)editingField=null;
      if(type==='focusout')composing=false;
    },true);
    document.addEventListener?.('pointerdown',()=>{st.pointerBusy=true;},true);
    for(const type of ['pointerup','pointercancel','dragend','drop','blur'])window.addEventListener?.(type,()=>{st.pointerBusy=false;},true);
    function receiveReady(){
      return !st.replacing&&!st.pointerBusy&&performance.now()>=st.editingUntil&&!S.playing&&!S.ui.compileBusy&&!S.ui.saving&&
        !S.ui.previewDoc&&!MW.Atelier?.practicing&&!MW.Composer?.pending&&!MW.Perf?.pending&&
        !document.querySelector('#modalRoot.open,.val-inline-input')&&!composing&&(!editingField||editingField!==document.activeElement);
    }
    async function pullEditor(){
      const link=st.live,owner=S.doc,seq=S._seq;
      if(!link||link.claim||!owner||st.polling)return;
      // 长时间播放或编辑时仅续期，不下载工程或打断输入。
      const heartbeat=!receiveReady();
      if(heartbeat&&performance.now()-(link.seen||0)<30000)return;
      st.polling=true;
      try{
        const msg=await request('/api/editor/sync',{key:link.key,heartbeat},8000);
        link.seen=performance.now();
        if(link!==st.live||owner!==S.doc||seq!==S._seq||!receiveReady())return;
        if(!msg.attached){link.claim=true;return;}
        if(!msg.revision||!msg.project||!Array.isArray(msg.fields))return;
        if(msg.revision===link.ack){await compileNow();return;}
        const fields=msg.fields.filter(k=>['meta','config','rgl','media','chars','portraits','overrides'].includes(k));
        if(!fields.length)return;
        const followUp=msg.seq===link.appliedBase&&seq===link.appliedSeq;
        if((seq!==msg.seq&&!followUp)||editGeneration!==link.sent){
          const useRemote=await MW.native.confirm('你和外部 AI 同时改了这份工程。确认采用 AI 修改（可撤销），取消则保留你的版本并让 AI 重新读取。','MCP 编辑冲突');
          if(link!==st.live||owner!==S.doc||seq!==S._seq)return;
          if(!useRemote){link.ack=msg.revision;await compileNow();return;}
        }
        // 保持当前工程对象、磁盘路径、分集及独立工作区。只替换 MCP 实际改过的字段。
        MW.pause();pushUndo('外部 AI 修改工程');
        if(fields.includes('rgl'))applyScript(msg.project.rgl);
        for(const k of fields)owner[k]=msg.project[k];
        link.ack=msg.revision;
        S.ui.libPick=null;S.ui.selectedClip=null;
        S.selection.line=Math.min(S.selection.line||0,owner.rgl.split('\n').length);
        MW.emit('doc',{mcp:true,willCompile:true});MW.emit('save-state');
        const compiled=compileNow();link.appliedBase=msg.seq;link.appliedSeq=S._seq;
        await compiled;
        if(link!==st.live||owner!==S.doc)return;
        MW.Stage?.prepare?.();MW.Stage?.invalidate?.();
        MW.toast('已同步外部 AI 的修改，可撤销','ok',1800);
      }catch(e){MW.Log?.warn('mcp','前台同步暂时失败：'+e.message);}
      finally{st.polling=false;}
    }
    window.setInterval?.(pullEditor,650);
    window.addEventListener?.('focus',pullEditor);

    // 不在显示中的对象上逐项打补丁。先拼完整时间轴，再一次切换所有读取端。
    function unpackPreview(r,head){
      const p=r.patch;
      if(!p)return r;
      if(!head||!r.revision||p.base!==head.revision||!Array.isArray(p.segments)
        ||!Number.isSafeInteger(p.length)||p.length<0||p.length>head.timeline.segments.length+p.segments.length
        ||!['text','appearance','same','diff'].includes(p.kind))return null;
      const old=head.timeline,tl={...(p.meta||old)},segs=old.segments.slice(0,p.length);
      for(const s of p.segments){
        if(!Number.isInteger(s?.index)||s.index<0||s.index>=p.length||!s.scene)return null;
        segs[s.index]=s;
      }
      for(let i=old.segments.length;i<p.length;i++)if(!segs[i])return null;
      if(p.kind==='text'){
        const s=p.segments[0];
        if(p.segments.length!==1||p.length!==old.segments.length||!s.dialogue||p.meta
            ||s.line!==old.segments[s.index].line||s.start!==old.segments[s.index].start)return null;
        if(p.through!=null){
          if(!Number.isInteger(p.through)||p.through<=s.index||p.through>p.length)return null;
          for(let i=s.index+1;i<p.through;i++){
            const prev=segs[i];
            if(prev.dialogue)return null;
            segs[i]={...prev,scene:{...prev.scene,bubbles:s.scene.bubbles.map(b=>({...b}))}};
          }
        }
      }
      if(p.kind==='appearance'){
        const s=p.segments[0];
        if(p.segments.length!==1||p.length!==old.segments.length||p.meta||p.shift
            ||!Number.isInteger(p.through)||p.through<=s.index||p.through>p.length
            ||old.segments[s.index].line!==s.line||!s.scene.camera||!s.scene.weather)return null;
        // 仅传递内核标记为持续生效的画面参数。单次闪光、震屏和人物透明度留在本句。
        const {camera,weather,grade,dim,vignette,flashColor}=s.scene;
        for(let i=s.index+1;i<p.through;i++){
          const item=segs[i];
          segs[i]={...item,scene:{...item.scene,camera:{...camera},weather:{...weather},grade,dim,vignette,flashColor}};
        }
      }
      if(p.shift){
        // Rust 只对一行一段、无其他时钟依赖的顺排工程下发这个指令。
        const s=p.segments[0],d=p.shift;
        if(p.kind!=='text'||p.segments.length!==1||s.index!==s.line-1||!Number.isSafeInteger(d)
          ||p.stats?.totalFrames!==old.totalFrames+d||old.stmts.length!==p.length)return null;
        const moved=t=>t>s.start?t+d:t;
        const stmts=old.stmts.slice();
        stmts[s.index]={...stmts[s.index],frames:s.frames,end:s.end};
        for(let i=s.index+1;i<segs.length;i++){
          const prev=segs[i],start=prev.start+d,end=prev.end+d;
          const bubbles=prev.scene.bubbles.map(b=>({...b,startFrame:moved(b.startFrame)}));
          segs[i]={...prev,start,end,stmtStart:start,stmtEnd:end,scene:{...prev.scene,bubbles}};
          stmts[i]={...stmts[i],start,end};
        }
        tl.chapters=old.chapters.map(c=>({...c,start:moved(c.start),end:moved(c.end)}));
        tl.stmts=stmts;tl.stats=p.stats;tl.totalFrames=p.stats.totalFrames;
      }
      tl.segments=segs;
      return {...r,timeline:tl,summary:r.summary||(p.stats?{...head.summary,stats:p.stats,chapters:tl.chapters}:head.summary),
        diagnostics:r.diagnostics||head.diagnostics};
    }

    async function compileLatest({seq,doc}){
      if(doc!==S.doc||seq!==S._seq)return;
      try{
        MW.EchoOrder?.ensure?.(doc);
        const base=st.previewHead?.doc===doc?st.previewHead:null;
        const wire=await API.compile(doc,{client:getPreviewClient(),base:base?.revision||0});
        if(doc!==S.doc)return;
        // 过时响应可以当下一次请求的内部基线，但绝不显示。丢包/版本不对就请求完整快照。
        let r=unpackPreview(wire,base);
        if(!r){
          st.previewHead=null;
          if(seq!==S._seq)return;
          r=await API.compile(doc,{client:getPreviewClient(),base:0});
          if(doc!==S.doc)return;
        }
        if(!r.timeline||!r.summary)throw Error('未取得完整时间轴');
        const direct=base?.timeline===S.tl;
        st.previewHead=r.revision?{doc,revision:r.revision,timeline:r.timeline,summary:r.summary,diagnostics:r.diagnostics}:null;
        if(seq!==S._seq)return;
        // 只允许对「正在显示的直接前一版」做局部 DOM 刷新。跳过了中间版就重新同步。
        const change=direct&&r.patch?{kind:r.patch.kind,segments:r.patch.segments,shift:r.patch.shift,
          through:r.patch.through,metadata:!!r.patch.meta}:null;
        if(change?.kind==='appearance')change.previous=S.tl.segments[change.segments[0].index];
        if(change?.kind==='text'||change?.kind==='appearance'){
          const s=change.segments[0];
          if(st.realFor===S.tl)st.realFor=r.timeline;
          if(!change.shift&&!(change.through>s.index+1)&&st.indexedTimeline===S.tl){
            st.indexedTimeline=r.timeline;
            if(st.byLine.get(s.line)?.index===s.index)st.byLine.set(s.line,s);
          }
        }
        S.tl=r.timeline;S.summary=r.summary;S.diags=r.diagnostics||{errors:[],warnings:[]};
        // 只合并到编辑器，避免污染服务端增量诊断的基线。
        const soundWarnings=MW.SoundMagic.warnings();
        if(soundWarnings.length)S.diags={...S.diags,warnings:[...(S.diags.warnings||[]),...soundWarnings]};
        S.ui.compileMs=r.elapsedMs||0;S.ui.compileBusy=false;S.ui.compileError=null;
        if(S.time>S.tl.totalFrames)S.time=Math.max(0,S.tl.totalFrames-1);
        MW.emit('compiled',change);
        if(change&&change.kind!=='same'&&seq===S._seq)MW.emit('preview-ready');
      }catch(e){
        st.previewHead=null;
        if(seq!==S._seq||doc!==S.doc)return;
        S.ui.compileBusy=false;S.ui.compileError=e.message||String(e);
        MW.emit('compile-state');MW.toast('编译失败：'+S.ui.compileError,'err');console.error(e);
      }
    }
    async function drainCompiles(){
      try{
        while(st.pendingCompile){const job=st.pendingCompile;st.pendingCompile=null;await compileLatest(job);}
      }finally{st.compiling=null;}
    }
    function flushCompile(){
      clearTimeout(st.compileTimer);st.compileTimer=null;
      return st.compiling||(st.compiling=Promise.resolve().then(drainCompiles));
    }
    function queueCompile(){
      st.pendingCompile={doc:S.doc,seq:++S._seq};
      const wasBusy=S.ui.compileBusy;
      S.ui.compileBusy=true;S.ui.compileError=null;
      if(!wasBusy)MW.emit('compile-state');
    }
    function compileNow(){
      if(!S.doc)return Promise.resolve();
      queueCompile();return flushCompile();
    }

    return { editorStamp, receiveReady, pullEditor, unpackPreview, compileLatest, drainCompiles, flushCompile, queueCompile, compileNow };
  }

  MW.Features.Core.createCoreCompile = createCoreCompile;
})();
