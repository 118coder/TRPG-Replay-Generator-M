/* 战斗剧本：这里只生成界面。坐标、合法路径、命中和镜头均由同一份 Rust 规则决定。 */
(function(MW){
  'use strict';
  const {esc,BattleScene:scene}=MW,B=MW.Features.Composer.BattleDocument;
  const shots=[['push','跟随推进'],['orbit','侧向环绕'],['wide','全景固定']];
  const graphics=[['slash','斩击'],['pulse','星环'],['heal','回春']];
  const portrait=[['bai-normal','小白 · 默认'],['bai-angry','小白 · 生气'],['bai-relieved','小白 · 释然'],['bai-think','小白 · 思考'],['bai-happy','小白 · 开心'],['bai-scared','小白 · 害怕'],['hei-normal','小黑 · 默认'],['hei-cold','小黑 · 冷淡'],['hei-think','小黑 · 思考'],['hei-happy','小黑 · 开心'],['hei-scared','小黑 · 害怕'],['hei-angry','小黑 · 生气']];
  const phases=[['castFrames','角色释放时的效果','在出手角色身上播放，可用作蓄力。'],['flightFrames','技能释放途中的效果','从出手角色飞向目标，命中前结束。'],['frames','命中效果','在目标身上播放，第一帧结算 HP。']];
  const opts=(arr,v)=>arr.map(([k,name])=>`<option value="${esc(String(k))}"${String(v)===String(k)?' selected':''}>${esc(name)}</option>`).join('');
  const choices=arr=>arr.map(a=>[a.id,a.name]);
  const allTiles=Array.from({length:35},(_,i)=>[i%7-3,Math.floor(i/7)-2]);
  const address=([x,z])=>`${String.fromCharCode(68+x)}${z+3}`;
  const tile=a=>[a.x,a.z].join();
  const btn=(cmd,s,cl='small',disabled=false)=>`<button type="button" class="btn ${cl}" data-bt="${cmd}" ${disabled?'disabled':''}>${esc(s)}</button>`;
  const input=(id,label,min,max,value,step=1)=>`<label>${label}<input class="input" type="number" id="${id}" min="${min}" max="${max}" step="${step}" value="${value}" required></label>`;
  const select=(id,label,items,v)=>`<label>${label}<select class="select" id="${id}">${opts(items,v)}</select></label>`;
  const img=(src,alt='')=>`<img draggable="false" src="${esc(MW.assetURL(src))}" alt="${esc(alt)}">`;
  const note=t=>`<p class="bt-note">${esc(t)}</p>`;
  const actorUsed=(log,id)=>log.moves.some(m=>m.actor===id||m.target===id);
  const styleName=s=>s.style==='frames'?`${s.frames.length} 帧`:graphics.find(([k])=>k===s.style)?.[1];
  function home(log){return `<div class="bt-start"><small>战斗剧本　/　手动排演</small><h2>准备一场战斗</h2>
    <p>先准备角色和技能，再到棋盘上安排每一步。也可以直接用小白和小黑试一场。</p>
    <button type="button" class="bt-door" data-bt="cards"><b>设置角色卡与技能</b><span>${log.cast.length} 张角色卡 · ${log.skills.length} 张技能卡</span></button>
    <button type="button" class="bt-door is-main" data-bt="lineup"><b>开启战棋战斗</b><span>选上场角色，进入棋盘 →</span></button></div>`;}
  function lineup(log,selected){return `<div class="bt-lineup"><h2>选择上场角色</h2>${note('勾选至少两人。候场角色保留在卡库，不占战斗格。已参与演出的角色需先移除对应记录才能下场。')}
    <div class="bt-roster">${log.cast.map(a=>`<label class="bt-role"><input type="checkbox" data-bt-on="${a.id}" ${selected.includes(a.id)?'checked':''} ${actorUsed(log,a.id)?'disabled':''}>${img(a.src)}<span><b>${esc(a.name)}</b><small>HP ${a.hp}　·　${a.skillIds.length} 个技能　·　${address([a.x,a.z])}</small></span></label>`).join('')}</div>
    <div class="bt-row">${btn('cards','设置角色卡与技能','ghost')}${btn('start',`进入战斗（${selected.length} 人）`,'primary',selected.length<2)}</div></div>`;}
  function library(log,s){
    const cast=s.tab==='cast',index=cast?s.member:s.skillIndex,items=log[s.tab];
    return `<div class="bt-tabs">${[['cast','角色卡'],['skills','技能卡']].map(([k,v])=>`<button type="button" data-bt-tab="${k}" aria-pressed="${k===s.tab}">${v} ${log[k].length}</button>`).join('')}</div>
      ${btn('add',cast?'＋ 新增角色卡':'＋ 新增技能卡','',items.length>=(cast?10:16))}
      <div class="bt-items">${items.map((a,i)=>`<button type="button" data-bt="item:${i}" class="bt-role" aria-pressed="${i===index}">${cast?img(a.src):a.frames?.length?img(a.frames[0]):`<em>${esc(a.name.slice(0,1))}</em>`}<span><b>${esc(a.name)}</b><small>${cast?`HP ${a.hp}　·　${a.skillIds.length} 个技能`:styleName(a)}</small></span></button>`).join('')}</div>`;
  }
  function card(log,s){
    const cast=s.tab==='cast',items=log[s.tab],item=items[cast?s.member:s.skillIndex];
    const used=cast?actorUsed(log,item.id):log.moves.some(m=>m.skill===item.id);
    const spots=allTiles.filter(p=>!log.cast.some(a=>a!==item&&tile(a)===p.join())).map(p=>[p.join(),address(p)]);
    const portraitChoices=portrait.some(([v])=>v===item.src)?portrait:[...portrait,[item.src,'导入的立绘']];
    const name=`<label>${cast?'角色':'技能'}名称<input id="btName" class="input" maxlength="24" value="${esc(item.name)}" required></label>`;
    const body=cast?`<div class="bt-character"><div class="bt-picture">${img(item.src,item.name)}</div><div class="bt-stack">${name}
      <div class="bt-fields">${input('btHp','初始 HP',1,999999,item.hp)}${select('btTile','起始格',spots,tile(item))}</div>
      ${select('btPortrait','选择立绘',portraitChoices,item.src)}
      <label class="bt-file">导入本地立绘<input id="btFiles" type="file" accept="image/png,image/jpeg,image/webp"></label></div></div>
      <div class="bt-row"><b>持有技能</b>${btn('newSkill','＋ 新增技能卡','small',log.skills.length>=16)}</div>
      <div class="bt-checks">${log.skills.map(skill=>`<label><input type="checkbox" data-bt-held="${skill.id}" ${item.skillIds.includes(skill.id)?'checked':''} ${log.moves.some(m=>m.actor===item.id&&m.skill===skill.id)?'disabled':''}><span>${esc(skill.name)}</span></label>`).join('')}</div>
      ${note('攻击时只列出已勾选的技能。战斗记录里用过的技能会锁定，改掉对应行动后才能取消。')}`:
      `${name}<div class="bt-phases">${phases.map(([key,label])=>`<button type="button" data-bt="phase:${key}" aria-pressed="${s.phase===key}"><b>${label}</b><small>${item[key]?.length?`${item[key].length} 帧`:key==='frames'?styleName(item):'可选 · 未添加'}</small></button>`).join('')}</div>
       ${sequence(item,s)}<div class="bt-row"><b>分配给角色</b>${s.owner?btn('returnRole','回到角色卡','small ghost'):''}</div>
       <div class="bt-checks">${log.cast.map(a=>`<label><input type="checkbox" data-bt-give="${a.id}" ${a.skillIds.includes(item.id)?'checked':''} ${log.moves.some(m=>m.actor===a.id&&m.skill===item.id)?'disabled':''}><span>${esc(a.name)}</span></label>`).join('')}</div>`;
    return `<div class="bt-row"><b>${cast?'编辑角色卡':'编辑技能卡'}</b>${cast?'':btn('demo','试播技能','small primary')}${btn('remove',cast?'移除角色卡':'移除技能卡','small ghost',used||items.length<=(cast?2:1))}</div>${cast?'':'<div id="btDemo" hidden><canvas width="640" height="360" aria-label="临时试播技能"></canvas><div class="bt-row"><output></output><input type="range" aria-label="技能试播帧" min="0" value="0"><button type="button" class="btn small" data-bt="demoClose">收起</button></div></div>'}${body}${used?note('这张卡正在使用。请先改掉引用它的记录，再移除卡片。'):''}`;
  }
  function sequence(item,s){
    const key=s.phase,list=item[key]||[],n=Math.min(s.index,Math.max(0,list.length-1));
    return `<div class="bt-seq">${note(phases.find(x=>x[0]===key)[2])}
      ${key==='frames'?select('btStyle','命中动画',list.length?[...graphics,['frames',`自定义 · ${list.length} 帧`]]:graphics,item.style):''}
      <label class="bt-file">${list.length?'追加':'导入'}序列帧 · 按文件名数字排序<input type="file" id="btFiles" multiple accept="image/png,image/jpeg,image/webp"></label>
      ${list.length?`<div class="bt-strip">${list.map((src,i)=>`<button type="button" data-bt="frame:${i}" aria-pressed="${n===i}" title="${esc(src.split('/').at(-1))}">${img(src)}${i+1}</button>`).join('')}</div>
      <div class="bt-row">${btn('framePrev','前移','small',n===0)}${btn('frameNext','后移','small',n===list.length-1)}${btn('dropFrame','删此帧')}${btn('clearFrames','清空这段','small ghost')}</div>`:''}
      ${note('PNG、JPEG 或 WebP，每段最多 60 帧，所有技能合计 240 帧。可分批追加、调整顺序。')}</div>`;
  }
  function map(log,plan,s){
    const action=s.action,actor=log.cast.findIndex(a=>a.id===action.actor),edit=plan.items.find(x=>x.id===s.edit);
    const start=edit?.tiles||plan.tiles,canRoute=actor>=0&&(!s.mode||s.mode==='walk');
    const path=s.path,route=canRoute?B.route({...plan,tiles:start},actor,path):null;
    const cells=allTiles.map(p=>{
      const key=p.join(),idx=plan.active.find(i=>start[i].join()===key),a=log.cast[idx];
      const number=path.findLastIndex(t=>t.join()===key)+1,open=route?.cells.some(t=>t.join()===key);
      const self=a&&a.id===action.actor,target=a&&!self&&a.id===action.target;
      const label=`${address(p)}${a?` ${a.name} HP ${(edit?.before||plan.hp)[idx]}`:number?` 第 ${number} 步`:open?' 可走':''}`;
      return `<button type="button" data-bt-cell="${address(p)}" data-pos="${key}" ${a?`data-unit="${a.id}"`:''} class="bt-cell${self?' actor':''}${target?' target':''}${open?' available':''}${number?' visited':''}" title="${esc(label)}" aria-label="${esc(label)}" ${s.mode&&s.mode!=='walk'||!a&&!open?'disabled':''}>${a?`${img(a.src)}<span>${esc(a.name)}</span>`:number?`<b>${number}</b>`:open?'＋':address(p)}</button>`;
    });
    return `<div class="bt-row"><b>顶视图</b><small>${edit?'本步开始前':'下一步站位'} · 7 × 5</small></div><div class="bt-grid" role="group" aria-label="顶视棋盘，左上 A1">${cells.join('')}</div>`;
  }
  function actionForm(log,plan,s){
    const a=s.action,active=plan.active.map(i=>log.cast[i]),actor=active.find(m=>m.id===a.actor),target=active.find(m=>m.id===a.target);
    const i=log.moves.findIndex(m=>m.id===s.edit),row=log.moves[i],kind=s.mode;
    const held=actor?log.skills.filter(x=>actor.skillIds.includes(x.id)):[];
    const head=`<div class="bt-row"><b>${row?`修改行动 ${i+1}`:s.before?'在这步前插入对白':`第 ${a.round} 回合`}</b>${actor?btn('reset',row?s.dirty?'放弃修改':'继续录入':'取消选择','small ghost'):btn('round','下一回合','small',a.round>=9999)}</div>`;
    if(!actor)return head+note('点棋子选角色。再点相邻空格规划路线，或点另一个角色攻击、互动。')+`<div class="bt-units">${active.map(m=>`<button type="button" data-bt="actor:${m.id}">${img(m.src)}<span>${esc(m.name)}<small>HP ${plan.hp[log.cast.indexOf(m)]}</small></span></button>`).join('')}</div>`;
    const pathNote=s.path.length?`<div class="bt-row"><b>走 ${s.path.length} 格 → ${address(s.path.at(-1))}</b>${btn('stepBack','退一格')}${btn('emptyPath','重画','small ghost')}</div>`:'';
    if(!kind)return head+`<strong>${esc(actor.name)}${target?' → '+esc(target.name):''}</strong>`+pathNote+`<div class="bt-choices">
      ${target?btn('attack','攻击','primary',!held.length)+btn('interact','互动',''):''}
      ${s.path.length?btn('walk','只移动',''):btn('say','说一句','')}
      ${!target&&!s.path.length?btn('self','对自己用技能','',!held.length):''}
      ${!held.length?btn('cards','分配技能',''):''}</div>`+
      note(target?(s.path.length?'发动时先走完路径，再对目标行动。':'点另一枚棋子可以更换目标。'):s.path.length?'继续点亮格，或点另一枚棋子选目标。':'点「＋」走一格；点另一枚棋子选目标。');
    const attack=kind==='attack',say=kind==='say',walk=kind==='walk';
    const who=`<div class="bt-fields">${walk?`<b>${esc(actor.name)} · 移动</b>`:select('btActor',say?'说话人':'行动角色',choices(active),a.actor)}${!walk&&!say?select('btTarget','目标',choices(active.filter(c=>attack||c.id!==a.actor)),a.target):''}</div>`;
    const contents=attack?`<div class="bt-fields">${select('btSkill','持有技能',choices(held),a.skill)}${input('btDamage','伤害（负数回血）',-999999,999999,a.amount)}</div>`:
      say?`<label>对白 · 说完再行动<input type="text" class="input" id="btText" required maxlength="120" placeholder="输入这句台词" value="${esc(a.text||'')}"></label>`:
      walk?pathNote+note('点顶视图的亮格延长路线。'):select('btGesture','互动动作',Object.entries(scene.gestures),a.gesture);
    const fields=`<div class="bt-times">${input('btRound','回合',1,9999,a.round)}${input('btSeconds',say?'停留（秒）':'秒',0.6,say?60:8,a.ms/1000,0.001)}${select('btShot','镜头',shots,a.shot)}</div>`;
    const order=row?`<div class="bt-row bt-order">${btn('up','上移','small',log.moves[i-1]?.round!==row.round)}${btn('down','下移','small',log.moves[i+1]?.round!==row.round)}${btn('before','前插对白')}${btn('delete','删除','small ghost')}</div>`:'';
    return head+who+contents+fields+`<div class="bt-row">${!row&&!s.before?btn('back','返回','small ghost'):''}${btn(row?'edit':'save',row?'更新并回放':say?'记录对白':walk?'确认移动':(s.path.length?'走位后':'')+(attack?'发动技能':'开始互动'),'primary',walk&&!s.path.length||attack&&!held.length)}</div>`+order;
  }
  function history(log,plan,s){
    return plan.items.map((item,i)=>{
      const a=log.cast[item.actor],b=log.cast[item.target],m=log.moves[i];
      const end=m.kind==='walk'?`到 ${address(m.path.at(-1))}`:m.kind==='say'?m.text:m.kind==='interact'?`→ ${b.name}`:`${b.name}　${m.amount>0?'−':m.amount<0?'+':''}${Math.abs(m.amount)}　HP ${item.after[item.target]}`;
      const name=`${a.name} · ${scene.title(log,item,m)}`;
      return `<div data-bt-row="${item.id}" class="bt-line${s.edit===item.id?' editing':''}"><button type="button" data-bt="row:${item.id}" title="${esc(name+' '+end)}"><small>${i+1}　/　第 ${m.round} 回合</small><b>${esc(name)}</b><span>${esc(end)}</span></button>${btn('replay:'+item.id,'回放','small ghost')}</div>`;
    }).join('')||note('还没有记录。点右边的棋子，安排第一步。每一步都能回改。');
  }
  MW.Features.Composer.BattlePanels={home,lineup,library,card,map,actionForm,history,btn,opts,allTiles,tile,phases};
})(window.MW);
