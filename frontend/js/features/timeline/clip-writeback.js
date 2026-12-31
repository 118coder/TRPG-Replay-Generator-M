/* Layer: features/timeline
 * Responsibility: 片段时长/轨道/起点写回剧本（修复版 2026-12-31）。
 *   - 修剪时长/左裁：只写 overrides（duration / editStart），绝不插 <at> 行，行号永不变；
 *   - 自由摆放移动（Ctrl 拖或 moveLineStart）：只写 overrides.editStart，不插 <at>，其它句位置不变；
 *   - 顺序顺延/收拢移动（flowMoveLineStart，普通拖动主线台词）：基于会话快照幂等计算后句位置并写 editStart，
 *     行数恒定不插行，后句自动跟随收拢；行号不变故无需重映射。
 * Exposes: MW.Features.Timeline.createClipWriteback(ctx) -> { timing, setLineTrack, trimLine, trimClipLeft, moveLineStart, flowMoveLineStart, independentClip, independentSpan, editIndependent }
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Timeline = MW.Features.Timeline || {};

  function createClipWriteback(ctx) {
    const {
      TrackState, TRACK_LIMIT, clamp, showAction, showTime, setShowTime,
      atBefore, atTokens, atTrack, atDuration, atTime,
      getSelectedClip, setSelectedClip, render,
    } = ctx;

    function independentClip(el) {
      const lane=el?.closest('[data-lane]')?.dataset.lane;
      if(!el)return null;
      const line=Number(el.dataset.line);
      // 优先读取内核实时语句排程起点与覆盖层时长，避免使用上一次重绘 DOM 缓存的 data-start/data-frames
      const stLive = line ? MW.stmtOfLine(line) : null;
      const ovDur = line ? Number(MW.getOv(line).duration) || 0 : 0;
      const vc = lane === 'voice' && line ? MW.getOv(line).voiceClip : null;
      const start = vc ? vc.start : (stLive && stLive.start != null ? stLive.start : Number(el.dataset.start??Math.max(0,ctx.xToFrame(parseFloat(el.style.left)||0))));
      const frames = vc && vc.frames > 0 ? vc.frames : (ovDur > 0 ? ovDur : (stLive && stLive.frames > 0 ? stLive.frames : (Number(el.dataset.frames)||Math.max(1,ctx.xToFrame(parseFloat(el.style.width)||0)))));
      return independentSpan(lane,line,start,frames,!!el.dataset.voice);
    }
    function independentSpan(lane,line,start,frames,recorded){
      if(!(lane==='voice'||['bg','music','adjust','replay','persistent-image'].includes(lane)||/^layer:(?:Am(?:S\d*|\d+)|Bb(?:S\d*)?)$/.test(lane)))return null;
      if(lane==='voice')return {lane,line,start,frames,pending:!recorded,sourceIn:MW.getOv(line).voiceClip?.sourceIn||0};
      const key=lane==='persistent-image'?'props':lane.startsWith('layer:')?lane.slice(6):lane;
      for(const [id,ov] of Object.entries(MW.S.doc.overrides?.lines||{})){
        const saved=ov.visualTrims?.[key];if(!saved)continue;
        const origin=(MW.stmtOfLine(+id)?.start??0)+saved.offset;
        if(origin+saved.from===start&&origin+saved.to===start+frames)return {lane,line:+id,start,frames,key,origin,span:saved.span};
      }
      return {lane,line,start,frames,key,origin:start,span:frames};
    }
    async function editIndependent(c,start,frames,left=false){
      if(!c)return;
      const st=MW.stmtOfLine(c.line);
      if(!st||TrackState.isLocked(st.track))return MW.toast('该轨道不可编辑','warn');
      if(c.pending)return MW.toast('请先导入这句的配音','warn');
      const result=MW.Rules.call('cut.trim',{clip:c,frame:Math.round(start),frames:Math.round(frames),side:left?'left':'set'});
      const {from,to,sourceIn}=result;
      start=result.start;frames=result.frames;
      if(c.lane==='voice'){
        if(start===c.start&&frames===c.frames)return;
        await MW.setOv(c.line,{voiceClip:{start,frames,sourceIn}},{label:'调整独立配音'});
        return;
      }
      if(c.origin+from===c.start&&to-from===c.frames)return;
      const visualTrims={...MW.getOv(c.line).visualTrims};
      if(!from&&to===c.span)delete visualTrims[c.key];
      else visualTrims[c.key]={offset:Math.max(0,c.origin-st.start),span:c.span,from,to};
      await MW.setOv(c.line,{visualTrims:Object.keys(visualTrims).length?visualTrims:null},{label:'独立裁剪画面轨'});
    }

    /* ---------------- 轨道 / 时长 / 起点：修剪只写覆盖层，不插 <at> ---------------- */
    async function timing(line, key, value, label, editStart) {
      const st = MW.stmtOfLine(line); if (!st || TrackState.isLocked(st.track)) return;
      if (key === 'hold') {
        const dur = clamp(Math.round(Number(value)), 1, 2160000);
        const patch = { duration: dur };
        if (editStart != null) patch.editStart = Math.max(0, Math.round(editStart));
        const raw = MW.getLine(line) || '';
        const info = showAction(raw), def = info ? MW.ShowSyntax?.find(info.id) : null;
        if (info && def && def.timing === 'timed') {
          const cur = showTime(raw) || { start: 0, dur };
          const changed = setShowTime(raw, cur.start, dur);
          if (changed != null && changed !== raw) {
            await MW.mutateScript(arr => { arr[line - 1] = changed; }, label, {
              forceMove: true, relocate: n => n, select: line,
              afterApply: () => {
                const prev = MW.getOv(line);
                MW.S.doc.overrides.lines[String(line)] = { ...prev, ...patch };
                MW.S.ui.dirty = true;
                MW.emit('overrides', { line });
              },
            });
          } else {
            await MW.setOv(line, patch, { label });
          }
        } else {
          await MW.setOv(line, patch, { label });
        }
        MW.selectLine(line, { seek: false });
        return;
      }
      // 只写 track=，绝不写 time=；同时清掉旧的零长度 time=(s,s) 定时，让主线句恢复推进
      const a = MW.lines(), at = atBefore(a, line), tokens = at ? atTokens(at.body) : [];
      let nextAt = atTrack(tokens, value).filter(tok => {
        const eq = MW.ShowSyntax?.splitEq(tok);
        if (!eq) return true;
        const k = eq[0].trim();
        if (k !== 'time' && k !== '时间') return true;
        const tup = MW.ShowSyntax?.parseTuple(eq[1]);
        return !(tup && tup.length === 2 && Number(tup[0]) === Number(tup[1]));
      });
      // 清掉 track 后若只剩 track=0 或空，直接删掉多余 <at> 行，保持剧本干净
      const nonTrack = nextAt.filter(tok => {
        const eq = MW.ShowSyntax?.splitEq(tok);
        return !(eq && (eq[0].trim() === 'track' || eq[0].trim() === '轨道'));
      });
      if (!nonTrack.length && (!value || value === 0)) nextAt = [];
      const atIdx = at ? at.idx : line - 1, atLineNo = atIdx + 1;
      let index = line, delta = 0, removedLine = 0;
      await MW.mutateScript(arr => {
        if (nextAt.length) {
          const text = '<at>:' + nextAt.join(',');
          if (at) arr[atIdx] = text;
          else { arr.splice(atIdx, 0, text); delta = 1; index++; }
        } else if (at) {
          arr.splice(atIdx, 1); delta = -1; removedLine = atLineNo; index--;
        }
        MW.S.selection.line = index;
      }, label, {
        relocate: n => {
          if (delta === 1) return n >= atLineNo ? n + 1 : n;
          if (delta === -1) return n === removedLine ? 0 : n > removedLine ? n - 1 : n;
          return n;
        },
      });
      MW.selectLine(index, { seek: false });
    }

    function setLineTrack(line, track) {
      if (track > TRACK_LIMIT || TrackState.isLocked(track)) return MW.toast('目标轨道无法编辑', 'warn');
      return timing(line, 'track', track || null, '修改轨道');
    }
    function trimLine(line, frames) { return timing(line, 'hold', clamp(Math.round(frames), 1, 2160000), '裁剪片段'); }

    async function trimClipLeft(line, startFrame, frames) {
      const st = MW.stmtOfLine(line);
      if (!st || TrackState.isLocked(st.track)) return;
      const wantStart = Math.max(0, Math.round(startFrame));
      const wantFrames = clamp(Math.round(frames), 1, 2160000);
      if (wantStart + wantFrames > 2160000) return MW.toast('裁切超出时间轴上限', 'warn');
      const raw0 = MW.getLine(line) || '';
      const info = showAction(raw0), def = info ? MW.ShowSyntax?.find(info.id) : null;
      const timedShow = !!(info && def && def.timing === 'timed');
      const ovNow = MW.getOv(line);
      if (timedShow) {
        const cur = showTime(raw0) || { start: 0, dur: wantFrames };
        const newRaw = setShowTime(raw0, cur.start, wantFrames);
        if (newRaw && newRaw !== raw0) {
          await MW.mutateScript(arr => { arr[line - 1] = newRaw; }, '左裁片段', {
            forceMove: true, relocate: n => n, select: line,
            afterApply: () => {
              const prev = MW.getOv(line);
              const next = { ...prev, duration: wantFrames };
              if (ovNow.editStart == null) delete next.editStart;
              MW.S.doc.overrides.lines[String(line)] = next;
              MW.S.ui.dirty = true;
              MW.emit('overrides', { line });
            },
          });
          MW.selectLine(line, { seek: false });
          MW.seekFrame(wantStart, { select: false });
          render();
          return;
        }
      }
      const patch = { duration: wantFrames };
      if (wantStart !== st.start || ovNow.editStart != null) patch.editStart = wantStart;
      await MW.setOv(line, patch, { label: '左裁片段' });
      MW.selectLine(line, { seek: false });
      MW.seekFrame(wantStart, { select: false });
      render();
    }

    /** 清理某行上方 <at> 的时间参数（time/duration/hold）：返回 Map<原1-based行号, 新字符串|null删除>。 */
    function atCleanupReplacements(lines, line1) {
      const rep = new Map();
      const at = atBefore(lines, line1);
      if (!at) return rep;
      const toks = atTokens(at.body).filter(tk => {
        const eq = MW.ShowSyntax?.splitEq(tk);
        const k = eq ? eq[0].trim() : '';
        return !(k === 'time' || k === '时间' || k === 'duration' || k === '时长' || k === 'hold' || k === '持续帧数');
      });
      rep.set(at.idx + 1, toks.length ? '<at>:' + toks.join(',') : null);
      return rep;
    }

    /** 用「逐行映射表」提交一次剧本事务，relocate 严格按映射表查询，绝不靠下标心算。 */
    async function commitWithMap(nextLines, oldToNew, label, selectNewLine, afterFn) {
      await MW.mutateScript(() => nextLines.slice(), label, {
        forceMove: true,
        relocate: (n) => {
          if (oldToNew.has(n)) return oldToNew.get(n);
          for (let k = n - 1; k >= 1; k--) if (oldToNew.has(k)) return oldToNew.get(k);
          return nextLines.length;
        },
        select: Math.max(1, Math.min(nextLines.length, selectNewLine || 1)),
        afterApply: afterFn,
      });
    }

    /** 自由摆放移动（只改 overrides.editStart，不插 <at>、不改其它句排程；顺手清掉上方残留的 <at> time 定时）。 */
    async function moveLineStart(line, delta) {
      const st = MW.stmtOfLine(line);
      if (!st || TrackState.isLocked(st.track)) return;
      const want = Math.max(0, Math.round(st.start + delta));
      const block = st.block == null ? null : (MW.S.tl.blocks || [])[st.block];
      if (block) {
        await MW.setOv(line, { editStart: want }, { label: '移动段内片段' });
        MW.seekFrame(want, { select: false });
        return;
      }
      const orig = MW.lines();
      const rep = atCleanupReplacements(orig, line);
      if (!rep.size) {
        await MW.setOv(line, { editStart: want }, { label: '移动已定位片段' });
        MW.seekFrame(want, { select: false });
        MW.toast(`片段移到 ${(want / (MW.S.tl.fps || 30)).toFixed(2)} 秒（只移动本句）`, 'ok', 1500);
        return;
      }
      const out = [], oldToNew = new Map();
      for (let i = 0; i < orig.length; i++) {
        const ol = i + 1;
        const v = rep.has(ol) ? rep.get(ol) : orig[i];
        if (v !== null && v !== undefined) {
          out.push(v);
          oldToNew.set(ol, out.length);
        }
      }
      const targetNew = oldToNew.get(line) || line;
      await commitWithMap(out, oldToNew, '移动已定位片段', targetNew, () => {
        const key = String(targetNew);
        const prev = MW.S.doc.overrides?.lines?.[key] || {};
        const next = { ...prev, editStart: want };
        if (prev.voiceClip) next.voiceClip = { ...prev.voiceClip, start: Math.max(0, prev.voiceClip.start + (want - st.start)) };
        const ovs = MW.S.doc.overrides = MW.S.doc.overrides || { lines: {} };
        ovs.lines = ovs.lines || {};
        ovs.lines[key] = next;
        MW.S.ui.dirty = true;
        MW.emit('overrides', { line: targetNew });
      });
      MW.selectLine(targetNew, { seek: false });
      MW.seekFrame(want, { select: false });
    }
    /** 顺序顺延 / 收拢移动（纯覆盖层实现，零 RGL 插行、行号恒定不变！）：
     * 以「拖动开始时的快照 session」为基准（若外部未传 session 则取当前状态建一次性快照），
     * 按净位移 delta 计算本句新起点与受影响的后句顺延位置，全部写入 overrides.lines[line].editStart：
     *   - 本句 → start0 + delta（不小于 0）；
     *   - 后句（同主线 track 0 且无块）若起点早于前一句末尾，依次顺延到 prevEnd；
     *   - 往回拖收拢时，只回缩「在本次会话中被顺延推开的后句」，且不会把它们推回比原始自然间距更早的位置。
     * 每次从基准快照重算，来回拖动 N 次也不会累积误差或漂移。 */
    function buildFlowSession(line) {
      const allLines = MW.lines();
      const rows = [];
      for (let n = 1; n <= allLines.length; n++) {
        const st = MW.stmtOfLine(n);
        if (!st) continue;
        rows.push({
          line: n,
          start: st.start,
          frames: st.frames || 0,
          track: st.track || 0,
          advances: !!st.advances,
          block: st.block,
          fixed: !!st.fixed,
          editStart: MW.getOv(n).editStart ?? null,
          raw: allLines[n - 1] || '',
        });
      }
      return { line, rows };
    }

    function computeFlowTargets(session, delta) {
      const d = Math.round(delta);
      const rows = session.rows;
      const idx = rows.findIndex(r => r.line === session.line);
      const out = new Map(); // line → 新 editStart（null 表示删除 editStart 恢复自然排程）
      if (idx < 0) return out;
      const targetRow = rows[idx];
      // 非主线推进句：仅改本句 editStart
      if (!targetRow.advances || targetRow.block != null || targetRow.track !== 0) {
        const ns = Math.max(0, targetRow.start + d);
        out.set(targetRow.line, ns === targetRow.start && targetRow.editStart == null ? null : ns);
        return out;
      }
      const ns = Math.max(0, targetRow.start + d);
      out.set(targetRow.line, ns === targetRow.start && targetRow.editStart == null ? null : ns);
      // 向后推演后续主线推进句：凡是因前面句子占位重叠而受影响的后句依次顺延；收拢时允许向自然基准回收
      let prevEnd = ns + targetRow.frames;
      for (let i = idx + 1; i < rows.length; i++) {
        const r = rows[i];
        if (r.block != null || r.track !== 0) continue; // 并行轨/段内句不受主线顺延影响
        const naturalStart = r.start; // 当前 session 基准（含原本已有的 editStart 效果位置）
        if (!r.advances || r.frames <= 0) continue; // 非推进指令不占时间槽，不推开
        if (naturalStart >= prevEnd) {
          // 后面这句已自然落在前句末尾之后：恢复会话初始 editStart；后续行也继续扫描，确保此前被推开的残留值全部清干净
          out.set(r.line, r.editStart ?? null);
          prevEnd = Math.max(prevEnd, naturalStart + r.frames);
          continue;
        }
        const pushedStart = prevEnd;
        out.set(r.line, pushedStart === naturalStart && r.editStart == null ? null : pushedStart);
        prevEnd = pushedStart + r.frames;
      }
      return out;
    }

    function applyFlowTargetsToDoc(targets, label) {
      const ovs = MW.S.doc.overrides = MW.S.doc.overrides || { lines: {} };
      ovs.lines = ovs.lines || {};
      const touched = [];
      for (const [ln, val] of targets) {
        const prev = ovs.lines[String(ln)] || {};
        const next = { ...prev };
        if (val == null) delete next.editStart;
        else next.editStart = val;
        if (Object.keys(next).length === 0) delete ovs.lines[String(ln)];
        else ovs.lines[String(ln)] = next;
        touched.push(ln);
      }
      MW.S.ui.dirty = true;
      MW.emit('overrides', { line: sessionAnchorLine(targets) });
      return touched;
    }
    function sessionAnchorLine(targets) { return targets.keys().next().value || MW.S.selection.line || 1; }

    let lastFlowSession = null;
    /** 开始一次拖拽会话时缓存快照（可选调用；未调用时 flowMoveLineStart 每次以当前状态自建快照） */
    function beginFlowSession(line) {
      lastFlowSession = buildFlowSession(line);
      return lastFlowSession;
    }
    function endFlowSession() { lastFlowSession = null; }

    async function flowMoveLineStart(line, delta, session) {
      const st = MW.stmtOfLine(line);
      if (!st || TrackState.isLocked(st.track)) return;
      const sess = session || lastFlowSession || buildFlowSession(line);
      if (!session && !lastFlowSession) {
        // 非会话式调用（脚本 API）：基于当前位置直接构建本次会话，避免历史拖拽污染基准
      }
      const targets = computeFlowTargets(sess, delta);
      // 用一次 mutateScript（fn 返回原数组 = 不改 RGL 文本）统一 pushUndo + 原子提交 overrides + compileNow
      const snapCopy = new Map(targets);
      await MW.mutateScript(arr => arr, '顺延移动片段', {
        forceMove: true, relocate: n => n, select: line,
        afterApply: () => { applyFlowTargetsToDoc(snapCopy, '顺延移动片段'); },
      });
      const appliedStart = MW.stmtOfLine(line)?.start ?? Math.max(0, st.start + Math.round(delta));
      MW.seekFrame(appliedStart, { select: false });
      const fps = MW.S.tl.fps || 30;
      MW.toast(`顺延 ${delta >= 0 ? "+" : ""}${Math.round(delta)}f（后句自动跟随）`, 'ok', 1400);
    }

    return { timing, setLineTrack, trimLine, trimClipLeft, moveLineStart, flowMoveLineStart, beginFlowSession, endFlowSession, buildFlowSession, computeFlowTargets, independentClip, independentSpan, editIndependent };
  }

  MW.Features.Timeline.createClipWriteback = createClipWriteback;
})();
