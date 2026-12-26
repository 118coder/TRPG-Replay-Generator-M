/* Layer: features/timeline. Browser owns microphone permission and playback only.
 * Trims, silence detection, assembly, alignment and voice-bank writes belong to Rust. */
(function(MW){
  'use strict';
  const {esc}=MW;
  function readBlob(blob){
    if(!blob.size||blob.size>32*1024*1024)throw Error('请选择 32 MB 以内的录音');
    return new Promise((resolve,reject)=>{
      const reader=new FileReader();
      reader.onload=()=>resolve(String(reader.result).split(',')[1]);
      reader.onerror=()=>reject(Error('无法读取录音'));reader.readAsDataURL(blob);
    });
  }
  function show(line,{soundBoxes,changeSoundBox,writeAudio,locked}){
    const doc=MW.S.doc,raw=MW.getLine(line),dialog=MW.dialogParts(raw),st=MW.stmtOfLine(line);
    if(!dialog||!st?.frames)return MW.toast('请先选一句有时长的台词','warn');
    if(locked(line))return MW.toast('这条轨道已锁定','warn');
    const fps=MW.S.tl.fps, boxes=soundBoxes(raw);
    const voices=(MW.S.tl.audio||[]).filter(x=>x.line===line&&x.voice);
    const tokens=boxes.map((b,i)=>({b,i})).filter(({b})=>b.star||b.name.startsWith('*')||voices.some(v=>MW.SoundDuration.pathOf(v.name)===MW.SoundDuration.pathOf(b.name)));
    if(tokens.length>1)return MW.toast('这句有多条旧式配音标记，请先保留一条，避免覆盖错录音','warn');
    const target=tokens[0], old=target?.b, ov=MW.getOv(line);
    if(!old&&voices.length)return MW.toast('无法确定原录音的标记，未改动台词','warn');
    const original=old&&!old.name.startsWith('*')?MW.SoundDuration.pathOf(old.name):'';
    const recipe=original&&ov.voiceMontage?.output===original?ov.voiceMontage:null;
    const before=JSON.stringify(ov), current=()=>MW.S.doc===doc&&MW.getLine(line)===raw&&!locked(line)&&
      MW.stmtOfLine(line)?.start===st.start&&MW.stmtOfLine(line)?.frames===st.frames&&MW.S.tl.fps===fps&&JSON.stringify(MW.getOv(line))===before;
    const parts=[], cursors=new WeakMap();
    let box,closed=false,busy=false,recorder,stream,timer,receipt,previewUrl,listen=false;
    MW.pause();
    const q=sel=>box.querySelector(sel),say=s=>{if(!closed)q('#vsStatus').textContent=s;};
    function release(){clearInterval(timer);stream?.getTracks().forEach(t=>t.stop());stream=null;}
    function discard(){
      receipt=null;listen=false;
      const player=q('#vsAudio');player.pause();player.removeAttribute('src');player.hidden=true;
      if(previewUrl)URL.revokeObjectURL(previewUrl);previewUrl=null;
      q('#vsApply').disabled=true;
    }
    function controls(){
      if(closed)return;
      const recording=!!recorder;
      for(const el of box.querySelectorAll('.vs-body button,.vs-body input,#vsPreview,#vsApply'))el.disabled=busy||recording;
      q('#vsRecord').disabled=busy;
      q('#vsRecord').textContent=recording?'停止录音':'开始录音';
      q('#vsPreview').disabled=busy||recording||!parts.length;
      q('#vsApply').disabled=busy||recording||!receipt||!listen;
    }
    async function task(fn){
      if(busy||closed)return;
      busy=true;controls();
      try{await fn();}catch(e){say(e.message||String(e));}
      finally{busy=false;controls();}
    }
    function draw(){
      if(closed)return;
      q('#vsParts').innerHTML=parts.map(({source,fromMs,toMs},i)=>`<section class="vs-part" data-part="${i}">
        <div class="vs-tools"><strong>${i+1} · ${esc(source.name)}</strong><span class="tiny">${(source.info.duration/1000).toFixed(2)} 秒</span>
        <button class="btn small ghost" data-do="up" aria-label="向前移动">↑</button><button class="btn small ghost" data-do="down" aria-label="向后移动">↓</button>
        <button class="btn small ghost" data-do="restore">全长</button><button class="btn small ghost" data-do="split">切开</button><button class="btn small ghost" data-do="remove">移除</button></div>
        <canvas width="900" height="64" aria-label="选择切点" title="点波形定位，按切开可一分为二"></canvas>
        <div class="vs-tools"><label>入点 <input type="number" min="0" step="1" data-edge="fromMs" value="${fromMs}"></label>
        <label>出点 <input type="number" min="1" step="1" data-edge="toMs" value="${toMs}"></label>
        <span class="tiny" data-cursor></span></div></section>`).join('')||'<p class="form-note">先录一段，或添加音频文件。支持连续录制多段。</p>';
      parts.forEach((p,i)=>paint(p,i));controls();
    }
    function paint(part,i){
      const row=q('[data-part="'+i+'"]'),c=row.querySelector('canvas'),ctx=c.getContext('2d');
      const {duration,peaks}=part.source.info,scale=c.width/duration;
      const cursor=cursors.get(part)??Math.round((part.fromMs+part.toMs)/2);
      ctx.clearRect(0,0,c.width,c.height);ctx.fillStyle=getComputedStyle(row).color;
      const w=c.width/peaks.length;
      peaks.forEach((p,n)=>{const x=n*w,h=Math.max(1,p/32768*c.height);ctx.globalAlpha=x>=part.fromMs*scale&&x<=part.toMs*scale ? .85 : .20;ctx.fillRect(x,(c.height-h)/2,w*.8,h);});
      ctx.globalAlpha=1;ctx.fillRect(cursor*scale,0,2,c.height);
      row.querySelector('[data-cursor]').textContent='切点 '+cursor+' 毫秒';
    }
    function edit(){discard();say('已修改 · 请先试听拼接结果，再写入当前台词。');}
    async function inspect(src,name,clip){
      const info=await MW.api.voiceEdit({action:'inspect',source:src,fps,clip});
      return {src,info,name};
    }
    async function add(blob,name){
      const source=await inspect({data:await readBlob(blob)},name);
      if(closed)return;
      edit();parts.push({source,fromMs:0,toMs:source.info.duration});draw();
    }
    async function load(){
      if(!original)return;
      say('正在检查原录音…');
      try{
        if(recipe?.parts.length){
          const sources=new Map(),loaded=[];
          for(const p of recipe.parts){
            if(!sources.has(p.path))sources.set(p.path,await inspect({path:p.path},p.path.split(/[\\/]/).pop()));
            loaded.push({source:sources.get(p.path),fromMs:p.fromMs,toMs:p.toMs});
          }
          parts.push(...loaded);
        }else{
          const source=await inspect({path:original},'原配音',ov.voiceClip);
          parts.push({source,fromMs:source.info.fromMs,toMs:source.info.toMs});
        }
        say('原录音已载入。点波形选切点，或直接改入点、出点（毫秒）。');
      }catch(e){say('原录音未载入：'+e.message+'。添加新录音并应用将替换本句配音引用。');}
      draw();
    }
    function payload(){
      if(parts.some(p=>!Number.isSafeInteger(p.fromMs)||!Number.isSafeInteger(p.toMs)||p.fromMs<0||p.toMs>p.source.info.duration||p.toMs-p.fromMs<10))throw Error('请检查各段的入点和出点，至少保留 10 毫秒。');
      const unique=[...new Set(parts.map(p=>p.source))];
      if(unique.reduce((n,x)=>n+(x.src.data?.length||0),0)>96*1024*1024)throw Error('录音文件合计太大，请分句处理');
      return {fps,lineStart:st.start,start:ov.voiceClip?.start??voices[0]?.frame??st.start,
        threshold:+q('#vsGate').value,trim:q('#vsTrim').checked,align:q('#vsAlign').checked,
        sources:unique.map(s=>s.src),parts:parts.map(p=>({index:unique.indexOf(p.source),fromMs:p.fromMs,toMs:p.toMs}))};
    }
    async function preview(){
      discard();say('正在分析人声和拼接录音…');
      const r=await MW.api.voiceEdit({...payload(),action:'preview'});
      if(closed)return;
      receipt=r.receipt;
      const audio=q('#vsAudio');previewUrl=URL.createObjectURL(new Blob([Uint8Array.from(atob(r.audio),s=>s.charCodeAt(0))],{type:'audio/wav'}));
      audio.src=previewUrl;audio.hidden=false;
      const diff=r.clip.start-st.start;
      say('成品 '+(r.ms/1000).toFixed(2)+' 秒 · 减少 '+r.removedMs+' 毫秒 · 相对台词 '+(diff>0?'+':'')+diff+' 帧'+(r.clip.start+r.clip.frames>st.end?' · 声音超过本句，后句不会后移':''));
      await audio.play().catch(()=>say('请点击播放器试听，确认后再应用。'));
    }
    async function apply(){
      if(!receipt||!listen||!current())throw Error('内容或轨道已改变，请重开人声剪辑');
      const r=await MW.api.voiceEdit({...payload(),action:'apply',receipt});
      if(closed)return;
      if(!current())throw Error('台词已变化，录音已保存为副本，没有覆盖工程。');
      const next=target?changeSoundBox(raw,target.i,()=>r.tag):raw.trimEnd()+r.tag+raw.slice(raw.trimEnd().length);
      if(next===raw)throw Error('找不到原配音标记，未覆盖台词');
      await writeAudio(line,next,'应用人声剪辑',{voiceClip:r.clip,voiceMontage:r.montage,suppressVoiceFallback:null});
      if(!closed){MW.Dialogs.close(true);MW.toast('仅更新本句配音 · Ctrl+Z 可撤销','ok');}
    }
    async function record(){
      if(!navigator.mediaDevices?.getUserMedia||!window.MediaRecorder)throw Error('此环境不支持录音，请改用添加音频');
      q('#vsAudio').pause();say('等待麦克风授权…');
      try{
        stream=await navigator.mediaDevices.getUserMedia({audio:true});
        if(closed){release();return;}
        const chunks=[],rec=new MediaRecorder(stream);let failed=false;
        rec.ondataavailable=e=>{if(e.data.size&&!closed)chunks.push(e.data);};
        rec.onerror=()=>{failed=true;say('录音中断，请重试');release();recorder=null;controls();};
        rec.onstop=()=>{
          release();recorder=null;controls();
          if(!closed&&!failed)task(()=>add(new Blob(chunks,{type:rec.mimeType}),'录音 '+(parts.length+1)));
        };
        rec.start(500);recorder=rec;const start=Date.now();say('录音中…');
        timer=setInterval(()=>{const s=Math.floor((Date.now()-start)/1000);say('录音中 · '+s+' 秒');if(s>=179&&rec.state==='recording')rec.stop();},250);
      }catch(e){release();recorder=null;throw Error('未能录音，请检查麦克风权限。也可以添加音频文件。');}
    }
    MW.Dialogs.open({title:'人声剪辑',eyebrow:'第 '+line+' 行 · 对白',size:'wide',sub:esc(dialog.text.slice(0,120)),
      body:`<div class="vs-body"><div class="vs-tools"><button class="btn primary" id="vsRecord">开始录音</button>
      <button class="btn ghost" id="vsImport">添加音频</button><input type="file" id="vsFiles" hidden multiple accept="audio/*">
      <span class="tiny">按顺序拼接 · 移除不删原文件</span></div><div id="vsParts"></div>
      <div class="vs-tools"><label><input type="checkbox" id="vsAlign" ${recipe?.align===false?'':'checked'}> 人声起点对齐本句</label>
      <label><input type="checkbox" id="vsTrim" ${recipe?.trim?'checked':''}> 缩短长静音</label>
      <label>门限 <input type="number" min="-65" max="-20" id="vsGate" value="${Number(recipe?.threshold)||-42}"> dB</label></div>
      <p class="form-note" id="vsStatus" role="status">停顿小于 450 毫秒时保留；原始录音不改动。</p>
      <audio id="vsAudio" controls hidden></audio></div>`,
      footer:'<span class="tiny">只替换这句的配音，不改变原台词时长。</span><div class="right"><button class="btn ghost" data-close="1">取消</button><button class="btn ghost" id="vsPreview">试听</button><button class="btn primary" id="vsApply" disabled>应用到本句</button></div>',
      onClose(){closed=true;if(recorder?.state==='recording')recorder.stop();release();discard();},
      mount(el){
        box=el;draw();task(load);
        q('#vsImport').onclick=()=>q('#vsFiles').click();
        q('#vsFiles').onchange=e=>{const list=[...e.target.files];e.target.value='';task(async()=>{for(const f of list){if(closed)break;await add(f,f.name);}});};
        q('#vsRecord').onclick=()=>{if(recorder){if(recorder.state==='recording')recorder.stop();}else task(record);};
        q('#vsAudio').onplaying=()=>{if(receipt){listen=true;controls();}};
        q('#vsPreview').onclick=()=>task(preview);q('#vsApply').onclick=()=>task(apply);
        q('.vs-body').oninput=e=>{
          if(!e.target.matches('input:not([type=file])'))return;
          const row=e.target.closest('[data-part]');
          if(row){const i=+row.dataset.part;parts[i][e.target.dataset.edge]=e.target.valueAsNumber;paint(parts[i],i);}
          edit();
        };
        q('#vsParts').onclick=e=>{
          const row=e.target.closest('[data-part]');if(!row||busy||recorder)return;
          const i=+row.dataset.part,p=parts[i],a=e.target.dataset.do;
          if(e.target.matches('canvas')){
            cursors.set(p,Math.round(e.offsetX*p.source.info.duration/e.target.clientWidth));paint(p,i);return;
          }
          if(a==='remove')parts.splice(i,1);
          else if(a==='up'&&i>0)parts.splice(i-1,0,parts.splice(i,1)[0]);
          else if(a==='down'&&i<parts.length-1)parts.splice(i+1,0,parts.splice(i,1)[0]);
          else if(a==='restore'){p.fromMs=0;p.toMs=p.source.info.duration;cursors.delete(p);}
          else if(a==='split'){
            const cut=cursors.get(p)??Math.round((p.fromMs+p.toMs)/2);
            if(cut-p.fromMs<10||p.toMs-cut<10)return say('请在保留范围内选切点，两侧至少保留 10 毫秒');
            parts.splice(i,1,{...p,toMs:cut},{...p,fromMs:cut});
          }else return;
          edit();draw();
        };
      },
    });
  }
  MW.Features.Timeline.openVoiceStudio=show;
})(window.MW);
