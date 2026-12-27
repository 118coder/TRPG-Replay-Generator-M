/* 战斗日志的画笔。无播放计数器、无网络图片：随时跳帧、倒回和离线出片使用同一帧。 */
(function(MW){
  'use strict';
  const cache=new WeakMap(), {clamp}=MW;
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
      if(!skill)progress=(time-entry.start)/Math.max(1,entry.end-1-entry.start);
      else progress=time<entry.hit?0.48*(time-entry.start)/Math.max(1,entry.hit-entry.start):0.48+0.52*(time-entry.hit)/Math.max(1,entry.end-1-entry.hit);
    }
    progress=clamp(progress,0,1);
    const scene=MW.Rules.call('battle.frame',{tiles:entry?.tiles||plan.tiles,active_ids:plan.active,view,
      actor:entry?.actor??plan.active[0],target:entry?.target??plan.active[1],shot:move?.shot||'wide',progress,
      kind:move?.kind||'attack',path:move?.path||[],staged:log.version>=2&&(!move?.legacy||!!skill?.castFrames?.length||!!skill?.flightFrames?.length),
      cast:skill?.castFrames?.length||0,flight:skill?.flightFrames?.length||0,frames:skill?.frames?.length||0});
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
  function scenery(g,grid){
    const sky=g.createLinearGradient(0,0,0,1080);sky.addColorStop(0,'#08142a');sky.addColorStop(0.48,'#27546a');sky.addColorStop(1,'#07121d');g.fillStyle=sky;g.fillRect(0,0,1920,1080);
    const light=g.createRadialGradient(1390,220,28,1390,220,390);light.addColorStop(0,'#b4f7f433');light.addColorStop(1,'#7abade00');g.fillStyle=light;g.fillRect(980,0,840,650);
    ellipse(g,1390,220,64,64,'#d8f6ef');
    for(let i=0;i<120;i++){g.fillStyle=i%4?'#f0faff73':'#f0faff30';g.fillRect(i*583%1920,i*i*37%352,2+(i%3===0),2);}
    for(let j=0;j<3;j++){
      const ridge=[[0,820]];
      for(let x=-20;x<2000;x+=52)ridge.push([x,315+j*87+Math.sin(x/115+j)*73+Math.cos(x/31+j)*27]);
      ridge.push([2000,820]);polygon(g,ridge,['#183850','#102e43','#0b2237'][j]);
    }
    // Raised front and side faces share the projected board vertices.
    g.lineWidth=2;
    const rim=[...grid.map(row=>row[0]),...grid.at(-1).slice(1),...grid.slice(0,-1).reverse().map(row=>row.at(-1))];
    for(let i=1;i<rim.length;i++){
      const a=rim[i-1],b=rim[i];polygon(g,[a,b,[b[0],b[1]+38],[a[0],a[1]+38]],'#071a2b','#24485c');
    }
    for(let z=0;z<grid.length-1;z++)for(let x=0;x<grid[z].length-1;x++){
      const a=grid[z],b=grid[z+1];
      polygon(g,[a[x],a[x+1],b[x+1],b[x]],(x+z)%2?'#19364b':'#203e53','#456278');
    }
    g.lineWidth=3;polygon(g,[grid[0][0],grid[0].at(-1),grid.at(-1).at(-1),grid.at(-1)[0]],null,'#88c1c3');
  }
  function image(src,missing,label){
    const rec=MW.Stage.compositeTools.getImage(src);
    if(!rec||rec.error)missing.add(label);
    return rec?.ready?rec.img:null;
  }
  function standee(g,log,scene,m,missing){
    const {index:i,x,y,height:h}=m,a=log.cast[i],ink=color(i),hp=scene.hp[i];
    const active=(scene.director?.actor??scene.entry?.actor)===i,hit=scene.entry?.target===i?scene.kick:0;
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
    if(img){
      const scale=Math.min(312/img.naturalHeight,306/img.naturalWidth),w=img.naturalWidth*scale,ih=img.naturalHeight*scale;
      g.drawImage(img,-w/2,-ih-10,w,ih);
      if(hit&&scene.move.amount>0){g.globalCompositeOperation='lighter';g.globalAlpha=hit*0.68;g.drawImage(img,-w/2,-ih-10,w,ih);}
    }else{polygon(g,[[-58,-12],[0,-216],[58,-12]],ink);label(g,a.name,0,-75,24,'#081b29','center',75);}
    g.restore();
    if(log.hud!==false){
      box(g,-113,21,226,58,8,'#061325ed');label(g,a.name,-99,43,22,'#f1fbff','left',121);
      label(g,String(hp),99,43,21,ink,'right',74);box(g,-98,63,196,6,3,'#385066');
      if(hp>0)box(g,-98,63,196*hp/a.hp,6,3,ink);
    }
    g.restore();
  }
  function skillFrame(g,scene,missing){
    const {entry,skill,move,progress}=scene;if(!skill)return;
    if(scene.active&&scene.stage!=='hit'){
      const from=scene.figures.find(m=>m.index===entry.actor),end=scene.figures.find(m=>m.index===entry.target);
      const flying=scene.stage==='flight',u=flying?scene.phase:0;
      const list=flying?skill.flightFrames:skill.castFrames;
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
    if(scene.active){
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
    if(progress>=0.48&&progress<0.96){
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
  function overview(g,log,guide,view,missing){
    const {tiles,active,actor,target,hp,path}=guide;
    const scene=MW.Rules.call('battle.frame',{tiles,active_ids:active,actor:Math.max(0,actor),target:Math.max(0,target),
      view:view||log.view,shot:'wide',progress:0,frames:0,staged:true,kind:'walk'});
    scene.hp=hp;scene.director=guide;g.save();scenery(g,scene.grid);
    function square([x,z],fill,edge){
      const row=scene.grid[z+2],next=scene.grid[z+3],i=x+3,points=[row[i],row[i+1],next[i+1],next[i]];
      g.lineWidth=5;polygon(g,points,fill,edge);
      return [0,1].map(axis=>points.reduce((n,p)=>n+p[axis],0)/4);
    }
    if(actor>=0)square(tiles[actor],'#62dcd94d','#78eeea');
    for(const [i,p] of path.entries()){
      const [x,y]=square(p,'#6accc969','#8cf6ee');ellipse(g,x,y,23,23,'#102735');label(g,String(i+1),x,y,29,'#e4ffff','center');
    }
    if(target>=0&&actor!==target)square(tiles[target],'#f6b8686b','#ffc87c');
    for(const m of scene.figures)standee(g,log,scene,m,missing);
    g.restore();
  }
  function draw(g,layer,t,fps,missing,view){
    const log=layer.extra.battleLog,plan=compile(log,fps);
    const frame=(t-layer.a)*Math.max(0,plan.total-1)/Math.max(1,layer.b-layer.a-1);
    const scene=sample(log,fps,frame,view);g.save();
    scenery(g,scene.grid);
    for(const m of scene.figures)standee(g,log,scene,m,missing);
    skillFrame(g,scene,missing);
    if(scene.move?.kind==='say')dialogue(g,log,scene);
    if(scene.entry&&log.hud!==false){
      const {entry,move,index}=scene;
      const target=entry.actor===entry.target?'':` → ${log.cast[entry.target].name}`;
      box(g,108,84,590,94,12,'#061426e6');box(g,108,84,7,94,3,color(entry.actor));
      label(g,`第 ${entry.round} 回合    /    行动 ${index+1}`,137,111,21,color(entry.actor));
      label(g,`${log.cast[entry.actor].name}   ·   ${title(log,entry,move)}${target}`,137,149,29,'#f3f9ff','left',528);
    }
    g.restore();return scene;
  }
  MW.BattleScene={compile,sample,draw,overview,title,gestures};
})(window.MW);
