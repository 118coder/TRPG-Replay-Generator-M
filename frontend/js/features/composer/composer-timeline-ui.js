/* Layer: feature (composer)
 * Responsibility: Composer timeline track rendering and composition tab management (`timeline`, `renderTabs`, `openCompTab`, `activateComp`, `switchComp`).
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerTimelineUI(ctx) -> { timeline, renderTabs, openCompTab, activateComp, switchComp }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerTimelineUI(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, E, aeOps, btn, compTabs, displayTime, expanded, here,
      ico, icon, isSolidLayer, keyBench, layerGroups, motion, now, onStage,
      opts, render, root, run, timePos, transformClosed, fmtTime, key,
      layerHasAnim, localEffects, propsTools, renderGraph, syncSelIds,
      $,
      esc, clamp,
    } = ctx;

    function timeline(){
      const sc=$('#cmTracks'),x=sc.scrollLeft,y=sc.scrollTop;
      const ae=document.activeElement;
      if(ae&&sc.contains(ae)&&typeof ae.blur==='function'){const prev=st.suppressChange;st.suppressChange=true;try{ae.blur();}finally{st.suppressChange=prev;}}
      const shown=onStage(),byId=new Map(shown.map(x=>[x.id,x]));
      const isFoldedFx=l=>!st.showFxRows&&l.type==='效果'&&l.target>0&&String(l.fx||'').startsWith('color.');
      const parentOf=l=>(byId.get(l?.target)??l)?.parent||0;
      if(st.compScope&&!byId.has(st.compScope))st.compScope=0;
      syncSelIds();
      const qLow=st.tlFilter.trim().toLowerCase();
      const matchFilter=l=>{
        if(!st.showShy&&l.extra?.shy)return false;
        if(qLow&&!`${l.name} ${l.type} ${l.fx||''}`.toLowerCase().includes(qLow))return false;
        if(st.tlCat==='anim')return layerHasAnim(l);
        if(st.tlCat==='fx')return l.type==='效果'||localEffects(l.id).length>0;
        if(st.tlCat==='av')return l.type==='视频'||l.type==='音效';
        if(st.tlCat==='shy')return !!l.extra?.shy;
        return true;
      };
      const scope=st.compScope,rows=shown.filter(l=>parentOf(l)===scope&&!isFoldedFx(l)&&matchFilter(l));
      const path=[];for(let g=byId.get(scope);g&&path.length<6;g=byId.get(g.parent))path.unshift(btn('openPrecomp:'+g.id,esc(g.name),'','','所在折叠模板'));
      const scopeBar=path.length?`<button type="button" class="cm-scope-up" data-cm="scopeUp" title="返回上一层">‹ 上层</button>${path.join(' › ')}`:'';

      // AE 式时间刻度：按当前缩放与时间格式选「整秒级」主刻度，再细分为较矮的次刻度；
      // 标签只贴主刻度（保证最小间距），不再每条竖线都长满整列。
      const trackW=Math.max(320,(sc.clientWidth-280)*st.zoom);
      const pxPerSec=trackW/Math.max(0.001,st.doc.n/st.doc.fps),pxPerFrame=pxPerSec/Math.max(1,st.doc.fps);
      const niceSec=[0.02,0.05,0.1,0.2,0.25,0.5,1,2,5,10,15,30,60,120,300,600];
      const majorSec=niceSec.find(x=>x*pxPerSec>=72)||1200;
      let step=Math.max(1,Math.round(majorSec*st.doc.fps));
      if(st.doc.n/step>420)step=Math.ceil(st.doc.n/420);
      let minorStep=0;
      for(const parts of [5,4,2]){
        const mf=Math.max(1,Math.round(step/parts));
        if(mf>=1&&mf<step&&mf*pxPerFrame>=7){minorStep=mf;break;}
      }
      if(minorStep&&st.doc.n/minorStep>2600)minorStep=Math.ceil(st.doc.n/2600);
      let tickMarks='',tickLabels='';
      if(minorStep>0){
        for(let f=minorStep;f<st.doc.n;f+=minorStep){
          if(f%step===0)continue;
          tickMarks+=`<i class="cm-minor-tick" style="left:${timePos(f)}%"></i>`;
        }
      }
      for(let f=0;f<st.doc.n;f+=step){
        const p=timePos(f);
        tickMarks+=`<i class="cm-major-tick" style="left:${p}%"></i>`;
        tickLabels+=`<span class="cm-tick-label" style="left:${p}%">${esc(fmtTime(f))}</span>`;
      }
      const ticks=tickMarks+tickLabels;
      const wa=aeOps?.getWorkArea(st.doc);
      const waBar=wa
        ? `<div id="cmWorkArea" style="left:${100*wa.in/st.doc.n}%;width:${Math.max(.5,100*(wa.out-wa.in)/st.doc.n)}%" title="工作区：${fmtTime(wa.in)} – ${fmtTime(wa.out)}（拖动边缘调整，B/N 设置起止）"><i data-wa="in"></i><i data-wa="out"></i></div>`
        : `<div id="cmWorkArea" class="is-full" style="left:0%;width:100%" title="工作区（B/N 设置起止，用于循环预览与裁剪）"><i data-wa="in"></i><i data-wa="out"></i></div>`;
      const regions=Array.isArray(st.doc.regions)?st.doc.regions:[];
      const rgnHTML=regions.length?`<div class="cm-row cm-region-row"><div class="cm-label">区域</div><div class="cm-region-track">${regions.map(r=>`<span class="cm-region-band ${esc(r.kind||'')}" style="left:${100*r.start/st.doc.n}%;width:${Math.max(.5,100*(r.end-r.start)/st.doc.n)}%" title="${esc(r.name||r.kind)} · ${displayTime(r.start)}–${displayTime(r.end)} 秒">${esc(r.name||r.kind)}</span>`).join('')}</div></div>`:'';
      const headNow=now();
      const needleLeft=`calc(var(--cm-label) + 10px + (100% - var(--cm-label) - 20px) * ${timePos(st.head)/100})`;
      const displayList=layerGroups?layerGroups.arrangeRows(rows.slice().reverse(),st.doc):rows.slice().reverse().map((l,i)=>({kind:'layer',layer:l,displayIdx:i+1,inFolderId:null,folderLast:false}));
      const shownIds=new Set(displayList.filter(x=>x.kind==='layer').map(x=>x.layer.id));
      for(const id of st.selectedIds)if(!shownIds.has(id))st.selectedIds.delete(id);
      const filterInput=$('#cmTlFilter'),countEl=$('#cmTlCount');
      if(filterInput&&filterInput.value!==st.tlFilter)filterInput.value=st.tlFilter;
      if(countEl){
        countEl.hidden=!(st.tlFilter.trim()||st.tlCat!=='all'||!st.showShy);
        const info=shownIds.size?`${shownIds.size} 层`:'无匹配';
        if(countEl.textContent!==info)countEl.textContent=info;
      }
      const selTip=st.selectedIds.size>1?` · 已选 ${st.selectedIds.size}`:'';
      const noRows=!displayList.length&&(qLow||st.tlCat!=='all'||!st.showShy)&&shown.some(l=>parentOf(l)===scope&&!isFoldedFx(l));
      const rulerLabel=scopeBar||`<span class="cm-matrix-head" title="${rows.length} 个图层${selTip} · ${st.doc.fps} 帧/秒"><span class="cm-mh-gap"></span><span class="cm-mh-ic">显</span><span class="cm-mh-ic">独</span><span class="cm-mh-ic">锁</span><span class="cm-mh-idx">#</span><span class="cm-mh-gap"></span><span class="cm-mh-name">源名称 (${rows.length})${selTip}</span><span class="cm-mh-switches"><span>静</span><span>模式</span><span>父级</span></span></span>`;
      sc.innerHTML=`<div class="cm-sheet" style="width:${st.zoom*100}%"><div class="cm-row cm-ruler"><div class="cm-label">${rulerLabel}</div><div class="cm-track"><div class="cm-ruler-wa">${waBar}</div><div class="cm-ruler-ticks">${ticks}</div></div><button type="button" id="cmScrubGrip" title="拖动播放头；也可在时间尺或时间轴空白处按住拖动" aria-label="拖动播放头" style="left:${needleLeft}"></button></div>${rgnHTML}
      ${displayList.map(item=>{
        if(item.kind==='folder'){
          const f=item,tagCls=f.color?` data-label-color="${esc(f.color)}"`:'';
          return `<div class="cm-row cm-folder-row${f.open?' open':''}" data-folder="${esc(f.id)}"${tagCls}>
          <div class="cm-label cm-layer-label">
            <button type="button" class="cm-expand" data-cm="toggleFolder:${esc(f.id)}" title="${f.open?'收起':'展开'}文件夹「${esc(f.name)}」" aria-expanded="${f.open}">${icon(f.open?'chevron-down':'chevron-right')}</button>
            ${btn('folderFlag:'+f.id+':hidden:'+(f.allHidden?0:1),'',f.allHidden?'eye-off':'eye','cm-ic',f.allHidden?'全部显示':'全部隐藏')}${btn('folderFlag:'+f.id+':solo:'+(f.anySolo?0:1),'','circle-check','cm-ic cm-solo'+(f.anySolo?' on':''),f.anySolo?'取消独奏':'全部独奏')}${btn('folderFlag:'+f.id+':lock:'+(f.allLocked?0:1),'',f.allLocked?'lock':'unlock','cm-ic',f.allLocked?'全部解锁':'全部锁定')}
            <i class="cm-layer-idx" aria-hidden="true"></i>
            <i class="cm-color-tag" data-type="文件夹"${tagCls} aria-hidden="true"></i>
            <button type="button" class="cm-layer-name cm-folder-name" data-cm="toggleFolder:${esc(f.id)}" data-folder-name="${esc(f.id)}" title="${esc(f.name)} · 纯折叠收纳（不影响渲染顺序）· 右键可解散或转模板折叠">${icon('folder')}<span>${esc(f.name)}</span><em class="cm-row-fld-chip">${f.count} 层</em></button>
            <span class="cm-row-switches cm-folder-hint"><small>文件夹</small></span>
          </div>
          <div class="cm-track cm-folder-track"><div class="cm-folder-bar" style="left:${100*f.a/st.doc.n}%;width:${Math.max(.5,100*(f.b-f.a)/st.doc.n)}%" title="${esc(f.name)} · ${f.count} 层"></div></div></div>`;
        }
        const l=item.layer,idx=item.displayIdx,open=expanded.has(l.id);
        const props=open?propsTools().rowsHTML(l,headNow,{transformOpen:!transformClosed.has(l.id)}):'';
        const isAdj=l.type==='效果'&&l.fx==='adjust.layer';
        const isCtr=!!(l.extra&&l.extra.isContainer);
        const isPre=l.type==='组合';
        const isNull=isPre&&!!l.extra?.nullObject;
        const isSolid=isSolidLayer(l);
        const isShy=!!l.extra?.shy;
        const childN=isPre?st.doc.layers.filter(z=>z.parent===l.id).length:0;
        const childFxN=localEffects(l.id).filter(f=>String(f.fx||'').startsWith('color.')).length;
        const badges=(isNull?'<em class="cm-row-pre-chip" title="空对象：只作父级变换控制点，不直接绘制画面">空对象</em>':'')+(isPre&&!isNull?`<em class="cm-row-pre-chip" title="AE 式预合成，双击片段或右键「打开折叠模板」进入编辑">预合成 ${childN}</em>`:'')+(isSolid?'<em class="cm-row-ctr-chip" title="纯色图层：选它可在右侧改颜色">纯色</em>':'')+(isCtr?'<em class="cm-row-ctr-chip" title="已定义为可替换容器">容器</em>':'')+(childFxN?`<em class="cm-row-fx-chip${st.showFxRows?' on':''}" title="已挂载 ${childFxN} 项调色特效控件；点击展开/收起 fx 子层，选中图层后在右侧「特效控件」编辑">fx ${childFxN}</em>`:'');
        const parentOpts=[[0,'无'],...onStage().filter(g=>g.type==='组合'&&g.id!==l.id&&!g.lock).map(g=>[g.id,g.name])];
        const isMulti=st.selectedIds.has(l.id)&&st.selectedIds.size>1;
        const lblColor=l.extra?.colorTag?` data-label-color="${esc(l.extra.colorTag)}"`:'';
        const fldCls=item.inFolderId?` cm-in-folder${item.folderLast?' cm-folder-last':''}`:'';
        const clipPct=100*(l.b-l.a)/st.doc.n;
        const clipName=clipPct>6?`<span class="cm-clip-name">${esc(l.name)}</span>`:'';
        return `<div class="cm-row cm-layer-row ${l.id===st.selected?'selected':''}${isMulti?' multi-sel':''} ${l.hidden?'muted':''}${open?' expanded':''}${isShy?' is-shy':''}${fldCls}" data-row="${l.id}">
        <div class="cm-label cm-layer-label">
          <button type="button" class="cm-expand" data-cm="expand:${l.id}" title="${open?'收起':'展开'}「${esc(l.name)}」的可动画属性" aria-label="${open?'收起':'展开'}「${esc(l.name)}」的可动画属性" aria-expanded="${open}">${icon(open?'chevron-down':'chevron-right')}</button>
          ${btn('eye:'+l.id,'',l.hidden?'eye-off':'eye','cm-ic',l.hidden?'显示':'隐藏')}${btn('solo:'+l.id,'','circle-check','cm-ic cm-solo'+(l.extra?.solo?' on':''),l.extra?.solo?'取消独奏':'独奏')}${btn('lock:'+l.id,'',l.lock?'lock':'unlock','cm-ic',l.lock?'解锁':'锁定')}
          <i class="cm-layer-idx" draggable="true" data-layer-drag="${l.id}" title="上下拖动调整图层顺序">${idx}</i>
          <button type="button" class="cm-color-tag" data-type="${esc(l.type)}" data-color-tag="${l.id}"${lblColor} title="点击修改标签颜色（${esc(l.type)}）" aria-label="修改 ${esc(l.name)} 标签颜色"></button>
          <button type="button" class="cm-layer-name" draggable="true" data-layer-drag="${l.id}" data-cm="select:${l.id}" data-layer-name="${l.id}" title="${esc(l.name)} · 双击重命名 · 拖动排序 · 右键更多">${icon(isNull?'crosshair':(ico[l.type]||'box'))}<span>${esc(l.name)}</span>${badges}</button>
          <span class="cm-row-switches">
            <button type="button" class="cm-ic cm-shy-ic${isShy?' on':''}" data-cm="toggleShy:${l.id}" title="${isShy?'取消 Shy 标记':'标记为 Shy（配合工具栏 Shy 按钮隐藏次要层）'}" aria-label="Shy 开关" aria-pressed="${isShy}">●</button>
            <select data-row-blend="${l.id}" title="混合模式" aria-label="混合模式"${l.lock?' disabled':''}>${opts(Object.keys(E.blends),l.blend)}</select>
            <select data-row-parent="${l.id}" title="父子级绑定" aria-label="父级绑定"${l.lock?' disabled':''}>${opts(parentOpts,l.parent||0)}</select>
          </span>
        </div>
        <div class="cm-track" data-id="${l.id}"><div class="cm-clip" data-type="${l.type}"${lblColor} style="left:${100*l.a/st.doc.n}%;width:${clipPct}%" title="${esc(l.name)} · ${fmtTime(l.a)} 至 ${fmtTime(l.b)}">${clipName}<i data-trim="a"></i><i data-trim="b"></i></div>
        ${(Array.isArray(l.keys)?l.keys:[]).filter(Boolean).map(k=>`<button class="cm-dot${k.e&&k.e!=='匀速'?' ease':''}" data-id="${l.id}" data-key="${k.t}" data-ease="${esc(k.e||'平滑')}" style="left:${timePos(k.t)}%" title="${fmtTime(k.t)} · 第 ${k.t} 帧 · ${k.e}"></button>`).join('')}${(l.flipKeys||[]).map(k=>`<button class="cm-flip-dot" data-id="${l.id}" data-flip-key="${k.t}" style="left:${timePos(k.t)}%" aria-label="第 ${k.t} 帧翻转关键帧" title="第 ${k.t} 帧 · 水平${k.x===null?'沿用':k.x?'开':'关'} · 垂直${k.y===null?'沿用':k.y?'开':'关'}"></button>`).join('')}</div></div>${props}`;
      }).join('')}
        ${noRows?'<div class="cm-no-matches"><span>没有匹配的图层</span><button type="button" data-cm="clearTlFilter">清除筛选</button></div>':''}
        <div id="cmNeedle" style="left:${needleLeft}"><output id="cmScrubTip" aria-hidden="true"></output></div></div>`;
      if(st.selectedPropKeys.size&&![...st.selectedPropKeys].some(key=>key.startsWith(`${st.selected}|`)))st.selectedPropKeys.clear();
      for(const key of st.selectedPropKeys){
        const [oid,tok,tk]=key.split('|');
        const d=sc.querySelector(`.cm-prop-dot[data-owner="${oid}"][data-token="${tok}"][data-prop-key="${tk}"]`);
        if(d){d.classList.add('picked');d.setAttribute('aria-pressed','true');}
      }
      const clearFilter=sc.querySelector('.cm-no-matches button');
      if(clearFilter)clearFilter.onclick=e=>{e.preventDefault();e.stopPropagation();run('clearTlFilter');};
      keyBench.applySolo();motion.beats();sc.scrollLeft=x;sc.scrollTop=y;
      const zEl=$('#cmZoom');if(zEl)zEl.textContent=st.zoom+'×';
      const zs=$('#cmZoomSlider');if(zs&&document.activeElement!==zs)zs.value=String(Math.log2(clamp(st.zoom,1,64)));
      root.querySelectorAll('[data-cm^="tlCat:"]').forEach(b=>b.classList.toggle('on',b.dataset.cm==='tlCat:'+st.tlCat));
      const shyBtn=$('#cmShyToggle');if(shyBtn){shyBtn.classList.toggle('on',!st.showShy);shyBtn.title=st.showShy?'当前显示 Shy 图层；点击隐藏':'当前已隐藏 Shy 图层；点击显示';}
      renderGraph();
      for(const [act,count] of [['undo',st.undoStack.length],['redo',st.redoStack.length]]){const el=$(`[data-cm="${act}"]`);if(el)el.disabled=!count;}
    }
    function renderTabs(){
      const bar=$('#cmTabsBar');if(!bar||!compTabs)return;
      if(st.doc)compTabs.syncDoc(st.doc,st.selected);
      if(st.page==='edit'&&st.doc&&compTabs.active()==='home')compTabs.openMain(st.doc.name||'主演出');
      bar.innerHTML=compTabs.html();
      root.classList.toggle('cm-has-tabs',compTabs.tabs().some(t=>t.layerId!=null));
      const pick=bar.querySelector('.cm-comp-tab.active');
      if(pick&&bar.clientWidth){
        const b=bar.getBoundingClientRect(),r=pick.getBoundingClientRect();
        if(r.left<b.left||r.right>b.right-24)bar.scrollLeft+=r.left-b.left-8;
      }
    }
    function openCompTab(layer){
      if(!st.active||!st.doc||!layer||!compTabs)return;
      if(st.page==='edit')compTabs.saveHead(compTabs.active(),st.head);
      compTabs.openLayer(layer);st.page='edit';st.group='效果预设';st.inspTab='fx';st.selected=layer.id;st.head=clamp(compTabs.headOf(compTabs.active(),here(layer)),0,st.doc.n-1);
      render();
    }
    function activateComp(id){
      if(!compTabs||!st.doc)return;
      if(!id||id==='home'){compTabs.activate('home');st.page='hub';render();return;}
      const tab=compTabs.tabs().find(t=>t.id===id);
      if(!tab){compTabs.activate('home');st.page='hub';render();return;}
      compTabs.activate(id);st.page='edit';st.group='图层';
      if(tab.layerId!=null){const l=st.doc.layers.find(x=>x.id===tab.layerId);if(l){st.selected=l.id;st.head=clamp(compTabs.headOf(id,here(l)),0,st.doc.n-1);}}
      else st.head=clamp(compTabs.headOf(id,st.head),0,st.doc.n-1);
      render();
    }
    function switchComp(id){
      if(!compTabs||!st.doc)return;
      if(st.page==='edit')compTabs.saveHead(compTabs.active(),st.head);
      activateComp(id);
    }

    return { timeline, renderTabs, openCompTab, activateComp, switchComp };
  }

  MW.Features.Composer.createComposerTimelineUI = createComposerTimelineUI;
})();
