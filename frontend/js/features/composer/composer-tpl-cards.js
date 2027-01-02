/* Layer: feature (composer)
 * Responsibility: Drag ghost/drop hints, template card canvas preview/hover loop, and placement insertion (`insertAtPlacement`).
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerTplCards(ctx) -> { removeDragGhost, makeDragGhost, clearDropHints, setDropPill, stopTplHover, getTplDoc, paintSingleTplCanvas, paintTemplateCards, startTplHover, insertAtPlacement }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerTplCards(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, E, builtInVideo, layerGroups, make, now, opt, remember,
      render, root, stop, tplDocCache, key, nextNullName, nextSolidName, sync,
      tick, timeline,
      $,
      esc, clamp,
    } = ctx;

    function removeDragGhost(){if(st.dragGhostEl){st.dragGhostEl.remove();st.dragGhostEl=null;}}
    function makeDragGhost(badge,name,isGlobal){
      removeDragGhost();
      const el=document.createElement('div');
      el.className='cm-drag-ghost'+(isGlobal?' is-global':'');
      el.innerHTML=`<em>${esc(badge||'fx')}</em><span>${esc(name||'效果')}</span>`;
      document.body.appendChild(el);
      st.dragGhostEl=el;
      return el;
    }
    function clearDropHints(){
      root.classList.remove('cm-fx-dragging');
      root.querySelectorAll('.cm-drop-hover,.cm-drop-above,.cm-drop-below,.cm-drop-middle,.cm-fx-drop-target,.cm-fx-drop-blocked,.cm-has-fx-target').forEach(x=>{
        x.classList.remove('cm-drop-hover','cm-drop-above','cm-drop-below','cm-drop-middle','cm-fx-drop-target','cm-fx-drop-blocked','cm-has-fx-target');
        x.style.removeProperty('--drop-x');
      });
      root.querySelectorAll('.cm-fx-drop-pill').forEach(el=>el.remove());
    }
    function setDropPill(host,text,kind='ok'){
      if(!host)return;
      const pill=document.createElement('span');
      pill.className='cm-fx-drop-pill is-'+kind;
      pill.textContent=text;
      host.appendChild(pill);
    }
    function stopTplHover(){
      if(st.tplHoverRaf){cancelAnimationFrame(st.tplHoverRaf);st.tplHoverRaf=0;}
      if(st.tplHoverCard){
        const cv=st.tplHoverCard.querySelector('canvas[data-tpl-idx]');
        const bar=st.tplHoverCard.querySelector('.cm-tpl-play-bar i');
        if(bar)bar.style.width='0%';
        if(cv)paintSingleTplCanvas(cv,0.45);
        st.tplHoverCard=null;
      }
    }
    function getTplDoc(item){
      if(!item||!item.line)return null;
      const key=(item.id||item.name||'')+'|'+item.line.length+'|'+item.line.slice(0,32);
      if(tplDocCache.has(key))return tplDocCache.get(key);
      let d=null;
      try{d=E.decode(item.line);}catch{d=null;}
      if(tplDocCache.size>64)tplDocCache.clear();
      tplDocCache.set(key,d);
      return d;
    }
    let tplFullCv=null, tplFullCtx=null;
    function paintSingleTplCanvas(cv,norm=0.45){
      const idx=+cv.dataset.tplIdx,item=st.templates[idx];
      const d=getTplDoc(item);
      const g=cv.getContext('2d');if(!g)return;
      const cw=cv.width,ch=cv.height;
      g.save();g.setTransform(1,0,0,1,0,0);g.clearRect(0,0,cw,ch);
      if(!d){g.restore();return;}
      const f=clamp(Math.round(Math.max(0,d.n-1)*norm),0,Math.max(0,d.n-1));
      try{
        if(!tplFullCv){
          tplFullCv=document.createElement('canvas');
          tplFullCv.width=1920;tplFullCv.height=1080;
          tplFullCtx=tplFullCv.getContext('2d');
        }
        if(tplFullCtx){
          E.render(tplFullCtx,d,f,false,'tpl-thumb');
          g.drawImage(tplFullCv,0,0,1920,1080,0,0,cw,ch);
        }
      }catch(_){}
      g.restore();
    }
    let tplPaintToken=0;
    function paintTemplateCards(host){
      if(!host)return;
      const token=++tplPaintToken;
      const cvs=Array.from(host.querySelectorAll('canvas[data-tpl-idx]'));
      let idx=0;
      const step=()=>{
        if(token!==tplPaintToken||!host.isConnected||!st.active||st.page!=='templates')return;
        const end=Math.min(cvs.length,idx+2);
        for(;idx<end;idx++){
          const cv=cvs[idx];
          if(st.tplHoverCard&&st.tplHoverCard.contains(cv))continue;
          paintSingleTplCanvas(cv,0.45);
        }
        if(idx<cvs.length)requestAnimationFrame(step);
      };
      step();
      clearTimeout(st.tplRepaintTimer);
      st.tplRepaintTimer=setTimeout(()=>{
        if(token===tplPaintToken&&st.active&&st.page==='templates'&&host.isConnected){
          idx=0;requestAnimationFrame(step);
        }
      },420);
    }
    function startTplHover(card){
      if(window.matchMedia?.('(prefers-reduced-motion: reduce)').matches)return;
      stopTplHover();
      const cv=card.querySelector('canvas[data-tpl-idx]');
      if(!cv)return;
      const item=st.templates[+cv.dataset.tplIdx],d=getTplDoc(item);
      if(!d||d.n<2)return;
      st.tplHoverCard=card;
      const bar=card.querySelector('.cm-tpl-play-bar i');
      const durMs=Math.max(800,Math.min(6000,(d.n/(d.fps||30))*1000));
      const t0=performance.now();
      let lastDraw=0;
      const tick=now=>{
        if(st.tplHoverCard!==card||!st.active||st.page!=='templates'||!cv.isConnected){stopTplHover();return;}
        if(now-lastDraw>=40){
          lastDraw=now;
          const p=((now-t0)%durMs)/durMs;
          paintSingleTplCanvas(cv,p);
          if(bar)bar.style.width=(p*100).toFixed(1)+'%';
        }
        st.tplHoverRaf=requestAnimationFrame(tick);
      };
      st.tplHoverRaf=requestAnimationFrame(tick);
    }
    function insertAtPlacement(type,placement,opt={}){
      const targetId=placement?.targetId||0,zone=placement?.zone||'below',at=placement?.frame!=null?E.frame(placement.frame,st.doc.n):now();
      const parent=st.compScope&&st.doc.layers.find(l=>l.id===st.compScope);
      if(parent?.lock)throw Error('当前组合已锁定，不能新增图层');
      const draft={...st.doc,layers:st.doc.layers.slice()};
      let made;
      if(type==='调整图层'){
        if(draft.layers.length>=256)throw Error('单个模板最多 256 层');
        made=make(draft,'效果','',0,st.doc.n,'adjust.layer','调整图层');
        made.fx='adjust.layer';made.target=0;made.p={};made.keys=[E.numKey(0)];
      }else if(type==='纯色图层'){
        if(draft.layers.length>=256)throw Error('单个模板最多 256 层');
        made=make(draft,'场景','#ffffff',0,st.doc.n,'',nextSolidName());
        made.extra={...(made.extra||{}),isSolid:true};made.keys=[E.numKey(0,960,540,100,0,100)];
        draft.layers.splice(draft.layers.indexOf(made),1);draft.layers.push(made);
      }else if(type==='空对象'){
        if(draft.layers.length>=256)throw Error('单个模板最多 256 层');
        made=make(draft,'组合','',0,st.doc.n,'',nextNullName());
        made.extra={...(made.extra||{}),nullObject:true};made.keys=[E.numKey(0,960,540,100,0,100)];
      }else{
        const dur=type==='视频'?Math.round(.7*st.doc.fps):0,b=dur?Math.min(st.doc.n,at+dur):st.doc.n;
        const src=opt.src||(type==='视频'?builtInVideo:type==='场景'?'bg:street':type==='文字'?'在这里写文字':'');
        made=make(draft,type,src,at,b,type==='文字'?'text.title':'',opt.name||'');
        made.off=false;made.extra=made.extra||{};made.extra.isContainer=true;
      }
      if(targetId){
        const ti=draft.layers.findIndex(x=>x.id===targetId);
        const mi=draft.layers.indexOf(made);
        if(ti>=0&&mi>=0){
          draft.layers.splice(mi,1);
          const nt=draft.layers.findIndex(x=>x.id===targetId);
          // 时间轴显示倒序：'above' 插到目标之后（更高渲染层），'below' 插到目标之前（更低渲染层）
          const ins=zone==='below'?nt:nt+1;
          draft.layers.splice(clamp(ins,0,draft.layers.length),0,made);
        }
      }
      if(parent){made.parent=parent.id;E.validateGroups(draft.layers);}
      const onto=draft.layers.find(l=>l.id===targetId);
      if(onto?.extra?.folder?.id&&layerGroups?.isOpen(onto.extra.folder.id)){
        made.extra={...made.extra,folder:{...onto.extra.folder}};
      }
      stop();remember();st.doc.layers=draft.layers;
      st.selected=made.id;st.selectedIds=new Set([made.id]);if(zone==='middle'&&!['调整图层','纯色图层','空对象'].includes(type))st.head=at;
      st.selectedPropKeys.clear();render();
      // 添加成功但被原筛选挡住时，才清理筛选；保留仍能看到结果的搜索。
      if(st.page==='edit'&&!$(`[data-row="${made.id}"]`)&&(st.tlFilter||st.tlCat!=='all')){
        st.tlFilter='';st.tlCat='all';timeline();sync();
      }
      $(`[data-row="${made.id}"] .cm-layer-label`)?.scrollIntoView({block:'nearest',inline:'nearest'});
      MW.toast(`已添加「${made.name}」 · 第 ${made.a} 帧开始`,'ok',1500);
    }

    return { removeDragGhost, makeDragGhost, clearDropHints, setDropPill, stopTplHover, getTplDoc, paintSingleTplCanvas, paintTemplateCards, startTplHover, insertAtPlacement };
  }

  MW.Features.Composer.createComposerTplCards = createComposerTplCards;
})();
