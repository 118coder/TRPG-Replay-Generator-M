/* 战斗日志的画笔。无播放计数器、无网络图片：随时跳帧、倒回和离线出片使用同一帧。 */
(function(MW){
  'use strict';
  const cache=new WeakMap(), {clamp,BattleAppearance:A,BattleWidgets:W,BattleFX:FX}=MW;
  const colors=['#64e3dc','#ffb66a','#c4a1ff','#97ccff','#ff8caa'];
  const color=i=>colors[i%colors.length];
  const font='"Source Han Sans CN","Microsoft YaHei",sans-serif';
  // Logs are immutable snapshots; editing creates a new one. Don't send the full log to WASM every frame.
  function compile(log,fps){
    let hit=cache.get(log);
    if(!hit||hit.fps!==fps){
      hit={...MW.Rules.call('battle.plan',{log,fps}),fps};
      cache.set(log,hit);
    }
    return hit;
  }
  const gestures={nod:'点头',bow:'鞠躬',cheer:'欢呼'};
  function title(log,entry,move){
    switch(move.kind){
      case 'rotate':return `地图${move.degrees<0?'逆时针':'顺时针'} ${Math.abs(move.degrees)}°`;
      case 'say':return '对白';
      case 'walk':return `移动 ${move.path.length} 格`;
      case 'interact':return gestures[move.gesture];
      default:return log.skills[entry.skill].name;
    }
  }
  function sample(log,fps,frame,view=log.view){
    const plan=compile(log,fps);
    const time=clamp(frame,0,Math.max(0,plan.total-1));
    const index=plan.items.findIndex(m=>time<m.end),entry=plan.items[index],move=log.moves[index];
    const skill=entry?.skill!=null?log.skills[entry.skill]:null;
    let progress=0;
    if(entry){
      // Match the integer contact frame used by HP, even at low or fractional fps.
      if(move.kind==='rotate'&&entry.end-entry.start===1)progress=1;
      else if(!skill)progress=(time-entry.start)/Math.max(1,entry.end-1-entry.start);
      else progress=time<entry.hit?0.48*(time-entry.start)/Math.max(1,entry.hit-entry.start):0.48+0.52*(time-entry.hit)/Math.max(1,entry.end-1-entry.hit);
    }
    progress=clamp(progress,0,1);
    // A preset has three continuous phases, even without imported frame strips.
    // The nonzero phase counts also tell the shared camera to keep a ranged caster in place.
    const preset=FX?.enabled(skill);
    const scene=MW.Rules.battleFrame({map:log.map,tiles:entry?.tiles||plan.tiles,active_ids:plan.active,view,
      turntable:plan.turntable,turn:entry?.turn??plan.turn??0,degrees:entry?.degrees||0,facing:plan.facing,
      actor:entry?.actor??plan.active[0],target:entry?.target??plan.active[1],shot:move?.shot||'wide',progress,
      kind:move?.kind||'attack',path:move?.path||[],staged:!!preset||log.version>=2&&(!move?.legacy||!!skill?.castFrames?.length||!!skill?.flightFrames?.length),
      cast:skill?.castFrames?.length||(preset?12:0),flight:skill?.flightFrames?.length||(preset?18:0),frames:skill?.frames?.length||(preset?24:0)});
    return {...scene,entry,move,skill,index,progress,hp:entry?(time<entry.hit?entry.before:entry.after):plan.hp};
  }
  function polygon(g,points,fill,edge){
    g.beginPath();for(const [x,y] of points)g.lineTo(x,y);g.closePath();
    if(fill){g.fillStyle=fill;g.fill();}if(edge){g.strokeStyle=edge;g.stroke();}
  }
  function box(g,x,y,w,h,r,fill){g.fillStyle=fill;g.beginPath();g.roundRect(x,y,w,h,r);g.fill();}
  function label(g,s,x,y,size,fill,align='left',width=500){
    g.fillStyle=fill;g.font=`600 ${size}px ${font}`;g.textAlign=align;g.textBaseline='middle';g.fillText(s,x,y,width);
  }
  function ellipse(g,x,y,w,h,fill,edge){
    g.beginPath();g.ellipse(x,y,w,h,0,0,Math.PI*2);
    if(fill){g.fillStyle=fill;g.fill();}if(edge){g.strokeStyle=edge;g.stroke();}
  }
  // The texture sits on the board, not on the screen. Use the same projected
  // vertices for the image, the grid lines and the preview route. Crop once
  // per surface instead of rescaling the original bitmap for every triangle.
  const surfaces=new WeakMap();
  function surface(img,map){
    const key=[map.cols,map.rows,map.width,map.height,map.dx,map.dy,img.naturalWidth,img.naturalHeight].join();
    const src=img.currentSrc||img.src,prior=surfaces.get(img);
    if(prior?.key===key&&prior.src===src)return prior;
    const tile=document.createElement('canvas'),cols=map.cols??7,rows=map.rows??5;
    const unit=Math.floor(1800/Math.max(cols,rows));tile.width=unit*cols;tile.height=unit*rows;
    const ctx=tile.getContext('2d'),w=tile.width*(map.width??100)/100,h=tile.height*(map.height??100)/100;
    ctx.fillStyle='#19364b';ctx.fillRect(0,0,tile.width,tile.height);
    ctx.drawImage(img,(tile.width-w)/2+tile.width*(map.dx||0)/100,(tile.height-h)/2+tile.height*(map.dy||0)/100,w,h);
    function clip(d){
      const p=new Path2D(),pad=Math.sign(d)*1.4;
      p.moveTo(-pad,-pad);p.lineTo(d+pad*2,-pad);p.lineTo(-pad,d+pad*2);p.closePath();return p;
    }
    const result={key,src,tile,upper:clip(unit),lower:clip(-unit)};
    surfaces.set(img,result);return result;
  }
  function terrain(g,grid,{tile,upper,lower},bounds){
    const size=tile.width/(grid[0].length-1);
    // Both triangles are expressed in local pixel coordinates. A tiny overlap
    // prevents hairline cracks along anti-aliased diagonal clips.
    function outside(a,b,c,lo,hi){
      if(a>=lo&&a<=hi)return false;
      const min=Math.min(a,b,c),max=Math.max(a,b,c);
      // The expanded clip can extend by 2 * 1.4 texels on either axis.
      const extra=3*(max-min)/size;
      return max+extra<lo||min-extra>hi;
    }
    function triangle(a,b,c,x,y,d){
      if(bounds&&(outside(a[0],b[0],c[0],bounds.x0,bounds.x1)||outside(a[1],b[1],c[1],bounds.y0,bounds.y1)))return;
      g.save();g.transform((b[0]-a[0])/d,(b[1]-a[1])/d,(c[0]-a[0])/d,(c[1]-a[1])/d,a[0],a[1]);
      g.clip(d>0?upper:lower);
      const left=Math.max(0,x+Math.min(0,d)-3),top=Math.max(0,y+Math.min(0,d)-3);
      const w=Math.min(tile.width-left,size+6),h=Math.min(tile.height-top,size+6);
      g.drawImage(tile,left,top,w,h,left-x,top-y,w,h);g.restore();
    }
    for(let j=0;j<grid.length-1;j++)for(let i=0;i<grid[j].length-1;i++){
      const a=grid[j],b=grid[j+1];
      triangle(a[i],a[i+1],b[i],i*size,j*size,size);
      triangle(b[i+1],b[i],a[i+1],(i+1)*size,(j+1)*size,-size);
    }
  }
  function skyWash(g){
    const sky=g.createLinearGradient(0,0,0,1080);sky.addColorStop(0,'#08142a');sky.addColorStop(0.48,'#27546a');sky.addColorStop(1,'#07121d');g.fillStyle=sky;g.fillRect(0,0,1920,1080);
  }
  function moonlight(g){
    skyWash(g);
    const light=g.createRadialGradient(1390,220,28,1390,220,390);light.addColorStop(0,'#b4f7f433');light.addColorStop(1,'#7abade00');g.fillStyle=light;g.fillRect(980,0,840,650);
    ellipse(g,1390,220,64,64,'#d8f6ef');
    for(let i=0;i<120;i++){g.fillStyle=i%4?'#f0faff73':'#f0faff30';g.fillRect(i*583%1920,i*i*37%352,2+(i%3===0),2);}
    for(let j=0;j<3;j++){
      const ridge=[[0,820]];
      for(let x=-20;x<2000;x+=52)ridge.push([x,315+j*87+Math.sin(x/115+j)*73+Math.cos(x/31+j)*27]);
      ridge.push([2000,820]);polygon(g,ridge,['#183850','#102e43','#0b2237'][j]);
    }
  }
  // Keep at most one full-resolution background. Wait for the same projection
  // twice, so travelling shots render directly without allocating a frame buffer.
  let previous,plate,format;
  function backgroundBuffer(w,h,attr){
    const next=[attr.willReadFrequently,attr.alpha,attr.colorSpace,attr.colorType].join();
    if(!plate||format!==next){
      const canvas=document.createElement('canvas');canvas.width=w;canvas.height=h;
      plate=canvas.getContext('2d',attr);format=next;
      canvas.addEventListener('contextlost',()=>{previous=null;});
    }
    if(!plate||plate.isContextLost?.())return null;
    if(plate.canvas.width!==w)plate.canvas.width=w;
    if(plate.canvas.height!==h)plate.canvas.height=h;
    return plate;
  }
  function scenery(g,grid,log,missing,src=log.backdrop){
    const {map,appearance}=log,theme=MW.BattleScenery?.resolve(appearance);
    // Always request the asset, even on a hit. The offline player records its
    // dependencies per frame, and decoding can finish between two identical poses.
    const img=map?.src&&image(map.src,missing,'战斗地图'),texture=img&&surface(img,map);
    // Plain boards cost less to draw directly than to copy as a full bitmap.
    if(!texture){
      previous=null;return paintScenery(g,grid,log,missing,src,theme,null,null);
    }
    const {width:w,height:h}=g.canvas,m=g.getTransform();
    const regular=g.globalAlpha===1&&g.globalCompositeOperation==='source-over'&&
      (!g.filter||g.filter==='none')&&g.shadowColor==='rgba(0, 0, 0, 0)'&&m.a>0&&m.d>0&&!m.b&&!m.c;
    const bounds=regular&&{x0:(-2-m.e)/m.a,y0:(-2-m.f)/m.d,x1:(w+2-m.e)/m.a,y1:(h+2-m.f)/m.d};
    const direct=ctx=>paintScenery(ctx,grid,log,missing,src,theme,texture,bounds);
    // Hand-edited transforms, blending and external skies can have dependencies
    // beyond the projection. Keep them on the original drawing path.
    const external=!theme&&(appearance?.local||appearance?.background);
    if(!regular||m.e||m.f||w>1920||h>1080||!w||!h||Math.abs(w-m.a*1920)>.001||Math.abs(h-m.d*1080)>.001||
       external||g.getLineDash().length){
      previous=null;return direct(g);
    }
    const attr=g.getContextAttributes?.()||{};
    const key=[grid,theme,texture,map.lines,w,h,m.a,m.d,g.imageSmoothingEnabled,g.imageSmoothingQuality,
      g.lineJoin,g.lineCap,g.miterLimit,attr.willReadFrequently,attr.alpha,attr.colorSpace,attr.colorType];
    if(!previous||!key.every((v,i)=>v===previous.key[i])){
      previous={key,ready:false};return direct(g);
    }
    if(!previous.ready||plate.isContextLost?.()){
      const bg=backgroundBuffer(w,h,attr);
      if(!bg)return direct(g);
      bg.setTransform(m);
      bg.imageSmoothingEnabled=g.imageSmoothingEnabled;bg.imageSmoothingQuality=g.imageSmoothingQuality;
      bg.lineJoin=g.lineJoin;bg.lineCap=g.lineCap;bg.miterLimit=g.miterLimit;
      direct(bg);previous.ready=true;
    }
    // Chromium carries gradient dithering into the blurred damage number.
    // Keep its original sky wash on the destination, including on a cache hit.
    if(!theme)skyWash(g);
    g.save();g.resetTransform();g.drawImage(plate.canvas,0,0);g.restore();
    g.lineWidth=3;
  }
  function paintScenery(g,grid,log,missing,src,theme,texture,bounds){
    const {map}=log;
    if(theme)MW.BattleScenery.paint(g,theme);
    else if(!A.background(g,log.appearance,src,missing))moonlight(g);
    // All four sides can face the camera during a turn.
    g.lineWidth=2;
    const rim=[...grid.map(row=>row[0]),...grid.at(-1).slice(1),...grid.slice(0,-1).reverse().map(row=>row.at(-1)),...grid[0].slice(0,-1).reverse()];
    if(theme&&!map?.src)return MW.BattleScenery.board(g,grid,rim,theme,map?.lines??52);
    for(let i=1;i<rim.length;i++){
      const a=rim[i-1],b=rim[i];polygon(g,[a,b,[b[0],b[1]+38],[a[0],a[1]+38]],'#071a2b','#24485c');
    }
    if(texture)terrain(g,grid,texture,bounds);
    if(map){
      if(!texture)polygon(g,rim,'#19364b');
      g.save();g.globalAlpha*=(map.lines??52)/100;g.strokeStyle=texture?'#e2f6ff':'#7297b3';
      // Follow the actual mesh, including the near plane in a first-person shot.
      const line=points=>{g.beginPath();for(const p of points)g.lineTo(...p);g.stroke();};
      for(const row of grid)line(row);
      grid[0].forEach((_,i)=>line(grid.map(row=>row[i])));g.restore();
    }else for(let z=0;z<grid.length-1;z++)for(let x=0;x<grid[z].length-1;x++){
      const a=grid[z],b=grid[z+1];
      polygon(g,[a[x],a[x+1],b[x+1],b[x]],(x+z)%2?'#19364b':'#203e53','#456278');
    }
    g.lineWidth=3;polygon(g,rim,null,'#88c1c3');
  }
  function image(src,missing,label){
    const rec=MW.Stage.compositeTools.getImage(src);
    if(!rec||rec.error)missing.add(label);
    return rec?.ready?rec.img:null;
  }
  function standee(g,log,scene,m,missing,deferHealth=false){
    if(m.hidden)return;
    const {index:i,x,y,height:h}=m,a=log.cast[i],ink=color(i),hp=scene.hp[i];
    const active=scene.move?.kind!=='rotate'&&(scene.director?.actor??scene.entry?.actor)===i,hit=scene.entry?.target===i?scene.kick:0;
    const img=image(a.src,missing,a.name);
    g.save();g.translate(x,y);g.scale(h/300,h/300);
    ellipse(g,0,4,115,24,'#04101cb3');ellipse(g,0,-4,84,21,'#061d2f');
    g.lineWidth=active?6:3;ellipse(g,0,-9,84,21,ink+'33',ink);
    if(active)ellipse(g,0,-9,105+scene.step*12,29+scene.step*3,null,ink+'91');
    g.save();if(!hp)g.globalAlpha=0.5;
    if(scene.move?.kind==='walk'&&active)g.translate(0,-11*Math.abs(Math.sin(Math.PI*scene.move.path.length*scene.progress)));
    if(scene.move?.kind==='interact'&&(active||scene.entry.target===i)){
      const p=clamp((scene.progress-(active?0:0.32))/0.68,0,1),t=Math.sin(p*Math.PI);
      const other=scene.figures.find(f=>f.index===(active?scene.entry.target:scene.entry.actor));
      const direction=other.x>=x?1:-1;
      if(scene.move.gesture==='cheer'){g.translate(0,-62*Math.abs(Math.sin(p*Math.PI*2)));g.rotate(0.1*Math.sin(p*4*Math.PI));}
      else if(scene.move.gesture==='bow'){g.rotate(direction*t*0.36);g.scale(1,1-t*0.12);}
      else {g.scale(1,1-0.13*Math.abs(Math.sin(p*2*Math.PI)));g.rotate(direction*0.055*t);}
    }
    g.rotate((active?-0.05*scene.step:0)+hit*0.045);
    g.scale(m.widthScale??1,1);
    if(img){
      const scale=Math.min(312/img.naturalHeight,306/img.naturalWidth),w=img.naturalWidth*scale,ih=img.naturalHeight*scale;
      g.drawImage(img,-w/2,-ih-10,w,ih);
      if(hit&&scene.move.amount>0){g.globalCompositeOperation='lighter';g.globalAlpha=hit*0.68;g.drawImage(img,-w/2,-ih-10,w,ih);}
    }else{polygon(g,[[-58,-12],[0,-216],[58,-12]],ink);label(g,a.name,0,-75,24,'#081b29','center',75);}
    g.restore();
    if(!deferHealth&&log.hud!==false)health(g,log,scene,m);
    g.restore();
  }
  function health(g,log,scene,m){
    const a=log.cast[m.index];
    if(scene.camera?.close){
      const head=A.barStyle(log,a).position==='head',k=Math.min(1,340/m.height);
      g.translate(0,head?-344*(1-k):0);g.scale(k,k);
    }
    A.health(g,log,a,scene.hp[m.index],color(m.index),box,label);
  }
  function skillFrame(g,scene,missing){
    const {entry,skill,move,progress}=scene;if(!skill)return;
    const preset=FX?.enabled(skill);
    if(scene.active&&scene.stage!=='hit'){
      const from=scene.figures.find(m=>m.index===entry.actor),end=scene.figures.find(m=>m.index===entry.target);
      const flying=scene.stage==='flight',u=flying?scene.phase:0;
      const list=flying?skill.flightFrames:skill.castFrames;
      if(preset&&!list?.length)return;
      const img=image(list[scene.frame],missing,skill.name+(flying?' · 途中':' · 释放')+` 第 ${scene.frame+1} 帧`);
      if(img){
        const h=from.height+(end.height-from.height)*u,k=h*(flying?0.85:1.55)/Math.max(img.naturalWidth,img.naturalHeight);
        const x=from.x+(end.x-from.x)*u,y=from.y+(end.y-from.y)*u-h*0.48;
        g.save();g.translate(x,y);if(flying&&end.x<from.x)g.scale(-1,1);
        g.drawImage(img,-img.naturalWidth*k/2,-img.naturalHeight*k/2,img.naturalWidth*k,img.naturalHeight*k);g.restore();
      }
      return;
    }
    const to=scene.figures.find(x=>x.index===entry.target),px=to.x,py=to.y-to.height*0.48;
    const heal=move.amount<0||skill.style==='heal',ink=heal?'#83f2b1':color(entry.actor);
    g.save();g.translate(px,py);
    if(scene.active&&!preset){
      g.save();const f=move.kind==='attack'&&!move.legacy?0.22+0.78*scene.phase:Math.round(scene.phase*17)/17;
      if(skill.style==='frames'){
        const img=image(skill.frames[scene.frame],missing,skill.name+' · 第 '+(scene.frame+1)+' 帧');
        if(img){const k=to.height*1.7/Math.max(img.naturalWidth,img.naturalHeight),w=img.naturalWidth*k,h=img.naturalHeight*k;g.drawImage(img,-w/2,-h/2,w,h);}
      }else{
        g.globalCompositeOperation='lighter';g.globalAlpha=Math.sin(Math.PI*f);g.strokeStyle=ink;g.lineCap='round';
        if(skill.style==='slash'){
          g.rotate(-0.68);for(let i=0;i<3;i++){g.lineWidth=15-i*4;g.beginPath();g.moveTo(-250+f*170,45-i*36);g.lineTo(-220+Math.min(1,f*2.5)*495,8-i*28);g.stroke();}
        }else{
          g.lineWidth=13*(1-f)+1;ellipse(g,0,0,24+204*f,24+204*f,null,ink);
          for(let i=0;i<12;i++){
            const a=i*Math.PI/6+f*0.4,x=Math.sin(a)*(120+130*f),y=Math.cos(a)*(120+130*f);
            if(heal){g.fillStyle=ink;g.fillRect(x-4,y-14,8,28);g.fillRect(x-14,y-4,28,8);}
            else polygon(g,[[x*0.72,y*0.72],[x-6,y],[x*1.25,y*1.25],[x+6,y]],ink);
          }
        }
      }
      g.restore();
    }
    if(progress>=0.48&&progress<0.96&&(!preset||move.amount!==0)){
      g.globalAlpha=clamp((0.96-progress)*8,0,1);
      g.shadowColor='#071221';g.shadowBlur=8;
      const result=move.amount===0?'0':(move.amount<0?'+':'−')+Math.abs(move.amount);
      label(g,result,0,Math.max(110-py,-to.height*0.67-100*(progress-0.48)),Math.round(63+scene.kick*20),move.amount<0?'#94ffbd':'#fff1bd','center');
    }
    g.restore();
  }
  function dialogue(g,log,scene){
    // Dialogue is part of the take, not the optional combat HUD.
    const {entry,move}=scene,lines=[];let line='';g.font=`600 38px ${font}`;
    for(const char of move.text){
      if(line&&g.measureText(line+char).width>1410){lines.push(line);line='';}
      line+=char;
    }
    lines.push(line);
    const y=910-51*lines.length;
    box(g,202,y,1516,92+51*lines.length,20,'#051422ed');box(g,202,y+23,7,44,3,color(entry.actor));
    label(g,log.cast[entry.actor].name,252,y+43,30,color(entry.actor),'left',1390);
    lines.forEach((text,i)=>label(g,text,252,y+95+51*i,38,'#ffffff','left',1410));
  }
  // Editor-only staging. Never paint tentative paths or benched actors into exports.
  function overview(g,log,guide,view,missing,src,frame=36){
    const {tiles,active,actor,target,hp,path,progress=1,turn=0,degrees=0,shot='wide'}=guide;
    const kind=degrees?'rotate':path.length?'walk':'say';
    const scene=MW.Rules.battleFrame({map:log.map,tiles,active_ids:active,actor:Math.max(0,actor),
      target:target<0?Math.max(0,actor):target,view:view||log.view,shot,path,progress,frames:0,staged:true,kind,
      turntable:log.moves.some(m=>m.kind==='rotate'),turn,degrees,facing:log.cast.map(a=>a.faceCamera!==false)});
    scene.move={kind,path};scene.progress=progress;
    scene.hp=hp;scene.director=guide;g.save();scenery(g,scene.grid,log,missing,src);
    MW.BattleScenery?.atmosphere(g,log.appearance,frame);
    function square([x,z],fill,edge){
      const row=scene.grid[z+2],next=scene.grid[z+3],i=x+3,points=[row[i],row[i+1],next[i+1],next[i]];
      g.lineWidth=5;polygon(g,points,fill,edge);
      return [0,1].map(axis=>points.reduce((n,p)=>n+p[axis],0)/4);
    }
    // Route labels belong on the planning grid, not in the eye or behind it.
    if(!scene.camera?.close){
      if(actor>=0)square(tiles[actor],'#62dcd94d','#78eeea');
      // Revisited tiles get the latest number only. On a dense grid use dots
      // between milestones; the top view keeps every number and the full trail.
      const dense=scene.grid.length>11||scene.grid[0].length>15;
      const visits=new Map(path.map((p,i)=>[p.join(),{p,n:i+1}]));
      for(const {p,n} of visits.values()){
        const [x,y]=square(p,'#6accc969','#8cf6ee');
        const number=!dense||n===1||n===path.length||n%5===0,r=dense?(number?16:6):23;
        ellipse(g,x,y,r,r,'#102735');
        if(number)label(g,String(n),x,y,dense?20:29,'#e4ffff','center');
      }
      if(target>=0&&actor!==target)square(tiles[target],'#f6b8686b','#ffc87c');
    }
    for(const m of scene.figures)standee(g,log,scene,m,missing);
    g.restore();
  }
  const matchKeys=(l,keys)=>!!keys&&l.keys.length===keys.length&&l.keys.every((k,i)=>{
    const [t,x,y,s,r]=keys[i];return k.t===t&&k.x===x&&k.y===y&&k.s===s&&k.r===r&&k.o===100&&k.e==='平滑'&&!Object.keys(k.v||{}).length&&!k.extraTail&&!k.extraValues;
  });
  const sameCamera=(l,plan,legacy=false)=>matchKeys(l,plan.camera)||(legacy&&matchKeys(l,plan.legacyCamera));
  const layerFrame=(layer,plan,t)=>(t-layer.a)*Math.max(0,plan.total-1)/Math.max(1,layer.b-layer.a-1);
  function draw(g,layer,t,fps,missing,view){
    const log=layer.extra.battleLog,plan=compile(log,fps);
    const frame=layerFrame(layer,plan,t);
    const scene=sample(log,fps,frame,view);g.save();
    // An old unedited composition may still carry a second automatic push.
    // Cancel it only on the affected walks; never override a custom transform.
    const canCompensate=layer.a===0&&layer.b===plan.total&&layer.keys?.length&&
      !layer.flip&&!layer.flipY&&!layer.extra?.anchor&&!MW.Features.Scene.PropTracks.hasAny(layer);
    const oldPush=canCompensate&&scene.move?.kind==='walk'&&matchKeys(layer,plan.legacyCamera);
    function undoPose(){
      const pose=MW.SceneEngine.pose(layer,t);
      g.translate(960,540);g.scale(100/pose.s,100/pose.s);g.translate(-pose.x,-pose.y);
    }
    if(oldPush)undoPose();
    scenery(g,scene.grid,log,missing,layer.src);
    MW.BattleScenery?.atmosphere(g,log.appearance,frame*30/Math.max(1,fps));
    const preset=FX?.enabled(scene.skill);
    if(preset)FX.draw(g,scene,false);
    for(const m of scene.figures)standee(g,log,scene,m,missing,preset);
    if(preset){
      FX.draw(g,scene,true);
      if(log.hud!==false)for(const m of scene.figures)if(!m.hidden){
        g.save();g.translate(m.x,m.y);g.scale(m.height/300,m.height/300);health(g,log,scene,m);g.restore();
      }
    }
    skillFrame(g,scene,missing);
    // Imported dialogue art often fills the entire screen. Keep its media
    // coordinates during automatic pushes, but respect hand-edited transforms.
    const style=log.appearance;
    if(!oldPush&&canCompensate&&(style?.bubble||style?.roundBubble||W.active(style))&&sameCamera(layer,plan,true))undoPose();
    overlay(g,log,scene,missing,Math.floor(frame));
    g.restore();return scene;
  }
  function overlay(g,log,scene,missing,frame=0){
    const {entry,move,index}=scene,style=log.appearance||{};
    W.draw(g,log,scene,missing);
    if(!entry)return;
    const name=move.kind==='rotate'?'':log.cast[entry.actor].name;
    if(move.kind==='say'&&style.dialogue!==false&&!A.bubble(g,style.bubble,name,move.text,scene.hp[entry.actor],frame,missing))dialogue(g,log,scene);
    if(!(style.round??log.hud??true)||style.widgets?.round?.enabled===true)return;
    const target=entry.actor===entry.target?'':` → ${log.cast[entry.target].name}`;
    const heading=`第 ${entry.round} 回合    /    行动 ${index+1}`,line=move.kind==='rotate'?title(log,entry,move):`${name}   ·   ${title(log,entry,move)}${target}`;
    if(A.bubble(g,style.roundBubble,heading,line,null,frame,missing))return;
    const ink=move.kind==='rotate'?'#a7d8ff':color(entry.actor);
    box(g,108,84,590,94,12,'#061426e6');box(g,108,84,7,94,3,ink);
    label(g,heading,137,111,21,ink);label(g,line,137,149,29,'#f3f9ff','left',528);
  }
  MW.BattleScene={compile,sample,layerFrame,draw,overview,overlay,title,gestures,sameCamera,color};
})(window.MW);
