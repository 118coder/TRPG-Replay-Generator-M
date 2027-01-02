/* 演出台：独立草稿 → 存模板 / 插入或更新单个剧本实例。操作历史不与剧本混用。 */
(function(MW){
  'use strict';
  const E=MW.SceneEngine, {esc,clamp,S,icon}=MW, A=MW.Stage.compositeTools;
  const root=document.getElementById('composer'), $=s=>root.querySelector(s);
  const Scrub=MW.Features.Composer.ScrubNumber;
  const AePanels=MW.Features.Composer.AePanels;
  const layout=MW.Features.Composer.createStageLayout(root);
  const StageHub=MW.Features.Composer.StageHub;
  const RackHall=MW.Features.Composer.RackHall;
  let tplTab='all', tplSysGroup='all', tplQuery='';
  const compTabs=MW.Features.Composer.createCompTabs({esc,icon});
  const aeTools=MW.Features.Composer.createAeToolstrip({esc,icon,onTool(){aeTools.syncViewport(root);},onOverlay(){aeTools.syncViewport(root);},onAction(cmd){run(cmd);}});
  const aeGraph=MW.Features.Composer.createAeGraphEditor({esc,E,PT:MW.Features?.Scene?.PropTracks,getDefs:()=>defs,getLocalEffects:id=>localEffects(id),getWorkArea:d=>aeOps.getWorkArea(d),remember:(...a)=>remember(...a),stop:(...a)=>stop(...a),seed:(desc,t)=>propsTools().seed(desc,t),selectedKeys:()=>selectedPropKeys,onSeek(t){seek(t,false);},onPreview(){sync();},onRefresh(){renderGraph();},onChange(){render();}});
  const aeOps=MW.Features.Composer.createAeTimelineOps({E,PT:MW.Features?.Scene?.PropTracks,clamp,esc});
  let aeFxPanel=null, aeMenu=null;
  const tplPreview=MW.Features.Composer.createTemplatePreview({esc,icon,E,sources,isSlot:l=>MW.Containers.isSlot(l),Scrub,onApply(customDoc,meta){
    stop();replace(customDoc,meta&&meta.mode==='open'&&!meta.builtIn?(meta.id||''):'');
    page='edit';group='效果预设';inspTab='fx';render();
    MW.toast(`已载入模板「${meta?.name||customDoc.name}」`,'ok',2200);
  },onLayerCommit(updated){
    if(!doc||!updated)return;
    const idx=doc.layers.findIndex(x=>x.id===updated.id);
    if(idx<0)return;
    stop();remember();doc.layers[idx]=updated;selected=updated.id;render();
    MW.toast(`已替换「${updated.name}」素材与位置参数`,'ok',1800);
  }});
  const layerGroups=MW.Features.Composer.createLayerGroups({esc,icon,E});
  const fxConsole=MW.Features.Composer.createFxConsole({
    esc,icon,getCatalog:()=>cat,getMotionPresets:()=>AePanels?.motionPresets||[],getUserPresets:()=>aeFxPanel?.userPresets()||[],
    getTarget:()=>{const cur=current();if(cur&&cur.type!=='效果'&&cur.type!=='音效')return cur;if(cur?.type==='效果'&&cur.target)return doc?.layers.find(x=>x.id===cur.target)||null;return doc?onStage().find(x=>!['效果','音效'].includes(x.type)&&!x.lock)||null:null;},
    onApply(entry){
      if(!doc||!entry)return;
      if(entry.kind==='adjustLayer')return run('adjustLayer');
      if(entry.kind==='memoryStack')return run('memoryStack');
      if(entry.kind==='shaderStack')return run('shaderStack:'+String(entry.id||'').replace(/^stack\./,''));
      if(entry.kind==='motion')return run('motionPreset:'+entry.id.replace(/^motion\./,''));
      if(entry.kind==='mine')return run('mine:'+entry.idx);
      if(entry.kind==='userPreset')return run('userPreset:'+entry.presetId);
      if(entry.kind==='color'){
        const cur=current();
        const owner=(cur&&cur.type!=='效果'&&cur.type!=='音效')?cur:(cur?.type==='效果'&&cur.target?doc.layers.find(x=>x.id===cur.target):null)||onStage().find(x=>!['效果','音效'].includes(x.type)&&!x.lock);
        if(!owner||owner.lock)throw Error('请先选中一个未锁定的角色/背景/视频图层');
        selected=owner.id;selectedIds=new Set([owner.id]);
        return run('adjust:'+entry.id);
      }
      return run('fx:'+entry.id);
    },
  });
  aeFxPanel=MW.Features.Composer.createAeEffectsPanel({
    esc,icon,getCatalog:()=>cat,getMotionPresets:()=>AePanels?.motionPresets||[],
    initials:s=>fxConsole?.initials?fxConsole.initials(s):String(s||'').toLowerCase(),
  });
  aeMenu=MW.Features.Composer.createAeMenubar({
    esc,getDoc:()=>doc,getCatalog:()=>cat,
    getUserPresets:()=>aeFxPanel?.userPresets()||[],
    getMotionPresets:()=>AePanels?.motionPresets||[],
    onApplyUserPreset:id=>run('userPreset:'+id),
    onCmd:c=>runUI(c),
    getState:()=>{
      const cur=current(),owner=cur?.type==='效果'?(doc?.layers.find(x=>x.id===cur.target)||cur):cur;
      const tNow=doc?now():0;
      return {
        page,layer:cur,canUndo:!!undoStack.length,canRedo:!!redoStack.length,
        canSplit:!!(cur&&!cur.lock&&cur.type!=='组合'&&tNow>cur.a&&tNow<cur.b-1),
        hasCopiedKey:!!copiedKey,hasCopiedFx:!!copiedFx,
        fxCount:owner?localEffects(owner.id).length:0,
        workArea:aeOps?.getWorkArea(doc),
        overlays:aeTools?.overlays()||{},
        ghost:false,timeFmt,previewRes,playSpeed,showShy,
        tlFiltered:!!(tlFilter.trim()||tlCat!=='all'),
        selectedTemplate,linked:!!instance,
      };
    },
    onApplyCompSettings(cfg){
      if(!doc||!cfg)return;
      stop();remember();
      doc.name=cfg.name||doc.name;
      doc.avoid=cfg.avoid;
      if(cfg.workArea)aeOps?.setWorkArea(doc,cfg.workArea.in,cfg.workArea.out);
      else aeOps?.setWorkArea(doc,null,null);
      if(cfg.frames&&cfg.frames!==doc.n){render();motion.resize(cfg.frames);return;}
      render();MW.toast('已更新合成设置','ok',1500);
    },
  });
  const layerOrder=MW.Features.Composer.layerOrder;
  let sorting=null;
  function placeLayers(picked,primary,action,target){
    // 容器页没有时间轴，不能照着上一份演出留下的隐藏 DOM 重排。
    const visible=page==='edit'?visibleDisplayOrder():doc.layers.map(l=>l.id).reverse();
    const next=layerOrder.plan(doc,visible,picked,action,target);
    if(!next)return;
    stop();remember();doc.layers=next;selected=primary;selectedIds=new Set(picked);selectedPropKeys.clear();
    render();
    const sc=$('#cmTracks'),row=page==='edit'&&sc?.querySelector(`[data-row="${primary}"]`);
    if(row){
      const bounds=sc.getBoundingClientRect(),r=row.getBoundingClientRect();
      const top=bounds.top+(sc.querySelector('.cm-ruler')?.offsetHeight||0);
      if(r.top<top)sc.scrollTop+=r.top-top;else if(r.bottom>bounds.bottom)sc.scrollTop+=r.bottom-bounds.bottom;
    }
    MW.toast(`已调整 ${picked.length} 个图层的顺序`,'ok',1100);
  }
  let binDragActive=false, fxDragMeta=null, dragGhostEl=null, lastClipTap={id:0,t:0,x:0,y:0}, compScope=0, selectedIds=new Set();
  function syncSelIds(){if(selected&&!selectedIds.has(selected)){selectedIds.clear();selectedIds.add(selected);}for(const id of [...selectedIds])if(!doc?.layers.some(x=>x.id===id))selectedIds.delete(id);}
  function pickedIds(fallbackId){syncSelIds();if(fallbackId&&!selectedIds.has(fallbackId))return [fallbackId];return selectedIds.size?[...selectedIds]:(fallbackId?[fallbackId]:(selected?[selected]:[]));}
  // Use the same folded, filtered order the operator actually sees, including folder rows.
  function visibleDisplayOrder(){
    return [...root.querySelectorAll('#cmTracks .cm-layer-row[data-row]')].map(row=>+row.dataset.row);
  }
  function cycleLayer(dir){
    const ids=visibleDisplayOrder();
    if(!ids.length)return MW.toast('没有匹配的图层，按 Esc 清除搜索','warn',1400);
    const i=ids.indexOf(selected);
    selected=ids[i<0?(dir<0?ids.length-1:0):(i+dir+ids.length)%ids.length];
    stop();selectedIds=new Set([selected]);selectedPropKeys.clear();
    inspector();timeline();sync();
    $(`[data-row="${selected}"]`)?.scrollIntoView({block:'nearest',inline:'nearest'});
    $('#cmTlFilter')?.focus({preventScroll:true});
  }
  let tplHoverRaf=0, tplHoverCard=null, tplRepaintTimer=0;
  const tplDocCache=new Map();
  let showFxRows=false, binFilter='', mediaBin=null;
  let timeFmt='sec', previewRes=1, playSpeed=1, showShy=true, tlFilter='', tlCat='all', copiedFx=null, selectedPropKeys=new Set();
  try{timeFmt=localStorage.getItem('mw.ae.timeFmt')||'sec';previewRes=Number(localStorage.getItem('mw.ae.previewRes'))||1;playSpeed=Number(localStorage.getItem('mw.ae.playSpeed'))||1;}catch{}
  if(!['sec','tc','frame'].includes(timeFmt))timeFmt='sec';
  if(![1,0.5,0.25].includes(previewRes))previewRes=1;
  if(![0.25,0.5,1,2].includes(playSpeed))playSpeed=1;
  let previewBuf=null, previewBufCtx=null;
  function fmtTime(f){return aeOps?aeOps.formatTime(f,doc?.fps||30,timeFmt):`${((f||0)/(doc?.fps||30)).toFixed(2)}s`;}
  function applyFxEntryToLayer(rawId,targetLayer){
    const id=String(rawId||'');if(!id||!doc)return;
    const isColor=!!MW.Cine?.adjustments?.has(id)||id.startsWith('color.');
    if(targetLayer&&!targetLayer.lock&&!['效果','音效'].includes(targetLayer.type)){
      selected=targetLayer.id;selectedIds=new Set([targetLayer.id]);
      if(isColor)return run('adjust:'+id);
    }
    return run('fx:'+id);
  }
  function applyPreset(d,target,preset){
    if(preset.hasAnim&&Array.isArray(preset.keys)&&preset.keys.length){
      target.keys=structuredClone(preset.keys).map(k=>({...k,t:clamp(Math.round(k.t),target.a,Math.max(target.a,target.b-1)),kid:E.newId('key')}));
    }
    if(preset.hasAnim&&preset.animTracks){
      target.extra=target.extra||{};target.extra.animTracks=structuredClone(preset.animTracks);
    }
    for(const fxRaw of preset.effects||[]){
      if(d.layers.length>=256)break;
      const fx=make(d,'效果','',target.a,target.b,fxRaw.fx,fxRaw.name);
      fx.target=target.id;fx.p=structuredClone(fxRaw.p||{});fx.hidden=!!fxRaw.hidden;
      fx.keys=Array.isArray(fxRaw.keys)&&fxRaw.keys.length?structuredClone(fxRaw.keys):[E.numKey(target.a)];
      if(fxRaw.extra)fx.extra=structuredClone(fxRaw.extra);
    }
  }
  function applyUserPreset(presetId,targetLayer){
    const preset=aeFxPanel?.getPreset(presetId);if(!preset||!doc)return;
    const target=(targetLayer&&!targetLayer.lock?targetLayer:null)||current();
    if(!target||target.lock)throw Error('请先选中一个未锁定的目标图层');
    stop();remember();
    applyPreset(doc,target,preset);
    selected=target.id;selectedIds=new Set([target.id]);inspTab='fx';
    render();MW.toast(`已应用动画预设「${preset.name}」`,'ok',1800);
  }
  function exportCurrentFramePng(){
    if(!doc)return;
    const cv=document.createElement('canvas');cv.width=1920;cv.height=1080;
    E.render(cv.getContext('2d'),doc,head,false);
    cv.toBlob(blob=>{
      if(!blob)return MW.toast('导出 PNG 失败','warn');
      const a=document.createElement('a');a.href=URL.createObjectURL(blob);
      a.download=`${(doc.name||'frame').replace(/[\\/:*?"<>|]/g,'_')}_f${now()}.png`;
      a.click();setTimeout(()=>URL.revokeObjectURL(a.href),3000);
      MW.toast(`已导出第 ${now()} 帧 PNG`,'ok',1500);
    },'image/png');
  }
  function nextSolidName(){let i=1;while(doc.layers.some(l=>l.name===`纯色图层 ${i}`))i++;return `纯色图层 ${i}`;}
  function nextNullName(){let i=1;while(doc.layers.some(l=>l.name===`空对象 ${i}`))i++;return `空对象 ${i}`;}
  function openTemplatePreview(item,mode='reuse'){
    if(!item||!tplPreview){if(item){stop();replace(fromTemplate(item),mode==='open'&&!item.builtIn?(item.id||''):'');render();}return;}
    stop();tplPreview.open(fromTemplate(item),{id:item.id||'',name:item.name||'未命名模板',builtIn:!!item.builtIn,mode});
  }
  function renderToolstrip(){const bar=$('#cmToolStrip');if(!bar||!aeTools||!doc)return;bar.innerHTML=aeTools.html({focus:layout.focused,res:`${S.tl?.width||1920}×${S.tl?.height||1080}`,fps:doc.fps,dur:displayTime(doc.n)+'s',layers:onStage().length});aeTools.syncViewport(root);}
  function renderGraph(){const pane=$('#cmGraphPane'),btnG=$('#cmGraphBtn');if(btnG)btnG.classList.toggle('on',!!aeGraph?.isOpen());if(pane&&aeGraph){aeGraph.render(pane,doc,current(),now());$('#cmTracks')?.classList.toggle('cm-graph-dim',aeGraph.isOpen());}}
  const ico={组合:'boxes',场景:'image',角色:'user',常驻立绘:'pin',视频:'film',音效:'audio-lines',文字:'text',效果:'sparkle'};
  const isSolidLayer=l=>l?.type==='场景'&&/^#[0-9a-f]{6}$/i.test(String(l.src||''));
  // 翻转收口为「预设效果」：不再散落在图层按钮上，统一作为独立效果图层（type='效果'）挂到时间轴。
  const transformDefs=new Map([
    ['transform.flipX',{id:'transform.flipX',group:'transform',tag:'transform',kind:'flip',name:'水平翻转',doc:'作为独立效果图层水平镜像绘制顺序位于本层下方的全部画面；可单独启停、排序与裁剪时间区间。',timing:'persist',macroParams:[],params:[]}],
    ['transform.flipY',{id:'transform.flipY',group:'transform',tag:'transform',kind:'flip',name:'垂直翻转',doc:'作为独立效果图层垂直镜像绘制顺序位于本层下方的全部画面；可单独启停、排序与裁剪时间区间。',timing:'persist',macroParams:[],params:[]}],
  ]);
  const btn=(act,label,id='',cls='',tip='')=>{const plain=String(label==null?'':label).replace(/<[^>]*>/g,'').trim();const t=tip||plain;return `<button type="button" data-cm="${act}" class="${cls}" title="${esc(t)}" aria-label="${esc(plain||tip)}">${id?icon(id):''}${label}</button>`;};
  const opt=(v,label,cur)=>`<option value="${esc(v)}" ${String(v)===String(cur)?'selected':''}>${esc(label)}</option>`;
  const opts=(list,cur)=>list.map(v=>Array.isArray(v)?opt(v[0],v[1],cur):opt(v,v,cur)).join('');
  let page='hub';const onStage=()=>doc.layers.filter(l=>MW.Containers.enabled(l,doc));
  const fxFolded=new Set(),fxExpanded=new Set(),libClosed=new Set();
  mediaBin=MW.Features.Composer.createMediaBin({esc,icon,sources,closedSet:libClosed});
  const view={zoom:1,x:0,y:0};
  let scrubActive=false,skipNextRemember=false,spaceDown=false,spaceUsed=false,suppressChange=false;
  let doc, selected, head=0, active=false, playing=false, loop=true, origin=0, zoom=1, drag=null, busy=false;
  let once=false;
  let group='效果预设', inspTab='fx', section='全部', filter='', cat, templates=[],videos=[], instance=null, selectedTemplate='', quickNext=false;
  let boxes=[], undoStack=[], redoStack=[], dirty=false, generation=0, savedState='', copiedKey;
  const defs=new Map(), fps=()=>Math.max(1,S.tl?.fps||30), current=()=>doc?.layers.find(l=>l.id===selected);
  const displayTime=t=>(t/doc.fps).toFixed(2),timePos=t=>100*t/Math.max(1,doc.n-1);
  const EASE_ORDER=['平滑','加速','减速','匀速','保持','急停','弹跳'];
  const EASE_LABELS={平滑:'缓入缓出（Easy Ease）',加速:'缓入（Ease In）',减速:'缓出（Ease Out）',匀速:'线性（Linear）',保持:'保持（Hold）',急停:'急停（Snap）',弹跳:'弹跳（Bounce）'};
  const EASE_KEYS={平滑:'F9',加速:'Shift+F9',减速:'Ctrl+Shift+F9'};
  function easeMenuItems(key){
    const names=[...EASE_ORDER,...Object.keys(E.curves).filter(name=>!EASE_ORDER.includes(name))].filter(name=>name in E.curves);
    const cur=key.e||'平滑';
    return names.map(name=>({
      label:(cur===name?'✓ ':'')+(EASE_LABELS[name]||name),
      icon:'sparkle',
      kbd:EASE_KEYS[name]||'',
      action:()=>{if(key.e===name&&key.slopeIn==null&&key.slopeOut==null)return;remember();delete key.slopeIn;delete key.slopeOut;key.e=name;render();MW.toast('已切换缓动：'+(EASE_LABELS[name]||name),'ok',1200);}
    }));
  }
  const now=()=>E.frame(head,doc.n), here=l=>clamp(now(),l.a,l.b-1), hasKey=l=>l.keys.some(k=>k.t===now());
  const mark=()=>{dirty=true;};
  const PT=MW.Features?.Scene?.PropTracks;
  const expanded=new Set(), transformClosed=new Set();
  let propTools=null;
  function propsTools(){
    return propTools||(propTools=MW.Features.Composer.createTimelineProps({esc,E,PT,defs,localEffects,timePos,displayTime,selected:()=>selected}));
  }
  function ownerToken(arg){const cut=String(arg).indexOf(':');if(cut<0)return {};return {owner:doc?.layers.find(l=>l.id===+arg.slice(0,cut)),token:arg.slice(cut+1)};}
  function clipTracks(l,a,b){
    if(!PT||!l)return;
    const drops=[];
    PT.eachTrack(l,(track,prop,param)=>{const kept=track.keys.filter(k=>k.t>=a&&k.t<b);if(kept.length)track.keys=kept;else drops.push([prop,param]);});
    for(const [prop,param] of drops)PT.remove(l,prop,param);
  }
  const error=e=>{console.error('[composer.error]',e&&e.stack||e);MW.toast(e.message||String(e),'warn');};
  const nameOf=line=>MW.ShowSyntax?.composeInfo(line)?.name||'';
  const nextId=d=>Math.max(0,...d.layers.map(l=>l.id),...(d.lineups||[]).flatMap(x=>x.ids))+1;
  const builtInVideo='@builtin/impact.webm';
  function sources(type){
    const items=[],add=(src,name)=>{if(src&&!items.some(([k])=>k===src))items.push([src,name]);};
    const m=S.summary||{};
    if(type==='音效'){
      for(const name of ['重击','铃音','掠过','脚步'])add('tone:'+name,name+' · 内置');
      for(const key of m.mediaByType?.Audio||[])add(key,key);
    }else if(type==='场景'){
      for(const key of m.mediaByType?.Background||[])add(key,key);
      for(const p of [['bg:street','雪夜街道'],['bg:hall','宅邸大厅'],['bg:study','书房'],['bg:window','窗前'],['bg:library','古籍书阁'],['bg:forest','迷雾森林'],['bg:shrine','和风神社'],['bg:tavern','暮色酒馆'],['bg:hospital','废旧医院'],['bg:train','夜行列车'],['bg:classroom','夕阳教室'],['bg:court','庄严法庭'],['bg:cathedral','彩窗教堂'],['bg:harbor','雾港码头'],['bg:office','深夜侦探社'],['bg:attic','阴森阁楼'],['bg:dungeon','地下石牢'],['bg:rooftop','黄昏天台'],['bg:cemetery','月夜墓园'],['bg:museum','深夜博物馆'],['bg:observatory','星空天文台'],['bg:bamboo','月下竹林'],['bg:castle','古堡悬崖'],['bg:bridge','雾夜石拱桥'],['bg:subway','末班地铁站'],['bg:lab','秘密地下实验室'],['bg:bazaar','灯笼夜市'],['bg:ocean','深海舷窗'],['black','纯黑'],['white','纯白']])add(...p);
    }else if(type==='视频'){
      add(builtInVideo,'冲击光环 · 内置');for(const v of videos)add(v.path,v.name);
    }else{
      for(const c of m.characters||[]){
        const v=c.portraits?.[c.subtype]||c.portraits?.default||m.mediaAssets?.[c.animation];
        if(v&&v!=='NA')add(v,`${c.name} · ${c.subtype==='default'?'默认':c.subtype}`);
      }
      for(const key of m.mediaByType?.Animation||[])add(key,key);
      for(const p of [['bai-normal','小白 · 默认'],['bai-angry','小白 · 生气'],['hei-normal','小黑 · 默认'],['hei-cold','小黑 · 冷淡']])add(...p);
    }
    // 已上传过的图片可以直接用于同一模板内的其他容器，无需反复选文件。
    if(['角色','场景','常驻立绘'].includes(type))for(const l of doc?.layers||[]){
      if(['角色','场景','常驻立绘'].includes(l.type)&&l.src.startsWith('@texture/'))add(l.src,`已导入 · ${l.name}`);
    }
    return items;
  }
  const working = new WeakMap(),drafts=new WeakMap();
  // History snapshots of one project share a workspace, never a title or a filesystem path.
  const workspaceKey=()=>{const state=MW.EditWorkspace.ensure();return state.history[state.active+'Key']??={};};
  // 界面状态不是保存操作：编码失败不能阻断重绘或退出。严格保存/应用仍须通过内核校验。
  let draftWarning='';
  function draftText(source){
    try{return E.encode(source);}catch{return null;}
  }
  /* ---------------- 关键帧录制：拖拽即关键帧 ----------------
   * 开始录制 = 关掉循环并从当前播放头开始播放；随后直接在预览画布拖动元件（拖动不会暂停播放），
   * 位置/缩放/旋转按实时播放头写入逐属性关键帧（x/y/s/r/o；旧联合关键帧动作先迁移成属性轨道，
   * 与码表 seed 同语义），不透明度等数值在检查器调整时也会打点。
   * 停止录制（再点按钮 / 播放到结尾 / 任何打断播放的操作 / Esc）后自动精简冗余关键帧，效果不变。 */
  let rec=null; // {touched:Set(layerId), uniq:Set('layer|prop@t')}
  const isNullLayer=l=>l.type==='组合'&&!!l.extra?.nullObject;
  let bypassLayerId=0, splitCompare=null, splitBuf=null;
  const regionKindList=[['fixed','固定时长'],['stretch','可伸缩'],['loop','循环'],['wait','等待'],['enter','入场'],['stay','停留'],['exit','退场']];
  const { hubStats, renderHubPage, createFreshComp, renderTemplatesPage } = MW.Features.Composer.createComposerPages({
    $, esc, icon, btn, E, StageHub, RackHall, compTabs,
    getState: () => ({ doc, templates, savedState, selectedTemplate, instance, head, tplTab, tplSysGroup, tplQuery }),
    setState: (patch) => {
      if ('page' in patch) page = patch.page;
      if ('group' in patch) group = patch.group;
      if ('inspTab' in patch) inspTab = patch.inspTab;
    },
    draftText, displayTime, getTplDoc: (...a) => getTplDoc(...a), nameOf, stop: (...a) => stop(...a), fresh: (...a) => fresh(...a), make: (...a) => make(...a), replace: (...a) => replace(...a), render,
    stopTplHover: () => stopTplHover(),
    paintTemplateCards: (host) => paintTemplateCards(host),
    startTplHover: (cardEl) => startTplHover(cardEl),
    getTplHoverCard: () => tplHoverCard,
  });
  function render(){
    if(!active||!doc||!cat)return;
    mark();
    mount();root.querySelectorAll('#swGuide').forEach(el=>el.remove());document.body.dataset.cmPage=page;toolbar();
    MW.Atelier.locator();MW.Atelier.drawer();
    if(page==='hub'){renderHubPage();return;}
    if(page==='rack'){rack.refresh();return;}
    if(page==='templates'){renderTemplatesPage();return;}
    if(!onStage().includes(current()))selected=onStage().find(l=>l.type==='角色')?.id??onStage().at(-1)?.id;
    const guard=$('[data-cm=avoid]'),on=doc.avoid!==false;
    guard.setAttribute('aria-pressed',String(on));guard.classList.toggle('on',on);
    guard.textContent=on?'角色避让':'自由叠放';guard.setAttribute('aria-label',guard.textContent);
    library();inspector();timeline();sync();
  }
  function openPage(next){
    stop();A.releaseVideos();
    if(next==='script'){exit();MW.setMode('avg');return;}
    if(next==='hub'){
      if(page==='edit')compTabs?.saveHead(compTabs.active(),head);
      compTabs?.activate('home');page='hub';render();return;
    }
    if(next==='rack'){
      if(page==='edit')compTabs?.saveHead(compTabs.active(),head);
      compTabs?.activate('home');page='rack';render();return;
    }
    if(next==='templates'){
      if(page==='edit')compTabs?.saveHead(compTabs.active(),head);
      compTabs?.activate('home');page='templates';render();return;
    }
    if(next==='edit'){
      group='效果预设';inspTab='fx';
      if(!compTabs||compTabs.active()==='home'){
        compTabs?.openMain(doc?.name||'主演出');
      }
    }
    page=next;render();
  }
  // 容器设置空态模板：直接在当前草稿里补容器，随后由容器设置刷新卡片并记一次撤销。
  function template(kind){
    if(kind==='battle'){replace(fresh(true));return -1;}
    const d=doc;if(!d)return 0;
    const isSlot=l=>MW.Containers.isSlot(l);
    const before=d.layers.length;
    remember();
    try{
      const firstBg=()=>sources('场景')[0]?.[0]||'bg:street';
      const addBg=()=>{if(!d.layers.some(l=>isSlot(l)&&l.type==='场景'))make(d,'场景',firstBg());};
      if(kind==='dialog'){
        addBg();
        if(!d.layers.some(l=>l.type==='角色'&&isSlot(l)))make(d,'角色','bai-normal');
        if(!d.layers.some(l=>l.type==='文字'&&isSlot(l)))make(d,'文字','第一句台词',0,d.n,'text.title','台词');
      }else if(kind==='standing'){
        addBg();
        if(!d.layers.some(l=>l.type==='常驻立绘'&&isSlot(l))){const l=make(d,'常驻立绘','bai-normal',0,d.n,'','常驻立绘');l.off=false;}
      }else if(kind==='fromScript'){
        const m=MW.S.summary||{};
        addBg();
        const chars=(m.characters||[]).slice(0,3);let added=0;
        for(const c of chars){
          const anim=c.portraits?.[c.subtype]||c.portraits?.default||m.mediaAssets?.[c.animation];
          if(!anim||anim==='NA')continue;
          if(d.layers.some(l=>l.type==='角色'&&isSlot(l)&&l.src===anim))continue;
          const l=make(d,'角色',anim,0,d.n,'',(c.name||'角色')+'容器');l.name=(c.name||'角色')+'容器';l.off=false;added++;
        }
        if(!added&&!d.layers.some(l=>l.type==='角色'&&isSlot(l)))make(d,'角色','bai-normal');
        const aud=(m.mediaByType?.Audio||[])[0];
        if(aud&&!d.layers.some(l=>l.type==='音效'&&isSlot(l)&&l.src===aud))make(d,'音效',aud,0,d.n,'','剧本音效');
      }else{
        undoStack.pop();return 0;
      }
      const added=d.layers.length-before;
      if(!added){undoStack.pop();return 0;}
      return added;
    }catch(e){undoStack.pop();throw e;}
  }
  const rack=MW.Containers.create({root,icon,ico,btn,opts,sources,doc:()=>doc,select: (...a) => select(...a),upload: (...a) => upload(...a),open:openPage,
    templates:()=>templates,
    useTemplate(item){if(!item)return;openTemplatePreview(item,'reuse');},
    newFromContainer(l){
      if(!l)return;
      stop();
      const d=fresh(false);
      d.name=`${l.name||'新演出'}`;
      const copy=MW.clone(l);
      copy.id=(d.layers.reduce((m,x)=>Math.max(m,x.id||0),0))+1;
      copy.off=false;copy.target=0;copy.parent=0;
      d.layers.push(copy);
      replace(d);selected=copy.id;page='edit';group='效果预设';inspTab='fx';
      compTabs?.openMain(doc.name||'主演出');render();
      MW.toast(`已基于「${l.name}」新建演出`,'ok',1800);
    },
    decorate:()=>cast.decorateCards(),onPanel:()=>{cast.panel();motion.rackGuide();},used:l=>motion.used(l),
    template,
    seek:(at)=>{if(doc)seek(clamp(Math.round(at),0,doc.n-1),false);},
    change(fn){
      remember();fn();
      // 输入框失焦时不要重建整条工具栏，否则紧接着的保存/切页点击会丢失。
      const st=$('.cm-state');
      if(st){st.textContent='有修改';st.dataset.state='dirty';}
      MW.$('#undoBtn').disabled=false;MW.$('#redoBtn').disabled=true;
    },
    add(type){
      remember();const src=type==='视频'?builtInVideo:type==='场景'?'bg:hall':type==='文字'?'在这里写文字':'';
      const l=make(doc,type,src,0,type==='视频'?Math.min(doc.n,Math.max(1,Math.round(.7*doc.fps))):doc.n,type==='文字'?'text.title':'');
      l.off=true;toolbar();return l;
    },
    clone(l){remember();const c=E.duplicate(doc,l,true);toolbar();return c;},
    remove(l){if(l.lock)throw Error('请先在时间轴解锁');remember();doc.layers=doc.layers.filter(x=>x!==l&&x.target!==l.id);toolbar();}
  });
  const desk=MW.Features.Composer.createStageWorkbench({root,E,PT,make:(...a)=>make(...a),current,head:now,mark,seek:(...a)=>seek(...a),inspector:(...a)=>inspector(...a),render,remember:(...a)=>remember(...a),snapshot:(...a)=>snapshot(...a),commit:(...a)=>commitSnapshot(...a),
    selected:()=>selected,picked:()=>pickedIds(selected),doc:()=>doc,defs:()=>defs,panels:AePanels,ops:aeOps,
    item:i=>cat?.items?.[i],preset:id=>aeFxPanel?.getPreset(id),insert:(...a)=>insertEffect(...a),applyPreset,
    ready:()=>active&&doc&&page==='edit'&&!playing&&!drag,active:()=>active,
    position(l,values){const at=head;try{if(rec)recKey(l,values);else keyframe(l,values,here(l));}finally{head=at;}},
    locate(l,t,expand=false,token=''){tlFilter='';tlCat='all';showShy=true;showFxRows=true;
      if(expand){expanded.add(l.id);transformClosed.delete(l.id);inspTab='props';keyBench.clearSolo();aeGraph?.toggle(false);}
      if(page!=='edit'){page='edit';render();}select(l,t);
      if(expand){
        const row=token&&root.querySelector(`[data-prop-row="${CSS.escape(l.id+':'+token)}"]`);
        const target=row||root.querySelector(`[data-row="${CSS.escape(String(l.id))}"]`);
        target?.scrollIntoView({block:'nearest',inline:'nearest'});
        const dot=target?.querySelector(`[data-prop-key="${t}"],[data-key="${t}"],[data-flip-key="${t}"]`);
        (dot||row?.querySelector('.cm-prop-val'))?.focus({preventScroll:false});
      }}
  });
  const keyBench=MW.Features.Composer.createKeyWorkbench({root,E,PT,tools:propsTools,doc:()=>doc,
    selection:()=>selectedPropKeys,setSelection:ids=>{selectedPropKeys=ids;},head:now,redraw:render,
    commit(){stop();remember();},remove:()=>editPickedKeys(0),resetValue:(...a)=>setTrackValue(...a),timeline:(...a)=>timeline(...a),
    graph(only,id,token){
      const source=id?[`${id}|${token}`]:[...selectedPropKeys];
      aeGraph?.filter?.(only?source:[]);aeGraph?.toggle(true);renderGraph();
    }});
  const cast=MW.Casting.create({root,doc:()=>doc,remember:(...a)=>remember(...a),make:(...a)=>make(...a),replace:(...a)=>replace(...a),sources,render,stop:(...a)=>stop(...a),head:now,rack});
  const motion=MW.MotionTools.create({root,doc:()=>doc,head:now,current,onStage,seek:(...a)=>seek(...a),stop:(...a)=>stop(...a),play:(...a)=>play(...a),run,render,mark,remember:(...a)=>remember(...a),cast,snapshot:(...a)=>snapshot(...a),commitSnapshot:(...a)=>commitSnapshot(...a),flush:(...a)=>keepDraft(...a),
    timeline(){timeline();sync();},setHead(t){head=t;},acceptRemote(link,raw){
      if(instance!==link)return;
      // 先保留可撤回的独立副本，用户明确选择后才用剧本重建联动。
      const local=snapshot();local.instance=null;
      link.baseline=E.encode(projection());link.raw='';follow();undoStack.push(local);render();
    }});
  const cmState = {
    get binDragActive() { return binDragActive; }, set binDragActive(v) { binDragActive = v; },
    get busy() { return busy; }, set busy(v) { busy = v; },
    get catalogWarmed() { return catalogWarmed; }, set catalogWarmed(v) { catalogWarmed = v; },
    get fxDragMeta() { return fxDragMeta; }, set fxDragMeta(v) { fxDragMeta = v; },
    get generation() { return generation; }, set generation(v) { generation = v; },
    get lastClipTap() { return lastClipTap; }, set lastClipTap(v) { lastClipTap = v; },
    get pendingWrite() { return pendingWrite; }, set pendingWrite(v) { pendingWrite = v; },
    get propTools() { return propTools; }, set propTools(v) { propTools = v; },
    get quickNext() { return quickNext; }, set quickNext(v) { quickNext = v; },
    get sorting() { return sorting; }, set sorting(v) { sorting = v; },
    get videos() { return videos; }, set videos(v) { videos = v; },
    get active() { return active; }, set active(v) { active = v; },
    get aeFxPanel() { return aeFxPanel; }, set aeFxPanel(v) { aeFxPanel = v; },
    get aeMenu() { return aeMenu; }, set aeMenu(v) { aeMenu = v; },
    get binFilter() { return binFilter; }, set binFilter(v) { binFilter = v; },
    get boxes() { return boxes; }, set boxes(v) { boxes = v; },
    get bypassLayerId() { return bypassLayerId; }, set bypassLayerId(v) { bypassLayerId = v; },
    get cat() { return cat; }, set cat(v) { cat = v; },
    get compScope() { return compScope; }, set compScope(v) { compScope = v; },
    get dirty() { return dirty; }, set dirty(v) { dirty = v; },
    get doc() { return doc; }, set doc(v) { doc = v; },
    get draftWarning() { return draftWarning; }, set draftWarning(v) { draftWarning = v; },
    get drag() { return drag; }, set drag(v) { drag = v; },
    get dragGhostEl() { return dragGhostEl; }, set dragGhostEl(v) { dragGhostEl = v; },
    get filter() { return filter; }, set filter(v) { filter = v; },
    get group() { return group; }, set group(v) { group = v; },
    get head() { return head; }, set head(v) { head = v; },
    get inspTab() { return inspTab; }, set inspTab(v) { inspTab = v; },
    get instance() { return instance; }, set instance(v) { instance = v; },
    get loop() { return loop; }, set loop(v) { loop = v; },
    get mediaBin() { return mediaBin; }, set mediaBin(v) { mediaBin = v; },
    get once() { return once; }, set once(v) { once = v; },
    get origin() { return origin; }, set origin(v) { origin = v; },
    get page() { return page; }, set page(v) { page = v; },
    get playSpeed() { return playSpeed; }, set playSpeed(v) { playSpeed = v; },
    get playing() { return playing; }, set playing(v) { playing = v; },
    get previewBuf() { return previewBuf; }, set previewBuf(v) { previewBuf = v; },
    get previewBufCtx() { return previewBufCtx; }, set previewBufCtx(v) { previewBufCtx = v; },
    get previewRes() { return previewRes; }, set previewRes(v) { previewRes = v; },
    get rec() { return rec; }, set rec(v) { rec = v; },
    get redoStack() { return redoStack; }, set redoStack(v) { redoStack = v; },
    get savedState() { return savedState; }, set savedState(v) { savedState = v; },
    get scrubActive() { return scrubActive; }, set scrubActive(v) { scrubActive = v; },
    get section() { return section; }, set section(v) { section = v; },
    get selected() { return selected; }, set selected(v) { selected = v; },
    get selectedIds() { return selectedIds; }, set selectedIds(v) { selectedIds = v; },
    get selectedPropKeys() { return selectedPropKeys; }, set selectedPropKeys(v) { selectedPropKeys = v; },
    get selectedTemplate() { return selectedTemplate; }, set selectedTemplate(v) { selectedTemplate = v; },
    get showFxRows() { return showFxRows; }, set showFxRows(v) { showFxRows = v; },
    get showShy() { return showShy; }, set showShy(v) { showShy = v; },
    get skipNextRemember() { return skipNextRemember; }, set skipNextRemember(v) { skipNextRemember = v; },
    get spaceDown() { return spaceDown; }, set spaceDown(v) { spaceDown = v; },
    get spaceUsed() { return spaceUsed; }, set spaceUsed(v) { spaceUsed = v; },
    get splitBuf() { return splitBuf; }, set splitBuf(v) { splitBuf = v; },
    get splitCompare() { return splitCompare; }, set splitCompare(v) { splitCompare = v; },
    get suppressChange() { return suppressChange; }, set suppressChange(v) { suppressChange = v; },
    get templates() { return templates; }, set templates(v) { templates = v; },
    get timeFmt() { return timeFmt; }, set timeFmt(v) { timeFmt = v; },
    get tlCat() { return tlCat; }, set tlCat(v) { tlCat = v; },
    get tlFilter() { return tlFilter; }, set tlFilter(v) { tlFilter = v; },
    get tplHoverCard() { return tplHoverCard; }, set tplHoverCard(v) { tplHoverCard = v; },
    get tplHoverRaf() { return tplHoverRaf; }, set tplHoverRaf(v) { tplHoverRaf = v; },
    get tplRepaintTimer() { return tplRepaintTimer; }, set tplRepaintTimer(v) { tplRepaintTimer = v; },
    get undoStack() { return undoStack; }, set undoStack(v) { undoStack = v; },
    get zoom() { return zoom; }, set zoom(v) { zoom = v; },
  };
  const { removeDragGhost, makeDragGhost, clearDropHints, setDropPill, stopTplHover, getTplDoc, paintSingleTplCanvas, paintTemplateCards, startTplHover, insertAtPlacement } = MW.Features.Composer.createComposerTplCards({
    MW,
    st: cmState,
    E,
    builtInVideo,
    layerGroups,
    make: (...a) => make(...a),
    now,
    opt,
    remember: (...a) => remember(...a),
    render,
    root,
    stop: (...a) => stop(...a),
    tplDocCache,
    key: (...a) => key(...a),
    nextNullName: (...a) => nextNullName(...a),
    nextSolidName: (...a) => nextSolidName(...a),
    sync: (...a) => sync(...a),
    tick: (...a) => tick(...a),
    timeline: (...a) => timeline(...a),
    $,
    esc,
    clamp,
  });
  const { projection, make, fresh, keepDraft, cacheLinked, connect, paintLink, pauseLink, follow, flushLinked, openLinked, leaveFrame, snapshot, commitSnapshot, remember, history, replace, insertEffect, add, backLayer, stop, seek, play } = MW.Features.Composer.createComposerDocOps({
    MW,
    st: cmState,
    E,
    aeGraph,
    aeOps,
    builtInVideo,
    compTabs,
    current,
    defs,
    desk,
    drafts,
    error,
    expanded,
    fps,
    inspector: (...a) => inspector(...a),
    keyBench,
    mark,
    motion,
    nextId,
    now,
    rack,
    render,
    select: (...a) => select(...a),
    transformClosed,
    working,
    workspaceKey,
    adapted: (...a) => adapted(...a),
    checkedLine: (...a) => checkedLine(...a),
    draftText: (...a) => draftText(...a),
    exit: (...a) => exit(...a),
    key: (...a) => key(...a),
    recEnd: (...a) => recEnd(...a),
    sync: (...a) => sync(...a),
    $,
    S,
  });
  const { recBegin, recEnd, recThin, recKey, select, keyframe, setTrackValue, setFxParamValue, applyScrubPreview, bindScrub, removeBaseKey, checkNullRemoval, removeNull, moveLayer, trim, applyView, drawMotionPath, draw, tick } = MW.Features.Composer.createComposerKeyframes({
    MW,
    st: cmState,
    A,
    E,
    PT,
    Scrub,
    aeOps,
    current,
    desk,
    here,
    inspector: (...a) => inspector(...a),
    motion,
    now,
    play,
    remember: (...a) => remember(...a),
    render,
    root,
    seek,
    stop: (...a) => stop(...a),
    view,
    clipTracks: (...a) => clipTracks(...a),
    keepDraft: (...a) => keepDraft(...a),
    key: (...a) => key(...a),
    propsTools: (...a) => propsTools(...a),
    sync: (...a) => sync(...a),
    timeline: (...a) => timeline(...a),
    $,
    clamp,
  });
  const { sync, sourceVersion, fromTemplate, originLabel, renderMenuBar, toolbar, slotThumb, charOfSlot, slotTreeHTML, library, effectList, localEffects, isEmptyAdjustLayer, fxStackOf, adjustmentStack } = MW.Features.Composer.createComposerLibrary({
    MW,
    st: cmState,
    AePanels,
    E,
    PT,
    aeGraph,
    btn,
    current,
    defs,
    desk,
    displayTime,
    fxExpanded,
    fxFolded,
    hasKey,
    ico,
    icon,
    isSolidLayer,
    layout,
    libClosed,
    mark,
    motion,
    now,
    onStage,
    opts,
    root,
    timePos,
    adapted: (...a) => adapted(...a),
    draftText: (...a) => draftText(...a),
    fmtTime: (...a) => fmtTime(...a),
    key: (...a) => key(...a),
    paintLink: (...a) => paintLink(...a),
    propsTools: (...a) => propsTools(...a),
    renderTabs: (...a) => renderTabs(...a),
    renderToolstrip: (...a) => renderToolstrip(...a),
    $,
    S,
    esc,
  });
  const { slotBindings, boundSource, templatePanels, inspector, hydrateColorLab, applyAutoLevels, exportLutCube, applyLutFile, fxMissingNotice, mount, layerHasAnim } = MW.Features.Composer.createComposerInspector({
    MW,
    st: cmState,
    PT,
    btn,
    current,
    defs,
    desk,
    ico,
    icon,
    isSolidLayer,
    layout,
    onStage,
    opts,
    regionKindList,
    remember: (...a) => remember(...a),
    render,
    root,
    sources,
    stop: (...a) => stop(...a),
    adjustmentStack: (...a) => adjustmentStack(...a),
    checkedLine: (...a) => checkedLine(...a),
    draw: (...a) => draw(...a),
    fxStackOf: (...a) => fxStackOf(...a),
    key: (...a) => key(...a),
    localEffects: (...a) => localEffects(...a),
    originLabel: (...a) => originLabel(...a),
    $,
    S,
    esc,
  });
  const { timeline, renderTabs, openCompTab, activateComp, switchComp } = MW.Features.Composer.createComposerTimelineUI({
    MW,
    st: cmState,
    E,
    aeOps,
    btn,
    compTabs,
    displayTime,
    expanded,
    here,
    ico,
    icon,
    isSolidLayer,
    keyBench,
    layerGroups,
    motion,
    now,
    onStage,
    opts,
    render,
    root,
    run,
    timePos,
    transformClosed,
    fmtTime: (...a) => fmtTime(...a),
    key: (...a) => key(...a),
    layerHasAnim: (...a) => layerHasAnim(...a),
    localEffects: (...a) => localEffects(...a),
    propsTools: (...a) => propsTools(...a),
    renderGraph: (...a) => renderGraph(...a),
    syncSelIds: (...a) => syncSelIds(...a),
    $,
    esc,
    clamp,
  });
  const { key } = MW.Features.Composer.createComposerKeys({
    MW,
    st: cmState,
    PT,
    aeGraph,
    aeOps,
    aeTools,
    current,
    expanded,
    fxConsole,
    keyBench,
    layout,
    motion,
    onStage,
    rack,
    root,
    run,
    seek,
    transformClosed,
    cycleLayer: (...a) => cycleLayer(...a),
    editPickedKeys: (...a) => editPickedKeys(...a),
    endDrag: (...a) => endDrag(...a),
    library: (...a) => library(...a),
    openPage: (...a) => openPage(...a),
    recEnd: (...a) => recEnd(...a),
    resizeTimeline: (...a) => resizeTimeline(...a),
    revealNeedle: (...a) => revealNeedle(...a),
    sync: (...a) => sync(...a),
    timeline: (...a) => timeline(...a),
    $,
    clamp,
  });
  function resizeTimeline(delta){
    if(!delta)root.style.removeProperty('--cm-height');
    else root.style.setProperty('--cm-height',clamp($('.cm-bottom').offsetHeight+delta,148,Math.max(150,root.clientHeight-270))+'px');
    sync();
  }
  const { bindPointer, endDrag } = MW.Features.Composer.createComposerPointer({
    MW,
    st: cmState,
    E,
    PT,
    add,
    aeOps,
    aeTools,
    applyView,
    commitSnapshot,
    current,
    desk,
    draw,
    here,
    inspector: (...a) => inspector(...a),
    keepDraft,
    key,
    keyBench,
    keyframe,
    motion,
    moveLayer,
    now,
    openCompTab,
    recKey,
    remember: (...a) => remember(...a),
    render,
    root,
    run,
    seek,
    snapshot,
    stop: (...a) => stop(...a),
    sync,
    timeline,
    tplPreview,
    trim,
    view,
    propsTools: (...a) => propsTools(...a),
    resizeTimeline: (...a) => resizeTimeline(...a),
    $,
    clamp,
  });
  bindPointer();
  const cmState2 = {
    get active() { return active; }, set active(v) { active = v; },
    get binDragActive() { return binDragActive; }, set binDragActive(v) { binDragActive = v; },
    get cat() { return cat; }, set cat(v) { cat = v; },
    get catalogWarmed() { return catalogWarmed; }, set catalogWarmed(v) { catalogWarmed = v; },
    get compScope() { return compScope; }, set compScope(v) { compScope = v; },
    get doc() { return doc; }, set doc(v) { doc = v; },
    get drag() { return drag; }, set drag(v) { drag = v; },
    get filter() { return filter; }, set filter(v) { filter = v; },
    get fxDragMeta() { return fxDragMeta; }, set fxDragMeta(v) { fxDragMeta = v; },
    get generation() { return generation; }, set generation(v) { generation = v; },
    get group() { return group; }, set group(v) { group = v; },
    get head() { return head; }, set head(v) { head = v; },
    get inspTab() { return inspTab; }, set inspTab(v) { inspTab = v; },
    get instance() { return instance; }, set instance(v) { instance = v; },
    get origin() { return origin; }, set origin(v) { origin = v; },
    get page() { return page; }, set page(v) { page = v; },
    get quickNext() { return quickNext; }, set quickNext(v) { quickNext = v; },
    get ready() { return ready; }, set ready(v) { ready = v; },
    get redoStack() { return redoStack; }, set redoStack(v) { redoStack = v; },
    get savedState() { return savedState; }, set savedState(v) { savedState = v; },
    get section() { return section; }, set section(v) { section = v; },
    get selected() { return selected; }, set selected(v) { selected = v; },
    get selectedIds() { return selectedIds; }, set selectedIds(v) { selectedIds = v; },
    get selectedPropKeys() { return selectedPropKeys; }, set selectedPropKeys(v) { selectedPropKeys = v; },
    get selectedTemplate() { return selectedTemplate; }, set selectedTemplate(v) { selectedTemplate = v; },
    get showShy() { return showShy; }, set showShy(v) { showShy = v; },
    get sorting() { return sorting; }, set sorting(v) { sorting = v; },
    get templates() { return templates; }, set templates(v) { templates = v; },
    get tlCat() { return tlCat; }, set tlCat(v) { tlCat = v; },
    get tlFilter() { return tlFilter; }, set tlFilter(v) { tlFilter = v; },
    get undoStack() { return undoStack; }, set undoStack(v) { undoStack = v; },
    get videos() { return videos; }, set videos(v) { videos = v; },
    get zoom() { return zoom; }, set zoom(v) { zoom = v; },
  };
  const { adapted, checkedLine, save, reviewApply, apply, choose, upload, editBattle, currentBattle, loadSavedBattle, battleSource } = MW.Features.Composer.createComposerIO({
    MW,
    st: cmState2,
    E,
    boundSource,
    cacheLinked,
    compTabs,
    connect,
    current,
    desk,
    drafts,
    error,
    expanded,
    flushLinked,
    fps,
    keepDraft,
    key,
    layout,
    leaveFrame,
    motion,
    onStage,
    openLinked,
    remember: (...a) => remember(...a),
    render,
    replace,
    seek,
    select: (...a) => select(...a),
    sourceVersion,
    stop: (...a) => stop(...a),
    transformClosed,
    working,
    workspaceKey,
    draftText: (...a) => draftText(...a),
    template: (...a) => template(...a),
    projection: (...a) => projection(...a),
    S,
    clamp,
  });
  const { applyCatalog, warmCatalogIdle, enter, exit, quick, edit, editTimeline, revealNeedle, editPickedKeys, suspend, resume, openTemplate, openPresetContainer } = MW.Features.Composer.createComposerSession({
    MW,
    st: cmState2,
    A,
    E,
    PT,
    aeGraph,
    cacheLinked,
    cast,
    clearDropHints,
    compTabs,
    connect,
    defs,
    desk,
    drafts,
    error,
    follow,
    fps,
    fresh,
    fromTemplate,
    fxConsole,
    here,
    keepDraft,
    keyBench,
    layout,
    motion,
    openLinked,
    rack,
    remember: (...a) => remember(...a),
    removeDragGhost,
    endDrag: (...a) => endDrag(...a),
    render,
    replace,
    root,
    run,
    seek,
    stop: (...a) => stop(...a),
    transformDefs,
    workspaceKey,
    adapted: (...a) => adapted(...a),
    propsTools: (...a) => propsTools(...a),
    $,
    S,
    clamp,
  });
  /* ---------------- 动作命令分发（实现见 features/composer/composer-actions.js） ---------------- */
  const { action } = MW.Features.Composer.createComposerActions({
    MW, $, root, esc, E, A, PT, AePanels, StageHub, clamp, draw,
    EASE_LABELS, regionKindList, builtInVideo, view,
    expanded, transformClosed, fxFolded, fxExpanded, libClosed,
    defs, onStage, fps, current, now, here, hasKey, mark,
    propsTools, ownerToken, nextId, visibleDisplayOrder, pickedIds,
    placeLayers, applyFxEntryToLayer, applyUserPreset, exportCurrentFramePng,
    openTemplatePreview, renderGraph, applyLutFile, localEffects,
    isNullLayer, checkNullRemoval, removeNull, moveLayer, trim,
    layerHasAnim, insertAtPlacement, timeline, inspector, library, sync,
    render, stop, remember, seek, keyframe, add, edit, editBattle,
    openPage, openCompTab, switchComp, activateComp, createFreshComp,
    renderTemplatesPage, quick, cacheLinked, replace, fresh, make,
    fromTemplate, reviewApply, apply, choose, adapted, checkedLine,
    save, play, recBegin, applyView, history, revealNeedle, upload, select,
    aeGraph, aeOps, aeTools, tplPreview, layerGroups, fxConsole, compTabs,
    desk, keyBench, cast, motion, rack, layout,
    st: {
      get active() { return active; }, set active(v) { active = v; },
      get aeFxPanel() { return aeFxPanel; }, set aeFxPanel(v) { aeFxPanel = v; },
      get aeMenu() { return aeMenu; }, set aeMenu(v) { aeMenu = v; },
      get boxes() { return boxes; }, set boxes(v) { boxes = v; },
      get cat() { return cat; }, set cat(v) { cat = v; },
      get compScope() { return compScope; }, set compScope(v) { compScope = v; },
      get copiedFx() { return copiedFx; }, set copiedFx(v) { copiedFx = v; },
      get copiedKey() { return copiedKey; }, set copiedKey(v) { copiedKey = v; },
      get dirty() { return dirty; }, set dirty(v) { dirty = v; },
      get doc() { return doc; }, set doc(v) { doc = v; },
      get group() { return group; }, set group(v) { group = v; },
      get head() { return head; }, set head(v) { head = v; },
      get inspTab() { return inspTab; }, set inspTab(v) { inspTab = v; },
      get instance() { return instance; }, set instance(v) { instance = v; },
      get loop() { return loop; }, set loop(v) { loop = v; },
      get mediaBin() { return mediaBin; }, set mediaBin(v) { mediaBin = v; },
      get origin() { return origin; }, set origin(v) { origin = v; },
      get page() { return page; }, set page(v) { page = v; },
      get playSpeed() { return playSpeed; }, set playSpeed(v) { playSpeed = v; },
      get playing() { return playing; }, set playing(v) { playing = v; },
      get previewRes() { return previewRes; }, set previewRes(v) { previewRes = v; },
      get selected() { return selected; }, set selected(v) { selected = v; },
      get selectedIds() { return selectedIds; }, set selectedIds(v) { selectedIds = v; },
      get selectedPropKeys() { return selectedPropKeys; }, set selectedPropKeys(v) { selectedPropKeys = v; },
      get selectedTemplate() { return selectedTemplate; }, set selectedTemplate(v) { selectedTemplate = v; },
      get showFxRows() { return showFxRows; }, set showFxRows(v) { showFxRows = v; },
      get showShy() { return showShy; }, set showShy(v) { showShy = v; },
      get templates() { return templates; }, set templates(v) { templates = v; },
      get timeFmt() { return timeFmt; }, set timeFmt(v) { timeFmt = v; },
      get tlCat() { return tlCat; }, set tlCat(v) { tlCat = v; },
      get tlFilter() { return tlFilter; }, set tlFilter(v) { tlFilter = v; },
      get tplQuery() { return tplQuery; }, set tplQuery(v) { tplQuery = v; },
      get tplSysGroup() { return tplSysGroup; }, set tplSysGroup(v) { tplSysGroup = v; },
      get tplTab() { return tplTab; }, set tplTab(v) { tplTab = v; },
      get zoom() { return zoom; }, set zoom(v) { zoom = v; },
    },
  });
  function runUI(a){return run(a==='apply'||a==='update'?'review:'+a:a);}
  function run(a){
    if(!doc)return;
    const isAsyncModal=/^(?:save|saveAs|apply|update|review|wrap|import|delete|precompose|unprecompose|wrapFolder|renameFolder|renameLayer|upload|lutImport|ungroup)\b/.test(String(a||''));
    if(isAsyncModal&&busy)return;
    if(isAsyncModal)busy=true;
    try{
      const res=action(a);
      return Promise.resolve(res).catch(error).finally(()=>{if(isAsyncModal)busy=false;});
    }catch(err){if(isAsyncModal)busy=false;error(err);}
  }
  const { bindDnd } = MW.Features.Composer.createComposerDnd({
    MW,
    st: cmState,
    clearDropHints,
    current,
    desk,
    error,
    here,
    insertAtPlacement,
    layerOrder,
    makeDragGhost,
    now,
    remember: (...a) => remember(...a),
    removeDragGhost,
    render,
    root,
    run,
    seek,
    select: (...a) => select(...a),
    setDropPill,
    applyFxEntryToLayer: (...a) => applyFxEntryToLayer(...a),
    applyUserPreset: (...a) => applyUserPreset(...a),
    pickedIds: (...a) => pickedIds(...a),
    placeLayers: (...a) => placeLayers(...a),
    visibleDisplayOrder: (...a) => visibleDisplayOrder(...a),
    $,
  });
  bindDnd();
  const { bindEvents } = MW.Features.Composer.createComposerEvents({
    MW,
    st: cmState,
    E,
    PT,
    Scrub,
    action,
    easeMenuItems: (...a) => easeMenuItems(...a),
    applyView,
    backLayer,
    bindScrub,
    boundSource,
    current,
    desk,
    displayTime,
    effectList,
    error,
    here,
    icon,
    inspector: (...a) => inspector(...a),
    key,
    keyBench,
    keyframe,
    layerGroups,
    library,
    localEffects,
    motion,
    now,
    play,
    recKey,
    remember: (...a) => remember(...a),
    removeBaseKey,
    render,
    renderTemplatesPage,
    root,
    run,
    seek,
    select: (...a) => select(...a),
    setFxParamValue,
    setTrackValue,
    stop: (...a) => stop(...a),
    sync,
    timeline,
    trim,
    view,
    applyFxEntryToLayer: (...a) => applyFxEntryToLayer(...a),
    choose: (...a) => choose(...a),
    editPickedKeys: (...a) => editPickedKeys(...a),
    history: (...a) => history(...a),
    pickedIds: (...a) => pickedIds(...a),
    propsTools: (...a) => propsTools(...a),
    runUI: (...a) => runUI(...a),
    visibleDisplayOrder: (...a) => visibleDisplayOrder(...a),
    $,
    clamp,
  });
  bindEvents();
  let ready;
  let catalogWarmed=false;
  let pendingWrite=null;
  MW.Composer={stop,recBegin:()=>recBegin(),recEnd:()=>recEnd(),get recording(){return !!(rec&&rec.uniq!==undefined&&rec);},get recStats(){return rec?{keys:rec.uniq.size,layers:rec.touched.size}:null;},currentBattle,loadSavedBattle,battleSource,persistDraft:()=>keepDraft(true),stackRecipe(recipe,after=false,preview){
    if(!doc||!recipe)throw Error('请先打开演出台和模板');
    const at=after?Math.max(0,...doc.layers.filter(l=>!l.off).map(l=>l.b)):now();
    const draft=MW.ShowRecipes.stack(doc,recipe,{at,preview,selected:current()?.id});checkedLine(draft);
    stop();remember();doc=draft;selected=doc.layers.at(-1)?.id;head=E.frame(at,doc.n);page='edit';document.body.dataset.cmPage=page;keepDraft();render();
  },reflow(){if(active&&doc&&page==='edit'&&$('#cmTracks')){desk.check();timeline();sync();}},suspend,resume,run,get layer(){return current();},get onStage(){return doc?projection():null;},get active(){return active;},get linkedLine(){return instance&&!instance.warning?MW.locateRef(instance.ref):0;},get pending(){return pendingWrite;},get doc(){return doc;},get head(){return head;},get unsaved(){if(!doc)return false;const text=draftText(doc);return text===null||(text!==savedState&&text!==instance?.raw);},get canUndo(){return !!undoStack.length;},get canRedo(){return !!redoStack.length;},enter,exit,quick,edit,editTimeline,openTemplate,openPresetContainer,key,tick,undo:()=>history(),redo:()=>history(false),search(q){if(!cat)return;group='效果预设';section='全部';filter=q;page='edit';render();}};
})(window.MW);

