/* 原创战场远景与棋盘，共用于编辑器和离线出片。 */
(function(MW){
  'use strict';
  const W=1920,H=1080,TAU=Math.PI*2;
  // A single active full-size background, plus four small thumbnails. No time,
  // network assets or project state enter these paintings or their cache keys.
  const thumbs=new Map(),paths=new Map();
  let current,landscape;
  const catalog=Object.freeze([
    {id:'bamboo',name:'月下竹庭',paint:bamboo,top:'#24545b',base:'#09232d',rim:'#84d4bd',edge:'#123338',ink:'#d2e9b7'},
    {id:'snow',name:'雪岭山寺',paint:snow,top:'#4c6281',base:'#182542',rim:'#b3daff',edge:'#223552',ink:'#c0e6ff'},
    {id:'aether',name:'云海浮城',paint:aether,top:'#3b576d',base:'#142b40',rim:'#ffe1a0',edge:'#514332',ink:'#e8ce91'},
    {id:'maple',name:'枫林夕照',paint:maple,top:'#674045',base:'#291527',rim:'#ffc487',edge:'#482331',ink:'#f9bb7a'},
  ].map(t=>Object.freeze(t)));
  const resolve=style=>style?.scenery?catalog.find(t=>t.id===style.scenery):undefined;
  function painting(theme,width){
    const canvas=document.createElement('canvas');
    canvas.width=width;canvas.height=width*9/16;
    // This is a one-off raster, then a read-only source. Keeping it in CPU
    // memory avoids compiling dozens of cold shaders on first use in WebView.
    const g=canvas.getContext('2d',{alpha:false,willReadFrequently:true});
    g.scale(width/W,width/W);
    theme.paint(g);
    // Darker edges frame the board and leave room for the turn display.
    const shade=g.createRadialGradient(965,430,362,965,430,1150);
    shade.addColorStop(0,'#030d2000');shade.addColorStop(0.73,'#030d201e');shade.addColorStop(1,'#030d2078');
    rect(g,0,0,W,H,shade);
    return canvas;
  }
  function paint(g,theme){
    if(theme!==current){
      landscape=painting(theme,W);current=theme;
    }
    g.drawImage(landscape,0,0,W,H);
  }
  function thumb(canvas,id){
    const theme=resolve({scenery:id});if(!theme)return;
    if(!thumbs.has(id))thumbs.set(id,painting(theme,320));
    canvas.getContext('2d').drawImage(thumbs.get(id),0,0,canvas.width,canvas.height);
  }
  // Deterministic silhouette variations. The same outline is used at every
  // resolution so selecting a thumbnail never changes the layout of a scene.
  function random(seed){
    return ()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296;};
  }
  const rect=(g,x,y,w,h,fill)=>{g.fillStyle=fill;g.fillRect(x,y,w,h);};
  function gradient(g,y0,y1,stops){
    const v=g.createLinearGradient(0,y0,0,y1);
    for(const [p,color] of stops)v.addColorStop(p,color);
    return v;
  }
  function linear(g,y0,y1,a,b){return gradient(g,y0,y1,[[0,a],[1,b]]);}
  function draw(g,fill,stroke,w=1,path){
    if(fill){g.fillStyle=fill;if(path)g.fill(path);else g.fill();}
    if(stroke){g.lineWidth=w;g.strokeStyle=stroke;if(path)g.stroke(path);else g.stroke();}
  }
  function shape(g,points,fill,stroke,w){
    g.beginPath();g.moveTo(...points[0]);
    for(let i=1;i<points.length;i++)g.lineTo(...points[i]);
    if(fill)g.closePath();draw(g,fill,stroke,w);
  }
  function path(g,data,fill,stroke,w){
    // Only fixed path strings from the paintings below enter this cache.
    if(!paths.has(data))paths.set(data,new Path2D(data));
    draw(g,fill,stroke,w,paths.get(data));
  }
  function oval(g,x,y,w,h,fill,stroke,weight){
    g.beginPath();g.ellipse(x,y,w,h,0,0,TAU);draw(g,fill,stroke,weight);
  }
  function glow(g,x,y,r,c){
    const light=g.createRadialGradient(x,y,0,x,y,r);
    light.addColorStop(0,c);light.addColorStop(1,c.slice(0,7)+'00');
    rect(g,x-r,y-r,2*r,2*r,light);
  }
  function haze(g,y,height,color){
    rect(g,0,y-height,W,height*2,gradient(g,y-height,y+height,
      [[0,color.slice(0,7)+'00'],[0.5,color],[1,color.slice(0,7)+'00']]));
  }
  function ridge(g,seed,x0,y0,scale,step,color){
    const rand=random(seed),ridge=[[x0,H]];
    for(let x=x0;x<W+step;x+=step){
      const y=y0+scale*(Math.sin((x+seed)*0.008)*0.52+Math.sin(x*0.018+seed)*0.29+(rand()-.5)*.47);
      ridge.push([x,y]);
    }
    ridge.push([W,H]);shape(g,ridge,color);
  }
  // Wide ribbons of mist, painted once, behind the silhouettes.
  function wisp(g,x,y,scale,fill){
    g.save();g.translate(x,y);g.scale(scale,scale);
    path(g,'M-395 7 Q-292 -4 -190 -8 Q-117 -25 -42 -15 Q52 -8 96 -13 Q154 -18 212 -5 Q322 -4 400 9 Q213 1 104 9 Q-18 14 -119 7 Q-221 3 -395 7Z',fill);
    g.restore();
  }
  function ripples(g,y,sky,light,x){
    rect(g,0,y,W,H-y,sky);
    const rand=random(1293);
    for(let i=0;i<120;i++){
      const dx=(rand()-.5)*W*1.2,dy=rand()**1.5*(H-y);
      const a=45+rand()*(72+dy*.43);
      rect(g,x+dx-a/2,y+dy,a,1+rand()*3,Math.abs(dx)<110+dy*.14?light:'#def7ff0a');
    }
  }

  function bambooStem(g,x,y,tilt,unit,tone,lit,seed){
    const rand=random(seed);
    g.save();g.translate(x,y);g.rotate(tilt);g.scale(unit,unit);
    for(let i=0;i<9;i++){
      const y=-169*i;
      shape(g,[[-15,y],[15,y],[12,y-82],[14,y-165],[-14,y-167],[-12,y-78]],tone);
      shape(g,[[7,y],[12,y],[10,y-70],[12,y-165],[10,y-163]],lit);
      shape(g,[[-16,y-167],[15,y-163],[17,y-168],[-15,y-172]],tone);
      shape(g,[[-12,y-168],[-2,y-166],[11,y-165]],null,lit,3.5);
      if(i<1)continue;
      for(const side of [-1,1]){
        const dx=side*(74+rand()*147),h=45+rand()*94;
        g.save();g.translate(0,y-163);
        g.beginPath();g.moveTo(0,0);g.quadraticCurveTo(dx*.39,-h*.12,dx*.62,-h*.87);
        g.quadraticCurveTo(dx*.81,-h*1.09,dx,-h);
        draw(g,null,tone,3);
        for(let k=0;k<7;k++){
          const t=k/7,s=0.7+rand()*.57;
          g.save();g.translate(dx*(.42+t*.6),-h*(.63+t*.42));
          g.rotate((k%2?-.55:.05)+rand()*1.24+(side<0?Math.PI:0));
          g.scale(s,s*side);
          path(g,'M0 0 Q31 -18 94 10 Q62 9 38 11 Q21 13 0 0Z',tone);
          g.restore();
        }
        g.restore();
      }
    }
    g.restore();
  }
  function gardenLamp(g,x,y,scale){
    g.save();g.translate(x,y);g.scale(scale,scale);
    glow(g,0,0,112,'#ffcd6882');
    rect(g,-8,29,16,88,'#103335');
    rect(g,-36,38,72,9,'#163b3d');
    shape(g,[[-47,-34],[0,-72],[47,-34],[30,-26],[-30,-26]],'#11343a');
    shape(g,[[-31,-28],[31,-28],[26,34],[-26,34]],linear(g,-26,32,'#ffae49','#ffe7a1'),'#132831',5);
    for(const x of [-10,10])rect(g,x,-27,3,57,'#b05526aa');
    rect(g,-26,-8,54,3,'#b05526aa');
    oval(g,0,-69,5,9,'#d99e4a');g.restore();
  }
  function bamboo(g){
    rect(g,0,0,W,H,gradient(g,0,H,[[0,'#08253a'],[.23,'#18606c'],[.52,'#72bca3'],[1,'#081c29']]));
    glow(g,1121,175,588,'#97ffcb8a');glow(g,1121,175,197,'#f4ffd975');
    oval(g,1121,175,96,96,linear(g,79,271,'#fffedb','#cdf6ce'));
    oval(g,1121,175,105,105,null,'#dbffcc40',2);
    wisp(g,971,248,.95,'#e1ffe42b');wisp(g,1448,256,1.1,'#bde4cb76');
    wisp(g,453,154,1.35,'#bedacb29');wisp(g,635,296,.78,'#e7fcd746');
    const rand=random(4923);
    for(let j=0;j<2;j++){
      for(let x=-60;x<W+180;x+=73+rand()*140){
        const h=100+rand()*233+j*60,r=50+rand()*90;
        const y=501+j*117-h+Math.max(0,153-Math.abs(x-1258)*.57);
        const c=j?'#135460':'#358381';
        const spine=[[x-r*1.5,812],[x-r,y+h*.65],[x-r*.6,y+h*.19],[x-r*.5,y+h*.15],[x-r*.35,y+11],[x,y-5],[x+r*.46,y+17],[x+r*.55,y+h*.2],[x+r*.62,y+h*.25],[x+r*.8,y+h*.22],[x+r*1.3,783]];
        shape(g,spine,linear(g,y,637,c,j?'#286d6e':'#8ac8a1'));
        shape(g,[spine[5],spine[6],spine[7],spine[8],spine[9],[x+r*.61,y+h*.7],[x+r*.3,y+h*.28],[x+r*.19,y+29]],'#d7ffb916');
      }
      haze(g,408+j*139,117,'#b0e6ba72');
    }
    // Layers of slender, desaturated bamboo behind the arched footbridge.
    for(let i=0;i<23;i++){
      const x=i<12?20+i*43:1428+(i-12)*55;
      const top=78+rand()*279;
      shape(g,[[x,650],[x+12,650],[x+67,top],[x+62,top-20]],'#10445055');
    }
    for(const [x,y,t,s] of [[339,925,.15,.59],[293,913,.31,.45],[1647,972,-.35,.52],[1761,916,-.13,.53]])
      bambooStem(g,x,y,t,s,'#174b50','#6da28b5a',x);
    ridge(g,115,0,533,36,12,'#17484a');
    ripples(g,562,linear(g,562,1080,'#307572','#051b28'),'#c8e8a730',1240);
    haze(g,564,50,'#93ddb13d');
    path(g,'M443 572 Q879 136 1376 572 L1282 573 Q894 227 539 572 Z','#143f43');
    path(g,'M442 560 Q879 129 1378 560',null,'#0e353e',8);
    path(g,'M444 520 Q879 89 1378 520',null,'#153b3c',7);
    path(g,'M445 517 Q879 86 1376 517',null,'#9cc9a282',2.5);
    for(let i=0;i<=20;i++){
      const t=i/20,x=444+870*t+64*t*t,y=559-862*t*(1-t);
      rect(g,x-4,y-48,8,50,'#15383c');oval(g,x,y-49,5,4,'#72997e');
    }
    for(const [x,y,t,s] of [[17,1060,.32,1.13],[199,957,-.11,.84],[305,953,-.34,1.13],[1655,1054,.24,.99],[1855,964,-.21,1.13],[1975,915,-.09,.74]])
      bambooStem(g,x,y,t,s,'#082b31','#397466',x+73);
    path(g,'M0 690 L95 657 139 623 204 628 249 676 340 696 452 1080 0 1080Z','#081f28');
    path(g,'M1920 640 L1771 668 1730 627 1622 682 1500 1080 1920 1080Z','#081f28');
    gardenLamp(g,201,534,.94);gardenLamp(g,1766,535,1.16);
    for(const [x,y,s] of [[94,994,1.5],[1870,1045,1.4]]){
      bambooStem(g,x,y,x<500?-.14:.14,s,'#061a24','#376355',x);
    }
  }

  function fir(g,x,y,h,tone,snow,seed){
    const rand=random(seed);
    g.save();g.translate(x,y);g.scale(h/300,h/300);
    rect(g,-4,-231,8,221,tone);
    for(let i=0;i<10;i++){
      const w=65-5.4*i,top=-88-24*i;
      const r=31+rand()*26;
      shape(g,[[0,top],[w*.53,top+r*.54],[w*.42,top+r*.49],[w,top+r],[w*.62,top+r*.93],[w*.93,top+r+12],
        [w*.39,top+r+9],[w*.52,top+r+21],[-w*.16,top+r+19],[-w*.63,top+r+7],[-w,top+r+10],[-w*.51,top+r*.6],[-w*.63,top+r*.57]],tone);
      if(snow)shape(g,[[0,top],[-w*.63,top+r*.57],[-w*.45,top+r*.55],[-w*.95,top+r*.97],[-w*.48,top+r*.82],[-w*.19,top+r*.58],[w*.38,top+r*.55]],snow);
    }
    g.restore();
  }
  function summit(g,x,y,w,h,lit,shade,ink,seed){
    g.save();g.translate(x,y);g.scale(w/500,h/505);
    const left=[[0,0],[-34,38],[-52,39],[-94,105],[-134,112],[-179,178],[-208,183],[-276,272],[-312,260],[-435,391],[-541,505]],
      right=[[0,0],[68,98],[93,92],[139,142],[153,185],[219,227],[284,327],[327,318],[433,422],[548,505]];
    shape(g,[...left,...right.slice(1).reverse()],shade);
    shape(g,[...left,[-24,505],[-55,417],[37,309],[-21,258],[18,209],[-12,143],[15,77]],lit);
    const rand=random(seed);
    for(let i=1;i<left.length-1;i++){
      const [a,b]=left[i],dx=14+rand()*96,dy=102+rand()*102;
      const line=[[a,b],[a+dx*.59,b+dy*.21],[a+dx*.22,b+dy*.29],[a+dx,b+dy*.36],[a+dx*.82,b+dy*.39],
        [a+dx*1.4,b+dy*.65],[a+dx*1.2,b+dy*.68],[a+dx*1.6,b+dy],[a+dx*.58,b+dy*.62],[a+dx*.24,b+dy*.45]];
      shape(g,line,shade);
      shape(g,[[a,b],[a-15,b+46],[a-46,b+93],[a-29,b+86],[a-58,b+135],[a-35,b+114],[a-4,b+52]],ink);
    }
    for(let i=1;i<right.length-1;i++){
      const [a,b]=right[i];
      shape(g,[[a,b],[a+12,b+26],[a+6,b+35],[a+36,b+54],[a+26,b+62],[a+71,b+99],[a+43,b+91],[a-18,b+43]],ink);
      shape(g,[[a,b],[a-22,b+33],[a-20,b+52],[a-76,b+120],[a-58,b+85],[a-92,b+102]],'#bde4ff44');
    }
    shape(g,[[0,0],[-34,38],[-53,39],[-94,105],[-73,88],[-35,55],[-12,51],[0,15],[36,67]],'#fff7f0b0');
    g.restore();
  }
  function pagoda(g,x,y,s,tiers,roof,white){
    g.save();g.translate(x,y);g.scale(s,s);
    const top=-tiers*67;
    rect(g,-3,top-59,6,67,roof);
    for(let i=0;i<4;i++)oval(g,0,top-48+9*i,3+i*2,2,'#d7bd88');
    for(let i=tiers-1;i>=0;i--){
      const w=121-i*13,z=-i*67;
      g.save();g.translate(0,z);g.scale(w/121,1);
      rect(g,-69,-63,138,71,'#271f38');
      rect(g,-66,-46,132,37,linear(g,-44,-11,'#ffc059','#fb703b'));
      for(let k=-4;k<=4;k++)rect(g,k*15-3,-48,k%2?3:7,48,roof);
      rect(g,-66,-35,132,4,'#753e35');rect(g,-66,-18,132,5,'#71332f');
      rect(g,-91,-6,182,7,roof);
      for(let k=-4;k<=4;k++)rect(g,k*21-2,-20,4,16,roof);
      rect(g,-92,-22,184,4,roof);
      path(g,'M-129 -84 Q-73 -73 -39 -94 L0 -116 L39 -94 Q73 -73 129 -84 Q92 -50 62 -52 H-62 Q-92 -50 -129 -84Z',roof);
      path(g,'M-129 -84 Q-73 -73 -39 -94 L0 -116 L39 -94 Q73 -73 129 -84 Q86 -62 37 -79 L0 -98 L-37 -79 Q-86 -62 -129 -84Z',white);
      shape(g,[[-114,-71],[-80,-59],[80,-59],[114,-71]],null,'#c8845a',3);
      for(const dx of [-98,98]){rect(g,dx-1,-57,2,14,roof);oval(g,dx,-42,5,8,'#ffb35e');}
      g.restore();
    }
    glow(g,0,-68,152,'#ff9c482b');
    g.restore();
  }
  function snow(g){
    rect(g,0,0,W,H,gradient(g,0,H,[[0,'#111f46'],[.21,'#595a90'],[.42,'#bab3d5'],[.57,'#9ebfdf'],[1,'#162139']]));
    glow(g,807,212,477,'#f8c4ca79');
    // A crescent with a transparent inner arc, so the twilight shows through.
    glow(g,808,161,140,'#ffe4d25c');
    path(g,'M836 89 A76 76 0 1 0 886 199 A77 77 0 0 1 836 89Z','#fff1cf');
    wisp(g,802,224,.85,'#ffe4e350');wisp(g,1088,203,1.03,'#e7c7ed38');
    ridge(g,52,0,351,86,38,'#807eae');
    summit(g,770,291,633,368,'#b8c2dd','#7a82ae','#6a779f',5);
    summit(g,1815,189,580,422,'#acb6d5','#6c769c','#536391',48);
    summit(g,1230,78,693,577,linear(g,90,500,'#f4daea','#a4c6e5'),'#586a9c','#3e5075',5);
    haze(g,457,184,'#dce7ff7e');
    wisp(g,940,384,.95,'#eee1f766');wisp(g,1186,445,1.46,'#f5ddf570');
    ridge(g,381,0,518,92,21,'#3e547b');
    const rand=random(77);
    for(let i=0;i<61;i++){
      const x=rand()*W;
      fir(g,x,626+Math.cos(x*.012)*47,72+rand()*93,'#304669','#58709a',i);
    }
    ridge(g,128,-28,593,25,29,linear(g,577,875,'#354b6c','#1f3052'));
    haze(g,633,115,'#b7daf37a');
    // High shelf with warm, staggered eaves.
    path(g,'M0 506 L214 421 355 438 424 416 611 460 692 540 766 597 973 1080 0 1080Z','#203353');
    path(g,'M0 513 L180 432 335 434 449 415 615 458 676 531 571 484 469 485 437 467 293 480 236 466 97 507Z','#b2cbe1');
    for(const [x,y,s,n] of [[220,439,.56,2],[514,448,.5,2],[363,432,.82,3]])
      pagoda(g,x,y,s,n,'#182a47','#ededef');
    for(let i=0;i<9;i++){
      const x=357-i*3-i*i*1.5,y=429+i*7;
      rect(g,x-51-i*3,y,102+i*6,7,i%2?'#49608a':'#7390b6');
      rect(g,x-51-i*3,y,102+i*6,2,'#c9dcee');
    }
    gardenLamp(g,270,415,.42);gardenLamp(g,438,412,.38);
    for(let i=0;i<19;i++){
      const x=i<9?rand()*248:490+rand()*342;
      fir(g,x,599+Math.sin(x*.008)*40,175+rand()*115,'#142d4c','#96b4d5',i+99);
    }
    path(g,'M1920 413 Q1700 490 1544 658 L1120 1080 1920 1080Z','#112541');
    for(let i=0;i<23;i++){
      const x=1514+rand()*431,y=834-(x-1514)*.48;
      fir(g,x,y,240+rand()*195,'#122a48','#6686b3',i);
    }
    haze(g,825,178,'#839fca42');
    fir(g,33,932,792,'#0a1e38','#7293ad',13);fir(g,171,878,452,'#102342','#7090b3',16);
    fir(g,1830,949,633,'#0a1931','#6e8fae',128);fir(g,1954,1044,1021,'#101b34','#7594b4',25);
    path(g,'M0 808 Q237 755 472 912 L579 1080 H0Z M1920 791 Q1677 830 1510 1021 L1316 1080 H1920Z',linear(g,815,1050,'#617da3','#213551'));
  }

  function clouds(g,x,y,r,light,shadow,seed){
    const rand=random(seed);
    g.save();g.translate(x,y);g.scale(r,r);
    // One continuous silhouette per cloudbank, with light on the crest.
    for(let layer=0;layer<2;layer++){
      g.translate(0,layer*61);
      g.beginPath();g.moveTo(-512,133);
      let x=-512,h=133;
      while(x<512){
        const w=Math.min(78+rand()*156,560-x);
        const next=35+rand()*65+Math.abs(x+w)*.24-92;
        const lift=62+rand()*92;
        g.bezierCurveTo(x+w*.17,h-lift,x+w*.83,next-lift,x+w,next);
        x+=w;h=next;
      }
      g.lineTo(x,327);g.lineTo(-512,327);g.closePath();
      const shade=gradient(g,-137,301,[[0,light],[.39,shadow],[.78,shadow+'76'],[1,shadow+'00']]);
      g.fillStyle=shade;g.fill();
    }
    g.restore();
  }
  function spire(g,x,y,w,h,cap){
    g.save();g.translate(x,y);
    const eave=-h*.64,mid=-w*.14;
    shape(g,[[-w*.5,0],[-w*.5,eave],[mid,eave-5],[mid,0]],'#ffebbd');
    shape(g,[[mid,0],[mid,eave-5],[w*.5,eave],[w*.5,0]],linear(g,eave,0,'#438b99','#26446a'));
    rect(g,-w*.57,eave,w*1.14,4,'#d49b5d');
    rect(g,-w*.54,eave*.39,w*1.08,4,'#b99167');
    shape(g,[[-w*.65,eave],[0,-h],[w*.65,eave],[mid,eave-5]],cap,'#ffe6a0',1.5);
    shape(g,[[-w*.65,eave],[0,-h],[mid,eave-5]],'#ffcb68');
    rect(g,-1.5,-h-15,3,21,'#e7bc72');
    rect(g,w*.052,eave+15,w*.17,h*.22,'#ffe7a9');
    g.restore();
  }
  function citadel(g,x,y,scale,detail){
    g.save();g.translate(x,y);g.scale(scale,scale);
    const rand=random(733);
    // Fractured basalt under an annular observatory.
    shape(g,[[-229,-14],[223,-14],[193,41],[155,54],[122,142],[86,128],[37,232],[12,220],[-13,269],[-43,168],[-89,191],[-106,95],[-153,117],[-164,56],[-217,47]],linear(g,0,230,'#193d5c','#58768d'));
    const facets=['#4d7283','#235471','#426e85','#365269','#174260','#31546d'];
    for(let i=0;i<19;i++){
      const x=-192+i*21.4,h=35+rand()*(162-Math.abs(x)*.68);
      shape(g,[[x-21,-14],[x+21,-14],[x+14,17],[x+4,h],[x-11,h*.71]],facets[i%6]);
      shape(g,[[x-21,-14],[x-11,h*.71],[x+4,h],[x-1,h*.29]],'#fff2bc29');
    }
    for(const dx of [-143,-108,91]){
      const w=dx===-143?26:13;
      rect(g,dx,3,w,381,linear(g,0,303,'#ecfbedde','#89d8fa00'));
      rect(g,dx+1,3,4,398,linear(g,0,370,'#fbfbefff','#fbeed600'));
    }
    oval(g,0,-17,231,33,'#244a68','#ffde95',5);
    rect(g,-224,-52,448,39,linear(g,-52,-10,'#315b68','#1c404f'));
    oval(g,0,-48,226,31,'#5c9c9e','#ffedab',7);
    for(let i=-9;i<=9;i++){
      const x=i*23,alt=1-x*x/(230*230);
      rect(g,x-2,-41+22*alt,4,13,'#fce2a8');
    }
    for(let i=-4;i<=4;i++){
      const x=i*42;
      spire(g,x,-57,33+rand()*17,69+rand()*95+(4-Math.abs(i))*18,'#257187');
    }
    if(detail){
      spire(g,-29,-67,62,295,'#244671');spire(g,14,-84,39,339,'#235678');
      spire(g,72,-59,39,226,'#398595');
      for(const d of [-1,1]){
        spire(g,d*191,-56,31,135,'#368296');
        shape(g,[[d*169,-119],[d*137,-124],[d*95,-138],[d*69,-175]],null,'#ffe3a0',3);
      }
      path(g,'M-86 -41 V-134 Q0 -254 86 -134 V-41Z','#ede3c4','#c39958',3);
      path(g,'M-60 -38 V-127 Q0 -213 60 -127 V-38Z',linear(g,-160,-43,'#367191','#103955'));
      path(g,'M-35 -38 V-110 Q0 -169 35 -110 V-38Z',linear(g,-137,-36,'#f6ffff','#409bbc'));
      glow(g,0,-99,86,'#8efbf3ab');
    }
    g.restore();
  }
  function aether(g){
    rect(g,0,0,W,H,gradient(g,0,H,[[0,'#225b92'],[.2,'#4e9fb6'],[.47,'#f5bd83'],[.57,'#ece0b9'],[1,'#354968']]));
    glow(g,593,340,674,'#ffe0a3cb');glow(g,593,340,245,'#fef7ced0');
    oval(g,593,341,82,82,'#fff8d4');
    wisp(g,591,360,1.4,'#e9ceacbc');wisp(g,370,283,.86,'#fff8d6a3');
    wisp(g,1022,241,1.3,'#f1f8d954');
    clouds(g,277,389,.94,'#fff2ce','#e1ac96',137);
    clouds(g,914,476,.82,'#fff0c9','#d69887',150);
    clouds(g,1586,362,.87,'#ffeed3','#dda892',72);
    for(const [x,y,s] of [[453,381,.31],[820,427,.23],[1054,370,.29],[1749,360,.4]]){
      g.save();g.globalAlpha=.67;citadel(g,x,y,s,false);g.restore();
    }
    // Two arcs of an ancient bronze astrolabe pass behind the central towers.
    g.save();g.translate(1451,322);g.rotate(-.19);
    for(const [r,width,ink] of [[277,5,'#ffe7a4bc'],[248,2,'#fff5b5aa'],[219,11,'#e6ca85'],[215,3,'#fff3c1']]){
      g.beginPath();g.arc(0,0,r,Math.PI*.54,Math.PI*2.4);draw(g,null,ink,width);
    }
    for(let i=0;i<36;i++){
      g.rotate(TAU/36);
      rect(g,-1.6,-272,3.2,i%3?13:24,'#fff4bc');
      if(i%6===2)shape(g,[[0,-304],[11,-277],[0,-246],[-11,-277]],'#f8bb59','#fff1ba',3);
    }
    g.restore();
    path(g,'M119 301 Q552 545 976 397 T1852 291',null,'#e6c489',7);
    path(g,'M113 301 Q545 531 976 390 T1852 283',null,'#fff7cf',2);
    citadel(g,176,342,.67,false);citadel(g,1451,435,.94,true);
    clouds(g,149,560,.93,'#ffefca','#af8d92',452);
    clouds(g,927,682,1.64,'#ffc9a6','#976f81',83);
    clouds(g,1910,490,.8,'#fff4d8','#dc9f94',928);
    wisp(g,1337,572,.89,'#ffe8cc77');
    clouds(g,119,775,1.33,'#dfb59a','#5e6680',118);
    clouds(g,1820,806,1.29,'#ffc1ab','#6e6881',130);
    haze(g,738,193,'#e6a27d52');
    // Two broken bronze portal frames near the camera.
    for(const mirror of [false,true]){
      g.save();if(mirror){g.translate(W,0);g.scale(-1,1);}
      const top=mirror?294:423;
      shape(g,[[0,top-177],[76,top-24],[87,top+67],[79,top+67],[102,676],[72,H],[0,H]],'#1c344b');
      shape(g,[[24,top-112],[76,top-24],[82,top+63],[68,top+61]],'#637273');
      shape(g,[[23,top-108],[68,top+8],[90,H]],null,'#e8b96f',5);
      shape(g,[[0,727],[174,698],[222,818],[375,H],[0,H]],'#214052');
      shape(g,[[0,720],[178,693],[209,719],[57,752]],'#ad8852');
      g.restore();
    }
  }

  function autumnBough(g,x,y,scale,seed,colors){
    const rand=random(seed);
    g.save();g.translate(x,y);g.scale(scale,Math.abs(scale));
    const branch=(x,y,len,angle,depth)=>{
      const endX=x+Math.cos(angle)*len,endY=y+Math.sin(angle)*len;
      if(depth>0){
        const w=Math.max(3,len*.143),bend=(rand()-.54)*len*.27;
        g.beginPath();g.moveTo(x,y+w*.6);
        g.quadraticCurveTo((x+endX)/2,(y+endY)/2+bend+w/2,endX,endY+w*.24);
        g.lineTo(endX,endY-w*.24);
        g.quadraticCurveTo((x+endX)/2,(y+endY)/2+bend-w/2,x,y-w*.6);g.closePath();
        draw(g,'#30182a');
        branch(endX,endY,len*.72,angle-.42+rand()*.22,depth-1);
        branch(endX,endY,len*.69,angle+.35+rand()*.28,depth-1);
        if(depth>2)branch(endX,endY,len*.79,angle+rand()*.29,depth-1);
      }
      if(depth>3)return;
      const count=depth>1?9:11;
      for(let i=0;i<count;i++){
        const dx=rand()*116-53,dy=rand()*79-32,s=.46+rand()*.77;
        g.save();g.translate(endX+dx,endY+dy);g.rotate(rand()*TAU);g.scale(s,s);
        path(g,'M0 3 L-16 7 -10 1 -22 -6 -12 -7 -15 -13 -6 -10 -7 -23 -2 -17 1 -31 5 -14 11 -21 10 -12 18 -14 14 -7 25 -6 10 1 13 7 2 3 1 13 -1 13Z',
          colors[Math.floor(rand()*colors.length)]);
        g.restore();
      }
    };
    branch(0,0,176,-.17,4);g.restore();
  }
  function shrine(g,x,y,s){
    const wood='#67252b',red='#b83e2d',ink='#351d2c';
    g.save();g.translate(x,y);g.scale(s,s);
    for(const dx of [-158,158]){
      const left=dx<0?-1:1;
      shape(g,[[dx-19,0],[dx-14-left*16,-338],[dx+13-left*16,-338],[dx+19,0]],wood);
      shape(g,[[dx-11,0],[dx-14-left*16,-338],[dx-7-left*16,-338],[dx-2,0]],red);
      rect(g,dx-26,-49,52,62,ink);
      rect(g,dx-29,-58,58,9,'#a57b53');
      rect(g,dx*.94-28,-341,56,41,ink);
      for(const dir of [-1,1])rect(g,dx*.94+dir*8-2,-340,4,43,'#e6a656');
    }
    rect(g,-212,-263,424,18,wood);rect(g,-212,-263,424,5,'#e58b40');
    path(g,'M-257 -375 Q-135 -343 0 -347 Q135 -343 257 -375 L239 -337 Q116 -306 0 -311 Q-115 -307 -239 -337Z',wood);
    path(g,'M-271 -406 Q-162 -365 0 -369 Q162 -365 271 -406 L249 -367 Q140 -333 0 -338 Q-140 -333 -249 -367Z',ink);
    path(g,'M-267 -403 Q-162 -363 0 -366 Q162 -363 267 -403',null,'#ecac5b',5);
    rect(g,-19,-323,38,67,ink);rect(g,-15,-311,30,43,'#db9d4d');
    rect(g,-12,-309,24,37,wood);
    shape(g,[[0,-304],[8,-290],[0,-276],[-8,-290],[0,-304]],null,'#eaa757',2);
    path(g,'M-132 -233 Q-30 -170 128 -233',null,'#40202b',5);
    for(let i=-2;i<=2;i++){
      const x=i*40,y=-198-i*i*4;
      shape(g,[[x-6,y-5],[x+7,y-5],[x+4,y+10],[x+10,y+14],[x-5,y+37],[x-3,y+20],[x-9,y+15]],'#fff1c2');
    }
    for(const x of [-208,208]){
      rect(g,x-2,-336,4,37,ink);oval(g,x,-291,10,14,'#ffbf5b');
      rect(g,x-3,-279,6,17,'#b93427');
    }
    g.restore();
  }
  function maple(g){
    rect(g,0,0,W,H,gradient(g,0,H,[[0,'#ad3447'],[.21,'#f17547'],[.4,'#ffd785'],[.59,'#bd6a5c'],[1,'#271832']]));
    glow(g,990,247,512,'#ffca55e0');glow(g,990,247,247,'#fff497c5');
    oval(g,990,247,105,105,linear(g,141,351,'#fffed3','#fff1a6'));
    wisp(g,903,230,.84,'#ffb568ab');wisp(g,1297,315,1.23,'#f29b56bb');
    wisp(g,658,183,.84,'#fdc26678');wisp(g,1114,356,.84,'#ffdf8992');
    ridge(g,67,-60,373,81,39,'#d27756');
    ridge(g,71,-60,439,88,17,'#b8574d');
    ridge(g,92,-60,489,85,23,'#8c434b');
    haze(g,517,129,'#f6a05480');
    ripples(g,516,linear(g,516,1044,'#ae5144','#2b1b30'),'#ffc07088',990);
    glow(g,990,536,373,'#ffbe5373');
    // Stepped bank and a line of autumn woodland around the water.
    const rand=random(1136);
    for(let j=0;j<3;j++){
      for(let i=0;i<46;i++){
        const x=rand()*W;
        if(Math.abs(x-990)<247+j*67)continue;
        const y=526+j*53+Math.sin(x*.01)*47-rand()*82;
        const foliage=[['#944047','#bb4835','#b83b33'],['#772c3b','#a13330','#a43f32'],['#552538','#732235','#87272e']][j];
        rect(g,x-6,y,12,94,'#572138');
        for(let k=0;k<6;k++)
          oval(g,x+rand()*77-38,y+rand()*48-20,24+rand()*39,18+rand()*29,foliage[(i+k)%3]);
      }
    }
    path(g,'M0 521 L504 504 693 538 771 610 743 690 628 749 519 780 418 835 73 856 0 862Z M1920 501 L1455 530 1300 601 1400 683 1516 767 1802 818 1920 905Z','#4e2634');
    path(g,'M0 583 Q125 541 238 500 L448 487 574 517 717 521 792 563 855 574 855 661 0 762Z','#442031');
    path(g,'M105 574 L238 500 448 487 574 517 717 521 765 557 529 543 398 509 275 512Z','#8b3130');
    shrine(g,476,492,.81);
    for(let i=0;i<5;i++)rect(g,307-i*18,495+i*13,347+i*36,9,['#b65737','#9e422f','#84352f','#793030','#57242a'][i]);
    const copper=['#7d1c32','#8f2228','#bb292b','#d34423','#fa7527'];
    autumnBough(g,1921,190,-1.27,77,copper);
    autumnBough(g,1919,79,-.89,41,['#8c192c','#b22423','#eb4b21','#fa982c']);
    autumnBough(g,-65,109,.76,32,copper);
    path(g,'M1920 830 L1807 705 Q1867 474 1793 309 L1650 188 Q1758 215 1833 304 L1890 31 1920 0Z M0 779 Q18 511 132 319 Q40 401 0 483Z','#291727');
    autumnBough(g,1881,407,-.85,443,['#71172d','#871a26','#a42526','#bd2a28']);
    autumnBough(g,-135,461,.74,129,['#781830','#992127','#d74322']);
    path(g,'M0 684 Q266 667 458 1080 H0Z M1920 603 L1791 592 1627 742 1353 1080 1920 1080Z',linear(g,605,992,'#3f182a','#221729'));
    for(const x of [123,1693]){
      rect(g,x-7,460,14,309,'#2c1c2b');rect(g,x-65,464,130,12,'#2d1d2a');
      for(const dx of [-40,40]){
        const y=540+(dx<0?0:23);
        rect(g,x+dx-2,474,4,y-474,'#2d1d2a');
        glow(g,x+dx,y,98,'#f680285f');
        oval(g,x+dx,y,29,41,linear(g,y-35,y+38,'#de4420','#ffca56'));
        rect(g,x+dx-16,y-42,32,7,'#542334');rect(g,x+dx-16,y+36,32,6,'#572834');
        rect(g,x+dx-3,y+42,6,30,'#ab3420');
      }
    }
  }

  // Decoration follows the projected mesh, including during a quarter turn.
  // Sampling the neighboring cells avoids the screen-space "sliding sticker"
  // effect on long or tall boards. It never enters the movement model.
  function crest(g,grid,theme){
    const rows=grid.length-1,cols=grid[0].length-1;
    const size=Math.min(rows,cols)*.304;
    function project(u,v){
      const x=cols*.5+u*size,y=rows*.5+v*size;
      const i=Math.floor(x),j=Math.floor(y),a=grid[j],b=grid[j+1];
      const dx=x-i,dy=y-j;
      const component=k=>(a[i][k]*(1-dx)+a[i+1][k]*dx)*(1-dy)+(b[i][k]*(1-dx)+b[i+1][k]*dx)*dy;
      return [component(0),component(1)];
    }
    const center=project(0,0);
    // Extreme close-ups can put an entire side behind the clipping plane.
    if(center[0]<-W||center[1]<-H||center[0]>W*2||center[1]>H*2)return;
    function ring(r,n,phase=0){
      const loop=[];
      for(let i=0;i<=n;i++){
        const a=TAU*i/n+phase;loop.push(project(Math.cos(a)*r,Math.sin(a)*r));
      }
      shape(g,loop,null,theme.ink,2);
    }
    g.save();g.globalAlpha*=.28;g.lineJoin='round';
    ring(1,64);ring(.957,64);ring(.3,28);ring(.15,20);
    const petals=theme.id==='snow'?6:8;
    for(let i=0;i<petals;i++){
      const a=i*TAU/petals,c=Math.cos(a),s=Math.sin(a);
      const p=(x,y)=>project(x*c-y*s,x*s+y*c);
      const arm=(pts,w=2)=>shape(g,pts.map(([x,y])=>p(x,y)),null,theme.ink,w);
      if(theme.id==='bamboo'){
        arm([[.29,0],[.4,-.13],[.62,-.17],[.76,-.09],[.91,0],[.76,.09],[.62,.17],[.4,.13],[.29,0]]);
        arm([[.3,0],[.66,0],[.84,0]]);
      }else if(theme.id==='snow'){
        arm([[.15,0],[.94,0]],3);
        for(const r of [.53,.77])arm([[r+.12,.15],[r,0],[r+.12,-.15]]);
        arm([[.47,0],[.27,.27],[.23,.4]]);
      }else if(theme.id==='aether'){
        arm([[.28,-.12],[i%2?.64:.9,0],[.28,.12]]);
        arm([[.4,-.05],[1.04,0],[.4,.05]]);
      }else{
        arm([[.28,0],[.51,-.17],[.53,-.09],[.71,-.12],[.62,-.06],[.92,0],[.62,.06],[.71,.12],[.53,.09],[.51,.17],[.28,0]]);
      }
      arm([[.975,-.05],[1.09,0],[.975,.05],[.89,0],[.975,-.05]]);
    }
    if(theme.id==='aether'){ring(.71,4);ring(.71,4,Math.PI/4);}
    if(theme.id==='snow'){ring(.47,3);ring(.47,3,Math.PI);}
    g.restore();
  }
  function board(g,grid,rim,theme,lines){
    g.save();
    const edge=rim.map(([x,y])=>[x,y+38]);
    shape(g,edge,theme.edge,theme.rim+'72',3);
    // Draw the whole thickness as one path to avoid seams between cells.
    g.beginPath();
    for(let i=1;i<rim.length;i++){
      g.moveTo(...rim[i-1]);g.lineTo(...rim[i]);g.lineTo(...edge[i]);g.lineTo(...edge[i-1]);g.closePath();
    }
    draw(g,theme.edge);
    shape(g,edge,null,theme.rim+'61',2);
    shape(g,rim,linear(g,357,1090,theme.top,theme.base));
    g.save();g.clip();
    const bottom=grid.length-1,right=grid[0].length-1;
    g.beginPath();
    for(let z=0;z<bottom;z++){
      const a=grid[z],b=grid[z+1];
      for(let i=z%2;i<right;i+=2){
        g.moveTo(...a[i]);g.lineTo(...a[i+1]);g.lineTo(...b[i+1]);g.lineTo(...b[i]);g.closePath();
      }
    }
    draw(g,theme.ink+'09');
    crest(g,grid,theme);
    g.globalAlpha*=lines/100;
    g.beginPath();
    for(const row of grid){
      g.moveTo(...row[0]);for(let i=1;i<=right;i++)g.lineTo(...row[i]);
    }
    for(let i=0;i<=right;i++){
      g.moveTo(...grid[0][i]);for(let z=1;z<=bottom;z++)g.lineTo(...grid[z][i]);
    }
    draw(g,null,theme.rim+'c2',2);
    g.restore();
    shape(g,rim,null,theme.rim,3);
    g.restore();
  }
  // Fixed choices keep battle documents small and the effect behind the
  // characters. Motion, randomness and pixel generation all belong to Rust.
  const atmospheres=Object.freeze([
    ['snow_m','雪落',105,1.4,0.24,0.86,'all'],
    ['firefly','萤火',46,1.25,-0.18,0.74,'center'],
    ['maple','飘枫',32,1.45,0.42,0.75,'all'],
    ['constellation','星座连线',42,1.15,0.26,0.7,'top'],
    ['aurora','极光飘带',154,1,0.1,0.76,'top'],
    ['paper_crane','千纸鹤',12,1.05,0.25,0.76,'top'],
    ['sakura','落樱',61,1.3,0.32,0.85,'all'],
    ['fireworks','夏夜花火',112,0.92,0.08,0.95,'top'],
    ['rain_m','细雨',165,1.1,-0.26,0.95,'all'],
  ].map(([id,name,amount,size,wind,speed,area])=>Object.freeze({id,name,amount,size,wind,speed,area})));
  function atmosphere(g,style,frame){
    if(!style?.atmosphere)return;
    const item=atmospheres.find(x=>x.id===style.atmosphere);
    if(!item||!MW.Rules?.particleFrame)return;
    const power=[25,50,75,100].includes(style.atmospherePower)?style.atmospherePower:75;
    g.save();
    try{
      g.globalAlpha*=power/100;
      MW.Rules.particleFrame(g,1920,1080,item.id,item.amount,item.size,item.wind,frame*item.speed,776,item.area);
    }finally{g.restore();}
  }
  MW.BattleScenery=Object.freeze({catalog,resolve,paint,board,thumb,atmospheres,atmosphere});
})(window.MW);
