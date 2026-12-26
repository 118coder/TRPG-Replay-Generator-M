/* Property editing: UI selections have stable owner/token/time identities. Each preview is
   rebuilt from the same pre-gesture keys. Only the validated final plan enters history. */
(function(MW){
  'use strict';
  MW.Features.Composer.createKeyWorkbench=function(ctx){
    const {root,E,PT,tools,doc,selection,setSelection,redraw,commit}=ctx;
    const idOf=el=>`${el.dataset.owner}|${el.dataset.token}|${el.dataset.propKey}`;
    const layer=id=>doc().layers.find(l=>l.id===+id);
    const row=(id,tok)=>root.querySelector(`.cm-prop-row[data-prop-row="${CSS.escape(id+':'+tok)}"]`);
    const warn=e=>MW.toast(e.message||String(e),'warn',2300);
    let clipboard=null,part=null,solo=null;
    function resolve(ids,source=null){
      const groups=new Map();
      for(const id of ids){
        const [oid,token,at]=id.split('|'), owner=layer(oid),desc=tools().parseToken(token);
        const track=owner&&desc&&PT.entryOf(owner,desc.prop,desc.paramKey);
        const el=row(oid,token);
        if(!track || !el || el.hidden)throw Error('请展开要编辑的属性轨，或重新选择关键帧');
        if(owner.lock)throw Error('选区包含锁定图层，未改动任何点');
        const key=source?.get(id)||track.keys.find(k=>k.t===+at);
        if(!key)throw Error('所选关键帧已变化，请重新选择');
        if(!groups.has(track))groups.set(track,{owner,token,track,base:track.keys,picked:new Map()});
        groups.get(track).picked.set(+at,key);
      }
      if(!groups.size)throw Error('请先选择属性关键帧');
      return [...groups.values()];
    }
    function prepare(source){
      const items=resolve(source?source.keys():selection(),source);
      const tracks=items.map(({owner,base,picked})=>({start:owner.a,end:owner.b,locked:!!owner.lock,all:base.map(k=>k.t),picked:[...picked.keys()]}));
      return {items,tracks};
    }
    function calculate(batch,options){
      const {moves}=MW.Rules.call('cut.arrange',{...options,tracks:batch.tracks});
      const copy=['duplicate','paste'].includes(options.action), next=new Set();
      const plans=batch.items.map(({owner,base,token,picked},i)=>{
        const map=new Map(moves[i]);
        const keys=copy?base.slice():base.filter(k=>!map.has(k.t));
        for(const [time,t] of map){
          const k=structuredClone(picked.get(time)||base.find(k=>k.t===time));
          if(copy)k.kid=E.newId('key');
          k.t=t;keys.push(k);next.add(`${owner.id}|${token}|${t}`);
        }
        return keys.sort((a,b)=>a.t-b.t);
      });
      return ()=>{batch.items.forEach(({track},i)=>{track.keys=plans[i];});setSelection(next);};
    }
    function arrange(options){
      try{
        const source=options.action==='paste'?clipboard:null;
        if(options.action==='paste'&&!source)throw Error('还没有复制属性点');
        const apply=calculate(prepare(source),options);commit();apply();redraw();
      }catch(e){warn(e);}
    }
    function copy(){
      try{
        const ids=selection(), saved=new Map();
        for(const item of resolve(ids))for(const [t,k] of item.picked)saved.set(`${item.owner.id}|${item.token}|${t}`,structuredClone(k));
        clipboard=saved;MW.toast(`已复制 ${ids.size} 个点，移动播放头后按 Ctrl+V`,'ok',1500);
      }catch(e){warn(e);}
    }
    function copyPart(key,mode){
      part={mode,values:mode==='value'?{v:key.v}:{e:key.e||'平滑',slopeIn:key.slopeIn,slopeOut:key.slopeOut}};
      MW.toast(mode==='value'?'已复制数值，右键目标点粘贴':'已复制缓动，右键目标点粘贴','ok',1400);
    }
    function pastePart(){
      try{
        const groups=resolve(selection());
        if(!part)return;
        for(const {owner,token} of groups){
          const d=tools().propsFor(owner).find(d=>tools().tokenOf(d)===token && d.owner.id===owner.id);
          if(part.mode==='value' && d && (part.values.v<d.min||part.values.v>d.max))throw Error('复制值超过目标属性范围，未修改');
        }
        commit();for(const item of groups)for(const k of item.picked.values()){
          for(const [field,v] of Object.entries(part.values)){if(v==null)delete k[field];else k[field]=v;}
        }
        redraw();
      }catch(e){warn(e);}
    }
    async function scale(anchor){
      const saved=doc(),picked=selection();
      const amount=await MW.native.prompt('时间长度百分比（50 为缩短一半，200 为延长一倍）','150',anchor==='end'?'固定尾点伸缩':'固定首点伸缩');
      if(amount==null||saved!==doc()||picked!==selection())return;
      arrange({action:'scale',anchor,factor:Number(amount)/100});
    }
    function keyMenu(key){
      const n=selection().size;
      return [
        {label:`复制选中 ${n} 点`,kbd:'Ctrl+C',action:copy},
        {label:'按播放头粘贴到原属性轨',kbd:'Ctrl+V',disabled:!clipboard,action:()=>arrange({action:'paste',head:ctx.head()})},
        {label:'时间分布',children:[{label:'两端之间均分所有点',disabled:n<2,action:()=>arrange({action:'space'})},
          ...['start','end'].map(anchor=>({label:`固定${anchor==='start'?'首':'尾'}点伸缩…`,disabled:n<2,action:()=>scale(anchor)}))]},
        {label:'只复制缓动',action:()=>copyPart(key,'ease')},{label:'只复制数值',action:()=>copyPart(key,'value')},
        {label:part?.mode==='value'?'粘贴数值到选点':'粘贴缓动到选点',disabled:!part,action:pastePart},
        {label:'只看选中属性曲线',action:()=>ctx.graph(true)},
        {label:'删除选中属性点',danger:true,kbd:'Delete',action:ctx.remove},
      ];
    }
    function keys(e){
      if(!(e.ctrlKey||e.metaKey)||e.shiftKey||e.altKey)return false;
      const k=e.key.toLowerCase();
      if(k==='c' && !selection().size)clipboard=null;
      if(k==='c' && selection().size)copy();
      else if(k==='v' && clipboard){if(!e.repeat)arrange({action:'paste',head:ctx.head()});}
      else return false;
      e.preventDefault();return true;
    }
    function badge(cls){const tag=document.createElement('div');tag.className=cls;document.body.append(tag);return tag;}
    function tip(d,e,text,bad=false){
      const el=d.tip??=badge('cm-drag-readout');el.textContent=text;el.classList.toggle('blocked',bad);
      el.style.left=Math.max(4,Math.min(innerWidth-el.offsetWidth-6,e.clientX+14))+'px';el.style.top=Math.max(4,e.clientY-36)+'px';
    }
    function drag(d,e,dx){
      const delta=Math.round(dx*(doc().n-1)/Math.max(1,d.rect.width)),clone=d.copy||e.altKey;
      try{
        d.batch??=prepare();
        calculate(d.batch,{action:clone?'duplicate':'move',delta})();
        d.invalid=false;tip(d,e,`${clone?'复制':'移动'} ${selection().size} 点 · ${delta>0?'+':''}${delta} 帧`);
      }catch(err){
        for(const {base,track} of d.batch?.items||[])track.keys=base;
        setSelection(d.keySelection);d.invalid=true;tip(d,e,err.message,true);
      }
    }
    function marquee(d,e){
      const x=Math.min(d.x,e.clientX),y=Math.min(d.y,e.clientY),w=Math.abs(d.x-e.clientX),h=Math.abs(d.y-e.clientY);
      const box=d.box??=badge('cm-key-marquee');Object.assign(box.style,{left:x+'px',top:y+'px',width:w+'px',height:h+'px'});
      const ids=new Set(d.add?d.before:[]);
      for(const el of root.querySelectorAll('.cm-prop-dot[data-prop-key]')){
        const r=el.getBoundingClientRect();if(!r.width||r.right<x||r.left>x+w||r.bottom<y||r.top>y+h)continue;
        const id=idOf(el);if(ids.has(id))ids.delete(id);else ids.add(id);
      }
      d.ids=ids;tip(d,e,`已选 ${ids.size} 个属性点`);
      root.querySelectorAll('.cm-prop-dot[data-prop-key]').forEach(el=>el.classList.toggle('picked',ids.has(idOf(el))));
    }
    function propertyMenu(e){
      const el=e.target.closest('.cm-prop-row');if(!el)return false;
      const input=el.querySelector('[data-track-input]');if(!input)return false;
      const owner=layer(input.dataset.owner),token=input.dataset.token, desc=tools().parseToken(token);
      if(!owner||!desc)return false;
      const record=tools().propsFor(owner).find(x=>x.owner===owner&&tools().tokenOf(x)===token);
      const value=desc.prop?({x:960,y:540,s:100,r:0,o:100})[desc.prop]:Number(record?.def??0);
      const id=el.dataset.propRow;
      MW.showContext(e.clientX,e.clientY,[
        {label:solo===id?'恢复全部属性':'独看这条属性',action:()=>{solo=solo===id?null:id;ctx.timeline();}},
        {label:`仅还原此项到 ${value}（当前帧）`,disabled:!!owner.lock||!Number.isFinite(value),action:()=>{
          if(owner.lock||owner!==layer(owner.id))return;
          commit();ctx.resetValue(owner,desc,value);redraw();
        }},
        {label:'在曲线里定位此项',action:()=>ctx.graph(true,owner.id,token)},
        {label:'粘贴已复制的点到播放头',disabled:!clipboard,action:()=>arrange({action:'paste',head:ctx.head()})},
      ]);return true;
    }
    function applySolo(){
      if(!solo)return;
      const rows=[...root.querySelectorAll('.cm-prop-row')],target=rows.find(r=>r.dataset.propRow===solo);
      if(!target){solo=null;return;}
      const group=target.closest('.cm-sheet');let same=false;
      for(const el of group.children){if(el.matches('.cm-layer-row,.cm-folder-row'))same=false;
        if(el===target)break;if(el.matches('.cm-layer-row'))same=el;}
      if(!same)return;
      for(let el=same.nextElementSibling;el&&!el.matches('.cm-layer-row,.cm-folder-row');el=el.nextElementSibling){if(el.matches('.cm-prop-row'))el.hidden=el!==target;}
      target.classList.add('cm-prop-alone');
      target.querySelector('.cm-prop-name').title='正在独看 · 右键恢复全部属性';
    }
    return {drag,tip,keys,keyMenu,propertyMenu,marquee,applySolo,idOf,reset(){solo=clipboard=part=null;},clearSolo(){solo=null;}};
  };
})(window.MW);
