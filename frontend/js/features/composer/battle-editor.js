/* 战斗剧本。排演始终操作副本；每次提交完整重放，非法路线、引用和台词不会写回。 */
(function(MW){
  'use strict';
  const {clamp}=MW,{BattleDocument:B,BattlePanels:P,BattleDeployment:D,BattleRehearsal:R}=MW.Features.Composer;
  const {icon,bind,bindBoard}=MW.Features.Composer.BattleWorkbench;
  const {btn}=P,neutral=()=>({yaw:0,pitch:0,zoom:1});
  const action=log=>({round:B.currentRound(log),actor:0,target:0,shot:'push',ms:1800,amount:0,skill:0});
  function createSession({fps,original,board,update,compare,commit,matches},onCommitted,recovered=null){
    const events=new AbortController(),undo=[],redo=[];
    const build=candidate=>B.build(candidate,fps,candidate.moves.length?original:null,board?.id);
    let log=recovered?.log||(board?B.editable(board.extra.battleLog,board.src):B.blank(B.projectCards())),revision=build(log);
    const initial=JSON.stringify(log),box=document.createElement('section');
    box.id='battleEditor';
    let line=MW.S.selection.line||1,script=MW.S.doc.rgl,anchor=MW.lineRef(line);
    let planning=false,motion=null,typingCard=false;
    let tool=null,closed=false,busy=false,removeLoad,raf=0,frame=0,resumeFrom=null,resumeTo=null,drag=null;
    let trial=null,forecastFrame=0;
    const manual=new Set();
    const retrace=[];
    const s={page:board?'play':'home',back:'home',tab:'cast',find:'',drawer:false,member:0,skillIndex:0,owner:0,phase:'frames',index:0,
      setup:board?null:{pieces:new Map(),locked:false},placeId:0,after:line,action:action(log),mode:'',path:[],edit:0,before:0,dirty:false};
    if(recovered){
      s.setup=recovered.setup;s.page=s.setup?'lineup':'play';
      if(s.setup)s.placeId=D.next(log,s.setup);
    }
    let checkpoint=recovered;
    const savedHere=()=>checkpoint&&checkpoint.log===log&&checkpoint.setup===s.setup;
    const q=sel=>box.querySelector(sel),plan=()=>revision.plan;
    const tell=(t='',error=false)=>{q('#btStatus').textContent=t;q('#btStatus').classList.toggle('bt-error',error);};
    const sound=MW.BattleSound.player();
    const stop=()=>{stopTrial();sound.stop();resumeFrom=resumeTo=null;cancelAnimationFrame(raf);raf=0;if(!closed&&box)q('#btPlay').textContent='播放全部';};
    const item=id=>plan().items.find(m=>m.id===id);
    const cardUI=MW.Features.Composer.BattleCards.create({box,s,fps,read:()=>log,publish,tell,setBusy:v=>busy=v,signal:events.signal});
    const {render:cards,stopDemo}=cardUI;
    const held=id=>log.skills.filter(k=>log.cast.find(a=>a.id===id)?.skillIds.includes(k.id));
    const pending=()=>s.dirty||(!s.edit&&(s.path.length||s.mode));
    const canDraw=()=>s.page==='play'&&s.action.actor&&(!s.mode||s.mode==='walk');
    const canStepBack=()=>canDraw()&&s.path.length&&(!s.edit||s.dirty);
    const canRetrace=()=>canDraw()&&retrace.length;
    function stopMotion(){if(motion)cancelAnimationFrame(motion.raf);motion=null;}
    // Store distance in cells, not a fraction of a changing route. Rapid clicks
    // append to the same preview; always show each corner even on a slow frame.
    function follow(start=s.path.length-1){
      if(motion||matchMedia('(prefers-reduced-motion: reduce)').matches)return;
      const run=motion={step:start,at:performance.now(),path:s.path};
      function tick(now){
        if(run!==motion)return;
        run.step=Math.min(run.path.length,Math.floor(run.step)+1,run.step+Math.max(0,now-run.at)/155);
        run.at=now;
        if(run.step>=run.path.length)motion=null;
        else run.raf=requestAnimationFrame(tick);
        paint();
      }
      run.raf=requestAnimationFrame(tick);
    }
    function reset(keepMotion=false){
      if(!keepMotion)stopMotion();
      manual.clear();s.suggested=false;
      retrace.length=0;planning=false;Object.assign(s,{action:action(log),walkShot:null,mode:'',path:[],edit:0,before:0,dirty:false});
    }
    function edit(id){
      const row=log.moves.find(m=>m.id===id);if(!row)return;
      reset();s.edit=id;s.action=structuredClone(row);s.mode=row.kind||'attack';s.path=s.action.path||[];planning=s.mode==='walk'||s.mode==='rotate';
    }
    function guide(){
      if(motion?.tail)return motion.tail;
      if(s.page==='lineup'||s.page==='home'&&s.setup)return D.view(log,s.setup,s.page==='lineup'?s.placeId:0);
      if(s.page==='home'){
        const {tiles,hp,active,turn}=plan();
        return {tiles,hp,active,turn,actor:-1,target:-1,path:[]};
      }
      if(!planning||s.page!=='play')return null;
      const start=item(s.edit||s.before),a=s.action;
      const state={round:a.round,turn:start?.turn??plan().turn??0,tiles:start?.tiles||plan().tiles,hp:start?.before||plan().hp,active:plan().active};
      if(s.mode==='rotate')return {...state,actor:-1,target:-1,path:[],degrees:a.degrees};
      if(!a.actor)return null;
      const actor=log.cast.findIndex(m=>m.id===a.actor),target=log.cast.findIndex(m=>m.id===a.target);
      const shot=a.shot;
      if(s.path.length&&['attack','interact'].includes(s.mode)&&!motion){
        // Plan the attack from the final cell, never from the start of the walk.
        return {...state,actor,target,shot,path:[],tiles:state.tiles.map((p,i)=>i===actor?s.path.at(-1):p)};
      }
      return {...state,actor,target,shot,path:s.path};
    }
    function paint(t=frame){
      if(closed||s.page==='cards'||(s.page==='home'&&tool))return;
      if(trial){drawTrial();return;}
      const plan=revision.plan;
      frame=clamp(Math.round(t),0,Math.max(0,plan.total-1));
      const guideState=guide();
      if(guideState)guideState.progress=motion?motion.step/motion.path.length:1;
      const missing=B.preview(q('#btCanvas'),revision,frame,guideState,drag?.view);
      q('#btMissing').textContent=missing.size?'缺少素材：'+[...missing].join('、'):'';
      const slider=q('#btSeek');slider.max=String(Math.max(0,plan.total-1));slider.value=String(frame);
      q('#btClock').textContent=`${(frame/fps).toFixed(2)} / ${(plan.total/fps).toFixed(2)} 秒`;
      if(s.page==='play'){
        const i=plan.items.findIndex(m=>frame<m.end),move=guideState||log.moves[i];
        const angle=move?.degrees? '旋转地图':P.shots.find(([key])=>key===move?.shot)?.[1]||'透视镜头';
        const badge=q('#btLensName');if(badge.textContent!==angle)badge.textContent=angle;
        if(plan.items[i]&&q('#btRoundSelect').value!==String(plan.items[i].round))q('#btRoundSelect').value=plan.items[i].round;
        desk.follow(plan.items[i],frame);
      }
    }
    function play(start,end){
      stopMotion();stop();planning=false;if(end<=start)return;
      resumeTo=end;
      const since=performance.now();q('#btPlay').textContent='暂停';paint(start);sound.sync(plan(),start);desk.reveal(q('.bt-line.is-playing'));
      function tick(now){
        if(closed)return;
        const at=start+Math.max(0,Math.floor((now-since)*fps/1000));
        if(at>=end){stop();paint(end-1);return;}
        if(at!==frame)paint(at);sound.sync(plan(),at);raf=requestAnimationFrame(tick);
      }
      raf=requestAnimationFrame(tick);
    }
    function pause(){
      const end=resumeTo;
      stop();resumeFrom=frame;resumeTo=end;q('#btPlay').textContent='继续';
    }
    function reviewRound(jump=false){
      const round=+q('#btRoundSelect').value,items=plan().items.filter(m=>m.round===round);
      if(!items.length)return;
      if(!jump)return play(items[0].start,items.at(-1).end);
      stopMotion();stop();planning=false;paint(items[0].start);
      resumeFrom=frame;resumeTo=items.at(-1).end;q('#btPlay').textContent='播放本回合';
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
      desk.cancelSort();syncHistory();
      q('#btCount').textContent=`${log.moves.length} 步`;
      const rounds=[...new Set(plan().items.map(m=>m.round))];
      q('#btRoundSelect').innerHTML=P.opts(rounds.map(r=>[r,`第 ${r} 回合`]),rounds.at(-1));
      q('#btReview').hidden=!rounds.length;
      q('.bt-track').innerHTML=P.history(log,plan(),s);
      q('#btHud').checked=log.hud!==false;
      q('#btRoundHud').checked=log.appearance?.round??log.hud??true;
      for(const el of box.querySelectorAll('#btPlay,#btSeek,#btApply,#btPost'))el.disabled=!plan().total;
      q('#btReset').hidden=true;
    }
    function syncHistory(){
      q('#btStash').textContent=savedHere()&&!pending()?'已暂存':'暂存排演';
      q('#btUndo').disabled=!canStepBack()&&!undo.length;q('#btRedo').disabled=!canRetrace()&&!redo.length;
      q('#btUndo').title=canStepBack()?'退一格 · Backspace / Ctrl+Z':undo.at(-1)?.kind==='place'?'撤回摆棋 · Backspace / Ctrl+Z':'撤销上一次记录';
      q('#btRedo').title=canRetrace()?'恢复一格 · Ctrl+Y':redo.at(-1)?.kind==='place'?'恢复摆棋 · Ctrl+Y':'恢复上一次记录';
      if(box.isConnected)MW.emit('history');
    }
    function mapCells(){
      const prior=q('.bt-map-scroll'),x=prior?.scrollLeft||0,y=prior?.scrollTop||0;
      const focused=document.activeElement===q('.bt-grid'),cursor=focused?q('.bt-cursor')?.dataset.pos:null;
      boardInput.cancel();
      q('#btMap').innerHTML=P.map(log,plan(),s);
      const now=q('.bt-map-scroll');now.scrollLeft=x;now.scrollTop=y;
      boardInput.restore(cursor,focused);
    }
    function lineup(){
      const setup=D.current(log,s.setup);
      if(!log.cast.some(a=>a.id===s.placeId)||D.fixed(log,setup,s.placeId))s.placeId=D.next(log,setup);
      const scroll=q('.bt-roster')?.scrollTop||0;
      mapCells();q('#btForm').innerHTML=P.lineup(log,s);
      const list=q('.bt-roster');list.scrollTop=scroll;
      const selected=list.querySelector('[aria-pressed=true]');
      if(selected){
        const row=selected.getBoundingClientRect(),clip=list.getBoundingClientRect();
        if(row.top<clip.top)list.scrollTop+=row.top-clip.top;
        else if(row.bottom>clip.bottom)list.scrollTop+=row.bottom-clip.bottom;
      }
      q('#btPosition').textContent=`开场布阵 · 已放置 ${setup.pieces.size} 人`;
    }
    function deploy(id,pos){
      const setup=D.current(log,s.setup);
      if(id){s.placeId=id;}
      else{
        const draft=D.place(log,setup,s.placeId,pos);
        remember('place');s.setup=draft;
        if(pos)s.placeId=D.next(log,draft);
      }
      lineup();syncHistory();paint();tell();
    }
    function beginDrag(id){
      if(tool||busy||closed)return;
      const unit=log.cast.find(a=>a.id===id);
      if(!unit)return;
      if(s.page==='lineup'){
        const setup=D.current(log,s.setup);
        let next=setup;
        return {
          inspect(pos){
            next=D.drop(log,setup,id,pos);
            const other=[...setup.pieces].find(([n,p])=>n!==id&&p.join()===pos.join());
            return {note:other?`松开交换「${unit.name}」和「${log.cast.find(a=>a.id===other[0]).name}」`:`松开放置「${unit.name}」到 ${P.address(pos)}`};
          },
          commit(){
            if(next===setup){tell();return;}
            remember('place');s.setup=next;s.placeId=D.next(log,next);
            lineup();syncHistory();paint();tell('已调整布阵，可撤销。');
          }
        };
      }
      if(s.page!=='play'||s.mode&&s.mode!=='walk'||s.action.actor&&s.action.actor!==id)return;
      const actor=log.cast.indexOf(unit),base=plan(),start=item(s.edit)?.tiles||base.tiles;
      let path=s.path.slice();
      return {
        inspect(pos){
          const [x,z]=path.at(-1)||start[actor],dx=pos[0]-x,dz=pos[1]-z;
          if(dx&&dz)throw Error('不能斜走。请从上一格横向或纵向拖动。');
          // Fast pointer moves can skip DOM events. Only trace cells on that
          // straight stroke. Rust rejects blocked cells, diagonals and overrun.
          const chunk=Array.from({length:Math.abs(dx||dz)},(_,i)=>[x+Math.sign(dx)*(i+1),z+Math.sign(dz)*(i+1)]);
          const next=path.concat(chunk);
          B.route({...base,tiles:start},actor,next,log.map);
          const added=chunk.map((tile,i)=>[tile.join(),path.length+i+1]);
          path=next;
          return {added,note:`${unit.name} · ${path.length} 格 → ${P.address(pos)}　松开预览走位，Esc 取消`};
        },
        commit(){
          if(path.length===s.path.length){tell();return;}
          if(motion?.tail)stopMotion();
          const offset=s.path.length;
          s.action.actor=id;s.path.push(...path.slice(offset));retrace.length=0;
          follow(offset);showRoute();
        }
      };
    }
    function controls(){
      mapCells();
      const form=q('#btForm');form.innerHTML=P.actionForm(log,plan(),s);form.scrollTop=0;
      const trail=q('.bt-trail');if(trail)trail.scrollLeft=trail.scrollWidth;
      // A drafted route belongs to its mover, even when a skill is being set up.
      if(s.path.length&&q('#btActor'))q('#btActor').disabled=true;
      queueForecast();
      syncHistory();
      q('#btReset').hidden=true;
    }
    function overview(){
      q('#btForm').innerHTML=P.home(log,plan(),s.setup);
      q('#btRoster').innerHTML=P.roster(log,plan(),s.setup);
      q('#btPosition').textContent=s.setup?s.setup.pieces.size?`已放置 ${s.setup.pieces.size} 人`:'等待布阵':log.moves.length?`第 ${B.currentRound(log)} 回合 · 下一步站位`:'开场站位';
    }
    function render(t=frame){
      stopDemo();stop();const page=s.page,editing=page==='play';
      box.dataset.page=page;if(!editing)desk.focus(false);
      q('#btTitle').textContent={home:'战斗剧本',cards:'本场角色与技能',lineup:'开场布阵',play:'战斗演出'}[page];
      q('#btShelf').innerHTML=P.shelf(log,s);
      q('#btNav').innerHTML=page==='home'?'':btn('home','战斗首页','small ghost')+
        (page==='cards'?btn('database','工程数据库','small ghost')+btn('doneCards',s.back==='play'&&!s.setup?'返回战斗':'去布阵','small primary'):page==='lineup'?btn('map','地图与网格','small ghost'):'');
      q('#btFooter').hidden=!editing;q('#btLink').hidden=!editing||update;
      if(!editing)q('#btMap').innerHTML='';
      q('#btForm').innerHTML='';q('#btLibrary').innerHTML='';
      q('#btCanvas').setAttribute('aria-label',editing?'战棋立绘透视预览，拖动调整整段镜头角度':'当前排演站位预览');
      q('#btRoster').replaceChildren();
      if(page==='home')overview();
      else if(page==='lineup')lineup();
      else if(page==='cards')cards();else controls();
      historyList();paint(t);
    }
    function show(page,tab='cast',member=null){
      if(page==='cards'){
        if(s.page!=='cards')s.back=s.page;
        s.tab=tab;s.find='';s.drawer=member!==null;s.owner=0;s.member=member??Math.max(0,log.cast.findIndex(a=>a.id===s.action.actor));
      }
      if(page==='lineup')s.placeId=D.next(log,D.current(log,s.setup));
      s.page=page;reset();render();tell();
    }
    // 卡片、布阵、日志按同一时间顺序撤销。摆棋只存小地图，不生成战斗帧或行动。
    const snapshot=kind=>({kind,log,setup:s.setup,placeId:s.placeId});
    function remember(kind){undo.push(snapshot(kind));if(undo.length>50)undo.shift();redo.length=0;}
    // Build first. A failed edit must not change the working copy or consume undo.
    function publish(copy,{partial=false,focus=0,first=0,editing=false,carry=false,start=false}={}){
      if(copy.endedRound!=null&&copy.endedRound!==copy.moves.at(-1)?.round){copy={...copy};delete copy.endedRound;}
      const result=build(copy);stop();
      const setup=start?null:D.reconcile(copy,s.setup,log);
      if(setup!==s.setup||JSON.stringify(log)!==JSON.stringify(copy))remember(start?'start':'edit');
      if(setup&&setup!==s.setup)s.placeId=D.next(copy,setup);
      s.setup=setup;
      if(start)s.page='play';
      // Committing during a burst of clicks must not restart or cut the preview.
      if(carry&&motion)motion.tail=guide();
      log=copy;revision=result;
      if(partial){
        syncHistory();
        if(s.page==='cards')cardUI.updateRow();
        paint();
      }else{
        reset(carry);if(editing)edit(focus);
        render(item(focus)?.hit??Math.max(0,plan().total-1));
        if(focus)desk.reveal(q(`[data-bt-row="${focus}"]`));
        if(first)play(item(first).start,item(focus).end);
      }
      tell(revision.regenerate?'':'保留了手调镜头。时长变化后，请复核关键帧和叠加层。');
    }
    function mutate(fn,options){const copy=structuredClone(log);fn(copy);publish(copy,options);}
    function travel(from,to){
      if(!from.length)return;
      const target=from.at(-1),draft=target.log===log?revision:build(target.log);
      to.push(snapshot(target.kind));from.pop();log=target.log;revision=draft;
      s.setup=target.setup;s.placeId=target.placeId;s.owner=0;s.index=0;reset();
      if(target.kind==='place'&&s.page==='lineup'){
        lineup();syncHistory();paint();tell(from===undo?'已撤回摆棋。':'已恢复摆棋。');return;
      }
      if(s.page==='play'&&s.setup)s.page='lineup';
      else if(s.page==='lineup'&&target.kind==='start'&&!s.setup)s.page='play';
      render(plan().total-1);tell('已恢复卡片、站位与战斗记录。');
    }
    async function change(el){
      if(el.id==='btAnchor'){s.after=+el.value;anchor=MW.lineRef(s.after);return;}
      if(el.id==='btRoundSelect'){reviewRound(true);return;}
      if(el.id==='btHud'||el.id==='btRoundHud'){
        mutate(copy=>{(copy.appearance??={}).round=q('#btRoundHud').checked;copy.hud=q('#btHud').checked;},{partial:true});return;
      }
      if(s.page==='play'){
        if(el.id==='btShot'){
          s.action.shot=el.value;
          // A combined take inherits the attack camera only if the player
          // hasn't chosen a separate lens on the route first.
          if(!s.mode||s.mode==='walk')s.walkShot=el.value;
          stopMotion();stop();planning=true;
        }
        if(el.id==='btSkill'){
          s.action.skill=+el.value;
          if(suggestSkill()){
            const a=s.action;
            if(!manual.has('amount'))q('#btDamage').value=a.amount;
            if(!manual.has('ms'))q('#btSeconds').value=a.ms/1000;
            if(!manual.has('shot'))q('#btShot').value=a.shot;
            stopMotion();stop();planning=true;
          }
        }else if(el.id==='btActor'){
          const a=s.action;retrace.length=0;a.actor=+el.value;
          if(s.mode==='attack'){
            const list=held(a.actor);
            if(!list.some(k=>k.id===a.skill)){a.skill=list[0]?.id||0;suggestSkill();}
          }
          if(s.mode==='interact'&&a.target===a.actor)a.target=log.lineup.find(n=>n!==a.actor);
          if(s.mode==='say')a.target=a.actor;
          controls();
        }else if(el.id==='btTarget'){s.action.target=+el.value;mapCells();}
        queueForecast();if(planning)paint();
        return;
      }
      if(s.page!=='cards')return;
      typingCard=false;return cardUI.change(el);
    }
    function pick(id){
      if(s.mode)return;
      if(motion?.tail)stopMotion();
      const a=s.action;stop();planning=true;
      if(!a.actor)a.actor=id;
      else if(a.actor===id){if(!s.path.length)a.actor=0;a.target=0;}
      else a.target=a.target===id?0:id;
      if(!a.actor){retrace.length=0;s.walkShot=null;a.shot='push';}
      controls();paint(plan().total-1);tell();
    }
    function step(cmd,pos){
      if(!canDraw())return;
      if(cmd==='stepBack'||cmd==='emptyPath'){
        if(!s.path.length)return;
        do{retrace.push(s.path.pop());}while(cmd==='emptyPath'&&s.path.length);
        if(motion&&motion.step>=s.path.length)stopMotion();
      }else{
        if(pos)retrace.length=0;
        const next=pos||retrace.pop();if(!next)return;
        s.path.push(next);follow();
      }
      showRoute();
    }
    function showRoute(){
      s.dirty=!!s.edit||!!s.path.length;s.action.target=s.mode==='walk'?s.action.actor:0;
      stop();planning=true;controls();paint();tell();
    }
    function endRound(){
      if(s.edit||s.before||s.mode)return;
      const copy=B.endRound(log,s.action.actor,s.path,walkTime(),s.action.shot);
      publish(copy,{carry:!!s.path.length});
      desk.reveal(q('.bt-line:last-child'));
      tell(`第 ${log.endedRound} 回合结束。请点选下一位行动角色。`+(revision.regenerate?'':' 已保留手调镜头，请复核关键帧。'));
    }
    function selectMode(kind){
      const a=s.action;s.mode=kind;
      if(kind==='rotate'){stopMotion();stop();planning=true;a.shot='wide';a.ms=1500;a.degrees=90;}
      if(kind==='say'){a.target=a.actor;a.ms=2400;a.text='';}
      if(kind==='walk'){a.target=a.actor;a.ms=walkTime();}
      if(kind==='attack'){
        a.skill=held(a.actor)[0]?.id;
        if(!manual.has('ms'))a.ms=1800;
        suggestSkill();
      }
      if(kind==='interact'){a.gesture='nod';a.ms=1200;}
      controls();paint();if(kind==='say')q('#btText').focus();
    }
    function suggestSkill(){
      if(s.edit||s.mode!=='attack')return false;
      const skill=held(s.action.actor).find(k=>k.id===s.action.skill);
      const preset=skill?.preset?MW.BattlePresets?.get(skill.preset):null;
      // Restore neutral values only when leaving an actual preset. Custom
      // attacks keep their ordinary defaults and all manually edited fields.
      if(!preset&&!s.suggested)return false;
      s.suggested=!!preset;
      const defaults={amount:0,ms:1800,shot:s.walkShot||'push'};
      for(const key of Object.keys(defaults)){
        if(!manual.has(key))s.action[key]=preset?.[key]??defaults[key];
      }
      return true;
    }
    const walkTime=()=>clamp(s.path.length*420,600,8000);
    function draftRecord(){
      const kind=s.mode,a=s.action,actor=a.actor;
      const row={kind,actor,target:a.target,round:+q('#btRound').value,ms:Math.round(+q('#btSeconds').value*1000),shot:kind==='rotate'?'wide':q('#btShot').value};
      if(kind==='rotate')row.degrees=+q('#btDegrees').value;
      if(kind==='attack'){
        row.amount=+q('#btDamage').value;row.skill=+q('#btSkill').value;
        if(a.legacy&&!log.skills.find(k=>k.id===row.skill)?.castFrames?.length&&!log.skills.find(k=>k.id===row.skill)?.flightFrames?.length)row.legacy=true;
      }
      if(kind==='say'){row.target=actor;row.text=q('#btText').value.trim();}
      if(kind==='walk'){row.target=actor;row.path=s.path;}
      if(kind==='interact')row.gesture=q('#btGesture').value;
      const walk=s.path.length&&(kind==='attack'||kind==='interact')?{kind:'walk',round:row.round,actor,target:actor,path:s.path,shot:s.walkShot??row.shot,ms:walkTime()}:null;
      return B.record(log,row,{edit:s.edit,before:s.before,walk});
    }
    function saveAction(){
      if(!q('#btForm').reportValidity())return;
      const {copy,id,first}=draftRecord();
      publish(copy,{focus:id,first,editing:!!s.edit});
    }
    // Reuse the real planner, including reordering across rounds and HP clamps.
    // Editing a number should not build document layers or touch the undo stack.
    function queueForecast(){
      if(forecastFrame||s.mode!=='attack')return;
      forecastFrame=requestAnimationFrame(()=>{
        forecastFrame=0;
        const out=q('#btForecast');
        if(!out||!box.isConnected||s.mode!=='attack')return;
        out.removeAttribute('title');
        if(!q('#btForm').checkValidity()){out.textContent='请检查数字范围。';return;}
        try{
          const {copy,id}=draftRecord();
          const row=MW.BattleScene.compile(copy,fps).items.find(m=>m.id===id);
          const actor=copy.cast[row.target],before=row.before[row.target],after=row.after[row.target];
          out.dataset.result=after>before?'heal':after<before?'hit':'same';
          out.innerHTML=`<span>预计 · ${MW.esc(actor.name)}</span><strong>HP ${before} → ${after}</strong><small>${after===0&&before?'归零':after===before?'不变':after>before?'+'+(after-before):'−'+(before-after)}</small><i aria-hidden="true"></i>`;
          out.style.setProperty('--bt-remain',100*Math.min(before,after)/actor.hp+'%');
          out.style.setProperty('--bt-total',100*Math.max(before,after)/actor.hp+'%');
          out.title=`预计命中后 ${actor.name} HP ${after} / ${actor.hp}，以本步结算为准`;
        }catch(err){out.textContent=err.message;}
      });
    }
    // An audition owns its own clock, plan and layers. Never replace the real
    // slider, active clip, cursor, selection or draft. Exit restores that frame.
    function drawTrial(){
      const {result,at,start,end}=trial;
      const missing=B.preview(q('#btCanvas'),result,at);
      q('#btMissing').textContent=missing.size?'缺少素材：'+[...missing].join('、'):'';
      q('#btTrialTime').textContent=`试演 · ${((at-start)/fps).toFixed(1)} / ${((end-start)/fps).toFixed(1)} 秒`;
    }
    function stopTrial(){
      if(!trial)return;
      cancelAnimationFrame(trial.raf);trial=null;sound.stop();
      q('#btTrial').hidden=true;
      if(!closed&&box.isConnected)paint();
    }
    function audition(){
      if(!q('#btForm').reportValidity())return;
      const {copy,id,first}=draftRecord(),result=build(copy);
      const start=result.plan.items.find(m=>m.id===first).start,end=result.plan.items.find(m=>m.id===id).end;
      stopMotion();stop();tell();
      const run=trial={result,at:start,start,end,since:performance.now()};
      q('#btTrial').hidden=false;drawTrial();sound.sync(result.plan,start);
      function tick(now){
        if(trial!==run)return;
        const at=start+Math.floor(Math.max(0,now-run.since)*fps/1000);
        if(at>=end){stopTrial();return;}
        if(at!==run.at){run.at=at;drawTrial();sound.sync(result.plan,at);}
        run.raf=requestAnimationFrame(tick);
      }
      run.raf=requestAnimationFrame(tick);
    }
    function moveClip(id,anchorId,after){
      if(closed||busy||tool||s.page!=='play')return;
      if(pending()){
        tell('这一步还没记录。请先确认，或点「取消这一步」。',true);q('#btReset').hidden=false;return;
      }
      const from=log.moves.findIndex(m=>m.id===id),anchor=log.moves.findIndex(m=>m.id===anchorId);
      if(from<0||anchor<0||from===anchor||log.moves[from].round!==log.moves[anchor].round)return;
      const to=anchor+Number(after)-Number(from<anchor);if(from===to)return;
      try{
        mutate(copy=>{const [clip]=copy.moves.splice(from,1);copy.moves.splice(to,0,clip);},{focus:id,editing:true});
      }catch(err){tell(err.message,true);}
    }
    function reorder(cmd){
      const i=log.moves.findIndex(m=>m.id===s.edit);if(i<0)return;
      if(cmd==='delete'){mutate(copy=>copy.moves.splice(i,1));return;}
      if(cmd==='before'){
        const row=log.moves[i];reset();s.before=row.id;s.action.actor=row.actor||log.lineup[0];s.action.round=row.round;selectMode('say');return;
      }
      const j=i+(cmd==='up'?-1:1);if(log.moves[j]?.round!==log.moves[i].round)return;
      moveClip(s.edit,log.moves[j].id,j>i);
    }
    async function finish(post){
      if(!log.moves.length||s.page!=='play')return;
      if(post&&!update&&script!==MW.S.doc.rgl){refreshAnchors();return;}
      busy=true;stop();
      try{if(await commit(revision,post,s.after))onCommitted();}
      catch(err){if(!box.isConnected)MW.toast(err.message,'warn');else throw err;}
      finally{busy=false;}
    }
    async function stash(){
      if(pending()||typingCard||drag){
        tell('请先确认或取消这一步，再暂存排演。',true);
        if(pending())q('#btReset').hidden=false;
        return;
      }
      const {EditWorkspace:workspace}=MW,owner=MW.S.doc,source=workspace.active,previous=workspace.rehearsal;
      if(savedHere()&&previous===checkpoint.entry)return tell('排演没有变化。按 Ctrl+S 可保存工程。');
      stop();stopMotion();
      const before=log,placement=s.setup;
      const value=R.capture(log,s.setup,fps);
      if(previous&&!await compare('更新这份暂存排演？','会替换当前编排上次暂存的排演。剧本正文和另一份编排不会改变。','更新暂存'))return;
      if(closed||!box.isConnected||owner!==MW.S.doc||source!==workspace.active||previous!==workspace.rehearsal||
        before!==log||placement!==s.setup||busy||pending())return;
      const entry=workspace.saveRehearsal(value);
      checkpoint={log,setup:s.setup,entry};
      syncHistory();
      MW.emit('save-state');
      tell('排演已暂存。按 Ctrl+S 保存工程后，可在「工程数据库 → 查看暂存」恢复。');
      MW.toast('排演已暂存，按 Ctrl+S 保存工程。','ok');
    }
    function openTool(kind,initial={},returnToScript=null){
      stopMotion();stop();stopDemo();const host=q('#btTool');
      const close=()=>{tool?.dispose();tool=null;host.replaceChildren();delete box.dataset.tool;syncHistory();paint();};
      // Keep the uncommitted text (including comments and invalid lines) while
      // editing layout or terrain. Those tools only commit their own changes.
      const back=()=>{
        close();
        if(returnToScript)openTool('script',returnToScript);
      };
      const switchTo=(name,state)=>{
        close();openTool(name,{page:'widgets',sample:state.sample},state);
      };
      const apply=copy=>{
        if(closed)return;
        const page=s.page;if(kind==='script')s.page=s.setup?'lineup':'play';
        if(kind==='appearance'){
          // The appearance page never replaces an unconfirmed path or dialogue.
          publish(copy,{partial:true});back();
          if(s.page==='cards')cards();
          if(s.page==='home')overview();
          q('#btHud').checked=log.hud!==false;q('#btRoundHud').checked=log.appearance?.round??log.hud??true;
          tell('画面外观已应用，可撤销。');return;
        }
        try{publish(copy);}catch(err){s.page=page;throw err;}
        back();tell(kind==='script'?(s.setup?'剧本已就绪。请摆好剧本中的角色，再进入战斗。':`已更新 ${log.moves.length} 条行动，可播放检查或撤销。`):'地图已应用，可撤销。');
      };
      const cancel=async()=>{
        const current=tool;
        if(tool.dirty&&!await compare('放弃未应用的修改？','只放弃当前编辑页的改动，原战斗记录和卡片不变。','放弃修改'))return;
        if(!closed&&current===tool)back();
      };
      const lineup=()=>{close();show('lineup');};
      // Widget previews may use an unconfirmed route. Only commit appearance changes.
      const sample=returnToScript?.sample;
      const preview=kind==='appearance'&&sample&&s.setup?
        copy=>build({...copy,cast:sample.cast,lineup:sample.lineup}):build;
      tool=MW.Features.Composer.BattleTools[kind](host,log,apply,cancel,fps,{...initial,build:preview,switchTo,lineup,setup:s.setup,fromPlay:s.page==='play'});
      tool.sourceDirty=!!returnToScript?.dirty;box.dataset.tool=kind;syncHistory();
    }
    async function click(e){
      if(tool||e.target.closest('#btTool')||e.target.closest('[data-tool]'))return;
      const b=e.target.closest('button');if(!b||b.disabled||closed||busy)return;
      if(b.id==='btNew')return MW.BattleWorkspace.open(null,true);
      if(b.id==='btStash')return stash();
      const [cmd,value]=(b.dataset.bt||'').split(':'),id=+value;
      if(cmd==='stopTrial'||cmd==='audition'&&trial){stopTrial();return;}
      if(cmd==='audition')return audition();
      if(b.id==='btPlayRound')return reviewRound();
      if(b.id==='btFocus')return desk.focus(!box.hasAttribute('data-monitor'));
      stopTrial();
      if(b.id==='btPlay'){
        if(!raf)return play(resumeFrom??0,resumeTo??plan().total);
        pause();return;
      }
      if(cmd==='replay'){const m=item(id);play(m.start,m.end);return;}
      if(cmd==='reset'||cmd==='cancelStep'){reset();render(plan().total-1);tell('已取消这次编辑。');return;}
      if(cmd==='viewReset'){mutate(d=>{d.view=neutral();},{partial:true});return;}
      if(cmd==='viewIn'||cmd==='viewOut'){
        mutate(d=>{const v=d.view??=neutral();v.zoom=clamp(Math.round((v.zoom+(cmd==='viewIn'?0.1:-0.1))*10)/10,0.7,1.5);},{partial:true});return;
      }
      if(s.page==='lineup'){
        if(cmd==='place'||b.dataset.unit)return deploy(id||+b.dataset.unit);
        if(cmd==='recall')return deploy(0,null);
        if(b.dataset.btCell)return deploy(0,b.dataset.pos.split(',').map(Number));
      }
      if(b.dataset.btCell){
        if(b.dataset.unit){pick(+b.dataset.unit);return;}
        return step('forward',b.dataset.pos.split(',').map(Number));
      }
      if(cmd==='stepBack'||cmd==='emptyPath')return step(cmd);
      if(b.id==='btUndo'&&canStepBack())return step('stepBack');
      if(b.id==='btRedo'&&canRetrace())return step('forward');
      if(cmd==='round')return endRound();
      if(cmd==='rotate')return selectMode('rotate');
      if(cmd==='edit'||cmd==='save'){saveAction();return;}
      if(cmd==='back'){
        s.mode='';s.action.round=B.currentRound(log);s.dirty=!!s.path.length;
        if(s.action.actor===s.action.target)s.action.target=0;
        if(s.walkShot)s.action.shot=s.walkShot;
        controls();paint();return;
      }
      if(cmd==='appearance'||cmd==='bar')return openTool('appearance',cmd==='bar'?{page:'bars',actor:id}:{page:'widgets',sample:{moves:log.moves,frame}});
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
      if(cmd==='database'){MW.BattleWorkspace.showDatabase();return;}
      if(cmd==='row'){
        edit(id);render(item(id).hit);
        if(!e.detail)q(`[data-bt="row:${id}"]`)?.focus({preventScroll:true});
        return;
      }
      if(cmd==='actor'){pick(id);return;}
      if(['up','down','before','delete'].includes(cmd))return reorder(cmd);
      if(cmd==='map'||cmd==='script')return openTool(cmd);
      if(['cards','manage','role'].includes(cmd)){
        return show('cards','cast',cmd==='role'?id:null);
      }
      if(['home','lineup'].includes(cmd)&&s.page!==cmd)return show(cmd);
      if(cmd==='doneCards')return show(s.back==='play'&&!s.setup?'play':'lineup');
      if(cmd==='start')return publish(D.confirm(log,s.setup),{start:true});
      if(s.page==='cards')cardUI.click(b,cmd,value,id);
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
      if(s.page==='cards'&&['btName','btHp'].includes(el.id))typingCard=true;
      if(s.page!=='play')return;
      stopTrial();
      if(el.id==='btDegrees'){
        el.setCustomValidity(el.valueAsNumber===0?'旋转角度不能为 0。':'');
        if(el.validity.valid){s.action.degrees=el.valueAsNumber;stop();planning=true;paint();}
      }
      const key={btText:'text',btDamage:'amount',btRound:'round',btShot:'shot',btGesture:'gesture',btSkill:'skill',btSeconds:'ms'}[el.id];
      if(key)s.action[key]=key==='ms'?Math.round(+el.value*1000):['amount','round','skill'].includes(key)?+el.value:el.value;
      if(key==='shot'||s.mode==='attack'&&['ms','amount'].includes(key))manual.add(key);
      queueForecast();
      s.dirty=true;
      if(s.edit)q('[data-bt=reset]').textContent='放弃修改';
    }
    function refreshAnchors(){
      if(update||script===MW.S.doc.rgl)return;
      script=MW.S.doc.rgl;line=MW.S.selection.line||1;
      s.after=MW.locateRef(anchor)||line;anchor=MW.lineRef(s.after);
      anchors(q('#btFilter').value);tell('原剧本有修改，请核对底部的对白和插入位置。',true);
    }
    box.innerHTML=`<div id="btToolbar" class="bt-row">
        <strong id="btTitle"></strong><div id="btNav" class="bt-row"></div><nav id="btShelf" aria-label="战斗工程"></nav>
        <small>尚未写入剧本</small>
        <button type="button" id="btStash" class="btn small" title="暂存本场卡片、布阵和已确认的行动，按 Ctrl+S 随工程保存">暂存排演</button>
        <button type="button" id="btUndo" class="btn small ghost">撤销</button><button type="button" id="btRedo" class="btn small ghost">重做</button>
        <button type="button" id="btNew" class="btn small" title="另起一场空白战斗，不删除剧本里的演出">新建战斗剧本</button>
      </div>
      <section id="btTool"></section>
      <div id="btWorkspace">
        <section id="btLibrary" aria-label="卡片列表"></section>
        <section class="bt-preview">
          <div class="bt-bar bt-home-lens">${icon('camera')}排演预览<small id="btPosition"></small></div>
          <div class="bt-row bt-lens"><b>${icon('camera')}<span id="btLensName">透视镜头</span></b><small>拖动调整视角</small>
            <label><input type="checkbox" id="btHud"> 血槽</label><label><input type="checkbox" id="btRoundHud"> 回合提示</label>
            <div class="bt-zoom">${btn('viewOut','缩小')}${btn('viewIn','放大')}${btn('viewReset','复位')}</div>
            <button type="button" id="btFocus" class="btn small ghost"></button>
          </div>
          <div class="bt-screen"><canvas width="1920" height="1080" id="btCanvas"></canvas>
            <div id="btTrial" hidden><span id="btTrialTime"></span>${btn('stopTrial','结束试演','small ghost')}</div>
          </div>
        </section>
        <section id="btHistory" aria-label="战斗日志">
          <div class="bt-play"><b>${icon('log')}战斗日志</b><small id="btCount"></small>
            <button type="button" class="btn small primary" id="btPlay">播放全部</button>
            <div id="btReview" hidden><select id="btRoundSelect" class="select" aria-label="跳到回合"></select>
              <button type="button" class="btn small ghost" id="btPlayRound" title="只播放选中回合" aria-label="只播放选中回合">${icon('play')}</button>
            </div>
            <input id="btSeek" aria-label="跳到战斗帧" type="range" min="0" value="0"><output id="btClock"></output>
          </div>
          <div id="btLog"><div class="bt-track" role="group" aria-label="按顺序播放的战斗记录"></div></div>
        </section>
        <section id="btRoster"></section>
        <aside id="btDrawer"><section id="btMap"></section><form id="btForm"></form></aside>
      </div>
      <div class="bt-notice"><button type="button" id="btReset" data-bt="cancelStep" class="btn small ghost" hidden>取消这一步</button><span role="status" id="btStatus"></span><span role="status" id="btMissing"></span></div>
      <div id="btFooter" class="bt-row">
        <div id="btLink"><label for="btAnchor">转专业时接在</label><input type="search" class="input" id="btFilter" placeholder="搜对白或行号" aria-label="搜索原剧本对白或行号"><select id="btAnchor" class="select" aria-label="接在这句对白后"></select><span>之后</span></div>
        <div class="bt-row" id="btCommit"><button class="btn" id="btApply">放到演出台</button><button class="btn primary" id="btPost">${update?'更新并回专业模式':'转到专业模式'}</button></div>
      </div>`;
    const opts={signal:events.signal},desk=bind(box,events.signal,moveClip);
    const boardInput=bindBoard(box,events.signal,{begin:beginDrag,tell});
    box.addEventListener('click',e=>click(e).catch(err=>{if(!closed)tell(err.message,true);}),opts);
    box.addEventListener('change',e=>{if(!busy&&!closed&&!tool)change(e.target).catch(err=>{if(!closed){tell(err.message,true);if(s.page==='cards')cards();}});},opts);
    document.addEventListener('keydown',e=>{
      if(!box.isConnected||busy||tool||e.isComposing||e.keyCode===229||MW.S.mode!=='battle')return;
      if(document.querySelector('#modalRoot.open,dialog[open],#cmdkRoot .cmdk-panel,#nativeDialogRoot .native-dialog,#ctxRoot .ctx-menu,#mwRelink[open],[data-modal-overlay]'))return;
      if(e.key==='Escape'&&trial){e.stopPropagation();e.preventDefault();stopTrial();return;}
      if(e.key==='Escape'&&box.hasAttribute('data-monitor')){e.stopPropagation();e.preventDefault();desk.focus(false);q('#btFocus').focus();return;}
      if(e.key==='Backspace'&&(canDraw()&&s.path.length||s.page==='lineup'&&undo.at(-1)?.kind==='place')){
        if(e.altKey||e.metaKey||e.ctrlKey||e.shiftKey||e.target.isContentEditable||e.target.closest?.('input,textarea,select,[role=textbox]'))return;
        e.preventDefault();if(e.repeat)return;
        if(s.page==='lineup')travel(undo,redo);else step('stepBack');return;
      }
      if(e.key!=='Escape'||s.page!=='cards'||!s.drawer)return;
      e.stopPropagation();e.preventDefault();document.activeElement.blur();s.drawer=false;cards();
      q(`[data-bt="item:${s.tab==='cast'?s.member:s.skillIndex}"]`)?.focus();
    },opts);
    q('#btForm').oninput=e=>field(e.target);q('#btForm').onsubmit=e=>e.preventDefault();
    q('#btSeek').oninput=e=>{stopMotion();stop();planning=false;paint(+e.target.value);resumeFrom=frame;q('#btPlay').textContent='从这里播放';};
    q('#btFilter').oninput=e=>anchors(e.target.value);anchors();camera(q('#btCanvas'));
    render(plan().total-1);
    function hide(){
      if(box.contains(document.activeElement))document.activeElement.blur();
      desk.cancelSort();boardInput.cancel();stopMotion();drag=null;tool?.hide?.();
      stopTrial();cancelAnimationFrame(forecastFrame);forecastFrame=0;
      if(raf)pause();
      cardUI.pause();
      removeLoad?.();removeLoad=null;box.remove();
    }
    return {
      board,matches,hide,
      get unsaved(){return !!(tool?.dirty||tool?.sourceDirty||busy||typingCard||pending()||
        !savedHere()&&(recovered||JSON.stringify(log)!==initial||s.setup?.pieces.size||!board&&!s.setup));},
      forgetRehearsal(){checkpoint=null;},
      get canUndo(){return !tool&&!!(canStepBack()||undo.length);},get canRedo(){return !tool&&!!(canRetrace()||redo.length);},
      undo:()=>q('#btUndo').click(),redo:()=>q('#btRedo').click(),play:()=>{if(tool)tool.play?.();else if(s.page==='play')q('#btPlay').click();},
      show(root){
        root.replaceChildren(box);refreshAnchors();queueForecast();
        removeLoad=MW.on('asset-loaded',()=>{if(!raf)paint();cardUI.redraw();tool?.redraw?.();});
        if(!matches())tell('演出台的原稿已变动。为保护原稿，不能直接覆盖它。',true);
        paint();cardUI.redraw();tool?.redraw?.();
      },
      async mayReplace(){
        if(busy||tool?.busy)return false;
        return !this.unsaved||await compare('放弃这次战斗修改？','卡片和行动尚未放到演出台。原剧本不会改变，导入的图片仍在素材库。','放弃修改');
      },
      dispose(){hide();closed=true;tool?.dispose();events.abort();stop();stopDemo();}
    };
  }

  // 一份剧本和它的自由编排分别保留排演。切模式只摘下工作区，未确认的输入、路径和撤销栈原样保留。
  const root=document.getElementById('battleWorkspace');
  let sessions=new Map(),visible=null,database=null;
  function exit(){visible?.hide();visible=null;root.replaceChildren();}
  function clear(){
    // 工程切换发生在新文档载入后，不让旧输入框的失焦事件写进下一份工程。
    if(visible===database)visible=null;
    database?.dispose();database=null;exit();
    for(const item of sessions.values())item.dispose();sessions.clear();
  }
  function start(board,recovered=null){
    const source=MW.EditWorkspace.active,group=sessions;
    const session=createSession(MW.Composer.battleSource(board),()=>{
      if(group.get(source)!==session)return;
      const returned=visible===session;
      if(returned)exit();
      group.delete(source);session.dispose();
      if(returned)enter();
    },recovered);
    const old=group.get(source);
    if(visible===old)exit();
    old?.dispose();group.set(source,session);return session;
  }
  // 卡库属于工程，排演属于各自编排。查看卡库不丢弃进行中的排演。
  function showDatabase(){
    const session=sessions.get(MW.EditWorkspace.active);
    if(session)session.browsing=true;
    enter();
  }
  async function reviewRehearsal(){
    const w=MW.EditWorkspace,entry=w.rehearsal,source=w.active,owner=MW.S.doc;
    if(!entry||!database||!database.flush())return;
    const old=sessions.get(source),ctx=MW.Composer.battleSource(null);
    const current=()=>owner===MW.S.doc&&source===w.active&&entry===w.rehearsal&&
      sessions.get(source)===old&&MW.S.mode==='battle'&&database&&visible===database&&!database.busy;
    let saved,problem;
    try{saved=R.read(entry,ctx.fps);}catch(err){problem='暂存无法恢复，当前排演已保留。'+err.message;}
    const choice=await R.choose(saved,problem);
    if(!current())return;
    if(choice==='forget'){
      if(!await ctx.compare('清除这份暂存？','只移除当前编排的暂存副本。正在排演的内容和剧本正文都会保留。','确认清除')||!current())return;
      w.saveRehearsal(null);old?.forgetRehearsal();enter();MW.emit('save-state');
      MW.toast('已移除暂存副本，按 Ctrl+S 保存工程。','ok');return;
    }
    if(choice!=='restore'||!saved||old&&!await old.mayReplace()||!current())return;
    start(null,saved);enter();MW.toast('已恢复为独立排演。写入时会新建一段战斗。','ok');
  }
  function enter(){
    if(!MW.S.doc||MW.S.mode!=='battle')return;
    try{
      const session=sessions.get(MW.EditWorkspace.active);
      if(session&&!session.browsing&&visible===session)return;
      exit();
      if(!session||session.browsing){
        const board=MW.Composer.currentBattle();
        database??=MW.Features.Composer.BattleDatabase.create();visible=database;
        database.show(root,session,board,()=>{
          if(session){session.browsing=false;return enter();}
          if(!board||board!==MW.Composer.currentBattle())return enter();
          return open(board);
        });
      }else{visible=session;session.show(root);}
      MW.emit('history');
    }catch(err){
      exit();root.textContent='战斗剧本加载失败：'+err.message;MW.toast(err.message,'warn');
    }
  }
  async function open(board,restart=false){
    // 演出台的「战斗剧本」是模式入口；「编辑战斗日志」才传入已有层。
    if(!board&&!restart)return MW.setMode('battle');
    if(database?.busy)return MW.toast('请等待卡片图片导入完成。','warn');
    const source=MW.EditWorkspace.active,old=sessions.get(source),owner=MW.S.doc;
    if(!old||restart||board&&(old.board!==board||!old.matches())){
      if(old&&!await old.mayReplace())return;
      if(owner!==MW.S.doc||source!==MW.EditWorkspace.active||sessions.get(source)!==old)return;
      start(board||null);
    }else old.browsing=false;
    return MW.setMode('battle');
  }
  MW.on('edit-source-before',exit);
  MW.on('project',clear);MW.on('project-closed',clear);
  MW.BattleWorkspace={enter,exit,open,showDatabase,reviewRehearsal,
    flushDatabase:()=>database?.flush()??true,
    get started(){return !!visible&&visible!==database;},
    get unsaved(){return !!database?.pending||[...sessions.values()].some(s=>s.unsaved);},
    get canUndo(){return !!visible?.canUndo;},get canRedo(){return !!visible?.canRedo;},
    undo:()=>visible?.undo(),redo:()=>visible?.redo(),play:()=>visible?.play?.(),
    suspend(){exit();const previous=sessions,library=database;database=null;sessions=new Map();return ()=>{clear();sessions=previous;database=library;};}
  };
})(window.MW);
