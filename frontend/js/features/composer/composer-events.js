/* Layer: feature (composer)
 * Responsibility: Context menus, click dispatch, wheel zoom/scroll, and inspector input/change handlers.
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerEvents(ctx) -> { bindEvents }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerEvents(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, E, PT, Scrub, action, applyView, backLayer, bindScrub,
      boundSource, current, desk, displayTime, effectList, error, here, icon,
      inspector, key, keyBench, keyframe, layerGroups, library, localEffects, motion,
      now, play, recKey, remember, removeBaseKey, render, renderTemplatesPage, root,
      run, seek, select, setFxParamValue, setTrackValue, stop, sync, timeline,
      trim, view, applyFxEntryToLayer, choose, editPickedKeys, history, pickedIds, propsTools,
      runUI, visibleDisplayOrder, easeMenuItems,
      $,
      clamp,
    } = ctx;

    function bindEvents() {
      root.addEventListener('contextmenu',e=>{
        if(st.active&&st.doc&&st.page==='edit'&&e.target.closest('.cm-prop-row')&&!e.target.closest('[data-prop-key]')&&keyBench.propertyMenu(e)){
          e.preventDefault();e.stopPropagation();return;
        }
        if(!st.active||!st.doc||e.target.closest('input,textarea,select,[contenteditable="true"]'))return;
        if(e.defaultPrevented)return;
        e.preventDefault();
        if(st.page!=='edit')return;
        e.stopPropagation();
        if(!e.target.closest('#cmStage,#cmTracks,#cmControls,#cmEffects')&&!(e.target.closest('#cmGraphPane')&&e.target.closest('[data-g-kf]')))return;
        const upBtn=e.target.closest('[data-fxp-kind="userPreset"]');
        if(upBtn&&st.aeFxPanel){
          const pid=upBtn.dataset.fxpId,preset=st.aeFxPanel.getPreset(pid);
          if(preset){
            MW.showContext(e.clientX,e.clientY,[
              {label:`应用预设「${preset.name}」`,icon:'sparkle',action:()=>run('userPreset:'+pid)},
              {label:'重命名预设…',icon:'text',action:async()=>{const nm=await MW.native.prompt('预设名称',preset.name,'重命名动画预设');if(nm!=null&&st.aeFxPanel.renameUserPreset(pid,nm)){effectList();MW.toast('已重命名预设','ok',1200);}}},
              {label:'导出全部预设 JSON',icon:'download',action:()=>st.aeFxPanel.exportPresets()},
              {sep:true},
              {label:'删除预设',icon:'trash',danger:true,action:()=>{if(st.aeFxPanel.deleteUserPreset(pid)){effectList();MW.toast('已删除预设','ok',1200);}}},
            ]);return;
          }
        }
        const fxCardEl=e.target.closest('#cmControls .cm-fx-card[data-fx-card]');
        if(fxCardEl){
          const fid=+fxCardEl.dataset.fxCard,fxLayer=st.doc.layers.find(x=>x.id===fid);
          if(fxLayer){
            MW.showContext(e.clientX,e.clientY,[
              {label:fxLayer.hidden?'启用此效果':'停用此效果',icon:'eye',action:()=>run('eye:'+fid)},
              {label:'复制效果',icon:'copy',action:()=>run('copyFx:'+fid)},
              {label:'粘贴效果',icon:'sparkle',disabled:!st.copiedFx,action:()=>run('pasteFx:'+fid)},
              {sep:true},
              {label:'提前处理（上移）',icon:'arrow-up',disabled:!!fxLayer.lock,action:()=>run('earlier:'+fid)},
              {label:'推后处理（下移）',icon:'arrow-down',disabled:!!fxLayer.lock,action:()=>run('later:'+fid)},
              {sep:true},
              {label:'重置效果参数',icon:'refresh',disabled:!!fxLayer.lock,action:()=>run('resetFx:'+fid)},
              {label:'另存为动画预设…',icon:'save',action:()=>run('saveAnimPreset:'+fid)},
              {sep:true},
              {label:'删除此效果',icon:'trash',danger:true,disabled:!!fxLayer.lock,action:()=>run('dropFx:'+fid)},
            ]);return;
          }
        }
        const pd=e.target.closest('[data-prop-key]');
        if(pd&&PT&&st.propTools){
          const owner=st.doc.layers.find(x=>x.id===+pd.dataset.owner);
          const parsed=st.propTools.parseToken(pd.dataset.token);
          const entry=owner&&parsed?PT.entryOf(owner,parsed.kind==='prop'?parsed.prop:null,parsed.kind==='param'?parsed.paramKey:null):null;
          const key=entry&&entry.keys.find(x=>x.t===+pd.dataset.propKey);
          if(owner&&key){
            const focus=keyBench.idOf(pd);
            if(!st.selectedPropKeys.has(focus))st.selectedPropKeys=new Set([focus]);
            st.selected=owner.id;st.selectedIds=new Set([st.selected]);inspector();timeline();
            const acts=[{label:`跳转到第 ${key.t} 帧`,action:()=>seek(key.t)},
              ...easeMenuItems(key).map(x=>({...x,disabled:!!owner.lock||x.disabled})),{sep:true},...keyBench.keyMenu(key)];
            MW.showContext(e.clientX,e.clientY,acts);
            return;
          }
        }
        const td=e.target.closest('.cm-dot');
        if(td&&st.doc){
          const owner=st.doc.layers.find(x=>x.id===+td.dataset.id);
          const key=owner&&Array.isArray(owner.keys)?owner.keys.find(x=>x.t===+td.dataset.key):null;
          if(owner&&key){
            if(st.selected!==owner.id){st.selected=owner.id;inspector();timeline();}
            const acts=[
              {label:`跳转到第 ${key.t} 帧`,icon:'clock',action:()=>{seek(clamp(+key.t,0,st.doc.n-1),false);sync();}},
              {sep:true},
              ...easeMenuItems(key),
              {sep:true},
              {label:'删除该关键帧',icon:'trash',danger:true,disabled:!!owner.lock||owner.keys.length<=1,action:()=>removeBaseKey(owner,key)},
            ];
            MW.showContext(e.clientX,e.clientY,acts);
            return;
          }
        }
        const gk=e.target.closest('[data-g-kf]');
        if(gk&&st.doc){
          const owner=st.doc.layers.find(l=>l.id===+gk.dataset.gOwner),parsed=propsTools().parseToken(gk.dataset.gToken);
          if(owner?.lock)return MW.toast('图层已锁定','warn');
          const track=owner&&parsed&&PT.entryOf(owner,parsed.prop,parsed.paramKey);
          if(track){
            const key=track.keys.find(k=>k.t===+gk.dataset.gKf);if(!key)return;
            MW.showContext(e.clientX,e.clientY,[{label:`定位第 ${key.t} 帧`,action:()=>seek(key.t)},...easeMenuItems(key),
              {label:'删除属性点',danger:true,action:()=>{st.selected=owner.id;st.selectedPropKeys=new Set([`${owner.id}|${gk.dataset.gToken}|${key.t}`]);editPickedKeys(0);}}]);return;
          }
          const key=owner&&Array.isArray(owner.keys)?owner.keys.find(x=>x.t===+gk.dataset.gKf):null;
          if(owner&&key){
            const acts=[
              {label:`跳转到第 ${key.t} 帧`,icon:'clock',action:()=>{seek(clamp(+key.t,0,st.doc.n-1),false);sync();}},
              {sep:true},
              ...easeMenuItems(key),
              {sep:true},
              {label:'删除该关键帧',icon:'trash',danger:true,disabled:!!owner.lock||owner.keys.length<=1,action:()=>removeBaseKey(owner,key)},
            ];
            MW.showContext(e.clientX,e.clientY,acts);
            return;
          }
        }
        const fRow=e.target.closest('[data-folder]');
        if(fRow&&layerGroups){
          const fid=fRow.dataset.folder,members=st.doc.layers.filter(x=>x.extra?.folder?.id===fid);
          const folder={id:fid,name:members[0]?.extra?.folder?.name||'文件夹',open:layerGroups.isOpen(fid),allHidden:members.every(m=>!!m.hidden),allLocked:members.every(m=>!!m.lock)};
          MW.showContext(e.clientX,e.clientY,layerGroups.buildFolderMenu({folder,onCmd:(c,a)=>run(a!=null?c+':'+a:c)}));
          return;
        }
        const rowEl=e.target.closest('[data-row]');
        const inRow=e.target.closest('.cm-layer-row,.cm-prop-row,.cm-prop-group-row,.cm-folder-row,.cm-region-row');
        if(e.target.closest('#cmTracks')&&!rowEl&&!inRow){
          // 时间轴空白区 / 时间尺右键：仿 AE 基础图层创建（调整图层 / 纯色图层 / 空对象）。
          if(layerGroups){
            const items=layerGroups.buildTimelineMenu({
              x:e.clientX,y:e.clientY,doc:st.doc,now:now(),
              markerCount:(st.doc.markers||[]).length,
              fxCount:st.doc.layers.filter(x=>x.type==='效果'&&x.target>0&&String(x.fx||'').startsWith('color.')).length,
              showFxRows:st.showFxRows,
              onCmd:(c,a)=>run(a!=null?c+':'+a:c),onUndo:()=>history(),onRedo:()=>history(false),
              canUndo:!!st.undoStack.length,canRedo:!!st.redoStack.length,
            });
            MW.showContext(e.clientX,e.clientY,items);
          }else{
            MW.showContext(e.clientX,e.clientY,[
              {label:'新建调整图层（Adjustment Layer）',icon:'sparkle',action:()=>run('adjustLayer')},
              {label:'新建纯色图层（Solid Layer）',icon:'image',action:()=>run('solidLayer')},
              {label:'新建空对象（Null Object）',icon:'crosshair',action:()=>run('nullObject')},
              {sep:true},
              {label:'撤销',icon:'undo',disabled:!st.undoStack.length,action:()=>history()},
              {label:'重做',icon:'redo',disabled:!st.redoStack.length,action:()=>history(false)},
            ]);
          }
          return;
        }
        const row=rowEl,l=row?st.doc.layers.find(x=>x.id===+row.dataset.row):current();
        if(l&&!st.selectedIds.has(l.id)){st.selectedIds=new Set([l.id]);select(l);}
        else if(l){st.selected=l.id;inspector();timeline();}
        if(layerGroups){
          const ids=l?pickedIds(l.id):[];
          const tNow=now();
          const canSplit=!!(l&&!l.lock&&l.type!=='组合'&&tNow>l.a&&tNow<l.b-1);
          const items=layerGroups.buildContextMenu({
            x:e.clientX,y:e.clientY,doc:st.doc,layer:l,selectedIds:ids,now:tNow,canSplit,
            hasCopiedKey:!!st.copiedKey,hasCopiedFx:!!st.copiedFx,canUndo:!!st.undoStack.length,canRedo:!!st.redoStack.length,
            fxCount:l?localEffects(l.id).length:0,showFxRows:st.showFxRows,
            buildEffectMenu:st.aeMenu?()=>st.aeMenu.buildEffectMenu(id=>applyFxEntryToLayer(id,l)):null,
            onCmd:(c,a)=>run(a!=null?c+':'+a:c),onUndo:()=>history(),onRedo:()=>history(false),
          });
          MW.showContext(e.clientX,e.clientY,items);
          return;
        }
        const action=cmd=>()=>{if(!l||st.doc.layers.includes(l))return run(l?cmd+':'+l.id:cmd);};
        const actions=l?[
          ...(['角色','常驻立绘','场景','视频','文字'].includes(l.type)?[{label:'选择图片 / 素材…',icon:'image',action:action('pickLayerAsset')}]:[]),
          ...(!['效果','组合'].includes(l.type)?[{label:l.extra?.isContainer?'取消容器定义':'定义为容器（模板可替换）',icon:'boxes',action:action('defineContainer')},{sep:true}]:[]),
          {label:'记录关键帧',icon:'pin',disabled:!!l.lock,action:action('key')},
          {label:'复制图层',icon:'copy',action:action('copy')},
          {label:l.lock?'解锁图层':'锁定图层',icon:'lock',action:action('lock')},
          {label:l.hidden?'显示图层':'隐藏图层',icon:'eye',action:action('eye')},
          {label:'移到候场',icon:'layers',disabled:!!l.lock,action:action('park')},{sep:true}
        ]:[];
        actions.push(...['场景','角色','常驻立绘','视频','文字','音效'].map(type=>({label:'添加'+type+'容器',icon:'plus',action:()=>run('add:'+type)})));
        actions.push({label:'打开演出编辑',icon:'sparkle',action:()=>run('tab:效果预设')},{sep:true},
          {label:'撤销',icon:'undo',disabled:!st.undoStack.length,action:()=>history()},
          {label:'重做',icon:'redo',disabled:!st.redoStack.length,action:()=>history(false)});
        MW.showContext(e.clientX,e.clientY,actions);
      });
      root.addEventListener('click',e=>{
        const openMenu=root.querySelector('.cm-fxp-menu[open]');
        if(openMenu&&(!openMenu.contains(e.target)||e.target.closest('.cm-fxp-menu-pop button')))openMenu.open=false;
        const openFxMenu=root.querySelector('.cm-fx-menu[open]');
        if(openFxMenu&&(!openFxMenu.contains(e.target)||e.target.closest('.cm-fx-menu-pop button')))openFxMenu.open=false;
        const fxpToggle=e.target.closest('[data-fxp-toggle]');
        if(fxpToggle&&st.aeFxPanel){st.aeFxPanel.toggleSection(fxpToggle.dataset.fxpToggle);effectList();return;}
        const fxpClear=e.target.closest('[data-fxp-clear]');
        if(fxpClear){st.filter='';const inp=$('#cmSearch');if(inp){inp.value='';inp.focus();}library();return;}
        const fxpExp=e.target.closest('[data-fxp-expand]');
        if(fxpExp&&st.aeFxPanel){st.aeFxPanel.setAllOpen(fxpExp.dataset.fxpExpand==='1');effectList();return;}
        const fxpIo=e.target.closest('[data-fxp-io]');
        if(fxpIo&&st.aeFxPanel){
          if(fxpIo.dataset.fxpIo==='export'){st.aeFxPanel.exportPresets();MW.toast('已导出动画预设 JSON','ok',1400);}
          else choose('.json',async f=>{
            try{const n=st.aeFxPanel.importPresetsFromText(await f.text());effectList();MW.toast(`已导入 ${n} 个动画预设`,'ok',1600);}
            catch(err){MW.toast('导入预设失败：'+(err&&err.message?err.message:err),'err',3600);}
          });
          return;
        }
        const colorTagBtn=e.target.closest('[data-color-tag]');
        if(colorTagBtn&&st.doc&&st.aeMenu){
          e.preventDefault();e.stopPropagation();
          const lid=+colorTagBtn.dataset.colorTag,ly=st.doc.layers.find(x=>x.id===lid);if(!ly)return;
          const r=colorTagBtn.getBoundingClientRect();
          MW.showContext(r.right+4,r.top,st.aeMenu.LABEL_SWATCHES.map(([k,label])=>({label,swatch:k,checked:(ly.extra?.colorTag||'')===k,action:()=>run(`setColorTag:${lid}:${k}`)})));
          return;
        }
        const fxChip=e.target.closest('.cm-row-fx-chip');
        if(fxChip&&st.doc){e.preventDefault();e.stopPropagation();run('toggleFxRows');return;}
        const nameHit=e.detail===2?e.target.closest('[data-layer-name]'):null;
        if(nameHit&&st.doc){
          const l=st.doc.layers.find(x=>x.id===+nameHit.dataset.layerName);
          if(l&&!l.lock)run('renameLayer:'+l.id);
          return;
        }
        const selHit=e.target.closest('[data-cm^="select:"]');
        if(selHit&&st.doc)st.selectedPropKeys.clear();
        if(selHit&&st.doc&&(e.ctrlKey||e.metaKey||e.shiftKey)){
          e.preventDefault();e.stopPropagation();
          const id=+selHit.dataset.cm.slice(7);
          if(e.ctrlKey||e.metaKey){
            const visible=new Set(visibleDisplayOrder());
            st.selectedIds=new Set([...st.selectedIds].filter(x=>visible.has(x)));
            if(st.selectedIds.has(id)&&st.selectedIds.size>1){
              st.selectedIds.delete(id);if(id===st.selected)st.selected=[...st.selectedIds].at(-1);
            }else{st.selectedIds.add(id);st.selected=id;}
          }else if(e.shiftKey){
            const order=visibleDisplayOrder(),a=order.indexOf(st.selected),b=order.indexOf(id);
            if(a>=0&&b>=0){const lo=Math.min(a,b),hi=Math.max(a,b);st.selectedIds=new Set(order.slice(lo,hi+1));st.selected=id;}
            else{st.selectedIds=new Set([id]);st.selected=id;}
          }
          inspector();timeline();sync();return;
        }
        const dot=e.target.closest('[data-prop-key]');
        if(dot&&st.doc){
          if(e.shiftKey)return;
          const owner=st.doc.layers.find(x=>x.id===+dot.dataset.owner);seek(clamp(+dot.dataset.propKey,0,st.doc.n-1),false);if(owner&&st.selected!==owner.id){st.selected=owner.id;inspector();}timeline();sync();return;
        }
        const b=e.target.closest('[data-cm]');
        if(b&&!b.disabled){if(b.dataset.cm.startsWith('select:'))st.selectedIds=new Set([+b.dataset.cm.slice(7)]);runUI(b.dataset.cm);}
      });
      bindScrub();
      root.addEventListener('wheel',e=>{
        if(!st.active||st.page==='rack'||!st.doc||!e.target.closest('#cmViewport'))return;
        e.preventDefault();
        const factor=e.deltaY<0?1.12:1/1.12;
        view.zoom=clamp(view.zoom*factor,0.5,4);
        applyView();
      },{passive:false});
      window.addEventListener('keyup',e=>{
        if(e.key===' '&&st.spaceDown){
          e.preventDefault();
          st.spaceDown=false;document.body.classList.remove('cm-space');
          const ae=document.activeElement,typing=!!ae&&(ae.isContentEditable||['input','textarea','select'].includes((ae.tagName||'').toLowerCase()));
          if(!st.spaceUsed&&st.active&&st.page==='edit'&&!typing){play();}
          st.spaceUsed=false;
        }
      });
      window.addEventListener('blur',()=>{st.spaceDown=false;st.spaceUsed=false;document.body.classList.remove('cm-space','cm-panning');});
      root.addEventListener('input',e=>{
        if(e.target.id==='cmSearch'){st.filter=e.target.value;const clr=$('[data-fxp-clear]');if(clr)clr.hidden=!st.filter;effectList();return;}
        if(e.target.id==='cmTplSearch'){st.tplQuery=e.target.value;const pos=e.target.selectionStart;renderTemplatesPage();const el=$('#cmTplSearch');if(el){el.focus();try{el.setSelectionRange(pos,pos);}catch{}}return;}
        if(e.target.id==='cmBinSearch'){st.binFilter=e.target.value;const pos=e.target.selectionStart;library();const el=$('#cmBinSearch');if(el){el.focus();try{el.setSelectionRange(pos,pos);}catch{}}return;}
        if(e.target.id==='cmTlFilter'){st.tlFilter=e.target.value;const pos=e.target.selectionStart;timeline();sync();const el=$('#cmTlFilter');if(el){el.focus();try{el.setSelectionRange(pos,pos);}catch{}}return;}
        if(e.target.id==='cmZoomSlider'&&st.doc){st.zoom=clamp(Math.round(Math.pow(2,+e.target.value)),1,64);timeline();sync();return;}
        if(e.target.hasAttribute('data-fx-slider')&&st.doc){
          const tok=e.target.dataset.fxSlider,cut=tok.indexOf(':');
          const fid=+tok.slice(0,cut),key=tok.slice(cut+1),f=st.doc.layers.find(x=>x.id===fid);
          if(!f||f.lock)return;
          const v=+e.target.value;if(!Number.isFinite(v))return;
          stop();setFxParamValue(f,key,v,true);
          const wrap=e.target.closest('.cm-fx-numwrap'),num=wrap?.querySelector('input[data-scrub]');
          if(num)num.value=Math.round(v*1000)/1000;
          sync();
        }
      });
      root.addEventListener('change',async e=>{
        if(e.target.closest('#cmRack'))return;
        if(st.suppressChange)return;
        // 筛选框失焦也会触发 change；它不代表模型改动，不能记撤销或重绘时间轴吞掉下一次点击。
        if(['cmTlFilter','cmSearch','cmTplSearch','cmBinSearch'].includes(e.target.id))return;
        const el=e.target,d=el.dataset,l=current(),val=el.value;
        const number=Scrub?Scrub.parseNumber(val,el,0):clamp(+val,el.min===''?-Infinity:+el.min,el.max===''?Infinity:+el.max);
        if(el.id==='cmAlignRef'){desk.reference=val;return;}
        if(el.hasAttribute('data-control')&&st.doc){
          const ctl=(st.doc.controls||[]).find(c=>c.id===el.dataset.control);if(!ctl)return;
          stop();remember();ctl.value=number;
          for(const t of ctl.targets||[]){
            const tl=st.doc.layers.find(x=>x.id===t.layer);if(!tl||tl.lock||!['x','y','s','r','o'].includes(t.prop))continue;
            const raw=number*(t.scale??1)+(t.offset??0);
            const lim=t.prop==='s'?[0,1000]:t.prop==='o'?[0,100]:t.prop==='r'?[-3600,3600]:[-9999,9999];
            keyframe(tl,{[t.prop]:clamp(Math.round(raw*100)/100,lim[0],lim[1])});
          }
          render();return;
        }
        if(el.hasAttribute('data-ctl-name')&&st.doc){
          const ctl=(st.doc.controls||[]).find(c=>c.id===el.dataset.ctlName);if(!ctl)return;
          stop();remember();ctl.name=String(val||'').trim().slice(0,40)||ctl.name;render();return;
        }
        if((el.hasAttribute('data-rgn-start')||el.hasAttribute('data-rgn-end'))&&st.doc){
          const id=el.dataset.rgnStart||el.dataset.rgnEnd,r=(st.doc.regions||[]).find(x=>x.id===id);if(!r)return;
          stop();remember();
          if(el.hasAttribute('data-rgn-start'))r.start=clamp(Math.round(+val||0),0,Math.max(0,st.doc.n-1));
          else r.end=clamp(Math.round(+val||1),1,st.doc.n);
          if(r.end<=r.start)r.end=Math.min(st.doc.n,r.start+1);
          if(r.start>=r.end)r.start=Math.max(0,r.end-1);
          render();return;
        }
        if(el.hasAttribute('data-slot-bind')&&l&&!l.lock){
          const src=val&&boundSource(l,val);
          if(val&&(!src||src==='NA'))MW.toast('当前缺少绑定素材，套用前请选择对应角色或台词。','warn');
          stop();remember();l.extra??={};if(val)l.extra.素材绑定=val;else delete l.extra.素材绑定;
          if(src&&src!=='NA')l.src=src;render();return;
        }
        if(el.hasAttribute('data-parent-group')&&l&&!l.lock){
          try{E.validateGroups(st.doc.layers.map(x=>x===l?{...x,parent:+val}:x));el.value=l.parent||0;
            if(await desk.relation([l],st.doc.layers.find(g=>g.id===+val)?.name,msg=>desk.compare('变更父级',msg,'确认绑定'))&&st.doc.layers.includes(l)&&!l.lock){stop();remember();l.parent=+val;render();}}
          catch(err){el.value=l.parent||0;error(err);}return;
        }
        if(el.hasAttribute('data-row-blend')&&st.doc){
          const rl=st.doc.layers.find(x=>x.id===+el.dataset.rowBlend);if(!rl||rl.lock)return;
          stop();remember();rl.blend=val;render();return;
        }
        if(el.hasAttribute('data-row-parent')&&st.doc){
          const rl=st.doc.layers.find(x=>x.id===+el.dataset.rowParent);if(!rl||rl.lock)return;
          try{E.validateGroups(st.doc.layers.map(x=>x===rl?{...x,parent:+val}:x));el.value=rl.parent||0;
            if(await desk.relation([rl],st.doc.layers.find(g=>g.id===+val)?.name,msg=>desk.compare('变更父级',msg,'确认绑定'))&&st.doc.layers.includes(rl)&&!rl.lock){stop();remember();rl.parent=+val;render();}}
          catch(err){el.value=rl.parent||0;error(err);}return;
        }
        if(el.hasAttribute('data-solid-color')&&l&&!l.lock&&st.doc){
          const color=String(el.value||'').toLowerCase();
          if(!/^#[0-9a-f]{6}$/.test(color))return;
          stop();remember();l.src=color;render();return;
        }
        if(el.id==='cmQuickAeFx'){const fxId=val;el.value='';if(fxId)run('fx:'+fxId);return;}
        if(el.id==='cmPlaySpeed'){return run('setSpeed:'+val);}
        if(el.id==='cmPreviewRes'){return run('setRes:'+val);}
        if(el.id==='cmViewZoomPreset'){if(val){view.zoom=Number(val)||1;view.x=0;view.y=0;applyView();}el.value='';return;}
        if(el.id==='cmGroup'){st.section=val;effectList();return;}
        if(el.id==='cmFrame'){const was=now();seek(+val,false);motion.scrubbed(was,now());return;}
        if(el.hasAttribute('data-track-input')&&st.doc){
          const owner=st.doc.layers.find(x=>x.id===+el.dataset.owner),tr=propsTools().parseToken(el.dataset.token);
          if(!owner||owner.lock||!tr)return;
          // 录制中松手提交不打断播放：拖动过程已按实时帧打过点，这里只把最终值落在当前帧
          if(st.rec){if(tr.kind==='prop')recKey(owner,{[tr.prop]:number});else setTrackValue(owner,tr,number);}
          else{stop();remember();setTrackValue(owner,tr,number);}
          const badge=$('.cm-state');if(badge){badge.textContent='有修改';badge.dataset.state='dirty';}MW.$('#undoBtn').disabled=false;MW.$('#redoBtn').disabled=true;
          timeline();sync();return;
        }
        if(el.hasAttribute('data-fx-param')&&st.doc){
          const [fid,key]=String(el.dataset.fxParam).split(':');const f=st.doc.layers.find(x=>x.id===+fid);
          if(!f||f.lock)return;
          stop();remember();const numeric=el.hasAttribute('data-scrub')||el.type==='number';
          setFxParamValue(f,key,numeric?number:val,numeric);
          if(numeric)el.value=number;
          timeline();
          const badge=$('.cm-state');if(badge){badge.textContent='有修改';badge.dataset.state='dirty';}MW.$('#undoBtn').disabled=false;MW.$('#redoBtn').disabled=true;
          sync();return;
        }
        if(d.l==='name'&&l&&!l.lock){
          el.value=l.name;const name=await desk.nameFor(l,val);if(name&&st.doc?.layers.includes(l)&&!l.lock){stop();remember();l.name=name;render();}return;
        }
        if(val===''&&(el.type==='number'||el.hasAttribute('data-scrub'))){sync();return;}
        if(el.id==='cmTitle'){remember();st.doc.name=val.trim().replace(/[|\r\n]/g,'·')||'未命名演出';el.value=st.doc.name;}
        else if(el.id==='cmDuration'){
          el.value=displayTime(st.doc.n);return motion.resize(Math.max(1,Math.round(number*st.doc.fps)));
        }else{
          if(!l||l.lock)return;stop();remember();
          if(d.l){if(d.l==='src'){if(l.extra)delete l.extra.素材绑定;l.dy=0;l.sourceName='';}l[d.l]=d.l==='target'?+val:val;if(d.l==='src'||d.l==='name')library();if(d.l==='target'||d.l==='name'||d.l==='src')inspector();}
          else if(d.time){const t=Math.round(+val*st.doc.fps);trim(l,d.time==='a'?Math.min(l.b-1,t):l.a,d.time==='b'?t:l.b);st.head=here(l);el.value=displayTime(l[d.time]);}
          else if(d.pose){keyframe(l,{[d.pose]:d.pose==='e'?val:number});if(el.hasAttribute('data-scrub')||el.type==='number')el.value=number;}
          else if(d.param&&PT.has(l,null,d.param)){PT.setKey(l,null,d.param,here(l),number,undefined,E.newId);el.value=number;}
          else if(d.param&&E.pose(l,here(l)).v?.[d.param]!=null){keyframe(l).v[d.param]=number;el.value=number;}
          else if(d.param){const numeric=el.hasAttribute('data-scrub')||el.type==='number';l.p[d.param]=numeric?String(number):val;el.value=l.p[d.param];if(d.param==='layer'){if(val==='back')backLayer(l);else{st.doc.layers.splice(st.doc.layers.indexOf(l),1);st.doc.layers.push(l);}}}
        }
        const badge=$('.cm-state');if(badge){badge.textContent='有修改';badge.dataset.state='dirty';}MW.$('#undoBtn').disabled=false;MW.$('#redoBtn').disabled=true;if(st.page==='edit'){timeline();sync();}
      });
    }

    return { bindEvents };
  }

  MW.Features.Composer.createComposerEvents = createComposerEvents;
})();
