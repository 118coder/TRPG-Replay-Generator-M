/* Browser-side checks for test_battle_draw.py. Use the same painter, generated
   camera keys, WASM and portraits as the editor. No user project is loaded. */
(function(){
  'use strict';
  const check=(ok,msg)=>{if(!ok)throw Error(msg);};
  const src='@texture/arena.png';
  const cases=[
    [7,5,'wide','moon','legacy',''],
    [7,5,'wide','moon','tile',''],
    [20,20,'wide','moon','plain',''],
    [20,20,'wide','moon','plain','bamboo'],
    [20,20,'wide','moon','tile',''],
    [20,20,'wide','lotus','tile','maple'],
    [20,20,'push','lotus','tile','snow'],
    [20,20,'orbit','moon','tile','aether'],
    [20,20,'first','moon','tile','bamboo'],
    [20,20,'third','lotus','tile',''],
    [20,20,'shoulder','moon','tile','maple']
  ];
  function canvas(w=1920,read=true){
    const c=document.createElement('canvas');c.width=w;c.height=w*9/16;
    return c.getContext('2d',read?{willReadFrequently:true}:undefined);
  }
  // A detailed non-repeating floor makes false cache hits and seams visible.
  async function texture(portraits={}){
    const g=canvas(1600),tile=g.canvas;
    tile.height=1000;
    const grad=g.createLinearGradient(0,0,1600,1000);
    grad.addColorStop(0,'#183650');grad.addColorStop(.4,'#215861');
    grad.addColorStop(.62,'#3b7180');grad.addColorStop(1,'#111f3e');
    g.fillStyle=grad;g.fillRect(0,0,1600,1000);g.save();g.translate(800,500);
    for(let k=0;k<96;k++){
      g.rotate(Math.PI/48);g.fillStyle=k%2?'#83d9c923':'#c9f3c40f';g.fillRect(210,0,670,k%3===0?8:3);
      if(k%8===0){
        g.beginPath();g.moveTo(0,-190);g.bezierCurveTo(-115,-300,-60,-352,0,-452);
        g.bezierCurveTo(60,-352,115,-300,0,-190);g.closePath();
        g.fillStyle='#cdf5d212';g.fill();g.lineWidth=5;g.strokeStyle='#f1f1bc93';g.stroke();
      }
    }
    for(const r of [96,98,174,180,447,466,470]){
      g.beginPath();g.arc(0,0,r,0,2*Math.PI);g.lineWidth=4;g.strokeStyle='#c0f2dfa8';g.stroke();
    }
    g.restore();
    for(let k=0;k<1500;k++){
      g.fillStyle=k%2?'#aefff9a0':'#ffce7b99';g.fillRect(k*157%1600,(k*k*3+193*k)%1000,2,2);
    }
    const img=new Image();img.src=tile.toDataURL();await img.decode();
    const tools=MW.Stage.compositeTools,get=tools.getImage,casts=new Map();
    // Decode fresh copies of the exact same PNGs on both file: pages. Otherwise
    // the gallery can reuse a mip level from a previous portrait preview.
    for(const [id,url] of Object.entries(portraits)){
      const bytes=Uint8Array.from(atob(url.split(',')[1]),b=>b.charCodeAt(0));
      const img=new Image();img.src=URL.createObjectURL(new Blob([bytes],{type:'image/png'}));
      try{await img.decode();casts.set(id,{img,ready:true});}finally{URL.revokeObjectURL(img.src);}
    }
    const asset={img,ready:true,reads:0};
    tools.getImage=function(key,...args){
      if(key!==src)return casts.get(key)||get.call(this,key,...args);
      asset.reads++;return asset.absent?null:asset;
    };
    await Promise.all(['bai-normal','hei-normal'].map(id=>tools.getImage(id).img.decode()));
    return asset;
  }
  function make([cols,rows,shot,skill,type,theme]){
    // makeBoard already compiled its own immutable log. Give the modified
    // fixture a distinct identity so neither painter can reuse its 7x5 plan.
    const {board}=makeBoard(cards.find(c=>c.id===skill),shot);
    const log=structuredClone(board.extra.battleLog);
    if(type!=='legacy'){
      log.map={cols,rows,lines:45,width:124,height:132,dx:4,dy:-5};log.version=3;
      if(type==='tile')log.map.src=src;
      log.cast[0].x=Math.floor(cols*.28)-3;log.cast[0].z=Math.floor(rows*.68)-2;
      log.cast[1].x=Math.floor(cols*.72)-3;log.cast[1].z=Math.floor(rows*.30)-2;
    }
    if(theme)log.appearance={scenery:theme};
    return log;
  }
  const pixels=g=>new Uint32Array(g.getImageData(0,0,g.canvas.width,g.canvas.height).data.buffer);
  function compare(a,b,name){
    check(a.length===b.length,name+' 尺寸不同');
    for(let i=0;i<a.length;i++)if(a[i]!==b[i])throw Error(name+' 像素 '+i+' 不一致 '+a[i]+' / '+b[i]);
  }
  const engines=()=>[window.referenceDoc,window.previewDoc];
  function render(g,doc,rev,at){
    const missing=doc.preview(g.canvas,rev,at);
    check(!missing.size,'素材缺失 '+[...missing]);
  }
  function comparePreview(){
    const contexts=[canvas(),canvas()],docs=engines(),results=[];
    // The second copy of the painter is independent. In the normal regression
    // test, give that copy a fresh mesh identity on every call to force a miss.
    const rules=MW.Rules,cold={...rules,battleFrame(args){
      const f=rules.battleFrame(args);return {...f,grid:f.grid.slice()};
    }};
    for(const test of cases){
      const log=make(test),rev=docs.map(d=>d.build(log,30));
      const {start,end,hit}=rev[0].plan.items.at(-1);
      const times=[start,hit-2,hit+3,end-1,hit-2];
      for(const at of times){
        if(!window.hasBefore)MW.Rules=cold;
        try{render(contexts[0],docs[0],rev[0],at);}finally{MW.Rules=rules;}
        render(contexts[1],docs[1],rev[1],at);
        compare(pixels(contexts[0]),pixels(contexts[1]),test.join('/')+' @'+at);
      }
      results.push({test,times});
    }
    return results;
  }
  async function invalidation(asset){
    const proto=CanvasRenderingContext2D.prototype,original=proto.drawImage;
    let triangles=0,plateDraws=0,created=[];
    const create=document.createElement;
    document.createElement=function(tag,...args){
      const el=create.call(this,tag,...args);if(tag==='canvas')created.push(el);return el;
    };
    proto.drawImage=function(pic,...args){
      if(args.length===8)triangles++;
      if(args.length===2&&pic instanceof HTMLCanvasElement&&pic.width===this.canvas.width)plateDraws++;
      return original.call(this,pic,...args);
    };
    const g=canvas(960),traces=[];
    let log=make(cases[4]),view,apply;
    const capture=(at=8,overview=false)=>{
      const n=g.canvas.width/1920,missing=new Set();
      triangles=0;plateDraws=0;asset.reads=0;created=[];
      g.save();g.resetTransform();g.clearRect(0,0,g.canvas.width,g.canvas.height);
      g.scale(n,n);apply?.(g);
      const {board,plan}=previewDoc.build(log,30);
      if(overview){
        const {tiles,hp,active}=plan,[x,z]=tiles[0];
        const path=at===8?[[x+1,z]]:[[x,z-1]];
        MW.BattleScene.overview(g,log,{tiles,hp,active,actor:0,target:1,path},view,missing);
      }else MW.BattleScene.draw(g,board,at,30,missing,view);
      g.restore();if(log.map.src)check(asset.reads>0,'漏报了本帧的地图依赖');
      const buffers=created.filter(c=>c.width===g.canvas.width&&c.height===g.canvas.height).length;
      return {pixels:pixels(g),missing:[...missing],triangles,plateDraws,buffers};
    };
    const stable=(name,overview=false)=>{
      const a=capture(8,overview),b=capture(8,overview),c=capture(8,overview);
      check(!a.missing.length&&!b.missing.length&&!c.missing.length,name+' 素材缺失');
      check(a.triangles>0&&b.triangles===a.triangles&&c.triangles===0&&c.plateDraws===1,
        name+' 静止底板没有在正确时机复用 '+[a.triangles,b.triangles,c.triangles,c.plateDraws]);
      compare(a.pixels,b.pixels,name+' 建缓存');compare(a.pixels,c.pixels,name+' 命中');
      traces.push({name,triangles:[a.triangles,b.triangles,c.triangles],buffers:[a.buffers,b.buffers,c.buffers]});
      return c.pixels;
    };
    const changed=(a,b,name)=>check(a.some((v,i)=>b[i]!==v),name+' 仍显示旧画面');
    const direct=name=>{
      for(let i=0;i<3;i++)check(capture().triangles>0,name+' 错用了旧底板');
      traces.push({name,direct:true});
    };
    try{
      let state=stable('全景');
      check(traces[0].triangles[0]===800,'20×20 全景没有完整铺图');
      check(String(traces[0].buffers)==='0,1,0','探测帧或复用帧额外创建了全景画布');
      log.map.src='';
      const plain=capture();check(!plain.triangles&&!plain.plateDraws,'清空贴图后复用了旧底板');
      changed(state,plain.pixels,'清空贴图');
      log.map.src=src;compare(state,stable('重新贴图'),'还原贴图');
      log.appearance={atmosphere:'snow_m'};
      const snow=capture();check(!snow.triangles,'天气变化重新生成了棋盘');
      changed(state,snow.pixels,'开启落雪');
      delete log.appearance;compare(state,capture().pixels,'关闭落雪');
      traces.push({name:'天气独立于棋盘',triangles:snow.triangles});
      for(const [name,edit] of [
        ['隐藏网格',()=>log.map.lines=0],['移动地形',()=>log.map.dx=18],
        ['缩放地形',()=>log.map.height=92],['竹庭',()=>log.appearance={scenery:'bamboo'}],
        ['枫林',()=>log.appearance.scenery='maple'],['转动镜头',()=>view={yaw:.22,pitch:0,zoom:1}],
        ['恢复镜头',()=>view=undefined]
      ]){
        edit();const next=stable(name);changed(state,next,name);state=next;
      }
      g.imageSmoothingEnabled=false;stable('关闭平滑');
      g.imageSmoothingEnabled=true;g.imageSmoothingQuality='high';stable('切换画质');
      g.canvas.width=1280;g.canvas.height=720;stable('画布改为 1280×720');
      log=make(cases[1]);stable('切回 7×5');
      log.map.lines=73;const route=stable('排演路线',true);
      const next=capture(9,true);check(!next.triangles,'排演路线刷新了相同的底板');changed(route,next.pixels,'路线');
      apply=c=>c.translate(20,-12);direct('自定义位移');
      apply=c=>c.rotate(.02);direct('旋转画布');
      apply=c=>c.globalAlpha=.5;direct('半透明场景');
      apply=undefined;
      log.appearance={local:true,fit:'cover'};log.backdrop=src;direct('自定义远景');
      delete log.appearance;delete log.backdrop;
      const ready=stable('图像已加载');
      asset.absent=true;check(capture().missing.includes('战斗地图'),'缺图没有告警');
      asset.absent=false;asset.ready=false;
      const waiting=capture();check(!waiting.triangles&&!waiting.missing.length,'等待解码时错误复用');
      changed(ready,waiting.pixels,'等待解码');
      asset.ready=true;compare(ready,stable('图片晚到'),'恢复图片');
      const old=asset.img.src,other=canvas(1600);other.canvas.height=1000;
      other.fillStyle='#8e3c31';other.fillRect(0,0,1600,1000);
      asset.img.src=other.canvas.toDataURL();await asset.img.decode();
      changed(ready,stable('同一图片对象换源'),'同一图片对象换源');
      const replacement=new Image();replacement.src=old;await replacement.decode();asset.img=replacement;
      compare(ready,stable('同一地址换图'),'返回原图');
      return traces;
    }finally{proto.drawImage=original;document.createElement=create;}
  }
  function samples(){
    return cases.slice(4).map(test=>{
      const log=make(test),{board,plan}=previewDoc.build(log,30);
      return {test,board,at:plan.items.at(-1).hit+3};
    });
  }
  async function movieHashes(samples){
    const g=canvas(960),out=[];
    g.imageSmoothingQuality='high';
    for(const {test,board,at} of samples){
      const k=MW.SceneEngine.pose(board,at),missing=new Set();
      const frame=()=>{
        g.setTransform(.5,0,0,.5,0,0);g.fillStyle='#06111e';g.fillRect(0,0,1920,1080);
        g.save();g.translate(k.x,k.y);g.rotate(k.r*Math.PI/180);g.scale(k.s/100,k.s/100);
        g.translate(-960,-540);g.globalAlpha=k.o/100;
        MW.BattleScene.draw(g,board,at,30,missing);g.restore();
        check(!missing.size,'成片素材缺失 '+[...missing]);
      };
      frame();const first=pixels(g);frame();frame();
      const hit=pixels(g);compare(first,hit,test.join('/')+' 离线重复取帧');
      const hash=await crypto.subtle.digest('SHA-256',hit.buffer);
      out.push([test,[...new Uint8Array(hash)].map(v=>v.toString(16).padStart(2,'0')).join('')]);
    }
    return out;
  }
  function measure([index,frames,rounds]){
    const test=cases[index],docs=engines(),log=make(test),rev=docs.map(d=>d.build(log,30));
    const g=docs.map(()=>canvas(1920,false)),elapsed=[[],[]];
    const {start,end}=rev[0].plan.items.at(-1);
    const times=Array.from({length:frames},(_,i)=>start+Math.round((end-start-1)*i/(frames-1)));
    for(let pass=0;pass<rounds;pass++)for(const j of pass%2?[1,0]:[0,1]){
      // Complete one run before swapping. Otherwise the second painter would
      // borrow the first one's WASM projection on every moving-camera frame.
      for(let i=-4;i<frames;i++){
        const at=times[i<0?i+4:i],t=performance.now();
        render(g[j],docs[j],rev[j],at);
        g[j].getImageData(0,0,1,1);
        if(i>=0)elapsed[j].push(+(performance.now()-t).toFixed(3));
      }
    }
    return {test,elapsed};
  }
  function sheet(){
    const ids=[4,6,7,8,9,10],shots=['固定全景','推进','环绕','第一人称','第三人称','过肩'];
    const out=canvas(1632),g=canvas();
    out.canvas.height=1560;out.fillStyle='#0b1825';out.fillRect(0,0,1632,1560);
    out.fillStyle='#edf6f4';out.font='600 34px "Microsoft YaHei"';
    out.fillText('摸工坊   /   自定义纹理战场',36,58);
    out.fillStyle='#96c9ca';out.font='21px "Microsoft YaHei"';out.textAlign='right';
    out.fillText('20 × 20 棋盘     ·     六种镜头     ·     战斗剧本实帧',1596,56);
    out.textAlign='left';out.imageSmoothingQuality='high';
    for(const [i,id] of ids.entries()){
      const test=[...cases[id]];test[3]=['moon','lotus','storm','blaze','aegis','frost'][i];
      const log=make(test);log.hud=false;
      const rev=previewDoc.build(log,30),at=rev.plan.items.at(-1).hit+[3,6,4,3,5,4][i];
      for(let n=0;n<3;n++)render(g,previewDoc,rev,at);
      const x=36+i%2*792,y=88+Math.floor(i/2)*490;
      out.save();out.beginPath();out.roundRect(x,y,768,432,12);out.clip();
      out.drawImage(g.canvas,x,y,768,432);out.restore();
      out.fillStyle='#e4f1f4';out.font='600 22px "Microsoft YaHei"';
      out.fillText(shots[i],x+2,y+465);
      out.textAlign='right';out.fillStyle='#9ebcca';out.font='20px "Microsoft YaHei"';
      const name=MW.BattleScenery.resolve(log.appearance)?.name||'月夜';
      out.fillText(name+'    /    '+log.skills[0].name,x+766,y+465);out.textAlign='left';
    }
    return out.canvas.toDataURL('image/webp',.92).split(',')[1];
  }
  window.DrawChecks={cases,texture,comparePreview,invalidation,samples,movieHashes,measure,sheet};
})();
