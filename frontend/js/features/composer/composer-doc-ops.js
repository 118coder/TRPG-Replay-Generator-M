/* Layer: feature (composer)
 * Responsibility: Composer document creation, draft persistence, linked-script sync, snapshot/undo/redo history, layer insertion, and playback transport.
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerDocOps(ctx) -> { make, fresh, keepDraft, cacheLinked, connect, paintLink, pauseLink, follow, flushLinked, openLinked, leaveFrame, snapshot, commitSnapshot, remember, history, replace, insertEffect, add, backLayer, stop, seek, play }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerDocOps(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, E, aeGraph, aeOps, builtInVideo, compTabs, current, defs,
      desk, drafts, error, expanded, fps, inspector, keyBench, mark,
      motion, nextId, now, rack, render, select, transformClosed, working,
      workspaceKey, adapted, checkedLine, draftText, exit, key, recEnd, sync,
      $,
      S,
    } = ctx;

    function make(d,type,src='',a=0,b=d.n,fx='',name=''){
      if(!E.types.includes(type))throw Error('未知图层类型：'+type);
      if(d.layers.length>=256)throw Error('单个模板最多 256 层');
      let i=1;while(d.layers.some(l=>l.name===`${type}容器 ${i}`))i++;
      const p={},def=defs.get(fx);
      if(def)for(const f of [...def.macroParams,...def.params])if(!['target','dur','frames','text','src'].includes(f.key))p[f.key]=String(f.default??'');
      if(fx==='camera.pan')p.x='120';
      if(type==='视频')Object.assign(p,{in:'0',volume:'0',loop:'0',rate:'1',key:'none',keycolor:'#00b140',tolerance:'35',softness:'12',spill:'40',edge:'0',feather:'0'});
      if(type==='音效'){if(!src)src='tone:重击';Object.assign(p,{volume:'75',rate:'1',in:'0',loop:'0'});if(src.startsWith('tone:'))b=Math.min(b,a+Math.ceil(.7*d.fps));}
      const l={id:nextId(d),uid:E.newId('layer'),name:name||(type==='效果'&&def?.name)||`${type}容器 ${i}`,type,src,a,b,fx,p,hidden:false,lock:false,flip:false,blend:'正常',target:0,keys:[E.numKey(a)]};
      if(type==='角色'||type==='常驻立绘'){
        const count=d.layers.filter(x=>x.type==='角色'||x.type==='常驻立绘').length;
        l.keys[0].x=[500,1420,960,320,1600][count%5];l.keys[0].y=580;
        if(!src)l.src=count%2?'hei-normal':'bai-normal';
      }
      if(type==='文字'){l.keys[0].x=+p.x||960;l.keys[0].y=+p.y||540;delete p.x;delete p.y;}
      if(type==='视频'&&src===builtInVideo)l.blend='滤色';
      if(type==='场景')d.layers.splice(d.layers.findLastIndex(l=>l.type==='场景')+1,0,l);else d.layers.push(l);
      return l;
    }
    function fresh(battle=false){
      const d={schemaVersion:2,docId:E.newId('doc'),name:battle?'战斗模板：对碰':'未命名演出',n:150,fps:30,layers:[]};
      make(d,'场景','bg:street');
      if(battle){
        d.avoid=false;
        const a=make(d,'角色','bai-angry'),b=make(d,'角色','hei-cold');
        const move=[[0,375,590,95,0],[15,315,580,93,-5],[32,850,552,108,7],[36,845,550,106,6],[51,455,577,98,-5],[66,410,582,96,-4],[80,860,530,112,9],[85,830,540,108,5],[103,380,570,94,-6],[126,520,580,100,0],[149,520,580,100,0]];
        for(const [l,side] of [[a,1],[b,-1]])l.keys=move.map(([t,x,y,s,r])=>E.numKey(t,side===1?x:1920-x,y,s,side*r,100,[15,66].includes(t)?'加速':'减速'));
        for(const t of [32,80]){
          make(d,'视频',builtInVideo,t,t+21,'',`碰撞视频 ${t===32?1:2}`);
          const shake=make(d,'效果','',t,t+12,'fx.shake',`碰撞震屏 ${t===32?1:2}`);shake.p.strength='18';
        }
      }
      if(battle)d.markers=[{t:32,name:'第一次碰撞'},{t:80,name:'第二次碰撞'},{t:112,name:'落地'}];else motion.fresh(d);
      d.fps=fps();return E.retime(d,5*d.fps);
    }
    // 已插入的演出是剧本实例；尚未应用的模板只写本机草稿，不抢占用户选中的台词。
    function keepDraft(strict=false){
      if(!st.doc||!S.doc||S.ui.previewDoc||MW.Atelier?.practicing)return;
      try{
        drafts.set(workspaceKey(),{...snapshot(),undoStack:st.undoStack,redoStack:st.redoStack,page:st.page});
        MW.EditWorkspace.saveDraft({rgl:checkedLine(st.doc),head:st.head,selected:st.selected,selectedTemplate:st.selectedTemplate,savedState:st.savedState,link:st.instance?{line:st.instance.line,raw:st.instance.raw,baseline:st.instance.baseline}:null});
        st.draftWarning='';if($('#cmIssue'))$('#cmIssue').hidden=true;
      }catch(e){
        // 不覆盖上次可读的工程草稿；保留本次内存快照和撤销栈供返回修正。
        const msg=`演出草稿暂未写入工程：${e.message}。请返回演出台撤销或修正。`;
        try{desk.diagnose(e.message);}catch{}
        if(strict)throw Error(msg);
        if(st.draftWarning!==msg){st.draftWarning=msg;MW.toast(msg,'warn',5000);}
      }
    }
    MW.on('edit-source-before',()=>{if(st.active)exit();st.doc=st.instance=null;st.undoStack=[];st.redoStack=[];});
    let writing=false;
    const projection = () => E.project(st.doc);
    function cacheLinked(){if(st.instance?.ref && st.doc)working.set(st.instance.ref,snapshot());}
    function connect(line,raw){
      return {ref:MW.lineRef(line),line,raw,baseline:E.encode(projection()),warning:''};
    }
    function paintLink(){
      if(!st.active||!st.instance)return;
      const b=$('[data-cm="update"]'),status=$('.cm-state'),changed=draftText(projection())!==st.instance.baseline;
      if(b){b.textContent=st.instance.warning?'查看保留的草稿':changed?'应用修改到剧本':'定位原剧本';b.title=st.instance.warning||'仅在点击时写入原行，原行已修改时保留双方内容';}
      if(status){status.textContent=st.instance.warning?'原行已变化':changed?'独立修改待应用':'已应用';status.dataset.state=changed||st.instance.warning?'dirty':'saved';}
    }
    function pauseLink(reason){
      if(!st.instance)return;
      if(st.instance.warning!==reason)MW.toast(reason,'warn',4200);
      st.instance.warning=reason;paintLink();
    }
    function follow(){
      if(!st.instance)return;
      const line=MW.locateRef(st.instance.ref);
      if(!line)return pauseLink('原行已删除、无法确认或已切换工程，已保留草稿。需要时可插入副本。');
      st.instance.line=line;
      const raw=MW.getLine(line);
      if(raw===st.instance.raw){st.instance.warning='';return;}
      return pauseLink('原剧本已有修改，当前演出草稿已保留。可插入副本，不会覆盖原行。');
    }
    function flushLinked(explicit=false){
      if(!explicit||!st.doc||!st.instance||writing||S.ui.previewDoc)return;
      try{
        const value=checkedLine(projection());
        if(value===st.instance.baseline){paintLink();return;}
        const line=MW.locateRef(st.instance.ref), before=st.instance.raw;
        if(!line||MW.getLine(line)!==before)return pauseLink('原行已变更，已保留草稿，不会覆盖其他内容。可保存模板或插入副本。');
        const raw=before.slice(0,before.indexOf('<compose>'))+value+(before.endsWith('\r')?'\r':'');
        const bound=st.instance;
        writing=true;
        const p=MW.mutateScript(rows=>{rows[line-1]=raw;return rows;},`调整演出：${st.doc.name}`,{select:line,edits:[{op:'replace',from:line-1,to:line-1,lines:[raw]}]});
        if(MW.getLine(line)!==raw)throw Error('剧本行写入失败，请保存模板后再试');
        Object.assign(bound,{line,raw,baseline:value,warning:''});
        st.pendingWrite=p;
        p.catch(error).finally(()=>{if(st.pendingWrite===p)st.pendingWrite=null;});
        paintLink();
      }catch(e){pauseLink(e.message);}finally{writing=false;}
    }
    function openLinked(line){
      const raw=MW.getLine(line), ref=MW.lineRef(line,false);
      if(st.instance&&st.instance.ref===ref){follow();if(!st.instance.warning){render();return;}}
      const old=ref&&working.get(ref), loaded=adapted(raw);
      replace(old?structuredClone(old.doc):loaded,old?.selectedTemplate||'');
      if(old){
        ({instance:st.instance,selected:st.selected,head:st.head,savedState:st.savedState}=old);st.selectedIds=new Set(old.selectedIds);follow();
      }else st.instance=connect(line,raw);
      render();
    }
    function leaveFrame(){
      if(!st.instance||st.instance.warning||MW.locateRef(st.instance.ref)!==st.instance.line)return;
      const at=MW.stmtOfLine(st.instance.line);
      if(!at || MW.getLine(st.instance.line)!==st.instance.raw)return;
      S.selection.line=st.instance.line;S.time=at.start+now();MW.emit('selection');MW.emit('tick');
    }
    MW.on('doc',()=>{
      if(writing || !st.active || !st.doc || !st.instance || S.ui.previewDoc)return;
      follow();render();
    });
    function snapshot(){return {doc:structuredClone(st.doc),selected:st.selected,selectedIds:new Set(st.selectedIds),head:st.head,instance:st.instance,selectedTemplate:st.selectedTemplate,savedState:st.savedState};}
    // A drag owns a pending snapshot, not an undo entry. Cancelling preserves redo history.
    function commitSnapshot(before){
      st.undoStack.push(before);if(st.undoStack.length>65)st.undoStack.shift();st.redoStack=[];
      mark();
    }
    function remember(){
      if(st.scrubActive||st.skipNextRemember){st.skipNextRemember=false;return;}
      commitSnapshot(snapshot());
      const changed=st.doc,bound=st.instance;
      queueMicrotask(()=>{if(changed===st.doc&&!st.drag&&!st.scrubActive&&!motion.moving)keepDraft();});
      if(bound)queueMicrotask(()=>{if(changed===st.doc&&bound===st.instance&&!st.drag&&!motion.moving)flushLinked();});
    }
    function history(back=true){
      const from=back?st.undoStack:st.redoStack,to=back?st.redoStack:st.undoStack;
      if(!from.length)return;
      st.selectedPropKeys.clear();stop();to.push(snapshot());({doc:st.doc,selected:st.selected,selectedIds:st.selectedIds,head:st.head,instance:st.instance,selectedTemplate:st.selectedTemplate,savedState:st.savedState}=from.pop());
      if(st.instance)follow();keepDraft();
      if(back){
        const next=to.at(-1),prior=st.doc.layers.find(l=>JSON.stringify(l)!==JSON.stringify(next.doc.layers.find(z=>z.id===l.id))),changed=next.doc.layers.find(l=>l.id===prior?.id);
        const a=prior?.keys.find(k=>!changed?.keys.some(q=>q.t===k.t)),b=changed?.keys.find(k=>!prior.keys.some(q=>q.t===k.t));
        const what=prior&&changed?(a&&b?`${prior.name}从第 ${a.t} 帧移到第 ${b.t} 帧`:`调整「${prior.name}」`):`更改容器或切换模板「${next.doc.name}」`;
        MW.Atelier.toastUndo(st.instance?'演出草稿':'演出草稿',what,()=>{if(st.active&&st.redoStack.at(-1)===next)history(false);else MW.toast('重做记录已更新');});
      }
      render();
    }
    function replace(d,id='',linked=null){
      stop();if(st.doc){cacheLinked();remember();}compTabs?.reset();st.doc=d;st.compScope=0;st.selected=(d.layers.find(l=>l.type==='角色')||d.layers.at(-1))?.id;st.selectedIds=new Set(st.selected?[st.selected]:[]);
      // 搜索与局部过滤只对原稿有意义。换稿不能让刚创建的图层看起来全丢了。
      st.tlFilter=st.filter='';st.tlCat='all';st.section='全部';st.showShy=true;
      const fi=$('#cmTlFilter');if(fi)fi.value='';
      aeGraph?.reset();keyBench.reset();desk.reset();st.selectedPropKeys.clear();expanded.clear();transformClosed.clear();rack.reset();st.selectedTemplate=id;st.instance=linked;st.head=0;st.zoom=1;st.group='效果预设';st.inspTab='fx';st.savedState=E.encode(st.doc);render();
    }
    function insertEffect(d,prev,type,fx,p,a){
      if(fx==='cine.eyelid'&&!d.layers.filter(x=>MW.Containers.enabled(x,d)).some(l=>l.type==='场景'))throw Error('请先勾选一个场景容器');
      const def=defs.get(fx);
      const dur=type==='视频'?Math.round(.7*d.fps):def?.seconds?Math.max(1,Math.round(def.seconds*d.fps)):def?.defaultDur;
      const b=dur>0?Math.min(d.n,a+dur):d.n;
      const src=type==='视频'?builtInVideo:type==='场景'?'bg:hall':type==='文字'?def?.sample||'在这里写文字':'';
      const l=make(d,type,src,a,b,fx|| (type==='文字'?'text.title':''),def?.sample?def.name:'');
      if(p){for(const key of Object.keys(l.p))if(p[key]!=null)l.p[key]=String(p[key]);if(type==='文字'&&p.text)l.src=p.text;}
      if(type==='效果'){
        if(def?.tag==='color'){
          l.target=prev?.fx==='adjust.layer'?prev.id:(prev?.type==='效果'?prev.target:prev&&prev.type!=='音效'?prev.id:0);
        }else if(fx==='cine.eyelid'){
          l.target=d.layers.filter(x=>MW.Containers.enabled(x,d)).find(x=>x.type==='场景').id;l.keys[0].v={open:0};if(b>a+1)E.setKey(l,{...l.keys[0],t:b-1,v:{open:1}});
        }else if(fx.startsWith('act.')||['camera.focus','fx.mask'].includes(fx)){
          l.target=(prev&&!prev.off&&['角色','常驻立绘'].includes(prev.type)?prev:d.layers.filter(x=>MW.Containers.enabled(x,d)).find(x=>['角色','常驻立绘'].includes(x.type)))?.id||0;
          if(!l.target){d.layers.splice(d.layers.indexOf(l),1);throw Error('先到容器设置勾选一个角色或常驻立绘');}
        }else if(fx==='fx.bgblur')l.target=d.layers.filter(x=>MW.Containers.enabled(x,d)).find(l=>l.type==='场景')?.id||0;
        if(def?.tag==='particle'&&l.p.layer==='back')backLayer(l,d);
      }
      return l;
    }
    function add(type,fx='',p=null){
      const before=snapshot();stop();const l=insertEffect(st.doc,current(),type,fx,p,now());commitSnapshot(before);
      st.selected=l.id;render();$(`[data-row="${l.id}"]`)?.scrollIntoView({block:'nearest',inline:'nearest'});
    }
    function backLayer(l,d=st.doc){d.layers.splice(d.layers.indexOf(l),1);d.layers.splice(d.layers.findLastIndex(x=>x.type==='场景')+1,0,l);}
    function stop(){if(st.rec)recEnd();st.playing=false;mark();}
    function seek(t,full=true){stop();st.head=E.frame(t,st.doc.n);if(full)inspector();sync();}
    function play(single=false){
      st.once=single;
      if(st.playing){seek(st.head);return;}
      const wa=aeOps?.getWorkArea(st.doc);
      if(wa&&(st.head<wa.in||st.head>=wa.out-1))st.head=wa.in;
      else if(st.head>=st.doc.n-1)st.head=0;
      MW.Sound.unlock();st.playing=true;st.origin=performance.now()-(st.head-(wa?wa.in:0))*1000/(st.doc.fps*st.playSpeed);sync();
    }

    return { projection, make, fresh, keepDraft, cacheLinked, connect, paintLink, pauseLink, follow, flushLinked, openLinked, leaveFrame, snapshot, commitSnapshot, remember, history, replace, insertEffect, add, backLayer, stop, seek, play };
  }

  MW.Features.Composer.createComposerDocOps = createComposerDocOps;
})();
