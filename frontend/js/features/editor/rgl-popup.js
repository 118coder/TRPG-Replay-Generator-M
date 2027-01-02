/* Layer: feature (editor)
 * Responsibility: RGL editor autocomplete popup, command execution, caret placement, line select/move/split.
 * Depends on: injected ctx from rgl-editor.js controller.
 * Exposes: MW.Features.Editor.createRglPopup(ctx) -> { updatePopupDoc, choose, popupKey, openPopup, closePopup, openShow, runAct, tryTab, caretRect, revealCaret, placePopup, selectLine, moveLine, splitLine }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Editor = MW.Features.Editor || {};

  function createRglPopup(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, alive, events, input, popup, readOnly, starts, insert,
      lineNumber, position, replaceRange, restore, rowEnd, rowStart, setActive, syncScroll,
      updateActiveLine,
      esc, root, contextOf, docForItem, mediaDefs, menuItems,
    } = ctx;

      function updatePopupDoc() {
        const box = popup.querySelector('#rglPopupDoc');
        if (!box) return;
        const doc = st.choiceDocs[st.choice];
        // 说明区始终保留固定高度：没有说明时也留空占位，切换指令时弹窗边界不抖动。
        box.hidden = false;
        box.scrollTop = 0;
        if (!doc || !doc.desc) { box.innerHTML = '<div class="rgl-doc-desc" aria-hidden="true"></div>'; return; }
        const exHtml = doc.ex ? `<code class="rgl-doc-ex">${esc(doc.ex)}</code>` : '';
        const nextHtml = doc.next ? `<span class="rgl-doc-next">${esc(doc.next)}</span>` : '';
        box.innerHTML = `<div class="rgl-doc-desc">${esc(doc.desc)}</div>${(exHtml || nextHtml) ? `<div class="rgl-doc-meta">${exHtml}${nextHtml}</div>` : ''}`;
      }
      function choose(index,scroll=true) {
        st.choices[st.choice]?.setAttribute('aria-selected','false');
        st.choice=index;
        const button=st.choices[st.choice];
        if (!button) return;
        button.setAttribute('aria-selected','true');
        input.setAttribute('aria-activedescendant',button.id);
        if (scroll) button.scrollIntoView({block:'nearest',inline:'nearest'});
        updatePopupDoc();
      }
      function popupKey(e) {
        if (popup.hidden) return false;
        if (e.shiftKey || e.ctrlKey || e.metaKey || e.altKey || !['ArrowDown','ArrowUp','Enter','Tab','Escape','Home','End'].includes(e.key)) {
          closePopup(); return false;
        }
        e.preventDefault(); e.stopPropagation();
        if (e.key==='Escape') closePopup();
        else if (e.key==='Enter' || e.key==='Tab') st.choices[st.choice]?.click();
        else if (e.key==='Home' || e.key==='End') choose(e.key==='Home'?0:st.choices.length-1);
        else choose((st.choice+(e.key==='ArrowDown'?1:-1)+st.choices.length)%st.choices.length);
        return true;
      }
      function openPopup(ctx) {
        let items = menuItems(ctx).filter(Boolean);
        const mode=document.documentElement.dataset.mediaMenu;
        if(['group','label'].includes(mode)&&['background','animation','bubble','audio','audio|tx_met','bgm','chatwindow'].includes(ctx.type)){
          const colors=new Map(mediaDefs().map(m=>[m.name,m.color])),groups=new Map(),other=[];
          for(const it of items){
            if(!colors.has(it.label)||it.act||it.force){other.push(it);continue;}
            const color=colors.get(it.label);
            if(!groups.has(color))groups.set(color,[]);
            groups.get(color).push(it);
          }
          const labelOf = (k) => MW.EchoLabels?.resolve?.(k)?.zh || k;
          const base=[...other];
          for(const [k,list] of groups)base.push({label:labelOf(k)+' · '+list.length+' 项 ›',group:list});
          if(mode==='label'){
            items=items.map(it=>{
              if(!colors.has(it.label)||it.act||it.force)return it;
              const k=colors.get(it.label);
              return {...it,label:it.label+' · '+labelOf(k)};
            });
          }else items=base;
        }
        function paint(options) {
          const docsByIdx = [];
          const rowsHtml = options.map((it,i)=>{
            if (it.header) return `<div class="rgl-head">${esc(it.header)}</div>`;
            if (it.seponly) return '<div class="rgl-sep"></div>';
            const info = docForItem(ctx, it);
            if (!it.disabled) docsByIdx.push(info);
            const tip = info?.desc ? ` title="${esc(info.desc)}"` : '';
            return `<button type="button" role="option" tabindex="-1" id="rglChoice${i}" data-i="${i}" aria-selected="false"${tip} ${it.disabled?'disabled':''}>${esc(it.label)}</button>${it.sep?'<div class="rgl-sep"></div>':''}`;
          }).join('');
          popup.innerHTML = `<div class="rgl-list">${rowsHtml}</div><div class="rgl-doc" id="rglPopupDoc" aria-live="polite" hidden></div>`;
          st.choices=Array.from(popup.querySelectorAll('.rgl-list button:enabled')); st.choice=-1;
          st.choiceDocs=docsByIdx;
          if (!st.choices.length) { closePopup(); return; }
          input.focus({preventScroll:true});
          popup.hidden=false;
          const listEl = popup.querySelector('.rgl-list');
          if (listEl) listEl.scrollTop = 0;
          choose(0);
          placePopup();
          popup.onclick=ev=>{
            const button=ev.target.closest('button:enabled');
            if (!button || popup.hidden) return;
            const it=options[+button.dataset.i];
            if (it.group) return paint([{label:'‹ 全部标签',back:options},...it.group]);
            if (it.back) return paint(it.back);
            if (it.act) { runAct(it.act); return; }
            insert(it.snippet,it.cpos,it.force);
            closePopup();
          };
        }
        paint(items);
      }
      function closePopup() {
        popup.hidden=true; popup.onclick=null; st.choices=[]; st.choice=-1;
        input.removeAttribute('aria-activedescendant');
      }
      popup.setAttribute('role','listbox'); popup.setAttribute('aria-label','剧本补全');
      input.setAttribute('aria-controls',popup.id);
      popup.onmousedown=e=>{ if (e.target.closest('button')) e.preventDefault(); };
      popup.addEventListener('pointermove',e=>{
        if (!e.movementX && !e.movementY) return;
        const i=st.choices.indexOf(e.target.closest('button'));
        if (i>=0 && i!==st.choice) choose(i,false);
      },{signal:events.signal});
      document.addEventListener('pointerdown',e=>{
        if (!popup.contains(e.target)) closePopup();
        if (!st.ctxMenu.contains(e.target)) st.ctxMenu.hidden=true;
      },{signal:events.signal});
      window.addEventListener('resize',closePopup,{signal:events.signal});
      function openShow(tab){
        if(!alive()||readOnly)return;
        const line=lineNumber(input.selectionStart),view=position();input.blur();
        root.ShowHub.open(tab,line,()=>{if(alive()){restore(view,true);updateActiveLine();}}).catch(e=>root.toast(e.message,'warn'));
      }
      async function runAct(act) {
        closePopup();
        if(act==='showTemplates'||act==='showDialogue'){openShow(act==='showTemplates'?'templates':'dialogue');return;}
        if (act === 'customAb') {
          const v = await MW.native.prompt('自定义切换效果名（插入 <名字=>）', '', '自定义效果');
          if (v) insert('<' + v + '=>', v.length + 2);
        } else if (act === 'customExit') {
          const raw = await MW.native.prompt('自定义互动退场（方法或 方法=帧数，例如 fade=12）', '', '自定义互动退场');
          const v = String(raw || '').trim().replace(/^[<〈]|[>〉]$/g, '');
          if (v) insert('<' + v + '=>', v.length + 2);
        } else if (act === 'importSE' || act === 'importBGM') {
          const v = await MW.native.prompt(act === 'importBGM' ? '背景音乐文件完整路径' : '音效文件完整路径（插入 {路径}）', '', '音效路径');
          if (v) insert(act === 'importBGM' ? v : '{' + v + '}', act === 'importBGM' ? v.length : v.length + 2);
        } else if (act === 'colorPicker') {
          const inp = document.createElement('input'); inp.type = 'color'; inp.value = '#ffffff';
          inp.style.cssText = 'position:fixed;left:-100px;top:0';
          document.body.appendChild(inp);
          inp.addEventListener('input', () => {
            const hex = '#' + inp.value.replace('#', '').toUpperCase();
            insert(hex, hex.length + 1);
            inp.remove();
          });
          inp.click();
          setTimeout(() => inp.remove(), 15000);
        }
      }
      function tryTab() {
        if (readOnly || !alive()) return false;
        const {start,end}=position(), text=input.value;
        const up=text.slice(rowStart(text,start),start), row=up+text.slice(end,rowEnd(text,end));
        const source=root.CommandZh.read(row), pos=root.CommandZh.locate(row,source,up.length);
        const ctx=contextOf(source.slice(0,pos),source.slice(pos));
        if (ctx) openPopup(ctx); else closePopup();
        return !popup.hidden;
      }
      // wrap=off：只量当前行的前缀，不把几千行正文塞进会折行的镜像节点。
      function caretRect(pos=input.selectionStart) {
        const cs=getComputedStyle(input), base=input.getBoundingClientRect(), text=input.value;
        const span=document.createElement('span');
        span.style.cssText='position:fixed;left:0;top:0;visibility:hidden;white-space:pre;pointer-events:none';
        span.style.font=cs.font; span.style.letterSpacing=cs.letterSpacing; span.style.tabSize=cs.tabSize;
        span.textContent=text.slice(rowStart(text,pos),pos);
        input.parentElement.appendChild(span);
        const width=span.getBoundingClientRect().width;
        span.remove();
        const line=lineNumber(pos)-1, height=parseFloat(cs.lineHeight)||20;
        return {x:base.left+parseFloat(cs.paddingLeft)+width-input.scrollLeft,
          y:base.top+parseFloat(cs.paddingTop)+line*height-input.scrollTop,height};
      }
      function revealCaret(pos) {
        const r=input.getBoundingClientRect(), {x,y,height}=caretRect(pos);
        const right=r.left+input.clientWidth-3, bottom=r.top+input.clientHeight;
        if (y<r.top) input.scrollTop+=y-r.top;
        else if (y+height>bottom) input.scrollTop+=y+height-bottom;
        if (x<r.left) input.scrollLeft+=x-r.left-10;
        else if (x>right) input.scrollLeft+=x-right+10;
        syncScroll();
      }
      function placePopup() {
        const {x,y,height}=caretRect(), gap=5, pad=8;
        const bounds=input.getBoundingClientRect();
        const above=y-gap-Math.max(bounds.top,pad), below=Math.min(bounds.bottom,innerHeight-pad)-y-height-gap;
        popup.style.maxHeight='';
        const wanted=popup.offsetHeight;
        const down=below>=wanted || below>=above;
        const avail=Math.max(88,down?below:above);
        if(wanted>avail)popup.style.maxHeight=Math.min(390,avail)+'px';
        popup.style.left=Math.max(pad,Math.min(x,bounds.right-popup.offsetWidth,innerWidth-popup.offsetWidth-pad))+'px';
        const top=down?y+height+gap:y-gap-popup.offsetHeight;
        popup.style.top=Math.max(pad,Math.min(top,innerHeight-popup.offsetHeight-pad))+'px';
      }
      function selectLine(n) {
        const idx=Math.max(0,Math.min(starts.length-1,n-1)), pos=starts[idx];
        input.focus({preventScroll:true}); input.setSelectionRange(pos,pos+st.painted[idx].length);
        revealCaret(pos); setActive(idx+1);
      }
      function moveLine(dir) {
        if (readOnly) return;
        const text=input.value, st=position(), first=rowStart(text,st.start);
        const last=rowEnd(text,Math.max(st.start,st.end-1));
        if (dir<0 ? !first : last===text.length) return;
        const a=dir<0?rowStart(text,first-1):last+1, b=dir<0?first-1:rowEnd(text,a);
        const block=text.slice(first,last), other=text.slice(a,b), delta=dir*(other.length+1);
        const moved=dir<0 ? block+'\n'+other : other+'\n'+block;
        replaceRange(Math.min(a,first),Math.max(last,b),moved,{...st,start:st.start+delta,end:st.end+delta});
      }
      const SAY_RE = /^(\[[\w\u4e00-\u9fff\u3040-\u30ff\uac00-\ud7af\ \.\,\(\)]+\]([<〈][^>〉]+[>〉])?:)([^\\"])+$/;
      function splitLine() {
        if (readOnly) return false;
        const s = input.selectionStart;
        const lineStart = rowStart(input.value,s);
        const lineEndRaw = input.value.indexOf('\n', s);
        const lineEnd = lineEndRaw < 0 ? input.value.length : lineEndRaw;
        const line = input.value.slice(lineStart, lineEnd);
        const m = line.match(SAY_RE);
        if (!m) return false;
        if (s!==input.selectionEnd) return false;
        const auto = (() => { try { return localStorage.getItem('mw.auto_periods') === '1'; } catch { return false; } })();
        const prev=auto && s>lineStart ? input.value[s-1] : '';
        const from=s-Number(/[,，;；]/.test(prev));
        const ins=(from<s || /[\w\u4e00-\u9fff\u3040-\u30ff\uac00-\ud7af]/.test(prev)?'。':'')+'\n'+m[1];
        const end=from+ins.length;
        replaceRange(from,s,ins,{...position(),start:end,end});
        return true;
      }

    return { updatePopupDoc, choose, popupKey, openPopup, closePopup, openShow, runAct, tryTab, caretRect, revealCaret, placePopup, selectLine, moveLine, splitLine };
  }

  MW.Features.Editor.createRglPopup = createRglPopup;
})();
