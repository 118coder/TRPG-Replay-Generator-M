/* Layer: feature (composer)
 * Responsibility: Battle editor user actions — deployment, route dragging, action/mode editing, clip reordering, committing, stashing, sub-tools, camera drag, and click/field handlers.
 * Depends on: injected ctx (live `st` state accessors + callbacks) from battle-editor.js.
 * Exposes: MW.Features.Composer.BattleEditorActions.create(ctx).
 */
(function (MW) {
  'use strict';
  const { clamp } = MW;
  const { BattleDocument: B, BattlePanels: P, BattleDeployment: D, BattleRehearsal: R } = MW.Features.Composer;
  const neutral = () => ({ yaw: 0, pitch: 0, zoom: 1 });

  function create(ctx) {
    const {
      st, box, s, fps, update, undo, redo, manual, retrace, q, plan, item, tell,
      sound, stop, stopMotion, follow, reset, edit, play, pause, reviewRound, show,
      remember, publish, mutate, travel, held, pending, canDraw, canStepBack, canRetrace,
      savedHere, build, compare, commit, onCommitted, cardUI, stopDemo, stopTrial,
      audition, refreshAnchors, syncHistory, lineup, mapCells, controls, overview,
      render, paint, queueForecast, anchors, cards,
    } = ctx;

    function deploy(id,pos){
      const setup=D.current(st.log,s.setup);
      if(id){s.placeId=id;}
      else{
        const draft=D.place(st.log,setup,s.placeId,pos);
        remember('place');s.setup=draft;
        if(pos)s.placeId=D.next(st.log,draft);
      }
      lineup();syncHistory();paint();tell();
    }
    function beginDrag(id){
      if(st.tool||st.busy||st.closed)return;
      const unit=st.log.cast.find(a=>a.id===id);
      if(!unit)return;
      if(s.page==='lineup'){
        const setup=D.current(st.log,s.setup);
        let next=setup;
        return {
          inspect(pos){
            next=D.drop(st.log,setup,id,pos);
            const other=[...setup.pieces].find(([n,p])=>n!==id&&p.join()===pos.join());
            return {note:other?`松开交换「${unit.name}」和「${st.log.cast.find(a=>a.id===other[0]).name}」`:`松开放置「${unit.name}」到 ${P.address(pos)}`};
          },
          commit(){
            if(next===setup){tell();return;}
            remember('place');s.setup=next;s.placeId=D.next(st.log,next);
            lineup();syncHistory();paint();tell('已调整布阵，可撤销。');
          }
        };
      }
      if(s.page!=='play'||s.mode&&s.mode!=='walk'||s.action.actor&&s.action.actor!==id)return;
      const actor=st.log.cast.indexOf(unit),base=plan(),start=item(s.edit)?.tiles||base.tiles;
      let path=s.path.slice();
      return {
        inspect(pos){
          const [x,z]=path.at(-1)||start[actor],dx=pos[0]-x,dz=pos[1]-z;
          if(dx&&dz)throw Error('不能斜走。请从上一格横向或纵向拖动。');
          // Fast pointer moves can skip DOM events. Only trace cells on that
          // straight stroke. Rust rejects blocked cells, diagonals and overrun.
          const chunk=Array.from({length:Math.abs(dx||dz)},(_,i)=>[x+Math.sign(dx)*(i+1),z+Math.sign(dz)*(i+1)]);
          const next=path.concat(chunk);
          B.route({...base,tiles:start},actor,next,st.log.map);
          const added=chunk.map((tile,i)=>[tile.join(),path.length+i+1]);
          path=next;
          return {added,note:`${unit.name} · ${path.length} 格 → ${P.address(pos)}　松开预览走位，Esc 取消`};
        },
        commit(){
          if(path.length===s.path.length){tell();return;}
          if(st.motion?.tail)stopMotion();
          const offset=s.path.length;
          s.action.actor=id;s.path.push(...path.slice(offset));retrace.length=0;
          follow(offset);showRoute();
        }
      };
    }
    async function change(el){
      if(el.id==='btAnchor'){s.after=+el.value;st.anchor=MW.lineRef(s.after);return;}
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
          stopMotion();stop();st.planning=true;
        }
        if(el.id==='btSkill'){
          s.action.skill=+el.value;
          if(suggestSkill()){
            const a=s.action;
            if(!manual.has('amount'))q('#btDamage').value=a.amount;
            if(!manual.has('ms'))q('#btSeconds').value=a.ms/1000;
            if(!manual.has('shot'))q('#btShot').value=a.shot;
            stopMotion();stop();st.planning=true;
          }
        }else if(el.id==='btActor'){
          const a=s.action;retrace.length=0;a.actor=+el.value;
          if(s.mode==='attack'){
            const list=held(a.actor);
            if(!list.some(k=>k.id===a.skill)){a.skill=list[0]?.id||0;suggestSkill();}
          }
          if(s.mode==='interact'&&a.target===a.actor)a.target=st.log.lineup.find(n=>n!==a.actor);
          if(s.mode==='say')a.target=a.actor;
          controls();
        }else if(el.id==='btTarget'){s.action.target=+el.value;mapCells();}
        queueForecast();if(st.planning)paint();
        return;
      }
      if(s.page!=='cards')return;
      st.typingCard=false;return cardUI.change(el);
    }
    function pick(id){
      if(s.mode)return;
      if(st.motion?.tail)stopMotion();
      const a=s.action;stop();st.planning=true;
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
        if(st.motion&&st.motion.step>=s.path.length)stopMotion();
      }else{
        if(pos)retrace.length=0;
        const next=pos||retrace.pop();if(!next)return;
        s.path.push(next);follow();
      }
      showRoute();
    }
    function showRoute(){
      s.dirty=!!s.edit||!!s.path.length;s.action.target=s.mode==='walk'?s.action.actor:0;
      stop();st.planning=true;controls();paint();tell();
    }
    function endRound(){
      if(s.edit||s.before||s.mode)return;
      const copy=B.endRound(st.log,s.action.actor,s.path,walkTime(),s.action.shot);
      publish(copy,{carry:!!s.path.length});
      st.desk.reveal(q('.bt-line:last-child'));
      tell(`第 ${st.log.endedRound} 回合结束。请点选下一位行动角色。`+(st.revision.regenerate?'':' 已保留手调镜头，请复核关键帧。'));
    }
    function selectMode(kind){
      const a=s.action;s.mode=kind;
      if(kind==='rotate'){stopMotion();stop();st.planning=true;a.shot='wide';a.ms=1500;a.degrees=90;}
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
        if(a.legacy&&!st.log.skills.find(k=>k.id===row.skill)?.castFrames?.length&&!st.log.skills.find(k=>k.id===row.skill)?.flightFrames?.length)row.legacy=true;
      }
      if(kind==='say'){row.target=actor;row.text=q('#btText').value.trim();}
      if(kind==='walk'){row.target=actor;row.path=s.path;}
      if(kind==='interact')row.gesture=q('#btGesture').value;
      const walk=s.path.length&&(kind==='attack'||kind==='interact')?{kind:'walk',round:row.round,actor,target:actor,path:s.path,shot:s.walkShot??row.shot,ms:walkTime()}:null;
      return B.record(st.log,row,{edit:s.edit,before:s.before,walk});
    }
    function saveAction(){
      if(!q('#btForm').reportValidity())return;
      const {copy,id,first}=draftRecord();
      publish(copy,{focus:id,first,editing:!!s.edit});
    }
    function moveClip(id,anchorId,after){
      if(st.closed||st.busy||st.tool||s.page!=='play')return;
      if(pending()){
        tell('这一步还没记录。请先确认，或点「取消这一步」。',true);q('#btReset').hidden=false;return;
      }
      const from=st.log.moves.findIndex(m=>m.id===id),anchorIdx=st.log.moves.findIndex(m=>m.id===anchorId);
      if(from<0||anchorIdx<0||from===anchorIdx||st.log.moves[from].round!==st.log.moves[st.anchor].round)return;
      const to=anchorIdx+Number(after)-Number(from<anchorIdx);if(from===to)return;
      try{
        mutate(copy=>{const [clip]=copy.moves.splice(from,1);copy.moves.splice(to,0,clip);},{focus:id,editing:true});
      }catch(err){tell(err.message,true);}
    }
    function reorder(cmd){
      const i=st.log.moves.findIndex(m=>m.id===s.edit);if(i<0)return;
      if(cmd==='delete'){mutate(copy=>copy.moves.splice(i,1));return;}
      if(cmd==='before'){
        const row=st.log.moves[i];reset();s.before=row.id;s.action.actor=row.actor||st.log.lineup[0];s.action.round=row.round;selectMode('say');return;
      }
      const j=i+(cmd==='up'?-1:1);if(st.log.moves[j]?.round!==st.log.moves[i].round)return;
      moveClip(s.edit,st.log.moves[j].id,j>i);
    }
    async function finish(post){
      if(!st.log.moves.length||s.page!=='play')return;
      if(post&&!update&&st.script!==MW.S.doc.rgl){refreshAnchors();return;}
      st.busy=true;stop();
      try{if(await commit(st.revision,post,s.after))onCommitted();}
      catch(err){if(!box.isConnected)MW.toast(err.message,'warn');else throw err;}
      finally{st.busy=false;}
    }
    async function stash(){
      if(pending()||st.typingCard||st.drag){
        tell('请先确认或取消这一步，再暂存排演。',true);
        if(pending())q('#btReset').hidden=false;
        return;
      }
      const {EditWorkspace:workspace}=MW,owner=MW.S.doc,source=workspace.active,previous=workspace.rehearsal;
      if(savedHere()&&previous===st.checkpoint.entry)return tell('排演没有变化。按 Ctrl+S 可保存工程。');
      stop();stopMotion();
      const before=st.log,placement=s.setup;
      const value=R.capture(st.log,s.setup,fps);
      if(previous&&!await compare('更新这份暂存排演？','会替换当前编排上次暂存的排演。剧本正文和另一份编排不会改变。','更新暂存'))return;
      if(st.closed||!box.isConnected||owner!==MW.S.doc||source!==workspace.active||previous!==workspace.rehearsal||
        before!==st.log||placement!==s.setup||st.busy||pending())return;
      const entry=workspace.saveRehearsal(value);
      st.checkpoint={log:st.log,setup:s.setup,entry};
      syncHistory();
      MW.emit('save-state');
      tell('排演已暂存。按 Ctrl+S 保存工程后，可在「工程数据库 → 查看暂存」恢复。');
      MW.toast('排演已暂存，按 Ctrl+S 保存工程。','ok');
    }
    function openTool(kind,initial={},returnToScript=null){
      stopMotion();stop();stopDemo();const host=q('#btTool');
      const close=()=>{st.tool?.dispose();st.tool=null;host.replaceChildren();delete box.dataset.tool;syncHistory();paint();};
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
        if(st.closed)return;
        const page=s.page;if(kind==='script')s.page=s.setup?'lineup':'play';
        if(kind==='appearance'){
          // The appearance page never replaces an unconfirmed path or dialogue.
          publish(copy,{partial:true});back();
          if(s.page==='cards')cards();
          if(s.page==='home')overview();
          q('#btHud').checked=st.log.hud!==false;q('#btRoundHud').checked=st.log.appearance?.round??st.log.hud??true;
          tell('画面外观已应用，可撤销。');return;
        }
        try{publish(copy);}catch(err){s.page=page;throw err;}
        back();tell(kind==='script'?(s.setup?'剧本已就绪。请摆好剧本中的角色，再进入战斗。':`已更新 ${st.log.moves.length} 条行动，可播放检查或撤销。`):'地图已应用，可撤销。');
      };
      const cancel=async()=>{
        const current=st.tool;
        if(st.tool.dirty&&!await compare('放弃未应用的修改？','只放弃当前编辑页的改动，原战斗记录和卡片不变。','放弃修改'))return;
        if(!st.closed&&current===st.tool)back();
      };
      const lineup=()=>{close();show('lineup');};
      // Widget previews may use an unconfirmed route. Only commit appearance changes.
      const sample=returnToScript?.sample;
      const preview=kind==='appearance'&&sample&&s.setup?
        copy=>build({...copy,cast:sample.cast,lineup:sample.lineup}):build;
      st.tool=MW.Features.Composer.BattleTools[kind](host,st.log,apply,cancel,fps,{...initial,build:preview,switchTo,lineup,setup:s.setup,fromPlay:s.page==='play'});
      st.tool.sourceDirty=!!returnToScript?.dirty;box.dataset.tool=kind;syncHistory();
    }
    async function click(e){
      if(st.tool||e.target.closest('#btTool')||e.target.closest('[data-tool]'))return;
      const b=e.target.closest('button');if(!b||b.disabled||st.closed||st.busy)return;
      if(b.id==='btNew')return MW.BattleWorkspace.open(null,true);
      if(b.id==='btStash')return stash();
      const [cmd,value]=(b.dataset.bt||'').split(':'),id=+value;
      if(cmd==='stopTrial'||cmd==='audition'&&st.trial){stopTrial();return;}
      if(cmd==='audition')return audition();
      if(b.id==='btPlayRound')return reviewRound();
      if(b.id==='btFocus')return st.desk.focus(!box.hasAttribute('data-monitor'));
      stopTrial();
      if(b.id==='btPlay'){
        if(!st.raf)return play(st.resumeFrom??0,st.resumeTo??plan().total);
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
        s.mode='';s.action.round=B.currentRound(st.log);s.dirty=!!s.path.length;
        if(s.action.actor===s.action.target)s.action.target=0;
        if(s.walkShot)s.action.shot=s.walkShot;
        controls();paint();return;
      }
      if(cmd==='appearance'||cmd==='bar')return openTool('appearance',cmd==='bar'?{page:'bars',actor:id}:{page:'widgets',sample:{moves:st.log.moves,frame:st.frame}});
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
      if(cmd==='start')return publish(D.confirm(st.log,s.setup),{start:true});
      if(s.page==='cards')cardUI.click(b,cmd,value,id);
    }
    function camera(canvas){
      canvas.onpointerdown=e=>{
        if(s.page!=='play'||e.button!==0||st.drag||st.busy)return;
        stop();canvas.setPointerCapture(e.pointerId);
        const view=st.log.view||neutral();st.drag={id:e.pointerId,x:e.clientX,y:e.clientY,from:view,view};
      };
      canvas.onpointermove=e=>{
        if(st.drag?.id!==e.pointerId)return;
        const {x,y,from}=st.drag,dx=e.clientX-x,dy=e.clientY-y;
        st.drag.view={...from,yaw:clamp(Math.round(from.yaw+dx*0.32),-180,180),pitch:clamp(Math.round(from.pitch-dy*0.18),-15,35)};
        paint();
      };
      canvas.onpointerup=e=>{
        if(st.drag?.id!==e.pointerId)return;
        const {from,view}=st.drag;st.drag=null;
        if(view.yaw!==from.yaw||view.pitch!==from.pitch)mutate(d=>{d.view=view;},{partial:true});
      };
      canvas.onlostpointercapture=canvas.onpointercancel=e=>{if(st.drag?.id===e.pointerId){st.drag=null;paint();}};
    }
    function field(el){
      if(s.page==='cards'&&['btName','btHp'].includes(el.id))st.typingCard=true;
      if(s.page!=='play')return;
      stopTrial();
      if(el.id==='btDegrees'){
        el.setCustomValidity(el.valueAsNumber===0?'旋转角度不能为 0。':'');
        if(el.validity.valid){s.action.degrees=el.valueAsNumber;stop();st.planning=true;paint();}
      }
      const key={btText:'text',btDamage:'amount',btRound:'round',btShot:'shot',btGesture:'gesture',btSkill:'skill',btSeconds:'ms'}[el.id];
      if(key)s.action[key]=key==='ms'?Math.round(+el.value*1000):['amount','round','skill'].includes(key)?+el.value:el.value;
      if(key==='shot'||s.mode==='attack'&&['ms','amount'].includes(key))manual.add(key);
      queueForecast();
      s.dirty=true;
      if(s.edit)q('[data-bt=reset]').textContent='放弃修改';
    }

    return {
      deploy, beginDrag, change, pick, step, showRoute, endRound, selectMode,
      suggestSkill, walkTime, draftRecord, saveAction, moveClip, reorder,
      finish, stash, openTool, click, camera, field,
    };
  }

  MW.Features.Composer.BattleEditorActions = { create };
})(window.MW);
