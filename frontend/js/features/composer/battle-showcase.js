/* 独立的战斗示例。预览不接管当前工程或排演。 */
(function(MW){
  'use strict';
  const {esc,BattlePresets:presets}=MW;
  const {BattleDocument:B,BattleWorkbench:{icon}}=MW.Features.Composer;
  const fps=30;
  const lens={wide:'全景',push:'推进',orbit:'环绕',shoulder:'越肩',first:'第一人称',third:'第三人称'};
  const timecode=f=>Math.floor(f/fps/60)+':'+String(Math.floor(f/fps)%60).padStart(2,'0');
  const place=([x,z])=>String.fromCharCode(68+x)+(z+3);
  // Each route and starting square is authored here. Neither the sample player
  // nor the copy command populates the user's board or calls a path finder.
  const cast=(id,name,src,x,z)=>({id,name,src,x,z,hp:100,skillIds:[],team:id===1?'ally':'enemy'});
  const say=(actor,text,ms=2300,shot='push')=>({kind:'say',actor,target:actor,text,ms,shot});
  const walk=(actor,path,ms,shot='wide')=>({kind:'walk',actor,target:actor,path,ms,shot});
  const turn=degrees=>({kind:'rotate',actor:0,target:0,degrees,ms:1200,shot:'wide'});
  const gesture=(actor,target,gesture)=>({kind:'interact',actor,target,gesture,ms:1200,shot:'wide'});
  const use=(actor,target,preset,shot,amount)=>({kind:'attack',actor,target,preset,shot,amount});
  function stories(){
    return [
      {id:'snow',title:'雪关问剑',topic:'走位与反击',cover:'moon',
        intro:'守关人说，过门要接住三招。来客偏偏只带了一把伞。',
        cast:[cast(1,'阿砚','bai-normal',-2,1),cast(2,'墨锋','hei-cold',2,-1)],
        rounds:[
          [say(2,'接得住三招，山门就开。',2300,'wide'),walk(1,[[-1,1],[-1,0],[0,0],[0,1]],1700),
           use(2,1,'frost','wide')],
          [say(1,'一招。雪还没沾到伞面。'),use(1,2,'moon','orbit'),
           walk(2,[[2,0],[2,1]],1100,'third'),use(2,1,'blade','shoulder')],
          [say(2,'最后一招，你可看好了。'),use(1,1,'aegis','push'),
           gesture(2,1,'bow'),say(2,'请。第三招，是礼数。',2400,'wide')]
        ]},
      {id:'bamboo',title:'竹间归蝶',topic:'救援与回复',cover:'butterfly',
        intro:'药师误闯了自己设下的阵。要救他，先得让一只蝴蝶想起回家的路。',
        cast:[cast(1,'小篱','bai-think',-2,0),cast(2,'乌青','hei-scared',2,1)],
        rounds:[
          [say(2,'别进来！竹阵认错人了。'),use(2,1,'thorn','push',24),
           walk(1,[[-2,1],[-1,1],[0,1],[0,0],[-1,0]],1900,'wide')],
          [say(1,'低头。借一道雷，劈开藤蔓。',2700),use(1,2,'storm','wide',32),
           walk(2,[[1,1],[1,0]],1000),use(2,1,'lotus','orbit',-24)],
          [say(1,'你看，蝶还认得你的手。'),use(1,2,'butterfly','wide',-32),
           gesture(2,1,'nod'),say(2,'走吧，跟着它回家。',2200,'wide')]
        ]},
      {id:'aether',title:'云港末班船',topic:'旋转与镜头',cover:'meteor',
        intro:'守港人刚收起缆绳，天空就裂开了。能借着一阵流星，把最后一艘船送出港吗？',
        cast:[cast(1,'星灯','bai-angry',-2,1),cast(2,'夜巡','hei-angry',2,-1)],
        rounds:[
          [say(2,'天上那个洞，正把船往回吸！',2600,'wide'),use(2,1,'void','first'),
           walk(1,[[-1,1],[0,1],[0,0]],1400,'third'),use(1,2,'blaze','wide')],
          [turn(40),say(1,'转舵！把船头对着流星！',2400),use(2,1,'meteor','orbit'),
           turn(-40)],
          [walk(2,[[2,0],[2,1]],1200,'wide'),use(1,2,'tide','wide'),
           gesture(1,2,'cheer'),say(2,'好险。现在谁去补船底？',2500,'wide')]
        ]}
    ];
  }

  function prepare(story){
    const log={version:2,hud:true,appearance:{scenery:story.id,dialogue:true,
      widgets:{round:{enabled:true},order:{enabled:true}}},
      cast:structuredClone(story.cast),lineup:story.cast.map(a=>a.id),skills:[],moves:[]};
    for(const [r,rows] of story.rounds.entries()){
      for(const {preset,...row} of rows){
        if(preset){
          const card=presets.get(preset);
          if(!card)throw Error('请使用配套的技能库和规则包。');
          const id=log.skills.length+1;
          log.skills.push({id,name:card.name,preset,style:card.style,frames:[]});
          log.cast.find(a=>a.id===row.actor).skillIds.push(id);
          Object.assign(row,{skill:id,amount:row.amount??card.amount,ms:card.ms});
        }
        log.moves.push({...row,id:log.moves.length+1,round:r+1});
      }
    }
    const rev=B.build(log,fps);
    rev.doc.name=story.title;
    return {...rev,log};
  }

  // Build from a fresh built-in template, never from S.doc. This call intentionally
  // omits all current-project context, including mediaSource, paths and episodes.
  async function saveExample(story,rev,name,stillOpen){
    const {doc}=await MW.api.sample();
    if(!stillOpen())return;
    if(!doc||doc===MW.S.doc)throw Error('示例工程未读到，请重试。');
    const {log}=rev;
    doc.meta={...doc.meta,name,describe:story.intro};
    doc.config.frameRate=fps;
    doc.rgl=MW.SceneEngine.encode(rev.doc);
    doc.overrides.lines={};
    const workspace=MW.EditWorkspace.ensure(doc);
    workspace.sources.script.line=1;
    workspace.battleLibrary={cast:log.cast.map(({x,z,...a})=>a),skills:log.skills};
    return MW.api.save(name,doc,undefined,{action:'createIndependent'});
  }

  function shots(rev){
    const {plan,log}=rev;
    return plan.items.map((item,i)=>{
      const row=log.moves[i],skill=log.skills[item.skill];
      const actor=log.cast[item.actor],target=log.cast[item.target];
      const headline=MW.BattleScene.title(log,item,row);
      const detail=row.kind==='say'?row.text:row.kind==='walk'?row.path.map(place).join(' → '):
        row.kind==='rotate'?'镜头跟随棋盘':row.kind==='interact'?target.name:
        `${target.name} · ${row.amount===0?'不扣血':row.amount>0?'-'+row.amount+' HP':'+'+(-row.amount)+' HP'}`;
      const start=i===0||row.round!==log.moves[i-1].round;
      const art=skill?presets.icon(skill.preset):icon(row.kind==='rotate'?'camera':row.kind);
      return `${start?`<h4>第 ${row.round} 回合</h4>`:''}
        <button type="button" data-bs-shot="${i}" aria-pressed="false">
          ${art}<span><b>${row.kind==='rotate'?'':esc(actor.name)+' · '}${esc(headline)}</b>
          <small>${esc(detail)}</small></span>
          <span><time>${timecode(item.start)}</time><small>${lens[row.shot]}</small></span>
        </button>`;
    }).join('');
  }

  function open(){
    const list=stories();
    let disposed=false,busy=false,release=()=>{};
    const intro='试播只在这里进行，当前剧本和排演会保留。';
    MW.Dialogs.open({title:'示例战斗',size:'wide bt-showcase-modal',noPad:true,
      body:`<section id="btShowcase">
        <div class="bs-picks" role="group" aria-label="选择战斗">
          ${list.map(item=>`<button type="button" data-bs-story="${item.id}" aria-pressed="false">
            ${presets.icon(item.cover)}<span><b>${esc(item.title)}</b><small>${esc(item.topic)}</small></span>
          </button>`).join('')}
        </div>
        <div class="bs-body">
          <div class="bs-stage">
            <p class="bs-intro"></p>
            <div class="bs-screen"><canvas width="1920" height="1080" aria-label="战斗试播"></canvas></div>
            <div class="bs-player">
              <button type="button" class="btn small" id="bsPlay">播放</button>
              <button type="button" class="btn small ghost" id="bsStep" title="单独回放当前行动">播这步</button>
              <button type="button" class="btn small ghost" id="bsStart" title="从第一步开始播放">从头播</button>
              <input id="bsSeek" type="range" aria-label="战斗进度" min="0" step="1" value="0">
              <output id="bsTime"></output>
            </div>
          </div>
          <aside class="bs-scenes"><div class="bs-heading"><b>行动分镜</b><small>点选查看</small></div>
            <div class="bs-list" role="group" aria-label="跳到指定行动"></div></aside>
        </div>
      </section>`,
      footer:`<div id="bsStatus" role="status">${intro}</div>
        <div class="right" id="bsActions">
          <button class="btn ghost" type="button" data-close="1">关闭</button>
          <button type="button" id="bsCopy" class="btn primary">另存为独立工程</button>
        </div>
        <form id="bsSave" hidden>
          <input id="bsName" class="input" maxlength="54" aria-label="新工程名" required>
          <button type="button" id="bsCancel" class="btn ghost">取消</button>
          <button type="submit" class="btn primary" id="bsCreate">新建副本</button>
        </form>`,
      beforeClose:()=>!busy,
      onClose(){disposed=true;release();},
      mount(box){
        const q=s=>box.querySelector(s),all=s=>Array.from(box.querySelectorAll(s));
        const tabs=all('[data-bs-story]'),rows=q('.bs-list'),canvas=q('canvas'),play=q('#bsPlay'),seek=q('#bsSeek');
        const form=q('#bsSave'),status=q('#bsStatus'),name=q('#bsName'),actions=q('#bsActions');
        const abort=new AbortController(),{signal}=abort;
        let current,rev,items=[],selected=-1,frame=0,playing=false,raf=0,redraw=0;
        function tell(text,error=false){
          status.textContent=text;status.classList.toggle('bs-error',error);
        }
        function stop(){
          cancelAnimationFrame(raf);playing=false;play.textContent=frame>=+seek.max?'重播':'播放';
        }
        function draw(at){
          if(disposed||!rev)return;
          frame=Math.min(rev.plan.total-1,Math.max(0,Math.round(at)));
          const missing=B.preview(canvas,rev,frame);
          canvas.setAttribute('aria-busy',String(missing.size>0));
          seek.value=frame;
          q('#bsTime').textContent=timecode(frame)+' / '+timecode(rev.plan.total);
          const index=rev.plan.items.findIndex(k=>frame<k.end);
          if(selected!==index){
            items[selected]?.setAttribute('aria-pressed','false');
            selected=index;const b=items[index];
            b.setAttribute('aria-pressed','true');
            const rect=b.getBoundingClientRect(),area=rows.getBoundingClientRect();
            if(rect.top<area.top||rect.bottom>area.bottom)rows.scrollTop+=rect.top-area.top-area.height/3;
          }
        }
        function start(from,end=rev.plan.total-1){
          stop();playing=true;play.textContent='暂停';
          const time=performance.now();
          draw(from);
          const next=stamp=>{
            if(disposed||!playing)return;
            const n=Math.min(end,from+Math.max(0,Math.floor((stamp-time)*fps/1000)));
            if(n!==frame)draw(n);
            if(n>=end)stop();else raf=requestAnimationFrame(next);
          };
          raf=requestAnimationFrame(next);
        }
        function cue(i){
          const item=rev.plan.items[i];
          const moment=rev.log.moves[i].kind==='attack'?item.hit+(item.end-item.hit)*.12:
            item.start+(item.end-item.start)*.5;
          draw(moment);
        }
        function allowEdit(v){
          form.hidden=!v;actions.hidden=v;
          for(const b of tabs)b.disabled=v;
        }
        function choose(index){
          stop();
          current=list[index];
          rev=prepare(current);
          items=[];selected=-1;
          tabs.forEach((b,i)=>b.setAttribute('aria-pressed',String(index===i)));
          q('.bs-intro').textContent=current.intro;
          rows.innerHTML=shots(rev);items=all('[data-bs-shot]');rows.scrollTop=0;
          q('.bs-heading small').textContent=`${items.length} 步 · 点选查看`;
          seek.max=rev.plan.total-1;
          const shot=rev.log.moves.findIndex(m=>rev.log.skills[m.skill-1]?.preset===current.cover);
          cue(shot);
          play.textContent='播放';tell(intro);
        }
        tabs.forEach((b,i)=>b.onclick=()=>choose(i));
        rows.onclick=e=>{
          const b=e.target.closest('[data-bs-shot]');if(!b)return;
          stop();cue(+b.dataset.bsShot);play.textContent='播放';
        };
        play.onclick=()=>playing?stop():start(frame>=+seek.max?0:frame);
        q('#bsStep').onclick=()=>{
          const item=rev.plan.items[selected];
          start(item.start,item.end-1);
        };
        q('#bsStart').onclick=()=>start(0);
        seek.oninput=()=>{draw(+seek.value);stop();};
        q('#bsCopy').onclick=()=>{
          stop();allowEdit(true);name.value=current.title+'·战斗示例';
          tell('副本保存在本机工程库，不会切换或覆盖当前工程。');
          name.focus();name.select();
        };
        q('#bsCancel').onclick=()=>{allowEdit(false);tell(intro);q('#bsCopy').focus();};
        form.onsubmit=async e=>{
          e.preventDefault();if(busy||disposed||form.hidden)return;
          const title=name.value.trim();
          if(!/^[\p{L}\p{N}_·][\p{L}\p{N}_·-]{0,53}$/u.test(title)||title.endsWith('-')){
            tell('请用汉字、字母、数字、中点或下划线命名，短横线可放在中间。',true);name.focus();return;
          }
          stop();busy=true;
          for(const n of form.elements)n.disabled=true;
          const owner=MW.S.doc;
          tell('正在新建独立工程…');
          try{
            const result=await saveExample(current,rev,title,()=>!disposed&&owner===MW.S.doc);
            if(disposed)return;
            if(!result){tell('当前工程已变化，已取消新建。',true);return;}
            allowEdit(false);
            tell(`已保存「${result.name}」。回首页打开它，选「战斗剧本 → 继续编辑当前战斗」。`);
            q('#bsCopy').focus();
          }catch(err){
            if(disposed)return;
            const conflict=err.payload?.error;
            if(conflict?.reason==='nameOccupied'){
              tell('已有同名工程，原文件未动。请换名后再点新建副本。',true);
              if(conflict.copyName?.length<=54)name.value=conflict.copyName;
            }else tell(err.message||'未能创建副本。',true);
          }finally{
            busy=false;
            for(const n of form.elements)n.disabled=false;
            if(!disposed&&!form.hidden){name.focus();name.select();}
          }
        };
        const off=MW.on('asset-loaded',()=>{
          if(!playing&&!redraw)redraw=requestAnimationFrame(()=>{redraw=0;if(!playing)draw(frame);});
        });
        document.addEventListener('visibilitychange',()=>{if(document.hidden)stop();},{signal});
        release=()=>{stop();cancelAnimationFrame(redraw);abort.abort();off();};
        choose(0);
      }
    });
  }
  MW.Features.Composer.BattleShowcase=Object.freeze({open});
})(window.MW);
