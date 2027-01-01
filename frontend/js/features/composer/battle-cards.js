/* 工程数据库和单场排演共用卡片编辑、导入和试播。保存位置与撤销栈由调用方决定。 */
(function(MW){
  'use strict';
  const {BattlePanels:P,BattleDocument:B}=MW.Features.Composer;
  const seqOrder=(a,b)=>a.name.localeCompare(b.name,'zh-CN',{numeric:true});
  function create({box,s,fps,read,publish,tell,setBusy,signal}){
    const sound=MW.BattleSound.player();
    let demoFrame=0,redrawDemo=null,closePicker=null;
    const q=sel=>box.querySelector(sel);
    const currentCard=()=>read()[s.tab][s.tab==='cast'?s.member:s.skillIndex];
    function mutate(fn,options){const copy=structuredClone(read());fn(copy);publish(copy,options);}
    function stopDemo(){sound.stop();cancelAnimationFrame(demoFrame);demoFrame=0;redrawDemo=null;}
    // Preview even an unassigned skill, but never give it to a real actor or change HP.
    function demo(){
      stopDemo();
      const log=read(),skill=currentCard(),preset=MW.BattlePresets.get(skill.preset);
      const {board,plan}=B.audition(log,skill,fps,preset),el=q('#btDemo'),canvas=el.querySelector('canvas'),slider=el.querySelector('input');
      el.hidden=false;slider.max=String(plan.total-1);q('#btForm').scrollTop=0;
      const g=canvas.getContext('2d');g.setTransform(1/3,0,0,1/3,0,0);
      function draw(n){
        g.clearRect(0,0,1920,1080);
        const missing=new Set(),scene=MW.BattleScene.draw(g,board,n,fps,missing);
        slider.value=String(n);el.querySelector('output').textContent=missing.size?'缺少序列图':!scene.active?'准备 / 收招':`${{cast:'释放',flight:'途中',hit:'命中'}[scene.stage]} · 第 ${preset?n+1:scene.frame+1} 帧`;
      }
      redrawDemo=()=>draw(+slider.value);
      slider.oninput=()=>{sound.stop();cancelAnimationFrame(demoFrame);demoFrame=0;redrawDemo();};
      const start=performance.now();
      function tick(now){
        const n=Math.max(0,Math.floor((now-start)*fps/1000));
        if(n>=plan.total){sound.stop();demoFrame=0;draw(plan.items[0].hit);return;}
        if(n!==+slider.value)draw(n);sound.sync(plan,n);demoFrame=requestAnimationFrame(tick);
      }
      draw(0);sound.sync(plan,0);demoFrame=requestAnimationFrame(tick);
    }
    function filterCards(){
      const term=s.find.trim().toLocaleLowerCase();let count=0;
      for(const card of box.querySelectorAll('.bt-items .bt-card:not(.bt-add)')){
        card.hidden=!card.querySelector('b').textContent.toLocaleLowerCase().includes(term);
        if(!card.hidden)count++;
      }
      q('#btNoCards').hidden=!!count;
    }
    function revealChildOnly(box,el,horizontal=false){
      if(!box||!el)return;
      const b=box.getBoundingClientRect(),r=el.getBoundingClientRect();
      if(horizontal){if(r.left<b.left)box.scrollLeft+=r.left-b.left-4;else if(r.right>b.right)box.scrollLeft+=r.right-b.right+4;}
      else if(r.height<=b.height){if(r.top<b.top)box.scrollTop+=r.top-b.top-4;else if(r.bottom>b.bottom)box.scrollTop+=r.bottom-b.bottom+4;}
    }
    function cards(opts={}){
      // 重画库/表单前记下滚动位置：同页签/同一张卡重绘时原位保持，杜绝“先归零再追选中项”的跳动
      const prevItems=q('.bt-items'),prevForm=q('#btForm'),prevDrawer=q('#btDrawer');
      const itemPos=prevItems&&s._cardsTab===s.tab?[prevItems.scrollLeft,prevItems.scrollTop]:null;
      const cardKey=[s.drawer,s.member,s.skillIndex,s.tab].join('|');
      const formPos=prevForm&&s._cardsKey===cardKey?[prevForm.scrollLeft,prevForm.scrollTop]:null;
      const drawerPos=prevDrawer&&s._cardsKey===cardKey?[prevDrawer.scrollLeft,prevDrawer.scrollTop]:null;
      s._cardsTab=s.tab;s._cardsKey=cardKey;
      const log=read();stopDemo();
      s.member=Math.min(s.member,log.cast.length-1);s.skillIndex=Math.min(s.skillIndex,log.skills.length-1);
      s.index=Math.min(s.index,Math.max(0,(currentCard()[s.phase]?.length||0)-1));
      box.toggleAttribute('data-drawer',s.drawer);
      q('#btLibrary').innerHTML=P.library(log,s);q('#btForm').innerHTML=s.drawer?P.card(log,s):'';
      filterCards();q('#btFind').oninput=e=>{s.find=e.target.value;filterCards();};
      const items=q('.bt-items');
      if(items&&itemPos){items.scrollLeft=itemPos[0];items.scrollTop=itemPos[1];}
      const form=q('#btForm'),drawer=q('#btDrawer');
      if(form&&formPos){form.scrollLeft=formPos[0];form.scrollTop=formPos[1];}
      if(drawer&&drawerPos){drawer.scrollLeft=drawerPos[0];drawer.scrollTop=drawerPos[1];}
      // 只有非鼠标点选（如套用预设/新增定位）才显式滚动到选中项，且只滚自己的容器
      if(opts.reveal){
        revealChildOnly(items,q('.bt-items [aria-pressed=true]'));
        revealChildOnly(q('.bt-strip'),q('.bt-strip [aria-pressed=true]'),true);
      }
    }
    function updateRow(){
      if(!s.drawer)return;
      const row=q('.bt-items [aria-pressed=true]'),a=currentCard();
      row.querySelector('b').textContent=a.name;filterCards();
      if(s.tab==='cast')row.querySelector('small').textContent=`HP ${a.hp}　·　${a.skillIds.length} 个技能`;
    }
    function pickPortrait(adding){
      const id=adding?null:currentCard().id;
      closePicker=MW.Features.Composer.BattlePortraitPicker.open({adding,current:adding?'':currentCard().src,apply(src,name){
        if(signal.aborted||!box.isConnected||s.page!=='cards'||s.tab!=='cast')return;
        try{
          if(adding){s.owner=0;changeList(true,false,{src,name});}
          else if(currentCard().id===id)mutate(copy=>{copy.cast[s.member].src=src;});
        }catch(err){tell(err.message,true);cards();}
      }});
    }
    function changeList(add,withOwner=false,art=null){
      const log=read();s.find='';
      const cast=s.tab==='cast',items=log[s.tab],id=B.nextId(items),index=cast?s.member:s.skillIndex;
      const copy=structuredClone(log);
      if(add&&cast){
        const base=art.name.replace(/[\x00-\x1f\x7f]/g,'').trim()||`角色 ${id}`;
        let name=[...base].slice(0,24).join('');
        for(let n=2;items.some(a=>a.name===name);n++){
          const suffix=` ${n}`;name=[...base].slice(0,24-suffix.length).join('')+suffix;
        }
        copy.cast.push({id,name,hp:100,src:art.src,skillIds:[]});
        if(copy.lineup){
          copy.cast=B.positionCast(copy,new Map(copy.cast.slice(0,-1).map(a=>[a.id,[a.x,a.z]])));
          // 未布阵时让新角色能用于手写剧本。已有战斗中新加的人只候场。
          if(s.setup&&!s.setup.locked&&!log.moves.length)copy.lineup.push(id);
        }
      }else if(add){
        copy.skills.push({id,name:`技能 ${id}`,style:'pulse',frames:[]});
        if(withOwner)copy.cast[s.member].skillIds.push(id);
      }else{
        const [gone]=copy[s.tab].splice(index,1);
        if(cast&&copy.lineup){
          copy.lineup=copy.lineup.filter(n=>n!==gone.id);
          if(copy.lineup.length<2)copy.lineup.push(copy.cast.find(a=>!copy.lineup.includes(a.id)).id);
        }else if(!cast)for(const a of copy.cast)a.skillIds=a.skillIds.filter(n=>n!==gone.id);
      }
      if(cast)s.member=add?items.length:0;else s.skillIndex=add?items.length:0;
      s.index=0;s.phase='frames';s.drawer=add;publish(copy);if(add)q('#btName').select();
    }
    function sequence(cmd){
      const {phase,index:i,skillIndex}=s;
      mutate(copy=>{
        const skill=copy.skills[skillIndex],seq=skill[phase];
        if(cmd==='clearFrames')seq.length=0;
        else if(cmd==='dropFrame')seq.splice(i,1);
        else {const j=i+(cmd==='framePrev'?-1:1);[seq[i],seq[j]]=[seq[j],seq[i]];s.index=j;}
        if(!seq.length&&phase==='frames')skill.style=MW.BattlePresets.get(skill.preset)?.style||'pulse';
      });
    }
    async function importFiles(el){
      const log=read(),files=[...el.files].sort(seqOrder);if(!files.length)return;
      const cast=s.tab==='cast',phase=s.phase,old=currentCard()[phase]?.length||0;
      if(files.length>(cast?1:60-old)||files.some(f=>!/^image\/(png|jpeg|webp)$/.test(f.type)||f.size>16*1024*1024))throw Error('请选择 PNG、JPEG 或 WebP，每张不超过 16 MB，每段最多 60 帧。');
      const total=log.skills.reduce((n,k)=>n+P.phases.reduce((v,[key])=>v+(k[key]?.length||0),0),0);
      if(!cast&&total+files.length>240)throw Error('全部技能的序列帧加起来不能超过 240 张。');
      if(MW.Atelier.practicing)throw Error('练习副本只用内置图片，请在自己的工程里导入。');
      const paths=[];setBusy(true);box.inert=true;
      try{
        for(const file of files){
          if(signal.aborted)return;tell(`正在导入 ${paths.length+1} / ${files.length}…`);paths.push(await MW.Casting.store(file));
        }
        if(signal.aborted)return;
        mutate(copy=>{
          if(cast)copy.cast[s.member].src=paths[0];
          else {const k=copy.skills[s.skillIndex];(k[phase]??=[]).push(...paths);if(phase==='frames')k.style='frames';s.index=old;}
        });
      }finally{setBusy(false);if(!signal.aborted)box.inert=false;}
    }
    async function change(el){
      if(el.id==='btFiles')return importFiles(el);
      const {btHeld,btGive}=el.dataset;
      if(!btHeld&&!btGive&&!['btName','btHp','btPortrait','btStyle','btSkillSound','btTeam','btFaceCamera'].includes(el.id))return;
      if(!el.checkValidity())throw Error('请检查名称和数值。');
      mutate(copy=>{
        const a=copy.cast[s.member],k=copy.skills[s.skillIndex];
        if(btHeld||btGive){
          const owner=btGive?copy.cast.find(x=>x.id===+btGive):a,id=btHeld?+btHeld:k.id;
          owner.skillIds=el.checked?[...owner.skillIds,id]:owner.skillIds.filter(n=>n!==id);
        }
        if(el.id==='btName')(s.tab==='cast'?a:k).name=el.value.trim();
        if(el.id==='btHp')a.hp=+el.value;
        if(el.id==='btFaceCamera')a.faceCamera=el.checked;
        if(el.id==='btTeam')a.team=el.value;
        if(el.id==='btPortrait')a.src=el.value;
        if(el.id==='btSkillSound'){
          if(el.value)k.sound=el.value;else delete k.sound;
        }
        if(el.id==='btStyle'&&el.value!=='preset'){
          k.style=el.value;
          if(k.style!=='frames'){
            k.frames=[];delete k.preset;delete k.fxScale;delete k.fxX;delete k.fxY;
          }
        }
      },{partial:!['btPortrait','btStyle','btSkillSound','btTeam'].includes(el.id)});
    }
    function click(b,cmd,value,id){
      if(cmd==='presets'){
        stopDemo();
        const log=read(),edit=value==='edit'?currentCard().id:0,owner=value==='actor'?currentCard().id:0;
        closePicker=MW.Features.Composer.BattlePresetPicker.open({log,fps,edit,owner,apply(options){
          if(signal.aborted||!box.isConnected||s.page!=='cards'||read().skills!==log.skills)
            throw Error('卡库已切换，请重新选择技能预设。');
          const {copy,index}=MW.BattlePresets.prepare(log,options);
          const previous={...s};
          Object.assign(s,{tab:'skills',owner,skillIndex:index,drawer:true,find:'',phase:'frames',index:0});
          try{publish(copy);cards({reveal:true});}catch(err){Object.assign(s,previous);throw err;}
          tell(edit?'技能卡已更新。已有行动的伤害和镜头不变。':options.owners.length?'已新增技能并分配给勾选的角色。':'已新增技能。勾选角色后即可在战斗中使用。');
        }});
        return;
      }
      if(cmd==='demo')return demo();
      if(cmd==='demoClose'){stopDemo();q('#btDemo').hidden=true;return;}
      if(cmd==='closeCard'){s.drawer=false;cards();return;}
      if(b.dataset.btTab){s.drawer=false;s.find='';s.tab=b.dataset.btTab;s.owner=0;s.index=0;s.phase='frames';cards();return;}
      if(cmd==='item'){s.drawer=true;if(s.tab==='cast')s.member=id;else s.skillIndex=id;s.owner=0;s.phase='frames';s.index=0;cards();return;}
      if(cmd==='newSkill'){s.owner=currentCard().id;s.tab='skills';changeList(true,true);return;}
      if(cmd==='returnRole'){s.tab='cast';s.owner=0;cards();return;}
      if(cmd==='pickPortrait'||cmd==='add'&&s.tab==='cast')return pickPortrait(cmd==='add');
      if(cmd==='add'||cmd==='remove'){s.owner=0;changeList(cmd==='add');return;}
      if(cmd==='phase'){s.phase=value;s.index=0;cards();return;}
      if(cmd==='frame'){s.index=id;cards();return;}
      if(['framePrev','frameNext','clearFrames','dropFrame'].includes(cmd))sequence(cmd);
    }
    return {render:cards,updateRow,click,change,stopDemo,
      pause(){sound.stop();closePicker?.();closePicker=null;cancelAnimationFrame(demoFrame);demoFrame=0;},
      redraw(){if(!demoFrame)redrawDemo?.();}
    };
  }
  MW.Features.Composer.BattleCards={create};
})(window.MW);
