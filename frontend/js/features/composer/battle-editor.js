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
    const st={
      get anchor() { return anchor; }, set anchor(v) { anchor = v; },
      get busy() { return busy; }, set busy(v) { busy = v; },
      get checkpoint() { return checkpoint; }, set checkpoint(v) { checkpoint = v; },
      get closed() { return closed; }, set closed(v) { closed = v; },
      get drag() { return drag; }, set drag(v) { drag = v; },
      get forecastFrame() { return forecastFrame; }, set forecastFrame(v) { forecastFrame = v; },
      get frame() { return frame; }, set frame(v) { frame = v; },
      get line() { return line; }, set line(v) { line = v; },
      get log() { return log; }, set log(v) { log = v; },
      get motion() { return motion; }, set motion(v) { motion = v; },
      get planning() { return planning; }, set planning(v) { planning = v; },
      get raf() { return raf; }, set raf(v) { raf = v; },
      get resumeFrom() { return resumeFrom; }, set resumeFrom(v) { resumeFrom = v; },
      get resumeTo() { return resumeTo; }, set resumeTo(v) { resumeTo = v; },
      get revision() { return revision; }, set revision(v) { revision = v; },
      get script() { return script; }, set script(v) { script = v; },
      get tool() { return tool; }, set tool(v) { tool = v; },
      get trial() { return trial; }, set trial(v) { trial = v; },
      get typingCard() { return typingCard; }, set typingCard(v) { typingCard = v; },
      get desk(){return desk;},get boardInput(){return boardInput;},
    };
    const viewUI=MW.Features.Composer.BattleEditorView.create({
      st,box,s,fps,update,undo,redo,q,plan,item,cardUI,
      canStepBack,canRetrace,savedHere,pending,
      cards,stopDemo,stop,
      draftRecord:(...a)=>draftRecord(...a),
    });
    const {guide,paint,anchors,historyList,syncHistory,mapCells,lineup,controls,overview,render,queueForecast,drawTrial}=viewUI;
    const actionsUI=MW.Features.Composer.BattleEditorActions.create({
      st,box,s,fps,update,undo,redo,manual,retrace,q,plan,item,tell,
      sound,stop,stopMotion,follow,reset,edit,play,pause,reviewRound,show,
      remember,publish,mutate,travel,held,pending,canDraw,canStepBack,canRetrace,
      savedHere,build,compare,commit,onCommitted,cardUI,stopDemo,stopTrial,
      audition,refreshAnchors:(...a)=>refreshAnchors(...a),
      syncHistory,lineup,mapCells,controls,overview,render,paint,queueForecast,anchors,cards,
    });
    const {deploy,beginDrag,change,pick,step,showRoute,endRound,selectMode,suggestSkill,walkTime,draftRecord,saveAction,moveClip,reorder,finish,stash,openTool,click,camera,field}=actionsUI;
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
