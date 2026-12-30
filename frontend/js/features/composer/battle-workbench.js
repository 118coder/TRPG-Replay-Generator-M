/* 只管战斗窗口的视图；不向日志写 UI 状态，也不参与成片绘制。 */
(function(MW){
  'use strict';
  const paths={
    new:'M14 2H5v20h14V7zm0 0v5h5M8 14h8m-4-4v8',
    cards:'M4 6h13v15H4zM7 3h13v15M7 18a3.5 3.5 0 0 1 7 0M13 11a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0Z',
    script:'M3 3h18v18H3zM3 8h18M10 8v13M6 12h1M6 16h1M14 12l4 2.5-4 2.5z',
    lineup:'M3 4h18v16H3zM10 8l6 4-6 4z',
    map:'M3 5l6-2 6 2 6-2v16l-6 2-6-2-6 2zM9 3v16m6-14v16',
    appearance:'M4 6h8m4 0h4M4 12h2m4 0h10M4 18h11m4 0h1M12 4h4v4h-4zM6 10h4v4H6zM15 16h4v4h-4z',
    camera:'M3 6h12v12H3zM15 10l6-3v10l-6-3z',
    grid:'M3 3h18v18H3zM3 9h18M3 15h18M9 3v18m6-18v18',
    log:'M3 5h18v14H3zM8 5v14m8-14v14M3 10h5m8 0h5M3 15h5m8 0h5',
    focus:'M3 9V4h6m6 0h6v5m0 6v5h-6m-6 0H3v-5',
    restore:'M9 3v6H3m12-6v6h6m0 6h-6v6m-6 0v-6H3',
    play:'M7 4l12 8-12 8Z',next:'m9 5 7 7-7 7',
    walk:'M3 19h12a4 4 0 0 0 0-8H9a3 3 0 0 1 0-6h11m-4-3 4 3-4 3',
    say:'M3 4h18v13H11l-5 4v-4H3zM7 9h10M7 12h6',
    interact:'M3 7h17l-4-4m5 14H4l4 4',
    attack:'M3 21l6-6m-4-3 7 7M7 14 18 3l4-1-1 5-11 10',
    ally:'M12 2 3 6v5q0 6 9 11 9-5 9-11V6zM8 12l3 3 5-6',
    enemy:'M4 4v17M4 5q4-3 8 0t8 0v10q-4 3-8 0t-8 0',
    skill:'m14 2-10 12h7l-1 8 10-12h-7z',
  };
  const icon=name=>`<svg class="bt-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[name]}"/></svg>`;
  // Only this track can supply a drag source. No global file drop or clipboard
  // payload is treated as an action. The editor revalidates before publishing.
  function sortClips(track,signal,move){
    let source=null,mark=null;
    const clear=()=>{if(mark)delete mark.dataset.drop;mark=null;};
    const cancel=()=>{clear();source?.classList.remove('dragging');source=null;};
    function target(e){
      const row=e.target.closest('.bt-line');
      return source?.isConnected&&row&&row!==source&&row.dataset.round===source.dataset.round?row:null;
    }
    function after(e,row){const rect=row.getBoundingClientRect();return e.clientX>=rect.x+rect.width/2;}
    track.addEventListener('dragstart',e=>{
      cancel();source=e.target.closest('.bt-line');if(!source)return;
      e.dataTransfer.effectAllowed='move';e.dataTransfer.setData('application/x-mw-battle-clip',source.dataset.btRow);
      source.classList.add('dragging');
    },{signal});
    track.addEventListener('dragover',e=>{
      clear();const row=target(e);if(!row)return;
      e.preventDefault();e.dataTransfer.dropEffect='move';mark=row;mark.dataset.drop=after(e,row)?'after':'before';
    },{signal});
    track.addEventListener('dragleave',e=>{if(!track.contains(e.relatedTarget))clear();},{signal});
    track.addEventListener('dragend',cancel,{signal});
    track.addEventListener('drop',e=>{
      const row=target(e),id=source?.dataset.btRow;cancel();if(!row)return;
      e.preventDefault();move(+id,+row.dataset.btRow,after(e,row));
    },{signal});
    return cancel;
  }
  function bind(box,signal,move){
    const q=sel=>box.querySelector(sel),track=q('.bt-track'),expand=q('#btFocus');
    // Follow a clip locally. Never scroll the whole page, its inspector or the grid.
    function reveal(el){
      if(!el||!track.clientWidth)return;
      const clip=el.getBoundingClientRect(),view=track.getBoundingClientRect();
      if(clip.left<view.left)track.scrollLeft+=clip.left-view.left-5;
      else if(clip.right>view.right)track.scrollLeft+=clip.right-view.right+5;
    }
    function focus(on){
      box.toggleAttribute('data-monitor',on);
      expand.setAttribute('aria-pressed',String(on));
      expand.innerHTML=icon(on?'restore':'focus')+(on?'退出专注':'专注');
      expand.title=on?'退出专注预览 · Esc':'放大监看区，不改变成片镜头';
      if(!on)reveal(q('.bt-line.is-playing'));
    }
    function follow(item,frame){
      const clip=item&&q(`[data-bt-row="${item.id}"]`),last=q('.bt-line.is-playing');
      if(last!==clip){
        last?.classList.remove('is-playing');last?.removeAttribute('aria-current');
        if(clip){clip.classList.add('is-playing');clip.setAttribute('aria-current','step');reveal(clip);}
      }
      if(clip)clip.style.setProperty('--bt-progress',`${100*(frame-item.start+1)/Math.max(1,item.end-item.start)}%`);
    }
    track.addEventListener('wheel',e=>{
      if(e.ctrlKey||e.shiftKey||e.altKey||e.metaKey||e.deltaX||!e.deltaY)return;
      if(track.scrollWidth<=track.clientWidth)return;
      e.preventDefault();track.scrollLeft+=e.deltaY*(e.deltaMode===1?18:e.deltaMode===2?track.clientWidth:1);
    },{passive:false,signal});
    track.addEventListener('keydown',e=>{
      if(e.altKey||e.ctrlKey||e.metaKey||e.shiftKey||!['ArrowLeft','ArrowRight','Home','End'].includes(e.key))return;
      const el=e.target.closest('.bt-line');if(!el)return;
      const dest={ArrowLeft:el.previousElementSibling,ArrowRight:el.nextElementSibling,Home:track.firstElementChild,End:track.lastElementChild}[e.key];
      e.preventDefault();e.stopPropagation();dest?.querySelector('button')?.focus({preventScroll:true});reveal(dest);
    },{signal});
    const cancelSort=sortClips(track,signal,move);
    const observer=new ResizeObserver(()=>reveal(q('.bt-line.is-playing')));
    observer.observe(track);
    signal.addEventListener('abort',()=>observer.disconnect(),{once:true});
    focus(false);
    return {focus,follow,reveal,cancelSort};
  }
  // Keep a drag provisional until pointer-up. The controller owns the actual
  // positions, step rules and undo stack. This view owns only pointer feedback.
  function bindBoard(box,signal,{begin,tell}){
    const opts={signal},area=box.querySelector('#btMap');
    let drag=null,suppress=null;
    const cellAt=(x,y)=>{
      const cell=document.elementFromPoint(x,y)?.closest('[data-bt-cell]');
      return cell&&area.contains(cell)?cell:null;
    };
    function clear(){
      if(!drag)return;
      cancelAnimationFrame(drag.scrollFrame);
      drag.source.classList.remove('bt-drag-source');
      for(const el of area.querySelectorAll('[data-bt-drop],[data-bt-trace]')){
        delete el.dataset.btDrop;delete el.dataset.btTrace;
      }
      drag=null;
    }
    function cancel(){
      if(drag?.moved)tell('已取消拖动。');
      clear();
    }
    // Scroll the clipped board only, even if the pointer rests on its edge.
    // Keep a single axis on diagonal edges so a stroke cannot invent turns.
    function pan(){
      if(!drag)return;
      drag.scrollFrame=0;
      const view=area.querySelector('.bt-map-scroll');
      if(!view||!view.isConnected)return;
      const r=view.getBoundingClientRect(),x=drag.point.clientX-r.left,y=drag.point.clientY-r.top;
      if(x<0||y<0||x>view.clientWidth||y>view.clientHeight)return;
      const speed=(v,max)=>Math.max(0,v-max+13)-Math.max(0,13-v);
      const dx=speed(x,view.clientWidth),dy=speed(y,view.clientHeight);
      const left=view.scrollLeft,top=view.scrollTop;
      if(Math.abs(dx)>Math.abs(dy))view.scrollLeft+=dx;
      else view.scrollTop+=dy;
      if(left===view.scrollLeft&&top===view.scrollTop)return;
      update(drag.point);
    }
    function update(e){
      if(!drag||drag.id!==e.pointerId)return;
      if(!drag.moved){
        if(Math.hypot(e.clientX-drag.x,e.clientY-drag.y)<5)return;
        drag.moved=true;suppress=drag.id;
        drag.source.classList.add('bt-drag-source');
      }
      drag.point=e;
      if(!drag.scrollFrame)drag.scrollFrame=requestAnimationFrame(pan);
      const cell=cellAt(e.clientX,e.clientY);
      if(cell===drag.cell)return;
      if(drag.cell)delete drag.cell.dataset.btDrop;
      drag.cell=cell;drag.accept=false;
      if(!cell){tell('拖到目标格再松开，移出棋盘可取消。');return;}
      try{
        const result=drag.model.inspect(cell.dataset.pos.split(',').map(Number));
        for(const [key,n] of result.added||[]){
          const el=area.querySelector('[data-pos="'+key+'"]');
          if(el)el.dataset.btTrace=n;
        }
        drag.accept=true;cell.dataset.btDrop='ok';tell(result.note);
      }catch(err){cell.dataset.btDrop='blocked';tell(err.message,true);}
    }
    box.addEventListener('pointerdown',e=>{
      if(!e.isPrimary||e.button!==0||drag)return;
      suppress=null;
      const source=e.target.closest('#btMap [data-unit],.bt-roster .bt-role');
      if(!source||source.disabled)return;
      const model=begin(Number(source.dataset.unit||source.dataset.bt.split(':')[1]));
      if(!model)return;
      drag={model,id:e.pointerId,x:e.clientX,y:e.clientY,source};
      source.setPointerCapture(e.pointerId);
    },opts);
    box.addEventListener('pointermove',e=>{
      if(!drag||drag.id!==e.pointerId)return;
      for(const p of e.getCoalescedEvents?.()||[])update(p);
      update(e);
    },opts);
    box.addEventListener('pointerup',e=>{
      if(!drag||drag.id!==e.pointerId)return;
      update(e);
      const {model,accept,cell,moved}=drag;
      clear();
      if(accept){
        try{model.commit();}catch(err){tell(err.message,true);}
      }else if(moved&&!cell)tell('已取消拖动。');
    },opts);
    for(const event of ['pointercancel','lostpointercapture']){
      box.addEventListener(event,e=>{if(drag?.id===e.pointerId)cancel();},opts);
    }
    box.addEventListener('click',e=>{
      if(suppress===null||!e.detail||e.pointerId!==suppress)return;
      suppress=null;e.preventDefault();e.stopImmediatePropagation();
    },{...opts,capture:true});
    window.addEventListener('blur',cancel,opts);
    box.addEventListener('keydown',e=>{
      if(drag&&e.key==='Escape'){cancel();e.preventDefault();e.stopPropagation();}
    },opts);

    // One keyboard stop, including on a 20×20 board. A cursor may inspect a
    // blocked square, but only a native enabled button can place or move a unit.
    function cursor(cell,scroll=false){
      if(!cell)return;
      const grid=cell.closest('.bt-grid'),view=grid.parentElement;
      grid.querySelector('.bt-cursor')?.classList.remove('bt-cursor');
      cell.classList.add('bt-cursor');
      grid.setAttribute('aria-label','顶视棋盘，'+cell.title+'。方向键选格，回车确认。');
      if(!scroll)return;
      const r=cell.getBoundingClientRect(),clip=view.getBoundingClientRect();
      view.scrollLeft+=Math.min(0,r.left-clip.left-2)+Math.max(0,r.right-clip.left-view.clientWidth+2);
      view.scrollTop+=Math.min(0,r.top-clip.top-2)+Math.max(0,r.bottom-clip.top-view.clientHeight+2);
    }
    function restore(pos,focused){
      const grid=area.querySelector('.bt-grid');if(!grid)return;
      const cell=(pos&&grid.querySelector('[data-pos="'+pos+'"]'))||grid.querySelector('.actor')||grid.querySelector('.bt-cell:not(:disabled)')||grid.querySelector('.bt-cell');
      cursor(cell,focused);
      if(focused)grid.focus({preventScroll:true});
    }
    area.addEventListener('keydown',e=>{
      if(drag||e.altKey||e.metaKey||e.shiftKey||e.isComposing||e.ctrlKey&&!['Home','End'].includes(e.key))return;
      const grid=e.target.closest('.bt-grid');if(!grid)return;
      const from=e.target.closest('.bt-cell')||grid.querySelector('.bt-cursor');if(!from)return;
      const [x,y]=from.dataset.pos.split(',').map(Number),lastX=+grid.dataset.cols-4,lastY=+grid.dataset.rows-3;
      const dest={ArrowLeft:[x-1,y],ArrowRight:[x+1,y],ArrowUp:[x,y-1],ArrowDown:[x,y+1],
        Home:[-3,e.ctrlKey?-2:y],End:[lastX,e.ctrlKey?lastY:y]}[e.key];
      if(!dest&&!['Enter',' '].includes(e.key))return;
      e.preventDefault();e.stopPropagation();
      grid.focus({preventScroll:true});
      if(dest){cursor(grid.querySelector('[data-pos="'+dest.join()+'"]')||from,true);return;}
      if(e.repeat)return;
      cursor(from,true);
      if(!from.disabled)from.click();
      else tell(from.title+'。此格当前不可选。',true);
    },opts);
    return {cancel,restore};
  }
  MW.Features.Composer.BattleWorkbench={icon,bind,bindBoard};
})(window.MW);
