/* 战斗剧本。排演始终操作副本；每次提交完整重放，非法路线、引用和台词不会写回。 */
(function(MW){
  'use strict';
  const {clamp,Dialogs:D,SceneEngine:E}=MW,{BattleDocument:B,BattlePanels:P}=MW.Features.Composer;
  const {btn}=P,neutral=()=>({yaw:0,pitch:0,zoom:1});
  const currentRound=log=>log.moves.at(-1)?.round||1;
  const action=log=>({round:currentRound(log),actor:0,target:0,shot:'push',ms:1800,amount:0,skill:0});
  const seqOrder=(a,b)=>a.name.localeCompare(b.name,'zh-CN',{numeric:true});
  function openBattle({fps,original,board,update,compare,commit}){
    if(document.querySelector('#modalRoot.open #battleEditor'))return;
    const events=new AbortController(),undo=[],redo=[];
    const build=candidate=>B.build(candidate,fps,candidate.moves.length?original:null,board?.id);
    let log=B.editable(board?.extra?.battleLog),revision=build(log);
    const initial=JSON.stringify(log),line=MW.S.selection.line||1;
    let planning=false,demoFrame=0,redrawDemo=null;
    let box,closed=false,busy=false,removeLoad,raf=0,frame=0,resumeFrom=null,drag=null;
    const s={page:board?'play':'home',back:'home',tab:'cast',member:0,skillIndex:0,owner:0,phase:'frames',index:0,
      selected:[...log.lineup],after:line,action:action(log),mode:'',path:[],edit:0,before:0,dirty:false};
    const q=sel=>box.querySelector(sel),plan=()=>revision.plan;
    const tell=(t='',error=false)=>{q('#btStatus').textContent=t;q('#btStatus').classList.toggle('bt-error',error);};
    const stop=()=>{resumeFrom=null;cancelAnimationFrame(raf);raf=0;if(!closed&&box)q('#btPlay').textContent='播放全部';};
    const item=id=>plan().items.find(m=>m.id===id);
    const currentCard=()=>log[s.tab][s.tab==='cast'?s.member:s.skillIndex];
    const held=id=>log.skills.filter(k=>log.cast.find(a=>a.id===id)?.skillIds.includes(k.id));
    const pending=()=>s.dirty||(!s.edit&&(s.path.length||s.mode));
    function reset(){planning=false;Object.assign(s,{action:action(log),mode:'',path:[],edit:0,before:0,dirty:false});}
    function edit(id){
      const row=log.moves.find(m=>m.id===id);if(!row)return;
      reset();s.edit=id;s.action=structuredClone(row);s.mode=row.kind||'attack';s.path=s.action.path||[];
    }
    function guide(){
      if(s.page==='lineup')return {tiles:log.cast.map(a=>[a.x,a.z]),hp:log.cast.map(a=>a.hp),active:log.cast.map((a,i)=>s.selected.includes(a.id)?i:-1).filter(i=>i>=0),actor:-1,target:-1,path:[]};
      if(!planning||s.page!=='play'||!s.action.actor)return null;
      const start=item(s.edit||s.before);
      return {tiles:start?.tiles||plan().tiles,hp:start?.before||plan().hp,active:plan().active,
        actor:log.cast.findIndex(a=>a.id===s.action.actor),target:log.cast.findIndex(a=>a.id===s.action.target),path:s.path};
    }
    function paint(t=frame){
      if(closed)return;
      const {doc,board:stage,plan,time}=revision;
      frame=clamp(Math.round(t),0,Math.max(0,plan.total-1));
      const g=q('#btCanvas').getContext('2d');
      const at=time(frame),pose=E.pose(stage,at);
      g.setTransform(1,0,0,1,0,0);g.fillStyle='#06111e';g.fillRect(0,0,1920,1080);
      g.save();g.translate(pose.x,pose.y);g.rotate(pose.r*Math.PI/180);g.scale((stage.flip?-1:1)*pose.s/100,(stage.flipY?-1:1)*pose.s/100);g.translate(-960-(+stage.extra?.anchor?.x||0),-540-(+stage.extra?.anchor?.y||0));g.globalAlpha=pose.o/100;
      const missing=new Set(),guideState=guide();
      if(guideState){g.setTransform(1,0,0,1,0,0);g.globalAlpha=1;MW.BattleScene.overview(g,log,guideState,drag?.view,missing);}
      else MW.BattleScene.draw(g,stage,at,doc.fps,missing,drag?.view);
      g.restore();
      q('#btMissing').textContent=missing.size?'缺少素材：'+[...missing].join('、'):'';
      const slider=q('#btSeek');slider.max=String(Math.max(0,plan.total-1));slider.value=String(frame);
      q('#btClock').textContent=`${(frame/fps).toFixed(2)} / ${(plan.total/fps).toFixed(2)} 秒`;
      const showing=plan.items.find(m=>frame<m.end);
      for(const el of box.querySelectorAll('[data-bt-row]'))el.classList.toggle('is-playing',showing?.id===+el.dataset.btRow);
    }
    function play(start,end){
      stop();planning=false;if(end<=start)return;
      const since=performance.now();q('#btPlay').textContent='暂停';paint(start);
      function tick(now){
        if(closed)return;
        const at=start+Math.max(0,Math.floor((now-since)*fps/1000));
        if(at>=end){stop();paint(end-1);return;}
        if(at!==frame)paint(at);raf=requestAnimationFrame(tick);
      }
      raf=requestAnimationFrame(tick);
    }

    // Only inspect compiled dialogue rows. Preserve the actual line (including audio)
    // by inserting the composition after it, not copying text into a second bubble.
    function anchors(query=''){
      if(update)return;
      const options=[[line,`当前选中行 · 第 ${line} 行`]],seen=new Set();
      const filter=query.trim().toLowerCase();let found=0;
      for(const seg of MW.S.tl?.segments||[]){
        const d=seg.dialogue,n=seg.line;if(!d?.text||!n||seen.has(n))continue;
        seen.add(n);
        const name=d.speakers?.[0]?.name||'旁白',desc=`第 ${n} 行 · ${name}：${d.text}`;
        if(n===line){options[0][1]=desc.slice(0,80);continue;}
        if(s.after!==n&&(found>=100||filter&&!desc.toLowerCase().includes(filter)))continue;
        options.push([n,desc.slice(0,80)]);found++;
        if(found>=100&&seen.has(s.after))break;
      }
      q('#btAnchor').innerHTML=P.opts(options,s.after);
    }
    function historyList(){
      q('#btUndo').disabled=!undo.length;q('#btRedo').disabled=!redo.length;
      q('#btCount').textContent=`${log.moves.length} 步`;
      q('#btLog').innerHTML=P.history(log,plan(),s);
      q('#btHud').checked=log.hud!==false;
      for(const el of box.querySelectorAll('#btPlay,#btSeek,#btApply,#btPost'))el.disabled=!plan().total;
      q('#btReset').hidden=true;
    }
    function controls(){
      q('#btMap').innerHTML=P.map(log,plan(),s);
      q('#btForm').innerHTML=P.actionForm(log,plan(),s);
      q('#btReset').hidden=true;
    }
    function stopDemo(){cancelAnimationFrame(demoFrame);demoFrame=0;redrawDemo=null;}
    // Preview even an unassigned skill, but never give it to a real actor or change HP.
    function demo(){
      stopDemo();
      const skill=currentCard(),temp=B.blank(),actor=log.cast.find(a=>a.skillIds.includes(skill.id))||log.cast[0];
      for(const [i,a] of [actor,log.cast.find(other=>other!==actor)].entries()){
        Object.assign(temp.cast[i],{name:a.name,src:a.src,skillIds:[skill.id]});
      }
      temp.hud=false;temp.skills=[skill];temp.moves=[{id:1,kind:'attack',actor:1,target:2,round:1,ms:2400,skill:skill.id,shot:'wide',amount:0}];
      const {board,plan}=B.build(temp,fps),el=q('#btDemo'),canvas=el.querySelector('canvas'),slider=el.querySelector('input');
      el.hidden=false;slider.max=String(plan.total-1);q('#btForm').scrollTop=0;
      const g=canvas.getContext('2d');g.setTransform(1/3,0,0,1/3,0,0);
      function draw(n){
        const missing=new Set(),scene=MW.BattleScene.draw(g,board,n,fps,missing);
        slider.value=String(n);el.querySelector('output').textContent=missing.size?'缺少序列图':!scene.active?'准备 / 收招':`${{cast:'释放',flight:'途中',hit:'命中'}[scene.stage]} · 第 ${scene.frame+1} 帧`;
      }
      redrawDemo=()=>draw(+slider.value);
      slider.oninput=()=>{cancelAnimationFrame(demoFrame);demoFrame=0;redrawDemo();};
      const start=performance.now();
      function tick(now){
        const n=Math.max(0,Math.floor((now-start)*fps/1000));
        if(n>=plan.total){demoFrame=0;draw(plan.items[0].hit);return;}
        if(n!==+slider.value)draw(n);demoFrame=requestAnimationFrame(tick);
      }
      draw(0);demoFrame=requestAnimationFrame(tick);
    }
    function cards(){
      stopDemo();
      s.member=Math.min(s.member,log.cast.length-1);s.skillIndex=Math.min(s.skillIndex,log.skills.length-1);
      s.index=Math.min(s.index,Math.max(0,(currentCard()[s.phase]?.length||0)-1));
      q('#btLibrary').innerHTML=P.library(log,s);q('#btForm').innerHTML=P.card(log,s);
      q('.bt-items [aria-pressed=true]')?.scrollIntoView({block:'nearest'});
      q('.bt-strip [aria-pressed=true]')?.scrollIntoView({block:'nearest',inline:'nearest'});
    }
    function render(t=frame){
      stopDemo();stop();const page=s.page,editing=page==='play';
      q('#battleEditor').dataset.page=page;
      q('#modalTitle').textContent={home:'战斗剧本',cards:'角色卡与技能',lineup:'选择上场角色',play:'战棋战斗'}[page];
      q('#btNav').innerHTML=page==='home'?'':btn('home','返回首页','small ghost')+
        (page==='play'?btn('cards','角色与技能')+btn('lineup','上场名单'):page==='cards'?btn('doneCards',s.back==='play'?'返回战斗':'下一步 · 选择上场角色','small primary'):s.back==='play'?btn('resume','返回战斗'):'');
      q('#btToolbar').hidden=page==='home';q('#btCommit').hidden=!editing;q('#btLink').hidden=!editing||update;
      q('#btMap').innerHTML='';q('#btForm').innerHTML='';q('#btLibrary').innerHTML='';
      if(page==='home')q('#btForm').innerHTML=P.home(log);
      else if(page==='lineup')q('#btForm').innerHTML=P.lineup(log,s.selected);
      else if(page==='cards')cards();else controls();
      historyList();paint(t);
    }
    function show(page){
      if(page==='cards'){
        s.back=s.page==='play'||s.page==='lineup'&&s.back==='play'?'play':'home';
        s.tab='cast';s.owner=0;s.member=Math.max(0,log.cast.findIndex(a=>a.id===s.action.actor));
      }
      if(page==='lineup'){
        if(s.page==='play'||s.page==='home')s.back=s.page;
        s.selected=[...log.lineup];
      }
      s.page=page;reset();render();tell();
    }
    // Build first. A failed edit must not change the working copy or consume undo.
    function publish(copy,{partial=false,focus=0,first=0,editing=false}={}){
      const result=build(copy);stop();
      if(JSON.stringify(log)!==JSON.stringify(copy)){
        undo.push(log);if(undo.length>50)undo.shift();redo.length=0;
      }
      log=copy;revision=result;
      if(partial){
        q('#btUndo').disabled=!undo.length;q('#btRedo').disabled=!redo.length;
        if(s.page==='cards'){
          const row=q('.bt-items [aria-pressed=true]'),a=currentCard();
          row.querySelector('b').textContent=a.name;
          if(s.tab==='cast')row.querySelector('small').textContent=`HP ${a.hp}　·　${a.skillIds.length} 个技能`;
        }
        paint();
      }else{
        reset();if(editing)edit(focus);
        render(item(focus)?.hit??Math.max(0,plan().total-1));
        if(focus)q(`[data-bt-row="${focus}"]`)?.scrollIntoView({block:'nearest'});
        if(first)play(item(first).start,item(focus).end);
      }
      tell(revision.regenerate?'':'保留了手调镜头。时长变化后，请复核关键帧和叠加层。');
    }
    function mutate(fn,options){const copy=structuredClone(log);fn(copy);publish(copy,options);}
    function travel(from,to){
      if(!from.length)return;
      const draft=build(from.at(-1));to.push(log);log=from.pop();revision=draft;
      s.selected=[...log.lineup];s.owner=0;s.index=0;reset();render(plan().total-1);tell('已恢复卡片、站位与战斗记录。');
    }
    function changeList(add,withOwner=false){
      const cast=s.tab==='cast',items=log[s.tab],id=B.nextId(items),index=cast?s.member:s.skillIndex;
      const copy=structuredClone(log);
      if(add&&cast){
        const [x,z]=P.allTiles.find(p=>!copy.cast.some(a=>P.tile(a)===p.join()));
        copy.cast.push({id,name:`角色 ${id}`,hp:100,src:'bai-normal',x,z,skillIds:[]});
        if(!log.moves.length)copy.lineup.push(id);
      }else if(add){
        copy.skills.push({id,name:`技能 ${id}`,style:'pulse',frames:[]});
        if(withOwner)copy.cast[s.member].skillIds.push(id);
      }else{
        const [gone]=copy[s.tab].splice(index,1);
        if(cast){
          copy.lineup=copy.lineup.filter(n=>n!==gone.id);
          if(copy.lineup.length<2)copy.lineup.push(copy.cast.find(a=>!copy.lineup.includes(a.id)).id);
        }else for(const a of copy.cast)a.skillIds=a.skillIds.filter(n=>n!==gone.id);
      }
      if(cast)s.member=add?items.length:0;else s.skillIndex=add?items.length:0;
      s.index=0;s.phase='frames';publish(copy);if(add)q('#btName').select();
    }
    function sequence(cmd){
      const {phase,index:i,skillIndex}=s;
      mutate(copy=>{
        const skill=copy.skills[skillIndex],seq=skill[phase];
        if(cmd==='clearFrames')seq.length=0;
        else if(cmd==='dropFrame')seq.splice(i,1);
        else {const j=i+(cmd==='framePrev'?-1:1);[seq[i],seq[j]]=[seq[j],seq[i]];s.index=j;}
        if(!seq.length&&phase==='frames')skill.style='pulse';
      });
    }
    async function importFiles(el){
      const files=[...el.files].sort(seqOrder);if(!files.length)return;
      const cast=s.tab==='cast',phase=s.phase,old=currentCard()[phase]?.length||0;
      if(files.length>(cast?1:60-old)||files.some(f=>!/^image\/(png|jpeg|webp)$/.test(f.type)||f.size>16*1024*1024))throw Error('请选择 PNG、JPEG 或 WebP，每张不超过 16 MB，每段最多 60 帧。');
      const total=log.skills.reduce((n,k)=>n+P.phases.reduce((v,[key])=>v+(k[key]?.length||0),0),0);
      if(!cast&&total+files.length>240)throw Error('全部技能的序列帧加起来不能超过 240 张。');
      if(MW.Atelier.practicing)throw Error('练习副本只用内置图片，请在自己的工程里导入。');
      const paths=[];busy=true;q('#battleEditor').inert=true;
      try{
        for(const file of files){
          if(closed)return;tell(`正在导入 ${paths.length+1} / ${files.length}…`);paths.push(await MW.Casting.store(file));
        }
        if(closed)return;
        mutate(copy=>{
          if(cast)copy.cast[s.member].src=paths[0];
          else {const k=copy.skills[s.skillIndex];(k[phase]??=[]).push(...paths);if(phase==='frames')k.style='frames';s.index=old;}
        });
      }finally{busy=false;if(!closed)q('#battleEditor').inert=false;}
    }
    async function change(el){
      if(el.id==='btAnchor'){s.after=+el.value;return;}
      if(el.id==='btHud'){mutate(copy=>{copy.hud=el.checked;},{partial:true});return;}
      if(el.dataset.btOn){
        s.selected=[...box.querySelectorAll('[data-bt-on]:checked')].map(b=>+b.dataset.btOn);
        const start=q('[data-bt=start]');start.disabled=s.selected.length<2;start.textContent=`进入战斗（${s.selected.length} 人）`;paint();return;
      }
      if(s.page==='play'){
        if(el.id==='btActor'){
          const a=s.action;a.actor=+el.value;
          if(s.mode==='attack'){const list=held(a.actor);if(!list.some(k=>k.id===a.skill))a.skill=list[0]?.id||0;}
          if(s.mode==='interact'&&a.target===a.actor)a.target=log.lineup.find(n=>n!==a.actor);
          if(s.mode==='say')a.target=a.actor;
          controls();
        }else if(el.id==='btTarget'){s.action.target=+el.value;q('#btMap').innerHTML=P.map(log,plan(),s);}
        if(planning)paint();
        return;
      }
      if(s.page!=='cards')return;
      if(el.id==='btFiles')return importFiles(el);
      const {btHeld,btGive}=el.dataset;
      if(!btHeld&&!btGive&&!['btName','btHp','btTile','btPortrait','btStyle'].includes(el.id))return;
      if(!el.checkValidity())throw Error('请检查名称和数值。');
      mutate(copy=>{
        const a=copy.cast[s.member],k=copy.skills[s.skillIndex];
        if(btHeld||btGive){
          const owner=btGive?copy.cast.find(x=>x.id===+btGive):a,id=btHeld?+btHeld:k.id;
          owner.skillIds=el.checked?[...owner.skillIds,id]:owner.skillIds.filter(n=>n!==id);
        }
        if(el.id==='btName')(s.tab==='cast'?a:k).name=el.value.trim();
        if(el.id==='btHp')a.hp=+el.value;
        if(el.id==='btTile')[a.x,a.z]=el.value.split(',').map(Number);
        if(el.id==='btPortrait')a.src=el.value;
        if(el.id==='btStyle'){k.style=el.value;if(k.style!=='frames')k.frames=[];}
      },{partial:!['btPortrait','btStyle'].includes(el.id)});
    }
    function pick(id){
      if(s.mode)return;
      const a=s.action;stop();planning=true;
      if(!a.actor)a.actor=id;
      else if(a.actor===id){if(!s.path.length)a.actor=0;a.target=0;}
      else a.target=a.target===id?0:id;
      controls();paint(plan().total-1);tell();
    }
    function selectMode(kind){
      const a=s.action;s.mode=kind;
      if(kind==='say'){a.target=a.actor;a.ms=2400;a.text='';}
      if(kind==='walk'){a.target=a.actor;a.ms=walkTime();}
      if(kind==='attack'){a.skill=held(a.actor)[0]?.id;a.ms=1800;}
      if(kind==='interact'){a.gesture='nod';a.ms=1200;}
      controls();if(kind==='say')q('#btText').focus();
    }
    const walkTime=()=>clamp(s.path.length*420,600,8000);
    function saveAction(){
      if(!q('#btForm').reportValidity())return;
      const kind=s.mode,a=s.action,actor=a.actor;
      const row={kind,actor,target:a.target,round:+q('#btRound').value,ms:Math.round(+q('#btSeconds').value*1000),shot:q('#btShot').value};
      if(kind==='attack'){
        row.amount=+q('#btDamage').value;row.skill=+q('#btSkill').value;
        if(a.legacy&&!log.skills.find(k=>k.id===row.skill)?.castFrames?.length&&!log.skills.find(k=>k.id===row.skill)?.flightFrames?.length)row.legacy=true;
      }
      if(kind==='say'){row.target=actor;row.text=q('#btText').value.trim();}
      if(kind==='walk'){row.target=actor;row.path=s.path;}
      if(kind==='interact')row.gesture=q('#btGesture').value;
      const walk=s.path.length&&(kind==='attack'||kind==='interact')?{kind:'walk',round:row.round,actor,target:actor,path:s.path,shot:'push',ms:walkTime()}:null;
      const {copy,id,first}=B.record(log,row,{edit:s.edit,before:s.before,walk});
      publish(copy,{focus:id,first,editing:!!s.edit});
    }
    function reorder(cmd){
      const i=log.moves.findIndex(m=>m.id===s.edit);if(i<0)return;
      if(cmd==='delete'){mutate(copy=>copy.moves.splice(i,1));return;}
      if(cmd==='before'){
        const row=log.moves[i];reset();s.before=row.id;s.action.actor=row.actor;s.action.round=row.round;selectMode('say');return;
      }
      const j=i+(cmd==='up'?-1:1);if(log.moves[j]?.round!==log.moves[i].round)return;
      mutate(copy=>{[copy.moves[i],copy.moves[j]]=[copy.moves[j],copy.moves[i]];},{focus:s.edit,editing:true});
    }
    async function finish(post){
      if(!log.moves.length||s.page!=='play')return;
      busy=true;stop();
      try{if(await commit(revision,post,s.after))D.close(true);}finally{busy=false;}
    }
    async function click(e){
      const b=e.target.closest('button');if(!b||b.disabled||closed||busy||b.dataset.close)return;
      const [cmd,value]=(b.dataset.bt||'').split(':'),id=+value;
      if(b.id==='btPlay'){
        if(!raf)return play(resumeFrom??0,plan().total);
        stop();resumeFrom=frame;q('#btPlay').textContent='继续';return;
      }
      if(cmd==='replay'){const m=item(id);play(m.start,m.end);return;}
      if(cmd==='reset'||cmd==='cancelStep'){reset();render(plan().total-1);tell('已取消这次编辑。');return;}
      if(cmd==='demo')return demo();
      if(cmd==='demoClose'){stopDemo();q('#btDemo').hidden=true;return;}
      if(cmd==='viewReset'){mutate(d=>{d.view=neutral();},{partial:true});return;}
      if(cmd==='viewIn'||cmd==='viewOut'){
        mutate(d=>{const v=d.view??=neutral();v.zoom=clamp(Math.round((v.zoom+(cmd==='viewIn'?0.1:-0.1))*10)/10,0.7,1.5);},{partial:true});return;
      }
      if(b.dataset.btCell){
        if(b.dataset.unit){pick(+b.dataset.unit);return;}
        s.path.push(b.dataset.pos.split(',').map(Number));s.dirty=true;s.action.target=s.mode==='walk'?s.action.actor:0;
        stop();planning=true;controls();paint();tell();return;
      }
      if(cmd==='stepBack'||cmd==='emptyPath'){
        if(cmd==='stepBack')s.path.pop();else s.path=[];
        s.dirty=!!s.edit||!!s.path.length;stop();planning=true;controls();paint();return;
      }
      if(cmd==='edit'||cmd==='save'){saveAction();return;}
      if(cmd==='back'){s.mode='';s.dirty=!!s.path.length;if(s.action.actor===s.action.target)s.action.target=0;controls();return;}
      if(cmd==='self'){s.action.target=s.action.actor;selectMode('attack');return;}
      if(['attack','walk','say','interact'].includes(cmd)){selectMode(cmd);return;}
      if(pending()){
        tell('这一步还没记录。请先确认，或点「取消这一步」。',true);q('#btReset').hidden=false;return;
      }
      tell();
      switch(b.id){
        case 'btUndo':return travel(undo,redo);
        case 'btRedo':return travel(redo,undo);
        case 'btApply':return finish(false);
        case 'btPost':return finish(true);
      }
      if(cmd==='row'){edit(id);render(item(id).hit);return;}
      if(cmd==='actor'){pick(id);return;}
      if(cmd==='round'){s.action.round++;controls();return;}
      if(['up','down','before','delete'].includes(cmd))return reorder(cmd);
      if(['home','cards','lineup'].includes(cmd))return show(cmd);
      if(cmd==='resume')return show('play');
      if(cmd==='doneCards')return show(s.back==='play'?'play':'lineup');
      if(cmd==='start'){
        const draft={...log,lineup:[...s.selected]};build(draft);s.page='play';publish(draft);return;
      }
      if(b.dataset.btTab){s.tab=b.dataset.btTab;s.owner=0;s.index=0;s.phase='frames';cards();return;}
      if(cmd==='item'){if(s.tab==='cast')s.member=id;else s.skillIndex=id;s.owner=0;s.phase='frames';s.index=0;cards();return;}
      if(cmd==='newSkill'){s.owner=currentCard().id;s.tab='skills';changeList(true,true);return;}
      if(cmd==='returnRole'){s.tab='cast';s.owner=0;cards();return;}
      if(cmd==='add'||cmd==='remove'){s.owner=0;changeList(cmd==='add');return;}
      if(cmd==='phase'){s.phase=value;s.index=0;cards();return;}
      if(cmd==='frame'){s.index=id;cards();return;}
      if(['framePrev','frameNext','clearFrames','dropFrame'].includes(cmd))sequence(cmd);
    }
    function camera(canvas){
      canvas.onpointerdown=e=>{
        if(s.page!=='play'||e.button!==0||drag||busy)return;
        stop();canvas.setPointerCapture(e.pointerId);
        const view=log.view||neutral();drag={id:e.pointerId,x:e.clientX,y:e.clientY,from:view,view};
      };
      canvas.onpointermove=e=>{
        if(drag?.id!==e.pointerId)return;
        const {x,y,from}=drag,dx=e.clientX-x,dy=e.clientY-y;
        drag.view={...from,yaw:clamp(Math.round(from.yaw+dx*0.32),-180,180),pitch:clamp(Math.round(from.pitch-dy*0.18),-15,35)};
        paint();
      };
      canvas.onpointerup=e=>{
        if(drag?.id!==e.pointerId)return;
        const {from,view}=drag;drag=null;
        if(view.yaw!==from.yaw||view.pitch!==from.pitch)mutate(d=>{d.view=view;},{partial:true});
      };
      canvas.onlostpointercapture=canvas.onpointercancel=e=>{if(drag?.id===e.pointerId){drag=null;paint();}};
    }
    function field(el){
      if(s.page!=='play')return;
      const key={btText:'text',btDamage:'amount',btRound:'round',btShot:'shot',btGesture:'gesture',btSkill:'skill',btSeconds:'ms'}[el.id];
      if(key)s.action[key]=key==='ms'?Math.round(+el.value*1000):['amount','round','skill'].includes(key)?+el.value:el.value;
      s.dirty=true;
      if(s.edit)q('[data-bt=reset]').textContent='放弃修改';
    }
    D.open({title:'战斗剧本',size:'wide bt-dialog',body:`<section id="battleEditor">
      <div id="btToolbar" class="bt-row"><div id="btNav" class="bt-row"></div><button type="button" id="btUndo" class="btn small ghost">撤销</button><button type="button" id="btRedo" class="btn small ghost">重做</button></div>
      <div id="btWorkspace">
        <section id="btHistory"><div class="bt-row"><b>战斗记录</b><small id="btCount"></small></div><div id="btLog" aria-label="按顺序播放的战斗记录"></div></section>
        <section id="btLibrary" aria-label="卡片列表"></section>
        <section class="bt-preview"><div class="bt-row bt-lens"><b>透视镜头</b><label><input type="checkbox" id="btHud"> 血条与回合</label></div>
          <canvas width="1920" height="1080" id="btCanvas" aria-label="战棋立绘透视预览，拖动调整整段镜头角度"></canvas>
          <div class="bt-row bt-lens"><small>拖动画面旋转镜头</small>${btn('viewOut','缩小')}${btn('viewIn','放大')}${btn('viewReset','复位','small ghost')}</div>
          <div class="bt-play"><button type="button" class="btn small" id="btPlay">播放全部</button><input id="btSeek" aria-label="跳到战斗帧" type="range" min="0" value="0"><output id="btClock"></output></div>
        </section>
        <aside id="btDrawer"><section id="btMap"></section><form id="btForm"></form></aside>
      </div>
      <div class="bt-notice"><button type="button" id="btReset" data-bt="cancelStep" class="btn small ghost" hidden>取消这一步</button><span role="status" id="btStatus"></span><span role="status" id="btMissing"></span></div>
      </section>`,footer:`<button class="btn ghost" data-close="1">取消</button>
        <div id="btLink"><label for="btAnchor">转专业时接在</label><input type="search" class="input" id="btFilter" placeholder="搜对白或行号" aria-label="搜索原剧本对白或行号"><select id="btAnchor" class="select" aria-label="接在这句对白后"></select><span>之后</span></div>
        <div class="right" id="btCommit"><button class="btn" id="btApply">放到演出台</button><button class="btn primary" id="btPost">${update?'更新并回专业模式':'转到专业模式'}</button></div>`,
      mount(host){
        box=host;const opts={signal:events.signal};
        host.addEventListener('click',e=>click(e).catch(err=>{if(!closed)tell(err.message,true);}),opts);
        host.addEventListener('change',e=>{if(!busy&&!closed)change(e.target).catch(err=>{if(!closed){tell(err.message,true);if(s.page==='cards')cards();}});},opts);
        q('#btForm').oninput=e=>field(e.target);q('#btForm').onsubmit=e=>e.preventDefault();
        q('#btSeek').oninput=e=>{stop();planning=false;paint(+e.target.value);resumeFrom=frame;q('#btPlay').textContent='从这里播放';};
        q('#btFilter').oninput=e=>anchors(e.target.value);anchors();camera(q('#btCanvas'));
        removeLoad=MW.on('asset-loaded',()=>{if(!closed&&!raf)paint();if(!closed&&!demoFrame)redrawDemo?.();});render(plan().total-1);
      },
      beforeClose(){if(busy)return false;stop();return !pending()&&JSON.stringify(log)===initial||compare('放弃这次战斗修改？','卡片和行动尚未放到演出台。原剧本不会改变，导入的图片仍在素材库。','放弃修改');},
      onClose(){closed=true;events.abort();stop();stopDemo();removeLoad?.();}
    });
  }
  MW.Features.Composer.openBattle=openBattle;
})(window.MW);
