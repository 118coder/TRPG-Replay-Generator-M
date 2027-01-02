/* Layer: feature (core)
 * Responsibility: Line indexing, undo/redo history, script mutation transactions (`applyScript`/`mutateScript`), and line/dialogue helpers.
 * Depends on: injected ctx from core.js controller.
 * Exposes: MW.Features.Core.createCoreDoc(ctx) -> { lineTable, historySelection, pushUndo, undo, redo, applyScript, mutateScript, dialogParts, lines }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Core = MW.Features.Core || {};

  function createCoreDoc(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, S, clamp, clone, compileNow, newLineIdentity, parseLine } = ctx;

    function lineTable(){
      const raw=S.doc?.rgl;
      if(raw!==st.cachedRaw){st.cachedRaw=raw;st.cachedLines=raw==null?[]:raw.split('\n');}
      return st.cachedLines;
    }
    const lines = () => lineTable().slice();
    const setLines = (arr) => { if (S.doc) S.doc.rgl = arr.join('\n'); };
    MW.lines = lines;
    MW.getLine = (n) => lineTable()[n - 1] || '';

    let indexedTimeline, byLine;
    MW.segmentOfLine = line => {
      if(!S.tl)return null;
      if(indexedTimeline!==S.tl){
        indexedTimeline=S.tl;byLine=new Map();
        for(const s of S.tl.segments){const prev=byLine.get(s.line);if(!prev||(!prev.frames&&s.frames>0))byLine.set(s.line,s);}
      }
      return byLine.get(line)||null;
    };
    /** 找某一行最贴近的画面段：精确命中优先，空白/注释行回退到最近的上一条有效段，再退首段。 */
    MW.segmentForScriptLine = line => {
      const exact = MW.segmentOfLine(line);
      if (exact && (exact.frames > 0 || exact.scene)) return exact;
      const segs = S.tl?.segments || [];
      let best = null;
      for (const s of segs) {
        if ((s.line || 0) <= line && (s.frames > 0 || !best)) best = s;
      }
      return best || segs[0] || null;
    };
    /** 某一行指令在时间轴上的起止（叠加在别的指令上的演出没有自己的画面段，也能查到） */
    MW.stmtOfLine = (line) => (S.tl && S.tl.stmts ? S.tl.stmts[line - 1] || null : null);
    // 「占时间的段」下标表：换了一次编译结果才重算，之后每帧二分查找，不再整表扫描（长工程不卡）
    let realIdx = null, realFor = null;
    MW.segAt = (frame) => {
      if (!S.tl || !S.tl.segments.length) return null;
      const segs = S.tl.segments;
      if (realFor !== S.tl) {
        realFor = S.tl;
        realIdx = [];
        for (let i = 0; i < segs.length; i++) if (segs[i].frames > 0) realIdx.push(i);
      }
      if (!realIdx.length) return null;
      let lo = 0, hi = realIdx.length;
      while (lo < hi) { const mid = (lo + hi) >> 1; if (segs[realIdx[mid]].start > frame) hi = mid; else lo = mid + 1; }
      return segs[realIdx[Math.max(0, lo - 1)]] || segs[realIdx[0]];
    };
    MW.segIndex = (seg) => (seg ? seg.index : -1);
    MW.segByIndex = (i) => (S.tl ? S.tl.segments[i] : null);

    // 行锚只在内存中存在。随文档快照、撤销和行号迁移；不能凭名字在另一份工程里认领同一行。
    const lineRefs = new WeakMap();
    MW.takeLineRefs=doc=>lineRefs.get(doc);
    MW.restoreLineRefs=(doc,refs)=>lineRefs.set(doc,refs||new Map());
    MW.lineRef = (line, create=true) => {
      if (!S.doc || !line) return;
      let refs=lineRefs.get(S.doc);
      if (!refs && create) lineRefs.set(S.doc,refs=new Map());
      if (!refs) return;
      if (!refs.has(line) && create) refs.set(line,{});
      return refs.get(line);
    };
    MW.locateRef = ref => {
      const refs=lineRefs.get(S.doc);
      if (refs && ref) for(const [line,key] of refs) if(key===ref) return line;
      return 0;
    };
    MW.historyDoc = () => {
      const copy=clone(S.doc), refs=lineRefs.get(S.doc);
      if(refs?.size)lineRefs.set(copy,new Map(refs));
      MW.EditWorkspace?.bindCopy(copy,S.doc);
      return copy;
    };
    // 两个卡片视图共用同一套锚点定位。优先匹配原来的前后缀，兼容重复台词。
    MW.rowAnchor=(before,after,i)=>{
      if(!before?.[i]||!after.length)return -1;
      if(before[i].raw===after[i]?.raw)return i;
      const shifted=i+after.length-before.length;
      if(before[i].raw===after[shifted]?.raw)return shifted;
      let best=-1;
      for(let j=0;j<after.length;j++)if(after[j].raw===before[i].raw&&(best<0||Math.abs(j-i)<Math.abs(best-i)))best=j;
      return best<0?Math.min(i,after.length-1):best;
    };
    function historySelection(){
      return {sel:S.selection.line,avgSelection:S.mode==='avg'?S.avg?.selected?.slice():undefined};
    }
    function pushUndo(label) {
      if (!S.doc) return;
      S.undo.push({ doc: MW.historyDoc(), time: S.time, ...historySelection(), label: label || '编辑', at: Date.now() });
      if (S.undo.length > 60) S.undo.shift();
      S.redo.length = 0;
      S.ui.dirty = true;
      MW.emit('history');
      MW.Recovery?.scheduleDraft?.();
    }
    function undo() {
      if (!S.undo.length) return MW.toast('没有可撤销的操作', 'warn');
      const cur = { doc: MW.historyDoc(), time: S.time, ...historySelection(), label: '当前', at: Date.now() };
      const prev = S.undo.pop();
      S.redo.push(cur);
      MW.EditWorkspace?.bindCopy(prev.doc,S.doc);
      S.doc = prev.doc;
      S.time = prev.time || 0;
      S.selection.line = prev.sel || 0;
      S.ui.dirty = true;
      MW.emit('doc',{history:true,avgSelection:prev.avgSelection});
      MW.emit('history');
      MW.scheduleCompile(30);
      MW.Recovery?.scheduleDraft?.();
      MW.Atelier.toastUndo('剧本',prev.label,()=>{if(S.redo.at(-1)===cur)redo();else MW.toast('已继续编辑，重做记录已更新');});
    }
    function redo() {
      if (!S.redo.length) return MW.toast('没有可重做的操作', 'warn');
      const cur = { doc: MW.historyDoc(), time: S.time, ...historySelection(), label: '撤销点', at: Date.now() };
      const next = S.redo.pop();
      S.undo.push(cur);
      MW.EditWorkspace?.bindCopy(next.doc,S.doc);
      S.doc = next.doc;
      S.time = next.time || 0;
      S.selection.line = next.sel || 0;
      S.ui.dirty = true;
      MW.emit('doc',{history:true,avgSelection:next.avgSelection});
      MW.emit('history');
      MW.scheduleCompile(30);
      MW.Recovery?.scheduleDraft?.();
      MW.toast('已重做');
    }
    MW.undo = undo; MW.redo = redo;
    MW.mark = pushUndo;

    // 行号迁移（内容对齐 / 结构化 edits / 显式 map）只在 Rust 规则内核里算一份，界面与 MCP/CLI 不再各算一套。同步提交，避免连续输入时旧响应覆盖新行。
    let warnedMismatch = false;
    function applyScript(text, opts) {
      const doc = S.doc, old = doc.rgl;
      const o = opts || {}, structured = o.edits || o.map;
      if (old === text && !structured) return text;
      const ov = doc.overrides?.lines || {}, hasOv = Object.keys(ov).length > 0;
      const refs=lineRefs.get(doc);
      if (refs?.size || old.includes('mw-pos:') || old.includes('机位:') || hasOv) {
        const a = old.split('\n'), b = text.split('\n'), req = { old, next: text };
        const edits = typeof o.edits === 'function' ? o.edits(b) : o.edits;
        if (edits?.length) req.edits = edits;
        if (o.map) req.map = o.map;
        // 行锚靠对象身份认行，内核只拿序号，这里用原对象重建。
        const list = refs?.size ? [...refs] : null;
        if (list) req.refs = list.map(([source], i) => [source, i]);
        if (hasOv) { req.overrides = doc.overrides; req.oldDialog = a.map(x => !!dialogParts(x)); }
        if (old.includes('mw-pos:') || old.includes('机位:')) { req.marks = true; req.nextDialog = b.map(x => parseLine(x).type === 'dialog'); }
        const res = MW.Rules.call('script.edit', req);
        if (list) lineRefs.set(doc, new Map(res.refs.map(([dest, i]) => [dest, list[i][1]])));
        const added = res.conflictsAdded | 0, conflicts = res.overrides?.lineConflicts || [];
        if (res.overrides && doc.overrides) { doc.overrides.lines = res.overrides.lines || {}; doc.overrides.lineConflicts = conflicts; }
        if (added) {
          // 内核不造随机 id：新增冲突在这里补上稳定身份，并同步到暂存的覆盖数据。
          for (const item of conflicts.slice(-added)) if (!item.id) {
            const id = newLineIdentity(); item.id = id;
            if (item.overrideData) { item.overrideData.id = id; if (item.overrideData.fade) item.overrideData.fade = { ...item.overrideData.fade, id }; }
          }
          doc.rgl = text = res.text;
          MW.emit('line-conflicts',{count:conflicts.length});
          MW.toast(`检测到 ${added} 条重复对白的覆盖属性无法安全匹配，已暂存；请在剧本栏恢复绑定或撤销本次文本编辑。`,'warn');
        }
        if (res.editsMismatch && !warnedMismatch) { warnedMismatch = true; console.warn('[applyScript] edits 与实际文本不一致，已退回内容对齐', edits); }
        text = res.text;
      }
      doc.rgl=text; S.ui.dirty=true; return text;
    }
    MW.applyScript=applyScript;
    MW.commitSource = (input,map) => {
      const start=input.selectionStart, end=input.selectionEnd;
      const st=input.scrollTop, sl=input.scrollLeft;
      const source=MW.CommandZh.source(input);
      const next=applyScript(source, map ? {map} : undefined);
      if (next!==source) {
        MW.CommandZh.load(input,next);
        input.setSelectionRange(start,end);
        input.scrollTop=st; input.scrollLeft=sl;
      }
    };
    async function mutateScript(fn, label, opts = {}) {
      const old = S.doc.rgl, before=S.selection.line;
      const arr = lines();
      const result = fn(arr) || arr;
      const newRgl = result.join('\n');
      if (newRgl === old && !opts.forceMove) { MW.scheduleCompile(0); return; }
      const after=opts.select ?? S.selection.line;
      S.selection.line=before; pushUndo(label);
      // edits 可以是函数：fn 跑完才知道实际下标，这时再取（此时 doc.rgl 仍是旧文本）。
      applyScript(newRgl, { edits: typeof opts.edits === 'function' ? opts.edits(result) : opts.edits, map: opts.map });
      if (typeof opts.afterApply === 'function') opts.afterApply();
      S.selection.line=clamp(after,1,lines().length);
      MW.emit('doc',{willCompile:true});
      await compileNow();
    }
    MW.mutateScript = mutateScript;

    MW.insertLine = (afterLine, text, label = '插入') => {
      let at = afterLine, inserted;
      const arr = lines();
      // 0 = 插到开头（见 panels.js 插背景到最前）；仅「未指定」才回退末尾。
      // 旧写法 !at 把 0 当末尾，导致「在开头插入」跳到结尾。
      if (at == null || !Number.isFinite(Number(at))) at = arr.length;
      // 默认插到结尾注释 #e 之前
      return mutateScript((a) => {
        let idx = clamp(at, 0, a.length);
        if (idx === a.length && a.length && a[a.length - 1].trim().startsWith('#e')) idx = a.length - 1;
        inserted=idx; a.splice(idx, 0, text);
        S.selection.line = idx + 1;
        return a;
      }, label, {edits: () => [{op:'insert', at: inserted, lines: text.split('\n')}]});
    };
    MW.insertLineBefore = (line, text, label = '插入') => {
      const at = clamp(line || 1, 1, lines().length + 1);
      return mutateScript((a) => {
        a.splice(at - 1, 0, text);
        S.selection.line = at;
        return a;
      }, label, { select: at, edits:[{op:'insert', at: at - 1, lines: text.split('\n')}] });
    };
    MW.deleteLine = (line, label = '删除该行') => {
      const last=line; let removed;
      return mutateScript((a) => {
      if (line < 1 || line > a.length) return a;
      // 删除片段时一起去掉它的排程，避免下一句意外换轨。
      if (line>1 && /^\s*<at>:/i.test(a[line-2]) && !/^\s*(?:#|$|<at>:)/i.test(a[line-1])) {
        a.splice(line-2,1); line--;
      }
      a.splice(line - 1, 1);
      removed = {op:'delete', from: line - 1, to: last - 1};
      S.selection.line = Math.max(1, Math.min(line, a.length));
      return a;
      }, label, {edits: () => removed ? [removed] : []});
    };
    MW.copyScriptLine=raw=>{
      if(/^\s*<compose>:/.test(raw)){
        const cut=raw.indexOf(',data=');
        if(cut<0)return raw;
        try{
          const head=raw.slice(0,cut+6),data=JSON.parse(raw.slice(cut+6));
          data.实例编号=newLineIdentity();
          return head+JSON.stringify(data);
        }catch{return raw;}
      }
      const match=raw.match(/^(\s*#\s*mw-(?:sequence|global):)(.+)$/);
      if(!match)return raw;
      try{const data=JSON.parse(match[2]);data.id=newLineIdentity();return match[1]+JSON.stringify(data);}catch{return raw;}
    };
    MW.duplicateLine = (line) => {
      const copied=clone(MW.getOv(line)); let added;
      return mutateScript((a) => {
        if (line < 1 || line > a.length) return a;
        added=MW.copyScriptLine(a[line - 1]); a.splice(line, 0, added);
        S.selection.line = line + 1;
        return a;
      }, '复制该行',{select:line+1,edits:()=>added?[{op:'insert',at:line,lines:[added]}]:[],afterApply:()=>MW.cloneLineOverrideTo(line+1,copied)});
    };
    MW.moveLine = (line, dir) => {
      if (!Number.isInteger(line) || ![-1,1].includes(dir) || line<1 || line>lines().length || line+dir<1 || line+dir>lines().length) return;
      return mutateScript((a) => {
      const i = line - 1, j = i + dir;
      if (i < 0 || j < 0 || i >= a.length || j >= a.length) return a;
      [a[i], a[j]] = [a[j], a[i]];
      S.selection.line = j + 1;
      return a;
    }, dir < 0 ? '上移' : '下移',{edits:[{op:'move', from: line-1, to: line-1+dir}],forceMove:true});
    };

    /** 只改正文，保留说话人、方法与音效 */
    function dialogParts(raw) {
      const m = String(raw).match(/^(\s*\[[^\]]+\](?:<[^>]*>)*\\?[:：])([\s\S]*?)((?:<[^>]+>)*(?:\{[^{}]*\})*)$/);
      if (!m) return null;
      return { prefix: m[1], text: m[2], suffix: m[3] };
    }
    MW.dialogParts = dialogParts;
    MW.setLineText = (line, text, opts = {}) => {
      const raw = MW.getLine(line);
      const d = dialogParts(raw);
      if (!d) { MW.replaceLine(line, text); return; }
      const next = d.prefix + text + d.suffix;
      MW.replaceLine(line, next, opts.label || '改台词');
    };
    MW.replaceLine = (line, text, label = '编辑') => {
      if (MW.getLine(line) === text) return;
      return mutateScript((a) => { if (line >= 1 && line <= a.length) a[line - 1] = text; return a; }, label, {edits:[{op:'replace', from: line-1, to: line-1, lines: text.split('\n')}]});
    };


    return { lineTable, historySelection, pushUndo, undo, redo, applyScript, mutateScript, dialogParts, lines };
  }

  MW.Features.Core.createCoreDoc = createCoreDoc;
})();
