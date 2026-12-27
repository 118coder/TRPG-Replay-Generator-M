/* 演出台专属战斗日志。全部编辑先留在弹窗副本里，确认时才生成一次演出历史。 */
(function(MW){
  'use strict';
  const {esc,clamp,Dialogs:D,SceneEngine:E}=MW,B=MW.Features.Composer.BattleDocument;
  const shots=[['push','跟随推进'],['orbit','侧向环绕'],['wide','全景固定']];
  const graphics=[['slash','斩击'],['pulse','星环'],['heal','回春']];
  const portrait=[['bai-normal','小白 · 默认'],['bai-angry','小白 · 生气'],['hei-normal','小黑 · 默认'],['hei-cold','小黑 · 冷淡']];
  const opts=(arr,v)=>arr.map(([k,name])=>`<option value="${esc(String(k))}"${String(v)===String(k)?' selected':''}>${esc(name)}</option>`).join('');
  const choices=arr=>arr.map(a=>[a.id,a.name]);
  const tile=a=>`${a.x},${a.z}`;
  const allTiles=Array.from({length:35},(_,i)=>{const x=i%7-3,z=Math.floor(i/7)-2;return [`${x},${z}`,`${String.fromCharCode(65+x+3)}${z+3} · ${z<0?'后排':z>0?'前排':'中排'}`];});
  const roundOf=log=>log.moves.at(-1)?.round||1;
  const btn=(cmd,s,cl='',disabled=false)=>`<button type="button" class="btn ${cl}" data-bt="${cmd}" ${disabled?'disabled':''}>${esc(s)}</button>`;
  const input=(id,label,min,max,value,step=1)=>`<label>${label}<input class="input" type="number" id="${id}" min="${min}" max="${max}" step="${step}" value="${value}" required></label>`;
  const select=(id,label,items,v)=>`<label>${label}<select class="select" id="${id}">${opts(items,v)}</select></label>`;
  const delta=n=>n===0?'0':`${n<0?'+':'−'}${Math.abs(n)}`;
  const sequenceOrder=(a,b)=>a.name.localeCompare(b.name,'zh-CN',{numeric:true});
  function openBattle({fps,original,board,update,compare,commit}){
    if(document.querySelector('#modalRoot.open #battleEditor'))return;
    const events=new AbortController();
    let log=structuredClone(board?.extra?.battleLog||B.blank()),revision=B.build(log,fps,original,board?.id);
    const initial=JSON.stringify(log),undo=[],redo=[];
    let tab='act',busy=false,closed=false,removeLoad,raf=0,frame=0,focusId=0,editId=0,member=0,skillIndex=0,box;
    const fresh=()=>({round:roundOf(log),amount:0,ms:1800,shot:'push',actor:0,skill:0,target:0});
    let action=fresh(),pendingFields=false,resumeFrom=null;
    const q=s=>box.querySelector(s);
    const tell=(s,error=false)=>{q('#btStatus').textContent=s;q('#btStatus').classList.toggle('bt-error',error);};
    const stop=()=>{resumeFrom=null;cancelAnimationFrame(raf);raf=0;if(!closed&&box)q('#btPlay').textContent='播放全部';};
    const selected=()=>revision.plan.items.find(m=>m.id===focusId);
    const next=()=>{editId=0;action=fresh();};
    function paint(t=frame){
      if(closed)return;
      const {doc,board:stage,plan,time}=revision;
      frame=clamp(Math.round(t),0,Math.max(0,plan.total-1));
      const g=q('#btCanvas').getContext('2d');
      const at=time(frame),pose=E.pose(stage,at);
      g.setTransform(1,0,0,1,0,0);g.fillStyle='#06111e';g.fillRect(0,0,1920,1080);
      g.save();g.translate(pose.x,pose.y);g.rotate(pose.r*Math.PI/180);g.scale((stage.flip?-1:1)*pose.s/100,(stage.flipY?-1:1)*pose.s/100);g.translate(-960-(+stage.extra?.anchor?.x||0),-540-(+stage.extra?.anchor?.y||0));g.globalAlpha=pose.o/100;
      const missing=new Set();MW.BattleScene.draw(g,stage,at,doc.fps,missing);g.restore();
      q('#btMissing').textContent=missing.size?'缺少素材：'+[...missing].join('、'):'';
      const slider=q('#btSeek');slider.max=String(Math.max(0,plan.total-1));slider.value=String(frame);
      q('#btClock').textContent=`${(frame/fps).toFixed(2)} / ${(plan.total/fps).toFixed(2)} 秒`;
      const showing=plan.items.find(m=>frame<m.end);
      for(const el of box.querySelectorAll('[data-bt-row]'))el.classList.toggle('is-playing',showing?.id===+el.dataset.btRow);
    }
    function play(start,end){
      stop();if(end<=start)return;
      const since=performance.now();q('#btPlay').textContent='暂停';paint(start);
      function tick(now){
        if(closed)return;
        const at=start+Math.floor((now-since)*fps/1000);
        if(at>=end){stop();paint(end-1);return;}
        if(at!==frame)paint(at);raf=requestAnimationFrame(tick);
      }
      raf=requestAnimationFrame(tick);
    }
    function historyList(){
      const list=q('#btLog');const {plan}=revision;
      q('#btCount').textContent=`${log.moves.length} 次行动`;
      q('#btUndo').disabled=!undo.length;q('#btRedo').disabled=!redo.length;
      for(const el of box.querySelectorAll('#btPlay,#btSeek,#btApply,#btPost'))el.disabled=!plan.total;
      q('#btHud').checked=log.hud!==false;
      list.innerHTML=plan.items.map((m,i)=>{
        const a=log.cast[m.actor],b=log.cast[m.target],move=log.moves[i];
        const title=`${a.name} · ${log.skills[m.skill].name} → ${b.name}`;
        return `<div data-bt-row="${m.id}" class="bt-line${editId===m.id?' editing':''}">
          <button type="button" data-bt="row:${m.id}" title="修改第 ${i+1} 次行动：${esc(title)}"><b>第 ${m.round} 回合</b><span>${esc(title)}</span><small>${delta(move.amount)}　HP ${m.after[m.target]}</small></button>
          ${btn('replay:'+m.id,'回放','small ghost')}
        </div>`;
      }).join('')||'<p class="bt-note">还没有行动。先选出手人和技能，填好伤害，再点目标。点日志可以返回修改。</p>';
      if(focusId)list.querySelector(`[data-bt-row="${focusId}"]`)?.scrollIntoView({block:'nearest'});
    }
    function fields(){return `<div class="bt-fields">
      ${input('btRound','回合',1,9999,action.round)}${input('btDamage','伤害（负数回血）',-999999,999999,action.amount)}
      ${input('btSeconds','时长（秒）',0.6,8,action.ms/1000,0.001)}${select('btShot','镜头',shots,action.shot)}</div>`;}
    function actions(){
      if(editId){
        const i=log.moves.findIndex(x=>x.id===editId),move=log.moves[i];
        return `<div class="bt-row"><b>修改行动 ${i+1}</b>${btn('new','＋ 继续录入','small ghost')}</div>
          <div class="bt-fields">${select('btActor','出手人',choices(log.cast),action.actor)}${select('btTarget','目标',choices(log.cast),action.target)}</div>
          ${select('btSkill','技能',choices(log.skills),action.skill)}${fields()}
          <div class="bt-row">${btn('up','上移','small',log.moves[i-1]?.round!==move.round)}${btn('down','下移','small',log.moves[i+1]?.round!==move.round)}${btn('delete','删除这次','small ghost')}</div>
          ${btn('edit','更新并回放','primary bt-wide')}<p class="bt-note">同回合可以上下调换。修改回合数后，日志会按回合重排并重算后面的 HP。</p>`;
      }
      const i=action.actor?action.skill?2:1:0;
      const rows=i===1?log.skills:log.cast;
      const heading=['谁先行动？','选择技能','选择目标，记录并播放'][i];
      const status=action.actor?`${log.cast.find(a=>a.id===action.actor)?.name||''}${action.skill?'  /  '+log.skills.find(a=>a.id===action.skill)?.name:''}`:'自由决定顺序';
      return `<div class="bt-row"><b>第 ${i+1} 步 · ${heading}</b>${i?btn('back','上一步','small ghost'):''}</div>
        <p class="bt-note">${esc(status)}</p>${i===2?fields():''}
        <div class="bt-picks">${rows.map((a,n)=>`<button type="button" data-bt-pick="${['actor','skill','target'][i]}" data-id="${a.id}"><b>${esc(a.name)}</b><small>${i===1?(a.style==='frames'?`${a.frames.length} 张序列帧`:graphics.find(([key])=>key===a.style)?.[1]):`HP ${revision.plan.hp[n]} / ${a.hp}`}</small></button>`).join('')}</div>
        ${i===0?`<div class="bt-row"><b>第 ${action.round} 回合</b>${btn('round','下一回合','small',action.round>=9999)}</div>`:''}
        <p class="bt-note">${['不用计算行动力。选人后挑动画，再填数值。','只选动画，不自动判定伤害和命中。','先填伤害，再点目标。正数扣血，负数回血，0 只演出。'][i]}</p>`;
    }
    function settings(cast){
      const list=cast?log.cast:log.skills,index=cast?member:skillIndex,item=list[index];
      const used=log.moves.some(m=>cast?m.actor===item.id||m.target===item.id:m.skill===item.id);
      const spots=allTiles.filter(([v])=>!log.cast.some(a=>a!==item&&tile(a)===v));
      return `<div class="bt-row">${select('btMember',cast?'角色卡':'技能',choices(list),item.id)}${btn('add',cast?'添加角色':'添加技能','small',list.length>=(cast?10:16))}</div>
        <label>名称<input id="btName" class="input" maxlength="24" value="${esc(item.name)}"></label>
        ${cast?`<div class="bt-fields">${input('btHp','初始 HP',1,999999,item.hp)}${select('btTile','棋盘站位',spots,tile(item))}</div>
        ${select('btPortrait','人物图片',portrait.some(([v])=>v===item.src)?portrait:[...portrait,[item.src,'当前图片']],item.src)}`:
        select('btStyle','动画',item.style==='frames'?[...graphics,['frames',`已导入 ${item.frames.length} 帧`]]:graphics,item.style)}
        <label class="bt-file">${cast?'导入人物图片':'按文件名导入序列帧'}<input id="btFiles" type="file" accept="image/png,image/jpeg,image/webp" ${cast?'':'multiple'}></label>
        <p class="bt-note">${cast?'立绘建议使用透明 PNG。左上角是 A1，每格只放一人。':'每组 1–60 张，按文件名中的数字排序，例如 2 在 10 之前。支持 PNG、JPEG、WebP。'} 导入会加入本机素材库。</p>
        ${btn('remove',cast?'移除角色':'移除技能','small ghost',used||list.length<=(cast?2:1))}
        ${used?'<p class="bt-note">日志里已使用，请先修改对应行动再移除。</p>':''}`;
    }
    function form(){
      pendingFields=false;q('#btReset').hidden=true;
      for(const el of box.querySelectorAll('[data-bt-tab]'))el.setAttribute('aria-pressed',String(tab===el.dataset.btTab));
      q('#btForm').innerHTML=tab==='act'?actions():settings(tab==='cast');q('#btForm').scrollTop=0;
    }
    function refresh(playOne=false){
      stop();historyList();form();const row=selected();paint(row?.hit??0);
      if(row&&playOne)play(row.start,row.end);
    }
    function publish(candidate,{id=0,playOne=false,editing=false,refreshForm=true}={}){
      const draft=B.build(candidate,fps,candidate.moves.length?original:null,board?.id);
      undo.push(log);if(undo.length>50)undo.shift();redo.length=0;
      log=candidate;revision=draft;focusId=id;
      if(!refreshForm){focusId=editId||id;}
      else if(editing){editId=id;action={...log.moves.find(m=>m.id===id)};}else next();
      if(refreshForm)refresh(playOne);else{stop();historyList();paint(frame);}
      tell(revision.regenerate?'已更新预览。日志只在确认后写入演出台。':'已保留手调的镜头关键帧。');
    }
    function mutate(fn,options){const copy=structuredClone(log);fn(copy);publish(copy,options);}
    function travel(from,to){
      if(!from.length)return;to.push(log);log=from.pop();revision=B.build(log,fps,log.moves.length?original:null,board?.id);
      member=skillIndex=0;focusId=0;next();refresh();tell('已恢复日志和人物状态。');
    }
    function saveAction(target){
      if(!q('#btForm').reportValidity())return;
      const id=editId||B.nextId(log.moves);
      const row={...action,id,round:+q('#btRound').value,amount:+q('#btDamage').value,ms:Math.round(+q('#btSeconds').value*1000),shot:q('#btShot').value,target};
      if(editId)Object.assign(row,{actor:+q('#btActor').value,skill:+q('#btSkill').value,target:+q('#btTarget').value});
      mutate(copy=>{
        const i=copy.moves.findIndex(a=>a.id===id);if(i<0)copy.moves.push(row);else copy.moves[i]=row;
        copy.moves.sort((a,b)=>a.round-b.round);
      },{id,playOne:true,editing:!!editId});
    }
    function pick(kind,id){
      if(kind==='target'){saveAction(id);return;}
      action[kind]=id;form();if(kind==='skill')q('#btDamage').select();
    }
    function record(cmd,id){
      stop();const row=log.moves.find(a=>a.id===id),i=log.moves.findIndex(a=>a.id===editId);
      if(cmd==='row'&&row){focusId=editId=id;tab='act';action={...row};refresh();return;}
      if(cmd==='replay'&&row){const take=revision.plan.items.find(m=>m.id===id);play(take.start,take.end);return;}
      if(cmd==='edit'&&i>=0)saveAction(action.target);
      if(cmd==='delete'&&i>=0)mutate(copy=>copy.moves.splice(i,1));
      if((cmd==='up'||cmd==='down')&&i>=0){
        const j=i+(cmd==='up'?-1:1);if(log.moves[j]?.round!==log.moves[i].round)return;
        mutate(copy=>{[copy.moves[i],copy.moves[j]]=[copy.moves[j],copy.moves[i]];},{id:editId,editing:true});
      }
    }
    function changeList(add){
      const cast=tab==='cast',items=cast?log.cast:log.skills,id=B.nextId(items),index=cast?member:skillIndex;
      const spot=allTiles.find(([v])=>!log.cast.some(a=>tile(a)===v))[0].split(',').map(Number);
      const item=cast?{id,name:`角色 ${id}`,hp:100,src:'bai-normal',x:spot[0],z:spot[1]}:{id,name:`技能 ${id}`,style:'pulse',frames:[]};
      const copy=structuredClone(log);if(add)copy[tab].push(item);else copy[tab].splice(index,1);
      if(cast)member=add?items.length:0;else skillIndex=add?items.length:0;
      publish(copy);
    }
    async function importFiles(el){
      const files=[...el.files].sort(sequenceOrder);if(!files.length)return;
      const cast=tab==='cast';
      if(files.length>(cast?1:60)||files.some(f=>!/^image\/(png|jpeg|webp)$/.test(f.type)||f.size>16*1024*1024))throw Error('请选择有效的本地图片，每张不超过 16 MB，序列不超过 60 帧。');
      if(MW.Atelier.practicing)throw Error('练习副本仅用内置图片，请在自己的工程里导入。');
      const paths=[];busy=true;box.querySelector('#battleEditor').inert=true;
      try{
        for(const file of files){
          if(closed)return;tell(`正在导入 ${paths.length+1} / ${files.length}…`);paths.push(await MW.Casting.store(file));
        }
        if(closed)return;
        mutate(copy=>{if(cast)copy.cast[member].src=paths[0];else Object.assign(copy.skills[skillIndex],{style:'frames',frames:paths});});
      }finally{busy=false;if(!closed)q('#battleEditor').inert=false;}
    }
    async function change(el){
      if(el.id==='btFiles')return importFiles(el);
      if(el.id==='btHud'){mutate(copy=>{copy.hud=el.checked;},{refreshForm:false,id:focusId});return;}
      if(tab==='act')return;
      const at=tab==='cast'?member:skillIndex;
      if(el.id==='btMember'){
        const n=log[tab].findIndex(a=>a.id===+el.value);if(tab==='cast')member=n;else skillIndex=n;form();return;
      }
      if(!['btName','btHp','btTile','btPortrait','btStyle'].includes(el.id))return;
      if(!el.checkValidity())throw Error('请检查输入的数字。');
      mutate(copy=>{
        const m=copy[tab][at];
        if(el.id==='btName')m.name=el.value.trim();
        if(el.id==='btHp')m.hp=+el.value;
        if(el.id==='btTile')[m.x,m.z]=el.value.split(',').map(Number);
        if(el.id==='btPortrait')m.src=el.value;
        if(el.id==='btStyle'){m.style=el.value;if(m.style!=='frames')m.frames=[];}
      },{refreshForm:false});
      if(['btStyle','btPortrait'].includes(el.id))form();
      q('#btMember').selectedOptions[0].textContent=log[tab][at].name;
    }
    async function finish(post){
      if(busy||!log.moves.length)return;
      busy=true;stop();
      try{if(await commit(revision,post))D.close(true);}finally{busy=false;}
    }
    async function click(e){
      const b=e.target.closest('button');if(!b||b.disabled||closed||busy)return;
      if(pendingFields&&!b.dataset.close&&!b.dataset.btPick&&b.dataset.bt!=='edit'&&!b.dataset.bt?.startsWith('replay:')&&b.id!=='btPlay'){
        if(b.dataset.bt==='reset'){form();tell('已放弃还未提交的数值。');return;}
        tell(editId?'请先点「更新并回放」，或放弃未提交的修改。':'还没记录这次行动，请先点目标，或放弃未提交的修改。',true);
        q('#btReset').hidden=false;return;
      }
      if(b.dataset.btTab){tab=b.dataset.btTab;form();return;}
      if(b.dataset.btPick)return pick(b.dataset.btPick,+b.dataset.id);
      const [cmd,id]=(b.dataset.bt||'').split(':');
      switch(b.id){
        case 'btPlay':
          if(!raf)return play(resumeFrom??0,revision.plan.total);
          stop();resumeFrom=frame;q('#btPlay').textContent='继续';return;
        case 'btUndo':return travel(undo,redo);
        case 'btRedo':return travel(redo,undo);
        case 'btApply':return finish(false);
        case 'btPost':return finish(true);
      }
      if(cmd==='new'){next();focusId=0;refresh();return;}
      if(cmd==='back'){if(action.skill)action.skill=0;else action.actor=0;form();return;}
      if(cmd==='round'){action.round++;form();return;}
      if(['add','remove'].includes(cmd))return changeList(cmd==='add');
      if(cmd)record(cmd,+id);
    }
    D.open({title:'战斗剧本 · 试用',size:'wide bt-dialog',sub:'照跑团记录排镜头。行动顺序和伤害由你填写，后面的 HP 会自动重算。',
      body:`<section id="battleEditor"><section class="bt-preview"><canvas width="1920" height="1080" id="btCanvas" aria-label="战棋场景预览"></canvas>
        <div class="bt-play"><button type="button" class="btn small" id="btPlay">播放全部</button><input id="btSeek" aria-label="跳到战斗帧" type="range" min="0" value="0"><output id="btClock"></output></div>
        <div class="bt-row"><b>战斗日志 <small id="btCount"></small></b><label><input type="checkbox" id="btHud"> 显示血条和回合</label><button id="btUndo" type="button" class="btn small ghost">撤销</button><button id="btRedo" type="button" class="btn small ghost">重做</button></div>
        <div id="btLog" aria-label="按顺序排列的行动"></div></section>
        <aside><div class="bt-tabs">${[['act','排演'],['cast','角色'],['skills','技能']].map(([k,v])=>`<button type="button" data-bt-tab="${k}">${v}</button>`).join('')}</div>
        <form id="btForm"></form></aside></section><div class="bt-notice"><button type="button" id="btReset" data-bt="reset" class="btn small ghost" hidden>放弃未提交的修改</button><span role="status" id="btStatus"></span><span role="status" id="btMissing"></span></div>`,
      footer:`<button class="btn ghost" data-close="1">取消</button><div class="right"><button class="btn" id="btApply">放到演出台</button><button class="btn primary" id="btPost">${update?'更新并回专业模式':'转到专业模式'}</button></div>`,
      mount(host){
        box=host;
        const opts={signal:events.signal};
        host.addEventListener('click',e=>click(e).catch(err=>{if(!closed)tell(err.message,true);}),opts);
        q('#btForm').oninput=e=>{if(tab==='act'){pendingFields=true;q('#btReset').hidden=false;}};
        host.addEventListener('change',e=>{if(!busy&&!closed)change(e.target).catch(err=>{if(!closed){tell(err.message,true);form();}});},opts);
        q('#btForm').onsubmit=e=>e.preventDefault();
        q('#btSeek').oninput=e=>{stop();paint(+e.target.value);resumeFrom=frame;q('#btPlay').textContent='从这里播放';};
        removeLoad=MW.on('asset-loaded',()=>{if(!closed&&!raf)paint();});
        refresh();tell('本窗口只预览战棋层。可在演出台继续调镜头、加字幕和特效。');
      },
      beforeClose(){if(busy)return false;stop();return !pendingFields&&JSON.stringify(log)===initial||compare('放弃这次战斗日志修改？','演出台和原剧本不会改变。已导入的素材仍在本机。','放弃修改');},
      onClose(){closed=true;events.abort();stop();removeLoad?.();}
    });
  }
  MW.Features.Composer.openBattle=openBattle;
})(window.MW);
