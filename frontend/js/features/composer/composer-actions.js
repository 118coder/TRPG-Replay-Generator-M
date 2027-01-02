/* Layer: feature (composer)
 * Responsibility: Composer command/action dispatch (`action`) handling timeline, layer, effect, template, precompose, folder, and playback commands.
 * Depends on: injected ctx (live `state` accessors + helpers) from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerActions(ctx) -> { action }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerActions(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, $, root, esc, E, A, PT, AePanels, StageHub, clamp, draw,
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
    } = ctx;

    async function action(a){
      // 只按第一个冒号切分：后面的参数里允许再带冒号（如 sysSpeaker:编号:座位）。
      const cut=a.indexOf(':'),cmd=cut<0?a:a.slice(0,cut),arg=cut<0?'':a.slice(cut+1),i=+arg,l=st.doc.layers.find(x=>x.id===i)||current();
      if(st.page==='edit'&&['remove','removeSelected'].includes(cmd)&&l){
        const ids=cmd==='removeSelected'?pickedIds(l.id):[l.id],visible=new Set(visibleDisplayOrder());
        if(ids.some(id=>!visible.has(id)))throw Error('目标图层不在当前列表里，请先清除筛选或展开图层');
        if(ids.some(id=>st.doc.layers.find(layer=>layer.id===id)?.lock))throw Error('选区含锁定图层，未删除');
      }
      if(cmd==='expand'){
        if(!st.doc)return;const id=+arg;if(expanded.has(id))expanded.delete(id);else expanded.add(id);timeline();return;
      }
      if(cmd==='toggleTransform'&&st.doc){
        const id=+arg;if(transformClosed.has(id))transformClosed.delete(id);else transformClosed.add(id);timeline();sync();return;
      }
      if(cmd==='propPrev'||cmd==='propNext'){
        const cut2=arg.indexOf(':'),owner=st.doc.layers.find(x=>x.id===+arg.slice(0,cut2)),token=arg.slice(cut2+1);
        const parsed=propsTools().parseToken(token);if(!owner||!parsed)return;
        const desc=parsed.kind==='prop'?{kind:'prop',owner,prop:parsed.prop}:{kind:'param',owner,paramKey:parsed.paramKey};
        const times=propsTools().keyTimes(desc),at=now();
        const target=cmd==='propPrev'?[...times].reverse().find(t=>t<at):times.find(t=>t>at);
        if(target==null){MW.toast(cmd==='propPrev'?'已到该属性最前关键帧':'已到该属性最后关键帧','ok',1100);return;}
        seek(target,true);return;
      }
      if(cmd==='stopwatch'&&st.doc&&PT){
        const {owner,token}=ownerToken(arg),parsed=propsTools().parseToken(token);
        if(!owner||owner.lock||!parsed)return;
        const desc=parsed.kind==='prop'?{kind:'prop',owner,prop:parsed.prop}:{kind:'param',owner,paramKey:parsed.paramKey};
        const label=parsed.kind==='prop'?({x:'位置 X',y:'位置 Y',s:'缩放',r:'旋转',o:'不透明度'}[parsed.prop]||parsed.prop):parsed.paramKey;
        const animated=propsTools().isAnimated(desc);
        stop();remember();
        if(animated)propsTools().freeze(desc,now());else propsTools().seed(desc,now());
        render();
        MW.toast(animated?`已关闭「${label}」关键帧动画（保留当前值）`:`已开启「${label}」关键帧动画：移动播放头改数值会自动打第 2 个点；也可点 ◆ 直接在当前帧打点`,'ok',animated?1500:2800);return;
      }
      if(cmd==='propKey'&&st.doc&&PT){
        const {owner,token}=ownerToken(arg),parsed=propsTools().parseToken(token);
        if(!owner||owner.lock||!parsed)return;
        const desc=parsed.kind==='prop'?{kind:'prop',owner,prop:parsed.prop}:{kind:'param',owner,paramKey:parsed.paramKey};
        const label=parsed.kind==='prop'?({x:'位置 X',y:'位置 Y',s:'缩放',r:'旋转',o:'不透明度'}[parsed.prop]||parsed.prop):parsed.paramKey;
        const at=now(),before=propsTools().keyTimes(desc),had=before.includes(at),value=propsTools().valueOf(desc,at);
        stop();remember();
        // 未开动画时先 seed 建首点；旧联合关键帧则借 seed 迁移成逐属性轨道。
        propsTools().seed(desc,at);
        const prop=parsed.kind==='prop'?parsed.prop:null,pk=parsed.kind==='param'?parsed.paramKey:null;
        const track=PT.entryOf(owner,prop,pk);
        if(had){
          if(track&&track.keys.length>1)track.keys=track.keys.filter(k=>k.t!==at);
          if(!track||!track.keys.length||track.keys.length===1&&had&&!track.keys.some(k=>k.t!==at))propsTools().freeze(desc,at);
        }else{
          PT.setKey(owner,prop,pk,at,value,undefined,E.newId);
        }
        const after=propsTools().keyTimes(desc);
        render();
        const msg=had?(!after.length?`已移除「${label}」最后一个关键帧，动画关闭`:`已移除第 ${at} 帧关键帧（还剩 ${after.length} 个）`):`已在第 ${at} 帧为「${label}」打关键帧（共 ${after.length} 个）`;
        MW.toast(msg,'ok',1800);return;
      }
      if(cmd==='aeTool'&&aeTools){aeTools.setTool(arg);return;}
      if(cmd==='aeOv'&&aeTools){aeTools.toggleOverlay(arg);return;}
      if(cmd==='compSettings'&&st.aeMenu){st.aeMenu.openCompSettings();return;}
      if(cmd==='openFxConsole'&&fxConsole){fxConsole.open();return;}
      if(cmd==='particlePicker'&&st.page==='edit'){
        const source=st.doc,paused=st.playing?performance.now():null;
        const opened=MW.Features.Composer.openParticlePicker({
          effects:st.cat.effects,searchIndex:fxConsole?.match('particle',st.cat),fps:st.doc.fps,at:now(),layerId:nextId(st.doc),
          apply(id,p){
            if(!st.active||st.page!=='edit'||st.doc!==source)throw Error('演出已切换，请重新打开粒子预览');
            add('效果',id,p);
          },
          cancel(){
            if(paused!==null&&st.active&&st.page==='edit'&&st.doc===source){st.origin+=performance.now()-paused;st.playing=true;mark();}
          },
        });
        if(opened&&paused!==null)stop();
        return;
      }
      if(cmd==='addFxMenu'&&st.aeMenu){
        const btnEl=root.querySelector('[data-cm="addFxMenu"]');
        const r=btnEl?btnEl.getBoundingClientRect():{left:window.innerWidth-300,bottom:180};
        MW.showContext(r.left,r.bottom+4,st.aeMenu.buildEffectMenu(id=>applyFxEntryToLayer(id,current())));return;
      }
      if(cmd==='cycleTimeFmt'){
        const order=['sec','tc','frame'];st.timeFmt=order[(order.indexOf(st.timeFmt)+1)%order.length];
        try{localStorage.setItem('mw.ae.timeFmt',st.timeFmt);}catch{}timeline();sync();return;
      }
      if(cmd==='setTimeFmt'&&['sec','tc','frame'].includes(arg)){
        st.timeFmt=arg;try{localStorage.setItem('mw.ae.timeFmt',st.timeFmt);}catch{}timeline();sync();return;
      }
      if(cmd==='setRes'){
        const v=Number(arg);if([1,0.5,0.25].includes(v)){st.previewRes=v;try{localStorage.setItem('mw.ae.previewRes',String(v));}catch{}st.dirty=true;sync();draw();MW.toast(`预览分辨率：${v===1?'完整':v===0.5?'1/2':'1/4'}`,'ok',1100);}return;
      }
      if(cmd==='setSpeed'){
        const v=Number(arg);if([0.25,0.5,1,2].includes(v)){st.playSpeed=v;try{localStorage.setItem('mw.ae.playSpeed',String(v));}catch{}sync();MW.toast(`播放倍速：${v}×`,'ok',1100);}return;
      }
      if(cmd==='snapPng'){exportCurrentFramePng();return;}
      if(cmd==='seekFirst'){seek(0);return;}
      if(cmd==='seekLast'){seek(st.doc.n-1);return;}
      if(cmd==='tlCat'){st.tlCat=arg||'all';timeline();sync();return;}
      if(cmd==='clearTlFilter'){st.tlFilter='';st.tlCat='all';st.showShy=true;timeline();sync();$('#cmTlFilter')?.focus({preventScroll:true});return;}
      if(cmd==='toggleShyView'){st.showShy=!st.showShy;timeline();sync();return;}
      if(cmd==='toggleShy'&&st.doc){
        const t=st.doc.layers.find(x=>x.id===+arg)||current();if(!t)return;
        stop();remember();t.extra=t.extra||{};if(t.extra.shy)delete t.extra.shy;else t.extra.shy=true;timeline();sync();return;
      }
      if(cmd==='selectAllLayers'&&st.doc){
        const all=visibleDisplayOrder();st.selectedPropKeys.clear();
        if(!all.length)return MW.toast('没有可选图层','warn',1100);
        st.selectedIds=new Set(all);if(all.length&&!all.includes(st.selected))st.selected=all[0];timeline();inspector();sync();return;
      }
      if(cmd==='workStart'&&aeOps&&st.doc){
        stop();remember();const wa=aeOps.getWorkArea(st.doc);aeOps.setWorkArea(st.doc,now(),Math.max(now()+1,wa?wa.out:st.doc.n));render();MW.toast(`工作区起点：第 ${now()} 帧`,'ok',1200);return;
      }
      if(cmd==='workEnd'&&aeOps&&st.doc){
        stop();remember();const wa=aeOps.getWorkArea(st.doc);const out=clamp(now()+1,1,st.doc.n);aeOps.setWorkArea(st.doc,Math.min(out-1,wa?wa.in:0),out);render();MW.toast(`工作区终点：第 ${now()} 帧`,'ok',1200);return;
      }
      if(cmd==='clearWork'&&aeOps&&st.doc){stop();remember();aeOps.setWorkArea(st.doc,null,null);render();MW.toast('已清除工作区','ok',1100);return;}
      if(cmd==='trimCompWork'&&aeOps&&st.doc){
        const wa=aeOps.getWorkArea(st.doc);if(!wa)return;
        stop();remember();const shift=wa.in,len=Math.max(1,wa.out-wa.in);
        for(const ly of st.doc.layers){
          ly.a=clamp(ly.a-shift,0,len-1);ly.b=clamp(ly.b-shift,ly.a+1,len);
          if(Array.isArray(ly.keys))ly.keys=ly.keys.map(k=>({...k,t:clamp(k.t-shift,ly.a,ly.b-1)}));
          if(Array.isArray(ly.flipKeys))ly.flipKeys=ly.flipKeys.map(k=>({...k,t:clamp(k.t-shift,ly.a,ly.b-1)}));
          if(PT?.shift)PT.shift(ly,-shift);
        }
        if(Array.isArray(st.doc.markers))st.doc.markers=st.doc.markers.filter(m=>m.t>=wa.in&&m.t<wa.out).map(m=>({...m,t:m.t-shift}));
        st.doc.n=len;aeOps.setWorkArea(st.doc,null,null);st.head=clamp(st.head-shift,0,len-1);
        render();MW.toast(`已裁剪合成到工作区（${len} 帧）`,'ok',1800);return;
      }
      if(cmd==='revealAnimated'&&st.doc){
        let n=0;for(const ly of onStage()){if(layerHasAnim(ly)){expanded.add(ly.id);transformClosed.delete(ly.id);n++;}else expanded.delete(ly.id);}
        timeline();sync();MW.toast(n?`已展开 ${n} 个已动画图层`:'当前没有含动画关键帧的图层','ok',1400);return;
      }
      if(cmd==='revealEffects'&&st.doc){
        let n=0;for(const ly of onStage()){if(ly.type==='效果'||localEffects(ly.id).length){expanded.add(ly.id);n++;}}
        if(n)st.showFxRows=true;timeline();sync();MW.toast(n?`已展开 ${n} 个含效果图层`:'当前没有挂载效果的图层','ok',1400);return;
      }
      if(cmd==='binAsset'&&st.mediaBin&&st.doc){
        const parsed=st.mediaBin.parsePayload(arg);if(!parsed)return;
        insertAtPlacement(parsed.type,{targetId:st.selected||0,zone:'above',frame:now()},{src:parsed.src,name:parsed.name});return;
      }
      if(cmd==='userPreset'&&st.doc){applyUserPreset(arg,current());return;}
      if(cmd==='saveAnimPreset'&&st.aeFxPanel&&st.doc){
        const cur=current(),owner=cur?.type==='效果'?(st.doc.layers.find(x=>x.id===cur.target)||cur):cur;
        if(!owner)throw Error('请先选中一个图层');
        const fxList=owner.type==='效果'?[owner,...localEffects(owner.id).filter(f=>f!==owner)]:localEffects(owner.id);
        const name=await MW.native.prompt('动画预设名称（保存当前图层变换动画与局部效果堆栈）',`${owner.name} 预设`,'另存为动画预设');
        if(name==null)return;
        const saved=st.aeFxPanel.saveUserPreset(name,owner,fxList,layerHasAnim(owner));
        if(saved){st.group='效果预设';library();MW.toast(`已保存动画预设「${saved.name}」`,'ok',1800);}return;
      }
      if(cmd==='copyFx'&&st.doc){
        const cur=st.doc.layers.find(x=>x.id===+arg)||current();
        const owner=cur?.type==='效果'?(st.doc.layers.find(x=>x.id===cur.target)||cur):cur;
        if(!owner)return;
        const list=cur?.type==='效果'?[cur]:localEffects(owner.id);
        if(!list.length)return;
        st.copiedFx=list.map(f=>({fx:f.fx,name:f.name,p:structuredClone(f.p||{}),keys:structuredClone(f.keys||[]),extra:structuredClone(f.extra||{}),hidden:!!f.hidden}));
        MW.toast(`已复制 ${st.copiedFx.length} 个特效`,'ok',1300);return;
      }
      if(cmd==='pasteFx'&&st.doc){
        if(!st.copiedFx||!st.copiedFx.length)return;
        const cur=st.doc.layers.find(x=>x.id===+arg)||current();
        const target=cur?.type==='效果'?(st.doc.layers.find(x=>x.id===cur.target)||cur):cur;
        if(!target||target.lock)throw Error('请先选中一个未锁定的图层');
        stop();remember();
        for(const fRaw of st.copiedFx){
          if(st.doc.layers.length>=256)break;
          const f=make(st.doc,'效果','',target.a,target.b,fRaw.fx,fRaw.name);
          f.target=target.id;f.p=structuredClone(fRaw.p||{});f.hidden=!!fRaw.hidden;
          f.keys=Array.isArray(fRaw.keys)&&fRaw.keys.length?structuredClone(fRaw.keys):[E.numKey(target.a)];
          if(fRaw.extra)f.extra=structuredClone(fRaw.extra);
        }
        render();MW.toast(`已粘贴 ${st.copiedFx.length} 个特效到「${target.name}」`,'ok',1400);return;
      }
      if(cmd==='resetAllFx'&&st.doc){
        const ownerId=+arg||current()?.id;
        const stack=localEffects(ownerId);const owner=st.doc.layers.find(x=>x.id===ownerId);
        const all=owner?.type==='效果'?[owner,...stack.filter(f=>f!==owner)]:stack;
        if(!all.length)return;
        stop();remember();
        for(const f of all){
          if(f.lock)continue;const def=defs.get(f.fx);
          const fields=f.fx==='adjust.layer'?(E.adjustFields||[]):def?[...def.macroParams,...def.params]:[];
          for(const p of fields){
            if(!Object.hasOwn(f.p,p.key))continue;
            f.p[p.key]=String(p.default??p.def??'');
            if(PT)PT.remove(f,null,p.key);
            for(const k of f.keys||[])if(k.v){delete k.v[p.key];if(!Object.keys(k.v).length)delete k.v;}
          }
        }
        render();MW.toast('已重置全部效果参数','ok',1300);return;
      }
      if(cmd==='align'&&aeOps&&st.doc){
        if(st.dirty)draw();
        if(arg!=='fit'&&(pickedIds(st.selected).length>1||desk.reference!=='canvas'||arg==='dx'||arg==='dy')){stop();return desk.align(arg);}
        const target=current();if(!target||target.lock||['效果','音效','场景'].includes(target.type))return;
        const box=st.boxes.find(b=>b.id===target.id),pose=E.pose(target,here(target));
        const patch=aeOps.alignPatch(arg,box,pose);if(!patch)return;
        stop();remember();keyframe(target,patch);render();return;
      }
      if(cmd==='fitComp'&&aeOps&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock||['效果','音效','场景'].includes(target.type))return;
        const box=st.boxes.find(b=>b.id===target.id),pose=E.pose(target,here(target));
        const patch=aeOps.alignPatch('fit',box,pose);if(!patch)return;
        stop();remember();keyframe(target,patch);render();MW.toast(`已适配「${target.name}」到画布`,'ok',1300);return;
      }
      if(cmd==='resetAnchor'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        stop();remember();if(target.extra)delete target.extra.anchor;render();MW.toast('已重置锚点到中心','ok',1200);return;
      }
      if(cmd==='rotateBy'&&st.doc){
        const target=current();if(!target||target.lock)return;
        const deg=Number(arg)||0,pose=E.pose(target,here(target));
        stop();remember();keyframe(target,{r:clamp(Math.round((pose.r||0)+deg),-3600,3600)});render();return;
      }
      if(cmd==='alignOutToPlayhead'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        const dur=target.b-target.a,t=clamp(now()+1-dur,0,st.doc.n-dur);
        if(t!==target.a){stop();remember();moveLayer(target,t-target.a);render();}return;
      }
      if(cmd==='timeStretch'&&aeOps&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        aeOps.openStretchDialog(st.doc,target,now(),(pct,anchor)=>{
          stop();remember();aeOps.stretchLayer(st.doc,target,pct,anchor);render();
          MW.toast(`已按 ${pct}% 伸缩「${target.name}」`,'ok',1500);
        });return;
      }
      if(cmd==='reverseKeys'&&aeOps&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        stop();remember();const n=aeOps.reverseKeys(target);render();MW.toast(n?'已反向关键帧':'当前图层没有可反向的关键帧','ok',1400);return;
      }
      if(cmd==='freezeFrame'&&aeOps&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        stop();remember();aeOps.freezeFrame(target,here(target));render();MW.toast(`已定格「${target.name}」在第 ${here(target)} 帧`,'ok',1500);return;
      }
      if(cmd==='batchEase'&&aeOps&&st.doc){
        const target=current();if(!target||target.lock)return;
        stop();remember();const n=aeOps.batchEase(target,arg||'平滑');render();MW.toast(`已将 ${n} 个关键帧设为「${EASE_LABELS[arg]||arg}」`,'ok',1400);return;
      }
      if(cmd==='clearKeys'&&aeOps&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        stop();remember();aeOps.clearKeys(target,here(target));render();MW.toast(`已清除「${target.name}」多余关键帧（保留当前帧）`,'ok',1500);return;
      }
      if(cmd==='toggleFxRows'){st.showFxRows=!st.showFxRows;timeline();sync();return;}
      // 新建独立图层和选中图层是否存在、是否锁定无关，统一走素材箱的创建路径。
      if(['adjustLayer','solidLayer','nullObject'].includes(cmd)){
        const type={adjustLayer:'调整图层',solidLayer:'纯色图层',nullObject:'空对象'}[cmd];
        st.inspTab=cmd==='adjustLayer'?'fx':'props';
        return insertAtPlacement(type,{targetId:0,zone:'above',frame:now()});
      }
      if(cmd==='binContainer'&&st.doc){insertAtPlacement(arg,{targetId:st.selected||0,zone:'above',frame:now()});return;}
      if(cmd==='pickLayerAsset'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();
        if(target&&['角色','常驻立绘','场景','视频','文字'].includes(target.type)&&tplPreview){stop();tplPreview.openLayerPicker(st.doc,target.id,now());}
        return;
      }
      if(cmd==='precompose'&&layerGroups&&st.doc){
        const ids=pickedIds(+arg||st.selected);if(!ids.length)return;
        const defName=layerGroups.precompNameDefault(st.doc);
        const name=await desk.relation(st.doc.layers.filter(l=>ids.includes(l.id)),defName,msg=>MW.native.prompt(msg,defName,'模板折叠（预合成）'));
        if(name==null||!st.doc)return;
        const res=layerGroups.precompose(st.doc,ids,name,make,E.validateGroups);
        stop();remember();st.doc.layers=res.next.layers;st.selected=res.group.id;st.selectedIds=new Set([res.group.id]);
        render();MW.toast(`已模板折叠 ${res.count} 层为「${res.group.name}」（双击片段可进入编辑）`,'ok',2200);return;
      }
      if(cmd==='unprecompose'&&layerGroups&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg&&x.type==='组合')||current();
        if(!target||target.type!=='组合')return;
        if(!await desk.relation(st.doc.layers.filter(l=>l.parent===target.id),st.doc.layers.find(l=>l.id===target.parent)?.name,msg=>MW.native.confirm(msg,'解开模板折叠')))return;
        stop();remember();const res=layerGroups.unprecompose(st.doc,target.id);
        if(st.compScope===target.id)st.compScope=target.parent||0;
        st.selected=res?.firstId||st.doc.layers[0]?.id;st.selectedIds=new Set(st.selected?[st.selected]:[]);
        render();MW.toast(`已解开模板折叠「${res?.compName||''}」`,'ok',1800);return;
      }
      if(cmd==='openPrecomp'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg&&x.type==='组合');if(!target)return;
        if(target.id===st.compScope)return;
        const sc=$('#cmTracks');desk.scopes.set(st.compScope,{zoom:st.zoom,x:sc.scrollLeft,y:sc.scrollTop,tlFilter:st.tlFilter,tlCat:st.tlCat,selected:st.selected,ids:[...st.selectedIds],keys:[...st.selectedPropKeys]});
        st.tlFilter='';st.tlCat='all';st.zoom=1;st.selectedPropKeys.clear();sc.scrollLeft=sc.scrollTop=0;
        st.compScope=target.id;const first=onStage().find(x=>x.parent===target.id);
        st.selected=first?.id||target.id;st.selectedIds=new Set([st.selected]);timeline();inspector();sync();
        MW.toast(`已进入折叠模板「${target.name}」（点击「‹ 上层」返回）`,'ok',1800);return;
      }
      if(cmd==='scopeUp'&&st.doc){
        const curComp=st.doc.layers.find(x=>x.id===st.compScope);st.compScope=curComp?.parent||0;
        const saved=desk.scopes.get(st.compScope);
        if(saved&&st.doc.layers.some(l=>l.id===saved.selected)){
          st.zoom=saved.zoom;st.tlFilter=saved.tlFilter;st.tlCat=saved.tlCat;st.selected=saved.selected;st.selectedIds=new Set(saved.ids);st.selectedPropKeys=new Set(saved.keys);
          timeline();inspector();sync();$('#cmTracks').scrollTo(saved.x,saved.y);return;
        }
        st.selected=curComp?.id||onStage().at(-1)?.id;st.selectedIds=new Set(st.selected?[st.selected]:[]);
        timeline();inspector();sync();return;
      }
      if(cmd==='wrapFolder'&&layerGroups&&st.doc){
        const ids=pickedIds(+arg||st.selected);if(!ids.length)return;
        const defName=layerGroups.folderNameDefault(st.doc);
        const name=await MW.native.prompt('纯折叠收纳，不会改变任何渲染顺序、坐标或混合模式',defName,'整合成文件夹');
        if(name==null||!st.doc)return;
        stop();remember();const res=layerGroups.wrapFolder(st.doc,ids,name);
        render();if(res)MW.toast(`已将 ${res.count} 层整合进文件夹「${res.name}」`,'ok',1800);return;
      }
      if(cmd==='unwrapFolder'&&layerGroups&&st.doc){
        stop();remember();const n=layerGroups.unwrapFolder(st.doc,arg);
        render();MW.toast(`已解散文件夹（保留 ${n} 个图层）`,'ok',1500);return;
      }
      if(cmd==='removeFromFolder'&&layerGroups&&st.doc){
        const ids=pickedIds(+arg||st.selected);stop();remember();layerGroups.removeFromFolder(st.doc,ids);
        render();MW.toast('已移出文件夹','ok',1400);return;
      }
      if(cmd==='renameFolder'&&layerGroups&&st.doc){
        const cur=st.doc.layers.find(x=>x.extra?.folder?.id===arg)?.extra?.folder?.name||'图层文件夹';
        const name=await MW.native.prompt('文件夹名称',cur,'重命名文件夹');
        if(name==null||!st.doc)return;stop();remember();layerGroups.renameFolder(st.doc,arg,name);render();return;
      }
      if(cmd==='toggleFolder'&&layerGroups&&st.doc){layerGroups.toggle(st.doc,arg);timeline();return;}
      if(cmd==='expandFolders'&&layerGroups&&st.doc){layerGroups.setAllOpen(st.doc,true);timeline();return;}
      if(cmd==='collapseFolders'&&layerGroups&&st.doc){layerGroups.setAllOpen(st.doc,false);timeline();return;}
      if(cmd==='folderFlag'&&layerGroups&&st.doc){
        const [fid,flag,val]=arg.split(':');stop();remember();layerGroups.setFolderFlag(st.doc,fid,flag,val==='1');render();return;
      }
      if(cmd==='folderToPrecomp'&&layerGroups&&st.doc){
        const members=st.doc.layers.filter(x=>x.extra?.folder?.id===arg);if(!members.length)return;
        const fName=members[0].extra.folder.name;
        const res=layerGroups.precompose(st.doc,members.map(x=>x.id),fName,make,E.validateGroups);
        stop();remember();st.doc.layers=res.next.layers;st.selected=res.group.id;st.selectedIds=new Set([res.group.id]);
        render();MW.toast(`已将文件夹「${fName}」转为模板折叠`,'ok',2000);return;
      }
      if(cmd==='splitLayer'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();const t=now();
        if(!target||target.lock||target.type==='组合'||t<=target.a||t>=target.b-1)throw Error('请把播放头移到片段内部再拆分');
        stop();remember();const clone=E.duplicate(st.doc,target);
        // 在删点之前采样两侧边界；同时裁切翻转/独立属性轨道和音视频源入点。
        trim(clone,t,target.b);trim(target,target.a,t);
        st.selected=clone.id;st.selectedIds=new Set([clone.id]);render();MW.toast(`已在第 ${t} 帧拆分「${target.name}」`,'ok',1600);return;
      }
      if(cmd==='resetTransform'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        stop();remember();
        if(PT)for(const prop of ['x','y','s','r','o'])PT.remove(target,prop,null);
        target.keys=[E.numKey(here(target),960,540,100,0,100,'平滑')];target.flip=false;target.flipY=false;
        render();MW.toast(`已重置「${target.name}」变换`,'ok',1400);return;
      }
      if(cmd==='fitCenter'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        stop();remember();keyframe(target,{x:960,y:540,s:100,r:0});render();MW.toast(`已居中「${target.name}」`,'ok',1400);return;
      }
      if(cmd==='moveTop'||cmd==='moveBottom'){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        const peers=onStage().filter(x=>(x.parent||0)===(target.parent||0));if(peers.length<2)return;
        stop();remember();st.doc.layers.splice(st.doc.layers.indexOf(target),1);
        const anchor=cmd==='moveTop'?peers.at(-1):peers[0];const ai=st.doc.layers.indexOf(anchor);
        st.doc.layers.splice(cmd==='moveTop'?ai+1:ai,0,target);render();return;
      }
      if(cmd==='selectSameType'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target)return;
        const same=onStage().filter(x=>(x.parent||0)===st.compScope&&x.type===target.type).map(x=>x.id);
        st.selectedIds=new Set(same);st.selected=target.id;timeline();MW.toast(`已选中 ${same.length} 个「${target.type}」图层`,'ok',1400);return;
      }
      if(cmd==='setColorTag'&&st.doc){
        const [idStr,tag]=arg.split(':'),ids=pickedIds(+idStr);
        stop();remember();for(const id of ids){const t=st.doc.layers.find(x=>x.id===id);if(!t)continue;t.extra??={};if(tag)t.extra.colorTag=tag;else delete t.extra.colorTag;}
        render();return;
      }
      if(cmd==='renameLayer'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||target.lock)return;
        const name=await MW.native.prompt('图层名称',target.name,'重命名图层');
        if(name==null||!st.doc||!st.doc.layers.includes(target))return;
        const v=await desk.nameFor(target,name);if(v&&st.doc?.layers.includes(target)&&!target.lock&&v!==target.name){stop();remember();target.name=v;render();}return;
      }
      if(cmd==='removeSelected'&&st.doc){
        const ids=pickedIds(+arg||st.selected);if(ids.length<=1){return action('remove:'+(ids[0]||st.selected));}
        for(const t of st.doc.layers)if(ids.includes(t.id)&&!t.lock&&isNullLayer(t))checkNullRemoval(t);
        stop();remember();let parked=0,removed=0;
        for(const id of ids){const idx=st.doc.layers.findIndex(x=>x.id===id);if(idx<0)continue;const t=st.doc.layers[idx];if(t.lock)continue;if(isNullLayer(t)){removeNull(t);removed++;continue;}if(t.type==='组合')continue;if(MW.Containers.isSlot(t)){t.off=true;parked++;}else{st.doc.layers.splice(idx,1);removed++;}}
        st.selectedIds.clear();st.selected=onStage().at(-1)?.id;if(st.selected)st.selectedIds.add(st.selected);
        render();MW.toast(`已处理 ${parked+removed} 层（候场 ${parked} / 移除 ${removed}）`,'ok',1800);return;
      }
      if(cmd==='binAdd'&&st.mediaBin&&st.doc){
        const parsed=st.mediaBin.parsePayload(arg);if(!parsed)return;
        insertAtPlacement(parsed.type,{targetId:st.selected||0,zone:'above',frame:now()});return;
      }
      if(cmd==='defineContainer'&&st.doc){
        const target=st.doc.layers.find(x=>x.id===+arg)||current();if(!target||['效果','组合'].includes(target.type))return;
        stop();remember();target.extra??={};
        if(target.extra.isContainer){delete target.extra.isContainer;MW.toast(`已取消「${target.name}」的容器定义`,'ok',1500);}
        else{target.extra.isContainer=true;MW.toast(`已将「${target.name}」定义为可替换容器`,'ok',1800);}
        render();return;
      }
      if(cmd==='graphToggle'&&aeGraph){aeGraph.toggle();renderGraph();return;}
      if(cmd==='graphClose'&&aeGraph){aeGraph.toggle(false);renderGraph();return;}
      if(cmd==='addMarkerAt'&&st.doc){const frame=arg===''?now():Number(arg);motion.marker(clamp(Math.round(Number.isFinite(frame)?frame:now()),0,st.doc.n-1));return;}
      if((cmd==='easyEase'||cmd==='easeIn'||cmd==='easeOut')&&st.doc){
        const cur=current();if(!cur||cur.lock)return;
        const ease=cmd==='easeIn'?'加速':cmd==='easeOut'?'减速':'平滑';
        const at=here(cur),hits=[];
        for(const k of cur.keys||[])if(k.t===at)hits.push(k);
        if(PT&&PT.eachTrack)PT.eachTrack(cur,track=>{for(const k of track.keys||[])if(k.t===at&&k.e!=null)hits.push(k);});
        if(!hits.length){const near=(cur.keys||[]).filter(k=>k.t<=at).at(-1)||cur.keys?.[0];if(near)hits.push(near);}
        if(!hits.length)return;
        stop();remember();for(const k of hits)k.e=ease;render();
        MW.toast(`第 ${hits[0].t} 帧已应用「${EASE_LABELS[ease]||ease}」`,'ok',1300);return;
      }
      if(cmd==='soloGroup'||cmd==='soloExit'){desk.toggle(cmd==='soloGroup'&&l?.type==='组合'?l.id:0);return;}
      if(['openBattle','battleNew','battleLog'].includes(cmd))return editBattle(cmd==='battleNew');
      if(cmd==='focusPreview'){layout.focus(!layout.focused);return;}
      if(cmd==='goProps'){
        if(layout.focused)layout.focus(false);
        const owner=current();if(!owner)return;
        st.inspTab='props';inspector();
        if(owner.type==='音效'){$('#cmControls [data-param="volume"]')?.focus();return;}
        // 变换数值只保留时间轴这一份。展开真实属性行，不跳播放头，也不写新关键帧。
        expanded.add(owner.id);transformClosed.delete(owner.id);keyBench.clearSolo();aeGraph?.toggle(false);
        if(!$(`[data-row="${owner.id}"]`)){st.tlFilter='';st.tlCat='all';st.showShy=true;st.showFxRows=true;st.compScope=owner.parent||0;}
        timeline();sync();
        const input=$(`#cmTracks [data-owner="${owner.id}"][data-track-input][data-token="p:x"]`);
        input?.scrollIntoView({block:'center',inline:'nearest'});input?.focus({preventScroll:true});input?.select();
        if(!input)MW.toast('请先展开所属文件夹，再调整变换。','warn');
        return;
      }
      if(cmd==='goPresets'){
        if(layout.focused)layout.focus(false);
        if(document.body.dataset.drawer==='closed')MW.$('#swDrawer').click();
        st.group='效果预设';library();const input=$('#cmLibrary input[type=search],#cmSearch');input?.focus();input?.select();return;
      }
      if(cmd==='compareAreas'){desk.ranges($('[data-cm="compareAreas"]'));return;}
      if(cmd==='inspTab'){st.inspTab=arg==='props'?'props':'fx';inspector();return;}
      if(cmd==='libTab'){st.group=arg==='图层'?'容器':arg;st.page='edit';render();$('.cm-list')?.scrollTo?.(0,0);return;}
      if(cmd==='libBranch'){if(libClosed.has(arg))libClosed.delete(arg);else libClosed.add(arg);library();return;}
      if(cmd==='fxFold'&&st.doc){
        const fid=+arg,f=st.doc.layers.find(x=>x.id===fid);if(!f)return;
        if(f===current()){if(fxFolded.has(fid))fxFolded.delete(fid);else fxFolded.add(fid);}
        else {if(fxExpanded.has(fid))fxExpanded.delete(fid);else fxExpanded.add(fid);}
        inspector();return;
      }
      if(cmd==='fxAnim'&&st.doc){
        const keyCut=arg.lastIndexOf(':');const fid=+arg.slice(0,keyCut),key=arg.slice(keyCut+1);
        const f=st.doc.layers.find(x=>x.id===fid);if(!f||f.lock)return;
        stop();remember();st.selected=f.id;
        const desc={kind:'param',owner:f,paramKey:key};
        if(PT&&PT.has(f,null,key))propsTools().freeze(desc,here(f));
        else if(PT)propsTools().seed(desc,here(f));
        else {const k=E.pose(f,here(f));if(k.v?.[key]!=null){f.p[key]=String(+k.v[key].toFixed(3));for(const kk of f.keys){if(kk.v){delete kk.v[key];if(!Object.keys(kk.v).length)delete kk.v;}}}else{for(const kk of f.keys)(kk.v??={})[key]=Number(f.p[key])||0;keyframe(f);}}
        render();return;
      }
      if(cmd==='solo'&&st.doc){
        const l=st.doc.layers.find(x=>x.id===+arg);if(!l)return;stop();remember();l.extra??={};if(l.extra.solo)delete l.extra.solo;else l.extra.solo=true;render();return;
      }
      if(cmd==='openComp'){const l=st.doc?.layers.find(x=>x.id===+arg);if(l)openCompTab(l);return;}
      if(cmd==='tabComp'){switchComp(arg);return;}
      if(cmd==='closeComp'){
        if(!compTabs)return;
        if(st.page==='edit')compTabs.saveHead(compTabs.active(),st.head);
        const next=compTabs.close(arg);
        activateComp(next);return;
      }
      if(cmd==='motionPreset'&&st.doc){
        const cur=current();if(!cur||cur.lock)return;
        const preset=AePanels?.motionPresets.find(p=>p.id===arg);if(!preset)return;
        const at=clamp(st.head,cur.a,cur.b-1),base=E.pose(cur,at),keys=AePanels.motionKeys(arg,st.doc.fps,base);
        if(!keys.length)return;
        stop();remember();
        for(const row of keys){const t=clamp(at+row.dt,cur.a,cur.b-1);const k=keyframe(cur,row.values,t);if(row.e&&k)k.e=row.e;}
        render();MW.toast('已写入「'+preset.name+'」关键帧，可在时间轴继续微调','ok',2000);return;
      }
      if(motion.command(cmd))return;
      if(cmd.startsWith('rack')||cmd.startsWith('sys'))return rack.command(cmd,arg);
      switch(cmd){
        case 'ctlAdd':{
          if(!Array.isArray(st.doc.controls))st.doc.controls=[];
          if(st.doc.controls.length>=64)throw Error('最多 64 个外部控制');
          stop();remember();
          const base=l&&!['音效'].includes(l.type)?l:current();
          const k=base?E.pose(base,here(base)):{x:0};
          st.doc.controls.push({id:E.newId('ctl'),name:'外部参数 '+(st.doc.controls.length+1),value:Math.round((k.x??0)*100)/100,min:-9999,max:9999,step:1,targets:base?[{layer:base.id,prop:'x',scale:1,offset:0}]:[]});
          render();return;
        }
        case 'ctlDrop':{stop();remember();st.doc.controls=(st.doc.controls||[]).filter(c=>c.id!==arg);render();return;}
        case 'ctlDropTarget':{
          const cut2=arg.indexOf(':'),cid=cut2<0?arg:arg.slice(0,cut2),idx=+arg.slice(cut2+1);
          const ctl=(st.doc.controls||[]).find(c=>c.id===cid);if(!ctl||!Array.isArray(ctl.targets)||!ctl.targets[idx])return;
          stop();remember();ctl.targets.splice(idx,1);render();return;
        }
        case 'ctlAddTarget':{
          const ctl=(st.doc.controls||[]).find(c=>c.id===arg);if(!ctl)return;
          const sel=root.querySelector('[data-ctl-target="'+arg+'"]');if(!sel||!sel.value)return;
          const pipe=sel.value.indexOf('|'),layer=+sel.value.slice(0,pipe),prop=sel.value.slice(pipe+1);
          if(!st.doc.layers.some(x=>x.id===layer)||!['x','y','s','r','o'].includes(prop))return;
          if((ctl.targets||[]).some(t=>t.layer===layer&&t.prop===prop)){MW.toast('这个属性已经联动','ok',1500);return;}
          if((ctl.targets||[]).length>=12)throw Error('单个外部控制最多联动 12 个属性');
          stop();remember();ctl.targets=[...(ctl.targets||[]),{layer,prop,scale:1,offset:0}];render();return;
        }
        case 'rgnAdd':{
          if(!Array.isArray(st.doc.regions))st.doc.regions=[];
          if(st.doc.regions.length>=64)throw Error('最多 64 个区域');
          const kind=root.querySelector('#cmRgnKind')?.value||'stretch';
          const label=regionKindList.find(x=>x[0]===kind)?.[1]||'区域';
          let start=clamp(now(),0,Math.max(0,st.doc.n-1));
          if(start>=st.doc.n-1)start=Math.max(0,st.doc.n-Math.round(st.doc.fps*2));
          const dur=Math.max(1,Math.min(Math.round(st.doc.fps*2),st.doc.n-start));
          stop();remember();st.doc.regions.push({id:E.newId('rgn'),name:label+' '+(st.doc.regions.length+1),kind,start,end:start+dur});
          st.doc.regions.sort((a,b)=>(a.start||0)-(b.start||0));render();return;
        }
        case 'rgnDrop':{stop();remember();st.doc.regions=(st.doc.regions||[]).filter(r=>r.id!==arg);render();return;}
        case 'page':return openPage(arg);
        case 'quick':return quick();
        case 'detach':cacheLinked();remember();st.instance=null;st.selectedTemplate='';render();MW.toast('现在是独立草稿，原剧本不再跟随修改');return;
        case 'new':return replace(fresh());
        case 'battle':return replace(fresh(true));
        case 'recipes':return MW.ShowHub.open('templates');
        case 'dialogue':return MW.ShowHub.open('dialogue');
        case 'newCompPreset':return StageHub?.openNewCompModal?.({esc,fps:fps(),defaultName:'未命名演出',onCreate:(cfg)=>createFreshComp('blank',cfg)});
        case 'hubQuick':return createFreshComp(arg||'blank');
        case 'tplTab':st.tplTab=arg||'all';st.tplSysGroup='all';renderTemplatesPage();return;
        case 'tplSys':st.tplTab='sys';st.tplSysGroup=arg||'all';renderTemplatesPage();return;
        case 'tplClearSearch':st.tplQuery='';renderTemplatesPage();$('#cmTplSearch')?.focus();return;
        case 'avoid':{
          stop();remember();st.doc.avoid=st.doc.avoid===false;render();
          MW.toast(st.doc.avoid?'角色自动避让，不改原始关键帧':'自由叠放：允许对碰、遮挡和交叉走位');return;
        }
        case 'tab':if(arg==='我的模板')return openPage('templates');st.group=arg==='图层'?'容器':arg;if(st.group==='效果预设')st.inspTab='fx';st.page='edit';render();$('.cm-list').scrollTop=0;return;
        case 'add':if(arg==='效果')return action('tab:效果预设');return add(arg);
        case 'fx':case 'mine':{
          const item=cmd==='mine'?st.cat.items[i]:null,id=item?.effectId||arg;
          return add(defs.get(id)?.tag==='title'||defs.get(id)?.sample?'文字':'效果',id,item?.params);
        }
        case 'edit':return edit(i);
        case 'slot':case 'select':select(l);if(cmd==='slot')$('#cmSource')?.focus();return;
        case 'recast':return cast.wizard();
        case 'cast':return cast.wizard(fromTemplate(st.templates[i]),true);
        case 'open':case 'reuse':{const item=st.templates[i];return openTemplatePreview(item,cmd);}
        case 'delete':{
          const item=st.templates[i];if(item.builtIn)return MW.toast('内置模板不能删除', 'warn', 1800);if(!await MW.native.confirm(`删除模板「${item.name}」？已插入剧本的演出不受影响。`))return;
          const r=await MW.api.perfDelete(item.id);st.templates=r.items.filter(x=>x.kind==='template');if(st.selectedTemplate===item.id)st.selectedTemplate='';render();return;
        }
        case 'save':case 'saveAs':return MW.Atelier.practicing?MW.Atelier.finish():save(cmd==='saveAs');
        case 'review':return reviewApply(arg==='update');
        case 'apply':case 'update':return apply(cmd==='update');
        case 'import':return choose('.rgl,.txt',async f=>replace(adapted(MW.CommandZh.read((await f.text()).trim()))));
        case 'download':{
          const link=document.createElement('a');link.href=URL.createObjectURL(new Blob([checkedLine()],{type:'text/plain;charset=utf-8'}));link.download=st.doc.name.replace(/[\\/:*?"<>|]/g,'_')+'.rgl';link.click();setTimeout(()=>URL.revokeObjectURL(link.href),3000);return;
        }
        case 'play':return play();case 'loop':st.loop=!st.loop;$('[data-cm="loop"]').classList.toggle('on',st.loop);return;
        case 'record':return recBegin();
        case 'resetView':view.zoom=1;view.x=0;view.y=0;applyView();return;
        case 'prev':case 'next':{const was=now();seek(st.head+(cmd==='next'?1:-1));motion.scrubbed(was,now());return;}
        case 'undo':case 'redo':return history(cmd==='undo');
        case 'in':case 'out':st.zoom=clamp(st.zoom*(cmd==='in'?2:.5),1,64);timeline();sync();return;
      }
      if(['prevKey','nextKey','prevEdge','nextEdge'].includes(cmd)){
        const edge=cmd.endsWith('Edge'), dir=cmd.startsWith('prev')?-1:1;
        const visible=new Set(visibleDisplayOrder());
        const ids=new Set(pickedIds(st.selected).filter(id=>visible.has(id)));
        if(!ids.size)return MW.toast('请先选一个可见图层','warn',1200);
        const points=[];
        for(const layer of st.doc.layers){
          if(!ids.has(layer.id))continue;
          if(edge){points.push(layer.a,layer.b);continue;}
          for(const k of layer.keys||[])points.push(k.t);
          for(const k of layer.flipKeys||[])points.push(k.t);
          PT?.eachTrack(layer,track=>{for(const k of track.keys)points.push(k.t);});
        }
        const {frame}=MW.Rules.call('cut.navigate',{points,total:st.doc.n,dir,frame:now()});
        if(frame==null)return MW.toast(`没有${dir===1?'更晚':'更早'}的${edge?'图层切口':'关键帧'}`,'ok',1100);
        seek(frame);revealNeedle();return;
      }
      if(cmd==='prevMarker'||cmd==='nextMarker'){
        const list=(st.doc.markers||[]).slice().sort((a,b)=>a.t-b.t);
        if(!list.length){MW.toast('还没有标记：双击时间尺、按 M 或右键时间轴添加','ok',1600);return;}
        const at=now(),m=cmd==='prevMarker'?[...list].reverse().find(x=>x.t<at):list.find(x=>x.t>at);
        if(!m){MW.toast(cmd==='prevMarker'?'已到第一个标记':'已到最后一个标记','ok',1000);return;}
        seek(m.t);MW.toast(`标记 · ${m.name}（第 ${m.t} 帧）`,'ok',1100);return;
      }
      if(cmd==='step'){
        const delta=Math.round(+arg)||0;if(!delta||!st.doc)return;
        const was=now();seek(clamp(st.head+delta,0,st.doc.n-1));motion.scrubbed(was,now());return;
      }
      if(!l)return;
      if(cmd==='copyKey'){st.copiedKey=E.pose(l,here(l));timeline();sync();return;}
      if(cmd==='seekLayerStart'){return seek(l.a);}
      if(cmd==='seekLayerEnd'){return seek(l.b-1);}
      if(l.lock&&!['lock','eye','copy'].includes(cmd))throw Error('请先解锁图层');
      if(cmd==='up'||cmd==='down')return placeLayers(st.page==='edit'?pickedIds(l.id):[l.id],l.id,cmd);
      if(cmd==='moveToPlayhead'){
        const dur=l.b-l.a,t=clamp(now(),0,st.doc.n-dur);
        if(t!==l.a){stop();remember();moveLayer(l,t-l.a);}render();return;
      }
      if(cmd==='lutPick'&&l.fx==='cine.lut'){
        if(l.lock||!arg)return;
        stop();remember();l.p=l.p||{};l.p.look=arg;delete l.p.lutdata;render();
        MW.toast(`已应用色表「${arg}」`,'ok',1600);return;
      }
      if(cmd==='lutImport'&&l.fx==='cine.lut')return choose('.cube,.png',file=>applyLutFile(l,file));
      if(cmd==='wrap'){
        const next=structuredClone(st.doc),child=next.layers.find(x=>x.id===l.id),g=make(next,'组合');
        if(!await desk.relation([l],g.name,msg=>desk.compare('建立组合',msg,'建立')))return;
        g.parent=child.parent||0;child.parent=g.id;next.layers.pop();next.layers.splice(next.layers.indexOf(child),0,g);
        E.validateGroups(next.layers);stop();remember();st.doc.layers=next.layers;st.selected=g.id;render();return;
      }
      if(cmd==='inside'){
        const first=onStage().find(x=>x.parent===l.id);
        if(!first)throw Error('请在其他图层的所属组合中加入成员');select(first);return;
      }
      if(cmd==='ungroup'&&l.type==='组合'){
        const children=st.doc.layers.filter(x=>x.parent===l.id);
        if(children.some(x=>x.lock)||st.doc.layers.some(x=>x.target===l.id&&x.lock))throw Error('请先解锁组合成员和关联效果');
        if(!await desk.relation(children,st.doc.layers.find(g=>g.id===l.parent)?.name,msg=>MW.native.confirm(msg+'\n移除组合自身的变换、关键帧和关联效果。可以撤销。','解散组合')))return;
        stop();remember();for(const c of children)c.parent=l.parent||0;
        st.doc.layers=st.doc.layers.filter(x=>x!==l&&x.target!==l.id);st.selected=children[0]?.id;render();return;
      }
      if(cmd==='memoryStack'){
        if(st.doc.layers.length>=256)throw Error('单个模板最多 256 层');
        stop();remember();
        const adj=make(st.doc,'效果','',0,st.doc.n,'adjust.layer','调整图层 · 回忆色调');
        adj.fx='adjust.layer';adj.target=0;
        adj.p={hue:'0',saturation:'55',exposure:'0.3',contrast:'100',blur:'0',glow:'12'};
        adj.keys=[E.numKey(0)];st.selected=adj.id;st.inspTab='fx';render();
        MW.toast('已创建单个「调整图层 · 回忆色调」，不再拆成多个色相/饱和度图层','ok',2200);return;
      }
      if(cmd==='shaderStack'){
        const stack=(MW.Features?.Stage?.OpticsExtra?.STACKS||[]).find(s=>s.id===arg);
        if(!stack)throw Error('未找到指定的滤镜组合');
        if(st.doc.layers.length+stack.layers.length>256)throw Error('单个模板最多 256 层');
        stop();remember();
        let last=null;
        for(const spec of stack.layers){
          const f=make(st.doc,'效果','',0,st.doc.n,spec.fx,spec.name);
          f.fx=spec.fx;f.target=0;
          const def=defs.get(spec.fx);
          const base=def?Object.fromEntries([...(def.macroParams||[]),...(def.params||[])].map(x=>[x.key,String(x.default??'')])):{};
          f.p={...base,...(spec.p||{})};
          f.keys=[E.numKey(0)];
          last=f;
        }
        if(last){st.selected=last.id;st.selectedIds=new Set([last.id]);st.inspTab='fx';}
        render();
        MW.toast(`已应用「${stack.name}」（共 ${stack.layers.length} 层，可一次撤销）`,'ok',2200);return;
      }
      if(cmd==='adjust'){
        const owner=(l.type==='效果'&&l.fx!=='adjust.layer')?st.doc.layers.find(x=>x.id===l.target):l;
        if(!owner||owner.lock||!MW.Cine.adjustments.has(arg)||st.doc.layers.length>=256)throw Error('请检查目标锁定状态和图层数量');
        stop();remember();const f=make(st.doc,'效果','',owner.a,owner.b,arg);
        f.target=owner.id;st.selected=f.id;st.inspTab='fx';st.head=here(f);render();return;
      }
      if(['earlier','later','resetFx','dropFx'].includes(cmd)){
        if(l.type!=='效果')return;
        const stack=localEffects(l.target),index=stack.indexOf(l);
        const neighbor=stack[index+(cmd==='earlier'?-1:1)];
        if((cmd==='earlier'||cmd==='later')&&(!neighbor||neighbor.lock||index<0))return;
        if(cmd==='resetFx'&&!defs.has(l.fx))return;
        stop();remember();
        if(cmd==='dropFx'){
          st.doc.layers.splice(st.doc.layers.indexOf(l),1);if(st.selected===l.id)st.selected=l.target;
        }else if(cmd==='resetFx'){
          const def=defs.get(l.fx);
          for(const p of [...def.macroParams,...def.params]){
            if(!Object.hasOwn(l.p,p.key))continue;
            l.p[p.key]=String(p.default??'');
            for(const k of l.keys)if(k.v){delete k.v[p.key];if(!Object.keys(k.v).length)delete k.v;}
          }
        }else{
          const i=st.doc.layers.indexOf(l),j=st.doc.layers.indexOf(neighbor);
          [st.doc.layers[i],st.doc.layers[j]]=[neighbor,l];
        }
        render();return;
      }
      if(cmd==='remove'&&isNullLayer(l)){
        checkNullRemoval(l);stop();remember();removeNull(l);
        st.selected=onStage().at(-1)?.id;st.selectedIds=new Set(st.selected?[st.selected]:[]);render();return;
      }
      if(l.type==='组合'&&['park','remove'].includes(cmd))throw Error('请使用解散组合，或关闭组合可见性');
      if(cmd==='upload')return upload(l);
      if(cmd==='fitVideo'){
        if(!l.src.startsWith('@video/')&&l.src!==builtInVideo)throw Error('请先选择视频');
        const rec=A.getVideo(l.src,'合成预览-'+l.id);
        if(!rec.ready||!Number.isFinite(rec.el.duration))throw Error('视频还没读好，请稍后重试');
        stop();remember();const frames=Math.max(1,Math.round((rec.el.duration-Number(l.p.in||0))*st.doc.fps/(+l.p.rate||1)));
        trim(l,l.a,l.a+frames);st.head=here(l);render();if(l.a+frames>st.doc.n)MW.toast('已铺到场景末尾。如需完整播放，请加长场景。');return;
      }
      if(cmd==='fadeIn'&&here(l)>=l.b-1)throw Error('当前容器只剩一帧，请先延长片段或提前播放头');
      if(cmd==='delKey'&&(!hasKey(l)||l.keys.length<2))throw Error('只能删除当前帧上的关键帧，至少保留一个');
      if(cmd==='copy'&&st.doc.layers.length>=256)throw Error('图层已满');
      stop();remember();
      switch(cmd){
        case 'animate':{
          if(PT&&PT.has(l,null,arg)){propsTools().freeze({kind:'param',owner:l,paramKey:arg},here(l));break;}
          const k=E.pose(l,here(l));
          if(k.v?.[arg]!=null){
            l.p[arg]=String(+k.v[arg].toFixed(3));
            for(const f of l.keys){if(f.v){delete f.v[arg];if(!Object.keys(f.v).length)delete f.v;}}
          }else{
            for(const f of l.keys)(f.v??={})[arg]=Number(l.p[arg])||0;
            keyframe(l);
          }
          break;
        }
        case 'eye':l.hidden=!l.hidden;break;
        case 'lock':l.lock=!l.lock;break;
        case 'markIn':trim(l,Math.min(now(),l.b-1),l.b);break;
        case 'markOut':trim(l,l.a,Math.max(l.a+1,now()+1));break;
        case 'key':keyframe(l);break;
        case 'delKey':l.keys=l.keys.filter(k=>k.t!==now());break;
        case 'pasteKey':if(st.copiedKey){const {v,...values}=st.copiedKey,k=keyframe(l,{...values,t:here(l)});if(k.v&&v)for(const key of Object.keys(k.v))if(v[key]!=null)k.v[key]=v[key];}break;
        case 'fadeIn':{
          const start=here(l),end=Math.min(l.b-1,start+Math.max(1,Math.round(st.doc.fps*.3)));
          const first=E.pose(l,start),last=E.pose(l,end),middle=l.keys.filter(k=>k.t>start&&k.t<end);
          if(l.keys.length+Number(!l.keys.some(k=>k.t===start))+Number(!l.keys.some(k=>k.t===end))>4096)throw Error('最多 4096 个关键帧');
          for(const k of middle)k.o*=((k.t-start)/(end-start));
          E.setKey(l,{...first,t:start,o:0,e:'匀速'});E.setKey(l,{...last,t:end});st.head=start;break;
        }
        case 'flip':case 'flipY':{
          const state=E.flipState(l,here(l));if(cmd==='flip')state.x=!state.x;else state.y=!state.y;
          E.setFlipKey(l,here(l),cmd==='flip'?state.x:null,cmd==='flipY'?state.y:null);break;
        }
        case 'delFlip':l.flipKeys=(l.flipKeys||[]).filter(k=>k.t!==here(l));break;
        case 'fill':trim(l,l.a,st.doc.n);break;
        case 'copy':st.selected=E.duplicate(st.doc,l).id;break;
        case 'park':l.off=true;break;
        case 'remove':{
          const j=st.doc.layers.indexOf(l);if(MW.Containers.isSlot(l)){l.off=true;MW.toast('已移回容器设置，关键帧已保留');break;}st.doc.layers.splice(j,1);
          st.selected=st.doc.layers[Math.max(0,j-1)]?.id;break;
        }
      }
      render();
    }

    return { action };
  }

  MW.Features.Composer.createComposerActions = createComposerActions;
})();
