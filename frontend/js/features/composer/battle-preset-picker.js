/* Temporary skill stage. Only the final confirmation enters project history. */
(function(MW){
  'use strict';
  const {esc,BattlePresets:presets}=MW;
  const B=MW.Features.Composer.BattleDocument;
  const clamp=(v,lo,hi)=>Math.max(lo,Math.min(hi,v));
  const lens={wide:'全景',push:'推进',orbit:'环绕'};
  function open({log,fps,edit=0,owner=0,apply}){
    const base=log.skills.find(k=>k.id===edit),catalog=MW.Rules.battlePresets();
    if(!catalog.length)throw Error('请用同一版本的程序和规则包打开技能预设。');
    const existing=presets.get(base?.preset);
    let selected=existing||catalog[0];
    const chosen=new Set(edit?log.cast.filter(a=>a.skillIds.includes(edit)).map(a=>a.id):[owner||log.cast[0].id]);
    const controls=[['fxScale','大小',50,180,100],['fxX','水平',-100,100,0],['fxY','垂直',-100,100,0]];
    const fx=Object.fromEntries(controls.map(([id,,,,fallback])=>[id,base?.[id]??fallback]));
    let dispose=()=>{},alive=true;
    const alert=edit?'保留原技能的分配、音效和已录行动。':'勾选角色后，新增的技能会直接加入他们的技能表。';
    MW.Dialogs.open({
      title:edit?'调整技能特效':'技能预设',size:'wide bt-presets-modal',noPad:true,
      body:`<section id="btPresets">
        <div class="bp-rail"><div class="bp-tools" role="group" aria-label="筛选技能">
          <button type="button" data-group="all" aria-pressed="true">全部 ${catalog.length}</button>
          <button type="button" data-group="attack" aria-pressed="false">攻击</button>
          <button type="button" data-group="support" aria-pressed="false">辅助</button>
        </div><div class="bp-list" aria-label="预设列表">
          ${catalog.map(k=>`<button type="button" data-preset="${k.id}" data-kind="${k.amount>0?'attack':'support'}" aria-pressed="false">
            ${presets.icon(k.id)}<span><b>${esc(k.name)}</b><small>${presets.info(k.id).kind} · ${(k.ms/1000).toFixed(1)} 秒</small></span></button>`).join('')}
        </div></div>
        <div class="bp-stage">
          <div class="bp-heading"><h3></h3><span class="bp-amount"></span><span class="bp-timing"></span></div>
          <p class="bp-description"></p>
          <div class="bp-screen"><canvas width="960" height="540" aria-label="技能预览，拖动调整命中位置"></canvas>
            <i class="bp-cross" aria-hidden="true"></i><span class="bp-phase"></span></div>
          <div class="bp-player">
            <button class="btn small" type="button" id="bpPlay">试播</button>
            <input type="range" id="bpSeek" aria-label="技能试播帧" min="0" step="1" value="0">
            <output id="bpTime"></output>
            <button class="btn small ghost" type="button" id="bpHit">看命中</button>
          </div>
          <div class="bp-adjust"><span>拖动画面可调整命中位置</span><button class="btn small ghost" type="button" id="bpReset">恢复默认</button></div>
          <div class="bp-offsets">${controls.map(([id,label,min,max])=>`<label>${label}<input aria-label="${label}" type="range" min="${min}" max="${max}" step="1" data-fx="${id}"><output></output></label>`).join('')}</div>
          <fieldset class="bp-owners"><legend>${edit?'持有角色':'分配给角色'}</legend>
            ${log.cast.map(a=>`<label><input type="checkbox" data-role="${a.id}" ${chosen.has(a.id)?'checked':''} ${edit?'disabled':''}><span>${esc(a.name)}</span></label>`).join('')}
          </fieldset>
        </div>
      </section>`,
      footer:`<span class="tiny" id="bpStatus" role="status">${alert}</span><div class="right"><button type="button" class="btn ghost" data-close="1">取消</button><button id="bpApply" type="button" class="btn primary">${edit?'应用到技能卡':'添加技能卡'}</button></div>`,
      onClose(){alive=false;dispose();},
      mount(box){
        const q=sel=>box.querySelector(sel),buttons=[...box.querySelectorAll('[data-preset]')];
        const screen=q('.bp-screen'),canvas=q('.bp-screen canvas'),ctx=canvas.getContext('2d');
        const play=q('#bpPlay'),seek=q('#bpSeek'),status=q('#bpStatus'),cross=q('.bp-cross');
        const ctl=new AbortController(),{signal}=ctl,player=MW.BattleSound.player();
        let revision,skill,scene,frame=0,raf=0,playing=false,hitting=0,drag=null,redraw=0;
        function stop(){
          cancelAnimationFrame(raf);raf=0;playing=false;player.stop();
          play.textContent='试播';screen.removeAttribute('data-running');
        }
        function draw(n){
          if(!alive||!revision)return;
          const {board,plan}=revision;
          frame=clamp(Math.round(n),0,plan.total-1);
          const missing=new Set();
          ctx.setTransform(0.5,0,0,0.5,0,0);
          ctx.clearRect(0,0,1920,1080);
          scene=MW.BattleScene.draw(ctx,board,frame,fps,missing);
          seek.value=frame;
          q('#bpTime').textContent=(frame/fps).toFixed(2)+' 秒';
          q('.bp-phase').textContent=missing.size?'素材加载中':({cast:'释放',flight:'途中',hit:'命中'})[scene.stage]||'收招';
          const a=MW.BattleFX.anchor(scene);
          cross.style.left=a.x/19.2+'%';cross.style.top=a.y/10.8+'%';
          cross.hidden=playing||scene.stage!=='hit';
        }
        function displayValues(){
          for(const [id] of controls){
            const input=q(`[data-fx="${id}"]`);input.value=fx[id];
            input.nextElementSibling.textContent=(id!=='fxScale'&&fx[id]>0?'+':'')+fx[id]+'%';
          }
        }
        function showHit(){
          stop();draw(hitting);
        }
        function update(){
          stop();
          const info=presets.info(selected.id);
          for(const b of buttons)b.setAttribute('aria-pressed',String(b.dataset.preset===selected.id));
          q('.bp-heading h3').textContent=selected.name;
          q('.bp-description').textContent=info.description;
          q('.bp-amount').textContent=presets.impact(selected);
          q('.bp-timing').textContent=`${(selected.ms/1000).toFixed(1)} 秒 · ${lens[selected.shot]}`;
          skill={...base,id:base?.id||1,frames:[],name:selected.name,preset:selected.id,style:selected.style,...fx};
          revision=B.audition(log,skill,fps,{...selected,actorId:[...chosen][0]});
          const {plan}=revision;
          seek.max=plan.total-1;
          hitting=plan.items[0].hit+Math.round((plan.total-1-plan.items[0].hit)*0.19);
          displayValues();draw(hitting);
          status.textContent=edit?alert:log.skills.length>=16?'已达 16 张技能卡上限，仍可试播。':chosen.size?alert:'暂不分配，可稍后在技能卡中勾选角色。';
          q('#bpApply').disabled=!edit&&log.skills.length>=16;
        }
        function run(start=0){
          stop();playing=true;play.textContent='暂停';
          screen.dataset.running='1';
          const clock=performance.now(),{plan}=revision;
          function tick(now){
            if(!alive||!playing)return;
            const n=start+Math.floor((now-clock)*fps/1000);
            if(n>=plan.total){showHit();return;}
            if(n!==frame)draw(n);
            player.sync(plan,n);raf=requestAnimationFrame(tick);
          }
          draw(start);tick(clock);
        }
        function adjust(){
          stop();Object.assign(skill,fx);displayValues();draw(hitting);
        }
        play.onclick=()=>playing?stop():run(frame===hitting||frame>=+seek.max?0:frame);
        q('#bpHit').onclick=showHit;
        seek.oninput=()=>{stop();draw(+seek.value);};
        q('#bpReset').onclick=()=>{Object.assign(fx,{fxScale:100,fxX:0,fxY:0});adjust();};
        for(const [id] of controls){
          const input=q(`[data-fx="${id}"]`);
          input.oninput=()=>{fx[id]=+input.value;adjust();};
        }
        for(const b of buttons)b.onclick=()=>{
          selected=presets.get(b.dataset.preset);update();run();
        };
        for(const b of box.querySelectorAll('[data-group]'))b.onclick=()=>{
          for(const tab of box.querySelectorAll('[data-group]'))tab.setAttribute('aria-pressed',String(tab===b));
          for(const card of buttons)card.hidden=b.dataset.group!=='all'&&card.dataset.kind!==b.dataset.group;
          if(buttons.find(card=>card.dataset.preset===selected.id).hidden){
            selected=presets.get(buttons.find(card=>!card.hidden).dataset.preset);update();
          }
          q('.bp-list').scrollTop=0;
        };
        for(const input of box.querySelectorAll('[data-role]'))input.onchange=()=>{
          if(input.checked)chosen.add(+input.dataset.role);else chosen.delete(+input.dataset.role);
          update();
        };
        function place(e){
          if(drag!==e.pointerId)return;
          const r=canvas.getBoundingClientRect(),a=MW.BattleFX.anchor(scene);
          const x=(e.clientX-r.left)*1920/r.width,y=(e.clientY-r.top)*1080/r.height;
          fx.fxX=clamp(Math.round(fx.fxX+(x-a.x)*100/a.height),-100,100);
          fx.fxY=clamp(Math.round(fx.fxY+(y-a.y)*100/a.height),-100,100);
          adjust();
        }
        canvas.onpointerdown=e=>{
          if(e.button!==0||drag!==null)return;
          e.preventDefault();canvas.setPointerCapture(e.pointerId);drag=e.pointerId;showHit();place(e);
        };
        canvas.onpointermove=place;
        canvas.onlostpointercapture=()=>{drag=null;};
        q('#bpApply').onclick=()=>{
          try{
            stop();apply({id:selected.id,edit,owners:[...chosen],...fx});MW.Dialogs.close();
          }catch(err){status.textContent=err.message;}
        };
        const remove=MW.on('asset-loaded',()=>{
          if(!playing&&!redraw)redraw=requestAnimationFrame(()=>{redraw=0;if(!playing)draw(frame);});
        });
        document.addEventListener('visibilitychange',()=>{if(document.hidden)stop();},{signal});
        dispose=()=>{stop();cancelAnimationFrame(redraw);remove();ctl.abort();};
        update();
        q('[data-preset][aria-pressed=true]').scrollIntoView({block:'nearest'});
      }
    });
    return ()=>{if(alive)MW.Dialogs.close();};
  }
  MW.Features.Composer.BattlePresetPicker={open};
})(window.MW);
