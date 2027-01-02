/* Layer: feature (composer)
 * Responsibility: Keyframe recording/thinning, transform & effect param setters, scrub preview, trim/move/null ops, view/motion-path drawing, and `draw`/`tick`.
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerKeyframes(ctx) -> { recBegin, recEnd, recThin, recKey, select, keyframe, setTrackValue, setFxParamValue, applyScrubPreview, bindScrub, removeBaseKey, checkNullRemoval, removeNull, moveLayer, trim, applyView, drawMotionPath, draw, tick }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerKeyframes(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, A, E, PT, Scrub, aeOps, current, desk,
      here, inspector, motion, now, play, remember, render, root,
      seek, stop, view, clipTracks, keepDraft, key, propsTools, sync,
      timeline,
      $,
      clamp,
    } = ctx;

    function recBegin(){
      if(!st.doc||st.page!=='edit'||!$('#cmCanvas'))return MW.toast('先在演出台编辑页载入草稿，再录制关键帧','warn');
      if(st.rec)return recEnd();
      stop();st.loop=false;$('[data-cm="loop"]')?.classList.remove('on');
      st.rec={touched:new Set(),uniq:new Set()};
      play();
      MW.toast('录制中：直接在预览窗口拖动元件，位置/缩放/旋转会随播放头写入关键帧；播放结束或再点一次自动保存并精简','ok',4600);
      sync();
    }
    function recEnd(){
      if(!st.rec)return;
      const {touched,uniq}=st.rec;st.rec=null;
      stop();
      const before=uniq.size;let after=before;
      if(PT&&touched.size&&MW.Rules?.ready){
        const rule=(k,a)=>MW.Rules.call(k,a);
        const TOL={x:3,y:3,s:2,r:2,o:2};
        let removed=0;
        for(const l of st.doc.layers){
          if(!touched.has(l.id))continue;
          for(const p of PT.TRANSFORM){
            const tr=PT.entryOf(l,p,null);
            if(tr&&tr.keys.length>2)removed+=recThin(tr,TOL[p],rule);
          }
        }
        after=before-removed;
      }
      MW.toast(after<before?`录制完成：捕捉 ${before} 点自动精简为 ${after} 个关键帧（${touched.size} 个图层），效果不变`:(before?`录制完成：${after} 个关键帧写入 ${touched.size} 个图层`:'录制已停止：没有捕捉到元件操作'),before?'ok':'warn',4200);
      queueMicrotask(()=>{if(st.active&&st.doc&&st.page==='edit')render();});
    }
    /** 删掉冗余中间关键帧：逐个尝试移除内部键，移除后按同一插值器采样对比，误差都在容差内才删；
     *  删除后若「平滑」缓动复现不了原轨迹，再尝试把合并段改成「匀速」验证（等速手绘段可大幅合并）；
     *  首尾键保留，效果不变。 */
    function recThin(track,tol,rule){
      if(!track||!Array.isArray(track.keys)||track.keys.length<3)return 0;
      let removed=0,progress=true;
      while(progress){
        progress=false;
        const keys=track.keys;
        for(let i=1;i<keys.length-1;i++){
          const a=keys[i-1],b=keys[i],c=keys[i+1];
          const oldE=a.e;
          let done=false;
          for(const mode of [oldE,'匀速']){
            a.e=mode;
            let ok=true;
            for(let s=1;s<=7;s++){
              const t=Math.round(a.t+(c.t-a.t)*s/8);
              const keep=keys.filter(k=>k!==b);
              const diff=Math.abs(PT.evalTrack(track,t,rule)-PT.evalTrack({keys:keep},t,rule));
              if(!(diff<=tol)){ok=false;break;}
            }
            if(ok){keys.splice(i,1);removed++;done=true;progress=true;break;}
          }
          if(!done)a.e=oldE;
          if(progress)break;
        }
      }
      return removed;
    }
    /** 录制打点：把图层指定属性在实时帧写成逐属性关键帧；同一帧重复写入自动合并（setKey 覆盖）。 */
    function recKey(l,values,t){
      if(!st.rec||!l||l.lock||!PT)return;
      t=clamp(Math.round(t??here(l)),l.a,l.b-1);
      for(const [p,v] of Object.entries(values)){
        if(!Number.isFinite(v))continue;
        if(!PT.has(l,p,null))propsTools().seed({kind:'prop',owner:l,prop:p},t);
        PT.setKey(l,p,null,t,v,undefined,E.newId);
        st.rec.touched.add(l.id);st.rec.uniq.add(l.id+'|'+p+'@'+t);
      }
      st.dirty=true;
    }
    function select(l,at){
      if(!l)return;st.selectedPropKeys.clear();stop();st.selected=l.id;st.selectedIds=new Set([l.id]);
      if(st.doc&&(l.parent||0)!==st.compScope&&MW.Containers.enabled(l,st.doc))st.compScope=l.parent||0;
      st.head=at==null?here(l):clamp(Math.round(at),l.a,l.b-1);inspector();timeline();sync();MW.Atelier.drawer();
      $(`[data-row="${l.id}"]`)?.scrollIntoView({block:'nearest',inline:'nearest'});
    }
    function keyframe(l,values={},at=here(l)){
      if(PT){
        const base={};
        for(const [key,value] of Object.entries(values)){
          if(PT.has(l,key,null))PT.setKey(l,key,null,at,value,undefined,E.newId);
          else base[key]=value;
        }
        values=base;
        if(!Object.keys(values).length&&Object.keys(base).length===0&&arguments[1]&&Object.keys(arguments[1]).length)return E.pose(l,at);
      }
      const k=(E.basePose?E.basePose(l,at):E.pose(l,at));
      if(!l.keys.some(x=>x.t===at)&&l.keys.length>=4096)throw Error('最多 4096 个关键帧');Object.assign(k,values);E.setKey(l,k);st.head=at;return k;
    }
    function setTrackValue(owner,tr,number){
      if(!owner||owner.lock||!tr)return;
      if(tr.kind==='prop'){
        if(PT.has(owner,tr.prop,null))PT.setKey(owner,tr.prop,null,here(owner),number,undefined,E.newId);
        else if(propsTools().isAnimated({kind:'prop',owner,prop:tr.prop}))keyframe(owner,{[tr.prop]:number});
        else {for(const k of owner.keys)k[tr.prop]=number;if(!owner.keys.length)E.setKey(owner,E.numKey(now()));}
      }else{
        const desc={kind:'param',owner,paramKey:tr.paramKey};
        if(PT.has(owner,null,tr.paramKey))PT.setKey(owner,null,tr.paramKey,here(owner),number,undefined,E.newId);
        else if(propsTools().isAnimated(desc)){const k=keyframe(owner);(k.v??={})[tr.paramKey]=number;}
        else {for(const k of owner.keys)if(k.v){delete k.v[tr.paramKey];if(!Object.keys(k.v).length)delete k.v;}owner.p=owner.p||{};owner.p[tr.paramKey]=String(number);}
      }
    }
    function setFxParamValue(f,key,value,numeric){
      if(!f||f.lock)return;
      if(numeric){
        if(PT&&PT.has(f,null,key))PT.setKey(f,null,key,here(f),value,undefined,E.newId);
        else if(E.pose(f,here(f)).v?.[key]!=null){const k=keyframe(f);k.v[key]=value;}
        else f.p[key]=String(value);
      }else f.p[key]=String(value);
    }
    function applyScrubPreview(el,val){
      if(!st.doc||el.closest('#cmRack'))return;
      const l=current();
      if(el.hasAttribute('data-track-input')){
        const owner=st.doc.layers.find(x=>x.id===+el.dataset.owner),tr=propsTools().parseToken(el.dataset.token);
        if(!owner||owner.lock||!tr)return;
        if(!st.rec)stop();
        if(st.rec&&tr.kind==='prop')recKey(owner,{[tr.prop]:val});else setTrackValue(owner,tr,val);
        sync();return;
      }
      if(el.hasAttribute('data-fx-param')){
        const [fid,key]=String(el.dataset.fxParam).split(':');const f=st.doc.layers.find(x=>x.id===+fid);
        if(!f||f.lock)return;if(!st.rec)stop();setFxParamValue(f,key,val,true);sync();return;
      }
      if(!l||l.lock)return;
      if(el.hasAttribute('data-pose')&&el.dataset.pose!=='e'){
        if(st.rec)recKey(l,{[el.dataset.pose]:val});else{stop();keyframe(l,{[el.dataset.pose]:val});}
        sync();return;
      }
      if(el.hasAttribute('data-param')){if(!st.rec)stop();setFxParamValue(l,el.dataset.param,val,true);sync();return;}
    }
    let scrubBound=false;
    function bindScrub(){
      if(scrubBound||!Scrub)return;scrubBound=true;
      Scrub.bind(root,{
        begin(){remember();st.scrubActive=true;},
        preview(el,v){applyScrubPreview(el,v);},
        end(){st.scrubActive=false;st.skipNextRemember=true;},
        done(){st.scrubActive=false;st.skipNextRemember=false;keepDraft();}
      });
    }
    function removeBaseKey(owner,key){
      if(!st.doc?.layers.includes(owner)||owner.lock||!owner.keys.includes(key))return;
      if(owner.keys.length<=1)return MW.toast('至少保留一个基础关键帧','warn');
      stop();remember();owner.keys.splice(owner.keys.indexOf(key),1);render();
    }
    function checkNullRemoval(l){
      if(st.doc.layers.some(x=>(x.parent===l.id||x.target===l.id)&&x.lock))throw Error('请先解锁空对象的子层和关联效果');
    }
    function removeNull(l){
      // 空对象只是父级控制点，删除时把成员交还上一级，绝不能连同成员一起删除。
      for(const child of st.doc.layers)if(child.parent===l.id)child.parent=l.parent||0;
      st.doc.layers=st.doc.layers.filter(x=>x!==l&&x.target!==l.id);
    }
    function moveLayer(l,delta){
      delta=clamp(delta,-l.a,st.doc.n-l.b);l.a+=delta;l.b+=delta;l.keys.forEach(k=>k.t+=delta);(l.flipKeys||[]).forEach(k=>k.t+=delta);if(PT)PT.shift(l,delta);
    }
    function trim(l,a,b){
      a=clamp(Math.round(a),0,st.doc.n-1);b=clamp(Math.round(b),a+1,st.doc.n);
      const x=E.pose(l,a),y=E.pose(l,b-1),before=l.keys.some(k=>k.t<a),after=l.keys.some(k=>k.t>=b);
      E.trimFlipKeys(l,a,b);
      l.keys=l.keys.filter(k=>k.t>=a&&k.t<b);if(before)E.setKey(l,x);if(after)E.setKey(l,y);
      clipTracks(l,a,b);
      if(['视频','音效'].includes(l.type))l.p.in=String(Math.max(0,(+l.p.in||0)+(a-l.a)*(+l.p.rate||1)/st.doc.fps));
      l.a=a;l.b=b;
    }
    function applyView(){
      const stage=$('#cmStage');if(stage)stage.style.transform=`translate(${view.x}px,${view.y}px) scale(${view.zoom})`;
      const tag=$('#cmViewZoom');if(tag)tag.textContent=Math.round(view.zoom*100)+'%';
    }
    function drawMotionPath(l){
      const svg=$('#cmMotionPath');if(!svg)return;
      if(!l||l.lock||l.type==='音效'||l.type==='场景'){svg.innerHTML='';return;}
      const times=new Set();
      if(Array.isArray(l.keys))for(const k of l.keys)times.add(k.t);
      if(PT&&PT.eachTrack)PT.eachTrack(l,(track,prop)=>{if((prop==='x'||prop==='y')&&track?.keys)for(const k of track.keys)times.add(k.t);});
      if(times.size<2){svg.innerHTML='';return;}
      const sorted=[...times].sort((a,b)=>a-b);
      const pts=sorted.map(t=>{const k=E.pose(l,t);return [+(+k.x).toFixed(1),+(+k.y).toFixed(1)];});
      const d=pts.map((p,i)=>(i?'L':'M')+p[0]+' '+p[1]).join(' ');
      svg.innerHTML=`<path d="${d}"/><circle cx="${pts[0][0]}" cy="${pts[0][1]}" r="5"/><circle cx="${pts[pts.length-1][0]}" cy="${pts[pts.length-1][1]}" r="5"/>`;
    }
    function draw(){
      if(!st.active||st.page==='rack'||st.page==='templates'||!st.doc||!$('#cmCanvas'))return;
      applyView();
      const cv=$('#cmCanvas'),ctx=cv.getContext('2d');
      const [rawStageDoc,stageHead]=desk.display(st.doc,st.head);
      const stageDoc=st.bypassLayerId?{...rawStageDoc,layers:rawStageDoc.layers.map(x=>x.id===st.bypassLayerId?{...x,hidden:true}:x)}:rawStageDoc;
      let result;
      if(st.previewRes<1){
        if(!st.previewBuf){st.previewBuf=document.createElement('canvas');st.previewBuf.width=1920;st.previewBuf.height=1080;st.previewBufCtx=st.previewBuf.getContext('2d');}
        const tw=Math.max(320,Math.round(1920*st.previewRes)),th=Math.max(180,Math.round(1080*st.previewRes));
        if(cv.width!==tw||cv.height!==th){cv.width=tw;cv.height=th;}
        result=E.render(st.previewBufCtx,stageDoc,stageHead,st.playing);
        motion.annotation(st.previewBufCtx,result,st.playing);
        ctx.clearRect(0,0,tw,th);ctx.imageSmoothingEnabled=true;ctx.drawImage(st.previewBuf,0,0,tw,th);
      }else{
        if(cv.width!==1920||cv.height!==1080){cv.width=1920;cv.height=1080;}
        result=E.render(ctx,stageDoc,stageHead,st.playing);
        motion.annotation(ctx,result,st.playing);
      }
      if(st.splitCompare&&!st.bypassLayerId){
        const spLayerId=st.splitCompare.layerId;
        if(rawStageDoc.layers.some(x=>x.id===spLayerId)){
          if(!st.splitBuf){st.splitBuf=document.createElement('canvas');st.splitBuf.width=1920;st.splitBuf.height=1080;}
          const sg=st.splitBuf.getContext('2d');
          const ungraded={...rawStageDoc,layers:rawStageDoc.layers.map(x=>x.id===spLayerId?{...x,hidden:true}:x)};
          sg.clearRect(0,0,1920,1080);E.render(sg,ungraded,stageHead,st.playing);
          const sx=Math.round(cv.width*Math.max(0.05,Math.min(0.95,st.splitCompare.pos)));
          ctx.save();ctx.beginPath();ctx.rect(0,0,sx,cv.height);ctx.clip();
          ctx.drawImage(st.splitBuf,0,0,cv.width,cv.height);ctx.restore();
          ctx.save();ctx.fillStyle='rgba(255,255,255,0.92)';ctx.fillRect(sx-1,0,2,cv.height);
          ctx.fillStyle='rgba(12,16,24,0.68)';ctx.font='600 18px sans-serif';
          if(sx>72)ctx.fillText('原图',Math.max(12,sx-54),30);
          if(cv.width-sx>72)ctx.fillText('调色',sx+12,30);
          ctx.restore();
        }
      }
      A.releaseVideos();const owner=current()?.target?st.doc.layers.find(l=>l.id===current().target):current();
      st.boxes=result.boxes.filter(b=>(st.doc.layers.find(l=>l.id===b.id)?.parent||0)===(owner?.parent||0));
      const box=st.boxes.find(b=>b.id===st.selected),frame=$('#cmSelection'),l=current();
      frame.hidden=st.playing||!box||l.lock||l.type==='场景';
      if(!frame.hidden){
        Object.assign(frame.style,{left:box.x/19.2+'%',top:box.y/10.8+'%',width:box.w/19.2+'%',height:box.h/10.8+'%',transform:`translate(-50%,-50%) rotate(${box.rot}rad)`});
        const ancEl=$('#cmAnchor');
        if(ancEl){
          const k=E.pose(l,st.head),sc=Math.max(0.01,(k.s||100)/100),ax=box.anchor?.x||0,ay=box.anchor?.y||0;
          const px=box.w>0?50+(ax*sc*(l.flip?-1:1)/box.w)*100:50;
          const py=box.h>0?50+(ay*sc*(l.flipY?-1:1)/box.h)*100:50;
          ancEl.style.left=px+'%';ancEl.style.top=py+'%';
        }
      }
      desk.paint(result.boxes,st.playing,st.drag);drawMotionPath(l);
      st.dirty=false;
    }
    function tick(time,external){
      if(!st.active||st.page==='rack'||st.page==='templates'||!st.doc||!$('#cmCanvas'))return;
      if(st.playing){
        const wa=aeOps?.getWorkArea(st.doc),lo=wa?wa.in:0,hi=wa?wa.out:st.doc.n,span=Math.max(1,hi-lo);
        const elapsed=Math.max(0,(time-st.origin)*st.doc.fps*st.playSpeed/1000);
        if(elapsed>=span&&(!st.loop||st.once)){st.once=false;seek(hi-1);}
        else{st.head=lo+Math.floor(elapsed%span);sync();}
      }
      if(st.dirty||external)draw();
    }

    return { recBegin, recEnd, recThin, recKey, select, keyframe, setTrackValue, setFxParamValue, applyScrubPreview, bindScrub, removeBaseKey, checkNullRemoval, removeNull, moveLayer, trim, applyView, drawMotionPath, draw, tick };
  }

  MW.Features.Composer.createComposerKeyframes = createComposerKeyframes;
})();
