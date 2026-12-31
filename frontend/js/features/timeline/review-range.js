/* Preview state belongs to this editor only. Never write marks into the script/undo stack. */
(function (MW) {
  'use strict';
  MW.Features.Timeline.createReviewRange = ({ getSpan, frameToX, locate, extraMenu }) => {
    let range = null, playing = null;
    const total = () => MW.S.tl?.totalFrames || 0;
    const fmt = r => `第 ${r.start}–${r.end-1} 帧 · 共 ${r.end-r.start} 帧`;
    const btn = () => MW.$('#tlReview');
    const fit = (span, action='fit') => MW.Rules.call('cut.range', {
      total:total(), action, frame:Math.floor(MW.S.time), start:span?.start, end:span?.end,
    });
    function paint() {
      const ruler = MW.$('#tlRuler'), el = btn(), r = range || playing;
      if (!ruler || !el) return;
      el.textContent = playing ? '停播' : range ? `${range.end-range.start} 帧` : '范围';
      el.toggleAttribute('data-range',!!r);
      el.title = (r ? fmt(r)+' · ' : '')+'范围菜单 · I / O 定点 · X 取选段 · Shift+空格复看';
      el.setAttribute('aria-label',el.title);
      let bar = ruler.querySelector('.tl-review-band');
      if (!r) { bar?.remove(); return; }
      if (!bar) {
        bar=document.createElement('div'); bar.className='tl-review-band';
        bar.setAttribute('aria-hidden','true');ruler.appendChild(bar);
      }
      bar.style.left=frameToX(r.start)+'px';bar.style.width=Math.max(2,frameToX(r.end-r.start))+'px';    MW.Features?.TimelinePolish?.syncIoBand?.();
    }
    function cancel() {
      if (!playing) return;
      playing=null;
      if (MW.S.playing) MW.pause();
      paint();
    }
    function reset() { range=null;cancel();paint(); }
    function fromSelection() {
      const span=getSpan();
      if(!span) throw Error('请先选中一个可见片段，或按 I / O 设置范围');
      return fit(span);
    }
    function run(action) {
      if (MW.S.mode!=='pro') return;
      try {
        if (!total()) throw Error('时间轴还没有内容');
        if(action==='clear')return reset();
        if(action==='play') {
          if(playing)return cancel();
          const span=range || fromSelection();
          locate(span.start,false);
          playing=span;paint();MW.play();return;
        }
        if(action==='first'||action==='last') {
          if (!range) throw Error('请先按 I / O 设置范围，或按 X 取选段');
          cancel();locate(action==='first'?range.start:range.end-1,false);return;
        }
        const next=action==='selection'?fromSelection():fit(range,action);
        cancel();range=next;paint();MW.toast(fmt(range),'ok',1150);
      }catch(e){MW.toast(e.message,'warn');}
    }
    function editPoint(dir){
      const tl=MW.S.tl;if(!tl?.totalFrames)return;
      const points=[0];
      // Use compiled clocks, not viewport elements. Never use render-split segments as edits.
      for(const list of [tl.stmts,tl.cues])for(const clip of list||[]){
        const end=clip.end??(clip.start+clip.frames);
        if(clip.start<end)points.push(clip.start,end);
      }
      for(const a of tl.audio||[]){
        const start=a.clip?.start??a.frame;
        const length=a.clip?.frames??Math.round(a.asterisk*tl.fps);
        points.push(start);
        if(length>0)points.push(start+length);
      }
      const {frame}=MW.Rules.call('cut.navigate',{points,total:total(),dir,frame:Math.floor(MW.S.time)});
      if(frame==null)return MW.toast(dir>0?'已到最后一个剪辑点':'已到第一个剪辑点','ok',1000);
      locate(frame);
    }
    const actions=[['in','设为入点','I'],['out','设为出点（含当前帧）','O'],['selection','范围匹配选段','X'],
      ['first','跳到入点','Shift+I'],['last','跳到出点','Shift+O'],['play','复看范围或选段','Shift+空格'],['clear','清除预览范围','Alt+X']];
    function init(){
      btn().onclick=()=>{
        if(playing)return cancel();
        const box=btn().getBoundingClientRect();
        MW.showContext(box.left,box.bottom,[...(range?[{label:fmt(range),disabled:true},{sep:true}]:[]),
          ...extraMenu(range||getSpan()),{sep:true},
          ...actions.map(([action,label,kbd])=>({label,kbd,disabled:!range&&['first','last','clear'].includes(action),action:()=>run(action)}))]);
      };
      for(const event of ['edit-source','project','mode'])MW.on(event,reset);
      MW.on('playing',()=>{if(!MW.S.playing)cancel();});
      MW.on('seeking',cancel);
      MW.on('compiled',()=>{
        cancel();if(!range)return;
        try{range=fit(range);}catch{range=null;}paint();
      });
    }
    // Called before the normal end-of-project loop. An explicit review always plays once.
    function finish(){
      if(!playing||MW.S.time<playing.end)return false;
      MW.S.time=playing.end-1;MW.pause();return true;
    }
    function key(e){
      const k=e.key.toLowerCase(),mod=e.ctrlKey||e.metaKey;
      if(mod&&!e.altKey&&!e.shiftKey&&['arrowleft','arrowright'].includes(k)){
        e.preventDefault();e.stopPropagation();
        try{editPoint(k==='arrowleft'?-1:1);}catch(error){MW.toast(error.message,'warn');}
        return true;
      }
      if(mod)return false;
      const action=e.altKey?(!e.shiftKey&&k==='x'?'clear':null):
        (e.shiftKey?{i:'first',o:'last',' ':'play'}:{i:'in',o:'out',x:'selection'})[k];
      if(!action)return false;
      if(k===' '&&e.target.closest?.('button:focus-visible'))return false;
      e.preventDefault();e.stopPropagation();if(!e.repeat)run(action);return true;
    }
    // 供 timeline-polish 的可拖 I/O 条直接调用：不打开菜单即可设置入点/出点或播放范围
    function setBound(which, frame) {
      const totalN = total(); if (!totalN) return;
      const f = Math.max(0, Math.min(totalN - 1, Math.round(frame)));
      const r = range ? { ...range } : { start: Math.min(f, totalN - 1), end: Math.min(totalN, f + 1) };
      if (which === 'in') { r.start = Math.max(0, Math.min(f, r.end - 1)); }
      else { r.end = Math.max(r.start + 1, Math.min(totalN, f + 1)); }
      cancel(); range = r; paint();
    }
    return {init,key,paint,finish,run,setBound,getRange:()=>range};
  };
})(window.MW);
