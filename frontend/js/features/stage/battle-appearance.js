/* 战斗外观。排演、演出台与离线出片都读当前工程的媒体定义，不复制气泡图片或字体。 */
(function(MW){
  'use strict';
  const {clamp}=MW,tools=MW.Stage.compositeTools;
  const number=(v,min,max,fallback)=>Number.isFinite(v)?clamp(v,min,max):fallback;
  const hex=(v,d)=>typeof v==='string'&&/^#[\da-f]{6}$/i.test(v)?v:d;
  const localPath=v=>typeof v==='string'&&v.length>0&&!/^(?:https?:|data:|blob:|file:|[\\/]{2})/i.test(v.trim());
  const kinds=['Bubble','Balloon','DynamicBubble'];
  let source,size,assets;
  // Geometry, image records and spans have different lifetimes. Only cache the
  // Rust media lookup; resample the actual image each frame for readyFrame().
  const geometries=new Map();
  function library(){
    const {media='',config={}}=MW.S.doc||{},key=`${config.width}/${config.height}`;
    if(source!==media||size!==key||!assets){
      const rows=MW.MediaCodec.parseMediaText(media);
      const bubbles=rows.filter(m=>kinds.includes(m.type));
      // A turn has one line, not a scrolling conversation. The kernel resolves
      // window:key to the corresponding bubble and the window's content origin.
      for(const {type,name,args} of rows){
        if(type!=='ChatWindow'||!Array.isArray(args.sub_key))continue;
        args.sub_key.forEach((key,i)=>{
          if(key&&args.sub_Bubble?.[i])bubbles.push({name:`${name}:${key}`,type:'ChatWindow'});
        });
      }
      assets={bubbles,backgrounds:rows.filter(m=>m.type==='Background')};
      source=media;size=key;geometries.clear();
    }
    return assets;
  }
  function geometry(name){
    const list=library();
    if(!geometries.has(name)){
      const {width,height}=MW.S.doc.config||{};
      const exists=list.bubbles.some(m=>m.name===name);
      const geom=exists&&MW.Rules.call('bubbleGeometry',{media:source,name,config:{width,height}});
      if(geometries.size>=32)geometries.clear();
      geometries.set(name,geom);
    }
    return geometries.get(name);
  }
  function bubble(g,name,header,text,hp,t,missing){
    if(!name)return false;
    const geom=geometry(name),image=geom?.image;
    const rec=image&&localPath(image)&&tools.getImage(image);
    if(!geom||image&&(!rec||rec.error)){
      missing.add(`气泡「${name}」`);return false;
    }
    if(image&&!rec.ready)return false;
    if(hp==null&&!geom.headers?.length&&!geom.namePlate)text=header+'　'+text;
    const headers=(geom.headers||[]).map((h,i)=>{
      const health=hp!=null&&/^(hp|生命值|血量)$/i.test(h.target);
      const showName=!i||/^(name|姓名|名字)$/i.test(h.target);
      return {...h,text:health?String(hp):showName?header:''};
    });
    const seg={line:-1,start:0,end:t+1,scene:{}};
    const data={...geom,header,headers,text,color:geom.fill,spans:MW.parseRich(text,geom.glyphs),effectFrames:0};
    // Measure like a fixed overlay: the media's pos is deliberate, not a cue
    // for collision avoidance. Draw as a single line, without placement fades.
    const [b]=MW.FrameLayout.bubbles(seg,[{...data,persistent:true}],[],[],true);
    b.persistent=false;
    g.save();g.textAlign='left';tools.drawBubble(g,b,seg,tools.look(),t,g.globalAlpha);g.restore();
    return true;
  }
  function backgroundKey(style,src){
    if(style?.local)return src;
    const args=library().backgrounds.find(b=>b.name===style?.background)?.args||{};
    return String(args.filepath||args.image||args.key||'').replace(/^bg:/,'');
  }
  const builtin=key=>/^(black|white|greenscreen|notetext|street|hall|study|window|void)$/i.test(key);
  function background(g,style,src,missing){
    if(!style?.local&&!style?.background)return false;
    const key=backgroundKey(style,src);
    if(!style.local&&builtin(key)){
      tools.paintBg(g,key,0,tools.look(),null);return true;
    }
    const rec=localPath(key)&&tools.getImage(key);
    if(!rec||rec.error){missing.add(style.local?'远景图片':`背景「${style.background}」`);return false;}
    if(!rec.ready)return false;
    const img=rec.img,iw=img.naturalWidth,ih=img.naturalHeight;
    const scale=(style.fit==='contain'?Math.min:Math.max)(1920/iw,1080/ih)*number(style.zoom,100,250,100)/100;
    const w=scale*iw,h=scale*ih;
    const x=(1920-w)*(1+number(style.x,-100,100,0)/100)/2,y=(1080-h)*(1+number(style.y,-100,100,0)/100)/2;
    g.save();g.beginPath();g.rect(0,0,1920,1080);g.clip();
    g.fillStyle='#07121d';g.fillRect(0,0,1920,1080);g.drawImage(img,x,y,w,h);g.restore();return true;
  }
  const defaults={type:'classic',width:226,height:6,position:'feet',name:true,value:true,fill:'',track:'#385066',panel:'#061325'};
  function barStyle(log,a){
    const s={...defaults,...log.appearance?.bar,...a?.bar};
    return {type:['classic','slim','segments'].includes(s.type)?s.type:'classic',width:number(s.width,140,340,226),height:number(s.height,4,24,6),
      position:s.position==='head'?'head':'feet',name:s.name!==false,value:s.value!==false,fill:hex(s.fill,''),track:hex(s.track,defaults.track),panel:hex(s.panel,defaults.panel)};
  }
  function health(g,log,a,hp,ink,box,label){
    if(a.bar?.visible===false)return;
    const s=barStyle(log,a),fill=s.fill||ink,slim=s.type==='slim',text=s.name||s.value;
    const w=s.width,x=-w/2,pad=slim?4:15,left=x+pad,span=w-2*pad,y=text?42:10,h=y+s.height+10;
    g.save();g.translate(0,s.position==='head'?-344-h:21);
    if(!slim)box(g,x,0,w,h,8,s.panel+'ed');
    else{g.shadowBlur=5;g.shadowColor='#050a15';g.shadowOffsetY=2;}
    if(s.name)label(g,a.name,left-1,22,22,'#f1fbff','left',span*(s.value?0.62:1));
    if(s.value)label(g,String(hp),-left+1,22,21,fill,'right',span*(s.name?0.375:1));
    const n=s.type==='segments'?10:1,gap=3,unit=(span-gap*(n-1))/n,r=n===1?s.height/2:1;
    for(let i=0;i<n;i++){
      const at=left+i*(unit+gap),fraction=clamp(n*hp/a.hp-i,0,1);
      box(g,at,y,unit,s.height,r,s.track);
      if(fraction>0)box(g,at,y,unit*fraction,s.height,r,fill);
    }
    g.restore();
  }
  MW.BattleAppearance={library,backgroundKey,builtin,background,bubble,health,barStyle,localPath};
})(window.MW);
