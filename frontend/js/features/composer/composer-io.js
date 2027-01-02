/* Layer: feature (composer)
 * Responsibility: Script adaptation, validation, save/review/apply workflow, media upload, and battle editor source bridge.
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerIO(ctx) -> { adapted, checkedLine, save, reviewApply, apply, choose, upload, editBattle, currentBattle, loadSavedBattle, battleSource }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerIO(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, E, boundSource, cacheLinked, compTabs, connect, current, desk,
      drafts, error, expanded, flushLinked, fps, keepDraft, key, layout,
      leaveFrame, motion, onStage, openLinked, remember, render, replace, seek,
      select, sourceVersion, stop, transformClosed, working, workspaceKey, draftText, template, projection,
      S, clamp,
    } = ctx;

    function adapted(line){
      const d=E.decode(line),n=d.n*fps()/d.fps;
      for(const l of d.layers)if(MW.Containers.isSlot(l)&&l.name.startsWith(l.type+'模板 ')&&/^\d+$/.test(l.name.slice(l.type.length+3)))l.name=l.name.replace('模板 ','容器 ');
      d.fps=fps();return E.retime(d,n);
    }
    function checkedLine(source=st.doc){
      try{
        // 编码器会整理同帧点。先查未经整理的原稿，不能让一次延迟的自动存稿抹掉冲突和定位入口。
        const bad=desk.issue(source);
        if(bad)throw Error(`${bad.l.name} · ${bad.field} · 第 ${bad.t} 帧`);
        const text=E.encode(source);
        if(new TextEncoder().encode(text).length>2000000)throw Error('模板超过 2 MB，请拆成两段');
        E.decode(text);return text;
      }catch(err){desk.diagnose(err.message);throw err;}
    }
    async function save(copy){
      const originalExtra={...st.doc.extra};delete originalExtra.实例编号;delete originalExtra.模板来源;
      const line=checkedLine({...st.doc,extra:originalExtra}),d=st.doc;
      const r=await MW.api.perfSave({kind:'template',name:d.name,line,id:copy?undefined:st.selectedTemplate||undefined});
      st.templates=r.items.filter(i=>i.kind==='template');if(st.doc!==d)return;
        st.selectedTemplate=r.id;st.savedState=E.encode(st.doc);render();MW.toast(`已保存模板「${st.doc.name}」`,'ok');
    }
    async function reviewApply(update){
      const owner=S.doc,base=owner.rgl,before=st.doc,line=S.selection.line,raw=checkedLine(projection());
      if(update&&(st.instance?.warning||!st.instance||raw===st.instance.baseline))return apply(true);
      const lines=MW.lines();let idx=clamp(line||1,0,lines.length);
      while(idx>0&&/^(?:#e\b|<at>)/.test(lines[idx-1].trim()))idx--;
      const row=update?MW.locateRef(st.instance.ref):idx+1;
      if(update&&(!row||MW.getLine(row)!==st.instance.raw))return apply(true);
      const old=update?E.decode(st.instance.baseline):null;
      const text=[update?`替换第 ${row} 行，其他行不变`:`新建第 ${row} 行 · 后面 ${lines.length-idx} 行顺延`,
        `${old?old.name+' → ':''}${st.doc.name} · ${old?old.n+' → ':''}${st.doc.n} 帧`,
        `上场 ${old?old.layers.length+' → ':''}${onStage().length} 层：${onStage().map(l=>l.name).join('、')}`,
        `候场 ${st.doc.layers.length-onStage().length} 层不会写入剧本`].join('\n');
      if(!await desk.compare('应用到剧本前核对',text))return;
      if(!st.active||owner!==S.doc||base!==S.doc.rgl||line!==S.selection.line||st.doc!==before||raw!==checkedLine(projection()))throw Error('编辑内容已变化，请重新核对');
      return apply(update);
    }
    async function apply(update,afterLine=S.selection.line){
      if(!update&&!onStage().length)throw Error('请先勾选要上场的容器或添加效果');
      if(!update){
        const original=st.templates.find(t=>t.id===st.selectedTemplate);
        const extra={...st.doc.extra,实例编号:crypto.randomUUID()};
        if(original)extra.模板来源={编号:original.id,名称:original.name,版本:sourceVersion(original.line)};
        const resolved=[];
        for(const l of onStage())if(l.extra?.素材绑定){
          const src=boundSource(l,l.extra.素材绑定);
          if(!src||src==='NA')throw Error(`「${l.name}」找不到绑定的素材，请指定角色或改用固定素材`);
          resolved.push([l,src]);
        }
        checkedLine({...projection(),extra});cacheLinked();st.doc.extra=extra;
        for(const [l,src] of resolved)l.src=src;
      }
      const raw=checkedLine(projection()),lines=MW.lines();let idx=clamp(afterLine||1,0,lines.length);
      if(update){
        flushLinked(true);
        if(st.instance&&(st.instance.warning||!MW.locateRef(st.instance.ref)))return motion.conflict(st.instance);
        if(!st.instance)throw Error('原行不可用，已保护草稿。');
        leaveFrame();MW.toast('演出已应用到第 '+st.instance.line+' 行','ok');return;
      }else{
        while(idx>0&&/^(?:#e\b|<at>)/.test(lines[idx-1].trim()))idx--;
      }
      const owner=S.doc, template=st.doc;
      const p=MW.mutateScript(a=>{a.splice(idx,0,raw);return a;},'插入演出模板',{select:idx+1,edits:[{op:'insert',at:idx,lines:raw.split('\n')}]});
      st.instance=connect(idx+1,raw);render();
      await p;
      if(owner!==S.doc||template!==st.doc)return;
      MW.selectLine(idx+1,{seek:true});MW.toast(`已插入第 ${idx+1} 行，后续调整保留在演出台，点击应用后更新剧本`,'ok');
    }
    function choose(accept,read){
      const input=document.createElement('input');input.type='file';input.accept=accept;
      input.onchange=()=>{const f=input.files[0];if(f)read(f).catch(error);};input.click();
    }
    function upload(l){
      const video=l.type==='视频';
      choose(video?'video/mp4,video/webm,.mov':'image/png,image/jpeg,image/webp',async file=>{
        const path=await MW.Casting.store(file,video);
        if(!st.doc.layers.includes(l)||l.lock)return;
        stop();remember();if(l.extra)delete l.extra.素材绑定;l.src=path;l.sourceName=file.name;l.dy=0;if(video){st.videos=(await MW.api.perfVideos()).videos||[];}
        render();MW.toast('素材已替换，关键帧保持不变','ok');
      });
    }
    function editBattle(createNew){
      const board=createNew?null:current()?.extra?.battleLog?current():st.doc.layers.find(l=>l.extra?.battleLog);
      stop();return MW.BattleWorkspace.open(board);
    }
    // 只查询可继续的原层。切到战斗模式不克隆草稿，也不新建战斗。
    function currentBattle(){
      const layer=current();
      if(!Array.isArray(layer?.extra?.battleLog?.moves)||layer.lock)return null;
      if(st.instance&&(st.instance.warning||MW.locateRef(st.instance.ref)!==S.selection.line||MW.getLine(S.selection.line)!==st.instance.raw))return null;
      return layer;
    }
    // Bind only after the explicit Continue click. Entering and leaving the
    // stage here would save an unwanted draft and dirty the newly opened file.
    function loadSavedBattle(line,raw){
      if(!S.doc||st.active||st.doc||S.mode!=='battle'||line!==S.selection.line||MW.getLine(line)!==raw||
        MW.EditWorkspace.draft||MW.EditWorkspace.state()&&drafts.has(workspaceKey()))return null;
      const ref=MW.lineRef(line,false);
      if(ref&&working.has(ref))return null;
      openLinked(line);
      return currentBattle();
    }
    // 仅在明确新建或编辑原层后才取得快照。新建传 null，永不复用旧日志。
    function battleSource(board){
      if(board?.lock)throw Error('请先解锁战棋场景层');
      const key=workspaceKey(),original=board?structuredClone(st.doc):null,sourceState=board&&draftText(st.doc);
      const origin=board&&st.instance,update=!!origin,rate=original?.fps||fps();
      const matches=()=>{
        if(!original)return true;
        const prior=!st.doc&&drafts.get(key);
        return sourceState!==null&&draftText(st.doc||prior?.doc)===sourceState&&(st.doc?st.instance:prior?.instance)===origin;
      };
      return {fps:rate,original,board,update,compare:desk.compare,matches,
        async commit(result,post,afterLine){
          const {doc:next,board:track,plan}=result,owner=S.doc,script=owner?.rgl;
          const currentOwner=()=>owner&&S.doc===owner&&owner.rgl===script&&workspaceKey()===key&&matches()&&fps()===rate;
          if(!plan.items.length)throw Error('先记录一次行动。');
          if(!currentOwner())throw Error('演出台原稿或帧率已变化，未覆盖原稿。请先核对演出台。');
          checkedLine(next);checkedLine(E.project(next));
          const prior=st.doc,priorState=st.doc&&draftText(st.doc);
          if(!original&&(MW.Composer.unsaved||!st.doc&&MW.EditWorkspace.draft)){
            if(!await desk.compare('切换到战斗演出？','演出台已有草稿。换稿后可在演出台撤销恢复，也可以取消，先保存模板。','切换草稿'))return false;
            if(!currentOwner())throw Error('当前剧本已变化，未覆盖原稿。');
          }
          if(post){
            if(track.off||track.hidden||!MW.Containers.enabled(track,next))throw Error('战棋层未上场或被隐藏，请先在演出台打开它。');
            const lines=MW.lines();let idx=clamp(afterLine||1,0,lines.length);
            while(idx>0&&/^(?:#e\b|<at>)/.test(lines[idx-1].trim()))idx--;
            const at=update?MW.locateRef(origin.ref):idx+1;
            if(update&&(!at||MW.getLine(at)!==origin.raw||origin.warning))throw Error('剧本原行有变化，已停止写入。');
            if(!await desk.compare('转到专业模式前核对',`${update?'更新':'新建'}第 ${at} 行 · ${plan.items.length} 次行动 · ${next.n} 帧\n${update?'只替换原来的演出行':'插入一段可编辑演出，其他剧本内容顺延'}。`,'确认并前往'))return false;
          }
          if(!currentOwner()||S.mode!=='battle')throw Error('当前剧本已变化，未覆盖原稿。');
          // 仅在用户确认后才接管演出台。其异步加载期间切模式、换工程或更改原稿都要取消写入。
          await MW.setMode('stage');
          if(!st.active||S.mode!=='stage'||!currentOwner()||prior&&(st.doc!==prior||draftText(st.doc)!==priorState)){
            if(S.mode==='stage'&&S.doc===owner)await MW.setMode('battle');
            throw Error('演出台未就绪或原稿已变化，战斗排演已保留。');
          }
          layout.reset();
          if(original){remember();st.doc=next;}
          else {replace(next);st.savedState='';}
          st.head=track.a;st.selected=track.id;st.selectedIds=new Set([track.id]);st.page='edit';st.compScope=track.parent||0;
          if(compTabs?.active()==='home')compTabs.openMain(st.doc.name);
          expanded.add(track.id);transformClosed.delete(track.id);st.tlCat='all';st.tlFilter='';st.inspTab='props';st.group='效果预设';
          render();keepDraft();
          if(post){
            await apply(update,afterLine);if(st.pendingWrite)await st.pendingWrite;
            const at=st.instance&&MW.locateRef(st.instance.ref);
            if(S.doc!==owner||!at||st.instance.warning||MW.getLine(at)!==st.instance.raw)throw Error('已保留演出台草稿，剧本原行不可用。');
            if(S.mode==='stage'&&st.doc===next){await MW.setMode('pro');if(S.doc===owner)MW.selectLine(at,{seek:true});}
          }else MW.toast('已放入演出台，点「应用到剧本」才写入剧本。','ok');
          return true;
        }
      };
    }

    return { adapted, checkedLine, save, reviewApply, apply, choose, upload, editBattle, currentBattle, loadSavedBattle, battleSource };
  }

  MW.Features.Composer.createComposerIO = createComposerIO;
})();
