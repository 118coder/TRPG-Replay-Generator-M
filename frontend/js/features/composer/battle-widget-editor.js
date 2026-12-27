/* The layout draft belongs to the appearance editor. Only an explicit image
   import creates a project media entry; cancelling never publishes a layout. */
(function(MW){
  'use strict';
  const {BattleWidgets:W,BattleAppearance:A,clamp}=MW;
  const {BattlePanels:P,BattleDocument:B}=MW.Features.Composer;
  function create({root,canvas,form,draft,initial,render,preview,signal}){
    const style=draft.appearance,nav=root.querySelector('#btWidgetList');
    let current=W.keys.find(k=>W.setting(draft,k).enabled)||'round',drag=null,revision;
    const info=()=>W.setting(draft,current);
    const update=changes=>{
      const group=style.widgets??={},item=group[current]??={};
      Object.assign(item,{enabled:true},changes);
      if(current==='round')style.round=item.enabled;
    };
    function list(show){
      nav.innerHTML=W.keys.map(key=>{
        const v=W.setting(draft,key);
        return `<div><input type="checkbox" aria-label="显示${v.name}" data-widget-on="${key}" ${v.enabled?'checked':''}><button type="button" data-widget="${key}" aria-pressed="${show&&current===key}">${v.name}</button></div>`;
      }).join('');
      canvas.classList.toggle('bt-place',show);
    }
    function select(key,enabled){
      if(!W.keys.includes(key))return;
      current=key;
      if(enabled!=null||!info().enabled)update({enabled:enabled??true});
      render();
    }
    function panel(){
      const v=info(),sample=initial.sample;
      // Rebuild on a tab change, not on every pointermove. Only appearance
      // changes in this tab; the immutable replay and its camera stay valid.
      revision=initial.build(sample?{...draft,moves:sample.moves}:draft);
      const images=[['','默认底板'],...A.library().backgrounds.map(m=>[m.name,m.name])];
      if(v.background&&!images.some(([k])=>k===v.background))images.push([v.background,'找不到 · '+v.background]);
      const number=(k,title,max)=>`<label>${title}<input class="input" data-widget-field="${k}" type="number" min="0" max="${max}" value="${v[k]}"></label>`;
      return `<b class="bt-section">${v.name}${v.enabled?'':' · 未启用'}</b><small>${v.help}</small>
        <label>图片 · 媒体库<select class="select" data-widget-field="background">${P.opts(images,v.background)}</select></label>
        <label class="bt-import">导入图片到媒体库 · ${v.w} × ${v.h}<input type="file" id="btWidgetFile" accept="image/png,image/jpeg,image/webp"></label>
        <small>图片铺满底板。取消编辑也会保留导入的素材。</small>
        <label>显示字体<select class="select" data-widget-field="font">${P.opts(Object.entries(W.fonts).map(([k,f])=>[k,f[0]]),v.font)}</select></label>
        <div class="bt-config"><label class="bt-color"><input type="color" data-widget-field="color" value="${v.color}">字色</label><label>字号<input type="number" class="input" min="18" max="48" data-widget-field="size" value="${v.size}"></label></div>
        <div class="bt-config">${number('x','横坐标 X',1920-v.w)}${number('y','纵坐标 Y',1080-v.h)}</div>
        <button class="btn small ghost" type="button" data-widget-reset>恢复默认位置</button>`;
    }
    function draw(){
      return B.preview(canvas,revision,initial.sample?.frame??revision.plan.items.at(-1)?.hit??0);
    }
    function coordinates(x,y){
      const v=info();
      update({x:clamp(Math.round(x),0,1920-v.w),y:clamp(Math.round(y),0,1080-v.h)});
      for(const k of ['x','y'])form.querySelector(`[data-widget-field=${k}]`).value=info()[k];
      preview();
    }
    function change(el,commit){
      const key=el.dataset.widgetField;if(!key)return;
      const numeric=el.type==='number';
      if(numeric&&!Number.isFinite(el.valueAsNumber)){
        if(commit)el.value=info()[key];return;
      }
      const wasOff=!info().enabled;
      const value=numeric?clamp(Math.round(el.valueAsNumber),+el.min,+el.max):el.value;
      update({[key]:value});
      if(numeric&&commit)el.value=value;
      if(wasOff){list(true);form.querySelector('.bt-section').textContent=info().name;}
      preview();
    }
    function useImage(src){
      // Reuse the regular media codec and its unique-name logic. The existing
      // packer, file relocation and offline renderer all know Background paths.
      const existing=A.library().backgrounds.find(m=>m.args?.filepath===src);
      const media=MW.MediaCodec.parseMediaText(MW.S.doc.media||'');
      const name=existing?.name||MW.Features.EchoNormal.createMediaOps({MW,S:{media}}).addMedia('Background',src,'战斗控件_'+current);
      if(!name)throw Error('图片没能加入媒体库，请检查当前工程。');
      update({background:name});render();
    }
    // The canvas can be letterboxed in a short window. Map only its actual
    // 16:9 content, not the outer CSS box, to the 1920×1080 stage.
    function point(e){
      const r=canvas.getBoundingClientRect(),scale=Math.min(r.width/1920,r.height/1080);
      return [(e.clientX-r.left-r.width/2)/scale+960,(e.clientY-r.top-r.height/2)/scale+540];
    }
    const stop=()=>{drag=null;};
    canvas.addEventListener('pointerdown',e=>{
      if(!canvas.classList.contains('bt-place')||drag||e.button!==0)return;
      const [x,y]=point(e),key=[...W.keys].reverse().find(k=>{
        const v=W.setting(draft,k);return v.enabled&&x>=v.x&&x<v.x+v.w&&y>=v.y&&y<v.y+v.h;
      });
      if(!key)return;
      if(current!==key)select(key);
      const v=info();drag={id:e.pointerId,dx:x-v.x,dy:y-v.y};canvas.setPointerCapture(e.pointerId);
    },{signal});
    canvas.addEventListener('pointermove',e=>{
      if(drag?.id!==e.pointerId)return;
      const [x,y]=point(e);coordinates(x-drag.dx,y-drag.dy);
    },{signal});
    for(const type of ['pointerup','pointercancel','lostpointercapture'])canvas.addEventListener(type,e=>{if(e.pointerId===drag?.id)stop();},{signal});
    return {list,select,panel,draw,change,useImage,stop,reset(){const v=W.specs[current];update({x:v.x,y:v.y});render();}};
  }
  MW.Features.Composer.BattleWidgetEditor={create};
})(window.MW);
