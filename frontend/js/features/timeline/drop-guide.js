/* One resolver for the drag ribbon, the lock/replacement summary and the drop. */
(function(MW){
  'use strict';
  MW.Features.Timeline.dropGuide=ctx=>{
    const {scroll,content,lanes,frameToX,xToFrame,expandedNodes,TrackState,render,clearDropHint,showDropHint,dropLibraryAsset}=ctx;
    const LD=MW.LibraryDrop, q=(id)=>lanes.querySelector(`.tl-lane[data-lane="${CSS.escape(id)}"]`);
    let auto=null,timer=0,loop=0,point=null,band=null,note=null,hover='';
    const wanted={bg:'bg',bgm:'music',sfx:'sfx',video:'video',cast:'layer:AmS1',bubble:'layer:BbS1'};
    function cleanup(){
      clearDropHint();band?.remove();note?.remove();band=note=null;
      for(const el of lanes.querySelectorAll('.tl-affected'))el.classList.remove('tl-affected');
    }
    function restore(){
      clearTimeout(timer);timer=0;hover='';
      if(!auto)return;
      if(auto.value==null)expandedNodes.delete(auto.key);else expandedNodes.set(auto.key,auto.value);
      auto=null;render();
    }
    function clear(){cleanup();cancelAnimationFrame(loop);loop=0;point=null;restore();}
    function expand(key,row){
      if(auto&&row){let parent=row;while(parent&&!parent.dataset.group)parent=parent.previousElementSibling;if(parent?.dataset.group===auto.key||auto.key==='root')return;}
      if(key===hover)return;restore();hover=key;
      if(!key||row?.getAttribute('aria-expanded')!=='false')return;
      timer=setTimeout(()=>{
        timer=0;if(!point||key!==hover)return;
        auto={key,value:expandedNodes.get(key),x:point.x,y:point.y};
        expandedNodes.set(key,true);render();paint(point);
      },420);
    }
    // A collapsed group near the viewport edge competes with auto-scroll. Keep
    // its header under a stationary pointer through the expand/reflow cycle.
    function anchored(p){return !!auto&&Math.hypot(auto.x-p.x,auto.y-p.y)<4;}
    function resolve(p){
      const {x,y,pick}=p,frame=MW.clamp(xToFrame(x-content.getBoundingClientRect().left),0,MW.S.tl.totalFrames);
      const anchor=anchored(p)&&lanes.querySelector(`.tl-lane[data-group="${CSS.escape(auto.key)}"]`);
      const row=anchor||(p.row?.isConnected?p.row:document.elementsFromPoint(x,y).find(el=>el.matches('.tl-lane')&&lanes.contains(el)));
      const id=row?.dataset.lane||'',group=ctx.inferDropGroup(pick.kind),pref=wanted[pick.kind];
      const custom=id.startsWith('trk:'),track=custom?Number(id.slice(4)):0;
      const sameLayer=(pick.kind==='cast'&&id.startsWith('layer:AmS'))||(pick.kind==='bubble'&&id.startsWith('layer:BbS'));
      const preferred=sameLayer?row:q(pref),fallback=lanes.querySelector(`.tl-lane[data-group="${group}"]:not([hidden])`);
      const host=custom?row:(preferred&&!preferred.hidden?preferred:fallback||q('main'));
      let reason='';
      if(!pref||!host)reason='当前列表没有匹配的轨道';
      else if(TrackState.isLocked(track))reason='目标轨道已锁定';
      else if(custom&&pick.kind==='bubble')reason='气泡请放到气泡轨';
      else if(pick.kind==='sfx'&&!custom){
        const seg=ctx.dialogSegmentAtFrame(frame),st=seg&&MW.stmtOfLine(seg.line);
        if(!st||frame<st.start||frame>=st.end)reason='音效请放到台词所在时间，或放到自定义轨';
        else if(TrackState.isLocked(st.track))reason='目标台词轨道已锁定';
      }
      if(!reason&&!custom&&p.direct&&row&&id&&id!=='main'&&id!==pref&&!sameLayer)reason=`此轨不接收${LD.assetLabel(pick)}，请拖到匹配轨道`;
      if(!reason&&p.direct&&row?.dataset.group&&row.dataset.group!=='root'&&row.dataset.group!==group)reason='此分组不接收此类素材';
      const fps=MW.S.tl.fps,frames=Math.max(1,Math.round((pick.kind==='sfx'&&!custom?ctx.soundSeconds(pick.name)*fps:0)||LD.defaultDurationFrames(fps)));
      const mode=p.alt?'overwrite':p.shift?'insert':'place',affected=[];
      if(mode!=='place'&&!reason){
        const target=custom?row:preferred;
        if(!target)reason='请先展开并选择具体轨道';
        if(ctx.filtered())reason='请先退出筛选或返回总览，再插入或覆盖';
        for(const x of reason?[]:ctx.laneItems(target)){
          const end=x.start+x.frames;
          if(end<=frame||mode==='overwrite'&&x.start>=frame+frames)continue;
          if(x.locked)reason='影响范围内有锁定片段';
          affected.push(x);
        }
      }
      const lane=custom?id:host===fallback?'group:'+group:host?.dataset.lane||pref;
      return {row,host,lane,frame,frames,reason,mode,affected,custom,pick};
    }
    function paint(p){
      cleanup();let t=resolve(p);
      expand(t.row?.dataset.group||'',t.row);
      if(t.row&&!t.row.isConnected)t=resolve(p);
      const {row,frame,frames,reason,host,lane,mode,affected}=t;
      note=document.createElement('div');note.className='tl-gesture-tip';document.body.append(note);
      note.style.left=MW.clamp(p.x+8,5,innerWidth-345)+'px';note.style.top=Math.max(6,p.y-50)+'px';
      if(reason){note.textContent=reason;note.classList.add('is-error');return t;}
      showDropHint(frame,lane);band=document.createElement('div');band.className='tl-drop-band';
      Object.assign(band.style,{left:frameToX(frame)+'px',width:Math.max(2,frameToX(frames))+'px'});host.append(band);
      for(const {el} of affected)el?.classList.add('tl-affected');
      const label=mode==='place'?'放置 · Shift 插入 / Alt 覆盖':`${mode==='insert'?'插入':'覆盖'} · 影响 ${affected.length} 节`;
      const unknown=p.pick.kind==='sfx'&&!t.custom&&!ctx.soundSeconds(p.pick.name);
      note.textContent=`${label} · 第 ${frame} 帧 · ${unknown?'待测长度':frames+' 帧'}`;return t;
    }
    function step(){
      if(!point)return;
      const r=scroll.getBoundingClientRect(),speed=(v,a,b)=>Math.round(18*(Math.max(0,1-(b-v)/48)**2-Math.max(0,1-(v-a)/48)**2));
      const prev=scroll.scrollLeft+':'+scroll.scrollTop;
      if(!timer&&!anchored(point)&&point.x>=r.left&&point.x<=r.right&&point.y>=r.top&&point.y<=r.bottom){
        scroll.scrollBy(speed(point.x,r.left,r.right),speed(point.y,r.top,r.bottom));
        if(prev!==scroll.scrollLeft+':'+scroll.scrollTop){point.row=null;paint(point);}
      }
      loop=requestAnimationFrame(step);
    }
    function data(e){const pick=LD.readAssetDrag(e);if(!pick)return null;return {x:e.clientX,y:e.clientY,row:e.target.closest('.tl-lane'),direct:!!e.target.closest('.tl-lane'),pick,shift:e.shiftKey,alt:e.altKey};}
    function over(e){
      if(!LD?.isAssetDrag(e))return;e.preventDefault();const p=data(e);if(!p)return;
      point=p;const t=paint(p);if(e.dataTransfer)e.dataTransfer.dropEffect=t.reason?'none':'copy';if(!loop)loop=requestAnimationFrame(step);
    }
    async function drop(e){
      if(!LD?.isAssetDrag(e))return;e.preventDefault();e.stopPropagation();const p=data(e),t=p&&resolve(p);clear();if(!t)return;
      if(t.reason)return MW.toast(t.reason,'warn');
      MW.pause();const doc=MW.S.doc,tl=MW.S.tl,source=doc.rgl;
      try{
        const plan=prepare(t);
        if(t.affected.length){
          const ids=[...new Set(t.affected.map(x=>x.s.line))];
          if(!await MW.native.confirm(`涉及第 ${ids.slice(0,12).join('、')} 行，共 ${t.affected.length} 节。${t.mode==='insert'?'同轨后段向后移动，保持间距。':'移除被标出的素材片段（整节），不会删除对白。'}可一次撤销。`,'核对'+(t.mode==='insert'?'插入':'覆盖')))return;
        }
        plan.guard=()=>{if(doc!==MW.S.doc||tl!==MW.S.tl||source!==doc.rgl)throw Error('时间轴已变化，请重新拖入');};plan.guard();
        await dropLibraryAsset(t.pick,t.frame,t.lane,plan);
      }catch(err){MW.toast(err.message,'warn');}
    }
    function prepare(t){
      const remove=new Set(),shift=new Map(),sounds=[],added=[];
      const lines=MW.lines();
      for(const x of t.affected){
        const {s,st}=x;
        if(s.lane==='sfx'){
          if(!s.box)throw Error('音效标记已变化');sounds.push(s);
          if(t.mode==='insert'){
            const to=s.start+t.frames,seg=ctx.dialogSegmentAtFrame(to),dest=seg&&MW.stmtOfLine(seg.line);
            if(!dest||to<dest.start||to>=dest.end||TrackState.isLocked(dest.track))throw Error('插入后音效没有可落位的台词');
            added.push({line:dest.line,name:s.box.nameRaw,delay:to-dest.start});
          }continue;
        }
        if(!st||st.block!=null||!/^\s*<(?:fx:(?:layer\.(?:audio|image)|video\.)|background|animation|bubble|BGM)/i.test(s.raw))throw Error('此处是台词共享画面，不能覆盖整句；请选择独立素材轨');
        if(t.mode==='overwrite'){
          const at=ctx.atBefore(lines,s.line);if(at)remove.add(at.idx+1);remove.add(s.line);
        }else{if(st.start+t.frames+st.frames>2160000)throw Error('超过时间轴上限');shift.set(s.line,st.start+t.frames);}
      }
      for(const s of sounds.sort((a,b)=>b.token-a.token))lines[s.line-1]=ctx.removeSoundBox(lines[s.line-1],s.token);
      for(const a of added){const next=ctx.appendSoundBox(lines[a.line-1],a.name,a.delay);if(!next)throw Error('目标音效冲突');lines[a.line-1]=next;}
      return {remove,shift,lines,frames:t.frames,frame:t.frame};
    }
    for(const type of ['dragover','dragenter'])scroll.addEventListener(type,over);
    scroll.addEventListener('dragleave',e=>{if(!scroll.contains(e.relatedTarget))clear();});
    scroll.addEventListener('drop',drop);document.addEventListener('dragend',clear);window.addEventListener('blur',clear);
    for(const name of ['mode','project','edit-source'])MW.on(name,clear);
  };
})(window.MW);
