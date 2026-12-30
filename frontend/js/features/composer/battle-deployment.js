/* 开场摆棋是排演草稿，不是行动。null 表示已经确认站位，旧战斗原样使用日志。 */
(function(MW){
  'use strict';
  const B=MW.Features.Composer.BattleDocument;
  const used=(log,id)=>log.moves.some(m=>m.actor===id||m.target===id);
  const current=(log,setup)=>setup||{locked:true,pieces:new Map(log.cast.filter(a=>log.lineup.includes(a.id)).map(a=>[a.id,[a.x,a.z]]))};
  const fixed=(log,setup,id)=>setup.locked&&setup.pieces.has(id)&&used(log,id);
  const required=(log,setup)=>log.cast.find(a=>!setup.pieces.has(a.id)&&used(log,a.id));
  const next=(log,setup)=>(required(log,setup)||log.cast.find(a=>!setup.pieces.has(a.id)))?.id||0;
  // Never mutate an earlier placement: undo snapshots share the immutable log and map.
  function place(log,setup,id,pos){
    if(!id||!log.cast.some(a=>a.id===id))throw Error('先选一名角色，再点空格。');
    if(fixed(log,setup,id))throw Error('已有行动用到这名角色，请先修改对应的战斗记录。');
    const pieces=new Map(setup.pieces);
    if(pos){
      const {cols=7,rows=5}=log.map||{},[x,z]=pos;
      if(!Number.isInteger(x)||!Number.isInteger(z)||x< -3||z< -2||x>=cols-3||z>=rows-2)throw Error('请把角色放在棋盘内。');
      if([...pieces.values()].some(p=>p.join()===pos.join()))throw Error('这个格子已有棋子，请点空格。');
      pieces.set(id,pos);
    }else pieces.delete(id);
    return {...setup,pieces};
  }
  // Only a deliberate drag may swap two pieces. A bench card never displaces a unit.
  function drop(log,setup,id,pos){
    const prior=setup.pieces.get(id);
    const occupant=[...setup.pieces].find(([,p])=>p.join()===pos.join())?.[0];
    if(!occupant)return place(log,setup,id,pos);
    if(occupant===id)return setup;
    if(!prior)throw Error('这里已有角色。请把候场角色拖到空格。');
    const free=place(log,setup,id,null);
    return place(log,place(log,free,occupant,prior),id,pos);
  }
  // Changing cards or shrinking an unconfirmed board must not place anybody on the user's behalf.
  function reconcile(log,setup,previous){
    if(!setup){
      if(!previous||previous.lineup.filter(id=>log.cast.some(a=>a.id===id)).length>=2)return null;
      setup=current(previous,null);
    }
    const {cols=7,rows=5}=log.map||{},pieces=new Map(),taken=new Set();
    const inside=([x,z])=>x>=-3&&z>=-2&&x<cols-3&&z<rows-2;
    // A resized, recorded actor takes precedence over an unconfirmed extra.
    for(const a of log.cast){
      if(!fixed(log,setup,a.id))continue;
      const prior=setup.pieces.get(a.id),p=inside(prior)?prior:[a.x,a.z];
      pieces.set(a.id,p);taken.add(p.join());
    }
    for(const a of log.cast){
      const p=setup.pieces.get(a.id);
      if(p&&inside(p)&&!taken.has(p.join()))pieces.set(a.id,p);
    }
    const same=pieces.size===setup.pieces.size&&[...pieces].every(([id,p])=>setup.pieces.get(id)===p);
    return same?setup:{...setup,pieces};
  }
  function confirm(log,setup){
    if(!setup)return log;
    const missing=required(log,setup);
    if(missing)throw Error(`请先把剧本里的「${missing.name}」放到战场。`);
    if(setup.pieces.size<2)throw Error('至少放置两名角色才能进入战斗。');
    const lineup=log.cast.filter(a=>setup.pieces.has(a.id)).map(a=>a.id);
    return {...log,lineup,cast:B.positionCast(log,setup.pieces)};
  }
  // A script written first may use sample positions. Once a cast is ready, even
  // the script editor's adjacent-cell menu must ignore everyone on the bench.
  function scriptLayout(log,setup){
    if(!setup)return log;
    if(setup.pieces.size>=2&&!required(log,setup))return confirm(log,setup);
    return {...log,cast:B.positionCast(log,setup.pieces)};
  }
  function view(log,setup,selected=0){
    const {pieces}=current(log,setup),active=[];
    const tiles=log.cast.map((a,i)=>{
      if(!pieces.has(a.id))return [a.x,a.z];
      active.push(i);return pieces.get(a.id);
    });
    return {tiles,active,hp:log.cast.map(a=>a.hp),actor:pieces.has(selected)?log.cast.findIndex(a=>a.id===selected):-1,target:-1,path:[],round:1};
  }
  MW.Features.Composer.BattleDeployment={current,fixed,required,next,place,drop,reconcile,confirm,scriptLayout,view};
})(window.MW);
