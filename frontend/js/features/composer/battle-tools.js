/* 战斗模式的地图和脚本编辑页。只有按下应用，才把整份副本交回排演撤销栈。 */
(function(MW){
  'use strict';
  const {BattlePanels:P,BattleDeployment:D}=MW.Features.Composer,{esc,clamp}=MW;
  const button=(cmd,text,style='')=>`<button type="button" class="btn small ${style}" data-tool="${cmd}">${esc(text)}</button>`;
  const num=(id,label,value,min,max)=>`<label>${label}<input class="input" id="${id}" type="number" value="${value}" min="${min}" max="${max}" required></label>`;
  const sliders=[['width','图宽',25,300],['height','图高',25,300],['dx','水平偏移',-100,100],['dy','垂直偏移',-100,100],['lines','格线浓度',0,100]];
  const alignment={width:100,height:100,dx:0,dy:0};
  // Both the perspective background and the board go through one local
  // texture importer. Casting.store normalises the dimensions and PNG size.
  function storeImage(file){
    if(MW.Atelier.practicing)throw Error('练习副本不导入文件，请回自己的工程设置。');
    if(!/^image\/(png|jpeg|webp)$/.test(file.type)||file.size>16*1024*1024)throw Error('请选择不超过 16 MB 的 PNG、JPEG 或 WebP 图片。');
    return MW.Casting.store(file);
  }
  function mapPage(root,log,finish,cancel,fps,{setup}){
    const q=s=>root.querySelector(s),map=P.board(log),initial=JSON.stringify(map);
    let drag=null,upload=false,closed=false,preview=null,perspective=false;
    root.innerHTML=`<header class="bt-row"><b>地图与网格</b>${button('cancel','取消','ghost')}${button('apply','应用地图','primary')}</header>
      <div class="bt-tool-body"><section class="bt-flat"><div class="bt-row"><b id="btGridTitle"></b>${button('toggleView','看透视效果')}</div>
      <div class="bt-viewport"><div id="btTerrain" aria-label="拖动底图，与网格对齐"></div><canvas id="btMapLens" width="1920" height="1080" hidden></canvas></div>
      <small id="btMapAdvice">左上角为 A1 (1,1) · 拖动底图对齐格线，已放置的棋子会标在图上。</small></section>
      <aside><b>棋盘大小</b><div class="bt-config">${num('btCols','列数',map.cols,2,20)}${num('btRows','行数',map.rows,2,20)}</div>
      <label class="bt-slide bt-angle"><span>开场角度</span><input id="btMapAngle" type="range" min="-360" max="360" value="${map.rotation}" aria-label="开场角度"><input id="btMapDegrees" class="input" type="number" min="-360" max="360" value="${map.rotation}" aria-label="开场角度（度）" required></label>
      <small>正数顺时针，负数逆时针。只转透视画面，顶视图不变。</small>
      <label class="bt-import">导入或替换地图<input id="btMapFile" type="file" accept="image/png,image/jpeg,image/webp"></label>
      <small>PNG、JPEG、WebP · 不超过 16 MB</small><div class="bt-row">${button('fit','等比铺满')}${button('center','重置对齐')}${button('clear','移除底图','ghost')}</div>
      ${sliders.map(([key,name,min,max])=>`<label class="bt-slide"><span>${name}</span><input type="range" min="${min}" max="${max}" value="${map[key]}" data-grid="${key}"><output>${map[key]}%</output></label>`).join('')}
      <small>宽高和偏移按棋盘的百分比计算。格线设为 0 可隐藏成片内的格线，不影响顶视图选格。</small></aside></div>
      <footer class="bt-tool-status" role="status"></footer>`;
    const paper=q('#btTerrain'),canvas=q('#btMapLens'),status=q('footer');
    const message=(text,error=false)=>{status.textContent=text;status.classList.toggle('bt-error',error);};
    function camera(){
      if(!perspective||!preview||closed)return;
      const data=preview.log,g=canvas.getContext('2d');
      MW.BattleScene.overview(g,data,D.view(data,preview.setup),data.view,new Set());
    }
    function position(){
      const img=paper.querySelector('img');
      if(img)Object.assign(img.style,{width:map.width+'%',height:map.height+'%',left:50+map.dx+'%',top:50+map.dy+'%'});
      paper.style.setProperty('--bt-ink',map.lines/100);
      for(const el of root.querySelectorAll('[data-grid]')){
        const k=el.dataset.grid;el.value=map[k];el.nextElementSibling.textContent=map[k]+'%';
        el.disabled=k!=='lines'&&!map.src;
      }
      if(preview){Object.assign(preview.log.map,map);camera();}
    }
    function refresh(){
      map.cols=q('#btCols').valueAsNumber;map.rows=q('#btRows').valueAsNumber;
      q('[data-tool=apply]').disabled=true;
      try{
        if(!q('#btMapDegrees').checkValidity())throw Error('开场角度请填 −360 到 360 的整数。');
        if(!q('#btCols').checkValidity()||!q('#btRows').checkValidity())throw Error('列数和行数都要填 2 到 20 的整数。');
        preview=MW.Rules.call('battle.resize',{log,map});
        preview.setup=D.reconcile(preview.log,setup);
        const {cols,rows}=map;
        q('#btGridTitle').textContent=`${cols} 列 × ${rows} 行　·　${cols*rows} 格`;
        q('[data-tool=fit]').disabled=q('[data-tool=clear]').disabled=q('[data-tool=center]').disabled=!map.src;
        paper.style.setProperty('--bt-aspect',cols/rows);paper.style.setProperty('--bt-cols',cols);paper.style.setProperty('--bt-rows',rows);
        const {pieces}=D.current(preview.log,preview.setup);
        paper.innerHTML=P.backdrop(map)+`<div class="bt-net"></div>`+preview.log.cast.filter(a=>pieces.has(a.id)).map(a=>{
          const [x,z]=pieces.get(a.id);
          return `<span style="left:${(x+3.5)*100/cols}%;top:${(z+2.5)*100/rows}%" title="${esc(a.name)}">${esc(a.name)}</span>`;
        }).join('');
        const before=D.current(log,setup).pieces;
        const changes=log.cast.filter(a=>before.has(a.id)&&before.get(a.id).join()!==pieces.get(a.id)?.join());
        position();message(changes.length?'缩小棋盘将调整布阵：'+changes.map(a=>`${a.name} → ${pieces.has(a.id)?P.address(pieces.get(a.id)):'场下'}`).join('，'):'');
        q('[data-tool=apply]').disabled=false;
      }catch(e){preview=null;message(e.message+' 未改动原地图。',true);}
    }
    paper.onpointerdown=e=>{
      if(!preview||!map.src||e.button!==0||drag)return;
      paper.setPointerCapture(e.pointerId);drag={id:e.pointerId,x:e.clientX,y:e.clientY,dx:map.dx,dy:map.dy};
    };
    paper.onpointermove=e=>{
      if(drag?.id!==e.pointerId)return;
      map.dx=clamp(Math.round(drag.dx+(e.clientX-drag.x)*100/paper.clientWidth),-100,100);
      map.dy=clamp(Math.round(drag.dy+(e.clientY-drag.y)*100/paper.clientHeight),-100,100);position();
    };
    paper.onpointerup=paper.onpointercancel=paper.onlostpointercapture=()=>{drag=null;};
    for(const el of root.querySelectorAll('[data-grid]'))el.oninput=()=>{map[el.dataset.grid]=+el.value;position();};
    function angle(el){
      if(!el.validity.valid){q('[data-tool=apply]').disabled=true;message('开场角度请填 −360 到 360 的整数。',true);return;}
      map.rotation=el.valueAsNumber;
      q('#btMapAngle').value=q('#btMapDegrees').value=map.rotation;
      if(!perspective)q('[data-tool=toggleView]').click();
      if(!preview||q('[data-tool=apply]').disabled)refresh();else position();
    }
    q('#btMapAngle').oninput=q('#btMapDegrees').oninput=e=>angle(e.target);
    q('#btCols').oninput=q('#btRows').oninput=refresh;
    q('#btMapFile').onchange=async e=>{
      const file=e.target.files[0];e.target.value='';if(!file||upload)return;
      upload=true;root.inert=true;message('正在导入地图…');
      try{const src=await storeImage(file);if(!closed){Object.assign(map,alignment,{src});refresh();}}
      catch(err){if(!closed)message(err.message,true);}
      finally{upload=false;if(!closed)root.inert=false;}
    };
    root.onclick=e=>{
      const cmd=e.target.closest('[data-tool]')?.dataset.tool;if(!cmd||upload)return;
      if(cmd==='cancel')return cancel();
      if(cmd==='apply'&&preview){try{finish(preview.log);}catch(err){message(err.message,true);}return;}
      if(cmd==='toggleView'){
        perspective=!perspective;paper.hidden=perspective;canvas.hidden=!perspective;
        q('[data-tool=toggleView]').textContent=perspective?'回到顶视图':'看透视效果';
        q('#btMapAdvice').textContent=perspective?'布阵预览 · 回到顶视图可拖动底图。':'左上角为 A1 (1,1) · 拖动底图对齐格线，已放置的棋子会标在图上。';camera();return;
      }
      if(cmd==='fit'){
        const img=paper.querySelector('img');if(!img?.naturalWidth||!preview)return;
        const ratio=(img.naturalWidth/img.naturalHeight)/(map.cols/map.rows);
        if(ratio>3||ratio<1/3)return message('底图与棋盘比例相差太大，请先调行列，或用图宽、图高分别对齐。',true);
        Object.assign(map,alignment,{width:Math.max(100,Math.round(100*ratio)),height:Math.max(100,Math.round(100/ratio))});refresh();return;
      }
      if(cmd==='center'||cmd==='clear'){Object.assign(map,alignment);if(cmd==='clear')map.src='';refresh();}
    };
    refresh();
    return {get dirty(){return upload||initial!==JSON.stringify(map);},get busy(){return upload;},redraw:camera,hide(){drag=null;},dispose(){closed=true;root.onclick=null;}};
  }
  // Labels and quick inserts follow the chosen instruction language, not the
  // desktop skin. No string replacement in actor names or quoted dialogue.
  const lex={
    zh:['战斗剧本','取消','检查','同步到演出','行动角色','移动','对白','攻击','互动','点头','轮到我了！','插入一行','第一个数是列，第二个数是行。左上角 (1,1)。用 > 逐格指定路线。','每行一条。同步后替换战斗日志，可一次撤销。空行和 // 注释不写入。','目标','技能','回合','秒','镜头','环绕','{n} 条行动，检查通过','先写一条行动。'],
    'zh-Hant':['戰鬥腳本','取消','檢查','套用到戰鬥','行動角色','移動','對白','攻擊','互動','點頭','輪到我了！','插入一行','先列後行，左上角 (1,1)。用 > 逐格指定路線。','每行一條。套用會取代行動記錄，可復原。空行和 // 註解不寫入。','目標','技能','回合','秒','鏡頭','環繞','{n} 條行動，檢查通過','先寫一條行動。'],
    en:['Battle script','Cancel','Check','Apply to battle','Actor','move','say','attack','interact','nod','My turn!','Insert a line','Column first, then row. Top left is (1,1). List every cell, separated by >.','One action per line. Apply replaces all actions in one undo step. Blank lines and // comments are ignored.','Target','Skill','round','seconds','shot','orbit','{n} actions checked','Write an action first.'],
    ko:['전투 스크립트','취소','검사','전투에 적용','행동 캐릭터','이동','대사','공격','상호작용','끄덕이기','내 차례야!','한 줄 삽입','왼쪽 위 (1,1)부터 열, 행 순서로 입력하세요. 이동할 칸을 >로 연결하세요.','한 줄에 행동 하나를 입력하세요. 적용하면 전투 기록 전체가 바뀌며 한 번에 되돌릴 수 있습니다. 빈 줄과 // 주석은 저장되지 않습니다.','대상','스킬','턴','초','카메라','선회','행동 {n}개 검사 완료','행동을 먼저 입력하세요.'],
    ja:['戦闘スクリプト','キャンセル','確認','戦闘に適用','行動者','移動','台詞','攻撃','交流','頷く','私の番だ！','一行挿入','列、行の順で左上が (1,1)。一マスずつ > で区切ります。','一行に一つの行動。適用で全履歴を置き換えます。取り消し可能。空行と // コメントは保存しません。','対象','スキル','ターン','秒','カメラ','旋回','{n} 件の行動を確認しました','行動を入力してください。']
  };
  const cameraWords={
    zh:['地图:旋转','越肩','第一人称','第三人称'], 'zh-Hant':['地圖:旋轉','越肩','第一人稱','第三人稱'],
    ko:['지도:회전','어깨너머','1인칭','3인칭'],
    en:['map:rotate','shoulder','first','third'],ja:['マップ:回転','肩越し','一人称','三人称']
  };
  const routeLabels={
    zh:['选相邻格','没有可走的相邻格。',n=>`第 ${n} 行：请用 > 写出每一格，或先展开旧稿检查路线。`,'展开旧稿路线','已逐格列出路线。请核对或修改后，再应用到战斗。'],
    'zh-Hant':['選相鄰格','沒有可走的相鄰格。',n=>`第 ${n} 行：請用 > 寫出每一格，或先展開舊稿檢查路線。`,'展開舊稿路線','已逐格列出路線。請核對或修改後再套用。'],
    en:['Choose adjacent cell','No free adjacent cell.',n=>`Line ${n}: list each cell with > or expand the old route for review.`,'Expand old route','Review or edit the expanded route before applying.'],
    ko:['인접한 칸 선택','이동할 수 있는 인접한 칸이 없습니다.',n=>`${n}행: 이동할 칸을 하나씩 >로 연결하거나 이전 경로를 펼쳐 확인하세요.`,'이전 경로 펼치기','펼친 경로를 확인하거나 수정한 뒤 전투에 적용하세요.'],
    ja:['隣のマスを選択','移動できる隣のマスがありません。',n=>`${n} 行目：一マスずつ > で指定するか、旧形式の経路を展開してください。`,'旧形式の経路を展開','展開した経路を確認・編集してから適用してください。']
  };
  const monitorLabels={
    zh:['界面控件与外观','地图与网格','预览','暂停','点剧本行可定位画面','保留上次有效预览','返回首页','返回演出','去布阵'],
    'zh-Hant':['介面控件與外觀','地圖與網格','預覽','暫停','點選劇本行定位畫面','保留上次有效預覽','返回首頁','返回演出','前往布陣'],
    en:['Interface','Map','Play','Pause','Select a line to preview','Last valid preview','Home','Back','Place units'],
    ko:['화면 설정','지도와 격자','재생','일시 정지','줄을 선택해 미리 보기','마지막으로 유효한 미리 보기 유지','홈','연출로 돌아가기','캐릭터 배치'],
    ja:['画面設定','マップ','再生','一時停止','行を選んでプレビュー','直前のプレビューを保持','ホーム','演出に戻る','駒を配置']
  };
  function scriptPage(root,original,finish,cancel,fps,initial){
    // Format the last valid log, but validate new text from the current arrangement.
    // An old route may be invalid here; users still need to be able to edit it.
    const log=D.scriptLayout(original,initial.setup),base=initial.setup?{...log,moves:[]}:log;
    const q=s=>root.querySelector(s),map=P.board(log),active=log.cast.filter(a=>log.lineup.includes(a.id));
    let lang=localStorage.getItem('mw.battle.lang')||'zh';
    if(/^ko(?:[-_]|$)/i.test(lang))lang='ko';
    if(!Object.hasOwn(lex,lang))lang='zh';
    const wrap=s=>lang==='en'||lang==='ko'?`[${s}]`:`【${s}】`;
    // Rust owns the grammar and all coordinates. A legacy shorthand may produce
    // more cells than were typed. Never apply or translate that expansion silently.
    function run(text,expand=false){
      const result=MW.Rules.call('battle.script',{log:text==null?original:base,lang,text});
      if(text==null)return result;
      const formatted=expand?result.text.split('\n'):[];let i=0;
      result.source=text.split('\n').map((line,n)=>{
        if(!line.trim()||line.trim().startsWith('//'))return line;
        const move=result.moves[i++];if(move.kind!=='walk')return line;
        // In a validated move the final colon is after the actor, even for quoted names.
        const command=line.slice(1+Math.max(line.lastIndexOf(':'),line.lastIndexOf('：')));
        if(move.path.length===command.split(/[>＞→]/).length)return line;
        if(!expand)throw Object.assign(Error(routeLabels[lang][2](n+1)),{shorthand:true});
        return formatted[i-1];
      }).join('\n');
      return result;
    }
    const data=run(),name=a=>data.actors[log.cast.indexOf(a)];
    let dirty=!!initial.dirty,actor=active.find(a=>a.id===initial.actor)||active[0],target=active.find(a=>a.id===initial.target)||active[1],skill=log.skills.find(k=>k.id===initial.skill);
    let revision=initial.build(base),frame=0,raf=0,timer=0,valid=null,closed=false;
    const B=MW.Features.Composer.BattleDocument;
    const sound=MW.BattleSound.player();
    function stop(){
      sound.stop();cancelAnimationFrame(raf);raf=0;
      if(q('#btRunCode'))q('#btRunCode').textContent=monitorLabels[lang][2];
    }
    const canStage=()=>!initial.fromPlay&&!log.moves.length&&!q('#btCode').value.trim();
    function actionLabel(){
      q('[data-tool=apply]').textContent=canStage()?monitorLabels[lang][8]:lex[lang][3];
    }
    function draw(at=frame){
      if(closed)return;
      const {plan}=revision,total=plan.total;
      frame=clamp(at,0,Math.max(0,total-1));
      const guide=!total&&initial.setup?D.view(log,initial.setup):null;
      const missing=B.preview(q('#btCodeCanvas'),revision,frame,guide),seek=q('#btCodeSeek');
      seek.max=Math.max(0,total-1);seek.value=frame;seek.disabled=q('#btRunCode').disabled=!total;
      q('#btCodeTime').textContent=`${(frame/fps).toFixed(2)} / ${(total/fps).toFixed(2)} s`;
      const i=plan.items.findIndex(m=>frame<m.end),m=plan.items[i];
      const state=q('#btCodeFrame');
      if(missing.size){state.textContent=[...missing].join('、');return;}
      if(!m){state.textContent='';return;}
      if(m.degrees){state.textContent=`${i+1} / ${plan.items.length}　${cameraWords[lang][0]} ${m.degrees}°`;return;}
      const target=m.actor===m.target?'':` → ${log.cast[m.target].name}`;
      const hp=frame<m.hit?m.before:m.after;
      state.textContent=`${i+1} / ${plan.items.length}　${log.cast[m.actor].name}${target}　HP ${hp[m.target]}`;
    }
    function play(){
      if(raf)return stop();
      const total=revision.plan.total;if(!total)return;
      const start=frame>=total-1?0:frame,time=performance.now();
      q('#btRunCode').textContent=monitorLabels[lang][3];
      function tick(now){
        const n=start+Math.max(0,Math.floor((now-time)*fps/1000));
        if(n>=total){stop();draw(total-1);return;}
        if(n!==frame)draw(n);sound.sync(revision.plan,n);raf=requestAnimationFrame(tick);
      }
      tick(time);
    }
    function locate(){
      const code=q('#btCode');if(valid!==code.value)return;
      const end=code.value.indexOf('\n',code.selectionStart);
      const count=code.value.slice(0,end<0?undefined:end).split('\n').filter(l=>l.trim()&&!l.trim().startsWith('//')).length;
      stop();draw(revision.plan.items[Math.max(0,count-1)]?.hit??0);
    }
    // A broken line must never update the log or replace the last good frame.
    // During IME composition the textarea owns the selection and scroll position.
    function refresh(jump=true,checked=null){
      clearTimeout(timer);stop();
      const text=q('#btCode').value;
      try{
        const result=checked||run(text);
        if(!result.moves.length&&log.moves.length)throw Error(lex[lang][21]);
        const next={...log,moves:result.moves};
        revision=initial.build(next);valid=text;
        if(jump)locate();else draw(0);
        notice('');return next;
      }catch(err){notice(`${err.message} · ${monitorLabels[lang][5]}`,true);return null;}
    }
    function render(text,selection){
      clearTimeout(timer);stop();
      const L=lex[lang],M=monitorLabels[lang],choices=active.map(a=>[a.id,a.name+'  #'+a.id]);
      root.innerHTML=`<header class="bt-row bt-studio-head"><b>${L[0]}</b>${button('appearance',M[0])}${button('map',M[1])}
        <select class="select" id="btLang" aria-label="${lang==='ko'?'명령어 언어':'指令语言 / Language'}">${P.opts([['zh','简体中文'],['zh-Hant','繁體中文'],['en','English'],['ja','日本語'],['ko','한국어']],lang)}</select>
        ${button('cancel',M[initial.fromPlay?7:6],'ghost')}${button('check',L[2])}${button('apply',L[3],'primary')}</header>
        <div class="bt-tool-body bt-studio"><section class="bt-source"><div class="bt-code"><pre aria-hidden="true" id="btNumbers"></pre><textarea id="btCode" lang="${lang}" aria-label="${L[0]}" wrap="off" autocapitalize="off" autocomplete="off" spellcheck="false"></textarea></div><small>${L[13]}</small>
        <div class="bt-config"><label>${L[4]}<select id="btWriter" class="select">${P.opts(choices,actor.id)}</select></label><label>${L[14]}<select id="btVictim" class="select">${P.opts(choices,target.id)}</select></label>
        <label>${L[15]}<select id="btSpell" class="select"></select></label></div><div class="bt-snippets" aria-label="${L[11]}"></div>
        <small>${L[12]} <strong style="white-space:nowrap">${map.cols} × ${map.rows}</strong></small></section>
        <aside><b>${M[4]}</b><canvas id="btCodeCanvas" width="1920" height="1080" aria-label="${M[2]}"></canvas>
        <div class="bt-row"><button type="button" id="btRunCode" class="btn small">${M[2]}</button><input id="btCodeSeek" type="range" min="0" value="0" aria-label="${M[2]}"><output id="btCodeTime"></output></div>
        <output id="btCodeFrame"></output><code>;${L[16]}=2;${L[17]}=1.5;${L[18]}=${L[19]}</code>
        <small>${L[18]}：${cameraWords[lang].slice(1).join(' / ')}</small></aside></div>
        <footer class="bt-tool-status" role="status"></footer>`;
      const code=q('#btCode'),nums=q('#btNumbers');code.value=text;
      code.setSelectionRange(selection?.start??0,selection?.end??0);code.scrollTop=selection?.top||0;
      q('#btCodeSeek').oninput=e=>{stop();draw(+e.target.value);};q('#btRunCode').onclick=play;
      const rows=()=>{nums.textContent=Array.from({length:Math.min(2000,code.value.split('\n').length)},(_,i)=>String(i+1)).join('\n');nums.scrollTop=code.scrollTop;};
      const clearCells=()=>q('.bt-neighbours')?.remove();
      code.onclick=()=>{clearCells();locate();};
      code.onkeyup=e=>{clearCells();if(['ArrowUp','ArrowDown','Home','End','PageUp','PageDown'].includes(e.key))locate();};
      code.onscroll=()=>{nums.scrollTop=code.scrollTop;};
      code.oninput=e=>{
        stop();clearCells();rows();actionLabel();dirty=true;notice('');clearTimeout(timer);
        if(!e?.isComposing)timer=setTimeout(refresh,200);
      };
      code.oncompositionstart=()=>clearTimeout(timer);code.oncompositionend=()=>code.oninput();rows();
      q('#btWriter').onchange=e=>{actor=active.find(a=>a.id===+e.target.value);if(actor===target){target=active.find(a=>a!==actor);q('#btVictim').value=target.id;}snippets();};
      q('#btVictim').onchange=e=>{target=active.find(a=>a.id===+e.target.value);snippets();};
      q('#btSpell').onchange=e=>{skill=log.skills.find(k=>k.id===+e.target.value);snippets();};
      q('#btLang').onchange=e=>{
        const previous=lang;
        try{
          const {moves}=run(code.value);
          lang=e.target.value;
          const next=MW.Rules.call('battle.script',{log:{...base,moves},lang}),translated=next.text.split('\n');let i=0;
          const text=code.value.split('\n').map(line=>!line.trim()||line.trim().startsWith('//')?line:translated[i++]).join('\n');
          localStorage.setItem('mw.battle.lang',lang);render(text,{start:code.selectionStart,end:code.selectionEnd,top:code.scrollTop});
        }
        catch(err){lang=previous;e.target.value=previous;report(err);}
      };
      snippets();actionLabel();
      if(!refresh(!!selection)){
        // A map edit may have made the previous draft illegal. In that case
        // the committed take, not a partially rebuilt line, is the fallback.
        if(selection?.sample){
          try{revision=initial.build({...log,moves:selection.sample.moves});}
          catch{revision=initial.build(base);}
        }
        draw(selection?.sample?.frame??0);
      }else if(selection?.sample)draw(selection.sample.frame);
    }
    function snippets(){
      const L=lex[lang],held=log.skills.filter(k=>actor.skillIds.includes(k.id));
      if(!held.includes(skill))skill=held[0];q('#btSpell').innerHTML=P.opts(held.map(k=>[k.id,k.name+'  #'+k.id]),skill?.id);q('#btSpell').disabled=!skill;
      const values=[routeLabels[lang][0],JSON.stringify(L[10]),skill?`${name(target)},${data.skills[log.skills.indexOf(skill)]},25`:null,actor===target?null:`${name(target)},${L[9]}`];
      q('.bt-snippets').innerHTML=values.map((arg,i)=>arg?`<button type="button" data-tool="insert" ${i?'':'data-choose-cell'}><code>${esc(i?wrap(`${name(actor)}:${L[5+i]}=${arg}`):`${L[5]} · ${arg}`)}</code><span>＋</span></button>`:'').join('')+
        `<button type="button" data-tool="insert"><code>${wrap(cameraWords[lang][0]+'=90')}</code><span>＋</span></button>`;
      q('#btCode').placeholder=wrap(`${name(actor)}:${L[6]}=${JSON.stringify(L[10])}`);
    }
    function chooseCell(buttonEl,prefix){
      const prev=q('.bt-neighbours');if(prev){prev.remove();return;}
      const plan=MW.BattleScene.compile({...log,moves:run(prefix).moves},fps);
      const {cells}=MW.Features.Composer.BattleDocument.route(plan,log.cast.indexOf(actor),[],log.map);
      if(!cells.length)throw Error(routeLabels[lang][1]);
      const menu=document.createElement('div');menu.className='bt-neighbours';
      for(const p of cells){
        const el=document.createElement('button'),line=`${name(actor)}:${lex[lang][5]}=(${p[0]+4},${p[1]+3})`;
        el.type='button';el.dataset.tool='insert';el.textContent=P.address(p);
        el.dataset.line=el.title=wrap(line);menu.append(el);
      }
      buttonEl.after(menu);notice('');
    }
    function notice(text,error=false){q('footer').textContent=text;q('footer').classList.toggle('bt-error',error);}
    function report(err){
      notice(err.message,true);
      if(err.shorthand)q('footer').insertAdjacentHTML('beforeend',button('expand',routeLabels[lang][3]));
      const match=err.message.match(/^(?:第 |Line )?(\d+)(?: 行目?|행|:)/);
      if(!match)return;const n=Number(match[1])-1,code=q('#btCode'),lines=code.value.split('\n');
      const start=lines.slice(0,n).reduce((a,b)=>a+b.length+1,0);code.focus();code.setSelectionRange(start,start+(lines[n]?.length||0));
      code.scrollTop=Math.max(0,n-2)*parseFloat(getComputedStyle(code).lineHeight);
    }
    root.onclick=e=>{
      // 外层窗口也有 data-tool=script。只有工具按钮才执行指令，播放和拖动不要再次校验、跳到命中帧。
      const b=e.target.closest('button[data-tool]'),cmd=b?.dataset.tool,code=q('#btCode');if(!cmd)return;
      if(cmd==='cancel')return cancel();
      try{
        if(cmd==='appearance'||cmd==='map'){
          if(valid!==code.value)refresh();
          const {moves,cast,lineup}=revision.board.extra.battleLog;
          return initial.switchTo(cmd,{text:code.value,dirty,actor:actor.id,target:target.id,skill:skill?.id,
            start:code.selectionStart,end:code.selectionEnd,top:code.scrollTop,sample:{moves,cast,lineup,frame}});
        }
        if(cmd==='expand'){
          code.value=run(code.value,true).source;code.oninput();code.focus();notice(routeLabels[lang][4]);return;
        }
        if(cmd==='insert'){
          const at=code.value.indexOf('\n',code.selectionEnd),end=at<0?code.value.length:at;
          if(b.hasAttribute('data-choose-cell'))return chooseCell(b,code.value.slice(0,end));
          const line=b.dataset.line||b.querySelector('code').textContent;
          code.setRangeText((end&&code.value[end-1]!=='\n'?'\n':'')+line,end,end,'end');code.focus();code.oninput();return;
        }
        if(cmd==='apply'&&canStage())return initial.lineup();
        clearTimeout(timer);const result=run(code.value);if(!result.moves.length)throw Error(lex[lang][21]);
        if(cmd==='apply')finish(dirty?{...log,moves:result.moves}:log);else if(refresh(true,result))notice(lex[lang][20].replace('{n}',result.moves.length));
      }catch(err){report(err);}
    };
    render(initial.text??data.text,initial.text!=null?initial:null);
    return {get dirty(){return dirty;},redraw:()=>draw(),hide:stop,play,dispose(){closed=true;clearTimeout(timer);stop();root.onclick=null;}};
  }
  MW.Features.Composer.BattleTools={map:mapPage,script:scriptPage,storeImage};
})(window.MW);
