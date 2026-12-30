/* 战斗剧本：这里只生成界面。坐标、合法路径、命中和镜头均由同一份 Rust 规则决定。 */
(function(MW){
  'use strict';
  const {esc,BattleScene:scene}=MW,B=MW.Features.Composer.BattleDocument;
  const D=MW.Features.Composer.BattleDeployment;
  const {icon}=MW.Features.Composer.BattleWorkbench;
  const team=a=>MW.BattleWidgets.team(a);
  const badge=a=>`<em class="bt-faction">${icon(team(a))}${team(a)==='enemy'?'敌方':'我方'}</em>`;
  const shots=[['push','跟随推进'],['orbit','侧向环绕'],['wide','全景固定'],['shoulder','越肩视角'],['first','第一人称'],['third','第三人称']];
  const graphics=[['slash','斩击'],['pulse','星环'],['heal','回春']];
  const portrait=[['bai-normal','小白 · 默认'],['bai-angry','小白 · 生气'],['bai-relieved','小白 · 释然'],['bai-think','小白 · 思考'],['bai-happy','小白 · 开心'],['bai-scared','小白 · 害怕'],['hei-normal','小黑 · 默认'],['hei-cold','小黑 · 冷淡'],['hei-think','小黑 · 思考'],['hei-happy','小黑 · 开心'],['hei-scared','小黑 · 害怕'],['hei-angry','小黑 · 生气']];
  const phases=[['castFrames','角色释放时的效果','在出手角色身上播放，可用作蓄力。'],['flightFrames','技能释放途中的效果','从出手角色飞向目标，命中前结束。'],['frames','命中效果','在目标身上播放，第一帧结算 HP。']];
  const opts=(arr,v)=>arr.map(([k,name])=>`<option value="${esc(String(k))}"${String(v)===String(k)?' selected':''}>${esc(name)}</option>`).join('');
  const choices=arr=>arr.map(a=>[a.id,a.name]);
  const board=log=>({cols:7,rows:5,src:'',width:100,height:100,dx:0,dy:0,lines:52,rotation:0,...log.map});
  function allTiles(log){
    const {cols,rows}=board(log);
    return Array.from({length:cols*rows},(_,i)=>[i%cols-3,Math.floor(i/cols)-2]);
  }
  function backdrop(map){
    return map.src?`<img class="bt-ground" draggable="false" alt="" src="${esc(MW.assetURL(map.src))}" style="width:${map.width}%;height:${map.height}%;left:${50+map.dx}%;top:${50+map.dy}%">`:'';
  }
  const address=([x,z])=>`${String.fromCharCode(68+x)}${z+3}`;
  const btn=(cmd,s,cl='small',disabled=false)=>`<button type="button" class="btn ${cl}" data-bt="${cmd}" ${disabled?'disabled':''}>${esc(s)}</button>`;
  const input=(id,label,min,max,value,step=1)=>`<label>${label}<input class="input" type="number" id="${id}" min="${min}" max="${max}" step="${step}" value="${value}" required></label>`;
  const select=(id,label,items,v)=>`<label>${label}<select class="select" id="${id}">${opts(items,v)}</select></label>`;
  const img=(src,alt='')=>`<img draggable="false" src="${esc(MW.assetURL(src))}" alt="${esc(alt)}">`;
  const note=t=>`<p class="bt-note">${esc(t)}</p>`;
  const actorUsed=(log,id)=>log.moves.some(m=>m.actor===id||m.target===id);
  const styleName=s=>s.style==='frames'?`${s.frames.length} 帧`:MW.BattlePresets.get(s.preset)?.name||graphics.find(([k])=>k===s.style)?.[1];
  function shelf(log,s){
    if(s.page!=='play')return '';
    const tab=(cmd,title,tip)=>`<button type="button" data-bt="${cmd}" title="${tip}">${icon(cmd)}<span>${title}</span></button>`;
    return tab('cards','角色与技能',`${log.cast.length} 张角色卡 · ${log.skills.length} 张技能卡`)+
      tab('lineup','开场布阵',`${log.lineup.length} 人上场`)+tab('map','地图与网格',`${board(log).cols} × ${board(log).rows} 棋盘`)+
      tab('appearance','界面与外观','控件、背景、对白与血槽')+tab('script','战斗剧本','编辑全文与预览');
  }
  // The overview is read-only. Use the same cast indices, HP and tiles as the next action.
  function home(log,plan,setup){
    const entry=(cmd,title,detail)=>`<button type="button" class="bt-door" data-bt="${cmd}" aria-label="${title}">
      ${icon(cmd)}<span><b>${title}</b><small>${detail}</small></span>${icon('next')}</button>`;
    const map=board(log),project=esc(MW.S.doc.meta?.name||'当前工程');
    return `<nav class="bt-start" aria-label="战斗剧本">
      <h2 class="bt-bar">${icon('script')}战斗剧本${btn('database','工程数据库','small ghost')}</h2>
      ${entry('cards','角色卡与技能编辑',`${log.cast.length} 张角色卡 · ${log.skills.length} 张技能卡`)}
      ${entry('script','战斗剧本与界面编辑','编辑行动、地图与画面控件')}
      ${entry('lineup','战斗演出开始',setup?setup.pieces.size?`继续布阵 · 已放置 ${setup.pieces.size} 人`:'先摆棋子，再手动排演':`继续第 ${B.currentRound(log)} 回合`)}
      </nav>
      <section class="bt-info"><h3 class="bt-bar">${icon('appearance')}排演信息</h3>
        <dl><dt>所属工程</dt><dd title="${project}">${project}</dd>
          <dt>地图网格</dt><dd>${map.cols} × ${map.rows}</dd>
          <dt>战斗日志</dt><dd>${plan.items.length} 步</dd>
          <dt>演出时长</dt><dd>${(plan.total/plan.fps).toFixed(2)} 秒</dd>
          <dt>帧率</dt><dd>${plan.fps} fps</dd></dl>
      </section>
      <p class="bt-note">排演结束后，放到演出台或转到专业模式，再保存工程。</p>`;
  }
  function roster(log,plan,setup){
    const rows=(setup?log.cast.map((_,i)=>i):plan.active).map(i=>{
      const a=log.cast[i],skills=log.skills.filter(k=>a.skillIds.includes(k.id)).map(k=>k.name).join('、');
      return `<tr data-side="${team(a)}"><th scope="row"><div>${img(a.src)}<span title="${esc(a.name)}">${esc(a.name)}</span></div></th>
        <td>${badge(a)}</td><td>${setup?a.hp:plan.hp[i]} / ${a.hp}</td><td>${setup?setup.pieces.has(a.id)?address(setup.pieces.get(a.id)):'待放置':address(plan.tiles[i])}</td><td title="${esc(skills)}">${esc(skills||'未分配')}</td></tr>`;
    });
    return `<h3 class="bt-bar">${icon('cards')}${setup?'本场角色':'上场角色'} <small>${rows.length} 人</small></h3>
      <div class="bt-table"><table aria-label="本场角色和站位"><thead><tr><th>角色</th><th>阵营</th><th>HP</th><th>所在格</th><th>持有技能</th></tr></thead>
        <tbody>${rows.join('')}</tbody></table></div>`;
  }
  function lineup(log,s){
    const setup=D.current(log,s.setup),{pieces}=setup,missing=D.required(log,setup);
    const selected=log.cast.find(a=>a.id===s.placeId),onBoard=pieces.has(s.placeId);
    const hint=selected?`点空格${onBoard?'移动':'放置'}「${selected.name}」`:log.cast.every(a=>D.fixed(log,setup,a.id))?'已保留原有布阵':'点棋子可以调整位置';
    const ready=pieces.size>=2&&!missing;
    let advice='没放上去的角色会留在场下。';
    if(missing)advice=`请放置剧本中的「${missing.name}」。`;
    else if(!ready)advice='至少放两人。可拖角色入场，按 Backspace 撤回。';
    else if(setup.locked&&log.moves.length)advice='已参与行动的角色不能移动或收回。';
    else if(pieces.size===log.cast.length)advice='拖动棋子可换位，或选中后点空格移动。';
    return `<div class="bt-lineup">
      <div class="bt-row bt-assignment"><b aria-live="polite" title="${esc(hint)}">${esc(hint)}</b>${btn('recall','收回','small',!onBoard)}</div>
      <div class="bt-row"><b>${icon('cards')}本场角色</b><small>已放置 ${pieces.size} / ${log.cast.length} 人</small>${btn('manage','编辑卡片','small ghost')}</div>
      <div class="bt-roster">${log.cast.map(a=>{
        const p=pieces.get(a.id),fixed=D.fixed(log,setup,a.id);
        return `<button type="button" class="bt-role" data-bt="place:${a.id}" data-side="${team(a)}" aria-pressed="${s.placeId===a.id}" ${fixed?'disabled title="战斗记录中已使用，不能移动或收回"':''}>${img(a.src)}<span><b title="${esc(a.name)}">${esc(a.name)}</b><small>HP ${a.hp} · ${a.skillIds.length} 个技能</small></span>${badge(a)}<strong>${p?address(p):'待放置'}</strong></button>`;
      }).join('')}</div>
      ${note(advice)}
      ${btn('start',setup.locked&&log.moves.length?'继续战斗':'进入战斗','primary',!ready)}</div>`;
  }
  function skillIcon(style){
    const art={
      slash:'<path d="M9 53Q18 30 52 9Q28 29 9 53Z"/><path d="M23 51Q31 38 51 25M14 30L24 20"/>',
      heal:'<path d="M26 15H38V26H49V38H38V49H26V38H15V26H26Z"/><path d="M48 9V17M44 13H52M13 43V51M9 47H17"/>',
      pulse:'<ellipse cx="32" cy="32" rx="27" ry="10" transform="rotate(-28 32 32)"/><circle cx="32" cy="32" r="18"/><path d="M32 22L35 29L42 32L35 35L32 42L29 35L22 32L29 29Z"/>'
    };
    return `<svg aria-hidden="true" class="${style}" viewBox="0 0 64 64">${art[style]||art.pulse}</svg>`;
  }
  function library(log,s){
    const cast=s.tab==='cast',index=cast?s.member:s.skillIndex,items=log[s.tab];
    const limit=cast?Math.min(10,allTiles(log).length):16;
    const presets=MW.Rules.battlePresets().length?`<button type="button" data-bt="presets" class="bt-open-presets">${icon('skill')}技能预设</button>`:'';
    return `<div class="bt-tabs">${[['cast','角色卡'],['skills','技能卡']].map(([k,v])=>`<button type="button" data-bt-tab="${k}" aria-pressed="${k===s.tab}">${icon(k==='cast'?'cards':'skill')}${v} <small>${log[k].length}</small></button>`).join('')}${presets}<input id="btFind" type="search" class="input" placeholder="搜索${cast?'角色':'技能'}名称" aria-label="按名称查找卡片" value="${esc(s.find)}"></div>
      <p id="btNoCards" class="bt-note" hidden>没有匹配的卡片。换个名称，或直接新增。</p><div class="bt-items">${items.map((a,i)=>{
        const preset=!cast&&a.style!=='frames'&&MW.BattlePresets.get(a.preset);
        const cover=cast?img(a.src):a.frames?.length?img(a.frames[0]):preset?MW.BattlePresets.icon(preset.id):skillIcon(a.style);
        const info=cast?`HP ${a.hp}　·　${a.skillIds.length} 个技能`:preset?`${MW.BattlePresets.info(preset.id).kind} · ${MW.BattlePresets.impact(preset)}`:styleName(a);
        const tag=cast?badge(a):'',side=cast?team(a):a.style;
        return `<button type="button" data-bt="item:${i}" class="bt-card" data-side="${esc(side)}" aria-pressed="${s.drawer&&i===index}" aria-controls="btDrawer"><span class="bt-cover">${cover}${tag}</span><b>${esc(a.name)}</b><small>${esc(info)}</small></button>`;
      }).join('')}<button type="button" class="bt-card bt-add" data-bt="add" ${items.length>=limit?'disabled':''}><span>＋</span>${items.length>=limit?'已达上限':cast?'新增角色卡':'新增技能卡'}</button></div>`;
  }
  function skillSound(item){
    const src=item.sound||'',names=MW.BattleSound.names();
    const options=[['',names.length?'无音效':'无音效 · 请先在媒体库添加音效'],...names.map(name=>[name,name])];
    if(src&&!names.includes(src))options.push([src,'已缺失 · '+src]);
    return select('btSkillSound','释放音效 · 媒体库',options,src);
  }
  function card(log,s){
    const cast=s.tab==='cast',items=log[s.tab],item=items[cast?s.member:s.skillIndex];
    const used=cast?actorUsed(log,item.id):log.moves.some(m=>m.skill===item.id);
    const portraitChoices=portrait.some(([v])=>v===item.src)?portrait:[...portrait,[item.src,'已选图片']];
    const name=`<label>${cast?'角色':'技能'}名称<input id="btName" class="input" maxlength="24" value="${esc(item.name)}" required></label>`;
    const body=cast?`<div class="bt-character"><button type="button" class="bt-picture" data-bt="pickPortrait" aria-label="从媒体库更换立绘" data-side="${team(item)}">${img(item.src,item.name)}<span>更换立绘</span></button><div class="bt-stack">${name}
      <div class="bt-fields">${input('btHp','初始 HP',1,999999,item.hp)}${select('btTeam','阵营',[['ally','我方'],['enemy','敌方']],MW.BattleWidgets.team(item))}</div>
      ${select('btPortrait','选择立绘',portraitChoices,item.src)}
      <label class="bt-file">导入本地立绘<input id="btFiles" type="file" accept="image/png,image/jpeg,image/webp"></label></div></div>
      <label class="bt-facing"><input id="btFaceCamera" type="checkbox" ${item.faceCamera===false?'':'checked'}>盯着摄影机镜头<small>关闭后，立绘跟着地图转向</small></label>
      ${s.database?'':`<div class="bt-row"><b>角色血槽</b>${btn('bar:'+s.member,item.bar?'编辑独立样式':'跟随全场 · 修改','small ghost')}</div>`}
      <div class="bt-row"><b>持有技能</b>${MW.Rules.battlePresets().length?btn('presets:actor','从预设添加','small ghost',log.skills.length>=16):''}${btn('newSkill','＋ 新增技能卡','small',log.skills.length>=16)}</div>
      <div class="bt-checks">${log.skills.map(skill=>`<label><input type="checkbox" data-bt-held="${skill.id}" ${item.skillIds.includes(skill.id)?'checked':''} ${log.moves.some(m=>m.actor===item.id&&m.skill===skill.id)?'disabled':''}><span>${esc(skill.name)}</span></label>`).join('')}</div>
      ${note(s.database?'新建战斗时会带上已勾选的技能。':'攻击时只列出已勾选的技能。战斗记录里用过的技能会锁定，改掉对应行动后才能取消。')}`:
      `<div class="bt-fields">${name}${skillSound(item)}</div><div class="bt-phases">${phases.map(([key,label])=>`<button type="button" data-bt="phase:${key}" aria-pressed="${s.phase===key}"><b>${label}</b><small>${item[key]?.length?`${item[key].length} 帧`:key==='frames'?styleName(item):'可选 · 未添加'}</small></button>`).join('')}</div>
       ${sequence(item,s)}<div class="bt-row"><b>分配给角色</b>${s.owner?btn('returnRole','回到角色卡','small ghost'):''}</div>
       <div class="bt-checks">${log.cast.map(a=>`<label><input type="checkbox" data-bt-give="${a.id}" ${a.skillIds.includes(item.id)?'checked':''} ${log.moves.some(m=>m.actor===a.id&&m.skill===item.id)?'disabled':''}><span>${esc(a.name)}</span></label>`).join('')}</div>`;
    return `<div class="bt-row"><b>${cast?'编辑角色卡':'编辑技能卡'}</b>${cast?'':btn('demo','试播技能','small primary')}${btn('remove',cast?'移除角色卡':'移除技能卡','small ghost',used||items.length<=(cast?2:1))}${btn('closeCard','收起','small')}</div>${cast?'':'<div id="btDemo" hidden><canvas width="640" height="360" aria-label="临时试播技能"></canvas><div class="bt-row"><output></output><input type="range" aria-label="技能试播帧" min="0" value="0"><button type="button" class="btn small" data-bt="demoClose">收起</button></div></div>'}${body}${used?note('这张卡正在使用。请先改掉引用它的记录，再移除卡片。'):''}`;
  }
  function sequence(item,s){
    const key=s.phase,list=item[key]||[],n=Math.min(s.index,Math.max(0,list.length-1));
    const fx=MW.BattlePresets.get(item.preset);
    const styles=list.length?[...graphics,['frames',`自定义 · ${list.length} 帧`]]:fx?[...graphics,['preset',fx.name+' · 预设']]:graphics;
    return `<div class="bt-seq">${note(phases.find(x=>x[0]===key)[2])}
      ${key==='frames'?select('btStyle','命中动画',styles,fx&&!list.length?'preset':item.style):''}
      ${key==='frames'&&!list.length&&MW.Rules.battlePresets().length?btn('presets:edit',fx?'更换预设 · 调整位置与大小':'从预设选择特效','small ghost'):''}
      <label class="bt-file">${list.length?'追加':'导入'}序列帧 · 按文件名数字排序<input type="file" id="btFiles" multiple accept="image/png,image/jpeg,image/webp"></label>
      ${list.length?`<div class="bt-strip">${list.map((src,i)=>`<button type="button" data-bt="frame:${i}" aria-pressed="${n===i}" title="${esc(src.split('/').at(-1))}">${img(src)}${i+1}</button>`).join('')}</div>
      <div class="bt-row">${btn('framePrev','前移','small',n===0)}${btn('frameNext','后移','small',n===list.length-1)}${btn('dropFrame','删此帧')}${btn('clearFrames','清空这段','small ghost')}</div>`:''}
      ${note('PNG、JPEG 或 WebP，每段最多 60 帧，所有技能合计 240 帧。可分批追加、调整顺序。')}</div>`;
  }
  // Only mark the edges the user crossed; never fill in a path. Keep the middle
  // of each square clear for the portrait, step number and return indicator.
  function arrows(map,origin,path){
    if(!origin||!path.length)return '';
    const markers=path.map(([x,y],i)=>{
      const [u,v]=i?path[i-1]:origin;
      const cx=(x+u+7)*50,cy=(y+v+5)*50;
      const angle=x>u?0:x<u?180:y>v?90:-90;
      return `<path transform="translate(${cx} ${cy}) rotate(${angle})" d="M-18 -3H2V-10L17 0 2 10V3H-18Z"/>`;
    });
    return `<svg class="bt-route" aria-hidden="true" viewBox="0 0 ${map.cols*100} ${map.rows*100}" preserveAspectRatio="none">${markers.join('')}</svg>`;
  }
  function map(log,plan,s){
    const deploying=s.page==='lineup',setup=deploying?D.current(log,s.setup):null;
    if(deploying)plan={...plan,...D.view(log,setup)};
    const action=deploying?{actor:s.placeId}:s.action,actor=log.cast.findIndex(a=>a.id===action.actor),edit=plan.items.find(x=>x.id===s.edit);
    const start=edit?.tiles||plan.tiles,canRoute=!deploying&&actor>=0&&(!s.mode||s.mode==='walk');
    const path=s.path,route=canRoute?B.route({...plan,tiles:start},actor,path,log.map):null;
    // Only project the mover onto the last clicked tile. Keep the original
    // starting positions for Rust validation; the start is free to revisit.
    const occupied=new Map(plan.active.map(i=>[(i===actor&&path.length?path.at(-1):start[i]).join(),i]));
    const visited=new Map(path.map((tile,i)=>[tile.join(),i+1]));
    const map=board(log),cells=allTiles(log).map(p=>{
      const key=p.join(),idx=occupied.get(key),a=log.cast[idx];
      const number=visited.get(key),open=route?.cells.some(t=>t.join()===key);
      const self=a&&a.id===action.actor,target=a&&!self&&a.id===action.target;
      const disabled=deploying?(a?D.fixed(log,setup,a.id):!s.placeId):!open&&(!a||s.mode&&!(self&&canRoute));
      const label=`${address(p)} (${p[0]+4},${p[1]+3})${a?` ${a.name} HP ${(edit?.before||plan.hp)[idx]}`:(number?` 第 ${number} 步`:'')+(open?' 可走':'')}`;
      return `<button type="button" tabindex="-1" data-bt-cell="${address(p)}" data-pos="${key}" ${a?`data-unit="${a.id}" data-side="${team(a)}"`:''} class="bt-cell${self?' actor':''}${target?' target':''}${open?' available':''}${number?' visited':''}" title="${esc(label)}" aria-label="${esc(label)}" ${disabled?'disabled':''}>${a?`${img(a.src)}<span>${esc(a.name)}</span>`:number?`<b>${number}${open?'↩':''}</b>`:open?'＋':address(p)}</button>`;
    });
    const status=deploying?'拖入或交换位置':path.length&&route&&!route.cells.length?'本段已走满，确认移动后可继续':path.length?`已点到 ${address(path.at(-1))}`:edit?'本步开始前':'下一步站位';
    return `<div class="bt-row"><b>${icon('grid')}顶视图</b><small>${status} · ${map.cols} × ${map.rows}</small></div><div class="bt-map-scroll"><div tabindex="0" data-cols="${map.cols}" data-rows="${map.rows}" class="bt-grid${map.src?' is-map':''}" style="--bt-cols:${map.cols};--bt-rows:${map.rows};min-width:${map.cols*30}px" role="group" aria-label="顶视棋盘，左上 A1 对应 (1,1)">${backdrop(map)}${cells.join('')}${deploying?'':arrows(map,start[actor],path)}</div></div>`;
  }
  function actionForm(log,plan,s){
    const a=s.action,active=plan.active.map(i=>log.cast[i]),actor=active.find(m=>m.id===a.actor),target=active.find(m=>m.id===a.target);
    const i=log.moves.findIndex(m=>m.id===s.edit),row=log.moves[i],kind=s.mode;
    const held=actor?log.skills.filter(x=>actor.skillIds.includes(x.id)):[];
    const locked=kind==='walk'&&!s.path.length||kind==='attack'&&!held.length;
    const audition=`<button type="button" class="btn small" data-bt="audition" title="先试演，保留表单且不写入日志" ${locked?'disabled':''}>${icon('play')}试演</button>`;
    const order=row?`<div class="bt-row bt-order">${btn('up','前移','small',log.moves[i-1]?.round!==row.round)}${btn('down','后移','small',log.moves[i+1]?.round!==row.round)}${btn('before','前插对白')}${btn('delete','删除','small ghost')}</div>`:'';
    if(kind==='rotate')return `<div class="bt-row bt-turn"><b>旋转地图</b>${btn('reset',row?'继续录入':'取消','small ghost')}</div>
      <div class="bt-times">${input('btRound','回合',1,9999,a.round)}${input('btSeconds','秒',0.6,8,a.ms/1000,0.001)}${input('btDegrees','旋转角度 (°)',-360,360,a.degrees)}</div>
      ${note('正数顺时针，负数逆时针。预览显示转完的位置，顶视图不转。')}
      <div class="bt-row">${audition}${btn(row?'edit':'save',row?'更新并回放':'记录旋转并回放','primary')}</div>`+order;
    const canEnd=a.round<9999&&(s.path.length||log.moves.at(-1)?.round===a.round);
    const end=!row&&!s.before&&!kind?btn('round','结束本回合','small primary',!canEnd):'';
    const head=`<div class="bt-row bt-turn"><b>${row?`修改行动 ${i+1}`:s.before?'在这步前插入对白':`第 ${a.round} 回合`}</b>${actor?btn('reset',row?s.dirty?'放弃修改':'继续录入':'取消选择','small ghost'):btn('rotate','旋转地图','small ghost')}${end}</div>`;
    if(!actor)return head+note(canEnd?'继续点棋子安排行动，或结束本回合。':'按住棋子拖出路线，或逐格点「＋」。点另一枚棋子可攻击或互动。')+`<div class="bt-units">${active.map(m=>`<button type="button" data-bt="actor:${m.id}" data-side="${team(m)}">${img(m.src)}<span>${esc(m.name)}<small>HP ${plan.hp[log.cast.indexOf(m)]}</small><meter min="0" max="${m.hp}" value="${plan.hp[log.cast.indexOf(m)]}" aria-label="剩余体力"></meter></span></button>`).join('')}</div>`;
    const origin=(plan.items[i]?.tiles||plan.tiles)[log.cast.indexOf(actor)];
    const trail=[origin,...s.path].map(address).join(' → ');
    const pathNote=s.path.length?`<div class="bt-path"><div class="bt-row"><b>走 ${s.path.length} 格</b><button type="button" class="btn small" data-bt="stepBack" aria-keyshortcuts="Backspace">退一格 <kbd>Backspace</kbd></button>${btn('emptyPath','重画','small ghost')}</div><div class="bt-trail" title="${trail}" aria-label="走位路线">${trail}</div></div>`:'';
    if(!kind)return head+`<div class="bt-duel">${[actor,target].filter(Boolean).map(m=>`<strong data-side="${team(m)}">${img(m.src)}${esc(m.name)}</strong>`).join(icon('next'))}</div>`+pathNote+`<div class="bt-choices">
      ${target?btn('attack','攻击','primary',!held.length)+btn('interact','互动',''):''}
      ${s.path.length?btn('walk','只移动',''):btn('say','说一句','')}
      ${!target&&!s.path.length?btn('self','对自己用技能','',!held.length):''}
      ${!held.length?btn('role:'+log.cast.indexOf(actor),'分配技能',''):''}</div>`+
      (s.path.length?select('btShot','走位镜头',shots,a.shot):'')+
      note(target?(s.path.length?'选攻击或互动会先走完路线。直接结束回合只记录走位。':'点另一枚棋子可以更换目标。'):s.path.length?'可以折返、点另一枚棋子，或直接结束本回合。':'沿相邻格拖动或点「＋」走位。点另一枚棋子选目标。');
    const attack=kind==='attack',say=kind==='say',walk=kind==='walk';
    const who=`<div class="bt-fields">${walk?`<b>${esc(actor.name)} · 移动</b>`:select('btActor',say?'说话人':'行动角色',choices(active),a.actor)}${!walk&&!say?select('btTarget','目标',choices(active.filter(c=>attack||c.id!==a.actor)),a.target):''}</div>`;
    const contents=attack?`<div class="bt-fields">${select('btSkill','持有技能',choices(held),a.skill)}${input('btDamage','伤害（负数回血）',-999999,999999,a.amount)}</div>`:
      say?`<label>对白 · 说完再行动<input type="text" class="input" id="btText" required maxlength="120" placeholder="输入这句台词" value="${esc(a.text||'')}"></label>`:
      walk?pathNote+note('点相邻亮格继续走，按 Backspace 退一格。'):select('btGesture','互动动作',Object.entries(scene.gestures),a.gesture);
    const fields=`<div class="bt-times">${input('btRound','回合',1,9999,a.round)}${input('btSeconds',say?'停留（秒）':'秒',0.6,say?60:8,a.ms/1000,0.001)}${select('btShot','镜头',shots,a.shot)}</div>`;
    return head+who+contents+(attack?'<output id="btForecast" aria-live="polite"></output>':'')+fields+`<div class="bt-row">${!row&&!s.before?btn('back','返回','small ghost'):''}${audition}${btn(row?'edit':'save',row?'更新并回放':say?'记录对白':walk?'确认移动':(s.path.length?'走位后':'')+(attack?'发动技能':'开始互动'),'primary',locked)}</div>`+order;
  }
  function history(log,plan,s){
    return plan.items.map((item,i)=>{
      const a=log.cast[item.actor],b=log.cast[item.target],m=log.moves[i];
      const turning=m.kind==='rotate';
      const end=turning?`全景 · ${m.ms/1000} 秒`:m.kind==='walk'?`到 ${address(m.path.at(-1))}`:m.kind==='say'?m.text:m.kind==='interact'?`→ ${b.name}`:`${b.name}　${m.amount>0?'−':m.amount<0?'+':''}${Math.abs(m.amount)}　HP ${item.after[item.target]}`;
      const name=turning?scene.title(log,item,m):`${a.name} · ${scene.title(log,item,m)}`;
      const round=i===0||m.round!==log.moves[i-1].round;
      return `<div data-bt-row="${item.id}" data-side="${turning?'map':team(a)}" data-round="${m.round}" class="bt-line${round?' first-turn':''}${s.edit===item.id?' editing':''}">
        <button type="button" data-bt="row:${item.id}" draggable="true" title="${esc(name+' '+end)} · ${m.ms/1000} 秒 · 点击修改，同回合可拖动排序"><small>${icon(turning?'camera':m.kind||'attack')} ${i+1} / 第 ${m.round} 回合</small><b>${esc(name)}</b><span>${esc(end)}</span></button>
        <button type="button" class="bt-listen" data-bt="replay:${item.id}" aria-label="回放第 ${i+1} 步" title="回放第 ${i+1} 步">${icon('play')}</button>
      </div>`;
    }).join('')||`<div class="bt-empty-track">${icon('log')}${note('在右侧棋盘选角色，行动会按顺序记在这里。')}</div>`;
  }
  MW.Features.Composer.BattlePanels={shots,portrait,shelf,home,roster,lineup,library,card,map,actionForm,history,btn,opts,allTiles,phases,board,backdrop,address};
})(window.MW);
