/* 引导模式：一个离线目录，四组真实操作。离开时一起释放所有事件、计时器和高亮。 */
(function (MW) {
  'use strict';
  const {esc,GuideLessons:lessons}=MW;
  const $=s=>document.querySelector(s),seen='mw.guide.completed.v1';
  let busy=false,active=null;
  function finished(){
    try{const ids=JSON.parse(localStorage.getItem(seen));return new Set(Array.isArray(ids)?ids:[]);}catch{return new Set();}
  }
  function remember(id){const ids=finished();ids.add(id);try{localStorage.setItem(seen,JSON.stringify([...ids]));}catch{}}
  function open(id='move'){
    if(busy||active||!MW.Home.active)return;
    const done=finished(), chapter=lessons.filter(l=>l.steps);
    const progress=chapter.filter(l=>done.has(l.id)).length;
    MW.Dialogs.open({title:'引导模式',size:'wide mw-guide-dialog',
      sub:`在内置副本里练习，不改原稿。已完成 ${progress} / ${chapter.length} 课，可随时重练。`,
      body:`<section class="mg-catalog" id="guideCatalog">
        <aside><input type="search" class="input" id="guideSearch" aria-label="搜索使用方法" placeholder="搜索：同框、语音、关键帧…" autocomplete="off">
          <nav id="guideTopics" aria-label="操作说明和实战课"></nav></aside>
        <article id="guideDetail" aria-live="polite"></article>
      </section>`,
      footer:`<button type="button" id="guidePractice" class="btn">打开范例工程 · 自由练习</button><div class="right"><button type="button" class="btn ghost" data-close="1">返回首页</button></div>`,
      mount(box){
        const search=box.querySelector('#guideSearch'),list=box.querySelector('#guideTopics'),detail=box.querySelector('#guideDetail');
        let current=lessons.find(l=>l.id===id)||lessons[0];
        function select(l){
          current=l;
          for(const el of list.querySelectorAll('[data-guide-topic]'))el.setAttribute('aria-current',String(el.dataset.guideTopic===l?.id));
          if(!l){detail.innerHTML='<h3>没搜到这个词</h3><p>换个短词试试，比如「角色」「位置」「删除」。</p><button type="button" class="btn" data-guide-clear>查看全部</button>';return;}
          detail.innerHTML=`<span class="mg-type">${esc(l.section)}${l.steps?` · ${l.steps.length} 步实战`:' · 使用说明'}</span>
            <h2>${esc(l.title)}</h2><p>${esc(l.intro)}</p>
            ${l.steps?`<button class="btn primary" id="guideStart" type="button">${done.has(l.id)?'再练一次':'开始跟练'}</button>`:''}
            <ol>${l.notes.map(s=>`<li>${esc(s)}</li>`).join('')}</ol>`;
          detail.scrollTop=0;
        }
        function draw(){
          const words=search.value.toLowerCase().trim().split(/\s+/);
          const hits=lessons.filter(l=>{const text=[l.section,l.title,l.keywords,l.intro,...l.notes].join(' ').toLowerCase();return words.every(w=>text.includes(w));});
          list.innerHTML=hits.map(l=>`<button type="button" data-guide-topic="${l.id}"><small>${esc(l.section)}${done.has(l.id)?' · 已完成':l.steps?' · 跟练':''}</small><b>${esc(l.title)}</b></button>`).join('');
          select(hits.includes(current)?current:hits[0]);
        }
        search.oninput=draw;
        search.onkeydown=e=>{if(e.key==='Enter'&&!e.isComposing){e.preventDefault();(detail.querySelector('button')||list.querySelector('button'))?.focus();}};
        list.onclick=e=>{const b=e.target.closest('[data-guide-topic]');if(b)select(lessons.find(l=>l.id===b.dataset.guideTopic));};
        detail.onclick=e=>{
          if(e.target.closest('[data-guide-clear]')){search.value='';draw();search.focus();}
          if(e.target.closest('#guideStart')&&current?.steps)start(current);
        };
        box.querySelector('#guidePractice').onclick=()=>start(null);
        draw();list.querySelector('[aria-current=true]')?.scrollIntoView({block:'nearest'});
      }
    });
  }
  async function start(lesson,replay=false){
    if(busy||active||!MW.Home.active)return;
    busy=true;
    const catalog=$('#modalRoot.open #guideCatalog');if(catalog)catalog.inert=true;
    let owner;
    try{
      // 再练一次时目录已经关闭；不要把弹窗里残留的旧节点当成打开的目录。
      const stillOpen=()=>MW.Home.active&&(replay?!$('#modalRoot.open'):catalog&&$('#modalRoot.open #guideCatalog')===catalog);
      owner=await MW.Atelier.practiceStart(lesson,stillOpen);
      if(!owner&&!stillOpen())return;
      if(!owner)throw Error('请等当前操作结束后重试');
      if(lesson)coach(lesson,owner);
    }catch(err){
      active?.destroy();if(owner&&lesson)await MW.Atelier.endLesson(owner);
      MW.toast(`练习没有打开：${err.message}`,'err');
    }finally{busy=false;if(catalog?.isConnected)catalog.inert=false;}
  }
  function coach(lesson,owner){
    const overlay=document.createElement('div');overlay.id='guideCoach';overlay.dataset.lesson=lesson.id;
    overlay.innerHTML='<div id="guideRing" aria-hidden="true"></div><section id="guideTip" role="region" aria-label="跟练提示" aria-live="polite" tabindex="-1"></section>';
    document.body.append(overlay);
    const tip=$('#guideTip'),ring=$('#guideRing'),control=new AbortController(),opts={capture:true,signal:control.signal};
    let index=0,target=null,timer=0,attempt=false,unavailable=0,scrolled=false;
    active={owner,destroy};
    const step=()=>lesson.steps[index];
    function destroy(){
      control.abort();clearInterval(timer);overlay.remove();
      if(active?.owner===owner)active=null;
    }
    async function leave(action){
      if(busy)return;
      MW.Composer.stop();MW.pause();destroy();
      if(action==='free'){MW.toast('已转为自由练习。点顶部「结束」可另存或退出。');return;}
      busy=true;
      try{await MW.Atelier.endLesson(owner);}catch(e){MW.toast(e.message,'err');return;}finally{busy=false;}
      if(action==='again')await start(lesson,true);else open(lesson.id);
    }
    function show(){
      const s=step();target=null;attempt=false;scrolled=false;unavailable=0;
      overlay.dataset.step=s?String(index+1):'done';
      if(!s){
        clearInterval(timer);remember(lesson.id);MW.Composer.stop();MW.pause();
        tip.innerHTML=`<span class="mg-type">${esc(lesson.section)} · 已完成</span><h2>做到了！</h2><p>${esc(lesson.success)}</p>
          <div class="mg-actions"><button class="btn primary" data-guide-action="back">返回目录</button><button class="btn" data-guide-action="again">再练一次</button><button class="btn ghost" data-guide-action="free">自由练习</button></div>`;
        place(null);tip.querySelector('button').focus();return;
      }
      tip.innerHTML=`<span class="mg-type">${esc(lesson.section)} · 第 ${index+1} / ${lesson.steps.length} 步</span>
        <h2>${esc(s.what)}</h2><p>${esc(s.tip)}</p><p id="guideFeedback" hidden></p>
        <div class="mg-actions">${s.example?`<button type="button" class="btn primary" data-guide-action="fill">填入示例 ${esc(s.example)}</button>`:''}<button type="button" class="btn ghost" data-guide-action="again">重练</button><button type="button" class="btn ghost" data-guide-action="back" title="放弃本课副本并返回目录 · Esc">退出跟练</button></div>`;
      tick();
    }
    function place(r){
      const w=tip.offsetWidth,h=tip.offsetHeight;
      ring.hidden=!r;
      overlay.classList.toggle('mg-dim',!r);
      let x=(innerWidth-w)/2,y=(innerHeight-h)/2;
      if(r){
        Object.assign(ring.style,{left:r.left-4+'px',top:r.top-4+'px',width:r.width+8+'px',height:r.height+8+'px'});
        x=r.left+(r.width-w)/2;
        if(r.bottom+h+26<=innerHeight)y=r.bottom+16;
        else if(r.top>h+26)y=r.top-h-16;
        else {x=r.left>w+22?r.left-w-16:r.right+16;y=r.top+(r.height-h)/2;}
      }
      tip.style.left=Math.max(8,Math.min(innerWidth-w-8,x))+'px';tip.style.top=Math.max(8,Math.min(innerHeight-h-8,y))+'px';
    }
    function hint(text){const el=$('#guideFeedback');if(!el)return;el.hidden=!text;if(el.textContent!==text)el.textContent=text;}
    function tick(){
      if(!MW.Atelier.ownsLesson(owner)){destroy();return;}
      const s=step();if(!s)return place(null);
      if(attempt&&s.done()){index++;show();return;}
      const el=$(s.target);
      if(!el||!el.getClientRects().length||el.disabled){
        place(null);target=null;
        if(!unavailable)unavailable=performance.now();
        if(performance.now()-unavailable>2300)hint('当前布局找不到这个控件。可放大窗口、重练或退出，不会卡在这里。');return;
      }
      if(!scrolled||target!==el){
        target=el;scrolled=true;unavailable=0;
        el.scrollIntoView({block:'center',inline:'nearest',behavior:'instant'});
        if(!s.key){el.focus({preventScroll:true});s.enter?.(el);}
        else tip.focus({preventScroll:true});
      }
      let r=el.getBoundingClientRect();
      if(r.bottom<=0||r.top>=innerHeight){scrolled=false;return;}
      place(r);
    }
    function attemptStep(){attempt=true;queueMicrotask(()=>{if(active?.owner===owner)tick();});}
    function block(e){e.preventDefault();e.stopImmediatePropagation();}
    const inTip=e=>tip.contains(e.target),inTarget=e=>target?.contains(e.target)||e.target.closest?.(step()?.target||'#guideTip');
    for(const type of ['pointerdown','click','contextmenu','dblclick','wheel','dragstart'])window.addEventListener(type,e=>{
      if(inTip(e))return;
      if(['contextmenu','dblclick','wheel','dragstart'].includes(type)||!inTarget(e)||step()?.key)return block(e);
      if(type==='click')attemptStep();
    },{...opts,passive:false});
    for(const type of ['input','change'])window.addEventListener(type,e=>{
      if(!inTarget(e)||e.isComposing)return;
      attemptStep();
      if(type==='change'&&step()?.example){
        const entered=step();
        setTimeout(()=>{if(active?.owner===owner&&step()===entered&&!entered.done())hint('还差一点，看看高亮框里的内容，也可以点「填入示例」。');},250);
      }
    },opts);
    window.addEventListener('keydown',e=>{
      if(e.isComposing||e.keyCode===229)return;
      if(e.key==='Escape'){block(e);leave('back');return;}
      if(e.key==='Tab'){
        block(e);const items=[target,...tip.querySelectorAll('button')].filter(el=>el&&!el.disabled&&el.tabIndex>=0);
        items[(items.indexOf(document.activeElement)+(e.shiftKey?-1:1)+items.length)%items.length]?.focus({preventScroll:true});return;
      }
      if(step()?.key===e.key&&!e.repeat&&!e.ctrlKey&&!e.metaKey&&!e.altKey&&!e.shiftKey&&target){attemptStep();return;}
      if(inTip(e)&&e.target.closest('button')&&['Enter',' '].includes(e.key)){block(e);e.target.closest('button').click();return;}
      if(inTarget(e)&&e.target.matches('input,textarea')&&!e.altKey&&(!(e.ctrlKey||e.metaKey)||'acvxyz'.includes(e.key.toLowerCase())))return;
      if(inTarget(e)&&e.key==='Enter'&&!step()?.key){block(e);target.click();return;}
      block(e);
    },opts);
    tip.addEventListener('click',e=>{
      const act=e.target.closest('[data-guide-action]')?.dataset.guideAction;if(!act)return;
      if(act!=='fill'){leave(act);return;}
      const el=target,s=step();if(!el||!s?.example)return;
      el.focus({preventScroll:true});if(s.fill)s.fill(el);else el.value=s.example;
      el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));el.blur();
    });
    window.addEventListener('resize',()=>{scrolled=false;tick();},opts);
    timer=setInterval(tick,100);show();
  }
  MW.Guide={open,get active(){return !!active;}};
})(window.MW);
