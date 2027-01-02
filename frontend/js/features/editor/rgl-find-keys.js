/* Layer: feature (editor)
 * Responsibility: RGL editor find/replace bar controls, line indent/outdent, and editor keyboard handling (`handleKey`).
 * Depends on: injected ctx from rgl-editor.js controller.
 * Exposes: MW.Features.Editor.createRglFindKeys(ctx) -> { syncSearch, nextHit, doFind, replaceOne, openFind, closeFind, indentLines, handleKey }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Editor = MW.Features.Editor || {};

  function createRglFindKeys(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, alive, chrT, findbar, input, rail, readOnly, starts,
      applyHistory, caretRect, closePopup, hideHint, lineRanges, load, moveLine, popupKey,
      position, refresh, replaceRange, replaceSelection, restore, revealCaret, rowEnd, rowStart,
      selectLine, showLinePreview, splitLine, tryTab, updateActiveLine,
      root, getEditor,
    } = ctx;

      function syncSearch() {
        st.searchQ=findbar.querySelector('#rglFindQ').value;
        st.searchRe=findbar.querySelector('#rglRegex').checked;
        lineRanges();
      }
      function nextHit(back) {
        return back ? st.hits.findLast(r=>r.start<input.selectionStart) || st.hits.at(-1)
          : st.hits.find(r=>r.start>=input.selectionEnd) || st.hits[0];
      }
      function doFind(back) {
        syncSearch();
        const hit=nextHit(back);
        if (!hit) { refresh(); if (st.searchQ) root.toast?.(st.invalidSearch?'正则表达式无效':'没有找到匹配'); return; }
        input.setSelectionRange(hit.start,hit.end);
        st.hitCur=st.hits.indexOf(hit);
        updateActiveLine(); refresh(); revealCaret(hit.start);
      }
      function replaceOne(all) {
        if (readOnly) return;
        syncSearch();
        if (!st.hits.length) { if (st.searchQ) root.toast?.(st.invalidSearch?'正则表达式无效':'没有找到匹配'); return; }
        const replacement=findbar.querySelector('#rglFindR').value.replace(/\\n/g,'\n').replace(/\\t/g,'\t');
        const pos=position(), text=input.value;
        const selection=st.hits.find(h=>h.start===pos.start && h.end===pos.end);
        const matches=all ? st.hits : [selection || nextHit(false)];
        const start=matches[0].start, end=matches.at(-1).end;
        let last=start, caret=pos.start, out='';
        for (const hit of matches) {
          const rep=st.searchRe ? replacement.replace(/\$(\d+)/g,(_,n)=>hit.captures[n-1]??'') : replacement;
          out+=text.slice(last,hit.start)+rep;
          if (hit.end<=pos.start) caret+=rep.length-(hit.end-hit.start);
          else if (hit.start<pos.start) caret=start+out.length;
          last=hit.end;
        }
        if (!all) caret=start+out.length;
        replaceRange(start,end,out,{...pos,start:caret,end:caret},false);
        if (all) root.toast?.(`已替换 ${matches.length} 处`); else revealCaret(caret);
      }
      function openFind() {
        closePopup(); hideHint();
        const sel = input.value.slice(input.selectionStart, input.selectionEnd);
        if (sel && sel.indexOf('\n') < 0) findbar.querySelector('#rglFindQ').value = sel;
        findbar.hidden = false;
        const q = findbar.querySelector('#rglFindQ');
        syncSearch(); refresh(); q.focus(); q.select();
      }
      function closeFind() { findbar.hidden=true; st.searchQ=''; refresh(); input.focus({preventScroll:true}); revealCaret(); }

      function indentLines(outdent) {
        if (readOnly || !alive()) return;
        const {start, end} = position(), text = input.value;
        const ls = rowStart(text, start);
        let le = rowEnd(text, end);
        if (end > start && end === ls && start === end) le = rowEnd(text, end);
        const lines = text.slice(ls, le).split('\n');
        let dStart = 0, dEnd = 0;
        const next = lines.map((ln, i) => {
          if (outdent) {
            const m = ln.match(/^(?:\t| {1,2})/);
            const cut = m ? m[0].length : 0;
            if (i === 0) dStart = -cut;
            dEnd -= cut;
            return ln.slice(cut);
          }
          if (i === 0) dStart = 2;
          dEnd += 2;
          return '  ' + ln;
        }).join('\n');
        const ns = Math.max(ls, start + dStart), ne = Math.max(ns, end + (start === end ? dStart : dEnd));
        replaceRange(ls, le, next, {...position(), start: ns, end: ne, dir: 'none'});
        refresh();
      }
      function handleKey(e) {
        if (e.defaultPrevented || e.isComposing || e.keyCode===229) return false;
        const mod=e.ctrlKey || e.metaKey, k=String(e.key).toLowerCase();
        if (popupKey(e)) return true;
        if (e.key==='Escape' && !findbar.hidden && st.ctxMenu.hidden) { closeFind(); e.preventDefault(); e.stopPropagation(); return true; }
        if (!st.ctxMenu.hidden) { st.ctxMenu.hidden=true; if (e.key==='Escape') { e.preventDefault(); e.stopPropagation(); return true; } }
        if (e.key==='Tab' && !e.altKey) {
          // Tab 相关快捷键：
          // - 裸 Tab（无修饰键）：优先弹出/确认指令补全（沿用原有交互）；无补全候选时插入 Tab 缩进而不是跳焦点
          // - Shift+Tab：反缩进（行首减 1 个制表符或最多 2 个空格；弹窗打开时 popupKey 已优先拦截）
          // - Ctrl+Tab：强制插入 Tab 缩进（不弹补全，便于排版台词）
          // - 小键盘 Decimal / 主键盘句点（小键盘区）：保留原补全入口
          if (e.shiftKey) { indentLines(true); e.preventDefault(); e.stopPropagation(); return true; }
          if (mod) { if (readOnly) return false; replaceSelection(chrT()); e.preventDefault(); e.stopPropagation(); return true; }
          if (!tryTab()) { if (readOnly) return false; replaceSelection(chrT()); }
          e.preventDefault(); e.stopPropagation(); return true;
        }
        if (!mod && !e.altKey && !e.shiftKey && (e.key==='Decimal' || (e.key==='.' && e.location===3))) {
          if (!tryTab()) return false;
        } else if (mod && k==='f') openFind();
        else if (mod && k==='g') {
          const total=starts.length;
          root.native.prompt(`跳转到第几行（1 ~ ${total}）：`,String(st.activeLine||1),'跳转行').then(ans=>{
            const target=Math.min(total,parseInt(ans,10));
            if (alive() && target>0) { getEditor()?.setLine(target); selectLine(target); }
          });
        } else if (readOnly) return false;
        else if (mod && (k==='z' || k==='y')) applyHistory(k==='z' && !e.shiftKey ? -1 : 1);
        else if (e.altKey && k==='f10') rail.querySelector('[tabindex="0"]').focus();
        else if (e.altKey && (k==='arrowup' || k==='arrowdown')) moveLine(k==='arrowup'?-1:1);
        else if (e.altKey && k==='enter') { if (!splitLine()) return false; }
        else if (mod && k==='s') root.saveProject?.();
        else if (mod && k==='r') { const pos=position(); load(); restore(pos); updateActiveLine(); root.toast?.('已从项目重新载入剧本'); }
        else if (e.altKey && k==='p') {
          const r=caretRect();
          showLinePreview({clientX:r.x,clientY:r.y+r.height},st.activeLine||1,{pinned:true});
        } else return false;
        e.preventDefault(); e.stopPropagation(); return true;
      }
      input.addEventListener('keydown',handleKey);

    return { syncSearch, nextHit, doFind, replaceOne, openFind, closeFind, indentLines, handleKey };
  }

  MW.Features.Editor.createRglFindKeys = createRglFindKeys;
})();
