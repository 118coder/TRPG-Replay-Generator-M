/* Layer: feature (composer)
 * Responsibility: Battle editor preview painting, anchor list, history/map/lineup/controls/overview rendering, and forecast/trial drawing.
 * Depends on: injected ctx (live `st` state accessors + callbacks) from battle-editor.js.
 * Exposes: MW.Features.Composer.BattleEditorView.create(ctx).
 */
(function (MW) {
  'use strict';
  const { clamp } = MW;
  const { BattleDocument: B, BattlePanels: P, BattleDeployment: D } = MW.Features.Composer;
  const { btn } = P;

  function create(ctx) {
    const {
      st, box, s, fps, update, undo, redo, q, plan, item, cardUI,
      canStepBack, canRetrace, savedHere, pending, draftRecord,
      cards, stopDemo, stop,
    } = ctx;

    function guide(){
      if(st.motion?.tail)return st.motion.tail;
      if(s.page==='lineup'||s.page==='home'&&s.setup)return D.view(st.log,s.setup,s.page==='lineup'?s.placeId:0);
      if(s.page==='home'){
        const {tiles,hp,active,turn}=plan();
        return {tiles,hp,active,turn,actor:-1,target:-1,path:[]};
      }
      if(!st.planning||s.page!=='play')return null;
      const start=item(s.edit||s.before),a=s.action;
      const state={round:a.round,turn:start?.turn??plan().turn??0,tiles:start?.tiles||plan().tiles,hp:start?.before||plan().hp,active:plan().active};
      if(s.mode==='rotate')return {...state,actor:-1,target:-1,path:[],degrees:a.degrees};
      if(!a.actor)return null;
      const actor=st.log.cast.findIndex(m=>m.id===a.actor),target=st.log.cast.findIndex(m=>m.id===a.target);
      const shot=a.shot;
      if(s.path.length&&['attack','interact'].includes(s.mode)&&!st.motion){
        // Plan the attack from the final cell, never from the start of the walk.
        return {...state,actor,target,shot,path:[],tiles:state.tiles.map((p,i)=>i===actor?s.path.at(-1):p)};
      }
      return {...state,actor,target,shot,path:s.path};
    }
    function paint(t=st.frame){
      if(st.closed||s.page==='cards'||(s.page==='home'&&st.tool))return;
      if(st.trial){drawTrial();return;}
      const plan=st.revision.plan;
      st.frame=clamp(Math.round(t),0,Math.max(0,plan.total-1));
      const guideState=guide();
      if(guideState)guideState.progress=st.motion?st.motion.step/st.motion.path.length:1;
      const missing=B.preview(q('#btCanvas'),st.revision,st.frame,guideState,st.drag?.view);
      q('#btMissing').textContent=missing.size?'缺少素材：'+[...missing].join('、'):'';
      const slider=q('#btSeek');slider.max=String(Math.max(0,plan.total-1));slider.value=String(st.frame);
      q('#btClock').textContent=`${(st.frame/fps).toFixed(2)} / ${(plan.total/fps).toFixed(2)} 秒`;
      if(s.page==='play'){
        const i=plan.items.findIndex(m=>st.frame<m.end),move=guideState||st.log.moves[i];
        const angle=move?.degrees? '旋转地图':P.shots.find(([key])=>key===move?.shot)?.[1]||'透视镜头';
        const badge=q('#btLensName');if(badge.textContent!==angle)badge.textContent=angle;
        if(plan.items[i]&&q('#btRoundSelect').value!==String(plan.items[i].round))q('#btRoundSelect').value=plan.items[i].round;
        st.desk.follow(plan.items[i],st.frame);
      }
    }
    function anchors(query=''){
      if(update)return;
      const options=[[st.line,`当前选中行 · 第 ${st.line} 行`]],seen=new Set();
      const filter=query.trim().toLowerCase();let found=0;
      for(const seg of MW.S.tl?.segments||[]){
        const d=seg.dialogue,n=seg.line;if(!d?.text||!n||seen.has(n))continue;
        seen.add(n);
        const name=d.speakers?.[0]?.name||'旁白',desc=`第 ${n} 行 · ${name}：${d.text}`;
        if(n===st.line){options[0][1]=desc.slice(0,80);continue;}
        if(s.after!==n&&(found>=100||filter&&!desc.toLowerCase().includes(filter)))continue;
        options.push([n,desc.slice(0,80)]);found++;
        if(found>=100&&seen.has(s.after))break;
      }
      q('#btAnchor').innerHTML=P.opts(options,s.after);
    }
    function historyList(){
      st.desk.cancelSort();syncHistory();
      q('#btCount').textContent=`${st.log.moves.length} 步`;
      const rounds=[...new Set(plan().items.map(m=>m.round))];
      q('#btRoundSelect').innerHTML=P.opts(rounds.map(r=>[r,`第 ${r} 回合`]),rounds.at(-1));
      q('#btReview').hidden=!rounds.length;
      q('.bt-track').innerHTML=P.history(st.log,plan(),s);
      q('#btHud').checked=st.log.hud!==false;
      q('#btRoundHud').checked=st.log.appearance?.round??st.log.hud??true;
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
      st.boardInput.cancel();
      q('#btMap').innerHTML=P.map(st.log,plan(),s);
      const now=q('.bt-map-scroll');now.scrollLeft=x;now.scrollTop=y;
      st.boardInput.restore(cursor,focused);
    }
    function lineup(){
      const setup=D.current(st.log,s.setup);
      if(!st.log.cast.some(a=>a.id===s.placeId)||D.fixed(st.log,setup,s.placeId))s.placeId=D.next(st.log,setup);
      const scroll=q('.bt-roster')?.scrollTop||0;
      mapCells();q('#btForm').innerHTML=P.lineup(st.log,s);
      const list=q('.bt-roster');list.scrollTop=scroll;
      const selected=list.querySelector('[aria-pressed=true]');
      if(selected){
        const row=selected.getBoundingClientRect(),clip=list.getBoundingClientRect();
        if(row.top<clip.top)list.scrollTop+=row.top-clip.top;
        else if(row.bottom>clip.bottom)list.scrollTop+=row.bottom-clip.bottom;
      }
      q('#btPosition').textContent=`开场布阵 · 已放置 ${setup.pieces.size} 人`;
    }
    function controls(){
      mapCells();
      const form=q('#btForm');form.innerHTML=P.actionForm(st.log,plan(),s);form.scrollTop=0;
      const trail=q('.bt-trail');if(trail)trail.scrollLeft=trail.scrollWidth;
      // A drafted route belongs to its mover, even when a skill is being set up.
      if(s.path.length&&q('#btActor'))q('#btActor').disabled=true;
      queueForecast();
      syncHistory();
      q('#btReset').hidden=true;
    }
    function overview(){
      q('#btForm').innerHTML=P.home(st.log,plan(),s.setup);
      q('#btRoster').innerHTML=P.roster(st.log,plan(),s.setup);
      q('#btPosition').textContent=s.setup?s.setup.pieces.size?`已放置 ${s.setup.pieces.size} 人`:'等待布阵':st.log.moves.length?`第 ${B.currentRound(st.log)} 回合 · 下一步站位`:'开场站位';
    }
    function render(t=st.frame){
      stopDemo();stop();const page=s.page,editing=page==='play';
      box.dataset.page=page;if(!editing)st.desk.focus(false);
      q('#btTitle').textContent={home:'战斗剧本',cards:'本场角色与技能',lineup:'开场布阵',play:'战斗演出'}[page];
      q('#btShelf').innerHTML=P.shelf(st.log,s);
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
    // Reuse the real planner, including reordering across rounds and HP clamps.
    // Editing a number should not build document layers or touch the undo stack.
    function queueForecast(){
      if(st.forecastFrame||s.mode!=='attack')return;
      st.forecastFrame=requestAnimationFrame(()=>{
        st.forecastFrame=0;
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
      const {result,at,start,end}=st.trial;
      const missing=B.preview(q('#btCanvas'),result,at);
      q('#btMissing').textContent=missing.size?'缺少素材：'+[...missing].join('、'):'';
      q('#btTrialTime').textContent=`试演 · ${((at-start)/fps).toFixed(1)} / ${((end-start)/fps).toFixed(1)} 秒`;
    }

    return { guide, paint, anchors, historyList, syncHistory, mapCells, lineup, controls, overview, render, queueForecast, drawTrial };
  }

  MW.Features.Composer.BattleEditorView = { create };
})(window.MW);
