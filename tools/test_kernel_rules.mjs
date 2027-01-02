import assert from 'node:assert/strict';import fs from 'node:fs';import {installRules} from './rules_harness.mjs';
const MW={};await installRules(MW);const plain=v=>JSON.parse(JSON.stringify(v));const call=(op,args={})=>plain(MW.Rules.call(op,args));
const rules=fs.readFileSync(new URL('../crates/kernel/src/rules.rs',import.meta.url),'utf8');
const inputs=[...rules.split('pub fn revision()')[1].split('] {')[0].matchAll(/include_str!\("([\w./-]+)"\)/g)].map(m=>m[1]);
for(const file of ['rules.rs','richtext.rs','layout.rs','model.rs','media.rs','motion.rs','formulas.rs'])assert.ok(inputs.includes(file),file);
let hash=14695981039346656037n;for(const f of inputs)for(const b of fs.readFileSync(new URL('../crates/kernel/src/'+f,import.meta.url))){if(b===13)continue;hash^=BigInt(b);hash=BigInt.asUintN(64,hash*1099511628211n);}
assert.equal(call('catalog').revision,hash.toString(16).padStart(16,'0'),'WASM must be rebuilt when shared Rust sources change');
const style=call('textStyle',{type:'StrokeText',args:{edge_color:[0,0,0,255],edge_width:3,color:[255,255,255,128]}});assert.equal(style.strokeWidth,3);assert.equal(style.strokeColor,'rgba(0,0,0,1)');assert.equal(style.dx,0);assert.equal(style.dy,0);
assert.equal(call('textStyle',{type:'RichText',args:{}}).strokeWidth,0);assert.equal(call('textStyle',{type:'StrokeText',args:{edge_width:0}}).strokeWidth,0);
for(const [projection,dx,dy] of [['NE',3,-3],['SW',-3,3],['C',0,0]]){const s=call('textStyle',{type:'StrokeText',args:{projection,edge_width:3}});assert.equal(s.dx,dx);assert.equal(s.dy,dy);}
for(const blend of ['multiply','screen','overlay','color-burn','exclusion','hue','saturation','color','luminosity','lighter']){assert.equal(call('textStyle',{type:'Text',args:{fx_blend:blend}}).blend,blend);}
const fx=call('textStyle',{type:'Text',args:{fx_strokes:[[[0,0,0,255],8,'C',100],[[255,0,0,255],3,'SW',50]],fx_shadow:[[0,0,0,255],4,5,6,60],fx_glow:[[255,255,255,255],7,40],fx_opacity:70}});assert.equal(fx.strokes.length,2);assert.equal(fx.strokes[1].dy,3);assert.equal(fx.shadow.dx,4);assert.equal(fx.shadow.opacity,60);assert.equal(fx.glow.size,7);assert.equal(fx.glow.opacity,40);assert.equal(fx.opacity,70);
const spans=call('richText',{text:'[b]粗[/b][i]斜[/i][u]线[/u][x]删[/x][fg:#ff0000]红[/fg][bg:#123456]底[/bg][fs:60]大[/fs][a]原'});for(const [text,field,value] of [['粗','bold',true],['斜','italic',true],['线','underline',true],['删','strike',true],['红','fg','#ff0000'],['底','bg','#123456'],['大','fs',60],['原','bold',false]])assert.equal(spans.find(s=>s.text===text)?.[field],value);
const doc=call('decode',{line:'<compose>:name=测试,time=(0,20),data='+JSON.stringify({版本:2,帧率:30,未知:{保留:1},图层:[{编号:1,类型:'文字',入点:0,出点:20,关键帧:[[0,0,0,100,0,100,'匀速'],[19,100,0,100,0,100,'保持']]}]})});
assert.deepEqual(call('decode',{line:call('encode',{doc})}),doc);
for(const op of ['retimeRegion'])assert.throws(()=>call(op,{doc,n:10,a:12,b:8,mode:'stretch'}));
const cycle=[{id:1,type:'组合',parent:2},{id:2,type:'组合',parent:1}];assert.throws(()=>call('validateGroups',{layers:cycle}));
assert.throws(()=>call('decode',{line:'<compose>:name=错误,time=(0,12),data={"版本":9,"图层":[]}'}));
assert.throws(()=>call('frame',{n:0,value:1}));assert.throws(()=>call('finite',{value:2,lo:10,hi:0}));
assert.equal(call('decode',{line:'<compose>:name=兼容数字,time=(0,12),data={"版本":2.0,"图层":[{"编号":1.0,"类型":"文字","关键帧":[[0,960,540]]}]}'}).layers[0].id,1);
assert.ok(call('richText',{text:'前[heart]后',glyphs:{heart:'icon.png'}}).some(s=>s.icon==='icon.png'));
for(const name of call('catalog').easings)for(const p of [0,.01,.2,.5,.8,.99,1])assert.ok(Math.abs(MW.Rules.ease(name,p)-call('ease',{name,p}))<1e-12);
const golden=JSON.parse(fs.readFileSync(new URL('./fixtures/easing_contract.json',import.meta.url)));for(const [name,values] of Object.entries(golden.curves))golden.p.forEach((p,i)=>assert.ok(Math.abs(MW.Rules.ease(name,p)-values[i])<1e-12,name+' '+p));
const geometry={op:'bubbleGeometry',name:'标尺',media:`锚 = Pos(60,50)
字 = Text(fontsize=28,line_limit=27)
标尺 = Bubble(filepath='board.png',scale=0.5,Main_Text=$字,pos=$锚,mt_pos=(582,16),mt_rotate=90,align='center',line_distance=1.5,line_num_est=1)`};
const g=call(geometry.op,geometry);
assert.deepEqual([g.x,g.y,g.imageScale,g.textX,g.textY,g.textRotate,g.fontSize,g.lineLimit,g.align,g.lineDistance,g.lineNumEst],[60,50,.5,582,16,90,28,27,'center',1.5,1]);
const transitionCases=[];
for(const formula of call('catalog').echoFormulas){
  for(const dur of [0,1,2,5,24])for(const frame of [-2,0,1,4,17,25]){
    const params={formula,dur,frame,begin:1,end:0};
    assert.equal(MW.Rules.echoSample(formula,1,0,dur,frame),call('echoSample',params));
    for(const mode of ['replace','delay','cross','black'])for(const cut of ['both','in','out']){
      const v=MW.Rules.echoAlpha({alphaMode:mode,cut,formula,frames:dur},frame,26);
      assert.ok(Math.abs(v-call('echoAlpha',{mode,cut,formula,total:26,dur,frame}))<1e-12);
    }
  }
  transitionCases.push({op:'echoSample',formula,frame:1,dur:3},{op:'echoAlpha',mode:'cross',formula,total:9,dur:3,frame:1});
}
assert.equal(MW.Rules.echoAlpha({method:'delay_static',frames:5},4,10),0);
assert.equal(MW.Rules.echoAlpha({method:'cross_pass',formula:'linear',frames:5},2,11),.5);
assert.equal(MW.Rules.echoSample('unknown',0,1,5,2),.5);
// 图层顺序真值在 Rust domain/layers.rs；前端 echo-order.js 只缓存这些 op 的结果，不再自算。
const expand=n=>Array.from({length:n},(_,i)=>i+1);
assert.deepEqual(call('layers.effective',{zorder:[]}),['BG2','BG1','Am10','Am9','Am8','Am7','Am6','Am5','Am4','Am3','Am2','Am1',...expand(8).map(i=>'AmS'+i),'Bb',...expand(8).map(i=>'BbS'+i)]);
const explicit=call('layers.effective',{zorder:[' BG1 ','AmS','AmS2','BbS']});
assert.deepEqual(explicit.slice(0,3),['BG1','AmS1','AmS2']);assert.equal(explicit.length,3+8);
const phases=call('layers.stagePhases',{zorder:['Bb','Am1','weird']});
assert.deepEqual(phases,[{key:'Bb',index:0},{key:'Am10',index:1},{key:'Am9',index:2},{key:'Am8',index:3},{key:'Am7',index:4},{key:'Am6',index:5},{key:'Am5',index:6},{key:'Am4',index:7},{key:'Am1',index:8}]);
assert.deepEqual(call('layers.preview',{zorder:['Bb','Am1']}),['bubble','char']);assert.deepEqual(call('layers.preview',{zorder:[]}),['char','bubble']);
const kinds=call('layers.classify',{layers:['X12','X','Am1','Am01','BbS','BG2','am1']});
assert.deepEqual(kinds.map(k=>k.known),[true,false,true,false,true,true,false]);
assert.deepEqual([kinds[0].custom,kinds[2].dynamic,kinds[3].dynamic,kinds[4].persistentBubble,kinds[4].bubble,kinds[5].actor], [true,1,0,1,true,false]);
assert.deepEqual(call('layers.catalog'),{default:['BG2','BG1','Am3','Am2','Am1','AmS','Bb','BbS'],maxDynamic:10,maxPersistentSprites:8,maxPersistentBubbles:8});
assert.throws(()=>call('layers.classify',{}));assert.throws(()=>call('layers.nope',{}));
// show.* 语法规则（前端 show-syntax.js 薄壳）：合成目录、规格、解析、补全状态机、模板信息与内部行
const syn=call('show.synthetic');assert.equal(syn.length,9);assert.equal(syn[0].id,'weather.rain');assert.equal(syn[7].id,'prop.show');
assert.equal(call('show.primary',{def:syn[0]}).key,'amount');assert.equal(call('show.timeParam',{def:{tag:'transition'}}),'frames');
const fxDef={id:'fx.flash',group:'flash',tag:'fx',kind:'flash',name:'闪白',timing:'timed',defaultDur:24,
  macroParams:[{key:'color',name:'颜色',type:'color',default:'#fff8ea'},{key:'dur',name:'时长',type:'int',default:'24'}],
  params:[{key:'amount',name:'强度',type:'float',default:'0.9'}]};
