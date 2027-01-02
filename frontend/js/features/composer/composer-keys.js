/* Layer: feature (composer)
 * Responsibility: Keyboard shortcut handler for the composer workspace (`key`).
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerKeys(ctx) -> { key }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerKeys(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, PT, aeGraph, aeOps, aeTools, current, expanded, fxConsole,
      keyBench, layout, motion, onStage, rack, root, run, seek,
      transformClosed, cycleLayer, editPickedKeys, endDrag, library, openPage, recEnd, resizeTimeline,
      revealNeedle, sync, timeline,
      $,
      clamp,
    } = ctx;

    function key(e,typing){
      const k=e.key.toLowerCase(),mod=e.ctrlKey||e.metaKey;
      if(document.querySelector('.cm-review-dialog[open]'))return true;
      if(aeGraph?.dragging()){if(k==='escape')aeGraph.cancel();if(!['alt','shift'].includes(k))e.preventDefault();return true;}
      if(st.drag||motion.dragging){
        if(k==='escape'){if(st.drag)endDrag();motion.cancel();}
        if(!['alt','shift','control','meta'].includes(k))e.preventDefault();
        return true;
      }
      if(layout.key(e))return true;
      if(e.target.id==='cmResize'&&['arrowup','arrowdown','home','enter'].includes(k)){
        e.preventDefault();resizeTimeline(k==='arrowup'?24:k==='arrowdown'?-24:0);return true;
      }
      if(k==='escape'&&layout.focused&&!typing){e.preventDefault();layout.focus(false);return true;}
      if(k==='f1'&&!mod&&!e.altKey&&!e.shiftKey)return false;
      if(mod&&k==='s'){e.preventDefault();document.activeElement?.blur();if(MW.Atelier.practicing)MW.Atelier.finish();else run('save');return true;}
      if(st.page==='edit'&&mod&&(e.code==='Space'||e.key===' ')&&fxConsole){e.preventDefault();e.stopPropagation();fxConsole.toggle();return true;}
      if(typing){
        if(st.page==='edit'&&e.target.id==='cmTlFilter'&&!mod&&!e.altKey){
          if(k==='enter'){e.preventDefault();cycleLayer(e.shiftKey?-1:1);return true;}
          if(k==='escape'){
            e.preventDefault();if(st.tlFilter){st.tlFilter='';e.target.value='';timeline();sync();}else e.target.blur();
            return true;
          }
        }
        if(st.page==='rack'&&e.key==='Escape'&&e.target.id==='crSearch'){
          e.preventDefault();e.target.blur();rack.clearFilters();return true;
        }
        if(st.page==='edit'&&e.key==='Escape'&&e.target.id==='cmSearch'){
          e.preventDefault();if(e.target.value){st.filter='';e.target.value='';library();}else e.target.blur();return true;
        }
        if(e.key==='Enter'&&e.target.matches('#composer input')){e.preventDefault();e.target.blur();}
        return true;
      }
      if(k==='escape'){
        const openPop=root.querySelector('.cm-fx-menu[open], .cm-fxp-menu[open]');
        if(openPop){e.preventDefault();openPop.open=false;return true;}
        if(st.rec){e.preventDefault();recEnd();return true;}
        if(st.page==='edit'&&st.selectedPropKeys.size){e.preventDefault();st.selectedPropKeys.clear();timeline();return true;}
        if(st.page==='rack'){
          const hasFilter=!!(rack.hasFilter?.());
          if(hasFilter){e.preventDefault();rack.clearFilters();MW.toast('已清除全部筛选','ok',1200);return true;}
        }
        motion.cancel();if(st.page==='rack')openPage('edit');return true;
      }
      if(mod&&k==='k'&&st.doc&&st.aeMenu){e.preventDefault();st.aeMenu.openCompSettings();return true;}
      if(e.repeat&&['delete','backspace','m'].includes(k)){e.preventDefault();return true;}
      if(st.page==='edit'&&st.doc){
        if(keyBench.keys(e))return true;
        if(k==='/'&&!mod&&!e.altKey&&!e.shiftKey){
          e.preventDefault();const el=$('#cmTlFilter');el?.focus();el?.select();return true;
        }
        if(!mod&&!e.altKey&&e.shiftKey&&['home','end'].includes(k)){
          const wa=aeOps?.getWorkArea(st.doc);e.preventDefault();
          seek(k==='home'?(wa?.in??0):(wa?.out??st.doc.n)-1);revealNeedle();return true;
        }
        if(mod&&!e.altKey&&!e.shiftKey&&['arrowleft','arrowright'].includes(k)){
          e.preventDefault();run(k==='arrowleft'?'prevEdge':'nextEdge');return true;
        }
        if(!mod&&st.selectedPropKeys.size&&PT){
          if(!e.altKey&&k==='delete'){e.preventDefault();editPickedKeys(0);return true;}
          if(e.altKey&&['arrowleft','arrowright'].includes(k)){
            e.preventDefault();editPickedKeys((k==='arrowleft'?-1:1)*(e.shiftKey?10:1));return true;
          }
        }
      }
      if(st.page==='edit'&&mod&&e.shiftKey&&k==='d'&&st.doc){e.preventDefault();run('splitLayer');return true;}
      if(st.page==='edit'&&mod&&e.altKey&&k==='f'&&st.doc){e.preventDefault();run('fitComp');return true;}
      if(st.page==='edit'&&mod&&e.altKey&&k==='home'&&st.doc){e.preventDefault();run('resetAnchor');return true;}
      if(st.page==='edit'&&mod&&!e.shiftKey&&!e.altKey&&k==='a'&&st.doc){e.preventDefault();run('selectAllLayers');return true;}
      if(st.page==='edit'&&e.key==='F9'){e.preventDefault();run(e.shiftKey&&(e.ctrlKey||e.metaKey)?'easeOut':e.shiftKey?'easeIn':'easyEase');return true;}
      if(st.page==='edit'&&e.shiftKey&&e.key==='F3'){e.preventDefault();run('graphToggle');return true;}
      if(st.page==='edit'&&aeTools?.handleKey(e)){e.preventDefault();return true;}
      if(st.page==='edit'&&e.altKey&&['[',']'].includes(e.key)&&st.doc){e.preventDefault();run(e.key==='['?'markIn':'markOut');return true;}
      if(st.page==='edit'&&e.altKey&&['arrowleft','arrowright'].includes(k)){e.preventDefault();run(k==='arrowleft'?'nudgeLeft':'nudgeRight');return true;}
      if(st.page==='edit'&&e.key===' '&&!mod&&!e.altKey){e.preventDefault();st.spaceDown=true;st.spaceUsed=false;document.body.classList.add('cm-space');return true;}
      if(st.page==='edit'&&mod&&e.shiftKey&&k==='m'&&st.doc){e.preventDefault();run('prevMarker');return true;}
      if(st.page==='edit'&&!mod&&!e.altKey&&st.doc){
        const l=current();
        if(k==='u'){e.preventDefault();run('revealAnimated');return true;}
        if(k==='e'){e.preventDefault();run('revealEffects');return true;}
        if(k==='b'){e.preventDefault();run('workStart');return true;}
        if(k==='n'){e.preventDefault();run('workEnd');return true;}
        if(e.key==='['){e.preventDefault();run('moveToPlayhead');return true;}
        if(e.key===']'){e.preventDefault();run('alignOutToPlayhead');return true;}
        if(k==='pageup'||k==='pagedown'){e.preventDefault();const delta=(e.shiftKey?10:1)*(k==='pagedown'?1:-1);seek(clamp(st.head+delta,0,st.doc.n-1));return true;}
        if(k==='home'){e.preventDefault();seek(0);return true;}
        if(k==='end'){e.preventDefault();seek(st.doc.n-1);return true;}
        if(k==='j'&&!e.shiftKey&&(l||onStage().length)){e.preventDefault();run('prevKey');return true;}
        if((k==='k'||(k==='j'&&e.shiftKey))&&(l||onStage().length)){e.preventDefault();run('nextKey');return true;}
        if(k==='m'&&!e.shiftKey){e.preventDefault();run('beat');return true;}
        if(k==='m'&&e.shiftKey){e.preventDefault();run('nextMarker');return true;}
        if(['p','s','r','t'].includes(k)&&l&&st.doc){
          e.preventDefault();
          if(!expanded.has(l.id)||transformClosed.has(l.id)){expanded.add(l.id);transformClosed.delete(l.id);timeline();}
          const token={p:'p:x',s:'p:s',r:'p:r',t:'p:o'}[k];
          const row=root.querySelector(`.cm-prop-row[data-prop-row="${l.id}:${token}"]`);
          if(row){row.scrollIntoView({block:'nearest'});row.classList.add('cm-prop-focus');setTimeout(()=>row.classList.remove('cm-prop-focus'),900);}
          return true;
        }
      }
      if(st.page==='rack'&&!mod){
        if(k==='/'){e.preventDefault();root.querySelector('#crSearch')?.focus();root.querySelector('#crSearch')?.select?.();return true;}
        if(['arrowleft','arrowright','arrowup','arrowdown','home','end'].includes(k)){e.preventDefault();rack.navKey(k);return true;}
        if(k===' '||k==='enter'||k==='delete'){e.preventDefault();rack.keyAction(k);return true;}
      }
      if(st.page==='rack'&&!mod&&k==='a'){e.preventDefault();run('rackAdd:角色');return true;}
      if(st.page==='rack'&&!mod&&['1','2','3','4','5'].includes(k))return false;
      if(st.page==='rack'&&!(mod&&['z','y'].includes(k)))return true;
      const cmd=e.altKey&&['arrowup','arrowdown'].includes(k)?(k==='arrowup'?'up':'down'):mod?({z:e.shiftKey?'redo':'undo',y:'redo',c:'copyKey',v:'pasteKey',d:'copy'})[k]:({' ':'play',arrowleft:'prev',arrowright:'next',delete:'remove',i:'markIn',o:'markOut'})[k];
      if(!cmd)return !['1','2','3','4','5'].includes(k)&&!(mod&&k==='k');
      e.preventDefault();run(cmd);return true;
    }

    return { key };
  }

  MW.Features.Composer.createComposerKeys = createComposerKeys;
})();
