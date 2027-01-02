/* Layer: feature (composer)
 * Responsibility: Drag-and-drop reordering, library/bin drops, and effect drops onto stage or timeline.
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerDnd(ctx) -> { bindDnd }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerDnd(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, clearDropHints, current, desk, error, here, insertAtPlacement, layerOrder,
      makeDragGhost, now, remember, removeDragGhost, render, root, run, seek,
      select, setDropPill, applyFxEntryToLayer, applyUserPreset, pickedIds, placeLayers, visibleDisplayOrder,
      $,
    } = ctx;

    function bindDnd() {
      root.addEventListener('dragstart',e=>{
        if(!st.active||st.page!=='edit'||!st.doc)return;
        const slot=e.target.closest('[data-slot-drag]');
        if(slot){try{e.dataTransfer.setData('text/plain','mw-slot:'+slot.dataset.slotDrag);e.dataTransfer.effectAllowed='copyMove';}catch(_){}return;}
        const binAsset=e.target.closest('[data-bin-asset]');
        if(binAsset){st.binDragActive=st.mediaBin?.parsePayload(binAsset.dataset.binAsset)?.type||true;try{e.dataTransfer.setData('text/plain','mw-bin-asset:'+binAsset.dataset.binAsset);e.dataTransfer.effectAllowed='copy';}catch(_){}return;}
        const bin=e.target.closest('[data-bin-drag]');
        if(bin){st.binDragActive=bin.dataset.binType||true;try{e.dataTransfer.setData('text/plain','mw-bin:'+bin.dataset.binDrag);e.dataTransfer.effectAllowed='copy';}catch(_){}return;}
        const fxpDrag=e.target.closest('[data-fxp-drag]');
        if(fxpDrag){
          const raw=fxpDrag.dataset.fxpDrag||'';
          const name=(fxpDrag.querySelector('.cm-fxp-name')?.textContent||fxpDrag.textContent||'效果').trim();
          const badge=(fxpDrag.querySelector('.cm-fxp-badge')?.textContent||'fx').trim();
          const isGlobal=raw.startsWith('mw-adjust:')||raw.startsWith('mw-memory:')||raw==='mw-preset:transform.flipX'||raw==='mw-preset:transform.flipY';
          st.fxDragMeta={raw,name,badge,isGlobal};
          root.classList.add('cm-fx-dragging');
          try{
            e.dataTransfer.setData('text/plain',raw);
            e.dataTransfer.effectAllowed='copy';
            if(e.dataTransfer.setDragImage)e.dataTransfer.setDragImage(makeDragGhost(badge,name,isGlobal),18,15);
          }catch(_){}
          return;
        }
        const layerDrag=e.target.closest('[data-layer-drag]');
        if(layerDrag){
          const id=+layerDrag.dataset.layerDrag,picked=pickedIds(id);
          try{
            layerOrder.plan(st.doc,visibleDisplayOrder(),picked,'above',id);
            e.dataTransfer.setData('text/plain','mw-layer-reorder:'+id);e.dataTransfer.effectAllowed='move';
            st.sorting={doc:st.doc,id,picked};
          }catch(err){e.preventDefault();st.sorting=null;MW.toast(err.message,'warn',1800);}
          return;
        }
        const preset=e.target.closest('[data-preset-drag]');
        if(preset){
          const id=preset.dataset.presetDrag||'';
          const raw='mw-preset:'+id;
          const name=(preset.textContent||'效果').trim();
          const isGlobal=id==='transform.flipX'||id==='transform.flipY';
          st.fxDragMeta={raw,name,badge:'fx',isGlobal};
          root.classList.add('cm-fx-dragging');
          try{
            e.dataTransfer.setData('text/plain',raw);
            e.dataTransfer.effectAllowed='copy';
            if(e.dataTransfer.setDragImage)e.dataTransfer.setDragImage(makeDragGhost('fx',name,isGlobal),18,15);
          }catch(_){}
          return;
        }
        const fxDrag=e.target.closest('[data-fx-drag]');
        if(fxDrag){
          const card=fxDrag.closest('.cm-fx-card[data-fx-card]');
          if(card){
            try{
              e.dataTransfer.setData('text/plain','mw-fxcard:'+fxDrag.dataset.fxDrag);
              e.dataTransfer.effectAllowed='move';
              if(e.dataTransfer.setDragImage)e.dataTransfer.setDragImage(card,Math.min(48,Math.max(12,card.offsetWidth/2)),14);
            }catch(_){}
          }
          return;
        }
        if(e.target.closest('#cmControls .cm-fx-body,#cmControls .cm-fx-card :is(input,select,textarea,.cm-fx-param)')){e.preventDefault();return;}
        const card=e.target.matches&&e.target.matches('.cm-fx-card[data-fx-card]')?e.target:null;
        if(card){try{e.dataTransfer.setData('text/plain','mw-fxcard:'+card.dataset.fxCard);e.dataTransfer.effectAllowed='move';}catch(_){}}
      });
      function dropTarget(e){
        if(!st.active||st.page!=='edit'||!st.doc)return null;
        const z=e.target.closest(st.fxDragMeta?'#cmStage,#cmTracks,.cm-bottom,#cmControls':'#cmStage,#cmTracks,.cm-bottom,#cmControls .cm-fx-card');
        return z;
      }
      root.addEventListener('dragover',e=>{
        const z=dropTarget(e);if(!z)return;
        const t=(e.dataTransfer&&e.dataTransfer.types)||[];
        if(![...t].includes('text/plain')&&![...t].some(x=>x==='Text'))return;
        e.preventDefault();
        clearDropHints();
        if(st.sorting){
          const row=layerOrder.rowAt(e.target),host=row?.querySelector('.cm-track')||z;
          try{
            if(st.sorting.doc!==st.doc)throw Error('演出已切换，请重新拖动');
            const side=layerOrder.over(row,e.clientY),target=+row.dataset.row;
            const next=layerOrder.plan(st.doc,visibleDisplayOrder(),st.sorting.picked,side,target);
            e.dataTransfer.dropEffect='move';
            if(!next){setDropPill(host,'位置不变');return;}
            row.classList.add('cm-drop-'+side);
            setDropPill(host,`${st.sorting.picked.length} 层 → 「${st.doc.layers.find(l=>l.id===target)?.name}」${side==='above'?'上方':'下方'}`);
          }catch(err){e.dataTransfer.dropEffect='none';setDropPill(host,err.message,'blocked');}
          return;
        }
        if(st.fxDragMeta){
          root.classList.add('cm-fx-dragging');
          const rowTarget=layerOrder.rowAt(e.target),id=rowTarget?.dataset.row||z.closest('#cmControls')?.querySelector('.cm-fx-cards[data-owner]')?.dataset.owner;
          const why=desk.target(st.fxDragMeta.raw,st.doc.layers.find(l=>l.id===+id)||current());
          if(why){e.dataTransfer.dropEffect='none';rowTarget?.classList.add('cm-fx-drop-blocked');setDropPill(rowTarget?.querySelector('.cm-track')||z,why,'blocked');return;}
          if(z.closest('#cmTracks,.cm-bottom')){
            const tracks=$('#cmTracks');
            const row=layerOrder.rowAt(e.target);
            if(row){
              const ly=st.doc.layers.find(x=>x.id===+row.dataset.row);
              if(st.fxDragMeta.isGlobal){
                const rr=row.getBoundingClientRect(),above=(e.clientY-rr.top)<rr.height/2;
                row.classList.add(above?'cm-drop-above':'cm-drop-below');
                setDropPill(row.querySelector('.cm-track')||row,`插入到${above?'上方':'下方'} · ${st.fxDragMeta.name}`,'global');
              }else if(ly?.lock){
                try{e.dataTransfer.dropEffect='none';}catch(_){}
                row.classList.add('cm-fx-drop-blocked');
                setDropPill(row.querySelector('.cm-track')||row,`「${ly.name}」已锁定 · 无法挂载`,'blocked');
              }else if(ly){
                try{e.dataTransfer.dropEffect='copy';}catch(_){}
                if(tracks)tracks.classList.add('cm-has-fx-target');
                row.classList.add('cm-fx-drop-target');
                setDropPill(row.querySelector('.cm-track')||row,`松开挂载到「${ly.name}」 · ${st.fxDragMeta.name}`,'ok');
              }
            }else if(tracks){
              tracks.classList.add('cm-drop-hover');
              const cur=current();
              setDropPill(tracks,st.fxDragMeta.isGlobal?`松开新建全局层 · ${st.fxDragMeta.name}`:(cur?`松开应用到「${cur.name}」 · ${st.fxDragMeta.name}`:`松开添加 · ${st.fxDragMeta.name}`),st.fxDragMeta.isGlobal?'global':'ok');
            }
            return;
          }
          if(z.closest('#cmControls')){
            const cardsHost=z.querySelector('.cm-fx-cards')||z;
            const ownerId=+cardsHost.dataset?.owner||0;
            const owner=st.doc.layers.find(x=>x.id===ownerId)||current();
            cardsHost.classList.add('cm-drop-hover');
            setDropPill(cardsHost,owner?`松开添加到「${owner.name}」 · ${st.fxDragMeta.name}`:`松开添加 · ${st.fxDragMeta.name}`,st.fxDragMeta.isGlobal?'global':'ok');
            return;
          }
          if(z.id==='cmStage'){
            const cur=current();
            z.classList.add('cm-drop-hover');
            setDropPill(z,st.fxDragMeta.isGlobal?`松开新建全局层 · ${st.fxDragMeta.name}`:(cur?`松开应用到「${cur.name}」 · ${st.fxDragMeta.name}`:`松开添加 · ${st.fxDragMeta.name}`),st.fxDragMeta.isGlobal?'global':'ok');
            return;
          }
        }
        try{e.dataTransfer.dropEffect=e.dataTransfer.effectAllowed==='move'?'move':'copy';}catch(_){}
        if(st.binDragActive&&st.mediaBin&&z.closest('#cmTracks,.cm-bottom')){
          const row=layerOrder.rowAt(e.target);
          const tr=row?.querySelector('.cm-track')||e.target.closest('.cm-track')||$('#cmTracks .cm-ruler .cm-track');
          const info=st.mediaBin.dropPlacement(row,e.clientY,tr,e.clientX,st.doc.n);
          if(row){
            row.classList.add('cm-drop-'+info.zone);
            if(info.zone==='middle'&&tr){row.style.setProperty('--drop-x',(info.frame/Math.max(1,st.doc.n-1)*100).toFixed(2)+'%');}
          }else z.classList.add('cm-drop-hover');
          const frame=['调整图层','纯色图层','空对象'].includes(st.binDragActive)?0:info.frame;
          const place=info.zone==='below'?'下方':'上方';
          setDropPill(row?tr:z,`${row?place+' · ':''}新增${typeof st.binDragActive==='string'?st.binDragActive:'素材'} · 第 ${frame} 帧`);
          return;
        }
        z.classList.add('cm-drop-hover');
      });
      root.addEventListener('dragleave',e=>{const z=e.target.closest('#cmStage,#cmTracks,.cm-bottom,#cmControls,#cmControls .cm-fx-card');if(z&&!z.contains(e.relatedTarget)){z.classList.remove('cm-drop-hover');if(!e.relatedTarget?.closest?.('#cmTracks,.cm-bottom,#cmStage,#cmControls'))clearDropHints();}});
      root.addEventListener('dragend',()=>{st.sorting=null;st.binDragActive=false;st.fxDragMeta=null;removeDragGhost();clearDropHints();});
      root.addEventListener('drop',e=>{
        const z=dropTarget(e);if(!z)return;
        let raw='';try{raw=e.dataTransfer.getData('text/plain')||'';}catch(_){}
        const row=layerOrder.rowAt(e.target);
        const tr=row?.querySelector('.cm-track')||e.target.closest('.cm-track')||$('#cmTracks .cm-ruler .cm-track');
        const origin=st.sorting;st.sorting=null;st.binDragActive=false;st.fxDragMeta=null;removeDragGhost();clearDropHints();
        if(raw.startsWith('mw-slot:')){
          e.preventDefault();const id=+raw.slice(8),l=st.doc.layers.find(x=>x.id===id);
          if(l){select(l);if(z.closest('#cmTracks'))seek(here(l)+0,false);MW.toast('已选中素材槽：'+l.name,'ok',1300);}
          return;
        }
        if(raw.startsWith('mw-layer-reorder:')){
          e.preventDefault();
          if(!row||origin?.doc!==st.doc||origin.id!==+raw.slice(17))return;
          try{placeLayers(origin.picked,origin.id,layerOrder.over(row,e.clientY),+row.dataset.row);}
          catch(err){MW.toast(err.message,'warn');}
          return;
        }
        if(st.mediaBin&&(raw.startsWith('mw-bin-asset:')||raw.startsWith('mw-bin:'))){
          e.preventDefault();
          const parsed=st.mediaBin.parsePayload(raw.slice(raw.indexOf(':')+1));if(!parsed)return;
          const placement=z.closest('#cmTracks,.cm-bottom')?st.mediaBin.dropPlacement(row,e.clientY,tr,e.clientX,st.doc.n)
            :{targetId:st.selected||0,zone:'above',frame:now()};
          try{insertAtPlacement(parsed.type,placement,{src:parsed.src,name:parsed.name});}
          catch(err){error(err);}return;
        }
        const ctrlOwnerId=z.closest('#cmControls')?.querySelector('.cm-fx-cards[data-owner]')?.dataset?.owner;
        const hoverLayer=row?st.doc.layers.find(x=>x.id===+row.dataset.row):(ctrlOwnerId?st.doc.layers.find(x=>x.id===+ctrlOwnerId):null);
        const why=desk.target(raw,hoverLayer||current());
        if(why){e.preventDefault();MW.toast(why,'warn');return;}
        if(raw.startsWith('mw-adjust:')){e.preventDefault();return run('adjustLayer');}
        if(raw.startsWith('mw-memory:')){e.preventDefault();return run('memoryStack');}
        if(raw.startsWith('mw-shader-stack:')){e.preventDefault();return run('shaderStack:'+raw.slice('mw-shader-stack:'.length));}
        if(raw.startsWith('mw-motion:')){e.preventDefault();if(hoverLayer&&!hoverLayer.lock){st.selected=hoverLayer.id;st.selectedIds=new Set([hoverLayer.id]);}return run('motionPreset:'+raw.slice(10));}
        if(raw.startsWith('mw-mine:')){e.preventDefault();if(hoverLayer&&!hoverLayer.lock){st.selected=hoverLayer.id;st.selectedIds=new Set([hoverLayer.id]);}return run('mine:'+raw.slice(8));}
        if(raw.startsWith('mw-user-preset:')){e.preventDefault();return applyUserPreset(raw.slice(15),hoverLayer);}
        if(raw.startsWith('mw-preset:')){
          e.preventDefault();const id=raw.slice(10);if(id)applyFxEntryToLayer(id,hoverLayer);return;
        }
        if(raw.startsWith('mw-fxcard:')){
          e.preventDefault();const id=+raw.slice(10),from=st.doc.layers.find(x=>x.id===id),card=e.target.closest('.cm-fx-card[data-fx-card]');
          if(!from||!card||+card.dataset.fxCard===id)return;
          const to=st.doc.layers.find(x=>x.id===+card.dataset.fxCard);if(!to||to.target!==from.target)return;
          const fi=st.doc.layers.indexOf(from),ti=st.doc.layers.indexOf(to);if(fi<0||ti<0)return;
          remember();st.doc.layers.splice(fi,1);const ni=st.doc.layers.indexOf(to);st.doc.layers.splice(ti>fi?ni+1:ni,0,from);render();MW.toast('已调整特效堆栈顺序','ok',1200);return;
        }
      });
    }

    return { bindDnd };
  }

  MW.Features.Composer.createComposerDnd = createComposerDnd;
})();
