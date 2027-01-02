/* Marquee / grouped edits reference actual clips, not just their script row.
 * Resolve every change before pushing a single history entry. */
(function(MW){
  'use strict';
  MW.Features.Timeline.selectionSet=function(ctx){
    const {sections,TrackState,independentClip,atBefore,atTokens,atDuration,render,xToFrame,frameToX,soundBoxes,removeSoundBox,appendSoundBox}=ctx;
    const warn=err=>MW.toast(err?.message||String(err),'warn');
    const visible=el=>el.isConnected&&!el.hidden&&!el.closest('[hidden]')&&el.getClientRects().length;
    const all=()=>[...ctx.lanes().querySelectorAll('.clip[data-line]:not([data-sequence])')].filter(visible);
    let group=[],gesture=null,marker=null,preview=null,lastPair='';
    function item(el){
      return record(el,sections.identify(el),independentClip(el));
    }
    function record(el,s,c){
      const st=MW.stmtOfLine(s.line),cue=MW.S.tl.cues?.[s.cue];
      const start=sections.whole(s)?st?.start:cue?.start??s.start,frames=sections.whole(s)?st?.frames:cue?.frames??s.frames;
      const locked=isLocked(s,c,st);
      return {el,s,c,st,start,frames,locked,raw:s.raw,lo:c?.origin,hi:c?.key?c.origin+c.span:undefined};
    }
    function isLocked(s,c,st){return TrackState.isLocked(s.track)||TrackState.isLocked(st?.track||0)||!!(c&&TrackState.isLocked(MW.stmtOfLine(c.line)?.track||0));}
    function laneItems(row){
      if(!row)return [];
      const lane=row.dataset.lane,list=[...row.querySelectorAll('.clip[data-line]:not([hidden]):not(.tl-screened)')].map(item);
      ctx.offscreen(lane,(v,cue,opts)=>{
        const {line,start}=v,frames=v.frames||Math.max(1,v.end-start||1);
        const s={lane,line,start,frames,cue,raw:MW.getLine(line),track:v.track||0};
        list.push(record(null,s,ctx.independentSpan(lane,line,start,frames,opts.voice)));
      });
      return list;
    }
    function summary(list){
      const count=new Map();for(const x of list){const label=sections.label(x.s).replace(/^[大小]节 · /,'')+(x.s.lane.startsWith('trk:')?' '+x.s.track:'')+(x.locked?'（已锁定，保留）':'');count.set(label,(count.get(label)||0)+1);}
      return [...count].map(([name,n])=>`${name} × ${n}`).join(' · ');
    }
    function select(next){for(const x of group)x.el.classList.remove('tl-batch');group=next;for(const x of group)x.el.classList.add('tl-batch');}
    function unghost(){for(const {el} of group)el.style.transform='';}
    function reset(){gesture?.box?.remove();gesture?.text?.remove();gesture=null;unghost();select([]);marker?.remove();marker=null;hidePreview();}
    function current(list){return list.every(x=>(!x.el||visible(x.el))&&x.raw===MW.getLine(x.s.line)&&isLocked(x.s,x.c,x.st)===x.locked&&x.st===MW.stmtOfLine(x.s.line));}
    function unique(list){
      const whole=new Set(list.filter(x=>sections.whole(x.s)).map(x=>x.s.line)),seen=new Set();
      return list.filter(x=>{
        const {s}=x;if(!sections.whole(s)&&whole.has(s.line))return false;
        const id=s.cue!=null?'cue:'+s.cue:[s.line,s.lane,s.token,x.start].join('/');if(seen.has(id))return false;seen.add(id);return true;
      });
    }
    function audioPatch(ov,st){if(!ov.duration)ov.duration=st.frames;delete ov.voiceClip;delete ov.voiceMontage;delete ov.audioEdit;ov.suppressVoiceFallback=true;}
    function mutate(list,delta=null){
      if(!current(list))throw Error('选中的片段发生变化，请重新框选');
      const remove=delta==null,targets=unique(list.filter(x=>!remove||!x.locked));
      if(!targets.length)throw Error('没有可编辑的片段');
      const lines=MW.lines(),drop=new Set(),patches=new Map(),audio=[],adds=[];
      const patch=n=>{if(!patches.has(n))patches.set(n,structuredClone(MW.getOv(n)));return patches.get(n);};
      const starts=remove?[]:plan(targets,delta);
      targets.forEach(({s,st,c,start,frames},i)=>{
        const n=s.line,o=patch(n),dest=starts[i];
        if(sections.lineEdit(s)){
          if(!remove){
            if(!st||st.block!=null)throw Error('请先进入演出段处理内部片段');
            o.editStart=dest;
            if(o.voiceClip){const t=o.voiceClip.start+delta;if(t<0||t+o.voiceClip.frames>2160000)throw Error('关联配音越界，整组未移动');o.voiceClip.start=t;}
          }else{const at=atBefore(lines,n);if(at)drop.add(at.idx+1);drop.add(n);}
        }else if(s.lane==='voice'&&!remove){
          if(c?.pending)throw Error('选区含待配音项');o.voiceClip={start:dest,frames,sourceIn:c?.sourceIn||0};
        }else if(sections.sound(s)){
          if(s.generated&&remove&&!MW.S.tl.audio.some(x=>x.voice&&x.line===n)){audioPatch(o,st);return;}
          if(!s.box||s.box.full!==soundBoxes(lines[n-1])[s.token]?.full)throw Error('无法确认原声音标记，请重新选中');
          audio.push(s);if(s.lane==='voice')audioPatch(o,st);
          if(!remove){
            const seg=ctx.dialogSegmentAtFrame(dest),to=seg&&MW.stmtOfLine(seg.line);
            if(!to||dest<to.start||dest>=to.end||TrackState.isLocked(to.track))throw Error('目标没有可用台词，整组未移动');
            adds.push({line:seg.line,name:s.box.nameRaw,delay:dest-to.start});
          }
        }else if(c?.key){
          const a=MW.stmtOfLine(c.line),ov=patch(c.line);if(!a||c.origin<a.start)throw Error('找不到画面原点');
          (ov.visualTrims??={})[c.key]={offset:c.origin-a.start,span:c.span,from:remove?0:dest-c.origin,to:remove?0:dest-c.origin+frames};
        }else if(remove&&MW.S.tl.cues[s.cue]?.id==='line.fade')delete o.fade;
        else throw Error(`第 ${n} 行没有独立的编辑来源，整组未修改`);
      });
      for(const s of audio.sort((a,b)=>b.token-a.token))lines[s.line-1]=removeSoundBox(lines[s.line-1],s.token);
      for(const a of adds){const next=appendSoundBox(lines[a.line-1],a.name,a.delay);if(!next||next===lines[a.line-1])throw Error('音效落点冲突');lines[a.line-1]=next;}
      const removed=[...drop].sort((a,b)=>a-b),relocate=n=>drop.has(n)?0:n-removed.filter(i=>i<n).length;
      // 改过的行原位替换保住本行参数，被移除的整行从后往前删；与 relocate 表逐行等价。
      const edits=[...new Set([...audio.map(s=>s.line),...adds.map(a=>a.line)])].map(n=>({op:'replace',from:n-1,to:n-1,lines:[lines[n-1]]}));
      for(const n of [...drop].sort((a,b)=>b-a))edits.push({op:'delete',from:n-1,to:n-1});
      reset();sections.clear();
      return MW.mutateScript(()=>lines.filter((_,i)=>!drop.has(i+1)),remove?'按轨删除选区':'整体移动选区',{forceMove:true,edits,afterApply(){
        for(const [line,value] of patches){const n=relocate(line);if(n&&Object.keys(value).length){MW.ensureOv(n);MW.S.doc.overrides.lines[n]=value;}
          else if(n&&MW.S.doc.overrides?.lines)delete MW.S.doc.overrides.lines[n];}
      }}).finally(render);
    }
    function plan(list,delta){return MW.Rules.call('cut.batch',{delta,clips:list.map(({start,frames,lo,hi,locked})=>({start,frames,lo,hi,locked}))});}
    async function erase(){
      const list=group;if(!list.length||gesture)return;
      if(!await MW.native.confirm(summary(list)+'\n只删除未锁定片段。大节包含同句全部小节；可一次撤销。','按轨核对删除')||list!==group)return;
      try{await mutate(list);}catch(err){warn(err);}
    }
    function down(e){
      if(e.button||e.altKey||e.target.closest('input,button,[data-global-line],[data-sequence]')||!ctx.enabled())return;
      const el=e.target.closest('.clip[data-line]'),row=e.target.closest('.tl-lane');
      marker?.remove();marker=null;
      if(el&&e.shiftKey&&!e.target.closest('.trim')){
        e.preventDefault();e.stopImmediatePropagation();const had=group.some(x=>x.el===el);
        const old=group.length?group:ctx.selectedEl()&&ctx.selectedEl()!==el?[item(ctx.selectedEl())]:[];
        sections.clear();select(had?old.filter(x=>x.el!==el):old.concat(item(el)));return;
      }
      const moving=el&&group.some(x=>x.el===el)&&!e.target.closest('.trim');
      if(!moving){select([]);if(el||!row?.dataset.lane||e.target.closest('.clip'))return;}
      e.preventDefault();if(moving||e.shiftKey)e.stopImmediatePropagation();document.activeElement?.blur();MW.pause();sections.clear();
      gesture={x:e.clientX,y:e.clientY,id:e.pointerId,moving,row,all:moving?group:all().map(item)};
      // 只在真正的「整组移动 / Shift 多选」或明确框选意图时由本模块接管捕获；普通空白单击交给轨道定位播放头
      if(moving||e.shiftKey){try{ctx.lanes().setPointerCapture(e.pointerId);}catch{}}
    }
    function overlay(cls){const el=document.createElement('div');el.className=cls;document.body.append(el);return el;}
    function move(e){
      const g=gesture;if(!g||e.pointerId!==g.id)return;
      const x=e.clientX,y=e.clientY,dx=x-g.x,dy=y-g.y;
      if(Math.hypot(dx,dy)<4&&!g.text)return;
      const text=g.text??=overlay('tl-gesture-tip');text.style.left=Math.max(4,Math.min(x+8,innerWidth-340))+'px';text.style.top=Math.max(4,y-58)+'px';
      if(g.moving){
        const delta=xToFrame(dx);
        try{plan(unique(group),delta);g.delta=delta;for(const {el} of group)el.style.transform=`translateX(${frameToX(delta)}px)`;text.textContent=`${group.length} 节 · ${delta>0?'+':''}${delta} 帧`;}
        catch(err){unghost();g.delta=null;text.textContent=err.message;}
      }else{
        const a=Math.min(g.x,x),b=Math.min(y,g.y),w=Math.abs(dx),h=Math.abs(dy),box=g.box??=overlay('tl-marquee');
        Object.assign(box.style,{left:a+'px',top:b+'px',width:w+'px',height:h+'px'});
        select(g.all.filter(({el})=>{const r=el.getBoundingClientRect();return r.right>a&&r.left<a+w&&r.bottom>b&&r.top<b+h;}));
        text.textContent=summary(group)||'框选片段';
      }
    }
    function end(e){
      const g=gesture;if(!g||e.pointerId!==g.id)return;
      gesture=null;g.box?.remove();g.text?.remove();unghost();
      if(e.type!=='pointerup'){reset();return;}
      // 单击轨道空白不再弹出「收拢 N 帧」按钮（双击收拢由专门的 dblclick → gap 处理），避免干扰播放头定位
      tap=null;
      if(g.moving&&g.delta){try{mutate(group,g.delta).catch(warn);}catch(err){warn(err);}}
    }
    // Pointer capture sends the browser's dblclick to the enclosing lanes element.
    let tap=null;
    function gap(e,captured){
      const lane=captured||e.target.closest('.tl-lane[data-lane]');if(!lane||e.target.closest('.clip,.tl-gap'))return;
      if(ctx.filtered())return MW.toast('请先退出筛选或返回总览，再收拢整条轨道','warn');
      marker?.remove();marker=null;const f=xToFrame(e.clientX-lane.getBoundingClientRect().left),items=laneItems(lane);
      let a=-1,b=Infinity;
      for(const x of items){if(x.start+x.frames<=f)a=Math.max(a,x.start+x.frames);if(x.start>f)b=Math.min(b,x.start);}
      if(!Number.isFinite(b)||a<0||b<=a||items.some(x=>x.start<=f&&x.start+x.frames>f))return;
      let size=b-a;const rest=items.filter(x=>x.start>=b);
      for(const x of rest){if(x.locked||x.c?.pending||x.st?.block!=null||!sections.lineEdit(x.s)&&!x.c)size=0;else size=Math.min(size,x.start-(x.lo||0),MW.getOv(x.s.line).voiceClip?.start??size);}
      marker=document.createElement('button');marker.className='tl-gap';marker.type='button';marker.style.left=frameToX(a)+'px';marker.style.width=frameToX(b-a)+'px';
      marker.textContent=`收拢 ${size} 帧`;marker.title=`空隙 ${b-a} 帧 · 安全收拢 ${size} 帧`;marker.disabled=!size;lane.append(marker);
      MW.toast(marker.title,'ok');marker.onclick=()=>{try{if(ctx.filtered())throw Error('请退出筛选后重新选择空隙');mutate(rest,-size).catch(warn);}catch(err){warn(err);}};
    }
    function roll(d,target){
      const lane=d.clip.closest('.tl-lane'),left=d.trimSide==='left',pos=d.origStart+(left?0:d.origFrames);
      const adjacent=[...lane.querySelectorAll('.clip[data-line]')].filter(visible).filter(el=>el!==d.clip).map(item).find(x=>left?x.start+x.frames===pos:x.start===pos);
      if(!adjacent||!sections.whole(adjacent.s))throw Error('切口两侧都要有相邻大节');
      const here=item(d.clip),pair=left?[adjacent,here]:[here,adjacent];
      if(pair.some(x=>x.st.block!=null||!x.st.advances||x.st.fixed||!MW.dialogParts(x.raw)))throw Error('滚动剪辑需要两句连续、未固定的对白');
      const [a,b]=pair.map(({start,frames,locked})=>({start,frames,locked}));
      const p=MW.Rules.call('cut.roll',{left:a,right:b,cut:target});
      d.roll={pair,p};for(const [i,x] of pair.entries()){x.el.style.left=frameToX(i?p.cut:a.start)+'px';x.el.style.width=frameToX(i?p.right:p.left)+'px';}
      return p;
    }
    async function commitRoll(d){
      if(!d.roll||!current(d.roll.pair))return;
      const {pair,p}=d.roll;if(pair[0].frames===p.left)return;
      const lines=MW.lines(),values=[p.left,p.right],touched=[];
      pair.forEach(({s},i)=>{const at=atBefore(lines,s.line);if(at){touched.push(at.idx);lines[at.idx]='<at>:'+atDuration(atTokens(at.body),values[i]).join(',');}});
      await MW.mutateScript(()=>lines,'滚动剪辑',{forceMove:true,edits:touched.map(idx=>({op:'replace',from:idx,to:idx,lines:[lines[idx]]})),afterApply(){pair.forEach(({s},i)=>{MW.ensureOv(s.line).duration=values[i];});}});
    }
    function hidePreview(){preview?.remove();preview=null;lastPair='';}
    function showPreview(d,frame){
      if(!sections.whole(d.section))return;
      const left=d.trimSide==='left',old=left?d.origStart:d.origStart+d.origFrames-1,t=MW.clamp(frame-(left?0:1),0,MW.S.tl.totalFrames-1);
      if(lastPair===old+':'+t)return;lastPair=old+':'+t;
      preview??=overlay('tl-trim-pair');preview.replaceChildren();const r=d.clip.getBoundingClientRect();
      preview.style.left=MW.clamp((left?r.left:r.right)-150,4,innerWidth-320)+'px';preview.style.top=Math.max(4,r.top-125)+'px';
      for(const [i,at] of [old,t].entries()){
        const cell=document.createElement('div'),cv=document.createElement('canvas');cv.width=144;cv.height=81;
        cell.append(cv,`${i?'调整后':'原切口'} · ${at} 帧`);preview.append(cell);MW.Stage.renderFrame(cv,at);
      }
    }
    function bind(){
      const lanes=ctx.lanes();lanes.addEventListener('pointerdown',down,true);lanes.addEventListener('pointermove',move,true);
      for(const type of ['pointerup','pointercancel','lostpointercapture'])lanes.addEventListener(type,end,true);
      lanes.addEventListener('dblclick',gap,true);
      window.addEventListener('blur',reset);for(const name of ['compiled','mode','project','edit-source'])MW.on(name,reset);
      document.addEventListener('pointerdown',e=>{if(!lanes.contains(e.target)&&!e.target.closest('dialog,#nativeDialogRoot,#ctxRoot'))reset();},true);
    }
    return {bind,item,laneItems,filtered:ctx.filtered,reset,erase,roll,commitRoll,showPreview,hidePreview,get active(){return !!gesture||group.length>0;}};
  };
})(window.MW);
