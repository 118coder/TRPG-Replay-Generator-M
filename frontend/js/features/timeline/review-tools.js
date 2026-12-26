/* Read-only review sessions and explicit, revision-checked media relinks. */
(function(MW){
  'use strict';
  const T=MW.Features.Timeline;
  const dialog=()=>{const el=document.createElement('dialog');el.className='cm-review-dialog tl-review-dialog';document.body.append(el);el.addEventListener('close',()=>el.remove(),{once:true});return el;};
  T.choose=function(title,text,options){
    const d=dialog();d.innerHTML=`<form method="dialog"><h3>${MW.esc(title)}</h3><p>${MW.esc(text)}</p><div><button value="" autofocus>取消</button>${options.map((x,i)=>`<button value="${MW.esc(x.value)}" class="${i?'':'primary'}">${MW.esc(x.label)}</button>`).join('')}</div></form>`;
    d.showModal();return new Promise(resolve=>d.addEventListener('close',()=>resolve(d.returnValue),{once:true}));
  };
  T.reviewTools=function(ctx){
    const {locate,render,lanes,lineLabel,audioTools}=ctx,{S,esc}=MW;
    const snap={head:true,marker:true,dialog:true,cue:true,audio:true,edge:true};
    const names={head:'播放头',marker:'标记与章节',dialog:'字幕与对白',cue:'画面与效果',audio:'声音',edge:'工程首尾'};
    let missing=null,only=false,pos=-1,session=null;
    const warn=e=>MW.toast(e?.message||String(e),'warn');
    const safe=fn=>()=>Promise.resolve().then(fn).catch(warn);
    function jump(line){const st=MW.stmtOfLine(line);if(!st)return;locate(st.start,false);MW.selectLine(line,{seek:false,reveal:true});}
    function index(){
      const map=new Map(),add=(k,n)=>{if(!k)return;if(!map.has(k))map.set(k,new Set());map.get(k).add(n);};
      for(const seg of S.tl.segments){
        for(const speaker of seg.dialogue?.speakers||[])add('角色 '+speaker.name,seg.line);
        for(const sprite of seg.scene?.sprites||[])for(const v of [sprite.name,sprite.portrait])if(v)add(v,seg.line);
        for(const bubble of seg.scene?.bubbles||[])add(bubble.media,seg.line);
        add(seg.scene?.background?.key,seg.line);add(seg.scene?.music,seg.line);
      }
      for(const a of S.tl.audio||[]){const name=String(a.name||'').replace(/^['"]|['"]$/g,'');add(name,a.line);if(!a.voice)add('音效 '+name,a.line);}
      for(const c of S.tl.cues||[]){add(c.params?.src,c.line);if(c.kind==='audio')add('音效 '+c.params?.src,c.line);}
      return map;
    }
    function references(s){
      const seg=MW.segmentOfLine(s.line),speaker=seg?.dialogue?.speakers||[],keys=s.lane==='sfx'&&s.box?['音效 '+s.box.name]:speaker.map(x=>'角色 '+x.name);
      const cue=s.cue!=null&&S.tl.cues?.[s.cue];if(cue?.kind==='audio')keys.push('音效 '+cue.params.src);
      if(!keys.length)return [];
      return [{label:'反查全部引用',action:()=>{
        const idx=index(),rows=new Map();for(const k of keys)for(const n of idx.get(k)||[])rows.set(n,k);
        const d=dialog();d.innerHTML=`<form method="dialog"><h3>${esc(keys.join('、'))} · ${rows.size} 处</h3><section>${[...rows].sort((a,b)=>a[0]-b[0]).map(([n,k])=>`<button data-ref="${n}">${n} · ${esc(k)} · ${esc(lineLabel(n,34))}</button>`).join('')}</section><div><button>关闭</button></div></form>`;
        const base=S.tl;d.onclick=e=>{const n=+e.target.dataset.ref;if(n&&base===S.tl)jump(n);};d.showModal();
      }}];
    }
    function matchTable(rows){
      const idx=index(),list=[];
      for(const m of rows){const ids=new Set([...(idx.get(m.name)||[]),...(idx.get(m.path)||[])]);
        if(m.line&&m.field!=='filepath')ids.add(m.line);
        for(const n of ids)if(MW.stmtOfLine(n))list.push({n,m});
        if(!ids.size)list.push({n:0,m});
      }
      return list.sort((a,b)=>(MW.stmtOfLine(a.n)?.start??Infinity)-(MW.stmtOfLine(b.n)?.start??Infinity));
    }
    function filter(){
      if(!lanes())return;
      const keep=only&&missing?new Set(missing.map(i=>i.n)):null;
      for(const el of lanes().querySelectorAll('.clip[data-line]'))el.classList.toggle('tl-screened',!!keep&&!keep.has(+el.dataset.line));
      MW.$('#tlReview')?.classList.toggle('tl-only-missing',!!keep);
    }
    async function scan(action){
      if(!missing){const doc=S.doc,tl=S.tl,report=await MW.api.relink(doc,{});if(doc!==S.doc||tl!==S.tl)return;missing=matchTable(report.missing);pos=-1;}
      if(!missing.length)return MW.toast('当前工程没有缺失的文件引用','ok');
      if(action==='only'){only=!only;filter();MW.toast(only?'只显示缺件所在行 · 菜单可恢复':'已显示全部片段','ok');if(!only)return;}
      pos=(pos+1)%missing.length;const {n,m}=missing[pos];if(n)jump(n);else library(m);
      MW.toast(`${pos+1}/${missing.length} · ${n?'第 '+n+' 行':'素材库'} · ${m.name} · ${m.file}`,'warn',3400);
    }
    function library(m){
      const type=Object.entries(S.summary?.mediaByType||{}).find(([,v])=>Array.isArray(v)&&v.includes(m.name))?.[0];
      const sound=/Audio|BGM/i.test(type)||/\.(?:wav|mp3|flac|ogg|m4a)$/i.test(m.path),video=/\.(?:mp4|mov|mkv|webm)$/i.test(m.path),cast=/Animation|Sprite/i.test(type);
      const name=cast?S.tl.segments.flatMap(x=>x.scene?.sprites||[]).find(x=>x.portrait===m.name)?.name||m.name:m.name;
      S.ui.libTab=sound?'audio':video?'video':cast?'cast':'scene';const body=MW.$('#libBody');if(body)body.hidden=false;
      MW.selectLibAsset?.({name,kind:sound?(type==='BGM'?'bgm':'sfx'):video?'video':cast?'cast':/Bubble/.test(type)?'bubble':'bg',path:m.path});
      const target=[...body?.querySelectorAll('[data-name],[data-char],[data-path]')||[]].find(el=>el.dataset.name===name||el.dataset.char===name||el.dataset.path===m.path);
      target?.scrollIntoView({block:'center'});if(m.line&&m.field!=='filepath')jump(m.line);
    }
    const norm=p=>String(p||'').replace(/\\/g,'/').toLowerCase();
    async function prReport(host,report,progress){
      host.replaceChildren();if(!report.missing.length)return;
      const doc=S.doc;let version=S.tl,plan=await MW.api.relink(doc,{});
      if(!host.isConnected||doc!==S.doc||version!==S.tl)return;
      const find=path=>{
        const exact=plan.missing.filter(m=>norm(m.path)===norm(path));if(exact.length)return exact;
        const close=plan.missing.filter(m=>norm(path).endsWith('/'+norm(m.file))||norm(m.path).endsWith('/'+norm(path)));
        return new Set(close.map(m=>norm(m.path))).size===1?close:[];
      };
      let busy=false;const open=new Set(report.missing);
      for(const path of report.missing){
        const row=document.createElement('div');let items=find(path);row.className='tl-repair';
        row.innerHTML=`<span>${esc(path)}</span><button type="button" class="btn small" data-go>定位素材</button><button type="button" class="btn small" data-repair>替换并复查</button>`;host.append(row);
        const go=row.querySelector('[data-go]'),replace=row.querySelector('[data-repair]');
        go.onclick=()=>{if(busy||doc!==S.doc||S.tl!==version)return;MW.Dialogs.close();library(items[0]||{name:path.split(/[\\/]/).pop(),path});};
        if(!items.length){replace.disabled=true;replace.title='未匹配到唯一工程引用，请先定位素材';continue;}
        replace.onclick=safe(async()=>{
          if(busy)return;items=find(path);if(!items.length)throw Error('目标引用已变化，请重新检查');busy=true;replace.disabled=true;
          try{
            const check=()=>{if(!host.isConnected||doc!==S.doc||S.tl!==version)throw Error('工程已变化，请重新检查素材');};check();
            const next=(await MW.native.prompt(`替换「${items[0].name}」的 ${items.length} 处引用，原文件保留。请输入完整文件路径。`,'','找回素材'))?.trim();if(!next)return;check();
            const payload={ifRevision:plan.revision,choices:items.map(x=>({id:x.id,path:next}))};
            const preview=await MW.api.relink(doc,payload);check();
            if(!preview.changes.length||!await MW.native.confirm(preview.changes.map(x=>x.before+' → '+x.after).join('\n'),'确认新路径'))return;
            check();const res=await MW.api.relink(doc,{...payload,apply:true});check();
            if(!res.updated||JSON.stringify(preview.changes)!==JSON.stringify(res.changes))throw Error('素材已变化，请重新检查');
            MW.mark('找回 PR 交接素材');MW.EditWorkspace.restore(res.updated);MW.EditWorkspace.bindCopy(doc,res.updated);Object.assign(doc,res.updated);MW.emit('doc',{willCompile:true});await MW.compileNow();
            version=S.tl;check();const result=await MW.api.prHandoff({action:'recheck',path:next});check();
            row.textContent=result.available?`已补齐 ${items[0].name} · 仅复查 ${result.checked} 个文件`:'此文件无法交接，请重新选择';
            if(result.available)open.delete(path);
            progress?.(`本次复查 ${result.checked} 个文件 · 剩余 ${open.size} 项未补齐`);
            // Offsets in subsequent link IDs may change after a replacement. Refresh
            // location data without touching the filesystem for unchanged entries.
            const rest=plan.missing.filter(x=>!items.includes(x));
            if(!rest.length)plan={missing:[]};else{plan=await MW.api.relink(doc,{},rest.map(x=>x.path));check();}
          }finally{busy=false;replace.disabled=false;}
        });
      }
    }
    function cancel(){if(session){session.close();session=null;}}
    async function compare(span){
      const prev=S.undo.at(-1);if(!prev||!span)return warn('请先完成一次编辑，并选中要对比的片段或范围');
      const after={doc:S.doc,tl:S.tl,summary:S.summary},before=await MW.api.compile(prev.doc);
      if(S.undo.at(-1)!==prev||S.doc!==after.doc||S.tl!==after.tl||S.mode!=='pro')return;
      const versions=[{doc:prev.doc,tl:before.timeline,summary:before.summary},after];
      const end=Math.min(span.end,after.tl.totalFrames,before.timeline.totalFrames);if(span.start>=end)throw Error('这段时间在上一次编辑前没有内容');
      MW.pause();audioTools.silence();cancel();const d=session=dialog();d.classList.add('tl-proof');
      d.innerHTML=`<h3>对比 · ${esc(prev.label)} · ${span.start}–${end-1} 帧</h3><canvas width="960" height="540"></canvas><div><button data-side="0">A 编辑前</button><button data-side="1">B 编辑后</button><output></output><button data-close>关闭</button></div>`;
      const cv=d.querySelector('canvas');let raf=0,running=false,side=0,origin=0;
      function stop(){if(!running)return;running=false;cancelAnimationFrame(raf);delete S.comparisonFrame;MW.Sound.setPlaying(false);MW.Sound.restart();}
      function play(n){
        stop();MW.Sound.restart();side=n;running=true;origin=performance.now();MW.Sound.unlock();
        for(const b of d.querySelectorAll('[data-side]'))b.classList.toggle('primary',+b.dataset.side===n);
        tick(origin);
      }
      function tick(at){
        if(!running||!d.open)return stop();
        const v=versions[side],t=span.start+Math.floor((at-origin)*v.tl.fps/1000);
        if(t>=end)return stop();
        const saved={doc:S.doc,tl:S.tl,summary:S.summary,time:S.time,playing:S.playing,tts:S.tts};
        try{
          S.summary=v.summary;MW.Stage.proof(cv,v.doc,v.tl,t);
          Object.assign(S,v,{time:t,playing:true,tts:false,comparisonFrame:t});MW.Sound.onSegment(MW.segAt(t));
        }finally{Object.assign(S,saved);}
        d.querySelector('output').textContent=`${t} 帧`;raf=requestAnimationFrame(tick);
      }
      d.onclick=e=>{if(e.target.dataset.side!=null)play(+e.target.dataset.side);else if(e.target.closest('[data-close]'))d.close();};
      d.addEventListener('close',()=>{stop();if(session===d)session=null;MW.Stage.invalidate?.();},{once:true});d.showModal();play(0);
    }
    function menu(span){
      const r=span&&{start:span.start,end:span.end,timeline:S.tl};
      return [{label:'导出这个范围…',disabled:!r,action:()=>MW.Dialogs.openExport('video',r)},
        {label:'对比上次编辑前后…',disabled:!r||!S.undo.length,action:safe(()=>compare(r))},
        {label:'定位下一处缺件',action:safe(()=>scan('next'))},
        {label:only?'恢复全部片段':'只看缺件所在行',action:safe(()=>scan('only'))},
        {label:'自动吸附到',children:Object.keys(names).map(k=>({label:(snap[k]?'✓ ':'　')+names[k],action:()=>{snap[k]=!snap[k];}}))},
        {label:'重叠声音自动分轨 / 恢复',action:audioTools.toggle}];
    }
    function bind(){for(const type of ['project','edit-source','mode','compiled'])MW.on(type,()=>{cancel();missing=null;pos=-1;only=false;filter();});}
    return {menu,bind,snap,references,filter,prReport};
  };
})(window.MW);
