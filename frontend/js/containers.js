/* 容器设置：操作当前模板的素材槽（同一 ID 在上场/候场之间移动，不复制关键帧），
 * 以及不占时间轴、写入剧本一行指令的「系统容器」。
 * 本轮增强：真实舞台预览拖动/滚轮缩放、多选批量（单撤销点）、增量卡片 DOM + 懒缩略图、
 * 筛选排序/最近收藏、快捷属性、系统容器独立统计、拖拽替换/排序、空态模板、素材缺失联动。 */
(function(MW){
  'use strict';
  const assets=['场景','角色','常驻立绘','视频','文字','音效'];
  const isSlot=l=>assets.includes(l.type);
  const isSys=l=>l?.type==='系统';
  const SYS='系统';
  // 系统容器编号从 900001 起，不与图层编号（最多 256 层）冲突。
  const SYS_ID=900000;
  const PREF_KEY='mw.rack.ui.v2';
  const ASSET_MIME='application/x-mw-asset';
  const ORDER={场景:0,角色:1,常驻立绘:2,视频:3,文字:4,音效:5,系统:6};
  function enabled(l,d){
    let current=l;
    for(let i=0;i<=7&&current;i++){
      if(current.off)return false;
      const id=current.target||current.parent;if(!id)return true;
      current=d.layers.find(x=>x.id===id);
    }
    return false;
  }
  function create(args){
    const {root,icon,ico,btn,opts,sources,doc,select,add,change,upload,open,remove,clone,decorate,onPanel,used}=args;
    const templates=args.templates,useTemplate=args.useTemplate,newFromContainer=args.newFromContainer;
    const $=s=>root.querySelector(s),{esc,clamp}=MW,E=MW.SceneEngine;
    let tplCacheKey='',tplCacheDocs=[];
    function templateRefCount(l){
      if(!l||isSys(l))return 0;
      const list=(typeof templates==='function'?templates():[])||[];
      const key=list.map(t=>`${t.id||t.name}:${String(t.line||'').length}`).join('|');
      if(key!==tplCacheKey){
        tplCacheKey=key;
        tplCacheDocs=list.map(t=>{try{return E.decode(t.line).layers.filter(x=>x&&!isSys(x));}catch{return [];}});
      }
      const nm=String(l.name||'').trim(),sr=String(l.src||'').trim();
      let n=0;
      for(const ls of tplCacheDocs){
        if(ls.some(x=>x.type===l.type&&((sr&&x.src===sr)||(nm&&x.name===nm))))n++;
      }
      return n;
    }
    const Scrub=MW.Features?.Composer?.ScrubNumber, RackHall=MW.Features?.Composer?.RackHall;
    const SP=()=>MW.SystemPanels, UI=()=>MW.UIState;
    const solidColor=l=>l?.type==='场景'&&/^#[0-9a-f]{6}$/i.test(String(l.src||''));
    let sysStudio=null;
    function studio(){
      if(sysStudio)return sysStudio;
      const make=MW.Features?.Composer?.createSystemStudio;
      if(!make)return null;
      sysStudio=make({
        esc,icon,clamp,SP:()=>MW.SystemPanels,E:MW.SceneEngine,Scrub:MW.Features?.Composer?.ScrubNumber,
        beginEdit(){change(()=>{});},
        change(fn){change(fn);countsUI();},
        markDirty(){markDirtyUI();},
        write:async(l)=>{await write(l);countsUI();cards();},
        onClose(){countsUI();cards();},
        toast:(m,k,t)=>MW.toast(m,k,t),
      });
      return sysStudio;
    }
    function openStudio(l){if(!l)return;const s=studio();if(s)s.open(l);}
    const defaultWidths=()=>({side:236,detail:360});
    const prefs=loadPrefs();
    let group=prefs.group||'全部', q=prefs.q||'', state=prefs.state||'全部', extra=prefs.extra||'全部', sort=prefs.sort||'default';
    let focus, gridScroll=0, sysScrub=null, tplRenderKey='';
    let systems=[],picking=null,live=null,previewSpeaker=0,bindGen=0,lineGen=0,seq=0;
    let density=prefs.density==='compact'?'compact':'comfortable';
    let sideCollapsed=prefs.sideCollapsed===true;
    let toolsOpen=false;
    let widths={...defaultWidths(),...(prefs.widths||{})};
    widths.side=clamp(numberOr(widths.side,236),170,360);widths.detail=clamp(numberOr(widths.detail,328),250,460);
    let favorites=new Set((Array.isArray(prefs.favorites)?prefs.favorites:[]).map(String));
    let recent=(Array.isArray(prefs.recent)?prefs.recent:[]).map(String).slice(0,16);
    let selected=new Set();
    let missing=new Set();
    let gridItems=[],cardEls=new Map(),gridBox=null,thumbIo=null,previewRaf=0,dragCtx=null,resizeDrag=null,pdrag=null;
    let detailsSeq=0;

    function numberOr(v,d){const n=Number(v);return Number.isFinite(n)?n:d;}
    function loadPrefs(){try{const raw=localStorage.getItem(PREF_KEY);return raw?JSON.parse(raw)||{}:{};}catch{return {};}}
    function savePrefs(){
      try{
        localStorage.setItem(PREF_KEY,JSON.stringify({density,sideCollapsed,sort,widths,favorites:[...favorites],recent,group,q,state,extra}));
      }catch{}
    }
    const slots=()=>doc().layers.filter(isSlot);
    const all=()=>slots().concat(systems);
    const active=()=>slots().filter(l=>!l.off);
    const find=id=>systems.find(s=>String(s.id)===String(id));
    const byId=id=>all().find(l=>String(l.id)===String(id));
    function label(l){
      if(isSys(l))return SP()?.describe(l.panel,l.p)||l.name;
      if(solidColor(l))return `纯色 ${l.src}`;
      if(l.type==='文字')return l.src||'';
      return sources(l.type).find(x=>x[0]===l.src)?.[1]||String(l.src||'').split(/[\\/]/).pop()||'未选择';
    }
    function refCount(l){if(!l||isSys(l))return 0;return slots().filter(x=>x!==l&&x.type===l.type&&x.src===l.src).length;}
    function isMissing(l){
      if(!l||isSys(l)||solidColor(l)||l.type==='文字'||l.type==='音效')return false;
      if(missing.has(l.id))return true;
      const src=String(l.src||'');if(!src)return false;
      return !sources(l.type).some(x=>x[0]===src);
    }
    function addMissing(id){missing.add(+id);}
    function clearMissing(id){missing.delete(+id);}
    function touchRecent(l){
      if(!l)return;
      const key=String(l.id);recent=[key,...recent.filter(x=>x!==key)].slice(0,16);
      savePrefs();
    }
    function toggleFavorite(l){
      if(!l)return false;
      const key=String(l.id);
      if(favorites.has(key)){favorites.delete(key);return false;}
      favorites.add(key);return true;
    }
    function stats(){
      const ns=systems.length, sp=SP();
      let adjusted=0,bound=0;
      for(const s of systems){
        const ch=sp?.changedKeys?.(s.panel,s.p)?.length||0;
        if(ch||String(s.extra||'').trim())adjusted++;
        if(s.line)bound++;
      }
      return {slots:slots().length,active:active().length,systems:ns,adjusted,bound};
    }
    function matching(){
      const needle=q.trim().toLowerCase();
      const recentRank=new Map(recent.map((id,i)=>[Number(id),i]));
      const list=all().filter(l=>{
        if(isSys(l)){
          if(!['全部',SYS].includes(group))return false;
          if(state==='候场')return false;
          if(extra==='缺失素材'||extra==='已锁定'||extra==='有特效')return false;
          if(extra==='最近使用'&&!recentRank.has(l.id))return false;
          if(extra==='已收藏'&&!favorites.has(String(l.id)))return false;
          if(state==='已上场'&&l.off)return false;
        }else{
          if(group!=='全部'&&l.type!==group)return false;
          if(state!=='全部'&&((state==='已上场')===!!l.off))return false;
          if(extra==='缺失素材'&&!isMissing(l))return false;
          if(extra==='已锁定'&&!l.lock)return false;
          if(extra==='有特效'&&!doc().layers.some(x=>x.type==='效果'&&x.target===l.id&&!x.hidden))return false;
          if(extra==='系统容器')return false;
          if(extra==='最近使用'&&!recentRank.has(l.id))return false;
          if(extra==='已收藏'&&!favorites.has(String(l.id)))return false;
        }
        if(!needle)return true;
        const texts=isSys(l)?[
          SYS,l.name,label(l),l.panel?.id||'',l.panel?.group||'',l.panel?.doc||'',
          l.panel?.params?.map(p=>p.name).join(' ')||'',l.extra||'',JSON.stringify(l.p||{}),l.line?`第${l.line}行 绑定`:''
        ]:[
          l.type,l.name,label(l),l.src||'',l.parent?(doc().layers.find(x=>x.id===l.parent)?.name||''):'',
          l.p?.key||'',l.off?'候场':'上场',l.lock?'已锁定':'',isMissing(l)?'缺失素材':''
        ];
        return texts.join(' ').toLowerCase().includes(needle);
      });
      if(sort==='name')list.sort((a,b)=>String(a.name).localeCompare(String(b.name),'zh-CN'));
      else if(sort==='type')list.sort((a,b)=>(ORDER[isSys(a)?SYS:a.type]??9)-(ORDER[isSys(b)?SYS:b.type]??9));
      else if(sort==='recent')list.sort((a,b)=>(recentRank.get(Number(a.id))??9999)-(recentRank.get(Number(b.id))??9999));
      else if(sort==='fav')list.sort((a,b)=>(Number(favorites.has(String(b.id)))-Number(favorites.has(String(a.id))))||0);
      return list;
    }
    const crState = {
      get bindGen() { return bindGen; }, set bindGen(v) { bindGen = v; },
      get cardEls() { return cardEls; }, set cardEls(v) { cardEls = v; },
      get density() { return density; }, set density(v) { density = v; },
      get detailsSeq() { return detailsSeq; }, set detailsSeq(v) { detailsSeq = v; },
      get dragCtx() { return dragCtx; }, set dragCtx(v) { dragCtx = v; },
      get extra() { return extra; }, set extra(v) { extra = v; },
      get favorites() { return favorites; }, set favorites(v) { favorites = v; },
      get focus() { return focus; }, set focus(v) { focus = v; },
      get gridBox() { return gridBox; }, set gridBox(v) { gridBox = v; },
      get gridItems() { return gridItems; }, set gridItems(v) { gridItems = v; },
      get gridScroll() { return gridScroll; }, set gridScroll(v) { gridScroll = v; },
      get group() { return group; }, set group(v) { group = v; },
      get lineGen() { return lineGen; }, set lineGen(v) { lineGen = v; },
      get live() { return live; }, set live(v) { live = v; },
      get missing() { return missing; }, set missing(v) { missing = v; },
      get pdrag() { return pdrag; }, set pdrag(v) { pdrag = v; },
      get picking() { return picking; }, set picking(v) { picking = v; },
      get previewRaf() { return previewRaf; }, set previewRaf(v) { previewRaf = v; },
      get previewSpeaker() { return previewSpeaker; }, set previewSpeaker(v) { previewSpeaker = v; },
      get q() { return q; }, set q(v) { q = v; },
      get s() { return s; }, set s(v) { s = v; },
      get selected() { return selected; }, set selected(v) { selected = v; },
      get seq() { return seq; }, set seq(v) { seq = v; },
      get sideCollapsed() { return sideCollapsed; }, set sideCollapsed(v) { sideCollapsed = v; },
      get sort() { return sort; }, set sort(v) { sort = v; },
      get state() { return state; }, set state(v) { state = v; },
      get sysStudio() { return sysStudio; }, set sysStudio(v) { sysStudio = v; },
      get systems() { return systems; }, set systems(v) { systems = v; },
      get thumbIo() { return thumbIo; }, set thumbIo(v) { thumbIo = v; },
      get toolsOpen() { return toolsOpen; }, set toolsOpen(v) { toolsOpen = v; },
      get tplRenderKey() { return tplRenderKey; }, set tplRenderKey(v) { tplRenderKey = v; },
    };
    const { previewHTML, thumbObserver, paintThumb, observeArt, forgetThumbIo, cardChips, artKey, cardInnerHTML, syncCard, emptyBlock, cards } = MW.Features.Composer.createContainersCards({
      MW,
    st: crState,
    RackHall,
    SP,
    active,
    all,
    btn,
    decorate,
    doc,
    ico,
    icon,
    root,
    solidColor,
    chromeUI: (...a) => chromeUI(...a),
    isMissing: (...a) => isMissing(...a),
    label: (...a) => label(...a),
    matching: (...a) => matching(...a),
    picker: (...a) => picker(...a),
    renderDetails: (...a) => renderDetails(...a),
    schedulePreview: (...a) => schedulePreview(...a),
    templateRefCount: (...a) => templateRefCount(...a),
      $,
      isSys,
      esc,
    });
    const { sourcePalette, quickDetails, details, previewFrame, sysField, sysMeta, sysDetails, updateSys, write, syncBinding, picker, previewDoc, paintStagePreview, schedulePreview, ensureKey, findKey, updateQuickInputs, markDirtyUI, bindPreview, renderDetails, countsUI } = MW.Features.Composer.createContainersDetails({
      MW,
    st: crState,
    E,
    SP,
    btn,
    byId,
    change,
    decorate,
    doc,
    icon,
    opts,
    root,
    select,
    slots,
    sources,
    addMissing: (...a) => addMissing(...a),
    cards: (...a) => cards(...a),
    chromeUI: (...a) => chromeUI(...a),
    forgetThumbIo: (...a) => forgetThumbIo(...a),
    isMissing: (...a) => isMissing(...a),
    label: (...a) => label(...a),
    refCount: (...a) => refCount(...a),
    stats: (...a) => stats(...a),
    syncCard: (...a) => syncCard(...a),
    templateRefCount: (...a) => templateRefCount(...a),
      $,
      SYS,
      SYS_ID,
      isSys,
      esc,
      clamp,
    });
    const { reset, copyLine, applySource, replaceWithFiles, reorderLayer, assetPickFromDrop, pickSrcForLayer, onAssetDragOver, clearDrop, onAssetDrop, focusSearch, clearFilters, navKey, keyAction, command } = MW.Features.Composer.createContainersCommands({
      MW,
    st: crState,
    E,
    SP,
    UI,
    active,
    add,
    all,
    byId,
    change,
    clone,
    doc,
    find,
    newFromContainer,
    open,
    remove,
    root,
    select,
    slots,
    sources,
    templates,
    upload,
    useTemplate,
    used,
    addMissing: (...a) => addMissing(...a),
    cards: (...a) => cards(...a),
    chromeUI: (...a) => chromeUI(...a),
    clearMissing: (...a) => clearMissing(...a),
    countsUI: (...a) => countsUI(...a),
    label: (...a) => label(...a),
    markDirtyUI: (...a) => markDirtyUI(...a),
    matching: (...a) => matching(...a),
    openStudio: (...a) => openStudio(...a),
    panelDensity: (...a) => panelDensity(...a),
    previewFrame: (...a) => previewFrame(...a),
    savePrefs: (...a) => savePrefs(...a),
    selectedLayers: (...a) => selectedLayers(...a),
    syncBinding: (...a) => syncBinding(...a),
    toggleFavorite: (...a) => toggleFavorite(...a),
    touchRecent: (...a) => touchRecent(...a),
    updateSys: (...a) => updateSys(...a),
    write: (...a) => write(...a),
    template: (...a) => args.template(...a),
    seek: (...a) => args.seek(...a),
      $,
      ASSET_MIME,
      SYS,
      SYS_ID,
      isSys,
      clamp,
    });
    function selectedLayers(){return [...selected].map(byId).filter(Boolean);}
    function chromeUI(){
      const panel=$('#cmRack');if(!panel)return;
      const list=gridItems,stage=slots();
      const cnt=panel.querySelector('#crCount');if(cnt)cnt.textContent=`当前 ${list.length} 个 / 共 ${all().length} 个`;
      const sel=selectedLayers();
      const selCount=panel.querySelector('#crSelCount');
      if(selCount)selCount.textContent=sel.length>1?`已选 ${sel.length} 项`:(sel.length?'已选 1 项 · Ctrl/Shift 可多选':'Ctrl/Shift 可多选批量操作');
      const batch=panel.querySelector('.cr-batch');
      const expandBatch=toolsOpen||sel.length>1;
      if(batch)batch.classList.toggle('is-compact',!expandBatch);
      const tbtn=panel.querySelector('[data-cm="rackToolsToggle"]');
      if(tbtn){
        tbtn.setAttribute('aria-expanded',String(expandBatch));
        tbtn.classList.toggle('on',expandBatch);
        tbtn.textContent=expandBatch?'收起工具':'批量 / 工具';
      }
      const st=sel.filter(l=>!isSys(l));
      const setDis=(cmd,cond)=>{const b=panel.querySelector(`[data-cm="${cmd}"]`);if(b)b.disabled=!cond;};
      setDis('rackBatchOn',st.length>0);setDis('rackBatchOff',st.some(l=>!l.off));
      setDis('rackBatchReplace',st.some(l=>['场景','角色','常驻立绘','视频'].includes(l.type)&&!l.lock));
      setDis('rackBatchLock',st.some(l=>!l.lock));setDis('rackBatchUnlock',st.some(l=>l.lock));
      setDis('rackBatchCopy',sel.length>0);setDis('rackBatchDelete',sel.length>0);
      setDis('rackBatchFav',sel.length>0);setDis('rackBatchRelink',st.some(isMissing));
      const miss=stage.filter(isMissing);
      const banner=panel.querySelector('#crMissingBanner');
      if(banner){
        banner.hidden=!miss.length;
        if(miss.length){
          banner.innerHTML=`${icon('warning')}<span>发现 <b>${miss.length}</b> 个容器素材缺失（可能被改名、移动或删除）。</span><span class="grow"></span><button type="button" class="mini" data-cm="rackExtra:缺失素材">只看缺失</button><button type="button" class="mini" data-cm="rackBatchRelink">${icon('folder-search')}重新定位缺失</button>`;
        }
      }
      // 筛选控件同步
      for(const b of panel.querySelectorAll('[data-cm^="rackState:"]'))b.classList.toggle('on',b.dataset.cm.split(':')[1]===state);
      for(const b of panel.querySelectorAll('[data-cm^="rackGroup:"]'))b.classList.toggle('on',b.dataset.cm.split(':')[1]===group);
      const exSel=panel.querySelector('#crExtraFilter');if(exSel&&exSel.value!==extra)exSel.value=extra;
      const sortSel=panel.querySelector('#crSort');if(sortSel&&sortSel.value!==sort)sortSel.value=sort;
      const search=panel.querySelector('#crSearch');if(search&&search.value!==q)search.value=q;
      const dens=panel.querySelector('[data-cm="rackDensity"]');
      if(dens){dens.setAttribute('aria-pressed',String(density==='compact'));dens.textContent=density==='compact'?'紧凑列表':'大图网格';dens.title=density==='compact'?'切换为大图网格':'切换为紧凑列表';}
      const sideBtn=panel.querySelector('[data-cm="rackSideToggle"]');if(sideBtn)sideBtn.title=sideCollapsed?'展开分类栏':'收起分类栏';
      const footer=panel.querySelector('.cr-footer span');if(footer)footer.innerHTML=`${icon('check')}勾选=加入演出；取消勾选只候场，保留关键帧`;
    }
    function refresh(){
      const panel=$('#cmRack');if(!panel)return;
      const activeEl=document.activeElement;
      let cap=null;
      if(activeEl&&panel.contains(activeEl)){
        if(activeEl.id)cap={id:activeEl.id,start:activeEl.selectionStart,end:activeEl.selectionEnd};
        else{
          const card=activeEl.closest('[data-container]');
          if(card)cap={card:card.dataset.container,role:activeEl.classList.contains('cr-card-main')?'rackPick':activeEl.dataset?.cm?.split(':')[0]||''};
        }
      }
      const sideScroll=$('.cr-side')?.scrollTop||0,detailsScroll=$('#crDetails')?.scrollTop||0,gridNow=$('#crGrid')?.scrollTop||0;
      gridScroll=gridNow;
      live?.stop();live=null;forgetThumbIo();cardEls.clear();tplRenderKey='';
      const list=slots(),n=active().length,ns=systems.length,sp=SP(),s=stats();
      const types=['全部',...assets,...(sp?[SYS]:[])];
      const recentList=recent.map(id=>byId(id)).filter(Boolean).slice(0,6);
      const favList=all().filter(l=>favorites.has(String(l.id))).slice(0,10);
      const extras=[[ '全部','全部状态'],['缺失素材','缺失素材'],['已锁定','已锁定'],['有特效','有特效'],['系统容器','系统容器'],['最近使用','最近使用'],['已收藏','已收藏']];
      const sorts=[['default','默认顺序'],['name','按名称'],['type','按类型'],['recent','最近使用'],['fav','收藏优先']];
      panel.dataset.density=density;
      panel.classList.toggle('side-collapsed',sideCollapsed);
      panel.style.setProperty('--cr-side-w',widths.side+'px');
      panel.style.setProperty('--cr-detail-w',widths.detail+'px');
      panel.innerHTML=`<aside class="cr-side" aria-label="容器分类">
          <div class="cr-side-head"><h2>${icon('boxes')}容器设置</h2><button type="button" class="mini cr-side-close" data-cm="rackSideToggle" title="收起分类栏" aria-label="收起分类栏">${icon('chevron-left')}</button></div>
          <div class="cr-totals-bar">
            <div class="cr-totals" data-cr-total-main><b>${n}</b> 已上场 <span> / ${list.length} 个舞台容器</span></div>
            <div class="cr-totals cr-totals-sys" data-cr-total-sys ${sp?'':'hidden'}><b>${ns}</b> 系统容器 <span> / 已调整 ${s.adjusted} · 绑定 ${s.bound} 行 · 不占时间轴</span></div>
          </div>
          <h3>按类型浏览</h3>
          <div class="cr-type-nav">${types.map(k=>{const sys=k===SYS;return `<button type="button" data-cm="rackGroup:${k}" class="${group===k?'on':''}">${icon(sys?'sliders-horizontal':ico[k]||'grid')}${k==='全部'?'全部容器':k+'容器'}<span class="grow"></span><small data-cr-gcount="${k}">${sys?ns:k==='全部'?all().length:list.filter(l=>l.type===k).length}</small></button>`;}).join('')}</div>
          ${favList.length?`<h3>${icon('star-add')}收藏容器 <small>${favorites.size}</small></h3><div class="cr-side-list">${favList.map(l=>`<button type="button" data-cm="rackReveal:${l.id}" title="${esc(l.name)}">${icon(isSys(l)?'sliders-horizontal':ico[l.type]||'box')}<span>${esc(l.name)}</span>${isSys(l)?'':`<i class="cr-dot ${l.off?'off':''}" title="${l.off?'候场':'上场'}"></i>`}</button>`).join('')}</div>`:''}
          ${recentList.length?`<h3>${icon('clock')}最近使用</h3><div class="cr-side-list">${recentList.map(l=>`<button type="button" data-cm="rackReveal:${l.id}" title="${esc(l.name)}">${icon(isSys(l)?'sliders-horizontal':ico[l.type]||'box')}<span>${esc(l.name)}</span></button>`).join('')}</div>`:''}
          <h3>快速添加</h3><div class="cr-add-grid">${assets.map(k=>btn('rackAdd:'+k,k+'容器','plus','cr-add')).join('')}${sp?btn('rackAdd:'+SYS,SYS+'容器','sliders-horizontal','cr-add','互动、声音、画面滤镜这类持续生效的系统设置'):''}</div>
          <p class="cr-side-note">舞台容器随模板保存；系统容器写入剧本指令，不占时间轴。</p>
        </aside>
        <main class="cr-main">
          <div class="cr-filter">
            <label class="cr-search">${icon('search')}<input id="crSearch" value="${esc(q)}" placeholder="搜索容器名、类型、角色、素材路径或系统指令…" aria-label="搜索容器"><kbd>/</kbd></label>
            <div class="cr-filter-row">
              <div class="cr-seg" role="group" aria-label="上场状态">${['全部','已上场','候场'].map(k=>btn('rackState:'+k,k,'',state===k?'on':'')).join('')}</div>
              <label class="cr-mini-filter"><span>筛选</span><select id="crExtraFilter" aria-label="更多筛选">${opts(extras,extra)}</select></label>
              <label class="cr-mini-filter"><span>排序</span><select id="crSort" aria-label="容器排序">${opts(sorts,sort)}</select></label>
              <span class="grow"></span>
              <button type="button" class="mini cr-tools-toggle" data-cm="rackToolsToggle" aria-expanded="false" title="展开/收起批量操作与导图/阵容/换角/补图工具">批量 / 工具</button>
              <button type="button" class="mini cr-side-toggle" data-cm="rackSideToggle" title="${sideCollapsed?'展开分类栏':'收起分类栏'}">${icon('panel-left-open')}<span>分类栏</span></button>
              <button type="button" class="mini cr-density-btn" data-cm="rackDensity" aria-pressed="${density==='compact'}">${density==='compact'?'紧凑列表':'大图网格'}</button>
            </div>
          </div>
          <div class="cr-batch is-compact" role="toolbar" aria-label="容器批量操作">
            <b id="crCount" role="status" aria-live="polite"></b>
            <span id="crSelCount" class="cr-selcount" aria-live="polite"></span>
            <span class="grow"></span>
            <button type="button" class="cr-batch-act" data-cm="rackAll">${icon('list-checks')}勾选筛选结果</button>
            <button type="button" class="cr-batch-act" data-cm="rackNone">取消勾选</button>
            <button type="button" class="cr-batch-act" data-cm="rackBatchOn">${icon('check')}上场所选</button>
            <button type="button" class="cr-batch-act" data-cm="rackBatchOff">${icon('eye-off')}候场所选</button>
            <button type="button" class="cr-batch-act" data-cm="rackBatchLock">${icon('lock')}锁定</button>
            <button type="button" class="cr-batch-act" data-cm="rackBatchUnlock">${icon('unlock')}解锁</button>
            <button type="button" class="cr-batch-act" data-cm="rackBatchReplace">${icon('upload')}替换素材</button>
            <button type="button" class="cr-batch-act" data-cm="rackBatchCopy">${icon('copy')}复制</button>
            <button type="button" class="cr-batch-act" data-cm="rackBatchDelete">${icon('trash')}删除</button>
            <button type="button" class="cr-batch-act" data-cm="rackBatchFav">${icon('star-add')}收藏</button>
            <button type="button" class="cr-batch-act" data-cm="rackNoneSelect">取消选择</button>
          </div>
          <div class="cr-missing-banner" id="crMissingBanner" hidden></div>
          <div id="swQueue" hidden></div>
          <div id="crGrid" role="list" aria-multiselectable="true" aria-label="容器列表"></div>
          <div class="cr-footer"><span>${icon('check')}勾选=加入演出；取消勾选只候场，保留关键帧</span><span class="grow"></span>${btn('rackGo',`编辑时间轴 · <b id="crGoCount">${n}</b>`,'chevron-right','primary')}</div>
        </main>
        <aside id="crDetails" aria-label="容器属性"></aside>
        <button type="button" class="cr-resizer cr-res-side" data-cr-resize="side" aria-label="拖动调整分类栏宽度" title="拖动调整分类栏宽度"></button>
        <button type="button" class="cr-resizer cr-res-detail" data-cr-resize="detail" aria-label="拖动调整属性栏宽度" title="拖动调整属性栏宽度"></button>`;
      cards();onPanel?.();countsUI();
      if(cap?.id){const el=panel.querySelector('#'+CSS.escape(cap.id));if(el){el.focus();if(cap.start!=null&&typeof el.setSelectionRange==='function'){try{el.setSelectionRange(cap.start,cap.end);}catch{}}}}
      else if(cap?.card){const card=cardEls.get(String(cap.card));if(card){if(cap.role==='rackPick')card.querySelector('.cr-card-main')?.focus({preventScroll:true});else card.querySelector(`[data-cm^="${cap.role}:"]`)?.focus({preventScroll:true});}}
      const side=$('.cr-side');if(side)side.scrollTop=sideScroll;
      const det=$('#crDetails');if(det)det.scrollTop=detailsScroll;
      syncBinding();
    }
    function panelDensity(){
      const panel=$('#cmRack');if(!panel)return;
      panel.dataset.density=density;
      const dens=panel.querySelector('[data-cm="rackDensity"]');
      if(dens){dens.setAttribute('aria-pressed',String(density==='compact'));dens.textContent=density==='compact'?'紧凑列表':'大图网格';}
    }
    /* ---------- 事件委托 ---------- */
    root.addEventListener('contextmenu',e=>{
      if(!e.target.closest('#cmRack')||e.target.closest('input,textarea,select,[contenteditable="true"]'))return;
      e.preventDefault();e.stopPropagation();
      const card=e.target.closest('[data-container]'),item=card&&all().find(l=>l.id===+card.dataset.container);
      if(item){focus=item.id;selected=new Set([item.id]);cards();}
      const call=(cmd,arg)=>()=>{if(item&&!all().some(l=>l.id===item.id))return;focus=item?.id;Promise.resolve(command(cmd,arg)).catch(err=>MW.toast(err.message,'warn'));};
      const own=item&&isSys(item)?[
        {label:'写入剧本…',icon:'send',action:call('sysWrite:'+item.id)},
        {label:'复制容器',icon:'copy',action:call('rackCopy')},
        {label:favorites.has(String(item.id))?'取消收藏':'收藏容器',icon:'star-add',action:call('rackFav:'+item.id)},
        {label:'移除容器…',icon:'trash',danger:true,action:call('rackDelete')},{sep:true}
      ]:item?[
        {label:'编辑时间轴',icon:'chevron-right',disabled:!!item.off,action:call('rackEdit')},
        {label:item.off?'上场':'移到候场',icon:'check',disabled:!!item.lock,action:call('rackToggle')},
        {label:'复制容器',icon:'copy',action:call('rackDuplicate')},
        {label:'替换素材…',icon:'upload',disabled:!!item.lock,action:call('rackUpload')},
        {label:favorites.has(String(item.id))?'取消收藏':'收藏容器',icon:'star-add',action:call('rackFav:'+item.id)},
        {label:'删除容器…',icon:'trash',danger:true,disabled:!!item.lock,action:call('rackDelete')},{sep:true}
      ]:[];
      own.push(...assets.map(type=>({label:'添加'+type+'容器',icon:'plus',action:call('rackAdd',type)})));
      if(MW.SystemPanels)own.push({label:'添加'+SYS+'容器',icon:'sliders-horizontal',action:call('rackAdd',SYS)});
      own.push({sep:true},{label:'撤销',icon:'undo',disabled:!MW.Composer.canUndo,action:()=>MW.Composer.undo()},
        {label:'重做',icon:'redo',disabled:!MW.Composer.canRedo,action:()=>MW.Composer.redo()});
      MW.showContext(e.clientX,e.clientY,own);
    });
    root.addEventListener('click',e=>{
      if(document.body.dataset.cmPage!=='rack')return;
      if(!e.target.closest('#cmRack'))return;
      // 卡片 Ctrl/Meta/Shift 多选（先于 composer 的委托）
      const main=e.target.closest('.cr-card-main');
      if(main&&(e.ctrlKey||e.metaKey||e.shiftKey)){
        e.preventDefault();e.stopImmediatePropagation();
        const card=main.closest('[data-container]'),id=+card.dataset.container;if(!byId(id))return;
        if(e.shiftKey){
          const list=gridItems,ai=list.findIndex(l=>l.id===focus),bi=list.findIndex(l=>l.id===id);
          if(ai>=0&&bi>=0){for(let i=Math.min(ai,bi);i<=Math.max(ai,bi);i++)selected.add(list[i].id);}
          else selected.add(id);
          focus=id;
        }else{
          if(selected.has(id)&&selected.size>1)selected.delete(id);
          else{selected.add(id);focus=id;}
          if(focus===id&&selected.has(id)){/* keep */}else if(!selected.size)focus=id;
        }
        cards();return;
      }
      // 快捷素材芯片：点击替换
      const chip=e.target.closest('.cr-src-chip');
      if(chip){
        e.preventDefault();e.stopPropagation();
        const l=byId(focus);if(l)applySource(l,chip.dataset.crSrc).catch(err=>MW.toast(err.message,'warn'));
        return;
      }
    },true);
    root.addEventListener('scrubstart',e=>{
      if(document.body.dataset.cmPage!=='rack')return;
      const el=e.target,tag=(el.tagName||'').toLowerCase();
      if(!el.closest||!el.closest('#cmRack')||tag!=='input')return;
      const field=el.dataset?.sys;if(!field)return;
      const l=find(focus),param=l?.panel?.params?.find(p=>p.key===field);
      if(!l||param?.type!=='number'||sysScrub)return;
      sysScrub=el;change(()=>{});gridScroll=$('#crGrid')?.scrollTop||0;
    });
    root.addEventListener('scrubpreview',e=>{
      if(document.body.dataset.cmPage!=='rack')return;
      const el=e.target;if(!el.dataset?.sys)return;
      const l=find(focus);if(!l||!isSys(l))return;
      const field=el.dataset.sys,param=l.panel.params.find(p=>p.key===field);if(param?.type!=='number')return;
      const value=String(clamp(+e.detail?.value||0,param.min??-Infinity,param.max??Infinity));
      l.p[field]=value;if(el.value!==value&&document.activeElement!==el)el.value=value;
      try{const prev={...l.p};const casc=l.panel.cascade?.(l.p,field,prev);if(casc)for(const [k,v] of Object.entries(casc)){l.p[k]=String(v);const f=$(`#crDetails [data-sys="${k}"]`);if(f)f.value=String(v);}}catch(_){}
      updateSys(l);markDirtyUI();
    });
    root.addEventListener('scrubdone',()=>{if(sysScrub)sysScrub=null;});
    // 用户滚动容器网格时持续记住视口位置；点击其它容器/切换选中不得把网格强制拉回顶部。
    root.addEventListener('scroll',e=>{if(e.target?.id==='crGrid'&&document.body.dataset.cmPage==='rack')gridScroll=e.target.scrollTop;},true);
    root.addEventListener('input',e=>{
      const el=e.target;
      if(document.body.dataset.cmPage!=='rack')return;
      if(el.id==='crSearch'){q=el.value;gridScroll=0;picking=null;selected=new Set();savePrefs();cards();return;}
      if(el.dataset?.sys&&el.type==='color'){const l=find(focus);if(l){l.p[el.dataset.sys]=el.value;updateSys(l);}}
    });
    root.addEventListener('change',async e=>{
      const el=e.target;if(!el.closest('#cmRack'))return;
      if(el.id==='crExtraFilter'){extra=el.value;picking=null;selected=new Set();gridScroll=0;savePrefs();cards();return;}
      if(el.id==='crSort'){sort=el.value;savePrefs();cards();return;}
      const l=all().find(x=>x.id===(el.dataset.use?+el.dataset.use:focus));if(!l)return;
      gridScroll=$('#crGrid')?.scrollTop||0;
      if(el.dataset.use){focus=l.id;if(selected.size>1)selected.add(l.id);change(()=>{l.off=!el.checked;});if(el.checked)used?.(l);countsUI();cards();return;}
      if(el.hasAttribute('data-sys-extra')&&isSys(l)){
        l.extra=el.value.trim();updateSys(l);return;
      }
      if(el.dataset.sys){
        const param=l.panel.params.find(p=>p.key===el.dataset.sys);
        if(param?.type==='number'){
          const parsed=Scrub?Scrub.parseNumber(el.value,el,Number(l.p[el.dataset.sys])||0):el.value;
          el.value=String(parsed);
          if(UI()){
            const res=UI().validate(el,{label:param.name||'参数',number:true,min:param.min??null,max:param.max??null,unit:param.unit||''});
            if(!res.ok){MW.toast(res.message,'warn',2600);el.value=String(l.p[el.dataset.sys]??'');return;}
          }
        }
        const value=param?.type==='number'?String(clamp(+el.value||0,param.min??-Infinity,param.max??Infinity)):el.value;
        const prev={...l.p};l.p[el.dataset.sys]=value;
        const casc=l.panel.cascade?.(l.p,el.dataset.sys,prev);
        if(casc)for(const [k,v] of Object.entries(casc)){l.p[k]=String(v);const field=$(`#crDetails [data-sys="${k}"]`);if(field)field.value=String(v);}
        updateSys(l);return;
      }
      if(el.id==='crName'&&!l.lock){
        const name=el.value.trim()||l.type+'容器';el.value=name;
        if(l.name!==name)change(()=>{l.name=name;});
        const card=$(`[data-container="${l.id}"]`);if(card)syncCard(card,l);
        return;
      }
      if(el.id==='crSource'&&!l.lock){
        if(l.type==='文字'){
          const src=el.value;if(src===l.src)return;
          change(()=>{if(l.extra)delete l.extra.素材绑定;l.src=src;l.sourceName='';l.dy=0;});
          countsUI();cards();return;
        }
        await applySource(l,el.value);return;
      }
      // 快捷属性（x/y/s/r/o 或 param:*）
      if(String(el.dataset.crQuick||'').startsWith('param:')&&!l.lock){
        const key=el.dataset.crQuick.slice(6),def={volume:l.type==='音效'?75:0,rate:1};
        const min=key==='volume'?0:key==='rate'?0.25:null,max=key==='volume'?100:key==='rate'?4:null;
        if(key==='loop'){change(()=>{l.p[key]=el.value;});return;}
        if(UI()){
          const res=UI().validate(el,{label:key==='volume'?'音量':'倍速',number:true,min,max});
          if(!res.ok){MW.toast(res.message,'warn',2400);el.value=String(l.p[key]??def[key]);return;}
        }
        const v=key==='volume'?clamp(Math.round(+el.value||0),min,max):clamp(+el.value||def[key],min,max);
        change(()=>{l.p[key]=String(v);});el.value=v;cards();return;
      }
      if(el.dataset.crQuick&&!l.lock){
        const key=el.dataset.crQuick,frame=previewFrame(l),pose=E.pose(l,frame);
        const spec={x:['位置 X',-9999,9999,1],y:['位置 Y',-9999,9999,1],s:['缩放',5,500,1],r:['旋转',-3600,3600,0.1],o:['不透明度',0,100,1]}[key];
        if(!spec)return;
        if(UI()){
          const res=UI().validate(el,{label:spec[0],number:true,min:spec[1],max:spec[2]});
          if(!res.ok){MW.toast(res.message,'warn',2400);el.value=key==='r'?Math.round(pose.r*10)/10:Math.round(pose[key]);return;}
        }
        let v=clamp(Number(el.value),spec[1],spec[2]);
        if(key!=='r')v=Math.round(v);
        change(()=>{const k=ensureKey(l,frame);k[key]=v;});
        el.value=v;updateQuickInputs(l,frame);schedulePreview();cards();return;
      }
    });
    /* ---------- 点击/下载素材、拖拽、缩放栏宽、指针 ---------- */
    root.addEventListener('dragstart',e=>{
      if(document.body.dataset.cmPage!=='rack'||!e.target.closest('#cmRack'))return;
      const drag=e.target.closest('.cr-drag');
      if(drag){
        const id=+drag.dataset.crDrag;if(!byId(id))return;
        dragCtx={kind:'card',id};e.stopPropagation();
        try{e.dataTransfer.effectAllowed='move';e.dataTransfer.setData('text/plain','');}catch{}
        drag.closest('.cr-card')?.classList.add('dragging');return;
      }
      const chip=e.target.closest('.cr-src-chip');
      if(chip){
        dragCtx={kind:'source',src:chip.dataset.crSrc,type:chip.dataset.crType};e.stopPropagation();
        try{e.dataTransfer.effectAllowed='copy';e.dataTransfer.setData('text/plain',chip.textContent||'');}catch{}
      }
    });
    root.addEventListener('dragend',e=>{
      if(e.target.closest?.('.cr-drag,.cr-src-chip'))clearDrop();
    });
    // 捕获阶段处理素材箱/卡片/芯片拖放，避免 Casting 的网格 drop 把素材箱当文件处理
    root.addEventListener('dragover',e=>{
      if(document.body.dataset.cmPage!=='rack')return;
      const types=[...(e.dataTransfer?.types||[])];
      if(types.includes('Files')||types.includes('application/mw-tile'))return;
      if(!types.includes(ASSET_MIME)&&!dragCtx&&!MW.S?.ui?.dragAsset)return;
      if(!e.target.closest?.('#crGrid'))return;
      onAssetDragOver(e);
      e.stopPropagation();
    },true);
    root.addEventListener('drop',e=>{
      if(document.body.dataset.cmPage!=='rack')return;
      const types=[...(e.dataTransfer?.types||[])];
      if(types.includes('Files')||types.includes('application/mw-tile'))return;
      if(!types.includes(ASSET_MIME)&&!dragCtx&&!MW.S?.ui?.dragAsset)return;
      if(!e.target.closest?.('#crGrid'))return;
      e.preventDefault();e.stopPropagation();
      onAssetDrop(e).catch(err=>MW.toast(err.message,'warn'));
    },true);
    root.addEventListener('dragleave',e=>{
      if(document.body.dataset.cmPage!=='rack'||!e.target.closest?.('#crGrid'))return;
      if(!e.relatedTarget||!root.contains(e.relatedTarget))clearDrop();
    });
    root.addEventListener('pointerdown',e=>{
      if(document.body.dataset.cmPage!=='rack')return;
      const handle=e.target.closest?.('[data-cr-resize]');if(!handle)return;
      const panel=$('#cmRack');if(!panel)return;
      e.preventDefault();
      resizeDrag={kind:handle.dataset.crResize,id:e.pointerId,x:e.clientX,side0:widths.side,detail0:widths.detail};
      try{handle.setPointerCapture(e.pointerId);}catch{}
    });
    window.addEventListener('pointermove',e=>{
      if(!resizeDrag||resizeDrag.id!==e.pointerId)return;
      const dx=e.clientX-resizeDrag.x,panel=$('#cmRack');if(!panel)return;
      if(resizeDrag.kind==='side')widths.side=clamp(resizeDrag.side0+dx,170,360);
      else widths.detail=clamp(resizeDrag.detail0-dx,250,460);
      panel.style.setProperty('--cr-side-w',widths.side+'px');
      panel.style.setProperty('--cr-detail-w',widths.detail+'px');
    });
    window.addEventListener('pointerup',e=>{
      if(!resizeDrag||resizeDrag.id!==e.pointerId)return;
      resizeDrag=null;savePrefs();
    });
    // 图片加载失败：标记缺失并提示重定位
    root.addEventListener('error',e=>{
      const img=e.target?.closest?.('#cmRack img');if(!img)return;
      const card=img.closest('[data-container]'),id=card?-card.dataset.container:-0;
      const l=card&&byId(card.dataset.container);if(!l)return;
      addMissing(l.id);missing.add(l.id);syncCard(card,l);
      const det=$('#crDetails');if(det?.dataset.id===String(l.id)){const alert=det.querySelector('.cr-missing-alert');if(alert)alert.hidden=false;}
    },true);
    if(MW.on)MW.on('selection',()=>{if(document.body.dataset.cmPage==='rack')syncBinding();});
    // 资源载入后重绘预览/缩略图
    if(MW.on)MW.on('asset-loaded',()=>{if(document.body.dataset.cmPage==='rack'){schedulePreview();for(const el of root.querySelectorAll('#crGrid .cr-card')){const l=byId(el.dataset.container);if(l&&isMissing(l)&&!missing.has(l.id))syncCard(el,l);}}});
    return {refresh,command,reset,keyAction,navKey,clearFilters,hasFilter:()=>!!(q.trim()||group!=='全部'||state!=='全部'||extra!=='全部'),get selected(){return [...selected];},get focus(){return focus;}};
  }
  const TPL_FRIENDLY_DOCS={
    '角色聚光登场':'左侧角色聚光入场并停驻画面',
    '切片特写':'斜切画幅特写推镜展示角色',
    '立绘/CG 滑入':'立绘与 CG 缩放平滑滑入',
    '角色退场':'角色渐隐平稳退出画面',
    '角色左右摆头':'角色轻幅左右旋转摆动',
    '立绘右跌':'角色向右倒下坠落动作',
    '立绘入场→横移→退场':'右侧入场横移后平滑退场',
    '立绘受击+惊叹符号':'受击冲击抖动并弹出情绪符号',
    '背景推进 · 镜头平移':'平滑拉近并缓慢平移镜头',
    '背景推进·镜头平移':'平滑拉近并缓慢平移镜头',
    '背景震动（关键帧）':'关键帧驱动的背景短促震动',
    '三行屏幕文字':'三行标题字幕错落淡入展示',
  };
  function cleanTplDoc(t){
    const name=String(t?.name||'').trim();
    if(TPL_FRIENDLY_DOCS[name])return TPL_FRIENDLY_DOCS[name];
    if(name.includes('背景推进'))return '平滑拉近并缓慢平移镜头';
    let s=String(t?.doc||'').trim();
    if(!s)return '多层演出容器模板 · 点击预览与替换';
    s=s.replace(/\s*示例\s*\[.*$/,'').replace(/^[a-z0-9_/]+:\s*/i,'').replace(/^:\s*/,'').replace(/\b(offsetx|offsety|pfrom|pto|sfro|sto|fadetime|type|enter)=[^\s,]+/gi,'').replace(/\b\d+ms[≈~]?[^\s,;]*/gi,'').replace(/\{[^}]*\}|\[[^\]]*\]/g,'').replace(/[,:;\/]+\s*$/g,'').replace(/\s+/g,' ').trim();
    if(!s||/[=+]/.test(s)||s.length<4)return '预设动作与图层编排 · 点击预览与替换';
    return s.slice(0,36);
  }
  MW.Containers={create,isSlot,isSys,enabled,cleanTplDoc};
})(window.MW);
