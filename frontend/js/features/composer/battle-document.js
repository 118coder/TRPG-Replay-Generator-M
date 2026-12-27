/* 战斗日志是场景层的可编辑源，不是另存的视频。时间轴关键帧、叠加图层和效果仍走 SceneEngine。 */
(function (MW) {
  'use strict';
  const E=MW.SceneEngine,Scene=MW.BattleScene;
  function blank(){return {version:2,hud:true,lineup:[1,2],cast:[
    {id:1,name:'小白',src:'bai-normal',hp:100,skillIds:[1,2,3],x:-2,z:1},
    {id:2,name:'小黑',src:'hei-normal',hp:100,skillIds:[1,2,3],x:2,z:-1}],skills:[
    {id:1,name:'弧光斩',style:'slash',frames:[]},{id:2,name:'星环',style:'pulse',frames:[]},{id:3,name:'回春',style:'heal',frames:[]}],moves:[]};}
  const nextId=items=>Math.max(0,...items.map(i=>i.id))+1;
  const keyOf=(log,plan,i)=>[...`战斗 #${plan.items[i].id} · 第 ${plan.items[i].round} 回合 · ${Scene.title(log,plan.items[i],log.moves[i])}`].slice(0,36).join('');
  const sameCamera=(l,plan)=>l.keys.length===plan.camera.length&&l.keys.every((k,i)=>{
    const [t,x,y,s,r]=plan.camera[i];return k.t===t&&k.x===x&&k.y===y&&k.s===s&&k.r===r&&k.o===100&&k.e==='平滑'&&!Object.keys(k.v||{}).length&&!k.extraTail&&!k.extraValues;
  });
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
      regenerate=natural&&sameCamera(board,before)&&!MW.Features.Scene.PropTracks.hasAny(board);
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
    board.extra.battleLog=log;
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
  function editable(source){
    const log=structuredClone(source||blank());
    log.lineup??=log.cast.map(a=>a.id);
    for(const a of log.cast)a.skillIds??=log.skills.map(s=>s.id);
    if(log.version===1)for(const m of log.moves)if(!m.kind)m.legacy=true;
    log.version=2;
    return log;
  }
  function route(plan,actor,path){
    return MW.Rules.call('battle.steps',{start:plan.tiles[actor],occupied:plan.active.filter(i=>i!==actor).map(i=>plan.tiles[i]),path});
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
  MW.Features.Composer.BattleDocument={blank,build,nextId,editable,route,record};
})(window.MW);