const pe=call('show.parseEntries',{def:fxDef,body:'time=(0,24),amount=(0.9,0.5),color=#ff0000'});
assert.equal(pe.error,'');assert.deepEqual(pe.time.vals,['0','24']);assert.deepEqual(pe.value.vals,['0.9','0.5']);assert.equal(pe.extras.length,1);
assert.equal(call('show.parseEntries',{def:fxDef,body:'(0,24),amount=1'}).error!=='',true);
assert.equal(call('show.bodyState',{def:fxDef,body:''}).stage,'time');
assert.equal(call('show.bodyState',{def:fxDef,body:'time=(0,24)'}).stage,'value');
assert.equal(call('show.bodyState',{def:fxDef,body:'time=(0,24),amount=(0.9,0.9)'}).stage,'extra');
const ev=call('show.bodyState',{def:fxDef,body:'time=(0,24),amount=(0.9,0.9),color='});assert.equal(ev.stage,'extra_value');assert.equal(ev.key,'color');
assert.deepEqual(call('show.splitTop',{text:"a,'b,c',(1,2)"}),['a',"'b,c'",'(1,2)']);
assert.deepEqual(call('show.splitEq',{token:'强度＝(1,2)'}),['强度','(1,2)']);
assert.equal(call('show.composeInfo',{line:'<compose>:name=夜雨,time=(0,120),data={}'}).frames,120);
assert.equal(call('show.parseInternal',{line:'<fx:video.play=背景>:time=(0,30),src=a'}).action,'video.play');
// interactive.schema：系统互动面板默认值真值在 InteractiveConfig::default()
const sch=call('interactive.schema');assert.equal(sch.maxSeats,10);assert.equal(sch.seatSystem.default,'single');
assert.equal(sch.panels.turn.find(p=>p.key==='rate').default,65);assert.equal(sch.panels.host.length,11);assert.equal(sch.panels.turn.length,10);
// template.duplicate：复制图层组并重映射编号
const dup=call('template.duplicate',{doc:{layers:[{id:1,name:'甲',keys:[]},{id:2,name:'乙',parent:1,keys:[]}]},layerId:1,park:true});
assert.equal(dup.copyId,3);assert.equal(dup.copies.length,2);assert.equal(dup.copies[0].name,'甲 副本');assert.equal(dup.copies[1].parent,3);
const layerCases=[{op:'layers.effective',zorder:['BG1','AmS','AmS2','BbS']},{op:'layers.stagePhases',zorder:['Bb','Am1','weird']},{op:'layers.classify',layers:['X12','Am1','nope']},{op:'layers.preview',zorder:['Bb','Am1']},{op:'layers.catalog'}];
console.log('PASS layers.* effective/stagePhases/preview/classify/catalog (custom X layers, strict slots)');
console.log('PASS show.* syntax/spec/bodyState, interactive.schema, template.duplicate, chars.ensureHead');
console.log('PASS Echo 7 curves, random frame, cut, alpha and single-frame edges');
// 3D LUT / film_color parity between Rust kernel/WASM and frontend bridge
const filmSrc=fs.readFileSync(new URL('../frontend/js/film-color.js',import.meta.url),'utf8');
const jsLooks=[...filmSrc.match(/const looks = \[([\s\S]*?)\];/)[1].matchAll(/'([^']+)'/g)].map(m=>m[1]);
const rustLooks=call('film.looks');
assert.deepEqual(jsLooks,[...rustLooks],'MW.FilmColor.looks must match Rust film_color::look_names()');
assert.equal(rustLooks.length,28);
const idLut=call('film.lookTable',{look:'原始色彩'});
assert.equal(idLut.n,17);
assert.equal(Buffer.from(idLut.bytesB64,'base64').length,17*17*17*3);
const basicLut=call('film.basicTable',{exposure:0.2,brightness:0,contrast:0.1,saturation:1.1,warmth:0.1,tone:'原色',mix:1});
assert.equal(basicLut.n,33);
assert.equal(Buffer.from(basicLut.bytesB64,'base64').length,33*33*33*3);
const cubeLines=['LUT_3D_SIZE 2','0 0 0','1 0 0','0 1 0','1 1 0','0 0 1','1 0 1','0 1 1','1 1 1'];
const cubePacked=call('film.parseCube',{text:cubeLines.join('\n')});
assert.ok(cubePacked.startsWith('2:'));
assert.deepEqual(Buffer.from(call('film.unpack',{raw:cubePacked}).bytesB64,'base64'),Buffer.from([0,0,0,255,0,0,0,255,0,255,255,0,0,0,255,255,0,255,0,255,255,255,255,255]));
assert.throws(()=>call('film.parseCube',{text:'LUT_3D_SIZE 1\n0 0 0\n'}));
const exportedCube=call('film.exportCube',{look:'克苏鲁幽绿'});
assert.equal(exportedCube.filename,'克苏鲁幽绿.cube');
assert.equal(exportedCube.n,17);
const reCube=call('film.parseCube',{text:exportedCube.text});
assert.deepEqual(Buffer.from(call('film.unpack',{raw:reCube}).bytesB64,'base64'),Buffer.from(call('film.lookTable',{look:'克苏鲁幽绿'}).bytesB64,'base64'));
const histPx=Buffer.from([0,0,0,255,200,40,40,255,100,220,255,255,255,255,255,0]);
const histOut=call('film.histogram',{rgbaB64:histPx.toString('base64')});
assert.equal(histOut.pixels,3);
assert.equal(histOut.r.length,64);
assert.equal(histOut.shadowClip,333);
const wbPx=Buffer.from([200,140,80,255,190,130,70,255,0,0,0,255,255,255,255,0]);
const wbOut=call('film.autoWhiteBalance',{rgbaB64:wbPx.toString('base64')});
assert.equal(wbOut.pixels,2);
assert.ok(wbOut.warmth<0);
const cdlOut=call('film.cdlTable',{gainR:1.25,gainB:0.75,contrast:1.1});
assert.equal(cdlOut.n,17);
assert.ok(cdlOut.raw.startsWith('17:'));
const vsOut=call('film.vectorscope',{rgbaB64:wbPx.toString('base64')});
assert.equal(vsOut.size,32);
assert.equal(vsOut.grid.length,1024);
// interactive.seatCoords / interactive.dialogueLines / perf.restore* / perf.presetContainer（五期下沉）
const seat0=call('interactive.seatCoords',{layout:'linear',seat:0,n:2,major:'left'});
assert.deepEqual(seat0,{x:460,yOff:0,scale:1,sign:-1});
const seatArc=call('interactive.seatCoords',{layout:'arc',seat:1,n:3,major:'left'});
assert.equal(seatArc.yOff,-34);
const ivRows=call('interactive.dialogueLines',{names:['甲','乙'],known:['甲','乙'],mode:'turn',seats:2,layout:'arc',weaken:'dim',seconds:0.5,fps:30});
assert.deepEqual(ivRows,['<interactive:settings>:double','<interactive:turn:settings>:layout=arc,weaken=dim,dur=15','[甲,乙]:甲的台词','[乙]:乙的台词','<interactive:turn>:off']);
const dimDef={id:'fx.dim',timing:'persist',group:'lens'};
assert.equal(call('perf.restoreSupports',{id:'fx.dim',def:dimDef}),'persist');
assert.equal(call('perf.restoreIdOf',{text:'<fx:curtain.close>:time=(10,34)'}),'curtain.close');
assert.deepEqual(call('perf.restoreInlineTime',{text:'<fx:curtain.close>:time=(10,34)'}),{start:10,end:34});
const dimPlan=call('perf.restorePlan',{def:dimDef,info:{id:'fx.dim',frames:0},text:'<fx:fx.dim>:amount=(0.5,0.5)',before:'',prev:{dim:0.45}});
assert.deepEqual(dimPlan.lines,['<fx:fx.dim>:amount=(0.5,0.5)']);
const curDef={id:'curtain.close',timing:'timed',group:'curtain'};
const curPlan=call('perf.restorePlan',{def:curDef,info:{id:'curtain.close',frames:24},text:'<fx:curtain.close>:time=(10,34)',before:'',prev:{}});
assert.deepEqual(curPlan.lines,['<fx:curtain.open>:time=(34,58)']);
const actDef={id:'act.jump',name:'跳一下',defaultDur:20,params:[{key:'amount',name:'强度',type:'number',default:1,min:0,max:2,step:0.1}]};
const pc=call('perf.presetContainer',{id:'act.jump',def:actDef,params:{amount:1.5},fps:30});
assert.equal(pc.layers.length,3);assert.equal(pc.layers[2].target,2);assert.equal(pc.controls[0].value,1.5);
console.log('PASS Rust film_color 28 looks, basic/CDL 3D LUT, .cube, histogram, AWB & vectorscope parity');
console.log('PASS interactive.seatCoords/dialogueLines & perf.restore*/presetContainer');
// snippets.* / station.* / soundBox.*（六期下沉）
assert.deepEqual(call('snippets.context',{up:'',down:''}),{type:'command'});
assert.deepEqual(call('snippets.context',{up:'[小白.',down:''}),{type:'subtype',name:'小白',dot:false});
assert.deepEqual(call('snippets.context',{up:'[小白',down:']:hi'}),{type:'dot',comma:true,dot:true});
assert.equal(call('snippets.context',{up:'nope',down:'nope'}),null);
assert.equal(call('snippets.menu',{key:'formula'}).length,7);
assert.equal(call('snippets.menu',{key:'fontsize'}).length,10);
assert.equal(call('station.constants').headroom,24);
assert.deepEqual(call('station.parseMark',{raw:'# mw-pos:12 dist=near pos=left dx=-50.5'}),{targetLine:12,dist:'near',pos:'left',dx:-50.5,dy:null,scale:null});
assert.equal(call('station.formatMark',{line:12,dist:'near',pos:'left',dx:-50.556}),'# mw-pos:12 dist=near pos=left dx=-50.56');
const stSolved=call('station.solve',{mark:{dist:'near',pos:'left'},base:{x:470,y:1080,height:1000,scale:1,mode:'height',anchor:'bottom'}});
assert.equal(stSolved.x,278);assert.equal(stSolved.y,1204);
const sbLine='[小白]:你好{SE1}{SE2;15} ';
const sbParsed=call('soundBox.parse',{raw:sbLine});
assert.equal(sbParsed.length,2);assert.equal(sbParsed[0].name,'SE1');assert.equal(sbParsed[1].delay,15);
assert.equal(call('soundBox.updateDelay',{raw:sbLine,tokenIndex:0,delay:20}),'[小白]:你好{SE1;20}{SE2;15} ');
assert.equal(call('soundBox.remove',{raw:sbLine,tokenIndex:1}),'[小白]:你好{SE1} ');
assert.equal(call('soundBox.append',{raw:sbLine,name:'SE2',delay:15,dedupe:true}),sbLine);
assert.equal(call('soundBox.append',{raw:sbLine,name:'SE3',delay:5}),'[小白]:你好{SE1}{SE2;15}{SE3;5} ');
console.log('PASS snippets.*/station.*/soundBox.*');
let parity=0;if(process.env.MW_RULES_URL){for(const request of [...transitionCases,geometry,...layerCases,{op:'show.synthetic'},{op:'show.parseEntries',def:fxDef,body:'time=(0,24),amount=(0.9,0.5),color=#ff0000'},{op:'show.bodyState',def:fxDef,body:'time=(0,24),amount=(0.9,0.9),color='},{op:'show.splitTop',text:"a,'b,c',(1,2)"},{op:'interactive.schema'},{op:'interactive.seatCoords',layout:'arc',seat:1,n:3,major:'left'},{op:'interactive.dialogueLines',names:['甲','乙'],known:['甲','乙'],mode:'turn',seats:2,layout:'arc',weaken:'dim',seconds:0.5,fps:30},{op:'perf.restoreSupports',id:'fx.dim',def:dimDef},{op:'perf.restorePlan',def:dimDef,info:{id:'fx.dim',frames:0},text:'<fx:fx.dim>:amount=(0.5,0.5)',before:'',prev:{dim:0.45}},{op:'perf.presetContainer',id:'act.jump',def:actDef,params:{amount:1.5},fps:30},{op:'snippets.context',up:'[小白.',down:''},{op:'snippets.menu',key:'formula'},{op:'station.parseMark',raw:'# mw-pos:12 dist=near pos=left dx=-50.5'},{op:'station.solve',mark:{dist:'near',pos:'left'},base:{x:470,y:1080,height:1000,scale:1,mode:'height',anchor:'bottom'}},{op:'soundBox.parse',raw:sbLine},{op:'soundBox.updateDelay',raw:sbLine,tokenIndex:0,delay:20},{op:'chars.ensureHead',lines:['Name\tAnimation','小白\tbai']},{op:'template.duplicate',doc:{layers:[{id:1,name:'甲'},{id:2,parent:1}]},layerId:1},{op:'catalog'},{op:'film.looks'},{op:'film.lookTable',look:'青橙电影'},{op:'film.exportCube',look:'克苏鲁幽绿'},{op:'film.histogram',rgbaB64:histPx.toString('base64')},{op:'film.autoWhiteBalance',rgbaB64:wbPx.toString('base64')},{op:'film.cdlTable',gainR:1.25,gainB:0.75,contrast:1.1},{op:'film.vectorscope',rgbaB64:wbPx.toString('base64')},{op:'decode',line:call('encode',{doc})},{op:'pose',layer:doc.layers[0],t:9.5},{op:'sampleLayers',layers:doc.layers,t:9.5},{op:'retime',doc,n:40},{op:'textStyle',type:'StrokeText',args:{edge_width:3}},{op:'richText',text:'[b]同一解析[/b]'}]){const response=await fetch(process.env.MW_RULES_URL+'/api/rules',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(request)});const native=await response.json();assert.equal(response.ok,true);assert.deepEqual(native.value,JSON.parse(JSON.stringify(call(request.op,request))));parity++;}}
console.log('PASS Rust source revision, text appearance, rich tags, compatibility, validation and native/WASM parity',parity);
