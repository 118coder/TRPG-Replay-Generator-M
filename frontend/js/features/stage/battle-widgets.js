/* Stateless screen-space overlays. The renderer reads the same replay in the
   editor, a seeked frame, and offline export. No queue or HP of its own. */
(function(MW){
  'use strict';
  const A=MW.BattleAppearance,{clamp}=MW,tools=MW.Stage.compositeTools;
  const specs={
    round:  {name:'回合数',x:72,y:52,w:306,h:84,help:'替换原回合提示。回合由剧本或「结束本回合」决定。'},
    order:  {name:'行动槽',x:734,y:52,w:620,h:84,help:'按剧本显示当前和后两步的角色，底线表示本步进度。'},
    unit:   {name:'当前单位与状态',x:72,y:202,w:470,h:80,help:'显示行动角色和此刻的 HP，命中时自动更新。'},
    teams:  {name:'敌我阵营',x:1444,y:52,w:404,h:84,help:'分别显示双方剩余人数 / 上场人数。在角色卡里设置阵营。'},
    command:{name:'指令栏',x:1268,y:202,w:580,h:80,help:'标出当前的移动、对白、攻击或互动，不替角色出招。'}
  };
  const fonts={sans:['思源黑体','"Source Han Sans CN","Microsoft YaHei",sans-serif'],yahei:['微软雅黑','"Microsoft YaHei",sans-serif'],serif:['宋体','SimSun,"Songti SC",serif'],kai:['楷体','KaiTi,"Kaiti SC",serif'],mono:['等宽','Consolas,"Microsoft YaHei",monospace']};
  const keys=Object.keys(specs);
  const team=a=>a.team==='enemy'||a.team!=='ally'&&a.id%2===0?'enemy':'ally';
  const bounded=(n,max,d)=>Number.isFinite(n)?clamp(Math.round(n),0,max):d;
  function setting(log,key){
    const style=log.appearance,v=style?.widgets?.[key]||{},d=specs[key];
    return {...d,enabled:v.enabled===true&&(key!=='round'||style.round!==false),
      x:bounded(v.x,1920-d.w,d.x),y:bounded(v.y,1080-d.h,d.y),
      background:typeof v.background==='string'?v.background:'',font:Object.hasOwn(fonts,v.font)?v.font:'sans',
      size:Math.max(18,bounded(v.size,48,32)),color:/^#[\da-f]{6}$/i.test(v.color)?v.color:'#f5fbff'};
  }
  const active=style=>keys.some(k=>style?.widgets?.[k]?.enabled===true&&(k!=='round'||style.round!==false));
  function art(g,v,missing){
    if(!v.background)return false;
    const key=A.backgroundKey(v);
    if(A.builtin(key)){
      g.save();g.scale(v.w/1920,v.h/1080);tools.paintBg(g,key,0,tools.look(),null);g.restore();return true;
    }
    const rec=A.localPath(key)&&tools.getImage(key);
    if(!rec||rec.error){missing.add(`${v.name}「${v.background}」`);return false;}
    if(!rec.ready)return false;
    g.drawImage(rec.img,0,0,v.w,v.h);return true;
  }
  function draw(g,log,scene,missing){
    if(!active(log.appearance))return;
    const {entry,move,hp,index,progress}=scene;
    const actor=move?.kind==='rotate'?null:entry?log.cast[entry.actor]:log.cast.find(a=>log.lineup.includes(a.id));
    const accent=actor&&team(actor)==='enemy'?'#ffc384':'#72e3de';
    for(const key of keys){
      const v=setting(log,key);if(!v.enabled)continue;
      const {w,h}=v;g.save();g.translate(v.x,v.y);
      g.beginPath();g.rect(0,0,w,h);g.clip();
      if(!art(g,v,missing)){
        g.fillStyle='#08192deb';g.beginPath();g.roundRect(0,0,w,h,12);g.fill();
        g.fillStyle=accent;g.fillRect(0,14,6,h-28);
      }
      g.font=`600 ${v.size}px ${fonts[v.font][1]}`;g.textAlign='center';g.textBaseline='middle';
      g.shadowColor='#091321a8';g.shadowBlur=3;
      function label(text,x=w/2,width=w-36,selected=true){
        g.fillStyle=v.color;g.save();if(!selected)g.globalAlpha*=0.66;
        g.fillText(text,x,h/2,width);g.restore();
      }
      if(key==='round')label(`第 ${entry?.round||1} 回合`);
      if(key==='order'){
        const queued=log.moves.slice(Math.max(0,index),Math.max(0,index)+3);
        if(!queued.length)label('等待行动');
        queued.forEach((m,i)=>label(`${i?'›':'▶'} ${m.kind==='rotate'?'转动地图':log.cast.find(a=>a.id===m.actor)?.name||''}`,(i+0.5)*w/3,w/3-20,!i));
        if(queued.length){g.fillStyle=accent;g.fillRect(12,h-7,(w-24)*clamp(progress||0,0,1),4);}
      }
      if(key==='unit')label(move?.kind==='rotate'?`地图旋转 ${move.degrees}°`:actor?`${actor.name}   HP ${hp[log.cast.indexOf(actor)]} / ${actor.hp}`:'等待上场');
      if(key==='teams'){
        const sides=[[0,0],[0,0]];
        log.cast.forEach((a,i)=>{
          if(scene.activeIds?!scene.activeIds.includes(i):!log.lineup.includes(a.id))return;
          const side=sides[team(a)==='enemy'?1:0];if(hp[i]>0)side[0]++;side[1]++;
        });
        label(`我方 ${sides[0].join('/')}   ·   敌方 ${sides[1].join('/')}`);
      }
      if(key==='command'){
        const now=move?(move.kind||'attack'):'';
        ['walk','say','attack','interact'].forEach((kind,i)=>{
          const x=(i+0.5)*w/4,on=now===kind;
          label(['移动','对白','攻击','互动'][i],x,w/4-18,on);
          if(on){g.fillStyle=accent;g.fillRect(x-38,h-9,76,4);}
        });
      }
      g.restore();
    }
  }
  MW.BattleWidgets={keys,specs,fonts,team,setting,active,draw};
})(window.MW);
