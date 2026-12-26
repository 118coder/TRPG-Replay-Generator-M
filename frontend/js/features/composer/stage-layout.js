/* 演出台专用：不复制控件和命令；二级栏仍使用原 data-cm、原撤销和快捷键。 */
(function (MW) {
  'use strict';
  function create(root) {
    let open = null, mouseButton=null;
    const query = s => root.querySelector(s);
    function group(id, label, content) {
      return `<button type="button" class="cm-more-btn" aria-expanded="false" aria-controls="${id}" data-cm-more="${id}">${label}<span aria-hidden="true"></span></button>
        <div id="${id}" class="cm-more-sheet" role="group" aria-label="${label}" hidden>${content}</div>`;
    }
    function close(focus = false) {
      if (!open) return;
      const {panel, trigger} = open;
      open = null;
      panel.hidden = true;
      trigger.setAttribute('aria-expanded', 'false');
      if (focus && trigger.isConnected) trigger.focus({preventScroll:true});
    }
    function show(trigger, keyboard) {
      const panel = query('#'+trigger.dataset.cmMore);
      if (open?.panel === panel) return close(true);
      close();
      open = {panel, trigger};
      trigger.setAttribute('aria-expanded', 'true');
      panel.hidden = false;
      const r = trigger.getBoundingClientRect();
      const left = Math.max(6, Math.min(r.right-panel.offsetWidth, innerWidth-panel.offsetWidth-6));
      const top = r.bottom+panel.offsetHeight+10 <= innerHeight ? r.bottom+4 : Math.max(6,r.top-panel.offsetHeight-4);
      panel.style.left = left+'px'; panel.style.top = top+'px';
      if (keyboard) panel.querySelector('button:not(:disabled),select,input')?.focus({preventScroll:true});
    }
    const outside = event => {
      if (open && !open.trigger.contains(event.target) && !open.panel.contains(event.target)) close();
    };
    document.addEventListener('pointerdown',e=>{
      mouseButton=e.target.closest?.('#composer button');outside(e);
    },true);
    document.addEventListener('focusin',outside,true);
    window.addEventListener('blur',()=>close());
    window.addEventListener('resize',()=>close());
    root.addEventListener('click', event=>{
      const trigger = event.target.closest('[data-cm-more]');
      if (trigger) show(trigger, event.detail===0);
      else if (event.target.closest('.cm-more-sheet button')) queueMicrotask(()=>close());
    });
    function key(e) {
      const k=e.key;
      if(k==='Tab')mouseButton=null;
      if (open && k==='Escape') {e.preventDefault();close(true);return true;}
      if (open && !open.panel.isConnected) close();
      if (e.target.closest?.('[data-cm-more]') && k==='ArrowDown') {
        e.preventDefault();show(e.target.closest('[data-cm-more]'),true);return true;
      }
      if (open && !e.target.closest?.('input,select') && ['ArrowUp','ArrowDown','Home','End'].includes(k)) {
        const list=Array.from(open.panel.querySelectorAll('button:not(:disabled),select,input'));
        const i=k==='Home'?0:k==='End'?list.length-1:(list.indexOf(document.activeElement)+(k==='ArrowDown'?1:-1)+list.length)%list.length;
        list[i]?.focus();e.preventDefault();return true;
      }
      if (open) {
        // 保留原生选择框、Tab 和按钮键。弹层后面的图层不能收到 Delete / 空格 / 移动命令。
        if(!e.target.closest?.('input,select')&&!['Tab','Enter',' '].includes(k))e.preventDefault();
        return true;
      }
      const bar=e.target.closest?.('#cmMenuBar,.cm-ts-tools,.cm-mode,.cm-tl-pills');
      if (bar && e.target!==mouseButton && !e.ctrlKey&&!e.altKey&&!e.metaKey&&!e.shiftKey && ['Home','End','ArrowLeft','ArrowRight'].includes(k)) {
        const list=Array.from(bar.querySelectorAll('button:not(:disabled)')).filter(b=>b.offsetWidth);
        const i=k==='Home'?0:k==='End'?list.length-1:(list.indexOf(e.target)+(k==='ArrowRight'?1:-1)+list.length)%list.length;
        list[i]?.focus();e.preventDefault();return true;
      }
      return false;
    }
    function focus(value) {
      root.classList.toggle('cm-focus-preview',value);
      const b=query('#cmFocusPreview');
      if (b) {b.setAttribute('aria-pressed',String(value));b.textContent=value?'返回编辑':'放大预览';}
      // 放大仅临时隐藏抽屉；不能通过点击开关覆盖用户保存的展开状态。
      if (b && b.isConnected) requestAnimationFrame(()=>{if(MW.Composer.active)MW.Composer.reflow();});
    }
    function reset(){close();if(root.classList.contains('cm-focus-preview'))focus(false);}
    return {group,close,key,focus,reset,get focused(){return root.classList.contains('cm-focus-preview');}};
  }
  MW.Features.Composer.createStageLayout=create;
})(window.MW);
