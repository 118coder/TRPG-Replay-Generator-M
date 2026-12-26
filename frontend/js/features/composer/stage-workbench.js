/* Stage-only projections: previews never replace the document, selection, or history. */
(function(MW){
  'use strict';
  MW.Features.Composer.createStageWorkbench=function(ctx){
    const {root,E,doc,selected,picked,head,current,PT,make,defs,panels,ops}=ctx;
    const $=s=>root.querySelector(s), byId=id=>doc()?.layers.find(l=>l.id===id);
    let solo=0,preview=null,timer=null,over=null,boxes=[],reference='canvas';
    const scopes=new Map();
    function clearHover(){
      clearTimeout(timer);over=null;
      if(preview){preview=null;ctx.mark();}
    }
    function reset(){clearHover();solo=0;scopes.clear();boxes=[];}
    function target(raw,l){
      if(!/^mw-(?:motion|mine|user-preset|preset):/.test(raw))return '';
      const token=raw.slice(raw.indexOf(':')+1),id=raw.startsWith('mw-mine:')?ctx.item(+token)?.effectId:token;
      const def=defs().get(id);
      if(!id)return '预设已失效';
      if(id.startsWith('transform.flip')||def?.tag==='title'||def?.sample)return '';
      if(l?.lock)return `「${l.name}」已锁定，请解锁后再拖入`;
      if(id.startsWith('act.')||['camera.focus','fx.mask'].includes(id))return ['角色','常驻立绘'].includes(l?.type)?'':'需要角色或常驻立绘图层';
      if(['cine.eyelid','fx.bgblur'].includes(id))return l?.type==='场景'?'':'需要场景图层';
      if(l?.type==='音效'||(l?.type==='效果'&&l.fx!=='adjust.layer'))return '需要画面图层，请拖到角色、场景、视频或文字上';
      if(!l&&(/^mw-(?:motion|user-preset):/.test(raw)||def?.tag==='color'))return '请先选中可编辑的画面图层';
      return '';
    }
    function hover(el){
      const raw=el.dataset.fxpDrag||'mw-preset:'+el.dataset.presetDrag;
      const cur=current(),owner=cur?.target?byId(cur.target):cur;
      if(target(raw,owner))return;
      const d=structuredClone(doc()),l=d.layers.find(x=>x.id===owner?.id),at=head();
      const id=raw.slice(raw.indexOf(':')+1);
      let t=at;
      if(raw.startsWith('mw-motion:')){
        const keys=panels.motionKeys(id,d.fps,E.pose(l,at));
        for(const step of keys){
          t=MW.clamp(at+step.dt,l.a,l.b-1);
          const k={...E.basePose(l,t),...step.values,t,kid:E.newId('key')};
          for(const [name,v] of Object.entries(step.values))if(PT.has(l,name,null))PT.setKey(l,name,null,t,v,step.e,E.newId);
          if(step.e)k.e=step.e;E.setKey(l,k);
        }
        t=Math.round((at+t)/2);
      }else if(raw.startsWith('mw-user-preset:')){
        const preset=ctx.preset(id);if(!preset)return;
        ctx.applyPreset(d,l,preset);
      }else if(/^mw-(adjust|memory):/.test(raw)){
        const adj=make(d,'效果','',0,d.n,'adjust.layer');
        if(raw.startsWith('mw-memory:'))Object.assign(adj.p,{saturation:'55',exposure:'0.3',blur:'0',glow:'12'});
      }else{
        const item=raw.startsWith('mw-mine:')?ctx.item(+id):null,fx=item?.effectId||id,def=defs().get(fx);
        const layer=ctx.insert(d,l,def?.tag==='title'||def?.sample?'文字':'效果',fx,item?.params,at);
        if(layer.b>at+1)t=Math.min(layer.b-1,at+Math.max(1,Math.round((layer.b-at)*.36)));
      }
      preview={doc:d,time:t,source:doc()};ctx.mark();
    }
    const rowSelector='[data-fxp-drag],[data-preset-drag]';
    root.addEventListener('pointerover',e=>{
      const el=e.target.closest(rowSelector);if(!el||over===el||e.buttons||!ctx.ready())return;
      clearHover();over=el;
      timer=setTimeout(()=>{if(over===el&&el.isConnected&&ctx.ready())try{hover(el);}catch{clearHover();}},220);
    });
    root.addEventListener('pointerout',e=>{if(over&&!over.contains(e.relatedTarget))clearHover();});
    for(const type of ['pointerdown','dragstart','click','keydown'])root.addEventListener(type,clearHover,true);
    window.addEventListener('blur',clearHover);
    function display(source,t){
      if(preview&&(preview.source!==source||!over?.isConnected||!ctx.ready()))clearHover();
      let frame=preview?.doc||source;
      if(solo){
        if(!byId(solo))solo=0;
        else{
          const keep=new Set([solo]);
          for(let i=0;i<frame.layers.length;i++){
            const n=keep.size;for(const l of frame.layers)if(keep.has(l.parent)||keep.has(l.target))keep.add(l.id);
            if(n===keep.size)break;
          }
          let parent=byId(solo)?.parent;while(parent&&!keep.has(parent)){keep.add(parent);parent=byId(parent)?.parent;}
          frame={...frame,layers:frame.layers.map(l=>keep.has(l.id)?l:{...l,hidden:true})};
        }
      }
      return [frame,preview?.time??t];
    }
    function size(b){const c=Math.abs(Math.cos(b.rot||0)),s=Math.abs(Math.sin(b.rot||0));return {w:c*b.w+s*b.h,h:s*b.w+c*b.h};}
    function paint(all,playing,drag){
      boxes=all;const label=$('#cmViewState');if(!label)return;
      label.hidden=!(solo||preview);label.textContent=preview?'临时预览 · 移开恢复':solo?'退出独显 · '+byId(solo)?.name:'';
      const bound=$('#cmMultiBound'),ids=picked(),bs=all.filter(b=>ids.includes(b.id));
      bound.hidden=playing||bs.length<2||!!preview;if(bound.hidden)return;
      const a=Math.min(...bs.map(b=>b.x-size(b).w/2)),b=Math.max(...bs.map(b=>b.x+size(b).w/2));
      const y=Math.min(...bs.map(b=>b.y-size(b).h/2)),z=Math.max(...bs.map(b=>b.y+size(b).h/2));
      Object.assign(bound.style,{left:a/19.2+'%',top:y/10.8+'%',width:(b-a)/19.2+'%',height:(z-y)/10.8+'%'});
      bound.textContent=drag?.offset||`${bs.length} 层`;
    }
    function hitMenu(x,y,e){
      const hits=boxes.slice().reverse().filter(b=>{
        const dx=x-b.x,dy=y-b.y,c=Math.cos(b.rot),s=Math.sin(b.rot);
        return Math.abs(dx*c+dy*s)<=b.w/2&&Math.abs(dy*c-dx*s)<=b.h/2;
      });
      if(!hits.length)return false;
      MW.showContext(e.clientX,e.clientY,hits.map(b=>{
        const l=byId(b.id),path=[l.name];let p=l.parent;
        while(p&&path.length<7){const g=byId(p);if(!g)break;path.unshift(g.name);p=g.parent;}
        return {label:`${doc().layers.indexOf(l)+1} · ${path.join(' › ')}${l.lock?' · 已锁定':''}`,action:()=>ctx.locate(l,head())};
      }));return true;
    }
    function movable(){
      const ids=picked(),list=ids.map(id=>({b:boxes.find(b=>b.id===id),l:byId(id)}));
      if(list.some(({b,l})=>!b||!l||l.lock||['音效','效果','场景'].includes(l.type)||(l.parent||0)!==(current()?.parent||0)))throw Error('请只选取同组内、可见且未锁定的画面层');
      return list;
    }
    function movePlan(list,offsets){
      return list.map(({b,l,base},i)=>{
        const m=b.parentMatrix?.inverse(),v={...offsets[i],w:0},d=m?m.transformPoint(v):v;
        const k=E.pose(base||l,head()),x=Math.round(k.x+d.x),y=Math.round(k.y+d.y);
        if(!Number.isFinite(x+y)||Math.max(Math.abs(x),Math.abs(y))>9999)throw Error('选区超出可移动范围');
        return {l,values:{x,y}};
      });
    }
    function move(d,x,y){
      try{
        d.set??=movable().map(v=>({...v,base:structuredClone(v.l)}));
        const plan=movePlan(d.set,d.set.map(()=>({x,y})));
        for(const {l,values} of plan)ctx.position(l,values);
        d.offset=`ΔX ${Math.round(x)} · ΔY ${Math.round(y)} px`;d.invalid=false;
      }catch(err){
        for(const {l,base} of d.set||[])Object.assign(l,structuredClone(base));
        d.invalid=true;d.offset=err.message;
      }
    }
    function align(dir){
      const list=movable(),horizontal=['left','cx','right','dx'].includes(dir),mode=({left:'start',right:'end',top:'start',bottom:'end',cx:'center',cy:'center',dx:'distribute',dy:'distribute'})[dir];
      const changes=MW.Rules.call('cut.align',{reference,mode,main:list.findIndex(({l})=>l.id===selected()),extent:horizontal?1920:1080,
        items:list.map(({b})=>({center:horizontal?b.x:b.y,size:horizontal?size(b).w:size(b).h}))});
      if(!changes.some(n=>Math.abs(n)>=.5))return;
      const plan=movePlan(list,changes.map(n=>horizontal?{x:n,y:0}:{x:0,y:n}));
      const old=ctx.snapshot();try{for(const {l,values} of plan)ctx.position(l,values);}catch(err){for(const {l} of plan)Object.assign(l,old.doc.layers.find(v=>v.id===l.id));throw err;}
      ctx.commit(old);ctx.render();
    }
    function compare(title,text,ok='确认应用'){
      const el=document.createElement('dialog');el.className='cm-review-dialog';
      el.innerHTML=`<form method="dialog"><h3>${MW.esc(title)}</h3><p>${MW.esc(text)}</p><div><button value="no" autofocus>取消</button><button value="yes" class="primary" data-review-ok>${MW.esc(ok)}</button></div></form>`;
      document.body.append(el);el.showModal();
      return new Promise(resolve=>el.addEventListener('close',()=>{el.remove();resolve(el.returnValue==='yes');},{once:true}));
    }
    async function relation(children,parent,fn){
      const old=doc(),el=document.createElement('div');el.className='cm-relation';
      el.textContent=children.map(l=>`${l.name}：${byId(l.parent)?.name||'画布'} → ${parent||'画布'}`).join('\n')+'\n新的父级变换会作用于子层。';
      $('#cmViewport')?.append(el);
      try{const value=await fn(el.textContent);return old===doc()&&ctx.active()?value:null;}finally{el.remove();}
    }
    async function nameFor(l,value){
      const all=doc().layers;let name=String(value||'').trim().slice(0,54);
      if(!name||name===l.name)return null;
      const matches=n=>all.filter(x=>x!==l&&x.name===n);
      while(matches(name).length){
        let i=2;const base=name.slice(0,48);while(matches(`${base} ${i}`).length)i++;
        const links=all.filter(x=>x.parent===l.id||x.target===l.id).length;
        const uses=l.src?all.filter(x=>x.src===l.src).length:1;
        const v=await MW.native.prompt(`已有 ${matches(name).length} 个同名层。当前演出共 ${uses} 层用此素材，${links} 个子层或效果按编号关联。本次只改这一层，不改素材库。`,`${base} ${i}`,'建议顺序编号');
        if(v==null||v===l.name)return null;name=String(v).trim().slice(0,54);
      }
      return name||null;
    }
    function issue(d){
      const seen=new Set();
      for(const l of d.layers){
        if(!Number.isSafeInteger(l.id)||l.id<1||seen.has(l.id))return {l,field:'图层编号无效或重复',t:l.a||0};
        seen.add(l.id);
      }
      for(const l of d.layers){
        const fail=(field,t=l.a,token='')=>({l,field,t:Number.isFinite(t)?t:0,token});
        if(!E.types.includes(l.type))return fail('图层类型');
        if(!Array.isArray(l.keys)||!l.keys.length||l.keys.length>4096)return fail('变换关键帧数量');
        if(!(l.a>=0&&l.b<=d.n&&l.b>l.a))return fail('图层入出点');
        const sets=[['变换',l.keys],['翻转',l.flipKeys||[]]];
        PT.eachTrack(l,(tr,prop,key)=>sets.push([prop||key,tr.keys||[],prop?'p:'+prop:'k:'+key]));
        for(const [field,keys,token] of sets){
          const used=new Set();for(const k of keys){
            if(!Number.isInteger(k?.t)||k.t<l.a||k.t>=l.b||used.has(k.t))return fail(field+' · 时间冲突或越界',k?.t,token);
            used.add(k.t);
            for(const [key,value] of Object.entries(k))if(typeof value==='number'&&!Number.isFinite(value))return fail(field+' · '+key,k.t,token||(['x','y','s','r','o'].includes(key)?'p:'+key:''));
          }
        }
      }
      return null;
    }
    function check(){
      if(issue(doc()))diagnose('草稿异常');else if($('#cmIssue'))$('#cmIssue').hidden=true;
    }
    function diagnose(reason){
      const d=doc(),problem=issue(d);const el=$('#cmIssue');if(!el)return;
      const {l,field,t}=problem||{l:current(),field:reason||'未发现异常',t:head()};
      el.hidden=false;el.title=el.textContent=l?`定位：${l.name} · ${field} · ${t} 帧`:`检查：${field}`;
      el.onclick=()=>{if(doc()===d&&l){ctx.locate(l,t,true,problem?.token);MW.toast(`${l.name} · ${field} · ${t} 帧`,'warn',4200);}};
    }
    function ranges(anchor){
      const r=anchor.getBoundingClientRect(),d=doc(),area=ops.getWorkArea(d)||{in:0,out:d.n};
      MW.showContext(r.left,r.bottom,['A','B'].flatMap(k=>{
        const stored=d.extra?.compareAreas?.[k];
        return [{label:`记录 ${k} · ${area.in}–${area.out-1} 帧`,action:()=>{
          if(d!==doc())return;ctx.remember();d.extra??={};(d.extra.compareAreas??={})[k]={...area};ctx.render();}},
          {label:stored?`切到 ${k} · ${stored.in}–${stored.out-1} 帧`:`${k} 未记录`,disabled:!stored,action:()=>{
            if(d!==doc()||!stored)return;ctx.remember();ops.setWorkArea(d,stored.in,stored.out);ctx.seek(stored.in);ctx.render();}}];
      }));
    }
    return {reset,check,issue,scopes,display,paint,target,hitMenu,move,align,relation,nameFor,compare,diagnose,ranges,
      toggle(id){solo=solo?0:id;ctx.mark();ctx.inspector();},get solo(){return solo;},
      get reference(){return reference;},set reference(val){reference=val;}};
  };
})(window.MW);
