/* A rehearsal belongs to one editing source of one episode. The stored
 * scene is a detached copy. It never owns a reference to a live script line. */
(function(MW){
  'use strict';
  const C=MW.Features.Composer,B=C.BattleDocument,D=C.BattleDeployment;
  function capture(log,setup,fps){
    const {doc}=B.build(log,fps);
    const rgl=MW.SceneEngine.encode(doc);
    if(new TextEncoder().encode(rgl).length>2000000)throw Error('这场排演超过 2 MB，请拆分战斗或减少图片后再暂存。');
    const saved={version:1,updated:Date.now(),rgl,setup:setup?{locked:!!setup.locked,pieces:[...setup.pieces]}:null};
    read(saved,fps);
    return saved;
  }
  function read(entry,fps){
    if(entry?.version!==1||typeof entry.rgl!=='string'||entry.rgl.length>2000000)throw Error('暂存格式不支持，已保留原数据。');
    const scene=MW.SceneEngine.decode(entry.rgl),layer=scene.layers[0];
    if(scene.layers.length!==1||layer?.type!=='场景'||!layer.extra?.battleLog)throw Error('未找到暂存的战斗日志。');
    const log=B.editable(layer.extra.battleLog,layer.src);
    B.build(log,fps);
    let setup=null;
    if(entry.setup!==null){
      const {pieces,locked}=entry.setup||{};
      const invalid=()=>{throw Error('暂存的布阵数据有误，已保留当前排演。');};
      if(typeof locked!=='boolean'||!Array.isArray(pieces)||pieces.length>log.cast.length)invalid();
      setup={pieces:new Map(),locked:false};
      for(const item of pieces){
        if(!Array.isArray(item)||item.length!==2)invalid();
        const [id,cell]=item;
        if(setup.pieces.has(id)||!Array.isArray(cell)||cell.length!==2)invalid();
        setup=D.place(log,setup,id,cell);
      }
      setup.locked=locked;
      if(locked){
        for(const a of log.cast){
          if(!log.moves.some(m=>m.actor===a.id||m.target===a.id))continue;
          const cell=setup.pieces.get(a.id);
          if(!cell||cell[0]!==a.x||cell[1]!==a.z)invalid();
        }
      }
    }
    return {log,setup,entry};
  }
  function describe({log,setup,entry}){
    const time=Number.isFinite(entry.updated)?new Date(entry.updated).toLocaleString('zh-CN',{hour12:false}):'';
    const n=setup?setup.pieces.size:log.lineup.length;
    return [time,n+' 人在场',log.moves.length+' 个行动'].filter(Boolean).join(' · ');
  }
  function choose(saved,problem){
    const el=document.createElement('dialog');
    el.className='cm-review-dialog';el.id='btRehearsalDialog';
    const title=MW.EditWorkspace.active==='timeline'?'自由编排':'当前剧本';
    const info=saved?describe(saved)+'\n恢复后是一份独立排演，写入时会新建一段战斗。':problem;
    el.innerHTML='<form method="dialog"><h3>'+title+'的暂存排演</h3><p>'+MW.esc(info)+'</p><div>'+
      '<button value="no" autofocus>取消</button><button value="forget">清除暂存</button>'+
      (saved?'<button class="primary" value="restore">恢复排演</button>':'')+'</div></form>';
    document.body.append(el);el.showModal();
    return new Promise(resolve=>el.addEventListener('close',()=>{el.remove();resolve(el.returnValue);},{once:true}));
  }
  C.BattleRehearsal={capture,read,describe,choose};
})(window.MW);
