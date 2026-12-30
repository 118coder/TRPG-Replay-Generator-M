/* 战斗日志是场景层的可编辑源，不是另存的视频。时间轴关键帧、叠加图层和效果仍走 SceneEngine。 */
(function (MW) {
  'use strict';
  const E=MW.SceneEngine,Scene=MW.BattleScene;
  function defaultCards(){return {cast:[
    {id:1,name:'小白',src:'bai-normal',hp:100,skillIds:[1,2,3]},
    {id:2,name:'小黑',src:'hei-normal',hp:100,skillIds:[1,2,3]}],skills:[
    {id:1,name:'弧光斩',style:'slash',frames:[]},{id:2,name:'星环',style:'pulse',frames:[]},{id:3,name:'回春',style:'heal',frames:[]}]};}
  // 角色卡不保存位置。原生规则和技能试播需要完整坐标，即使角色还在候场。
  // 先保留玩家点过的格子，再给候场角色分配仅供校验的空位；它们不参与走位或显示。
  function positionCast(log,places){
    const {cols=7,rows=5}=log.map||{},taken=new Set([...places.values()].map(p=>p.join()));
    let next=0;
    function free(){
      while(next<cols*rows){
        const i=next++,p=[i%cols-3,Math.floor(i/cols)-2];
        if(!taken.has(p.join()))return p;
      }
      throw Error('棋盘格子不够，请先扩大地图。');
    }
    return log.cast.map(a=>{
      const current=[a.x,a.z];
      const [x,z]=places.get(a.id)||(a.x!=null&&a.z!=null&&!taken.has(current.join())?current:free());
      taken.add([x,z].join());return {...a,x,z};
    });
  }
  // 试播和手写剧本的示范位置不等于上场名单。新排演单独从空棋盘开始。
  function blank(cards=defaultCards()){
    const {cast,skills}=cards;
    const sample=new Map([[cast[0].id,[-2,1]],[cast[1].id,[2,-1]]]);
    return {version:2,hud:true,cast:positionCast(cards,sample),skills,lineup:cast.map(a=>a.id),moves:[]};
  }
  // Skill cards and the preset picker share a throw-away two-actor scene.
  // Never insert the demonstration into the current log or the project library.
  function audition(log,skill,fps,{actorId,ms=2400,shot='wide',amount=0}={}){
    const temp=blank(),actor=log.cast.find(a=>a.id===actorId)||
      log.cast.find(a=>a.skillIds.includes(skill.id))||log.cast[0];
    const other=log.cast.find(a=>a.id!==actor.id);
    for(const [i,a] of [actor,other].entries()){
      Object.assign(temp.cast[i],{name:a.name,src:a.src,faceCamera:a.faceCamera,skillIds:[skill.id]});
    }
    temp.appearance={...log.appearance,round:false};temp.backdrop=log.backdrop;
    temp.hud=false;temp.skills=[skill];
    temp.moves=[{id:1,kind:'attack',actor:1,target:2,round:1,ms,skill:skill.id,shot,amount}];
    return MW.Features.Composer.BattleDocument.build(temp,fps);
  }
  function projectCards(){
    const saved=MW.EditWorkspace.battleLibrary;
    if(saved===undefined)return defaultCards();
    // 没有卡库的旧工程才用示例；已保存的卡片损坏时不能拿示例覆盖。
    try{
      const {cast,skills}=saved;
      if(!Array.isArray(cast)||!cast.every(a=>Array.isArray(a.skillIds)))throw Error();
      // 兼容旧卡库。只在副本中移除坐标，不重写已保存的工程和战斗层。
      const cards=structuredClone({cast:cast.map(({x,z,...card})=>card),skills});
      Scene.compile(blank(cards),MW.S.doc.config.frameRate||30);
      return cards;
    }catch{throw Error('工程数据库中的角色卡或技能卡无法读取。原数据已保留，请先另存备份。');}
  }
  // A turn boundary is editing metadata, not a wait, a move or a video frame.
  function currentRound(log){
    const last=log.moves.at(-1)?.round;
    return last&&last===log.endedRound&&last<9999?last+1:last||1;
  }
  function endRound(log,actor,path,ms,shot='push'){
    const round=currentRound(log);
    if(round>=9999)throw Error('已到第 9999 回合，请另起一场战斗。');
    const copy=path.length?record(log,{kind:'walk',round,actor,target:actor,path,ms,shot}).copy:{...log};
    if(copy.moves.at(-1)?.round!==round)throw Error('请先安排本回合的行动。');
    copy.endedRound=round;
    return copy;
  }
  const nextId=items=>Math.max(0,...items.map(i=>i.id))+1;
  const keyOf=(log,plan,i)=>[...`战斗 #${plan.items[i].id} · 第 ${plan.items[i].round} 回合 · ${Scene.title(log,plan.items[i],log.moves[i])}`].slice(0,36).join('');
  const sameCamera=Scene.sameCamera;
  function build(log,fps,original=null,layerId=null){
    const plan=Scene.compile(log,fps),n=Math.max(1,plan.total);
    let doc,board,regenerate=true;
    if(original){
      doc=structuredClone(original);board=doc.layers.find(l=>l.id===layerId);
      if(!board?.extra?.battleLog)throw Error('没有找到这份日志原来的场景层，请重新打开。');
      if(board.lock)throw Error('战棋场景层已锁定，请先解锁。');
      const old=board.extra.battleLog,before=Scene.compile(old,fps);
      const natural=doc.n===before.total&&board.a===0&&board.b===doc.n;
      // User edits take precedence: rebuilding HP must not overwrite their hand-tuned camera.
      regenerate=natural&&sameCamera(board,before,true)&&!MW.Features.Scene.PropTracks.hasAny(board);
      // 只移除每个生成标记的一份；同名的用户标记仍然保留。
      const previous=new Set(before.items.map((_,i)=>keyOf(old,before,i)));
      doc.markers=(doc.markers||[]).filter(m=>!previous.delete(m.name));
      if(natural&&n!==doc.n){
        E.retime(doc,n);board=doc.layers.find(l=>l.id===layerId);
        if(!board)throw Error('调整时长后战棋层已不在范围内，未修改原稿。');
      }
    }else{
      board={id:1,uid:E.newId('layer'),name:'战棋场景 · 镜头',type:'场景',src:'black',a:0,b:n,fx:'',p:{},extra:{},hidden:false,lock:false,flip:false,blend:'正常',target:0,keys:[]};
      doc={schemaVersion:2,docId:E.newId('doc'),name:'战斗演出',n,fps,layers:[board],markers:[],avoid:false};
    }
    // A local backdrop IS the scene layer's source. The existing project packer
    // and relinker can update that single path; do not duplicate it in the log.
    if(log.appearance?.local){
      const {backdrop,...stored}=log;
      board.src=backdrop||board.src;board.extra.battleLog=stored;
    }else{
      if(board.extra.battleLog?.appearance?.local)board.src='black';
      board.extra.battleLog=log;
    }
    if(regenerate&&(!board.keys.length||!sameCamera(board,plan)))board.keys=plan.camera.length?plan.camera.map(values=>E.numKey(...values)):[E.numKey(0)];
    const time=t=>board.a+Math.round(t*(board.b-board.a-1)/Math.max(1,n-1));
    for(const [i,item] of plan.items.entries()){
      if(doc.markers.length>=300)throw Error('演出标记超过 300 个，请拆分战斗或减少标记。');
      doc.markers.push({t:time(item.hit),name:keyOf(log,plan,i)});
    }
    doc.markers.sort((a,b)=>a.t-b.t);
    return {doc,board,plan,time,regenerate};
  }
  // Work on a copy, including when upgrading a v1 log. Preserve original attack timing.
  function editable(source,src){
    const log=structuredClone(source||blank());
    if(log.appearance?.local&&src)log.backdrop=src;
    log.lineup??=log.cast.map(a=>a.id);
    for(const a of log.cast)a.skillIds??=log.skills.map(s=>s.id);
    if(log.version===1)for(const m of log.moves)if(!m.kind)m.legacy=true;
    log.version=log.map?3:2;
    return log;
  }
  function route(plan,actor,path,map){
    return MW.Rules.call('battle.steps',{map,start:plan.tiles[actor],occupied:plan.active.filter(i=>i!==actor).map(i=>plan.tiles[i]),path});
  }
  // One user confirmation can append a walk and an attack. Validate the entire
  // replay before publishing either of them. Keep IDs stable across inserts.
  function record(log,row,{edit=0,before=0,walk=null}={}){
    const copy=structuredClone(log),moves=copy.moves;
    let id=nextId(moves);
    const at=edit||before?moves.findIndex(m=>m.id===(edit||before)):moves.length;
    if(at<0)throw Error('找不到要编辑的行动。');
    const events=[];
    if(walk)events.push({...walk,id:id++});
    const last={...row,id:edit||id};events.push(last);
    moves.splice(at,edit?1:0,...events);moves.sort((a,b)=>a.round-b.round);
    return {copy,id:last.id,first:events[0].id};
  }
  // Script and manual playback use the same frame, camera and overlay renderer.
  function preview(canvas,revision,frame,guideState=null,view){
    const {doc,board:stage,time}=revision;
    const g=canvas.getContext('2d');
    const at=time(frame),pose=E.pose(stage,at);
    g.setTransform(1,0,0,1,0,0);g.fillStyle='#06111e';g.fillRect(0,0,1920,1080);
    g.save();g.translate(pose.x,pose.y);g.rotate(pose.r*Math.PI/180);g.scale((stage.flip?-1:1)*pose.s/100,(stage.flipY?-1:1)*pose.s/100);g.translate(-960-(+stage.extra?.anchor?.x||0),-540-(+stage.extra?.anchor?.y||0));g.globalAlpha=pose.o/100;
    const missing=new Set();
    if(guideState){
      g.setTransform(1,0,0,1,0,0);g.globalAlpha=1;
      const log=stage.extra.battleLog;
      Scene.overview(g,log,guideState,view,missing,stage.src);
      const {actor,active,hp,path,progress,round}=guideState;
      if(active.length)MW.BattleWidgets.draw(g,log,{entry:{actor:actor>=0?actor:active[0],round:round||currentRound(log)},
        hp,activeIds:active,move:guideState.degrees?{kind:'rotate',degrees:guideState.degrees}:path.length?{kind:'walk'}:null,index:log.moves.length,progress},missing);
    }else Scene.draw(g,stage,at,doc.fps,missing,view);
    g.restore();
    return missing;
  }
  MW.Features.Composer.BattleDocument={blank,audition,projectCards,positionCast,build,preview,nextId,editable,route,record,currentRound,endRound};
})(window.MW);
