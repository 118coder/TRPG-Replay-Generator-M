/* Layer: feature (perf)
 * Responsibility: Perf stage script line trial insertion, restore line synchronization, line removal, and preview loop computation.
 * Depends on: injected ctx from perf-stage.js controller.
 * Exposes: MW.Features.Perf.createPerfTrial(ctx) -> { autoIndex, applyLines, insertRestoreLines, stateBefore, trialEntry, restoreFixes, retimeRestores, setRestore, removeLines, lastEffect, afterScriptChange, computeLoop, playFromStart }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Perf = MW.Features.Perf || {};

  function createPerfTrial(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, P, Restore, S, Trial, byId, clamp, computeAnchor, loadNear, renderAll, rows } = ctx;

    function autoIndex(arr, anchor, infos) {
      if (P.place === 'before') return clamp(anchor - 1, 0, arr.length);
      if (P.place === 'after') return clamp(anchor, 0, arr.length);
      const first = infos.find((x) => x && x.id);
      // 转场要用在下一次换背景之前
      if (first && byId.get(first.id) && byId.get(first.id).tag === 'transition') {
        for (let n = Math.max(1, anchor); n <= arr.length; n++) if (/^\s*<background>/i.test(arr[n - 1])) return n - 1;
      }
      return infos.some((x) => x && x.advance) ? clamp(anchor, 0, arr.length) : clamp(anchor - 1, 0, arr.length);
    }

    /** 把几行演出指令写进剧本（默认替换掉上一次试用；打开了「叠加」就接着往后加；打开了「结尾还原」就给会留下画面的演出补复位行） */
    async function applyLines(texts, label) {
      if (!S.doc || !st.CAT) return null;
      Trial.relink(P.trial);
      const original=S.doc.rgl;
      const r = await MW.api.perfParse(texts);
      if (!st.active || S.doc.rgl!==original) return null;
      const infos = r.items || [];
      const stack = P.stack && P.trial.length > 0;
      const olds = stack ? [] : P.trial.map((t) => t.line).filter((n) => n >= 1).sort((a, b) => b - a);
      const kept = stack ? P.trial.slice() : [];
      const anchorText = MW.getLine(P.anchor);
      const expectAnchor = P.anchor - olds.filter((n) => n <= P.anchor).length;
      let first = 0;
      // 结尾还原：演出前的画面状态决定复位行怎么写（镜头之前推过就写回推近值，滤镜之前开着就写回强度）
      const stmt = MW.stmtOfLine(P.anchor);
      const placedAfter = P.place === 'after' || (P.place === 'auto' && infos.some((x) => x && x.advance));
      const prev = stmt ? stateBefore(placedAfter ? stmt.end - 1 : stmt.start - 1) : {};
      // 并行叠加模式：为占时单行效果自动前置 <at>:time=(0,frames)，让它落在并行覆盖轨上，不推挤后续对白与音频
      const finalTexts = P.overlay ? texts.map((text, i) => {
        const inf = infos[i];
        if (!inf || !inf.advance || /^\s*<at>/i.test(text) || /^<fx:trans\./i.test(text)) return text;
        const dur = Math.max(1, Number(inf.frames) || 24);
        return `<at>:time=(0,${dur})${text}`;
      }) : texts;
      const rows = [], tail = [];
      let tailAt = [];
      try {
        await MW.mutateScript((a) => {
          olds.forEach((n) => { if (n >= 1 && n <= a.length) a.splice(n - 1, 1); });
          const anchor = Math.max(0, expectAnchor);
          let idx;
          if (stack) {
            // 叠加：接在上一条试用后面；但如果这次的效果要占时间，而上一条在台词前面，就放到台词后面
            const last = kept[kept.length - 1].line - olds.filter((n) => n < kept[kept.length - 1].line).length;
            idx = clamp(infos.some((x) => x && x.advance) && !P.overlay && last < anchor ? anchor : last, 0, a.length);
          } else idx = autoIndex(a, anchor, P.overlay ? infos.map((x) => (x ? Object.assign({}, x, { advance: false }) : x)) : infos);
          first = idx + 1;
          // 紧跟演出的复位行（end）和放到这一句末尾的复位行（persist）
          const endRows = [], tailRows = [];
          if (P.restore) {
            const before = a[idx - 1] || '';
            finalTexts.forEach((text, i) => {
              const plan = Restore.plan(infos[i], text, before, prev);
              if (!plan) return;
              for (const line of plan.lines) (plan.when === 'end' ? endRows : tailRows).push({ text: line, effect: i, restore: true, plan });
            });
          }
          rows.length = 0; tail.length = 0;
          finalTexts.forEach((text, i) => {
            rows.push({ text, info: infos[i], effect: i, restore: false, prev });
            rows.push(...endRows.filter((x) => x.effect === i));
          });
          a.splice(idx, 0, ...rows.map((x) => x.text));
          if (tailRows.length) {
            // 这一句末尾：台词行（或放在它后面的演出行）之后，到下一句 / 它的定时前缀之前
            const anchorIdx = Math.max(0, anchor - 1 + (idx < anchor ? rows.length : 0));
            tail.push(...tailRows);
            tailAt = insertRestoreLines(a, Math.max(anchorIdx, idx), anchorIdx, tailRows.map((x) => x.text)).map((k) => k + 1);
          }
          S.selection.line = first;
        }, label || (stack ? '演出台：叠加效果' : '演出台：加效果'), { select: null });
      } catch (e) { MW.toast('写入失败：' + e.message, 'err'); return null; }
      if(!st.active)return null;
      // 锚点 / 留下的试用：行号可能变了，按原文对回去
      if (MW.getLine(P.anchor) !== anchorText) {
        let hit = 0;
        for (let d = 1; d <= texts.length + 2 && !hit; d++) {
          if (MW.getLine(expectAnchor + d) === anchorText) hit = expectAnchor + d;
          else if (MW.getLine(expectAnchor - d) === anchorText) hit = expectAnchor - d;
        }
        P.anchor = hit || computeAnchor();
      }
      const entries = rows.map((x, k) => trialEntry(first + k, x)).concat(tail.map((x, k) => trialEntry(tailAt[k], x)));
      entries.sort((x, y) => x.line - y.line);
      for (const e of entries) if (e.restore) {
        const owner = entries.find((x) => !x.restore && x.effect === e.effect);
        if (owner) { e.restoreOf = owner; (owner.restores || (owner.restores = [])).push(e); }
      }
      Trial.relink(kept);
      P.trial = kept.concat(entries);
      P.edit = null;
      P.sel = P.trial.findIndex((t, i) => i >= kept.length && t.id && !t.restore);
      await afterScriptChange();
      return entries.filter((e) => !e.restore);
    }

    /* ---------------- 结尾还原：复位行跟演出一起插、一起撤、一起改时间 ---------------- */
    /** 把「这一句结束时」的复位行放到这一句末尾；返回新插入行的下标（0 起） */
    function insertRestoreLines(a, fromIdx, anchorIdx, texts) {
      let end = Math.max(0, fromIdx, anchorIdx);
      while (end + 1 < a.length && Trial.isAttachedLine(a[end + 1])) end++;
      a.splice(end + 1, 0, ...texts);
      return texts.map((_, k) => end + 1 + k);
    }
    /** 演出前的画面状态：这一帧之前最后一个画面段里的镜头 / 滤镜 / 色调 */
    function stateBefore(frame) {
      const seg = frame >= 0 && MW.segAt ? MW.segAt(frame) : null;
      const sc = (seg && seg.scene) || {};
      return { camera: sc.camera || {}, lens: sc.lens || {}, grade: sc.grade || '', vignette: sc.vignette || 0, dim: sc.dim || 0 };
    }
    function trialEntry(line, x) {
      if (x.restore) {
        const id = Restore.idOf(x.text), def = id ? byId.get(id) : null;
        return { line, text: x.text, id: def ? id : null, name: def ? `↺ ${def.name}` : '↺ 结尾还原', params: {}, advance: false, frames: 0, advance0: false, restore: true, effect: x.effect, plan: x.plan };
      }
      const it = x.info || {};
      return { line, text: x.text, id: it.id || null, name: it.name || '', params: it.params || {}, advance: !!it.advance, frames: it.frames || 0, advance0: !!it.advance, effect: x.effect, prev: x.prev || {} };
    }
    /** 演出的时长 / 定时变了之后，紧跟它的复位行该改成什么；没变化返回空数组 */
    function restoreFixes(c) {
      if (!c || c.restore || !c.restores) return [];
      const rs = c.restores.filter((r) => r.restore && r.plan && r.plan.when === 'end' && MW.getLine(r.line) === r.text);
      const plan = Restore.plan({ id: c.id, frames: Trial.framesOf(c) }, c.text, MW.getLine(c.line - 1), c.prev || {});
      if (!plan || plan.lines.length !== rs.length) return [];
      return rs.map((r, i) => ({ r, text: plan.lines[i] })).filter((f) => f.text !== f.r.text);
    }
    /** 复位行的时刻跟着演出走（在剧本里拖动演出条、改定时之后调用） */
    async function retimeRestores(c, label) {
      const fixes = restoreFixes(c);
      if (!fixes.length) return;
      try {
        await MW.mutateScript((a) => { fixes.forEach((f) => { if (a[f.r.line - 1] === f.r.text) { a[f.r.line - 1] = f.text; f.r.text = f.text; } }); }, label || '调整结尾还原时刻', { select: null });
      } catch (e) { MW.toast('结尾还原没有跟着改：' + e.message, 'err'); }
    }
    /** 给正在试用的这一条开 / 关结尾还原；开着的也作为之后新加演出的默认 */
    async function setRestore(c, on) {
      if (!c || c.restore || !c.id) return false;
      if (!on) {
        if (c.restores && c.restores.length) await removeLines(c.restores.map((r) => r.line), '演出台：取消结尾还原', true);
        return true;
      }
      const plan = Restore.plan({ id: c.id, frames: Trial.framesOf(c) }, c.text, MW.getLine(c.line - 1), c.prev && Object.keys(c.prev).length ? c.prev : Trial.stateBeforeLine(c.line));
      if (!plan) { MW.toast('这条演出结束时会自己恢复，不需要结尾还原', 'warn', 2200); return false; }
      const prev = c.prev && Object.keys(c.prev).length ? c.prev : Trial.stateBeforeLine(c.line);
      let at = [];
      try {
        await MW.mutateScript((a) => {
          if (a[c.line - 1] !== c.text) return a;
          const anchorIdx = Math.max(0, (P.anchor || 1) - 1);
          at = plan.when === 'end'
            ? (a.splice(c.line, 0, ...plan.lines), plan.lines.map((_, k) => c.line + k))
            : insertRestoreLines(a, c.line - 1, anchorIdx, plan.lines);
          S.selection.line = c.line;
        }, '演出台：结尾还原', { select: c.line });
      } catch (e) { MW.toast('写入失败：' + e.message, 'err'); return false; }
      const entries = at.map((k) => trialEntry(k + 1, { text: MW.getLine(k + 1), restore: true, plan }));
      c.prev = prev;
      (c.restores || (c.restores = [])).push(...entries);
      entries.forEach((e) => { e.restoreOf = c; });
      P.trial.push(...entries);
      P.trial.sort((x, y) => x.line - y.line);
      if (P.sel >= 0) P.sel = P.trial.indexOf(c);
      computeLoop(); await loadNear();
      return true;
    }
    async function removeLines(victim, label, keepRest) {
      // 撤掉一条演出时，它的结尾还原行一起走
      const hit = new Set(victim);
      const extra = P.trial.filter((t) => t.restore && t.restoreOf && hit.has(t.restoreOf.line)).map((t) => t.line);
      victim = [...new Set(victim.concat(extra))].filter((n) => n >= 1).sort((a, b) => a - b);
      const rest = P.trial.filter((t) => !victim.includes(t.line));
      for (const t of rest) if (t.restores) t.restores = t.restores.filter((r) => !victim.includes(r.line));
      if (victim.length) {
        const anchorText = MW.getLine(P.anchor);
        await MW.mutateScript((a) => {
          victim.slice().sort((x, y) => y - x).forEach((n) => { if (n <= a.length) a.splice(n - 1, 1); });   // 从后往前删，行号才不会串
          S.selection.line = Math.max(1, P.anchor - victim.filter((n) => n < P.anchor).length);
        }, label);
        if (MW.getLine(P.anchor) !== anchorText) { const at = MW.lines().indexOf(anchorText); if (at >= 0) P.anchor = at + 1; else P.anchor = computeAnchor(); }
      }
      Trial.relink(rest);
      P.trial = keepRest ? rest : [];
      if (P.edit && victim.includes(P.edit.line)) P.edit = null;
      if (!P.trial.some((t, i) => i === P.sel && !t.restore)) P.sel = P.trial.findIndex((t) => t.id && !t.restore);
      await afterScriptChange();
    }
    /** 试用里最后一条演出（跳过它带的结尾还原行）：「撤销上一条」撤的就是它 */
    function lastEffect() {
      for (let i = P.trial.length - 1; i >= 0; i--) if (P.trial[i] && !P.trial[i].restore) return P.trial[i];
      return null;
    }

    async function afterScriptChange() {
      S.selection.line = P.anchor || S.selection.line;
      computeLoop();
      await loadNear();
      if(!st.active)return;
      renderAll();
      playFromStart();
    }

    /** 循环播放的范围：锚点这句台词前后，加上试用效果自己的时长 */
    function computeLoop() {
      const fps = (S.tl && S.tl.fps) || 30;
      const total = (S.tl && S.tl.totalFrames) || 0;
      if (!total) { st.loopA = st.loopB = 0; return; }
      const stmt = MW.stmtOfLine(P.anchor);
      let start = stmt ? stmt.start : 0;
      let end = stmt ? stmt.end : start;
      for (const t of P.trial) {
        const s = MW.stmtOfLine(t.line);
        if (!s) continue;
        if (s.end > end) end = s.end;
        if (s.start < start) start = s.start;
      }
      const holds = P.trial.some((t) => t.advance);
      end += holds ? Math.round(fps * 0.7) : Math.round(fps * 2.5);     // 不占时的效果要往后多看一会儿
      start = Math.max(0, start - Math.round(fps * 0.5));               // 往前留一点，看得见是从哪句开始的
      if (end - start < fps * 2) end = start + fps * 2;
      st.loopA = clamp(start, 0, Math.max(0, total - 2));
      st.loopB = clamp(Math.max(end, st.loopA + 2), st.loopA + 2, total);
    }
    function playFromStart() {
      computeLoop();
      MW.seekFrame(st.loopA, { select: false });
      MW.play();
    }


    return { autoIndex, applyLines, insertRestoreLines, stateBefore, trialEntry, restoreFixes, retimeRestores, setRestore, removeLines, lastEffect, afterScriptChange, computeLoop, playFromStart };
  }

  MW.Features.Perf.createPerfTrial = createPerfTrial;
})();
