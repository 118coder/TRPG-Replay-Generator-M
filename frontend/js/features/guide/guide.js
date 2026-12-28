/* 引导模式：离线文档中心 + 可重复实战课。目录、正文、词条和课程都从 guide/ 数据按语言加载。 */
(function (MW) {
  'use strict';
  const {esc}=MW, $=s=>document.querySelector(s), seen='mw.guide.completed.v1';
  let busy=false, active=null, view=null, corpusCache=null;
  const runtime=()=>MW.GuideLessons||[];
  const runtimeById=id=>runtime().find(l=>l.id===id);
  const fmt=(s,vars={})=>String(s||'').replace(/\{(\w+)\}/g,(m,k)=>k in vars?String(vars[k]):m);
  function finished(){try{const ids=JSON.parse(localStorage.getItem(seen));return new Set(Array.isArray(ids)?ids:[]);}catch{return new Set();}}
  function remember(id){const ids=finished();ids.add(id);try{localStorage.setItem(seen,JSON.stringify([...ids]));}catch{}}
  const abs=rel=>new URL('guide/'+String(rel||'').replace(/^\/+/,''),document.baseURI).href;
  async function getText(rel){const r=await fetch(abs(rel),{cache:'no-cache'});if(!r.ok)throw Error(r.status+' · '+rel);return r.text();}
  async function getJson(rel){const r=await fetch(abs(rel),{cache:'no-cache'});if(!r.ok)throw Error(r.status+' · '+rel);return r.json();}
  function buildIndex(c){
    const index=[];
    for(const d of c.catalog.docs){const rd=c.rendered[d.id];index.push({type:'doc',id:d.id,title:d.title,summary:d.summary||'',tags:d.tags||[],text:[d.title,d.summary||'',...(d.tags||[]),rd?.plain||''].join(' ').toLowerCase()});}
    for(const x of c.catalog.courses){const rd=c.rendered[x.doc];index.push({type:'course',id:x.id,title:x.title,summary:x.summary||'',tags:[...(x.tags||[]),...(x.skills||[])],text:[x.title,x.summary||'',...(x.tags||[]),...(x.skills||[]),rd?.plain||''].join(' ').toLowerCase(),doc:x.doc,level:x.level,lesson:x.lesson});}
    for(const x of c.terms)index.push({type:'term',id:x.id,title:x.title,summary:x.brief||'',tags:x.tags||[],text:[x.title,x.brief||'',x.detail||'',...(x.tags||[])].join(' ').toLowerCase(),doc:c.catalog.glossaryDoc||'reference/glossary',anchor:'term-'+x.id});
    const cmdDoc=c.docs['reference/commands'];
    if(cmdDoc){let anchor='';for(const line of cmdDoc.raw.split(/\r?\n/)){
      const hm=line.match(/^#{1,4}\s+(.+?)\s*$/);if(hm){const am=hm[1].match(/\{#([a-zA-Z0-9_-]+)\}\s*$/);anchor=am?am[1]:MW.Features.GuideMarkdown.slug(hm[1].replace(/\s*\{#[^}]+\}\s*$/,''));continue;}
      if(!/^\s*\|/.test(line)||/^\s*\|?\s*:?-{3,}/.test(line))continue;
      const cells=MW.Features.GuideMarkdown.tableRow(line);if(cells.length<4||/^(指令|命令|名称)$/i.test(MW.Features.GuideMarkdown.stripMd(cells[0])))continue;
      const rowTag=cells[0].match(/\s*\{#([a-zA-Z0-9_-]+)\}\s*$/),firstTag=rowTag?cells[0].slice(0,rowTag.index):cells[0];
      const title=MW.Features.GuideMarkdown.stripMd(firstTag),syntax=MW.Features.GuideMarkdown.stripMd(cells[1]||''),params=MW.Features.GuideMarkdown.stripMd(cells[2]||''),example=MW.Features.GuideMarkdown.stripMd(cells[3]||''),modes=MW.Features.GuideMarkdown.stripMd(cells[4]||'');
      index.push({type:'command',id:'cmd-'+index.length,title,syntax,summary:params,text:[title,syntax,params,example,modes].join(' ').toLowerCase(),doc:'reference/commands',anchor:rowTag?rowTag[1]:(anchor||'commands')});
    }}
    c.index=index;
  }
  async function loadCorpus(){
    if(corpusCache)return corpusCache;
    const manifest=await getJson('manifest.json');
    const locale=manifest.locales.find(x=>x.code===manifest.defaultLocale);if(!locale)throw Error('缺少默认语言包');
    const [catalog,ui,glossary]=await Promise.all([getJson(locale.catalog),getJson(locale.ui),getJson(locale.glossary)]);
    const docs={},rendered={},assetBase=abs(locale.root);
    await Promise.all(catalog.docs.map(async d=>{const raw=await getText(locale.root+d.file);const rd=MW.Features.GuideMarkdown.render(raw,{file:d.file,assetBase});docs[d.id]={...d,raw,md:rd};rendered[d.id]=rd;}));
    const c={manifest,locale,catalog,ui,glossary,terms:glossary.terms||[],docs,rendered,assetBase,index:[]};buildIndex(c);corpusCache=c;return c;
  }
  const docById=(c,id)=>c.catalog.docs.find(d=>d.id===id);
  const courseById=(c,id)=>c.catalog.courses.find(x=>x.id===id);
  const courseByLesson=(c,id)=>c.catalog.courses.find(x=>x.lesson===id);
  function routeFor(c,target){
    if(!target||target==='home')return {doc:null};
    if(docById(c,target))return {doc:target};
    const course=courseById(c,target)||courseByLesson(c,target);if(course)return {doc:course.doc};
    return {doc:null};
  }
  const quote=s=>String(s||'').replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
  function mark(text,tokens){let s=esc(text);for(const t of tokens){if(t)s=s.replace(new RegExp(quote(esc(t)),'gi'),m=>`<mark>${m}</mark>`);}return s;}
  function snippet(text,tokens,max=86){const low=text.toLowerCase();let pos=-1;for(const t of tokens){const i=low.indexOf(t);if(i>=0&&(pos<0||i<pos))pos=i;}if(pos<0)return esc(text.slice(0,max));const start=Math.max(0,pos-26),end=Math.min(text.length,start+max);return (start?'…':'')+mark(text.slice(start,end),tokens)+(end<text.length?'…':'');}
  function score(item,q,tokens){const h=item.text||'',title=(item.title||'').toLowerCase();if(!tokens.every(t=>h.includes(t)))return 0;let s=1;if(title===q)s+=120;else if(title.startsWith(q))s+=80;else if(title.includes(q))s+=50;for(const t of tokens)if(title.includes(t))s+=18;if((item.tags||[]).some(x=>String(x).toLowerCase().includes(q)))s+=22;return s;}
  function searchCorpus(c,q){const tokens=q.toLowerCase().split(/\s+/).filter(Boolean);if(!tokens.length)return [];const groups=[];for(const type of ['doc','course','term','command']){const rows=c.index.filter(x=>x.type===type).map(x=>({...x,score:score(x,q.toLowerCase(),tokens)})).filter(x=>x.score).sort((a,b)=>b.score-a.score).slice(0,type==='doc'?7:5);if(rows.length)groups.push({type,rows});}return groups;}
  function treeHTML(c,active){
    return c.catalog.sections.map(sec=>{const items=sec.items.map(id=>docById(c,id)).filter(Boolean);if(!items.length)return '';return `<details class="mg-tree-group" data-guide-group="${esc(sec.id)}" open><summary><span>${esc(sec.title)}</span><small>${items.length}</small></summary><ul>${items.map(d=>`<li><button type="button" class="mg-tree-link${active?.doc===d.id?' active':''}" data-guide-doc="${esc(d.id)}" data-guide-section="${esc(sec.id)}"${active?.doc===d.id?' aria-current="page"':''}><span>${esc(d.title)}</span>${d.badge?`<em>${esc(d.badge)}</em>`:''}</button></li>`).join('')}</ul></details>`;}).join('');
  }
  function shellHTML(c){
    const t=c.ui,cnt=c.catalog.docs.length;
    return `<section class="mg-app" id="guideCatalog" data-view="home">
      <header class="mg-top">
        <button type="button" class="mg-brand" data-guide-home aria-label="${esc(t.backHome)}"><span class="mg-brand-icon" aria-hidden="true">?</span><span><b>${esc(c.catalog.title)}</b><small>${esc(t.offlineNote||'')}</small></span></button>
        <button type="button" class="mg-panel-open" id="guideSideOpen" aria-label="${esc(t.expandTree||'展开目录')}" title="${esc(t.expandTree||'展开目录')}" hidden><span aria-hidden="true">☰</span>${esc(t.treeTitle||'目录')}</button>
        <div class="mg-searchbox" role="search">
          <span class="mg-search-icon" aria-hidden="true">⌕</span>
          <input id="guideSearch" class="mg-search" type="search" placeholder="${esc(t.searchPlaceholder)}" aria-label="${esc(t.searchLabel)}" autocomplete="off" role="combobox" aria-autocomplete="list" aria-controls="guideSearchResults" aria-expanded="false">
          <kbd>/</kbd><button type="button" id="guideSearchClear" class="mg-search-clear" aria-label="${esc(t.clearSearch)}" hidden>×</button>
        </div>
        <div class="mg-top-actions">
          <button type="button" class="mg-panel-open" id="guideTocOpen" aria-label="${esc(t.expandToc||'展开标题目录')}" title="${esc(t.expandToc||'展开标题目录')}" hidden><span aria-hidden="true">☰</span>${esc(t.headingToc||'标题目录')}</button>
          <button type="button" class="btn mg-practice" id="guidePractice">${esc(t.freePractice)}</button>
          <button type="button" class="mg-arrow" data-guide-back disabled aria-label="${esc(t.back)}" title="${esc(t.back)}">←</button>
          <button type="button" class="mg-arrow" data-guide-forward disabled aria-label="${esc(t.forward)}" title="${esc(t.forward)}">→</button>
          <button type="button" class="mg-exit" id="guideExit" aria-label="${esc(t.backToWorkshop||'返回摸工坊')}" title="${esc(t.backToWorkshop||'返回摸工坊')}">↩ ${esc(t.backToWorkshop||'返回摸工坊')}</button>
        </div>
      </header>
      <div id="guideSearchResults" class="mg-search-results" role="listbox" aria-label="${esc(t.searchResults)}" hidden></div>
      <div class="mg-shell">
        <aside class="mg-side" aria-label="${esc(t.treeTitle)}"><div class="mg-side-head"><b>${esc(t.treeTitle)}</b><span class="mg-side-tools"><small>${cnt} ${esc(t.pagesUnit||'篇')}</small><button type="button" class="mg-collapse" id="guideSideHide" aria-label="${esc(t.collapseTree||'收起目录')}" title="${esc(t.collapseTree||'收起目录')}">«</button></span></div><nav id="guideTree" class="mg-tree"></nav></aside>
        <main class="mg-main" id="guideMain" tabindex="-1">
          <div class="mg-scroll" id="guideScroll"></div>
          <aside class="mg-aside" id="guideAside" aria-label="${esc(t.headingToc||'标题目录')}" hidden><div class="mg-aside-head"><b>${esc(t.headingToc||'标题目录')}</b><button type="button" class="mg-collapse" id="guideTocHide" aria-label="${esc(t.collapseToc||'收起标题目录')}" title="${esc(t.collapseToc||'收起标题目录')}">»</button></div><nav id="guideHeadings" class="mg-headings"></nav></aside>
        </main>
      </div>
      <div id="guideTermPop" class="mg-term-pop" role="dialog" aria-label="${esc(t.glossaryTitle)}" hidden></div>
    </section>`;
  }
  /* 与回声工坊官方手册一致的层级编号：1. 一级标题、1.1 二级标题 */
  function numberedHeadings(headings){
    let h2=0,h3=0;
    return (headings||[]).filter(h=>h.level>=2&&h.level<=3).map(h=>{
      if(h.level===2){h2++;h3=0;return {...h,num:`${h2}.`};}
      h3++;return {...h,num:`${h2}.${h3}`};
    });
  }
  function paintHeadingNumbers(root,list){
    const byId=new Map(list.map(h=>[h.id,h.num]));
    root.querySelectorAll('.mg-content :is(h2,h3)[id]').forEach(el=>{
      const num=byId.get(el.id);if(!num||el.querySelector('.mg-hnum'))return;
      const s=document.createElement('span');s.className='mg-hnum';s.textContent=num+' ';el.prepend(s);
    });
  }
  function fillGlossary(root,c){
    const host=root.querySelector('[data-guide-glossary]');if(!host)return;
    host.innerHTML=`<div class="mg-gloss-grid">${c.terms.map(x=>`<article class="mg-gloss-card" id="term-${esc(x.id)}"><h3>${esc(x.title)}${x.abbr?` <small>${esc(x.abbr)}</small>`:''}</h3><p>${esc(x.brief||'')}</p>${x.detail?`<p class="mg-gloss-detail">${esc(x.detail)}</p>`:''}${(x.reads||[]).length?`<div class="mg-gloss-reads">${(x.reads||[]).map(r=>{const d=docById(c,r.doc);return d?`<button type="button" class="mg-inline-link" data-guide-doc="${esc(r.doc)}" data-guide-anchor="${esc(r.anchor||'')}">${esc(r.label||d.title)} →</button>`:'';}).join('')}</div>`:''}</article>`).join('')}</div>`;
  }
  function showCenter(c,startDoc,startAnchor){
    const t=c.ui;let state=null;
    // 引导模式是独立的整窗界面，不走模态弹窗：先清掉旧实例与残留弹层，再整窗挂载。
    if(view)close();
    if($('#modalRoot.open'))MW.Dialogs.close(true);
    const box=document.createElement('div');
    box.id='guideView';box.className='mg-view';
    box.innerHTML=shellHTML(c);
    document.body.append(box);
    document.body.dataset.guide='1';
    const app=box.querySelector('#guideCatalog'),main=box.querySelector('#guideScroll'),tree=box.querySelector('#guideTree'),side=box.querySelector('.mg-side'),searchInput=box.querySelector('#guideSearch'),searchClear=box.querySelector('#guideSearchClear'),panel=box.querySelector('#guideSearchResults'),pop=box.querySelector('#guideTermPop'),aside=box.querySelector('#guideAside'),headingsBox=box.querySelector('#guideHeadings');
    const sideHideBtn=box.querySelector('#guideSideHide'),tocHideBtn=box.querySelector('#guideTocHide'),sideOpenBtn=box.querySelector('#guideSideOpen'),tocOpenBtn=box.querySelector('#guideTocOpen');
    const ac=new AbortController(),opts={signal:ac.signal};
    let termPop=null,popBtn=null,popPinned=false,hideTimer=0,searchResults=[],activeResult=-1,tocList=[],tocActive='',tocTick=0;
    // 左右两栏（完整目录 / 标题目录）都能折叠，沉浸式阅读；状态记在本机，需要时从顶栏按钮再打开。
    let panels={};try{panels=JSON.parse(localStorage.getItem('mw.guidePanels')||'{}')||{};}catch{}
    const panelOpen=k=>panels[k]!==false;
    const savePanels=()=>{try{localStorage.setItem('mw.guidePanels',JSON.stringify(panels));}catch{}};
    let hasToc=false;
    function applyPanels(){
      const onDoc=app.dataset.view==='doc'||app.dataset.view==='volume';
      const sideClosed=onDoc&&!panelOpen('side');
      const tocReady=onDoc&&hasToc;
      const tocClosed=tocReady&&!panelOpen('toc');
      side.hidden=!onDoc||sideClosed;
      aside.hidden=!tocReady||tocClosed;
      app.dataset.side=sideClosed?'closed':'open';
      app.dataset.toc=tocClosed?'closed':'open';
      if(sideOpenBtn)sideOpenBtn.hidden=!sideClosed;
      if(tocOpenBtn)tocOpenBtn.hidden=!tocClosed;
    }
    const setPanel=(k,open)=>{panels[k]=!!open;savePanels();applyPanels();};
    if(sideHideBtn)sideHideBtn.onclick=()=>setPanel('side',false);
    if(tocHideBtn)tocHideBtn.onclick=()=>setPanel('toc',false);
    if(sideOpenBtn)sideOpenBtn.onclick=()=>setPanel('side',true);
    if(tocOpenBtn)tocOpenBtn.onclick=()=>setPanel('toc',true);
    const route={history:[{doc:null,volume:null,anchor:''}],index:0,doc:null,volume:null,anchor:'',section:null};
    const destroy=()=>{ac.abort();clearTimeout(hideTimer);if(tocTick)cancelAnimationFrame(tocTick);if(popBtn)popBtn.setAttribute('aria-expanded','false');pop.hidden=true;pop.innerHTML='';box.remove();delete document.body.dataset.guide;if(view?.box===box)view=null;};
    state={box,cleanup:destroy};
    view={box,cleanup:destroy};
    const setTocActive=id=>{if(tocActive===id)return;tocActive=id;headingsBox.querySelectorAll('.mg-heading-link').forEach(b=>b.classList.toggle('active',b.dataset.guideAnchor===id));};
    const syncToc=()=>{
      if(!tocList.length||(app.dataset.view!=='doc'&&app.dataset.view!=='volume'))return;
      const top=main.getBoundingClientRect().top+74;let cur=tocList[0]?.id||'';
      for(const h of tocList){const el=main.querySelector('#'+CSS.escape(h.id));if(el&&el.getBoundingClientRect().top<=top)cur=h.id;}
      setTocActive(cur);
    };
    main.addEventListener('scroll',()=>{if(tocTick)return;tocTick=requestAnimationFrame(()=>{tocTick=0;syncToc();});},opts);
    const applyTree=()=>{tree.querySelectorAll('.mg-tree-link').forEach(b=>{const on=b.dataset.guideDoc===route.doc;b.classList.toggle('active',on);if(on){b.setAttribute('aria-current','page');const g=b.closest('details');if(g)g.open=true;}else b.removeAttribute('aria-current');});};
    const setNav=()=>{const back=app.querySelector('[data-guide-back]'),fwd=app.querySelector('[data-guide-forward]');back.disabled=route.index<=0;fwd.disabled=route.index>=route.history.length-1;};
    const hideSearch=()=>{panel.hidden=true;searchInput.setAttribute('aria-expanded','false');activeResult=-1;};
    const hidePop=()=>{clearTimeout(hideTimer);if(popBtn)popBtn.setAttribute('aria-expanded','false');pop.hidden=true;termPop=null;popBtn=null;popPinned=false;};
    const scheduleHide=()=>{clearTimeout(hideTimer);if(!popPinned)hideTimer=setTimeout(hidePop,140);};
    function placePop(){if(!popBtn||pop.hidden)return;const r=popBtn.getBoundingClientRect(),w=pop.offsetWidth,h=pop.offsetHeight;let left=Math.max(8,Math.min(innerWidth-w-8,r.left)),top=r.bottom+8;if(top+h>innerHeight-8)top=Math.max(8,r.top-h-8);pop.style.left=left+'px';pop.style.top=top+'px';}
    function openPop(btn,pin){
      const term=c.terms.find(x=>x.id===btn.dataset.guideTerm);if(!term){hidePop();return;}
      if(termPop===btn&&pin&&!pop.hidden){popPinned=true;btn.setAttribute('aria-expanded','true');return;}
      clearTimeout(hideTimer);if(popBtn&&popBtn!==btn)popBtn.setAttribute('aria-expanded','false');popBtn=btn;termPop=btn;popPinned=!!pin;btn.setAttribute('aria-expanded','true');
      pop.innerHTML=`<button type="button" class="mg-term-close" aria-label="${esc(t.closeTerm||'关闭释义')}">×</button><span class="mg-type">${esc(t.termLabel||'词条')}</span><h3>${esc(term.title)}${term.abbr?` <small>${esc(term.abbr)}</small>`:''}</h3><p>${esc(term.detail||term.brief||'')}</p>${(term.reads||[]).length?`<div class="mg-term-reads"><small>${esc(t.termRelated||'相关阅读')}</small>${term.reads.map(r=>{const d=docById(c,r.doc);return d?`<button type="button" class="mg-inline-link" data-guide-doc="${esc(r.doc)}" data-guide-anchor="${esc(r.anchor||'')}">${esc(r.label||d.title)} →</button>`:'';}).join('')}</div>`:''}<button type="button" class="mg-inline-link mg-term-all" data-guide-doc="${esc(c.catalog.glossaryDoc||'reference/glossary')}" data-guide-anchor="term-${esc(term.id)}">${esc(t.openTerm||'打开词条表')} →</button>`;
      pop.hidden=false;placePop();
    }
    function scrollAnchor(anchor,focus=true){if(!anchor)return;let el=null;try{el=main.querySelector('#'+CSS.escape(anchor));}catch{el=document.getElementById(anchor);}if(!el||!main.contains(el))return;const cr=main.getBoundingClientRect(),er=el.getBoundingClientRect(),top=Math.max(0,Math.min(main.scrollHeight-main.clientHeight,main.scrollTop+er.top-cr.top-18));main.scrollTop=top;setTocActive(anchor);if(focus&&typeof el.focus==='function')el.focus({preventScroll:true});}
    function renderHome(){
      app.dataset.view='home';hasToc=false;applyPanels();headingsBox.innerHTML='';tocList=[];tocActive='';
      const done=finished(),totalCourses=c.catalog.courses.length,countDone=c.catalog.courses.filter(x=>done.has(x.lesson)).length;
      const cols=t.tocColumns||[];
      main.innerHTML=`<div class="mg-home"><section class="mg-hero"><span class="mg-eyebrow">${esc(c.catalog.title)} · ${esc(c.catalog.kicker||t.brand)}</span><h1>${esc(t.tocTitle||'目录')}</h1><p>${esc(t.tocLead||c.catalog.tagline||'')}</p><div class="mg-hero-foot"><div class="mg-progress" title="${esc(fmt(t.progress,{done:countDone,total:totalCourses}))}"><span><b>${countDone}</b> / ${totalCourses} ${esc(t.coursesDone||'课已完成')}</span><i><b style="width:${totalCourses?Math.round(100*countDone/totalCourses):0}%"></b></i></div><div class="mg-shortcuts">${(c.catalog.homeLinks||[]).map(x=>{const d=docById(c,x.doc);return d?`<button type="button" class="mg-chip-btn" data-guide-doc="${esc(d.id)}">${esc(x.label||d.title)} →</button>`:'';}).join('')}</div></div></section>
        <div class="mg-toc-cols">${cols.map(col=>`<section class="mg-toc-col"><h2>${esc(col.title)}</h2><ul>${(col.items||[]).map(x=>x.volume?`<li><button type="button" class="mg-toc-col-item" data-guide-volume="${esc(x.volume)}"><span class="mg-vol-icon" aria-hidden="true">${esc(x.icon||'篇')}</span><span>${esc(x.label)}</span></button></li>`:`<li><button type="button" class="mg-toc-col-item" data-guide-doc="${esc(x.doc)}"><span class="mg-vol-icon" aria-hidden="true">${esc(x.icon||'篇')}</span><span>${esc(x.label||docById(c,x.doc)?.title||x.doc)}</span></button></li>`).join('')}</ul></section>`).join('')}</div></div>`;
      main.scrollTop=0;main.focus({preventScroll:true});
    }
    function volumeEntry(vid){
      const v=(c.catalog.volumes||[]).find(x=>x.id===vid);if(!v)return null;
      if(v.courses)return {id:v.id,title:v.title,summary:v.summary,orderNote:v.orderNote||t.volumeLead,courses:true,items:(c.catalog.levels||[]).map(l=>({key:'vol-'+l.id,title:l.title,icon:'练',minutes:(c.catalog.courses.filter(x=>x.level===l.id).length)+' 课'}))};
      return {id:v.id,title:v.title,summary:v.summary,orderNote:v.orderNote||t.volumeLead,items:(v.items||[]).map(it=>{
        if(it.type==='doc'){
          const d=docById(c,it.id);if(!d)return null;
          const heads=(c.rendered[d.id]?.headings||[]).filter(h=>h.level>=2).length;
          return {key:'vol-'+d.id.replace(/[^a-z0-9]/gi,'-'),title:d.title,icon:({start:'首',normal:'基',pro:'专',avg:'A',stage:'演',battle:'战',reference:'细'})[d.mode]||'篇',minutes:heads||'',doc:d.id};
        }
        const ls=c.catalog.courses.find(x=>x.lesson===it.id);return ls?{key:'vol-'+ls.lesson.replace(/[^a-z0-9]/gi,'-'),title:ls.title,icon:'练',minutes:ls.minutes||'',lesson:ls.lesson,doc:ls.doc}:null;
      }).filter(Boolean)};
    }
    function renderVolume(vid){
      const v=volumeEntry(vid);if(!v){renderHome();return;}
      app.dataset.view='volume';
      const done=finished(),levels=c.catalog.levels||[];
      const body=v.courses?levels.map(level=>{const cs=c.catalog.courses.filter(x=>x.level===level.id);if(!cs.length)return '';return `<section class="mg-level" id="${esc('vol-'+level.id)}" data-guide-level="${esc(level.id)}"><header><span class="mg-level-tag" data-level="${esc(level.id)}">${esc(level.title)}</span><p>${esc(level.summary||'')}</p></header><div class="mg-course-grid">${cs.map(x=>{const has=!!runtimeById(x.lesson),ok=done.has(x.lesson);return `<article class="mg-course-card${ok?' is-done':''}" data-guide-course="${esc(x.id)}"><button type="button" class="mg-course-main" data-guide-doc="${esc(x.doc)}"><span class="mg-course-top"><span class="mg-course-mode">${esc((t.modes||{})[x.mode]||x.mode||'')}</span><span class="mg-course-min">${esc(fmt(t.minutes,{n:x.minutes||'—'}))}</span></span><strong>${esc(x.title)}</strong><span class="mg-course-sum">${esc(x.summary||'')}</span><span class="mg-course-skills">${(x.skills||[]).map(s=>`<em>${esc(s)}</em>`).join('')}</span></button><div class="mg-course-foot"><button type="button" class="btn small ghost" data-guide-doc="${esc(x.doc)}">${esc(t.viewLesson||'看说明')}</button>${has?`<button type="button" class="btn small primary" data-guide-start="${esc(x.lesson)}">${ok?esc(t.replayLesson||'再练一次'):esc(t.startLesson||'开始跟练')}</button>`:''}</div></article>`;}).join('')}</div></section>`;}).join(''):`<p class="mg-volume-lead">${esc(v.summary||'')}</p><p class="mg-volume-order">${esc(v.orderNote||t.volumeLead)}</p><ol class="mg-volume-list">${v.items.map((it,i)=>`<li id="${esc(it.key)}"><button type="button" class="mg-volume-row" ${it.doc?`data-guide-doc="${esc(it.doc)}"`:`data-guide-start="${esc(it.lesson)}"`}><span class="mg-vol-icon" aria-hidden="true">${esc(it.icon)}</span><span class="mg-volume-title">${esc(it.title)}</span>${it.minutes?`<em class="mg-volume-num" title="${esc(it.lesson?t.volumeLesson||'跟练':fmt(t.minutes,{n:it.minutes}))}">${esc(it.minutes)}</em>`:`<em class="mg-volume-num">${i+1}</em>`}</button></li>`).join('')}</ol>`;
      main.innerHTML=`<div class="mg-volume" data-guide-volume-id="${esc(v.id)}"><nav class="mg-crumb" aria-label="${esc(t.breadcrumb||'当前位置')}"><button type="button" class="mg-inline-link" data-guide-home>${esc(t.volumeBack||'返回目录')}</button><span>›</span><span>${esc(t.tocTitle||'目录')}</span><span>›</span><span>${esc(v.title)}</span></nav><h1>${esc(v.title)}</h1>${body}</div>`;
      tocList=v.items.map(x=>({id:x.key,text:x.title,num:'',level:2}));tocActive='';hasToc=tocList.length>0;applyPanels();
      headingsBox.innerHTML=tocList.map(h=>`<button type="button" class="mg-heading-link" data-guide-anchor="${esc(h.id)}" data-level="2"><span class="mg-heading-text">${esc(h.text)}</span></button>`).join('');
      main.scrollTop=0;applyTree();setNav();setTocActive(tocList[0]?.id||'');main.focus({preventScroll:true});
    }
    function renderDoc(id,anchor){
      const d=docById(c,id);if(!d){renderHome();return;}
      app.dataset.view='doc';const rd=c.rendered[id],course=c.catalog.courses.find(x=>x.doc===id),level=course&&(c.catalog.levels||[]).find(x=>x.id===course.level),done=finished(),idx=c.catalog.docs.findIndex(x=>x.id===id),prev=c.catalog.docs[idx-1],next=c.catalog.docs[idx+1];
      const mode=course?.mode||d.mode||'',modeName=(t.modes||{})[mode]||d.modeLabel||'',toc=numberedHeadings(rd.headings);
      main.innerHTML=`<article class="mg-article" data-guide-doc-id="${esc(id)}"><header class="mg-article-head"><nav class="mg-crumb" aria-label="${esc(t.breadcrumb||'当前位置')}"><button type="button" class="mg-inline-link" data-guide-home>${esc(t.home||'首页')}</button><span>›</span><span>${esc(c.catalog.sections.find(s=>s.id===d.section)?.title||'')}</span><span>›</span><span>${esc(d.title)}</span></nav><div class="mg-title-row"><div class="mg-title-copy"><div class="mg-title-tags">${modeName?`<span class="mg-mode-chip" data-mode="${esc(mode)}">${esc(modeName)}</span>`:''}${course&&level?`<span class="mg-level-chip" data-level="${esc(level.id)}">${esc(level.title)}</span>`:''}<span class="mg-mini">${esc(fmt(t.minutes,{n:d.minutes||course?.minutes||'—'}))}</span></div><h1>${esc(d.title)}</h1><p>${esc(d.summary||'')}</p></div>${course&&runtimeById(course.lesson)?`<div class="mg-course-cta"><span>${done.has(course.lesson)?esc(t.alreadyDone||'已完成，可随时重练'):esc(t.courseCta||'边看边练')}</span><button type="button" class="btn primary" data-guide-start="${esc(course.lesson)}">${esc(done.has(course.lesson)?t.replayLesson||'再练一次':t.startLesson||'开始跟练')}</button></div>`:''}</div>${toc.length?`<nav class="mg-page-toc" aria-label="${esc(t.onThisPage||'本页目录')}"><span>${esc(t.onThisPage||'本页目录')}</span>${toc.map(h=>`<button type="button" class="mg-toc-chip" data-guide-anchor="${esc(h.id)}">${esc(h.num)} ${esc(h.text)}</button>`).join('')}</nav>`:''}</header><div class="mg-content">${rd.html}</div><footer class="mg-pager">${prev?`<button type="button" class="mg-page-card prev" data-guide-doc="${esc(prev.id)}"><small>← ${esc(t.prevDoc||'上一篇')}</small><b>${esc(prev.title)}</b></button>`:'<span></span>'}${next?`<button type="button" class="mg-page-card next" data-guide-doc="${esc(next.id)}"><small>${esc(t.nextDoc||'下一篇')} →</small><b>${esc(next.title)}</b></button>`:'<span></span>'}</footer></article>`;
      fillGlossary(main,c);paintHeadingNumbers(main,toc);
      tocList=toc;tocActive='';hasToc=toc.length>0;applyPanels();
      headingsBox.innerHTML=toc.map(h=>`<button type="button" class="mg-heading-link${h.level===3?' sub':''}" data-guide-anchor="${esc(h.id)}" data-level="${h.level}"><span class="mg-heading-num">${esc(h.num)}</span><span class="mg-heading-text">${esc(h.text)}</span></button>`).join('');
      main.scrollTop=0;applyTree();setNav();syncToc();if(anchor){scrollAnchor(anchor,true);requestAnimationFrame(()=>scrollAnchor(anchor,true));}else main.focus({preventScroll:true});
    }
    function renderRoute(){const h=route.history[route.index];route.doc=h.doc||null;route.volume=h.volume||null;route.anchor=h.anchor||'';route.section=docById(c,route.doc)?.section||null;if(route.doc)renderDoc(route.doc,route.anchor);else if(route.volume)renderVolume(route.volume);else{renderHome();applyTree();setNav();}}
    function navigate(docId,anchor='',push=true){
      hideSearch();hidePop();const target=routeFor(c,docId);const want=target.doc,at=anchor||'';
      if(push&&want===route.doc&&!route.volume&&at===(route.anchor||'')){scrollAnchor(at);return;}
      if(push){route.history=route.history.slice(0,route.index+1);route.history.push({doc:want,volume:null,anchor:at});route.index=route.history.length-1;}
      route.doc=want;route.volume=null;route.anchor=at;route.section=docById(c,want)?.section||null;renderRoute();
    }
    function navigateVolume(vid){
      hideSearch();hidePop();
      if(vid===route.volume&&!route.doc){return;}
      route.history=route.history.slice(0,route.index+1);route.history.push({doc:null,volume:vid,anchor:''});route.index=route.history.length-1;
      renderRoute();
    }
    function showResults(){
      const q=searchInput.value.trim(),groups=searchCorpus(c,q),tokens=q.toLowerCase().split(/\s+/).filter(Boolean);searchClear.hidden=!q;activeResult=-1;
      if(!q){panel.innerHTML='';hideSearch();return;}
      const flat=groups.flatMap(g=>g.rows);if(!flat.length){panel.innerHTML=`<div class="mg-search-empty">${esc(t.noResults)}</div>`;panel.hidden=false;searchInput.setAttribute('aria-expanded','true');return;}
      panel.innerHTML=groups.map(g=>`<div class="mg-result-group"><small>${esc((t.searchKinds||{})[g.type]||g.type)}</small>${g.rows.map(x=>{const sub=x.type==='command'?`<code>${esc(x.syntax)}</code><span>${esc(x.summary)}</span>`:x.type==='term'?`<span>${esc(x.summary)}</span>`:`<span>${esc(x.summary)}</span><small>${esc(snippet(c.docs[x.doc||x.id]?.md?.plain||x.text||'',tokens))}</small>`;return `<button type="button" class="mg-result" role="option" aria-selected="false" data-guide-doc="${esc(x.doc||x.id)}" data-guide-anchor="${esc(x.anchor||'')}"><strong>${esc(x.title)}</strong>${sub}</button>`;}).join('')}</div>`).join('');
      panel.hidden=false;searchInput.setAttribute('aria-expanded','true');
    }
    function moveResult(step){const items=[...panel.querySelectorAll('.mg-result')];if(!items.length)return;activeResult=(activeResult+step+items.length)%items.length;items.forEach((x,i)=>{x.classList.toggle('active',i===activeResult);x.setAttribute('aria-selected',String(i===activeResult));});const cur=items[activeResult];cur.scrollIntoView({block:'nearest'});searchInput.setAttribute('aria-activedescendant','');}
    searchInput.addEventListener('input',()=>{if(!searchInput.value.trim())hideSearch();showResults();},opts);
    searchInput.addEventListener('keydown',e=>{
      if(e.isComposing||e.keyCode===229)return;
      if(e.key==='ArrowDown'||e.key==='ArrowUp'){if(panel.hidden)showResults();e.preventDefault();moveResult(e.key==='ArrowDown'?1:-1);return;}
      if(e.key==='Enter'){const items=[...panel.querySelectorAll('.mg-result')],target=items[activeResult]||items[0];if(target){e.preventDefault();target.click();}return;}
      if(e.key==='Escape'){e.preventDefault();e.stopPropagation();if(!panel.hidden)hideSearch();else searchInput.blur();return;}
    },opts);
    searchClear.addEventListener('click',()=>{searchInput.value='';hideSearch();searchInput.focus();},opts);
    searchInput.addEventListener('blur',()=>{setTimeout(()=>{if(!searchInput.matches(':focus')&&!panel.matches(':hover'))hideSearch();},140);},opts);
    panel.addEventListener('pointerdown',e=>e.preventDefault(),opts);
    app.addEventListener('click',e=>{
      if(e.target.closest('.mg-term-close')){hidePop();return;}
      const term=e.target.closest('.mg-term');if(term){e.preventDefault();e.stopPropagation();openPop(term,true);return;}
      if(e.target.closest('#guideExit')){close();return;}
      if(e.target.closest('#guidePractice')){start(null);return;}
      const startBtn=e.target.closest('[data-guide-start]');if(startBtn){const lesson=runtimeById(startBtn.dataset.guideStart);if(!lesson){MW.toast(t.lessonMissing||'这节课暂未开放','warn');return;}start(lesson);return;}
      if(e.target.closest('[data-guide-home]')){navigate('home');return;}
      const volBtn=e.target.closest('[data-guide-volume]');if(volBtn){navigateVolume(volBtn.dataset.guideVolume);return;}
      if(e.target.closest('[data-guide-back]')){if(route.index>0){hideSearch();hidePop();route.index--;renderRoute();}return;}
      if(e.target.closest('[data-guide-forward]')){if(route.index<route.history.length-1){hideSearch();hidePop();route.index++;renderRoute();}return;}
      const docBtn=e.target.closest('[data-guide-doc]');if(docBtn){e.preventDefault();e.stopPropagation();navigate(docBtn.dataset.guideDoc,docBtn.dataset.guideAnchor||'',true);return;}
      const anchorBtn=e.target.closest('[data-guide-anchor]');if(anchorBtn){e.preventDefault();e.stopPropagation();if(route.doc){scrollAnchor(anchorBtn.dataset.guideAnchor,!anchorBtn.classList.contains('mg-heading-link'));}return;}
    },opts);
    app.addEventListener('pointerover',e=>{const b=e.target.closest('.mg-term');if(b&&(!e.relatedTarget||!b.contains(e.relatedTarget)))openPop(b,false);},opts);
    app.addEventListener('pointerout',e=>{const b=e.target.closest('.mg-term');if(b&&(!e.relatedTarget||!b.contains(e.relatedTarget)))scheduleHide();},opts);
    app.addEventListener('focusin',e=>{const b=e.target.closest('.mg-term');if(b)openPop(b,false);},opts);
    app.addEventListener('focusout',e=>{const b=e.target.closest('.mg-term');if(b&&!pop.contains(e.relatedTarget))scheduleHide();},opts);
    pop.addEventListener('pointerenter',()=>clearTimeout(hideTimer),opts);pop.addEventListener('pointerleave',scheduleHide,opts);
    pop.addEventListener('focusin',()=>clearTimeout(hideTimer),opts);pop.addEventListener('focusout',e=>{if(!pop.contains(e.relatedTarget)&&!popBtn?.contains(e.relatedTarget))scheduleHide();},opts);
    document.addEventListener('pointerdown',e=>{if(!pop.hidden&&!pop.contains(e.target)&&!e.target.closest('.mg-term'))hidePop();},{signal:ac.signal,capture:true});
    window.addEventListener('resize',placePop,opts);
    app.addEventListener('keydown',e=>{
      if(e.isComposing||e.keyCode===229)return;
      if(e.key==='Escape'&&!pop.hidden){e.preventDefault();e.stopPropagation();hidePop();return;}
      if(e.key==='/'&&!/INPUT|TEXTAREA|SELECT/.test(e.target.tagName)&&!e.ctrlKey&&!e.metaKey&&!e.altKey){e.preventDefault();searchInput.focus();searchInput.select();return;}
      if(e.key==='Escape'&&!panel.hidden){e.preventDefault();e.stopPropagation();hideSearch();searchInput.blur();}
    },opts);
    document.addEventListener('keydown',e=>{
      if(e.key==='Escape'&&view?.box===box&&!box.hidden&&pop.hidden&&panel.hidden){e.preventDefault();close();}
    },opts);
    tree.innerHTML=treeHTML(c,null);app.querySelectorAll('.mg-tree-link').forEach(b=>b.addEventListener('click',e=>{e.preventDefault();e.stopPropagation();navigate(b.dataset.guideDoc,'',true);},{signal:ac.signal}));
    route.history=[{doc:null,anchor:''}];route.index=0;const startRoute=routeFor(c,startDoc||'home');if(startRoute.doc){route.history.push({doc:startRoute.doc,anchor:startAnchor||''});route.index=1;}renderRoute();
  }
  function close(){
    if(!view)return;
    const box=view.box;
    view.cleanup?.();
    if(view?.box===box)view=null;
    $('#homeDemo')?.focus({preventScroll:true});
  }
  async function open(target='home',anchor=''){
    if(busy||active||!MW.Home.active)return;
    busy=true;
    try{const c=await loadCorpus();if(!MW.Home.active)return;showCenter(c,target,anchor);}
    catch(err){MW.toast((corpusCache?.ui?.loadError||'使用手册加载失败：{msg}').replace('{msg}',err.message||String(err)),'err',5200);}
    finally{busy=false;}
  }
  async function start(lesson,replay=false){
    if(busy||active||!MW.Home.active)return;
    busy=true;
    const guideBox=$('#guideView'),catalog=guideBox?.querySelector('#guideCatalog');
    if(catalog)catalog.inert=true;
    if(guideBox)guideBox.hidden=true;
    let owner;
    try{
      const stillOpen=()=>MW.Home.active&&(replay?!$('#guideView:not([hidden])'):catalog&&catalog.isConnected);
      owner=await MW.Atelier.practiceStart(lesson,stillOpen);
      if(!owner&&!stillOpen())return;
      if(!owner)throw Error('请等当前操作结束后重试');
      if(lesson)coach(lesson,owner);
    }catch(err){
      active?.destroy();if(owner&&lesson)await MW.Atelier.endLesson(owner);
      MW.toast(`练习没有打开：${err.message}`,'err');
    }finally{busy=false;if(catalog?.isConnected)catalog.inert=false;if(!owner&&guideBox?.isConnected)guideBox.hidden=false;}
  }
  function coach(lesson,owner){
    const overlay=document.createElement('div');overlay.id='guideCoach';overlay.dataset.lesson=lesson.id;
    overlay.innerHTML='<div id="guideRing" aria-hidden="true"></div><section id="guideTip" role="region" aria-label="跟练提示" aria-live="polite" tabindex="-1"></section>';
    document.body.append(overlay);
    const tip=$('#guideTip'),ring=$('#guideRing'),control=new AbortController(),opts={capture:true,signal:control.signal};
    let index=0,target=null,timer=0,attempt=false,unavailable=0,scrolled=false;
    active={owner,destroy};
    const step=()=>lesson.steps[index];
    function destroy(){control.abort();clearInterval(timer);overlay.remove();if(active?.owner===owner)active=null;}
    async function leave(action){
      if(busy)return;
      MW.Composer.stop();MW.pause();destroy();
      if(action==='free'){MW.toast('已转为自由练习。点顶部「结束」可另存或退出。');return;}
      // 跟练副本里的战斗日志/导出弹窗也是练习内容；退出或重练前强制关闭，不能弹放弃确认挡住返回目录。
      try{MW.Dialogs.close(true);}catch{}
      busy=true;
      try{await MW.Atelier.endLesson(owner);}catch(e){MW.toast(e.message,'err');return;}finally{busy=false;}
      if(action==='again')await start(lesson,true);else open('home');
    }
    function show(){
      const s=step();target=null;attempt=false;scrolled=false;unavailable=0;overlay.dataset.step=s?String(index+1):'done';
      if(!s){clearInterval(timer);remember(lesson.id);MW.Composer.stop();MW.pause();
        tip.innerHTML=`<span class="mg-type">${esc(lesson.section)} · 已完成</span><h2>做到了！</h2><p>${esc(lesson.success)}</p><div class="mg-actions"><button class="btn primary" data-guide-action="back">返回目录</button><button class="btn" data-guide-action="again">再练一次</button><button class="btn ghost" data-guide-action="free">自由练习</button></div>`;
        place(null);tip.querySelector('button').focus();return;}
      tip.innerHTML=`<span class="mg-type">${esc(lesson.section)} · 第 ${index+1} / ${lesson.steps.length} 步</span><h2>${esc(s.what)}</h2><p>${esc(s.tip)}</p><p id="guideFeedback" hidden></p><div class="mg-actions">${s.example?`<button type="button" class="btn primary" data-guide-action="fill">填入示例 ${esc(s.example)}</button>`:''}<button type="button" class="btn ghost" data-guide-action="again">重练</button><button type="button" class="btn ghost" data-guide-action="back" title="放弃本课副本并返回目录 · Esc">退出跟练</button></div>`;
      tick();
    }
    function place(r){
      const w=tip.offsetWidth,h=tip.offsetHeight;ring.hidden=!r;overlay.classList.toggle('mg-dim',!r);let x=(innerWidth-w)/2,y=(innerHeight-h)/2;
      if(r){Object.assign(ring.style,{left:r.left-4+'px',top:r.top-4+'px',width:r.width+8+'px',height:r.height+8+'px'});x=r.left+(r.width-w)/2;if(r.bottom+h+26<=innerHeight)y=r.bottom+16;else if(r.top>h+26)y=r.top-h-16;else{x=r.left>w+22?r.left-w-16:r.right+16;y=r.top+(r.height-h)/2;}}
      tip.style.left=Math.max(8,Math.min(innerWidth-w-8,x))+'px';tip.style.top=Math.max(8,Math.min(innerHeight-h-8,y))+'px';
    }
    function hint(text){const el=$('#guideFeedback');if(!el)return;el.hidden=!text;if(el.textContent!==text)el.textContent=text;}
    function tick(){
      if(!MW.Atelier.ownsLesson(owner)){destroy();return;}const s=step();if(!s)return place(null);if(attempt&&s.done()){index++;show();return;}
      const el=$(s.target);if(!el||!el.getClientRects().length||el.disabled){place(null);target=null;if(!unavailable)unavailable=performance.now();if(performance.now()-unavailable>2300)hint('当前布局找不到这个控件。可放大窗口、重练或退出，不会卡在这里。');return;}
      if(!scrolled||target!==el){target=el;scrolled=true;unavailable=0;el.scrollIntoView({block:'center',inline:'nearest',behavior:'instant'});if(!s.key){el.focus({preventScroll:true});s.enter?.(el);}else tip.focus({preventScroll:true});}
      const r=el.getBoundingClientRect();if(r.bottom<=0||r.top>=innerHeight){scrolled=false;return;}place(r);
    }
    function attemptStep(){attempt=true;queueMicrotask(()=>{if(active?.owner===owner)tick();});}
    function block(e){e.preventDefault();e.stopImmediatePropagation();}
    const inTip=e=>tip.contains(e.target),inTarget=e=>target?.contains(e.target)||e.target.closest?.(step()?.target||'#guideTip');
    for(const type of ['pointerdown','click','contextmenu','dblclick','wheel','dragstart'])window.addEventListener(type,e=>{if(!e.isTrusted)return;if(inTip(e))return;if(['contextmenu','dblclick','wheel','dragstart'].includes(type)||!inTarget(e)||step()?.key)return block(e);if(type==='click')attemptStep();},{...opts,passive:false});
    for(const type of ['input','change'])window.addEventListener(type,e=>{if(!inTarget(e)||e.isComposing)return;attemptStep();if(type==='change'&&step()?.example){const entered=step();setTimeout(()=>{if(active?.owner===owner&&step()===entered&&!entered.done())hint('还差一点，看看高亮框里的内容，也可以点「填入示例」。');},250);}},opts);
    window.addEventListener('keydown',e=>{
      if(e.isComposing||e.keyCode===229)return;if(e.key==='Escape'){block(e);leave('back');return;}
      if(e.key==='Tab'){block(e);const items=[target,...tip.querySelectorAll('button')].filter(el=>el&&!el.disabled&&el.tabIndex>=0);items[(items.indexOf(document.activeElement)+(e.shiftKey?-1:1)+items.length)%items.length]?.focus({preventScroll:true});return;}
      if(step()?.key===e.key&&!e.repeat&&!e.ctrlKey&&!e.metaKey&&!e.altKey&&!e.shiftKey&&target){attemptStep();return;}
      if(inTip(e)&&e.target.closest('button')&&['Enter',' '].includes(e.key)){block(e);e.target.closest('button').click();return;}
      if(inTarget(e)&&e.target.matches('input,textarea')&&!e.altKey&&(!(e.ctrlKey||e.metaKey)||'acvxyz'.includes(e.key.toLowerCase())))return;
      if(inTarget(e)&&e.key==='Enter'&&!step()?.key){block(e);target.click();return;}block(e);
    },opts);
    tip.addEventListener('click',e=>{const act=e.target.closest('[data-guide-action]')?.dataset.guideAction;if(!act)return;if(act!=='fill'){leave(act);return;}const el=target,s=step();if(!el||!s?.example)return;el.focus({preventScroll:true});if(s.fill)s.fill(el);else el.value=s.example;el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));el.blur();});
    window.addEventListener('resize',()=>{scrolled=false;tick();},opts);timer=setInterval(tick,100);show();
  }
  MW.Guide={open,close,get active(){return !!active;},get isOpen(){return !!view&&!view.box.hidden;}};
})(window.MW);
