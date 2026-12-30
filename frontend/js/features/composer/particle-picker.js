/* 单画布粒子试播。所有参数只在弹窗中暂存，确认时才交给演出台。 */
(function particlePicker(MW){
  'use strict';
  const {esc,icon}=MW;
  // 只负责归类。新增效果来自 Rust 目录，无需逐项注册，未分组的也能搜索和预览。
  const families=[
    ['光影','sparkle',/^(sparkle|star|light|meteor|constellation|aurora|firefly)$/],
    ['天气','weather',/^(rain|snow|ripples|thunder)(_|$)/],
    ['自然','kite',/^(sakura|petal|leaf|feather|dandelion|bat|butterfly|spores|maple|koi)$/],
    ['氛围','bubble',/^(smoke|dust|ash|ember|bubble|blood|glass_shard|ink_petal)$/],
    ['庆典','heart',/^(note|confetti|lantern|gold_coin|paper_crane|fireworks)$/],
    ['奇幻','wand',/^(magic|rune|matrix|talisman)$/],
    ['其他','layers',/.*/],
  ];
  const fields=['amount','size','speed','wind','area','layer'];

  function catalog(effects,searchIndex){
    const index=new Map((searchIndex||[]).map(e=>[e.id,[e.ini,...e.aliases].join(' ')]));
    return effects.filter(e=>e.tag==='particle'&&e.kind!=='stop').map(effect=>{
      const {id,name,kind,doc,macroParams,params}=effect;
      const specs=new Map([...macroParams,...params].map(s=>[s.key,s]));
      const family=families.find(([, ,test])=>test.test(kind));
      const terms=[name,id,doc,index.get(id),family[0]].join(' ').toLowerCase();
      return {effect,specs,family,terms,values:null};
    });
  }

  function control(spec,value){
    const {key,name,min,max,options,doc}=spec;
    const label=key==='wind'?'风力':name;
    const attr=`data-pp-param="${esc(key)}" aria-label="${esc(label)}"`;
    if(options?.length)return `<label title="${esc(doc)}">${esc(label)}<select ${attr}>${options.map(o=>
      `<option value="${esc(o.value)}" ${o.value===value?'selected':''}>${esc(o.label)}</option>`).join('')}</select></label>`;
    // 部分预设的默认数量为 18、速度为 0.42。按默认值的精度细化步长，避免浏览器悄悄取整。
    const decimals=Math.max(spec.type==='int'?0:2,String(spec.default).split('.')[1]?.length||0);
    const step=Math.min(spec.step,10**-decimals);
    const bounds=`min="${min}" max="${max}" step="${step}" value="${esc(value)}"`;
    return `<div class="pp-tune" title="${esc(doc)}">${esc(label)}
      <input ${attr} type="range" ${bounds}>
      <input type="number" aria-label="${esc(label)}数值" ${bounds}></div>`;
  }

  function open({effects,searchIndex,fps,at,layerId,apply,cancel}){
    const entries=catalog(effects,searchIndex);
    if(!entries.length||!MW.Rules.ready)throw Error('粒子目录或规则包还没准备好，请稍后再试。');
    const groups=families.map(f=>({name:f[0],glyph:f[1],items:entries.filter(e=>e.family===f)})).filter(g=>g.items.length);
    const frames=Math.max(1,Math.round(fps*8));
    let dispose=()=>{},added=false;
    return MW.Dialogs.open({
      title:'粒子预览',size:'wide pp-dialog',noPad:true,
      body:`<section id="particlePicker">
        <div class="pp-library">
          <label class="pp-search">${icon('search')}<input type="search" placeholder="名称、首字母或场景" aria-label="搜索粒子"></label>
          <div class="pp-filter"><select aria-label="筛选粒子分类"><option value="">全部分类</option>${groups.map(g=>`<option>${g.name}</option>`).join('')}</select>
            <output aria-live="polite"></output></div>
          <div class="pp-list" role="group" aria-label="粒子种类，按方向键依次试播">${groups.map(g=>`<section data-pp-group="${g.name}">
            <h4>${icon(g.glyph)}${g.name}</h4><div>${g.items.map(({effect:e})=>
              `<button type="button" tabindex="-1" data-pp-id="${esc(e.id)}" aria-pressed="false" title="${esc(e.doc)}">${esc(e.name)}</button>`).join('')}</div></section>`).join('')}
            <p hidden>没有找到匹配的粒子<button type="button" class="btn small ghost" id="ppClear">清空筛选</button></p></div>
        </div>
        <div class="pp-detail">
          <div class="pp-heading"><h3></h3><div class="pp-backdrops" role="group" aria-label="预览底色">
            <button type="button" data-pp-bg="night" aria-pressed="true">深色</button><button type="button" data-pp-bg="day" aria-pressed="false">浅色</button>
          </div></div>
          <p class="pp-desc"></p>
          <div class="pp-screen" data-bg="night"><canvas width="640" height="360" aria-label="粒子试播画面"></canvas></div>
          <div class="pp-player">
            <button type="button" id="ppPrev" aria-label="上一帧" title="上一帧">${icon('prev')}</button>
            <button type="button" id="ppPlay"></button>
            <button type="button" id="ppNext" aria-label="下一帧" title="下一帧">${icon('next')}</button>
            <input type="range" min="0" max="${frames-1}" step="1" value="0" aria-label="试播进度" title="循环试播 8 秒，不改变演出时长">
            <output></output>
          </div>
          <div class="pp-tools"><b>粒子参数</b><button type="button" id="ppReset">${icon('refresh')}恢复默认</button></div>
          <div class="pp-params"></div>
        </div>
      </section>`,
      footer:`<span id="ppStatus" class="tiny" role="status">从第 ${at} 帧开始，新增一个效果图层，可撤销。</span>
        <div class="right"><button class="btn ghost" type="button" data-close="1">取消</button><button class="btn primary" type="button" id="ppApply">添加到演出</button></div>`,
      onClose(){dispose();if(!added)cancel();},
      mount(box){
        const q=sel=>box.querySelector(sel),ctl=new AbortController();
        const listen=(el,event,fn)=>el.addEventListener(event,fn,{signal:ctl.signal});
        const list=q('.pp-list'),search=q('.pp-search input'),filter=q('.pp-filter select');
        const params=q('.pp-params'),play=q('#ppPlay'),applyBtn=q('#ppApply'),status=q('#ppStatus'),hint=status.textContent;
        const seek=q('.pp-player input'),time=q('.pp-player output'),canvas=q('canvas'),ctx=canvas.getContext('2d');
        const buttons=new Map([...list.querySelectorAll('[data-pp-id]')].map(b=>[b.dataset.ppId,b]));
        let selected=null,frame=0,playing=false,raf=0,origin=0,lastTick=-1;
        dispose=()=>{ctl.abort();cancelAnimationFrame(raf);};
        function draw(n){
          frame=n;seek.value=n;time.textContent=`${n} 帧 · ${(n/fps).toFixed(2)} 秒`;
          const p=selected.values,scale=canvas.width/1920;
          try{
            ctx.setTransform(scale,0,0,scale,0,0);
            ctx.clearRect(0,0,1920,1080);
            // 预览和演出台使用相同的局部帧、图层编号与 Rust 合成入口。
            MW.Rules.particleFrame(ctx,1920,1080,selected.effect.kind,+p.amount,+p.size,+p.wind,
              frame*+p.speed,layerId*97+(p.layer==='back'?5000:0),p.area,null);
            if(applyBtn.disabled){applyBtn.disabled=false;status.textContent=hint;}
          }catch(e){
            setPlaying(false);applyBtn.disabled=true;
            status.textContent=`试播失败，请重新打开粒子预览。${e.message}`;
          }
        }
        function tick(now){
          if(!playing||ctl.signal.aborted)return;
          // 高帧率工程按原时间轴采样，自动试播最多每秒合成 30 次；逐帧仍覆盖每一帧。
          const elapsed=Math.max(0,now-origin)/1000;
          const tickIndex=Math.floor(elapsed*Math.min(fps,30));
          if(tickIndex!==lastTick){
            lastTick=tickIndex;
            const n=Math.floor(elapsed*fps)%frames;
            if(n!==frame)draw(n);
          }
          if(playing)raf=requestAnimationFrame(tick);
        }
        function setPlaying(enabled){
          cancelAnimationFrame(raf);playing=enabled;
          play.innerHTML=icon(playing?'pause':'play');
          play.title=playing?'暂停':'播放';play.setAttribute('aria-label',play.title);
          if(playing){lastTick=-1;origin=performance.now()-frame*1000/fps;raf=requestAnimationFrame(tick);}
        }
        function step(n){setPlaying(false);draw((n+frames)%frames);}
        function choose(entry,reset=false){
          if(selected){
            const old=buttons.get(selected.effect.id);
            old.setAttribute('aria-pressed','false');old.tabIndex=-1;
          }
          selected=entry;
          const {effect,specs}=entry;
          const current=buttons.get(effect.id);
          current.setAttribute('aria-pressed','true');current.tabIndex=0;
          q('.pp-heading h3').textContent=effect.name;
          q('.pp-desc').textContent=effect.doc;
          if(!entry.values||reset)entry.values=Object.fromEntries(fields.map(k=>[k,String(specs.get(k).default)]));
          params.innerHTML=fields.map(k=>control(specs.get(k),entry.values[k])).join('');
          draw(frame);
        }
        function filterList(){
          const terms=search.value.trim().toLowerCase().split(/\s+/);
          const hits=[];
          for(const entry of entries){
            const match=(!filter.value||filter.value===entry.family[0])&&terms.every(t=>entry.terms.includes(t));
            buttons.get(entry.effect.id).hidden=!match;
          }
          for(const section of list.querySelectorAll('[data-pp-group]')){
            const visible=section.querySelectorAll('button:not([hidden])');
            section.hidden=!visible.length;
            hits.push(...visible);
          }
          q('.pp-filter output').textContent=`${hits.length} / ${entries.length} 种`;
          q('.pp-list p').hidden=!!hits.length;list.scrollTop=0;
          q('.pp-detail').inert=!hits.length;
          if(!hits.length){setPlaying(false);applyBtn.disabled=true;status.textContent='请清空筛选或换个关键词。';return;}
          if(!selected||buttons.get(selected.effect.id).hidden){
            // 初次打开先展示极光。旧目录和搜索结果仍取首个实际可见项。
            const first=!selected&&hits.find(b=>b.dataset.ppId==='particle.aurora')||hits[0];
            choose(entries.find(e=>e.effect.id===first.dataset.ppId));
          }else if(applyBtn.disabled)draw(frame);
          buttons.get(selected.effect.id).scrollIntoView({block:'nearest'});
        }
        listen(search,'input',filterList);listen(filter,'change',filterList);
        listen(q('#ppClear'),'click',()=>{search.value='';filter.value='';filterList();search.focus();});
        listen(list,'click',e=>{
          const b=e.target.closest('[data-pp-id]');
          if(b)choose(entries.find(i=>i.effect.id===b.dataset.ppId));
        });
        // 只给当前预设一个 Tab 停靠点，避免键盘用户穿过整份目录才能暂停。
        listen(list,'keydown',e=>{
          if(!e.target.matches('[data-pp-id]')||e.altKey||e.metaKey||e.ctrlKey)return;
          const dir={ArrowLeft:-1,ArrowUp:-1,ArrowRight:1,ArrowDown:1}[e.key];
          if(!dir)return;
          e.preventDefault();
          const visible=[...list.querySelectorAll('[data-pp-id]:not([hidden])')];
          const next=visible[(visible.indexOf(e.target)+dir+visible.length)%visible.length];
          next.click();next.focus();
        });
        listen(params,'input',e=>{
          const el=e.target.type==='number'?e.target.previousElementSibling:e.target,key=el.dataset.ppParam;
          if(!key)return;
          if(e.target.type==='number'){
            if(!e.target.value||!e.target.validity.valid)return;
            el.value=e.target.value;
          }else if(el.type==='range')el.nextElementSibling.value=el.value;
          selected.values[key]=el.value;
          draw(frame);
        });
        listen(params,'focusout',e=>{
          if(e.target.type!=='number')return;
          const input=e.target,range=input.previousElementSibling;
          if(input.value&&!input.validity.valid){
            range.value=input.value;
            range.dispatchEvent(new Event('input',{bubbles:true}));
          }
          input.value=range.value;
        });
        for(const b of box.querySelectorAll('[data-pp-bg]'))listen(b,'click',()=>{
          q('.pp-screen').dataset.bg=b.dataset.ppBg;
          for(const el of box.querySelectorAll('[data-pp-bg]'))el.setAttribute('aria-pressed',String(el===b));
        });
        listen(q('#ppReset'),'click',()=>choose(selected,true));
        listen(play,'click',()=>setPlaying(!playing));
        listen(q('#ppPrev'),'click',()=>step(frame-1));listen(q('#ppNext'),'click',()=>step(frame+1));
        listen(seek,'input',()=>step(+seek.value));
        listen(document,'visibilitychange',()=>{if(document.hidden&&playing)setPlaying(false);});
        listen(applyBtn,'click',()=>{
          if(added||applyBtn.disabled)return;
          try{
            apply(selected.effect.id,{...selected.values});added=true;MW.Dialogs.close();
            // 添加会重建整个右栏。旧入口已离开 DOM，不能把撤销快捷键留在关闭的弹窗内。
            applyBtn.blur();document.querySelector('#cmLibrary .cm-particle-open')?.focus({preventScroll:true});
            MW.toast(`已添加「${selected.effect.name}」 · 第 ${at} 帧开始`,'ok',1500);
          }catch(e){status.textContent=e.message;}
        });
        filterList();setPlaying(!applyBtn.disabled&&!matchMedia('(prefers-reduced-motion: reduce)').matches);
        search.focus({preventScroll:true});
      },
    });
  }
  MW.Features.Composer.openParticlePicker=open;
})(window.MW);
