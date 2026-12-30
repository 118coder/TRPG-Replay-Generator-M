/* 工程级角色和技能库：只有卡片。切换页签、编辑或撤销都不建立排演和剧本行。 */
(function(MW){
  'use strict';
  const {BattleDocument:B,BattleCards,BattleWorkbench:{icon}}=MW.Features.Composer;
  // Reopen a single saved board directly from its selected script line. An
  // existing draft or live rehearsal always has priority over the saved copy.
  function selectedBoard(){
    const owner=MW.S.doc,line=MW.S.selection.line,source=MW.EditWorkspace.active;
    if(!line||MW.Composer.doc||MW.EditWorkspace.draft)return null;
    const raw=MW.getLine(line);
    if(!/^\s*<compose>:/.test(raw)||!raw.includes('"battleLog"'))return null;
    try{
      const {layers}=MW.SceneEngine.decode(raw);
      if(layers.length!==1||layers[0].lock||!Array.isArray(layers[0].extra?.battleLog?.moves))return null;
    }catch{return null;}
    return async()=>{
      const board=owner===MW.S.doc&&source===MW.EditWorkspace.active&&MW.Composer.loadSavedBattle(line,raw);
      if(!board)throw Error('当前剧本或草稿已变化，请重新打开战斗剧本。');
      await MW.BattleWorkspace.open(board);
    };
  }
  function create(){
    const box=document.createElement('section'),events=new AbortController(),{signal}=events;
    const s={database:true,page:'cards',tab:'cast',member:0,skillIndex:0,owner:0,find:'',drawer:false,index:0,phase:'frames'};
    const q=selector=>box.querySelector(selector),undo=[],redo=[];
    const fps=MW.S.doc.config.frameRate||30;
    let source=MW.EditWorkspace.battleLibrary,data=B.projectCards(),removeLoad,resume,busy=false,typing=false;
    box.id='btDatabase';box.dataset.page='cards';box.setAttribute('aria-label','战斗数据库');
    box.innerHTML=`<header id="btToolbar" class="bt-row">
      <strong id="btTitle">${icon('cards')}工程数据库</strong>
      <small>卡片随工程保存，修改不影响已有战斗。</small>
      <div class="bt-db-actions bt-row">
        <button id="btUndo" class="btn small ghost" type="button" title="撤销卡片修改 · Ctrl+Z">撤销</button>
        <button id="btRedo" class="btn small ghost" type="button" title="重做卡片修改 · Ctrl+Y">重做</button>
        <button id="btRehearsal" class="btn" type="button" hidden>查看暂存</button>
        <span id="btResume"></span>
        <button id="btShowExamples" class="btn" type="button">${icon('play')}示例战斗</button>
        <button id="btCreate" class="btn primary" type="button">${icon('new')}新建战斗剧本</button>
      </div></header>
      <div id="btWorkspace"><section id="btLibrary" aria-label="工程角色卡和技能卡"></section>
        <aside id="btDrawer"><form id="btForm"></form></aside></div>
      <div class="bt-notice"><span id="btStatus" role="status"></span></div>`;
    function tell(text='',error=false){q('#btStatus').textContent=text;q('#btStatus').classList.toggle('bt-error',error);}
    // 复用卡片表单；用于禁止删除在用卡片的记录仅在本场编辑器里存在。
    const ui=BattleCards.create({box,s,fps,read:()=>({...data,moves:[]}),publish,tell,setBusy:v=>busy=v,signal});
    function history(){
      q('#btUndo').disabled=!undo.length;q('#btRedo').disabled=!redo.length;
      if(box.isConnected)MW.emit('history');
    }
    function setData(next){
      if(signal.aborted||source!==MW.EditWorkspace.battleLibrary||!MW.S.doc)throw Error('当前工程数据库已变动，请重新打开。');
      // 用原生战斗规则验证卡片，不生成演出层、时间轴或回放。
      MW.BattleScene.compile(B.blank(next),fps);
      MW.EditWorkspace.saveBattleLibrary(next);
      source=MW.EditWorkspace.battleLibrary;data=next;
    }
    function publish({cast,skills},{partial=false}={}){
      const next={cast,skills},previous=data;
      if(JSON.stringify(next)===JSON.stringify(previous))return;
      setData(next);undo.push(previous);if(undo.length>50)undo.shift();redo.length=0;
      if(partial)ui.updateRow();else ui.render();history();tell();
    }
    function travel(from,to){
      if(busy||!from.length)return;
      const previous=data;setData(from.at(-1));from.pop();to.push(previous);
      if(!data.cast.some(a=>a.id===s.owner))s.owner=0;
      s.index=0;ui.render();history();tell();
    }
    function report(err){if(!signal.aborted){tell(err.message,true);ui.render();}}
    box.addEventListener('click',async e=>{
      const b=e.target.closest('button');if(!b||b.disabled||busy||!box.isConnected)return;
      const [cmd,value]=(b.dataset.bt||'').split(':');
      try{
        if(b.id==='btCreate')return await MW.BattleWorkspace.open(null,true);
        if(b.id==='btShowExamples')return MW.Features.Composer.BattleShowcase.open();
        if(b.id==='btRehearsal')return await MW.BattleWorkspace.reviewRehearsal();
        if(b.id==='btContinue')return await resume();
        if(b.id==='btUndo')return travel(undo,redo);
        if(b.id==='btRedo')return travel(redo,undo);
        tell();ui.click(b,cmd,value,+value);
      }catch(err){report(err);}
    },{signal});
    q('#btForm').oninput=e=>{if(['btName','btHp'].includes(e.target.id))typing=true;};
    q('#btForm').onsubmit=e=>{e.preventDefault();document.activeElement?.blur();};
    box.addEventListener('change',e=>{typing=false;if(!busy)ui.change(e.target).catch(report);},{signal});
    box.addEventListener('focusout',()=>{typing=false;},{signal});
    box.addEventListener('keydown',e=>{
      if(e.key!=='Escape'||e.isComposing||!s.drawer||busy)return;
      e.stopPropagation();e.preventDefault();document.activeElement.blur();s.drawer=false;ui.render();
      q(`[data-bt="item:${s.tab==='cast'?s.member:s.skillIndex}"]`)?.focus();
    },{signal});
    function hide(){
      if(box.contains(document.activeElement))document.activeElement.blur();
      removeLoad?.();removeLoad=null;resume=null;ui.pause();box.remove();
    }
    function show(root,session,board,continueWork){
      if(source!==MW.EditWorkspace.battleLibrary){
        data=B.projectCards();source=MW.EditWorkspace.battleLibrary;undo.length=redo.length=0;
        s.drawer=false;s.owner=0;ui.render();
      }
      resume=session||board?continueWork:selectedBoard();
      q('#btRehearsal').hidden=!MW.EditWorkspace.rehearsal;
      q('#btResume').innerHTML=resume?`<button id="btContinue" class="btn" type="button">${session?'返回当前排演':'继续编辑当前战斗'}</button>`:'';
      root.replaceChildren(box);history();ui.redraw();removeLoad=MW.on('asset-loaded',ui.redraw);
    }
    ui.render();
    return {show,hide,dispose(){events.abort();hide();ui.stopDemo();},
      get busy(){return busy;},get pending(){return busy||typing;},
      flush(){if(busy){MW.toast('图片还在导入，请稍后保存。','warn');return false;}
        if(typing&&box.contains(document.activeElement))document.activeElement.blur();return true;},
      get canUndo(){return !busy&&!!undo.length;},get canRedo(){return !busy&&!!redo.length;},
      undo:()=>q('#btUndo').click(),redo:()=>q('#btRedo').click()
    };
  }
  MW.Features.Composer.BattleDatabase={create};
})(window.MW);
