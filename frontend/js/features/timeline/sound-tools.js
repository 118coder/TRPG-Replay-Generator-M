/* Timeline sound edits. Preserve the original take; the Rust mixer returns a new file,
 * shared by preview, PR XML and final render. No per-frame DSP in the editor. */
(function(MW){
  'use strict';
  MW.Features.Timeline.soundTools=ctx=>{
    const {sections,lanes,showTip,frameToX,xToFrame,render,locate,TrackState,changeSoundBox}=ctx;
    const fps=()=>MW.S.tl.fps, warn=e=>MW.toast(e.message||String(e),'warn');
    let auto=false,follow=false,lens=null,holding=null,solo=null,token=0;
    const cache=new Map(), lane=id=>lanes()?.querySelector(`.tl-lane[data-lane="${id}"]`);
    const pathOf=name=>MW.SoundDuration?.pathOf(name)||name;
    const voice=s=>s?.lane==='voice'&&s.box&&!s.generated&&!s.box.name.startsWith('*');
    const video=s=>s&&s.cue!=null&&MW.S.tl.cues?.[s.cue]?.kind==='video';
    const safe=fn=>(...args)=>Promise.resolve().then(()=>fn(...args)).catch(warn);
    function fresh(s){
      const doc=MW.S.doc,tl=MW.S.tl,ov=JSON.stringify(MW.getOv(s.line));
      return ()=>{if(doc!==MW.S.doc||tl!==MW.S.tl||MW.getLine(s.line)!==s.raw||JSON.stringify(MW.getOv(s.line))!==ov||TrackState.isLocked(MW.stmtOfLine(s.line)?.track||0))throw Error('片段已变动或锁定，未覆盖原内容');};
    }
    function inspect(path,clip){
      const key=JSON.stringify([path,clip,fps()]);if(cache.has(key))return cache.get(key);
      const request=MW.api.voiceEdit({action:'inspect',fps:fps(),source:{path},clip}).catch(err=>{cache.delete(key);throw err;});
      if(cache.size>30)cache.delete(cache.keys().next().value);cache.set(key,request);return request;
    }
    function layout(){
      if(!lanes()||!MW.S.tl)return;
      for(const id of ['sfx','voice']){
        const host=lane(id);if(!host)continue;
        const clips=[...host.querySelectorAll('.clip[data-line]')],size=id==='voice'?30:28;
        const label=document.querySelector(`#tlGutter [data-lane-id="${id}"]`);
        let plan;
        if(auto&&clips.length)try{plan=MW.Rules.call('cut.pack',{clips:clips.map(el=>({start:+el.dataset.start,frames:+el.dataset.frames}))});}catch{plan=null;}
        const h=size*Math.max(1,plan?.count||0)+'px';host.style.height=h;if(label){label.style.height=h;label.style.flexBasis=h;}
        clips.forEach((el,i)=>{
          if(plan){el.style.top=3+size*plan.rows[i]+'px';el.style.bottom='auto';el.style.height=size-6+'px';el.dataset.subtrack=String(plan.rows[i]+1);}
          else if(el.dataset.subtrack){el.style.top=el.style.bottom=el.style.height='';delete el.dataset.subtrack;}
          if(id!=='voice'||!el.dataset.voice||el.hasAttribute('data-generated')||el.querySelector('[data-audio-fade]'))return;
          const state=MW.getOv(el.dataset.line).voiceMontage?.handles;
          for(const k of ['fadeInMs','fadeOutMs']){
            const handle=document.createElement('button');handle.type='button';handle.dataset.audioFade=k;
            handle.title=(k==='fadeInMs'?'淡入':'淡出')+` ${state?.[k]||0} 毫秒 · 单击输入，双击归零`;
            handle.setAttribute('aria-label',handle.title);el.append(handle);
          }
        });
      }
    }
    function overlap(d,start,frames){
      const root=lane(d.section.lane);if(!root)return '';
      const spans=[];
      for(const el of root.querySelectorAll('.clip[data-start]')){
        if(el===d.clip)continue;const f=+el.dataset.start,a=Math.max(start,f),b=Math.min(start+frames,f+(+el.dataset.frames));if(b>a)spans.push([a,b]);
      }
      spans.sort((a,b)=>a[0]-b[0]);let tail=-1,n=0;for(const [a,b] of spans){n+=Math.max(0,b-Math.max(a,tail));tail=Math.max(tail,b);}
      return n?` · 重叠 ${n} 帧 / ${Math.round(n*1000/fps())} ms · ${auto?'自动分轨':'右键可自动分轨'}`:'';
    }
    function recipe(s){
      const {voiceClip:c,voiceMontage:m}=MW.getOv(s.line),h=m?.handles;
      return h&&m.parts?.length===1&&m.output===pathOf(s.box?.name)&&!c?.sourceIn&&s.frames===h.fitFrames?{...h,part:m.parts[0]}:null;
    }
    async function bake(s,changes){
      if(!voice(s))throw Error('请先选择一条已导入的人声');
      const guard=fresh(s);guard();const base=recipe(s),clip=MW.getOv(s.line).voiceClip,path=base?.part.path||pathOf(s.box.name);
      const info=await inspect(path,base?null:clip);guard();
      const part=base?.part||info;
      const payload={fps:fps(),start:changes.start??s.start,sources:[{path}],parts:[{index:0,fromMs:part.fromMs,toMs:part.toMs}],
        fitFrames:changes.frames??s.frames,pitch:(changes.pitch??base?.followPitch??follow)?'follow':'keep',
        fadeInMs:changes.fadeInMs??base?.fadeInMs??0,fadeOutMs:changes.fadeOutMs??base?.fadeOutMs??0};
      const r=await MW.api.voiceEdit({...payload,action:'preview'});guard();
      const out=await MW.api.voiceEdit({...payload,action:'apply',receipt:r.receipt});guard();
      const next=changeSoundBox(s.raw,s.token,()=>out.tag);
      if(!next)throw Error('找不到原声音标记');
      if(next===s.raw){await MW.setOv(s.line,{voiceClip:out.clip,voiceMontage:out.montage},{label:'调整人声'});return;}
      await sections.writeAudio(s.line,next,'人声变速与淡入淡出',{voiceClip:out.clip,voiceMontage:out.montage});
    }
    async function fade(s,k,reset=false){
      const guard=fresh(s);guard();const old=recipe(s)?.[k]||0,cap=Math.round(s.frames*1000/fps());
      const v=reset?0:await MW.native.prompt(`输入毫秒，当前片长 ${cap} 毫秒。双击手柄恢复为零。`,String(old),k==='fadeInMs'?'音量淡入':'音量淡出');
      if(v==null||Number(v)===old)return;guard();
      if(!/^\d+$/.test(String(v))||+v>cap)throw Error('请填写片长以内的非负整数');
      return bake(s,{[k]:+v});
    }
    function options(d,e){
      if(!voice(d.section)&&!video(d.section))return;
      if(e.altKey&&d.kind==='trim')d.operation='rate';
      if(e.altKey&&d.kind==='clip'&&(!video(d.section)||e.shiftKey))d.operation='slip';
    }
    function drag(d,dx){
      const left=d.trimSide==='left',delta=xToFrame(dx),s=d.section;
      if(d.operation==='slip'){
        const source=video(s)?Math.round(Number(d.cue.params?.in||0)*fps()):d.independent.sourceIn;
        d.slip=Math.max(0,source+delta);showTip(d.clip,`滑移 · 素材入点 ${d.slip} 帧 · 时间轴位置不动`);return;
      }
      try{
        const p=MW.Rules.call('cut.speed',{start:d.origStart,frames:d.origFrames,framesNew:d.origFrames+(left?-delta:delta),left});
        d.rate=p;d.clip.style.left=frameToX(p.start)+'px';d.clip.style.width=frameToX(p.frames)+'px';
        const rate=p.rate*(video(s)?Number(d.cue.params?.rate||1):1);
        showTip(d.clip,`变速 ${rate.toFixed(3)}× · ${video(s)||follow?'音高跟随':'保持音高'} · ${p.frames} 帧`);
      }catch(err){d.rate=null;showTip(d.clip,err.message);}
    }
    async function slip(s,sourceIn){
      const guard=fresh(s);guard();
      if(!Number.isSafeInteger(sourceIn)||sourceIn<0)throw Error('素材入点需要非负整帧');
      if(video(s)){
        const cue=MW.S.tl.cues[s.cue],seconds=await mediaLength(cue.params?.src,'video');guard();
        if(!seconds||sourceIn+s.frames*Number(cue.params?.rate||1)>Math.ceil(seconds*fps()))throw Error('滑移将超出原视频，未修改');
        return MW.replaceLine(s.line,ctx.replaceVideoInParam(s.raw,sourceIn/fps()),'滑移视频');
      }
      const info=await inspect(pathOf(s.box.name));guard();
      if(sourceIn+s.frames>Math.ceil(info.duration*fps()/1000))throw Error('滑移将超出原录音，未修改');
      await MW.setOv(s.line,{voiceClip:{start:s.start,frames:s.frames,sourceIn}},{label:'滑移录音'});
    }
    function videoRate(d){
      const {section:s,rate:p,cue}=d,a=ctx.showAction(s.raw),rate=Number(cue.params?.rate||1)*p.rate;
      if(!a||rate<.25||rate>4)throw Error('视频倍率需在 0.25× 到 4× 之间');
      const tokens=ctx.showTokens(a).filter(t=>!['rate','dur'].includes(MW.ShowSyntax.splitEq(t)?.[0]?.trim()));tokens.push('rate='+rate.toFixed(6),'dur='+p.frames);
      return changeLength(s,a.prefix+tokens.join(','),p.frames,p.start);
    }
    async function changeLength(s,raw,frames,start){
      fresh(s)();const lines=MW.lines(),at=ctx.atBefore(lines,s.line),time=ctx.showTime(raw);
      if(at)lines[at.idx]='<at>:'+ctx.atDuration(ctx.atTokens(at.body),frames).join(',');
      if(time){
        const a=ctx.showAction(raw);
        const fields=ctx.showTokens(a).filter(t=>!['dur','duration','时长'].includes(MW.ShowSyntax.splitEq(t)?.[0]?.trim()));
        raw=ctx.setShowTime(a.prefix+fields.join(','),time.start,frames);
      }
      lines[s.line-1]=raw;
      const edits=[];if(at)edits.push({op:'replace',from:at.idx,to:at.idx,lines:[lines[at.idx]]});
      edits.push({op:'replace',from:s.line-1,to:s.line-1,lines:[raw]});
      await MW.mutateScript(()=>lines,'调整独立素材',{forceMove:true,edits,afterApply(){Object.assign(MW.ensureOv(s.line),{duration:frames,editStart:start});}});
    }
    async function commit(d){
      try{
        if(!d.moved||!sections.editable(d.section))return;
        if(d.operation==='slip')return await slip(d.section,d.slip);
        if(!d.rate||d.rate.rate===1)return;
        if(video(d.section))await videoRate(d);else await bake(d.section,{...d.rate,pitch:follow});
      }catch(err){warn(err);}finally{MW.Timeline?.invalidateLanes?.();render();}
    }
    function mediaLength(src,kind){
      if(!src)return Promise.resolve(0);
      return new Promise(resolve=>{
        const el=document.createElement(kind),done=()=>{clearTimeout(timer);const n=el.duration;el.onerror=el.onloadedmetadata=null;el.removeAttribute('src');el.load();resolve(Number.isFinite(n)?n:0);};
        const timer=setTimeout(done,4500);el.preload='metadata';el.onloadedmetadata=el.onerror=done;el.src=MW.assetURL(src);
      });
    }
    async function replace(s,pick,fn){
      const guard=fresh(s),len=video(s)?MW.S.tl.cues[s.cue].frames:s.frames||MW.stmtOfLine(s.line)?.frames;
      const target=ctx.resolveLibraryTargetLine(s.line,pick,s.lane),source=target&&MW.getLine(target);
      const check=()=>{guard();if(target&&(MW.getLine(target)!==source||TrackState.isLocked(MW.stmtOfLine(target)?.track||0)))throw Error('源素材已变化或锁定，已取消替换');};
      check();
      let n=0;if(pick.kind==='video')n=await mediaLength(pick.path,'video');
      if(['sfx','bgm'].includes(pick.kind))n=await mediaLength(pathOf(pick.name),'audio');
      const frames=n?Math.max(1,Math.round(n*fps())):MW.LibraryDrop.defaultDurationFrames(fps());guard();
      const answer=await ctx.choose('替换素材',`原片段 ${len} 帧　｜　新素材 ${frames} 帧${n?'':'（默认放置长度）'}`,
        [{value:'keep',label:'保持原节奏'},...(video(s)&&n?[{value:'fit',label:'采用新长度'}]:[])]);
      if(!answer)return;check();
      if(s.lane==='sfx'&&pick.kind==='sfx'){
        if(!s.box||/[{};\r\n]/.test(pick.name))throw Error('无法作为单个音效替换');
        const next=changeSoundBox(s.raw,s.token,b=>b.full.replace(b.nameRaw,()=>pick.name));
        if(!next||next===s.raw)return;
        return sections.writeAudio(s.line,next,'只替换这一条音效');
      }
      if(answer==='fit')return changeLength(s,ctx.replaceVideoInParam(ctx.replaceVideoSrc(s.raw,pick.path),0),frames,MW.S.tl.cues[s.cue].start);
      return fn();
    }
    function silence(){token++;if(!solo)return;MW.Sound.stopAudition();clearTimeout(solo.timeout);solo.btn.remove();solo=null;}
    async function listen(s){
      if(solo){silence();return;}MW.pause();const id=++token;
      const seg=MW.segmentOfLine(s.line),voice=seg&&MW.Sound.tracks(seg).find(v=>v.voice);if(!voice)throw Error('没有可独听的配音');
      const btn=document.createElement('button');btn.type='button';btn.className='btn small';btn.textContent='结束独听';btn.id='tlStopSolo';btn.onclick=silence;
      MW.$('#tlReview').after(btn);solo={btn};
      try{await MW.Sound.auditionVoice(voice,s.frames/fps(),{clip:true});if(id===token)solo.timeout=setTimeout(silence,100+s.frames*1000/fps());}
      catch(err){if(id===token)silence();throw err;}
    }
    async function compare(s){
      const guard=fresh(s),info=await inspect(pathOf(s.box.name),MW.getOv(s.line).voiceClip);guard();
      const text=MW.stmtOfLine(s.line).start,t=s.start+Math.round((info.clipOnsetMs||0)*fps()/1000),delta=t-text;
      locate(Math.floor(MW.S.time)===text?t:text,false);
      MW.toast(`${info.clipOnsetMs==null?'未检测到发声，按片头':'人声起点'} ${t} 帧 · 字幕 ${text} 帧 · 相差 ${delta>0?'+':''}${delta} 帧`,'ok',3300);
    }
    function menu(s){
      const options=[];
      if(sections.sound(s))options.push({label:`${auto?'关闭':'开启'}重叠声音自动分轨`,action:toggle});
      if(voice(s))options.push({label:solo?'结束独听':'只听这条配音',action:safe(()=>listen(s))},
        {label:'切换字幕 / 人声起点',action:safe(()=>compare(s))},
        {label:'淡入（毫秒）…',action:safe(()=>fade(s,'fadeInMs'))},{label:'淡出（毫秒）…',action:safe(()=>fade(s,'fadeOutMs'))},
        {label:`Alt 拖边：${follow?'音高跟随':'保持音高'}（点击切换）`,action:()=>{follow=!follow;MW.toast(follow?'变速时音高跟随':'变速时保持音高','ok');}});
      if(voice(s)||video(s))options.push({label:`滑移素材入点… · ${video(s)?'Alt+Shift':'Alt'} 拖中间`,action:safe(async()=>{const n=await MW.native.prompt('只移动素材入点，片段位置和长度不变（帧）',String(video(s)?Math.round((Number(MW.S.tl.cues[s.cue].params?.in)||0)*fps()):MW.getOv(s.line).voiceClip?.sourceIn||0),'滑移');if(n!=null)return slip(s,Number(n));})});
      return options.length?[{label:'音频与素材剪辑',children:options}]:[];
    }
    function toggle(){auto=!auto;layout();MW.toast(auto?'重叠声音自动另起子轨，音量不变':'恢复单行显示','ok');}
    function closeLens(){lens?.remove();lens=holding=null;}
    function drawLens(e){
      if(!holding?.info)return;const {info,el}=holding,r=el.getBoundingClientRect();
      const fraction=MW.clamp((e.clientX-r.left)/r.width,0,1),t=info.fromMs+(info.toMs-info.fromMs)*fraction;
      if(!lens){lens=document.createElement('canvas');lens.className='tl-wave-lens';lens.width=320;lens.height=90;document.body.append(lens);}
      const g=lens.getContext('2d');g.clearRect(0,0,320,90);g.fillStyle=getComputedStyle(lens).color;
      const n=info.peaks.length,base=Math.round(t*n/info.duration);
      for(let i=-32;i<32;i++){const a=(info.peaks[base+i]||0)/32768*62;g.fillRect(160+5*i,35-a/2,3,Math.max(1,a));}
      g.fillRect(159,0,1,66);g.fillText(`4× · ${Math.round(t)} ms`,10,82);
      lens.style.left=MW.clamp(e.clientX-160,4,innerWidth-326)+'px';lens.style.top=Math.max(4,r.top-100)+'px';
    }
    function bind(){
      let timer;
      lanes().addEventListener('click',e=>{
        const f=e.target.closest('[data-audio-fade]');if(!f)return;e.stopImmediatePropagation();
        const s=sections.identify(f.closest('.clip'));clearTimeout(timer);timer=setTimeout(safe(()=>fade(s,f.dataset.audioFade)),300);
      },true);
      lanes().addEventListener('dblclick',e=>{const f=e.target.closest('[data-audio-fade]');if(!f)return;e.stopImmediatePropagation();clearTimeout(timer);safe(()=>fade(sections.identify(f.closest('.clip')),f.dataset.audioFade,true))();},true);
      lanes().addEventListener('pointerdown',e=>{
        if(e.target.closest('[data-audio-fade]')){e.stopImmediatePropagation();return;}
        // Ctrl+drag has always meant free motion without snap. The lens never
        // captures a click; Ctrl-hover is enough, releasing the key dismisses it.
        closeLens();
      },true);
      lanes().addEventListener('pointermove',e=>{
        const el=e.target.closest('.clip[data-line]');
        if(e.buttons||!el||!(e.ctrlKey||e.metaKey)||e.target.closest('.trim,button'))return closeLens();
        if(holding?.el===el){holding.last=e;drawLens(e);return;}
        closeLens();const s=sections.identify(el);if(!sections.sound(s)||!s.box||s.generated)return;
        const h=holding={el,last:e};
        inspect(pathOf(s.box.name),voice(s)?MW.getOv(s.line).voiceClip:null).then(info=>{if(h===holding){h.info=info;drawLens(h.last);}}).catch(err=>{if(h===holding)warn(err);});
      });
      lanes().addEventListener('pointerleave',closeLens);
      window.addEventListener('keyup',e=>{if(!e.ctrlKey&&!e.metaKey)closeLens();});
      for(const type of ['blur','pointerup','pointercancel'])window.addEventListener(type,closeLens);
      for(const name of ['mode','project','edit-source','compiled'])MW.on(name,()=>{silence();closeLens();cache.clear();clearTimeout(timer);});
      MW.on('playing',()=>{if(MW.S.playing)silence();});
    }
    return {bind,options,drag,commit,overlap,layout,menu,replace,toggle,silence,compare};
  };
})(window.MW);
