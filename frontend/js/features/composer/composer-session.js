/* Layer: feature (composer)
 * Responsibility: Composer catalog loading, enter/exit/quick/edit/editTimeline lifecycle, template/preset openers, and suspend/resume.
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerSession(ctx) -> { applyCatalog, warmCatalogIdle, enter, exit, quick, edit, editTimeline, revealNeedle, editPickedKeys, suspend, resume, openTemplate, openPresetContainer }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerSession(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, A, E, PT, aeGraph, cacheLinked, cast, clearDropHints,
      compTabs, connect, defs, desk, drafts, error, follow, fps,
      fresh, fromTemplate, fxConsole, here, keepDraft, keyBench, layout, motion,
      openLinked, rack, remember, removeDragGhost, endDrag, render, replace, root, run,
      seek, stop, transformDefs, workspaceKey, adapted, propsTools,
      $,
      S, clamp,
    } = ctx;

    function applyCatalog(catalog,v){
      if(!catalog||!catalog.effects?.length)return false;
      st.cat=MW.Cine.extend(catalog);defs.clear();for(const f of st.cat.effects)defs.set(f.id,f);for(const [id,def] of transformDefs)defs.set(id,def);
      // 效果目录里「一直生效」的项会自动成为容器设置里的系统容器面板。
      MW.SystemPanels?.setCatalog(st.cat);
      st.templates=st.cat.items.filter(i=>i.kind==='template');if(v&&Array.isArray(v.videos))st.videos=v.videos;
      return true;
    }
    function warmCatalogIdle(){
      if(st.catalogWarmed||st.cat?.effects?.length)return;st.catalogWarmed=true;
      const run=()=>Promise.all([MW.api.perfCatalog(),MW.api.perfVideos().catch(()=>({}))]).then(([catalog,v])=>{if(!st.cat)applyCatalog(catalog,v);}).catch(()=>{st.catalogWarmed=false;});
      if(typeof requestIdleCallback==='function')requestIdleCallback(()=>run(),{timeout:2000});else setTimeout(run,1200);
    }
    setTimeout(warmCatalogIdle,900);
    function enter(){
      if(st.quickNext){st.quickNext=false;return;}
      if(st.active)return st.ready;
      if(!st.doc&&MW.EditWorkspace.state()&&drafts.has(workspaceKey()))resume(drafts.get(workspaceKey()));
      if(!st.doc&&MW.EditWorkspace?.draft)try{const d=MW.EditWorkspace.draft;st.doc=adapted(d.rgl);st.head=E.frame(d.head||0,st.doc.n);st.selected=d.selected;st.selectedTemplate=d.selectedTemplate||'';st.savedState=d.savedState||'';
        if(d.link){st.instance=connect(d.link.line,d.link.raw);st.instance.baseline=d.link.baseline;}
      }catch(e){error(e);}
      // 普通点击/切换进入演出台固定落在 AE 式启动台（继续编辑横条 + 三张主入口卡）；
      // 只有显式「进入演出台编辑」（editTimeline / 舞台内双击容器等）才直接打开时间轴。
      st.page='hub';compTabs?.activate('home');
      const request=++st.generation;st.active=true;document.body.dataset.cmPage=st.page;MW.Perf?.exit?.();MW.pause();MW.Dialogs.closeTour?.();document.body.dataset.composer='1';
      const paintStage=()=>{
        if(request!==st.generation||!st.active)return;
        if(fxConsole?.warm){
          const w=()=>{if(st.active)try{fxConsole.warm();}catch(_){}};
          if(typeof requestIdleCallback==='function')requestIdleCallback(w,{timeout:1500});else setTimeout(w,400);
        }
        const at=S.selection.line, here=MW.getLine(at);
        if(st.instance)follow();
        if(!st.doc&&/^\s*<compose>:/.test(here)){
          try{openLinked(at);}catch(e){error(e);}
        }
        if(!st.doc){if(S.mode==='stage')st.page='hub';document.body.dataset.cmPage=st.page;replace(fresh());}else{
          if(st.doc.fps!==fps()){st.head=E.frame(st.head*fps()/st.doc.fps,Math.round(st.doc.n*fps()/st.doc.fps));st.doc=adapted(E.encode(st.doc));}
          render();
        }
      };
      if(st.cat&&st.cat.effects?.length){
        // 目录已在内存（预热或上次进入）：当前帧微任务批次里立即画出界面秒切（同步点击处理只花几毫秒）；目录/视频列表后台静默刷新
        const runPaint=()=>{try{paintStage();}catch(e){exit();error(e);}};
        if(MW.scheduleModeRender)MW.scheduleModeRender(runPaint);else runPaint();
        st.ready=Promise.resolve();
        Promise.all([MW.api.perfCatalog(),MW.api.perfVideos().catch(()=>({}))]).then(([catalog,v])=>{
          if(request===st.generation&&st.active)applyCatalog(catalog,v);
        }).catch(()=>{});
        return st.ready;
      }
      st.ready=(async()=>{
        const [catalog,v]=await Promise.all([MW.api.perfCatalog(),MW.api.perfVideos().catch(()=>({}))]);
        if(request!==st.generation||!st.active)return;
        applyCatalog(catalog,v);
        paintStage();
      })().catch(e=>{if(request===st.generation&&st.active){exit();error(e);if(S.mode==='stage')MW.Perf?.enter?.();}});return st.ready;
    }
    function exit(){
      st.sorting=null;st.binDragActive=false;st.fxDragMeta=null;removeDragGhost();clearDropHints();
      layout.reset();aeGraph?.reset();keyBench.reset();desk.reset();if(st.drag)endDrag();motion.cancel();st.selectedPropKeys.clear();
      if(st.active&&st.doc){
        if(root.contains(document.activeElement))document.activeElement.blur();
        try{cacheLinked();}catch(e){error(e);}
        keepDraft();
      }
      ++st.generation;st.active=false;fxConsole?.close();MW.Cine.stop();st.drag=null;document.body.classList.remove('cm-scrubbing','cm-panning');stop();st.page='hub';delete document.body.dataset.cmPage;delete document.body.dataset.composer;A.releaseVideos();MW.Stage.invalidate();}
    async function quick(){
      if(S.mode!=='stage'){st.quickNext=true;await MW.setMode('stage');st.quickNext=false;}
      if(S.mode!=='stage')return;exit();await MW.Perf.enter();
    }
    async function edit(line,atFrame){
      const owner=S.doc,raw=MW.getLine(line);if(!['stage','avg'].includes(S.mode))await MW.setMode('stage');
      if(!['stage','avg'].includes(S.mode))return;
      // 从剧本/舞台入口点「演出台」先落在容器首页（#cmRack），不再直接跳进时间轴；要继续编辑时间轴由用户双击容器卡片或点「编辑时间轴」进入。
      if(st.active&&st.page==='edit')compTabs?.saveHead(compTabs.active(),st.head);
      await enter();if(st.active&&owner===S.doc)try{
        if(MW.getLine(line)===raw){
          openLinked(line);
          st.page='edit';st.group='效果预设';st.inspTab='fx';
          if(compTabs&&compTabs.active()==='home')compTabs.openMain(st.doc?.name||'主演出');
          if(Number.isFinite(atFrame))seek(atFrame);
          MW.selectLine(line,{seek:false});
          render();
        }
      }catch(e){error(e);}
    }
    /** 仅由「进入演出台编辑」右键入口调用：直接打开时间轴编辑页（不落在首页）。 */
    async function editTimeline(line,atFrame){
      const target=Math.max(1,Math.round(Number(line)||S.selection.line||1));
      const owner=S.doc,raw=MW.getLine(target)||'',isCompose=raw.trim().startsWith('<compose>:');
      if(S.mode!=='stage')await MW.setMode('stage');
      if(S.mode!=='stage')return;
      await enter();
      if(!st.active||owner!==S.doc)return;
      if(MW.getLine(target)!==raw)return;
      if(st.page==='edit')compTabs?.saveHead(compTabs.active(),st.head);
      try{
        if(isCompose){
          openLinked(target);
          if(!st.active)return;
        }else if(!st.doc){
          // 这一行还没有 <compose> 演出模板：开一份独立草稿，直接落到时间轴编辑页。
          replace(fresh());
          if(!st.active)return;
        }
        st.page='edit';st.group='效果预设';st.inspTab='fx';
        if(compTabs&&compTabs.active()==='home')compTabs.openMain((st.instance&&isCompose)?(st.doc?.name||'主演出'):'主演出');
        if(Number.isFinite(atFrame))st.head=clamp(Math.round(atFrame),0,(st.doc?.n||1)-1);
        MW.selectLine(target,{seek:false});
        render();
      }catch(e){error(e);}
    }
    function revealNeedle(){
      const rail=$('#cmTracks'), needle=$('#cmNeedle');if(!rail||!needle)return;
      const r=rail.getBoundingClientRect(),x=needle.getBoundingClientRect().left;
      const left=r.left+($('.cm-ruler .cm-label')?.offsetWidth||0)+12;
      if(x<left||x>r.right-12)rail.scrollLeft+=x-(left+r.right)/2;
    }
    function editPickedKeys(delta){
      try{
        const count=st.selectedPropKeys.size;
        st.selectedPropKeys=MW.Features.Composer.editPropertyKeys({doc:st.doc,selected:st.selectedPropKeys,root,tracks:PT,
          parse:propsTools().parseToken,delta,commit(){stop();remember();}});
        render();
        if(!delta)MW.toast(`已删除 ${count} 个属性关键帧，可撤销`,'ok',1300);
      }catch(e){MW.toast(e.message,'warn');}
    }
    function suspend(){
      keepDraft();
      const p={doc:st.doc,selected:st.selected,head:st.head,instance:st.instance,selectedTemplate:st.selectedTemplate,savedState:st.savedState,undoStack:st.undoStack,redoStack:st.redoStack,page:st.page,group:st.group,inspTab:st.inspTab,tlFilter:st.tlFilter,tlCat:st.tlCat,filter:st.filter,section:st.section,zoom:st.zoom,compScope:st.compScope,showShy:st.showShy,selectedIds:st.selectedIds};
      compTabs?.reset();cast.reset();st.doc=st.instance=null;st.selectedIds=new Set();st.undoStack=[];st.redoStack=[];st.selectedTemplate=st.savedState='';st.page='edit';rack.reset();return p;
    }
    function resume(p){
      ({doc:st.doc,selected:st.selected,selectedIds:st.selectedIds,head:st.head,instance:st.instance,selectedTemplate:st.selectedTemplate,savedState:st.savedState,undoStack:st.undoStack,redoStack:st.redoStack,page:st.page}=p);
      if(p.group)({group:st.group,inspTab:st.inspTab,tlFilter:st.tlFilter,tlCat:st.tlCat,filter:st.filter,section:st.section,zoom:st.zoom,compScope:st.compScope,showShy:st.showShy}=p);
      const fi=$('#cmTlFilter');if(fi)fi.value=st.tlFilter;
      rack.reset();
    }
    async function openTemplate(item) {
      if (!item) return;
      if (!st.active) await enter();
      if (!st.active) return;
      st.page = 'edit';
      replace(fromTemplate(item), !item.builtIn ? (item.id || '') : '');
      compTabs?.openMain(st.doc?.name || item.name || '主演出');
      render();
    }
    async function openPresetContainer(info) {
      const build = MW.Features && MW.Features.Perf && MW.Features.Perf.buildPresetContainer;
      if (!build || !info) return;
      const raw = build(Object.assign({ fps: (MW.S.tl && MW.S.tl.fps) || 30 }, info));
      if (!st.active) await enter();
      if (!st.active) return;
      st.page = 'edit';
      replace(raw, '');
      compTabs?.openMain(st.doc?.name || info.name || '主演出');
      render();
    }

    return { applyCatalog, warmCatalogIdle, enter, exit, quick, edit, editTimeline, revealNeedle, editPickedKeys, suspend, resume, openTemplate, openPresetContainer };
  }

  MW.Features.Composer.createComposerSession = createComposerSession;
})();
