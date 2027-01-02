/* Layer: feature (composer)
 * Responsibility: Slot bindings, template panels, inspector UI, ColorLab hydration, auto levels, LUT cube export/import, and workspace DOM mounting.
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerInspector(ctx) -> { slotBindings, boundSource, templatePanels, inspector, hydrateColorLab, applyAutoLevels, exportLutCube, applyLutFile, fxMissingNotice, mount, layerHasAnim }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerInspector(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, PT, btn, current, defs, desk, ico, icon,
      isSolidLayer, layout, onStage, opts, regionKindList, remember, render, root,
      sources, stop, adjustmentStack, checkedLine, draw, fxStackOf, key, localEffects,
      originLabel,
      $,
      S, esc,
    } = ctx;

    function slotBindings(l){
      const scene=l.type==='场景';if(!scene&&!['角色','常驻立绘'].includes(l.type))return [];
      const choices=[['','固定素材'],scene?['background','当前背景']:['speaker','当前说话人']];
      if(!scene)choices.push(['current_diff','当前差分（随情绪切换）']);
      choices.push(['current_persistent','当前常驻对象（立绘/气泡）']);
      if(!scene)for(const c of S.summary?.characters||[]){
        const key=JSON.stringify([c.name,c.subtype||'default']);
        choices.push([key,`${c.name} · ${c.subtype||'默认'}`]);
        for(const [expression,source] of Object.entries(c.portraits||{})){
          if(source&&expression!=='default'&&expression!==c.subtype)choices.push([JSON.stringify([c.name,c.subtype||'default',expression]),`${c.name} · ${c.subtype||'默认'} · ${expression}`]);
        }
      }
      return choices;
    }
    function boundSource(l,kind){
      const line=S.selection.line,st=MW.stmtOfLine(line),seg=st&&MW.segAt(st.start);
      const dialog=seg?.dialogue||S.tl?.segments.findLast(s=>s.line<=line&&s.dialogue)?.dialogue;
      const sp=dialog?.speakers?.[0];
      if(kind==='background')return seg?.scene.background?.key;
      if(kind==='speaker')return sp?.portrait;
      if(kind==='current_diff'){
        if(!sp)return;
        const c=S.summary?.characters?.find(c=>c.name===sp.name&&(c.subtype||'default')===(sp.subtype||'default'));
        return [sp.portrait,c?.portraits?.[sp.subtype],c?.portraits?.default,c?.portraits?.[c?.subtype]].find(v=>v&&v!=='NA');
      }
      if(kind==='current_persistent'){
        const sceneSeg=seg||S.tl?.segments.findLast(s=>s.line<=line);
        const sprites=(sceneSeg?.scene?.sprites||[]).filter(x=>(x.alpha??100)>0);
        const bubbles=(sceneSeg?.scene?.bubbles||[]).filter(x=>x.persistent);
        const img=sprites.filter(x=>x.persistent).at(-1)?.portrait||bubbles.at(-1)?.image||bubbles.at(-1)?.media||sprites.at(-1)?.portrait;
        return img&&img!=='NA'?img:undefined;
      }
      let binding;try{binding=JSON.parse(kind);}catch{return;}
      if(!Array.isArray(binding)||![2,3].includes(binding.length))return;
      const [name,subtype,expression]=binding,c=S.summary?.characters?.find(c=>c.name===name&&(c.subtype||'default')===subtype);
      if(expression!=null)return c?.portraits&&Object.hasOwn(c.portraits,expression)?c.portraits[expression]:undefined;
      return c?.portraits?.[c.subtype]||S.summary?.mediaAssets?.[c?.animation]||c?.portraits?.default;
    }
    function templatePanels(l){
      const props=[['x','水平 X'],['y','垂直 Y'],['s','缩放 %'],['r','旋转 °'],['o','不透明 %']];
      const controls=Array.isArray(st.doc.controls)?st.doc.controls:[];
      const regions=Array.isArray(st.doc.regions)?st.doc.regions:[];
      const layerName=id=>st.doc.layers.find(x=>x.id===id)?.name||'未知图层';
      const propName=p=>props.find(x=>x[0]===p)?.[1]||p;
      const ctlRows=controls.map(c=>{
        const targets=(c.targets||[]);
        const options=st.doc.layers.filter(x=>!['音效'].includes(x.type)).flatMap(x=>props.map(([p,n])=>[x.id+'|'+p,`${x.name} · ${n}`]));
        return `<div class="cm-ctl-row" data-ctl-row="${esc(c.id)}">
          <div class="cm-line"><b>${esc(c.name)}</b><span class="grow"></span>${btn('ctlDrop:'+c.id,'删除','trash')}</div>
          <div class="cm-pair"><label>控制名称<input data-ctl-name="${esc(c.id)}" value="${esc(c.name)}" maxlength="40"></label><label>当前值<input data-control="${esc(c.id)}" type="number" min="${c.min??-9999}" max="${c.max??9999}" step="${c.step??1}" value="${Math.round((c.value??0)*100)/100}"></label></div>
          <div class="cm-ctl-targets">${targets.map((t,i)=>`<button type="button" class="cm-chip" data-cm="ctlDropTarget:${esc(c.id)}:${i}" title="点击移除这个联动属性">${esc(layerName(t.layer))} · ${esc(propName(t.prop))} ✕</button>`).join('')||'<small>还没有联动属性</small>'}</div>
          <div class="cm-line"><select data-ctl-target="${esc(c.id)}">${opts(options,'')}</select>${btn('ctlAddTarget:'+c.id,'+ 联动属性','plus')}</div>
        </div>`;
      }).join('');
      const rgnRows=regions.map(r=>`<div class="cm-rgn-row" data-rgn-row="${esc(r.id)}">
        <div class="cm-line"><b>${esc(r.name||r.kind)}</b><small>${esc(regionKindList.find(k=>k[0]===r.kind)?.[1]||r.kind)}</small><span class="grow"></span>${btn('rgnDrop:'+r.id,'删除','trash')}</div>
        <div class="cm-pair"><label>起帧<input data-rgn-start="${esc(r.id)}" type="number" min="0" max="${st.doc.n-1}" value="${r.start}"></label><label>止帧<input data-rgn-end="${esc(r.id)}" type="number" min="1" max="${st.doc.n}" value="${r.end}"></label></div>
      </div>`).join('');
      return `<details class="cm-fold-sec cm-template-panels"${controls.length||regions.length?' open':''}><summary>模板外部控制与区域 <small>${controls.length} 项控制 · ${regions.length} 段区域</small></summary><h3>模板外部控制 <small>${controls.length} 项</small></h3>
        ${ctlRows||'<p>把常用参数做成外部控制；套用时只改这里，不必打开图层。</p>'}
        <div class="cm-line">${btn('ctlAdd','新建外部控制','plus')}</div>
        <h3>固定 / 伸缩 / 循环区域 <small>${regions.length} 段</small></h3>
        ${rgnRows||'<p>标记入场、停留、等待或循环段；套用到不同时长时按区域伸缩。</p>'}
        <div class="cm-line"><select id="cmRgnKind">${opts(regionKindList,'stretch')}</select>${btn('rgnAdd','在播放头添加区域','plus')}</div>
      </details>`;
    }
    function inspector(){
      const box=$('#cmControls'),l=current(),prevBody=box.querySelector('.cm-insp-body'),top=box.dataset.tab===st.inspTab&&box.dataset.source===st.doc.docId?prevBody?.scrollTop||0:0;
      box.dataset.source=st.doc.docId;
      box.dataset.tab=st.inspTab;
      if(!l){delete box.dataset.id;box.innerHTML=`<div class="cm-tabs"><button type="button" class="on">特效控件</button></div><div class="cm-insp-body"><p class="cm-fx-empty">先在时间轴选择图层。</p>${btn('goPresets','浏览效果预设')}</div>`;return;}
      box.dataset.id=l.id;
      const {stack:fxStack}=fxStackOf(l);
      const tabs=`<div class="cm-tabs" role="tablist" aria-label="属性面板切换">
        <button type="button" role="tab" aria-selected="${st.inspTab==='fx'}" data-cm="inspTab:fx" class="${st.inspTab==='fx'?'on':''}">特效控件${fxStack.length?` <small class="cm-tab-cnt">${fxStack.length}</small>`:''}</button>
        <button type="button" role="tab" aria-selected="${st.inspTab==='props'}" data-cm="inspTab:props" class="${st.inspTab==='props'?'on':''}">图层属性</button>
      </div>`;
      if(st.inspTab==='fx'){
        const lutHtml=l.fx==='cine.lut'&&MW.Features?.Composer?.LutGallery?MW.Features.Composer.LutGallery.html(l.p?.look||'',esc):'';
        const labHtml=l.fx==='cine.lut'&&MW.Features?.Composer?.ColorLab?MW.Features.Composer.ColorLab.html(esc):'';
        const levelsScopeHtml=l.fx==='cine.levels'&&MW.Features?.Composer?.LutGallery?MW.Features.Composer.LutGallery.scopeHtml(true):'';
        box.innerHTML=tabs+`<div class="cm-insp-body is-fx">${l.lock?`<div class="cm-line cm-fx-lock">图层已锁定 ${btn('lock:'+l.id,'解锁','unlock')}</div>`:''}${l.extra?.battleLog?btn('openBattle','编辑战斗日志','film','cm-wide'):''}${fxMissingNotice(l)}${adjustmentStack(l)}${levelsScopeHtml}${lutHtml}${labHtml}${fxStack.length?'':`<div class="cm-line cm-fx-start">${btn('goProps',l.type==='音效'?'音量与倍速':'位置与透明度')}${btn('goPresets','浏览效果预设')}</div>`}</div>`;
        const nb=box.querySelector('.cm-insp-body');if(nb)nb.scrollTop=top;
        if(levelsScopeHtml)MW.Features.Composer.LutGallery.hydrateScope(box,$('#cmCanvas'),{onAutoLevels:()=>applyAutoLevels(l)});
        if(lutHtml)MW.Features.Composer.LutGallery.hydrate(box,$('#cmCanvas'),{onDropFile:file=>applyLutFile(l,file),onExportCube:()=>exportLutCube(l),onCompare:on=>{st.bypassLayerId=on?l.id:0;draw();}});
        if(labHtml)hydrateColorLab(box,l);return;
      }
      const def=defs.get(l.fx),fx=l.type==='效果',video=l.type==='视频',isAdjust=l.fx==='adjust.layer',isSolid=isSolidLayer(l),isNull=!!(l.type==='组合'&&l.extra?.nullObject),isTransform=String(l.fx||'').startsWith('transform.');
      const owner=isAdjust?l:(fx?(st.doc.layers.find(x=>x.id===l.target)||l):l);
      const choices=sources(l.type);if(!choices.some(([v])=>v===l.src))choices.unshift([l.src,String(l.src||'').replace(/\\/g,'/').split('/').pop()||'未选择']);
      let source='';
      if(l.type==='音效'){
        box.innerHTML=tabs+`<div class="cm-insp-body"><div class="cm-insp-title"><b>${icon('audio-lines')}音效属性</b><span class="grow"></span>${btn('park','候场','','','移回容器设置，不丢关键帧')}${btn('copy','', 'copy','','复制图层')}</div><fieldset ${l.lock?'disabled':''}><label>名称<input data-l="name" value="${esc(l.name)}" maxlength="54"></label><label>声音<select data-l="src" id="cmSource">${opts(choices,l.src)}</select></label><label>音量 %<input type="number" min="0" max="100" data-param="volume" value="${esc(l.p.volume)}"></label><label>播放倍速<input type="number" min="0.25" max="4" step="0.05" data-param="rate" value="${esc(l.p.rate)}"></label><p>拖动时间轴色块设置落点，拖两端裁剪区间。打开声音后播放试听。</p></fieldset>${templatePanels(l)}</div>`;
        const nb=box.querySelector('.cm-insp-body');if(nb)nb.scrollTop=top;return;
      }
      if(fx){
        if(isAdjust)source='<p class="cm-adjust-note">调整图层：统一处理绘制顺序位于它下方的全部图层。把它排到要影响的图层上方，在「特效控件」中修改参数即可。</p>';
        else if(isTransform)source='<p class="cm-adjust-note">预设变换效果：作为独立效果图层镜像绘制顺序位于本层下方的全部画面；在时间轴调整它的片段区间即可控制生效范围。</p>';
        else{
          const acts=l.fx.startsWith('act.');const targets=onStage().filter(x=>(l.fx!=='cine.eyelid'||x.type==='场景')&&!['效果','音效'].includes(x.type)&&(!acts||['角色','常驻立绘'].includes(x.type))).map(x=>[x.id,x.name]);
          if(!acts&&l.fx!=='cine.eyelid')targets.unshift([0,'下方所有图层（独立特效）']);
          source=`<label>作用对象<select data-l="target">${opts(targets,l.target)}</select></label>`;
          if(l.fx==='cine.lut'){
            source+=btn('lutImport','导入色表 · CUBE / PNG','upload');
            if(MW.Features?.Composer?.LutGallery)source+=MW.Features.Composer.LutGallery.html(l.p?.look||'',esc);
            if(MW.Features?.Composer?.ColorLab)source+=MW.Features.Composer.ColorLab.html(esc);
          }else if(l.fx==='cine.levels'&&MW.Features?.Composer?.LutGallery){
            source+=MW.Features.Composer.LutGallery.scopeHtml(true);
          }
        }
      }else if(l.type==='组合'){
        source=isNull?'<p class="cm-adjust-note">空对象（Null Object）：只作为父级变换控制点，不直接绘制画面；把其他图层的「父级」设为它即可联动位置/旋转/缩放。</p>'
          :`<div class="cm-line">${btn('inside:'+l.id,'进入组合')}${btn('soloGroup:'+l.id,desk.solo?'退出独显':'临时独显')}${btn('ungroup','解散组合')}</div><p>子层保留各自的动画，组合整体使用下方变换。解散时移除组合自身的动画。</p>`;
      }else if(l.extra?.battleLog)source=`<p>${l.extra.battleLog.moves.length} 次行动 · 变换关键帧控制整个镜头</p>${btn('openBattle','编辑战斗日志','film','cm-wide')}`;
      else if(l.type==='文字')source=`<label>文字<input data-l="src" value="${esc(l.src)}" placeholder="使用 ^ 换行"></label>${def?.sample?`<p>${esc(def.doc)} 用 ^ 换行。</p>`:''}`;
      else if(isSolid)source=`<label>纯色颜色<input type="color" data-solid-color value="${esc(l.src)}"></label><p class="cm-adjust-note">纯色图层：整屏填充当前颜色，可像普通图层一样裁剪区间、加关键帧、设父级或混合模式。</p>`;
      else source=`<label>素材<select data-l="src" id="cmSource">${opts(choices,l.src)}</select></label><div class="cm-line">${btn('upload',video?'替换视频':'替换图片','upload')}</div>${video?`<div class="cm-line">${btn('fitVideo','匹配视频时长','clock')}${btn('fill','铺到结尾')}</div>`:''}`;
      const bindings=slotBindings(l);
      if(bindings.length&&!isSolid)source+=`<label title="插入时按当前台词取背景、说话人、差分或常驻对象，保存到当前实例；手动换图改为固定素材">素材槽 ${l.id} · 绑定<select data-slot-bind>${opts(bindings,l.extra?.素材绑定||'')}</select></label>`;
      const fields=video?[{key:'in',name:'素材入点（秒）',min:0,max:6000,step:.01},{key:'loop',name:'循环',options:[{label:'不循环',value:'0'},{label:'循环',value:'1'}]},{key:'key',name:'超级键',options:[{label:'不抠像',value:'none'},{label:'绿幕',value:'green'},{label:'蓝幕',value:'blue'},{label:'自定义颜色',value:'custom'}]},{key:'keycolor',name:'抠像颜色',type:'color'},{key:'tolerance',name:'抠像容差',min:0,max:100,step:1},{key:'softness',name:'抠像柔边',min:0,max:100,step:1},{key:'spill',name:'溢色抑制',min:0,max:100,step:1},{key:'edge',name:'边缘收缩',min:-100,max:100,step:1},{key:'feather',name:'边缘羽化',min:0,max:100,step:1}]:[];
      const alignStrip=['角色','常驻立绘','视频','文字','组合'].includes(owner?.type)&&!isAdjust
        ? `<div class="cm-align-strip" role="toolbar" aria-label="画布对齐">
            <select aria-label="对齐和分布基准" id="cmAlignRef">${opts([['canvas','画布'],['main','主选中'],['selection','选区']],desk.reference)}</select>
            ${btn('align:dx','横分','','','水平均分')}${btn('align:dy','纵分','','','垂直均分')}
            <button type="button" data-cm="align:left" title="左对齐">左</button>
            <button type="button" data-cm="align:cx" title="水平居中">中</button>
            <button type="button" data-cm="align:right" title="右对齐">右</button>
            <button type="button" data-cm="align:top" title="顶对齐">顶</button>
            <button type="button" data-cm="align:cy" title="垂直居中">纵</button>
            <button type="button" data-cm="align:bottom" title="底对齐">底</button>
            <button type="button" data-cm="align:fit" title="适配画布大小 (Ctrl+Alt+F)">适配</button>
          </div>` : '';
      box.innerHTML=tabs+`<div class="cm-insp-body"><div class="cm-insp-title"><b>${icon(ico[l.type]||'box')}${fx?'特效图层':'图层信息'}</b><span class="grow"></span>${!fx&&l.type!=='组合'?btn('park','候场','','','移回容器设置，不丢关键帧'):''}${btn('copy','', 'copy','','复制图层')}${fx?btn('remove','','trash','','移除效果'):''}</div>
        ${l.lock?`<div class="cm-line">图层已锁定 ${btn('lock:'+l.id,'解锁','unlock')}</div>`:''}
        ${!fx?`<div class="cm-jump-props">${btn('goProps','在时间轴调整变换','','','定位到位置、缩放、旋转、不透明度')}</div>`:''}
        ${alignStrip}
        ${fxMissingNotice(l)}
        <fieldset ${l.lock?'disabled':''}><label>${fx?'效果':'图层'}名称<input data-l="name" value="${esc(l.name)}" maxlength="54"></label>${source}
        ${originLabel()}
        ${fx||isNull?'':`<div class="cm-line">${btn('wrap','新建外层组合')}${l.parent?btn('select:'+l.parent,'返回上层'):''}</div>`}
        ${fields.length?`<h3>${esc(def?.name||'视频')} · 参数</h3>${fields.map(p=>`<label>${esc(p.name)}${p.options?`<select data-param="${p.key}">${opts(p.options.map(o=>[o.value,o.label]),l.p[p.key])}</select>`:p.type==='color'||p.type==='text'?`<input data-param="${p.key}" type="${p.type}" value="${esc(l.p[p.key])}">`:`<input data-param="${p.key}" type="text" inputmode="decimal" data-scrub data-step="${p.step||1}" min="${p.min??''}" max="${p.max??''}" value="${esc(l.p[p.key])}">`}</label>`).join('')}`:''}
        </fieldset>${templatePanels(l)}</div>`;
      const nb=box.querySelector('.cm-insp-body');if(nb)nb.scrollTop=top;
      if(l.fx==='cine.levels'&&MW.Features?.Composer?.LutGallery)MW.Features.Composer.LutGallery.hydrateScope(box,$('#cmCanvas'),{onAutoLevels:()=>applyAutoLevels(l)});
      if(l.fx==='cine.lut'&&MW.Features?.Composer?.LutGallery)MW.Features.Composer.LutGallery.hydrate(box,$('#cmCanvas'),{onDropFile:file=>applyLutFile(l,file),onExportCube:()=>exportLutCube(l),onCompare:on=>{st.bypassLayerId=on?l.id:0;draw();}});
      if(l.fx==='cine.lut'&&MW.Features?.Composer?.ColorLab)hydrateColorLab(box,l);
    }
    function hydrateColorLab(box,l){
      if(!MW.Features?.Composer?.ColorLab)return;
      let cdlOrigP=null;
      MW.Features.Composer.ColorLab.hydrate(box,$('#cmCanvas'),{
        getRawCanvas:()=>{
          const prev=st.bypassLayerId;st.bypassLayerId=l.id;draw();
          const cv=$('#cmCanvas');const snap=document.createElement('canvas');
          snap.width=cv?.width||160;snap.height=cv?.height||90;
          if(cv&&cv.width)snap.getContext('2d').drawImage(cv,0,0);
          st.bypassLayerId=prev;draw();return snap;
        },
        onApplyRaw:(raw,commit)=>{
          if(!st.doc||!st.doc.layers.includes(l)||l.lock)return;
          if(commit){
            const restore=cdlOrigP;cdlOrigP=null;
            const next=structuredClone(st.doc);const params=next.layers.find(x=>x.id===l.id).p;
            params.lutdata=raw;params.look='自定义';
            try{checkedLine(next);}catch(err){if(restore)l.p=restore;return MW.toast(err?.message||'色表写入失败','warn',2000);}
            stop();if(restore)l.p=restore;remember();l.p=params;draw();
          }else{
            if(!cdlOrigP)cdlOrigP=structuredClone(l.p);
            l.p={...l.p,lutdata:raw,look:'自定义'};draw();
          }
        },
        onSplitChange:(on,pos)=>{st.splitCompare=on?{layerId:l.id,pos}:null;draw();},
      });
    }
    function applyAutoLevels(l){
      if(!st.doc||!st.doc.layers.includes(l)||l.lock||!MW.FilmColor?.histogram||!MW.Rules?.ready)return;
      const cv=$('#cmCanvas');if(!cv||!cv.width||!cv.height)return;
      let hist=null;
      const prev=st.bypassLayerId;
      try{
        st.bypassLayerId=l.id;draw();
        const mini=document.createElement('canvas');mini.width=160;mini.height=90;
        const mg=mini.getContext('2d');mg.drawImage(cv,0,0,160,90);
        hist=MW.FilmColor.histogram(mg.getImageData(0,0,160,90).data);
      }catch(err){MW.toast(err?.message||'无法读取画面像素','warn',2200);}
      finally{st.bypassLayerId=prev;draw();}
      if(!hist||!hist.pixels){MW.toast('当前帧为空白透明，无法自动色阶','warn',2000);return;}
      const next=structuredClone(st.doc);
      const params=next.layers.find(x=>x.id===l.id).p;
      params.black=String(hist.autoBlack);params.white=String(hist.autoWhite);params.gamma=String(hist.autoGamma);
      try{checkedLine(next);}catch(err){MW.toast(err?.message||'参数写入失败','warn',2200);return;}
      stop();remember();l.p=params;render();
      MW.toast(`已应用自动色阶（黑 ${hist.autoBlack.toFixed(2)} / 白 ${hist.autoWhite.toFixed(2)} / γ${hist.autoGamma.toFixed(2)}）`,'ok',2200);
    }
    function exportLutCube(l){
      try{
        const p=l?.p||{};
        const title=p.look&&p.look!=='自定义'?p.look:(l?.name||'MoWorkshop LUT');
        const res=MW.FilmColor.exportCube(p,title);
        const blob=new Blob([res.text],{type:'text/plain;charset=utf-8'});
        const url=URL.createObjectURL(blob);
        const a=document.createElement('a');a.href=url;a.download=res.filename||'moworkshop-lut.cube';
        document.body.appendChild(a);a.click();a.remove();setTimeout(()=>URL.revokeObjectURL(url),1500);
        MW.toast(`已导出色表「${res.filename}」（${res.n} 阶）`,'ok',2000);
      }catch(err){MW.toast(err?.message||'色表导出失败','warn',2400);}
    }
    async function applyLutFile(l,file){
      try{
        const data=await MW.FilmColor.read(file);if(!st.doc||!st.doc.layers.includes(l)||l.lock)return;
        const next=structuredClone(st.doc);const params=next.layers.find(x=>x.id===l.id).p;params.lutdata=data;params.look='自定义';checkedLine(next);
        stop();remember();l.p=params;render();MW.toast('色表已随本层保存','ok',1800);
      }catch(err){MW.toast(err?.message||'色表导入失败','warn',2400);}
    }
    function fxMissingNotice(l){
      const fx=l.type==='效果',isAdjust=l.fx==='adjust.layer',isTransform=String(l.fx||'').startsWith('transform.'),def=defs.get(l.fx);
      return fx&&!def&&!isAdjust&&!isTransform?`<p role="status">缺失效果 ${esc(l.fx)}，保留原数据，请检查版本。</p>`:'';
    }
    function mount(){
      if($('#cmCanvas'))return;
      root.innerHTML=`<header id="cmHead"></header><nav id="cmMenuBar" aria-label="演出台菜单栏"></nav><div id="cmTabsBar" role="tablist" aria-label="合成标签"></div><div id="cmToolStrip"></div><section id="cmRack"></section><aside id="cmLibrary"></aside>
        <div class="cm-preview"><div id="cmViewport"><button id="cmViewState" type="button" data-cm="soloExit" hidden></button><div id="cmStage"><output id="cmMultiBound" hidden></output><canvas width="1920" height="1080" id="cmCanvas"></canvas><div id="cmSafeArea" aria-hidden="true"><i class="cm-safe-out"></i><i class="cm-safe-in"></i></div><svg id="cmMotionPath" aria-hidden="true" viewBox="0 0 1920 1080" preserveAspectRatio="none"></svg><div id="cmSelection" hidden><i data-handle="nw" class="cm-h cm-h-nw" title="缩放"></i><i data-handle="n" class="cm-h cm-h-n" title="缩放"></i><i data-handle="ne" class="cm-h cm-h-ne" title="缩放"></i><i data-handle="e" class="cm-h cm-h-e" title="缩放"></i><i data-handle="se" class="cm-h cm-h-se" title="缩放"></i><i data-handle="s" class="cm-h cm-h-s" title="缩放"></i><i data-handle="sw" class="cm-h cm-h-sw" title="缩放"></i><i data-handle="w" class="cm-h cm-h-w" title="缩放"></i><i data-handle="rotate" class="cm-h cm-h-rotate" title="拖动旋转"></i><b id="cmAnchor" title="中心锚点（Y 工具可拖动）"></b></div><button id="cmWarn" hidden></button><div id="swEmpty" hidden><span></span><button class="primary"></button></div></div></div>
        <div class="cm-line cm-player">
          <div class="cm-pl-group cm-pl-time">
            <button type="button" id="cmTimeFmtBtn" data-cm="cycleTimeFmt" title="切换时间显示格式：秒 / 时间码 / 帧号">秒</button>
            <output id="cmClock"></output>
          </div>
          <i class="cm-pl-sep" aria-hidden="true"></i>
          <div class="cm-pl-group cm-pl-transport">
            ${btn('seekFirst','|‹','','','第一帧 · Home')}${btn('prev','','prev','','上一帧 · ←')}<button id="cmPlay" data-cm="play" class="primary"></button><button id="cmRecord" data-cm="record" aria-pressed="false" title="录制关键帧：从当前帧开始播放，直接在预览窗口拖动元件，位置/缩放/旋转/不透明度自动写成关键帧；停止后自动精简冗余关键帧"></button>${btn('next','','next','','下一帧 · →')}${btn('seekLast','›|','','','最后一帧 · End')}${btn('loop','','loop','on','循环播放')}
          </div>
          <i class="cm-pl-sep" aria-hidden="true"></i>
          <div class="cm-pl-group cm-pl-view">
            <select id="cmPlaySpeed" aria-label="播放倍速" title="播放倍速"><option value="0.25">0.25×</option><option value="0.5">0.5×</option><option value="1" selected>1×</option><option value="2">2×</option></select>
            <button id="cmViewZoom" data-cm="resetView" title="重置画布视图（滚轮缩放 · 空格拖拽平移）">100%</button>
            ${layout.group('cmPlaybackMore','预览设置',`<label>清晰度<select id="cmPreviewRes" aria-label="预览分辨率" title="预览分辨率"><option value="1" selected>完整</option><option value="0.5">1/2</option><option value="0.25">1/4</option></select></label>
            <label>缩放<select id="cmViewZoomPreset" aria-label="画布缩放预设" title="画布缩放预设"><option value="">视图</option><option value="1">适应</option><option value="0.5">50%</option><option value="1">100%</option><option value="2">200%</option></select></label>
            ${btn('snapPng','导出当前帧','camera','','导出当前帧为 PNG')}${btn('compareAreas','A/B 工作区','','','记录或切换工作区，不改变选层')}`)}
          </div>
          <i class="cm-pl-sep" aria-hidden="true"></i>
          <div class="cm-pl-group cm-pl-frame">第<input id="cmFrame" type="number" min="0" aria-label="当前帧">帧</div>
        </div></div>
        <aside id="cmControls"></aside><section class="cm-bottom"><div id="cmResize" role="separator" tabindex="0" aria-label="调整时间轴高度" aria-orientation="horizontal" title="上下拖动或按方向键调节，双击还原高度"></div><div class="cm-line cm-tools"><b>图层时间轴</b>${btn('undo','','undo','','撤销 Ctrl+Z')}${btn('redo','','redo','','重做 Ctrl+Y')}<i></i>${btn('copy','','copy','','复制图层')}${btn('remove','','trash','','删除图层')}<i></i><button type="button" id="cmGraphBtn" data-cm="graphToggle" title="切换速度/值曲线图形编辑器 (Shift+F3)">∿ 曲线</button>${btn('beat','标记','pin','','在当前帧添加标记 · M / 双击时间尺')}${btn('marquee','框选','','','框选片段与关键帧 · Shift 加拖动')}${layout.group('cmLayerMore','图层工具',btn('up','上移图层','arrow-up','','Alt + ↑')+btn('down','下移图层','arrow-down','','Alt + ↓')+btn('avoid','角色避让','','','按起始顺序分开角色；切到自由叠放可交叉走位')+btn('ghost','淡影','','','显示角色前后两个关键姿势'))}<button id="swCarry" hidden></button><span class="grow"></span>
        <input id="cmTlFilter" type="search" placeholder="筛选图层…" aria-label="筛选时间轴图层" title="/ 搜索图层 · Enter 下一层 · Shift+Enter 上一层 · Esc 清除" value="${esc(st.tlFilter)}">
        <output id="cmTlCount" aria-live="polite" hidden></output>
        <div class="cm-tl-pills" role="group" aria-label="图层快捷过滤">
          <button type="button" data-cm="tlCat:all" class="on" title="显示全部图层">全部</button>
          <button type="button" data-cm="tlCat:anim" title="只看有动画关键帧的图层">动画</button>
          <button type="button" data-cm="tlCat:fx" title="只看效果或挂载效果的图层">效果</button>
          <button type="button" data-cm="tlCat:av" title="只看视频和音效图层">音视频</button>
          <button type="button" id="cmShyToggle" data-cm="toggleShyView" title="显示或隐藏标记为 Shy（次要）的图层">次要层</button>
        </div>
        ${btn('out','','zoom-out','','缩小时间轴')}<input id="cmZoomSlider" type="range" min="0" max="6" step="0.05" value="0" aria-label="时间轴缩放滑条"><span id="cmZoom"></span>${btn('in','','zoom-in','','放大时间轴')}</div>
        <div id="cmTracks" class="cm-scroll"></div><div id="cmGraphPane" hidden></div></section>`;
    }
    function layerHasAnim(l){
      if((l.keys?.length||0)>1)return true;
      if(PT&&PT.hasAny(l))return true;
      return localEffects(l.id).some(f=>(f.keys?.length||0)>1||PT?.hasAny(f));
    }

    return { slotBindings, boundSource, templatePanels, inspector, hydrateColorLab, applyAutoLevels, exportLutCube, applyLutFile, fxMissingNotice, mount, layerHasAnim };
  }

  MW.Features.Composer.createComposerInspector = createComposerInspector;
})();
