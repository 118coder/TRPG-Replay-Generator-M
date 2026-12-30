/* 画面外观是战斗模式里的编辑页；预览走同一张棋盘，例句永远不进战斗日志。 */
(function(MW){
  'use strict';
  const {esc,BattleAppearance:A,BattleScene:Scene,BattleScenery:Scenery}=MW,{BattlePanels:P,BattleTools}=MW.Features.Composer;
  const tabs=[['background','远景背景'],['dialogue','对白与回合'],['bars','全场血槽']];
  const btn=(cmd,title,style='')=>`<button type="button" class="btn small ${style}" data-tool="${cmd}">${title}</button>`;
  const select=(key,title,items,value)=>`<label>${title}<select class="select" data-look="${key}">${P.opts(items,value)}</select></label>`;
  const toggle=(key,title,v)=>`<label class="bt-toggle"><input type="checkbox" data-look="${key}" ${v?'checked':''}>${title}</label>`;
  const range=(key,title,value,min,max,unit='%')=>`<label class="bt-slide"><span>${title}</span><input type="range" data-look="${key}" min="${min}" max="${max}" value="${Number(value)}" data-suffix="${unit}"><output>${Number(value)}${unit}</output></label>`;
  const swatch=(key,title,value)=>`<label class="bt-color"><input type="color" data-look="${key}" value="${value}">${title}</label>`;
  const powers=[25,50,75,100],previewRate=30,previewLength=previewRate*10;
  function media(key,title,items,value,empty){
    const list=[['',empty],...items.map(m=>[m.name,m.name])];
    if(value&&!list.some(([k])=>k===value))list.push([value,'找不到 · '+value]);
    return select(key,title,list,value||'');
  }
  function appearance(root,log,finish,cancel,fps,initial){
    const draft=structuredClone(log),style=draft.appearance??={},plan=Scene.compile(log,fps);
    const q=s=>root.querySelector(s),events=new AbortController();
    const before=JSON.stringify(draft),last=log.moves.findLastIndex(m=>m.kind==='say');
    let page=initial.page,actor=initial.actor??-1,busy=false,closed=false,library=A.library();
    // Only the chosen effect and strength enter the appearance draft. The
    // sample clock is local to this tool and never seeks the battle itself.
    let sampleFrame=36,animation=0,started=0,startFrame=0;
    const owner=()=>draft.cast[actor];
    const dirty=()=>JSON.stringify(draft)!==before;
    root.innerHTML=`<header class="bt-row"><b>界面控件与外观</b>${btn('cancel','取消','ghost')}${btn('apply','应用外观','primary')}</header>
      <div class="bt-tool-body bt-appearance"><nav aria-label="外观分类"><div class="bt-project"><strong>${esc(MW.S.doc.meta?.name||'当前工程')}</strong></div>
        <div class="bt-band">界面控件</div><div id="btWidgetList"></div>
        <div class="bt-band">画面外观</div>${tabs.map(([id,title])=>`<button type="button" data-look-tab="${id}">${title}</button>`).join('')}
        <div class="bt-band">按角色设置血槽</div><div id="btBarOwners"></div></nav>
      <section><div class="bt-row"><b>画面预览</b><label class="bt-toggle"><input type="checkbox" id="btLookOverlay">${last<0?'预览示例对白':'预览最近对白'}</label></div>
        <canvas id="btLookCanvas" width="1920" height="1080" aria-label="战斗外观预览"></canvas>
        <div id="btAtmospherePreview" role="group" aria-label="氛围试播" hidden>
          <button id="btAtmospherePlay" type="button" class="btn small" aria-controls="btLookCanvas" aria-pressed="false">播放氛围</button>
          <input id="btAtmosphereSeek" type="range" aria-label="氛围预览进度" aria-controls="btLookCanvas" min="0" max="${previewLength-1}" step="1" value="${sampleFrame}">
          <span id="btAtmosphereClock"></span>
        </div>
        <div class="bt-row"><small id="btLookHint"></small></div></section>
      <aside id="btLookForm"></aside></div><footer class="bt-tool-status" role="status"></footer>`;
    const form=q('#btLookForm'),canvas=q('#btLookCanvas'),status=q('footer');
    const player=q('#btAtmospherePreview'),playButton=q('#btAtmospherePlay');
    const seek=q('#btAtmosphereSeek'),time=q('#btAtmosphereClock');
    const activeEffect=()=>Scenery.atmospheres?.find(v=>v.id===style.atmosphere);
    function clock(){
      const text=(sampleFrame/previewRate).toFixed(2)+' 秒';
      seek.value=sampleFrame;seek.setAttribute('aria-valuetext',text);time.textContent=text;
    }
    function pause(){
      if(!animation)return;
      cancelAnimationFrame(animation);animation=0;
      playButton.setAttribute('aria-pressed','false');playButton.textContent='播放氛围';
    }
    function tick(now){
      if(!animation||closed||busy||player.hidden||document.hidden||!root.isConnected)return pause();
      const elapsed=Math.floor(Math.max(0,now-started)*previewRate/1000);
      const next=(startFrame+elapsed)%previewLength;
      if(next!==sampleFrame){sampleFrame=next;clock();preview(true);}
      animation=requestAnimationFrame(tick);
    }
    function play(){
      if(animation)return pause();
      if(busy||closed||player.hidden||document.hidden)return;
      started=performance.now();startFrame=sampleFrame;
      playButton.setAttribute('aria-pressed','true');playButton.textContent='暂停氛围';
      animation=requestAnimationFrame(tick);
    }
    function syncAtmosphere(){
      const visible=page==='background'&&!!activeEffect();
      player.hidden=!visible;
      if(!visible)pause();else clock();
      const group=q('.bt-atmosphere-power');
      if(!group)return;
      group.hidden=!visible;
      const power=powers.includes(style.atmospherePower)?style.atmospherePower:75;
      for(const b of group.querySelectorAll('button')){
        b.setAttribute('aria-pressed',String(+b.dataset.atmospherePower===power));
      }
    }
    function atmosphere(){
      const items=[['','关闭'],...(Scenery.atmospheres||[]).map(({id,name})=>[id,name])];
      if(style.atmosphere&&!activeEffect())items.push([style.atmosphere,'当前版本不支持此效果']);
      const buttons=powers.map(n=>`<button type="button" data-atmosphere-power="${n}">${n}%</button>`).join('');
      return `<div class="bt-atmosphere">${select('atmosphere','战场氛围',items,style.atmosphere||'')}
        <div class="bt-atmosphere-power" role="group" aria-label="氛围强度" hidden><span>强度</span>${buttons}</div></div>`;
    }
    const message=(v='',error=false)=>{status.textContent=v;status.classList.toggle('bt-error',error);};
    const widgets=MW.Features.Composer.BattleWidgetEditor.create({root,canvas,form,draft,initial,render,preview,signal:events.signal});
    function preview(ticking=false){
      if(closed)return;
      if(page==='widgets'){
        const missing=widgets.draw();
        q('#btLookHint').textContent='勾选或点名称添加控件。直接拖动画面中的控件，也能填坐标。';
        message(missing.size?'缺少素材：'+[...missing].join('、')+'。已回退到默认画面。':'',!!missing.size);return;
      }
      const missing=new Set(),g=canvas.getContext('2d'),bench=page==='bars'&&actor>=0&&!plan.active.includes(actor);
      const active=bench?[...plan.active,actor]:plan.active;
      const guide={tiles:bench?draft.cast.map(a=>[a.x,a.z]):plan.tiles,active,hp:plan.hp,actor:-1,target:-1,path:[]};
      g.clearRect(0,0,1920,1080);Scene.overview(g,draft,guide,draft.view,missing,undefined,sampleFrame);
      const index=last<0?0:last,entry=plan.items[last]||{actor:active[0],target:active[0],round:1};
      const move=draft.moves[last]||{kind:'say',text:'轮到我了！'};
      if(q('#btLookOverlay').checked)Scene.overlay(g,draft,{entry,move,index,hp:guide.hp},missing);
      if(ticking===true)return;
      const hint=activeEffect()?
        (draft.map?.src?'已保留自定义地图。':'换远景会保留氛围。')+'试播每 10 秒循环一次，不影响剧本时长。':
        draft.map?.src?'已保留自定义地图。这里仅切换远景。':'选择内置场景可同时换远景和棋盘。自定义地面请到「地图与网格」。';
      q('#btLookHint').textContent=bench?'这位角色在候场，暂按起始站位预览。':page==='background'?hint:page==='bars'?'角色血量随行动变化，样式不会改变伤害。':'对白框只在角色说话时出现，回合提示单独控制。';
      message(missing.size?'缺少素材：'+[...missing].join('、')+'。暂用默认画面，请检查媒体库。':'',!!missing.size);
    }
    function background(){
      const src=style.local?draft.backdrop:'',active=!!(src||style.background);
      const theme=Scenery.resolve(style),adjustable=!theme&&active&&!A.builtin(A.backgroundKey(style,src));
      const tiles=Scenery.catalog.map(({id,name})=>
        `<button type="button" data-scenery="${id}" aria-pressed="${theme?.id===id}"><canvas width="320" height="180" aria-hidden="true"></canvas><span>${esc(name)}</span></button>`).join('');
      const restore=theme&&active?btn('restoreScene','返回原远景','ghost'):theme||active?btn('moon','恢复默认月夜','ghost'):'';
      return `<b class="bt-section">内置场景</b><div class="bt-scenery" role="group" aria-label="内置场景">${tiles}</div>${restore}${atmosphere()}
        <b class="bt-section">自定义远景</b>${media('background','从媒体库选择',library.backgrounds,theme?'':style.background,theme?'选择其他背景':src?'已导入本地图片':'默认月夜')}
        <label class="bt-import">${src?'替换':'导入'}本地图片<input id="btBackgroundFile" type="file" accept="image/png,image/jpeg,image/webp"></label>
        <small>PNG、JPEG 或 WebP，原图不超过 16 MB，转换为 PNG 后不超过 4 MB。${src?'图片已存到本地素材库。':''}</small>
        ${adjustable?select('fit','画面适配',[['cover','等比铺满'],['contain','完整显示']],style.fit||'cover')+
          range('zoom','缩放',style.zoom??100,100,250)+range('x','水平取景',style.x??0,-100,100)+range('y','垂直取景',style.y??0,-100,100)+
          `<small>有裁切时可移动取景位置。</small>${btn('center','重置取景')}`:''}`;
    }
    function dialogue(){
      const bubbles=library.bubbles,visible=style.round??draft.hud??true;
      return `<b class="bt-section">角色对白</b>${toggle('dialogue','显示对白框',style.dialogue!==false)}
        ${media('bubble','对白框 · 媒体库气泡',bubbles,style.bubble,'战斗默认')}
        <small>直接沿用气泡的底图、位置和字体。要改这些参数，请到普通模式的「媒体库 → 气泡」。</small>
        <b class="bt-section">回合提示</b>${toggle('round','显示回合和行动',visible)}
        ${media('roundBubble','提示框 · 媒体库气泡',bubbles,style.roundBubble,'战斗默认')}
        <small>选择提示框会替代「回合数」控件。建议选靠上的气泡，避免挡住对白。</small>
        ${bubbles.length?'':'<small>本工程还没有气泡、气球或动态气泡。添加后再回来选择。</small>'}`;
    }
    function bars(){
      const a=owner(),v=A.barStyle(draft,a),auto=Scene.color(Math.max(0,actor));
      const display=a?toggle('visible','显示这个角色的血槽',a.bar?.visible!==false):toggle('hud','全场显示血槽',draft.hud!==false);
      return `<b class="bt-section">${a?esc(a.name)+' · 角色血槽':'全场血槽'}</b>${display}
        ${a?`<small>${draft.hud===false?'全场血槽已关闭，请先去左边「全场血槽」打开。':'这里的修改只影响这个角色。'}</small>`:'<small>统一设置所有角色。左边点角色名，可以单独改。</small>'}
        ${select('type','样式',[['classic','经典底板'],['slim','简洁细条'],['segments','十格血槽']],v.type)}
        ${select('position','位置',[['feet','角色脚下'],['head','角色头顶']],v.position)}
        ${range('width','宽度',v.width,140,340,'')}${range('height','厚度',v.height,4,24,'')}
        <div class="bt-config">${toggle('name','显示姓名',v.name)}${toggle('value','显示血量',v.value)}</div>
        <b class="bt-section">配色</b>${toggle('auto','使用角色颜色',!v.fill)}
        <div class="bt-swatches">${swatch('fill','血量',v.fill||auto)}${swatch('track','空槽',v.track)}${v.type==='slim'?'':swatch('panel','底板',v.panel)}</div>
        ${btn('resetBar',a?'恢复跟随全场':'恢复默认样式','ghost')}`;
    }
    function owners(){
      q('#btBarOwners').innerHTML=draft.cast.map(({name,bar},i)=>
        `<button type="button" data-owner="${i}" aria-pressed="${page==='bars'&&actor===i}"><span>${esc(name)}</span><small>${bar?.visible===false?'已隐藏':bar?'已设置':'跟随全场'}</small></button>`).join('');
    }
    function render(){
      for(const b of root.querySelectorAll('[data-look-tab]'))b.setAttribute('aria-pressed',String(page===b.dataset.lookTab&&actor<0));
      widgets.list(page==='widgets');q('#btLookOverlay').parentElement.hidden=page==='widgets';
      owners();form.innerHTML=page==='widgets'?widgets.panel():page==='background'?background():page==='bars'?bars():dialogue();form.scrollTop=0;
      for(const tile of form.querySelectorAll('[data-scenery]'))Scenery.thumb(tile.querySelector('canvas'),tile.dataset.scenery);
      syncAtmosphere();
      preview();
    }
    function align(){for(const key of ['zoom','x','y','fit'])delete style[key];}
    function pickBackground(name,src){
      delete draft.backdrop;delete style.local;delete style.background;delete style.scenery;align();
      if(src){draft.backdrop=src;style.local=true;}else if(name)style.background=name;
      render();
    }
    function edit(el){
      const k=el.dataset.look;if(!k||busy)return;
      const value=el.type==='checkbox'?el.checked:el.type==='range'?el.valueAsNumber:el.value;
      if(el.type==='range')el.nextElementSibling.textContent=value+el.dataset.suffix;
      if(k==='background')return pickBackground(value);
      if(k==='atmosphere'){
        if(!value){delete style.atmosphere;delete style.atmospherePower;}
        else style.atmosphere=value;
        if(!animation)sampleFrame=36;
        syncAtmosphere();preview();return;
      }
      if(k==='roundBubble'&&style.widgets?.round)style.widgets.round.enabled=false;
      if(k==='hud'){style.round??=draft.hud??true;draft.hud=value;}
      else if(page==='bars'){
        const target=owner()||style,bar=target.bar??=A.barStyle(draft,owner());
        if(k==='auto')bar.fill=value?'':Scene.color(Math.max(0,actor));else bar[k]=value;
        if(k==='fill')q('[data-look=auto]').checked=false;
        if(['type','auto'].includes(k)){
          const top=form.scrollTop;render();form.scrollTop=top;q(`[data-look="${k}"]`).focus({preventScroll:true});return;
        }
        owners();
      }else if(value==='')delete style[k];else style[k]=value;
      if(k==='round'||k==='roundBubble')widgets.list(false);
      preview();
    }
    async function upload(input){
      const file=input.files[0];input.value='';if(!file||busy)return;
      const ownerDoc=MW.S.doc,isWidget=input.id==='btWidgetFile';
      pause();busy=true;root.inert=true;message('正在导入图片…');
      try{
        const src=await BattleTools.storeImage(file);if(closed||ownerDoc!==MW.S.doc)return;
        if(isWidget){widgets.useImage(src);library=A.library();}else pickBackground('',src);
      }
      catch(e){if(!closed)message(e.message,true);}
      finally{busy=false;if(!closed)root.inert=false;}
    }
    const opts={signal:events.signal};
    document.addEventListener('visibilitychange',()=>{if(document.hidden)pause();},opts);
    seek.addEventListener('pointerdown',pause,opts);
    seek.addEventListener('input',()=>{pause();sampleFrame=seek.valueAsNumber;clock();preview();},opts);
    function chooseWidget(key,enabled){page='widgets';actor=-1;widgets.select(key,enabled);}
    q('#btWidgetList').addEventListener('change',e=>{if(!busy)chooseWidget(e.target.dataset.widgetOn,e.target.checked);},opts);
    form.addEventListener('input',e=>{
      if(e.target.dataset.widgetField)return widgets.change(e.target,false);
      if(['range','color'].includes(e.target.type))edit(e.target);
    },opts);
    form.addEventListener('change',e=>{
      if(e.target.id==='btBackgroundFile'||e.target.id==='btWidgetFile')return upload(e.target);
      if(e.target.dataset.widgetField)return widgets.change(e.target,true);
      if(!['range','color'].includes(e.target.type))edit(e.target);
    },opts);
    root.addEventListener('click',e=>{
      const b=e.target.closest('button');if(!b||busy)return;
      const {lookTab,tool,owner:id}=b.dataset;
      if(b===playButton)return play();
      if(b.dataset.atmospherePower){
        const value=+b.dataset.atmospherePower;
        if(activeEffect()&&powers.includes(value)&&value!==(style.atmospherePower??75)){
          style.atmospherePower=value;syncAtmosphere();preview();
        }
        return;
      }
      // Preserve the user's existing local image and crop while the built-in
      // scene is active. Only an explicit media change replaces those fields.
      if(b.dataset.scenery){
        style.scenery=b.dataset.scenery;render();
        form.querySelector('[data-scenery][aria-pressed=true]').focus({preventScroll:true});return;
      }
      if(tool==='restoreScene'){delete style.scenery;render();return;}
      if(b.dataset.widget)return chooseWidget(b.dataset.widget);
      if(b.hasAttribute('data-widget-reset'))return widgets.reset();
      if(lookTab||id!=null){
        const next=lookTab||'bars';
        if(next!==page)q('#btLookOverlay').checked=next!=='bars';
        page=next;actor=id==null?-1:+id;render();return;
      }
      if(tool==='cancel'){pause();return cancel();}
      if(tool==='apply'){try{finish(dirty()?draft:log);}catch(err){message(err.message,true);}return;}
      if(tool==='moon')return pickBackground('');
      if(tool==='center')align();
      if(tool==='resetBar')delete (owner()||style).bar;
      render();
    },opts);
    q('#btLookOverlay').checked=page!=='bars';
    q('#btLookOverlay').addEventListener('change',preview,opts);
    render();
    return {get dirty(){return busy||dirty();},get busy(){return busy;},play,hide(){pause();widgets.stop();},redraw(){
      const current=A.library();if(current!==library){library=current;render();}else preview();
    },dispose(){pause();closed=true;events.abort();root.inert=false;}};
  }
  BattleTools.appearance=appearance;
})(window.MW);
