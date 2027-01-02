/* Layer: feature (composer)
 * Responsibility: Stage/timeline pointer drag, dblclick, and clip trimming interactions.
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerPointer(ctx) -> { bindPointer }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerPointer(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, E, PT, add, aeOps, aeTools, applyView, commitSnapshot,
      current, desk, draw, here, inspector, keepDraft, key, keyBench,
      keyframe, motion, moveLayer, now, openCompTab, recKey, remember, render,
      root, run, seek, snapshot, stop, sync, timeline, tplPreview,
      trim, view, propsTools, resizeTimeline,
      $,
      clamp,
    } = ctx;

    function bindPointer() {
      root.addEventListener('dblclick',e=>{
        if(e.target.id==='cmResize')return resizeTimeline(0);
        const card=e.target.closest('#cmRack .cr-card');
        if(card&&st.doc){const l=st.doc.layers.find(x=>x.id===+card.dataset.container);if(l){openCompTab(l);return;}}
        const row=e.target.closest('[data-row]');
        if(row&&st.doc&&!e.target.closest('[data-layer-name],[data-cm="expand:"],select,button')){
          const rl=st.doc.layers.find(x=>x.id===+row.dataset.row);
          if(rl&&rl.type==='组合')return run('inside:'+rl.id);
          if(rl&&['角色','常驻立绘','场景','视频','文字'].includes(rl.type)&&tplPreview){
            e.preventDefault();stop();tplPreview.openLayerPicker(st.doc,rl.id,now());return;
          }
        }
        const ruler=e.target.closest('.cm-ruler .cm-track');if(ruler&&!e.target.closest('.sw-beat-label'))motion.marker(atTime(e.clientX,ruler.getBoundingClientRect()));});
      function point(e,rect){return MW.Coordinates.fromClient(rect,e.clientX,e.clientY,1920,1080)||[0,0];}
      function atTime(x,rect){return E.frame((x-rect.left)/rect.width*(st.doc.n-1),st.doc.n);}
      root.addEventListener('pointerdown',e=>{
        if(st.busy||!st.doc||st.drag)return;
        if(((e.button===1||(e.button===0&&(st.spaceDown||aeTools?.tool()==='hand')&&st.page==='edit')))&&e.target.closest('#cmViewport')){
          e.preventDefault();stop();if(st.spaceDown)st.spaceUsed=true;try{document.activeElement?.blur?.();}catch(_){}document.body.classList.add('cm-panning');
          st.drag={mode:'pan',x:e.clientX,y:e.clientY,ox:view.x,oy:view.y,id:e.pointerId,moved:true};return;
        }
        if(e.button===0&&aeTools?.tool()==='zoom'&&st.page==='edit'&&e.target.closest('#cmViewport')){
          e.preventDefault();view.zoom=clamp(view.zoom*(e.altKey?1/1.25:1.25),0.5,4);applyView();return;
        }
        if(e.button!==0)return;
        if(e.target.hasAttribute('data-fx-slider')){remember();return;}
        const propRail=e.target.closest('.cm-prop-track')||(!e.target.closest('button,.cm-clip,.cm-ruler')&&$('.cm-prop-dot')&&e.target.closest('.cm-track[data-id]'));
        if(propRail&&!e.target.closest('.cm-prop-dot[data-prop-key]')){
          e.preventDefault();stop();document.activeElement?.blur();
          st.drag={mode:'keybox',before:new Set(st.selectedPropKeys),add:e.shiftKey,rect:propRail.getBoundingClientRect(),x:e.clientX,y:e.clientY,id:e.pointerId};return;
        }
        if(!e.target.closest('.cm-prop-dot') && e.target.closest('.cm-track,.cm-layer-name,#cmCanvas,[data-handle]')){
          st.selectedPropKeys.clear();
        }
        if(motion.beginGroup(e))return;
        if(e.target.id==='cmResize'){st.drag={mode:'resize',y:e.clientY,h:$('.cm-bottom').offsetHeight,id:e.pointerId};e.preventDefault();return;}
        const handle=e.target.dataset.handle;
        let track=e.target.closest('.cm-track');
        const canvas=handle?$('#cmCanvas'):e.target.closest('#cmCanvas');
        // 播放头/时间尺拖拽：播放头手柄、时间尺、属性空轨与时间轴空白区都可按住拖动；不抢按钮/输入框/左侧图层列。
        if(!track&&!canvas){
          const grip=e.target.closest('#cmScrubGrip');
          const scroller=$('#cmTracks');
          let blank=false;
          if(grip)blank=true;
          else if(scroller&&scroller.contains(e.target)&&!e.target.closest('.cm-label,button,input,select,textarea,.sw-beat-label,.cm-layer-name,.cm-clip,.cm-dot,.cm-prop-dot,.cm-flip-dot')){
            const sr=scroller.getBoundingClientRect();
            blank=!(e.clientX>=sr.left+scroller.clientWidth||e.clientY>=sr.top+scroller.clientHeight);
          }
          if(blank)track=$('.cm-ruler .cm-track');
        }
        if(!track&&!canvas)return;
        e.preventDefault();document.activeElement?.blur();
        if(e.target.closest('#cmScrubGrip')){try{document.activeElement?.blur?.();}catch(_){}}
        // 刚勾选上场、切帧或改姿势时，下一次动画帧可能还没到。命中测试不能用旧图层的边界。
        if(canvas && st.dirty)draw();
        const rect=(track||$('#cmCanvas')).getBoundingClientRect();
        if(!rect.width||!rect.height)return;
        // 录制中画布拖动不暂停播放：拖动期间关键帧按实时播放头连续打点；时间轴等其它操作照旧结束录制
        if(!(st.rec&&canvas))stop();
        let mode,l,k;
        if(canvas&&(e.ctrlKey||e.metaKey)&&desk.hitMenu(...point(e,rect),e))return;
        if(handle){l=current();mode=handle;}else if(canvas){
          const [x,y]=point(e,rect),hits=st.boxes.slice().reverse().filter(b=>{
            const dx=x-b.x,dy=y-b.y,c=Math.cos(b.rot),s=Math.sin(b.rot);
            return Math.abs(dx*c+dy*s)<=b.w/2&&Math.abs(dy*c-dx*s)<=b.h/2&&!st.doc.layers.find(l=>l.id===b.id)?.lock;
          });
          const hit=hits.find(b=>b.id===st.selected&&current()?.type!=='场景')||hits.find(b=>!['场景','视频'].includes(st.doc.layers.find(l=>l.id===b.id)?.type))||hits[0];
          if(!hit)return;l=st.doc.layers.find(l=>l.id===hit.id);if(!l)return;
          const curTool=aeTools?.tool();
          mode=curTool==='rotate'?'rotate':curTool==='anchor'?'anchor':'pose';
        }else if(e.target.closest('#cmWorkArea')){
          const waEl=e.target.closest('#cmWorkArea');
          const waHandle=e.target.dataset.wa;
          const waRect=($('.cm-ruler .cm-track')||waEl.parentElement).getBoundingClientRect();
          const curWa=aeOps?.getWorkArea(st.doc)||{in:0,out:st.doc.n};
          st.drag={mode:waHandle==='in'?'wa-in':waHandle==='out'?'wa-out':'wa-move',rect:waRect,x:e.clientX,y:e.clientY,wa0:{...curWa},moved:false,id:e.pointerId};
          document.body.classList.add('cm-scrubbing');
          return;
        }else if(e.target.closest('.cm-prop-dot[data-prop-key]')){
          const pd=e.target.closest('.cm-prop-dot[data-prop-key]');
          const owner=st.doc.layers.find(x=>x.id===+pd.dataset.owner);
          const parsed=propsTools().parseToken(pd.dataset.token);
          if(!owner||!parsed)return;
          l=owner;st.selected=owner.id;st.selectedIds=new Set([st.selected]);
          const pk=+pd.dataset.propKey,pkey=`${owner.id}|${pd.dataset.token}|${pk}`;
          if(e.shiftKey){if(st.selectedPropKeys.has(pkey))st.selectedPropKeys.delete(pkey);else st.selectedPropKeys.add(pkey);timeline();return;}
          if(!st.selectedPropKeys.has(pkey)){st.selectedPropKeys=new Set([pkey]);}
          if(owner.lock){timeline();sync();return;}
          k=pk;mode='propdot';
          st.drag={mode,rect,start:now(),x:e.clientX,y:e.clientY,l,k,copy:e.altKey,time:pk,moved:false,id:e.pointerId};
          document.body.classList.add('cm-scrubbing');
          return;
        }else{
          l=st.doc.layers.find(l=>l.id===+track.dataset.id);
          const dot=e.target.closest('[data-key],[data-flip-key]');k=dot?+(dot.dataset.key??dot.dataset.flipKey):null;
          mode=dot?(dot.dataset.flipKey!==undefined?'flipdot':'dot'):e.target.dataset.trim||(e.target.closest('.cm-clip')?'move':'seek');
          if(l?.lock&&mode!=='seek')mode='locked';
        }
        if(l)st.selected=l.id;
        const time=canvas?now():k??atTime(e.clientX,rect);
        const start=now();
        if(!canvas&&l&&(mode==='move'||mode==='seek')&&['角色','常驻立绘','场景','视频','文字','组合'].includes(l.type)){
          const ts=performance.now();
          if(st.lastClipTap.id===l.id&&ts-st.lastClipTap.t<420&&Math.hypot(e.clientX-st.lastClipTap.x,e.clientY-st.lastClipTap.y)<10){
            st.lastClipTap={id:0,t:0,x:0,y:0};st.drag=null;stop();
            if(l.type==='组合')run('openPrecomp:'+l.id);
            else if(tplPreview)tplPreview.openLayerPicker(st.doc,l.id,now());
            return;
          }
          st.lastClipTap={id:l.id,t:ts,x:e.clientX,y:e.clientY};
        }
        st.drag={mode,rect,start,copy:e.altKey,stageStart:canvas&&point(e,rect),box:canvas&&st.boxes.find(b=>b.id===l?.id),x:e.clientX,y:e.clientY,l,k,base:l&&structuredClone(l),time,moved:false,id:e.pointerId};
        if(mode==='seek')document.body.classList.add('cm-scrubbing');
        // 按下时尚不知道是单击还是拖动。时间尺/空白即刻定位，片段、裁边和点等松手再判定。
        // 录制中画布按下不做 seek（seek 会 stop 打断播放）：拖动期间播放头继续走，关键帧按实时帧写入。
        if(canvas||mode==='seek'){if(!(st.rec&&canvas))seek(l&&canvas?clamp(time,l.a,l.b-1):time);if(l)timeline();}
        motion.fine(st.drag);
      });
      window.addEventListener('pointermove',e=>{
        const d=st.drag;if(!d||d.id!==e.pointerId||!st.active)return;
        if(d.mode==='pan'){view.x=d.ox+e.clientX-d.x;view.y=d.oy+e.clientY-d.y;applyView();return;}
        if(d.mode==='resize'){root.style.setProperty('--cm-height',clamp(d.h+d.y-e.clientY,148,Math.max(150,root.clientHeight-270))+'px');return;}
        const {mode,l,base,rect}=d,dx=e.clientX-d.x,dy=e.clientY-d.y,t=atTime(e.clientX,rect);
        if(mode==='seek'){seek(t,false);return;}
        if(mode==='keybox'){
          if(!d.moved&&Math.abs(dx)+Math.abs(dy)<3)return;
          d.moved=true;keyBench.marquee(d,e);return;
        }
        if(mode==='locked'){if(Math.abs(dx)+Math.abs(dy)>=3)d.moved=true;return;}
        if(!d.moved){
          if(Math.abs(dx)+Math.abs(dy)<3)return;
          d.before=snapshot();d.keySelection=new Set(st.selectedPropKeys);d.moved=true;
        }
        const delta=motion.delta(d,e,dx);
        if(mode==='wa-in'||mode==='wa-out'||mode==='wa-move'){
          const dt=Math.round(dx*st.doc.n/Math.max(1,rect.width));
          const {in:a0,out:b0}=d.wa0;
          if(mode==='wa-in')aeOps?.setWorkArea(st.doc,clamp(a0+dt,0,b0-1),b0);
          else if(mode==='wa-out')aeOps?.setWorkArea(st.doc,a0,clamp(b0+dt,a0+1,st.doc.n));
          else {const len=b0-a0,na=clamp(a0+dt,0,st.doc.n-len);aeOps?.setWorkArea(st.doc,na,na+len);}
          timeline();sync();return;
        }
        if(mode==='propdot'&&PT){keyBench.drag(d,e,dx);timeline();sync();return;}
        if(mode==='anchor'){
          const rt=st.rec?here(l):d.time;
          const p=E.pose(base,rt),sc=Math.max(0.01,(p.s||100)/100),rad=p.r*Math.PI/180;
          const vx=dx*1920/rect.width,vy=dy*1080/rect.height;
          const lx=(vx*Math.cos(rad)+vy*Math.sin(rad))/(sc*(l.flip?-1:1));
          const ly=(-vx*Math.sin(rad)+vy*Math.cos(rad))/(sc*(l.flipY?-1:1));
          const a0=base.extra?.anchor||{x:0,y:0};
          l.extra={...(l.extra||{}),anchor:{x:Math.round((a0.x||0)+lx),y:Math.round((a0.y||0)+ly)}};
          st.rec?recKey(l,{x:Math.round(p.x+vx),y:Math.round(p.y+vy)},rt):keyframe(l,{x:Math.round(p.x+vx),y:Math.round(p.y+vy)},rt);
          sync();st.dirty=true;return;
        }
        if(['scale','rotate','nw','n','ne','e','se','s','sw','w'].includes(mode)){
          const rt=st.rec?here(l):d.time;
          const p=d.box||E.pose(base,rt),[x,y]=point(e,$('#cmCanvas').getBoundingClientRect()),[x0,y0]=d.stageStart;
          const key=E.pose(base,rt);
          const ratio=Math.hypot(x-p.x,y-p.y)/Math.max(1,Math.hypot(x0-p.x,y0-p.y));
          const angle=Math.atan2(y-p.y,x-p.x)-Math.atan2(y0-p.y,x0-p.x);
          const vals=mode==='rotate'?{r:clamp(Math.round(key.r+Math.atan2(Math.sin(angle),Math.cos(angle))*180/Math.PI),-3600,3600)}:{s:clamp(Math.round(key.s*ratio),1,1000)};
          st.rec?recKey(l,vals,rt):keyframe(l,vals,rt);
        }else if(mode==='pose'&&st.selectedIds.size>1){
          desk.move(d,dx*1920/rect.width,dy*1080/rect.height);
        }else if(mode==='pose'){
          const rt=st.rec?here(l):d.time;
          const p=E.pose(base,rt),m=d.box?.parentMatrix?.inverse(),v={x:dx*1920/rect.width,y:dy*1080/rect.height,w:0},move=m?m.transformPoint(v):v;
          if(Number.isFinite(move.x)&&Number.isFinite(move.y)){
            const vals={x:clamp(Math.round(p.x+move.x),-9999,9999),y:clamp(Math.round(p.y+move.y),-9999,9999)};
            st.rec?recKey(l,vals,rt):keyframe(l,vals,rt);
          }
        }else{
          Object.assign(l,structuredClone(base));
          if(mode==='move')moveLayer(l,delta);
          else if(mode==='dot'||mode==='flipdot'){
            const track=mode==='dot'?l.keys:l.flipKeys,copy=d.copy||e.altKey,key=track.find(k=>k.t===d.k),to=d.k+delta;
            d.invalid=!key||to<l.a||to>=l.b||track.some(k=>k.t===to&&(copy||k!==key))||(copy&&track.length>=4096);
            keyBench.tip(d,e,d.invalid?'目标冲突或越界 · 不覆盖':`${copy?'复制':'移动'} · ${delta} 帧`,d.invalid);
            if(!d.invalid){if(copy)track.push({...key,t:to,kid:E.newId('key')});else key.t=to;track.sort((a,b)=>a.t-b.t);}
          }else if(mode==='a')trim(l,Math.min(l.a+delta,l.b-1),l.b);
          else trim(l,l.a,l.b+delta);
        }
        timeline();sync();
      });
      function endDrag(e){if(st.drag&&(e?.pointerId==null||e.pointerId===st.drag.id)){const d=st.drag;motion.clearFine();st.drag=null;document.body.classList.remove('cm-panning','cm-scrubbing');if(d.mode==='pan'||d.mode==='resize')return;
        d.tip?.remove();
        if(d.mode==='keybox'){
          d.box?.remove();
          if(e?.type==='pointerup'){
            if(d.moved){st.selectedPropKeys=d.ids;const id=+([...(d.ids||[])].at(-1)||'').split('|')[0];
              if(id){st.selected=id;st.selectedIds=new Set([id]);inspector();}}
            else{if(!d.add)st.selectedPropKeys.clear();seek(atTime(d.x,d.rect),false);}
          }else st.selectedPropKeys=d.before;
          timeline();sync();return;
        }
        if(d.invalid)MW.toast('未移动：目标冲突、被锁定或超出范围','warn');
        if(!d.moved&&e?.type==='pointerup'&&['move','dot','flipdot','propdot','locked'].includes(d.mode))seek(clamp(d.time,d.l.a,d.l.b-1),false);
        if(d.before){
          if(e?.type!=='pointerup'){
            ({doc:st.doc,selected:st.selected,selectedIds:st.selectedIds,head:st.head,instance:st.instance,selectedTemplate:st.selectedTemplate,savedState:st.savedState}=d.before);
            st.selectedPropKeys=d.keySelection;render();return;
          }
          const original=d.l?d.before.doc.layers.find(l=>l.id===d.l.id):d.before.doc.extra?.workArea;
          if(!d.invalid && (d.set?d.set.some(({l,base})=>JSON.stringify(l)!==JSON.stringify(base)):d.mode==='propdot'?d.batch?.items.some(item=>JSON.stringify(item.track.keys)!==JSON.stringify(item.base)):
              JSON.stringify(d.l||st.doc.extra?.workArea)!==JSON.stringify(original))){
            commitSnapshot(d.before);keepDraft();
          }
        }
        if(d.mode==='wa-in'||d.mode==='wa-out'||d.mode==='wa-move'){if(d.moved)render();return;}
        if(d.mode==='propdot'){render();return;}
        if(d.mode==='seek'){motion.scrubbed(d.start,now());inspector();sync();return;}
        render();if(d.moved&&d.mode==='pose')motion.learn(2,d.l);
      }}
      for(const event of ['pointerup','pointercancel','blur'])window.addEventListener(event,endDrag);
    }

    return { bindPointer };
  }

  MW.Features.Composer.createComposerPointer = createComposerPointer;
})();
