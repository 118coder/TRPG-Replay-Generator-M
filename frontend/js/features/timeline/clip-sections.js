/* Layer: features/timeline
 * 一条剧本语句是大节。小节必须有可还原的媒体身份，不能靠行号猜测删除目标。
 * Exposes: MW.Features.Timeline.createClipSections(ctx)
 */
(function () {
  'use strict';
  const MW = window.MW;
  MW.Features.Timeline.createClipSections = function (ctx) {
    const { TrackState, soundBoxes, removeSoundBox, appendSoundBox, updateSoundBoxDelay,
      cleanSoundName, dialogSegmentAtFrame, independentClip, editIndependent, getSelectedClip,
      setSelectedClip, findSelectedClipEl, setClipboard, render, clamp, xToFrame } = ctx;
    const warn = msg => MW.toast(msg, 'warn');
    const whole = s => !!s && (s.lane === 'main' || (/^trk:\d+$/.test(s.lane) && s.cue == null));
    const sound = s => s?.lane === 'voice' || s?.lane === 'sfx';
    const labels = { voice: '配音', sfx: '音效', bg: '图片', music: '音乐', 'persistent-image': '常驻图片',
      event: '演出', adjust: '调整', replay: '检定', video: '视频', dialog: '对白' };
    const label = s => whole(s) ? '大节 · 整段' : '小节 · ' + (labels[s.lane] ||
      (s.lane.startsWith('layer:Bb') ? '气泡' : s.lane.startsWith('layer:Am') ? '立绘' : '素材'));
    const locked = n => TrackState.isLocked(MW.stmtOfLine(n)?.track || 0);
    function identify(el) {
      const d = el.dataset, line = Number(d.line), lane = el.closest('.tl-lane')?.dataset.lane || '';
      const raw = MW.getLine(line), cue = d.cue ?? null;
      const s = { line, lane, cue, raw, track: Number(d.track || 0) };
      if (whole(s)) return s;
      const start = Number(d.start ?? xToFrame(parseFloat(el.style.left) || 0));
      const event=cue==null?null:MW.S.tl.cues?.[cue];
      s.start = event?.start??start;
      s.frames = event?.frames || +d.frames || Math.max(1, xToFrame(parseFloat(el.style.width) || 0));
      if (sound(s)) {
        const boxes = soundBoxes(raw);
        s.generated = el.hasAttribute('data-generated');
        // 数据来自内核的真实语音轨，不用文件扩展名猜。保留整块原文用于写入前二次核验。
        if (lane === 'sfx') {
          s.token = d.sfx == null ? -1 : Number(d.sfx);
          if (boxes[s.token]?.nameRaw !== d.sfxName) s.token = -1;
        } else if (!s.generated) {
          const name = cleanSoundName(d.voiceName);
          s.token = !d.voice ? boxes.findIndex(b => b.name.startsWith('*')) :
            boxes.findIndex(b => b.name === name && b.star);
          if (s.token < 0 && d.voice) s.token = boxes.findIndex(b => b.name === name);
        }
        s.box = boxes[s.token];
      }
      return s;
    }
    function valid(s) {
      if (!s || !s.line || (s.raw != null && s.raw !== MW.getLine(s.line))) return false;
      if (whole(s)) return s === getSelectedClip() && !!findSelectedClipEl();
      const el = findSelectedClipEl();
      if (!el || s !== getSelectedClip()) return false;
      const current = identify(el);
      return current.line === s.line && current.lane === s.lane && current.token === s.token &&
        current.box?.full === s.box?.full && current.cue === s.cue && current.generated === s.generated;
    }
    function editable(s) {
      if (!valid(s)) { warn('片段已变化，请重新选中'); return false; }
      if (locked(s.line) || TrackState.isLocked(s.track || 0)) { warn('轨道已锁定，请先解锁'); return false; }
      return true;
    }
    // 只有独占一行的指令能按行操作。对白挂载的淡入、同源多个效果等绝不走删行兜底。
    function standalone(s) {
      if (!s || s.cue == null) return false;
      const c = MW.S.tl?.cues?.[s.cue];
      return c?.line === s.line && c.id !== 'line.fade' &&
        (!MW.stmtOfLine(s.line)?.advances || ['image','audio','video'].includes(c.kind)) && /^\s*<[^>]+>/.test(MW.getLine(s.line)) &&
        MW.S.tl.cues.filter(x => x.line === s.line).length === 1;
    }
    const lineEdit = s => whole(s) || standalone(s);
    function clear() { setSelectedClip(null); ctx.mark(); }
    function parent(s) {
      const st = MW.stmtOfLine(s.line);
      if (!st?.frames) return warn('这项没有独立的剧本大节');
      ctx.armTimeline();
      const lane = st.track ? 'trk:' + st.track : 'main';
      setSelectedClip({line:s.line, lane, cue:null, raw:MW.getLine(s.line)});
      MW.selectLine(s.line, {seek:false});
      ctx.mark();
    }
    function writeAudio(line, next, title, patch = {}) {
      const duration = MW.stmtOfLine(line)?.frames;
      // 删除 *秒数 不能连带收短这句。文本、剪辑点和时长放入同一条撤销记录。
      return MW.mutateScript(a => { a[line - 1] = next; }, title, {
        select: line, edits: [{op:'replace',from:line-1,to:line-1,lines:[next]}],
        afterApply: () => {
          if (!Object.keys(patch).length) return;
          const ov = MW.ensureOv(line);
          if (duration && !ov.duration && patch.voiceClip !== undefined) ov.duration = duration;
          for (const [k,v] of Object.entries(patch)) { if (v == null) delete ov[k]; else ov[k] = v; }
        },
      });
    }
    async function ripple(s=getSelectedClip()) {
      if(!whole(s))return warn('波纹删除请先选主轨大节；小节按 Delete 单独删除');
      if(!editable(s))return;
      const line=s.line, doc=MW.S.doc, selected=MW.stmtOfLine(line), rows=MW.S.tl.stmts;
      const next=rows.find(x=>x.line>line && x.frames && x.advances);
      const tracks=TrackState.read();
      const voices=Object.entries(doc.overrides?.lines||{}).filter(([,v])=>v.voiceClip)
        .map(([n,v])=>({line:+n,start:v.voiceClip.start}));
      let plan;
      try {
        plan=MW.Rules.call('cut.ripple',{selected,frame:MW.S.time,voices,markers:doc.overrides?.markers||[],
          locked:rows.some(x=>x.frames&&x.line>=line&&tracks[x.track]?.lock),
          pinned:!!next?.fixed || !!next && next.start!==selected.end});
      }catch(e){return warn(e.message);}
      const at=ctx.atBefore(MW.lines(),line), remove=new Set([line]);
      if(at)remove.add(at.idx+1);
      const relocate=n=>remove.has(n)?0:n-Number(n>line)-Number(!!at&&n>at.idx+1);
      clear();ctx.armTimeline();
      await MW.mutateScript(arr=>arr.filter((_,i)=>!remove.has(i+1)),'波纹删除大节',{
        select:Math.max(1,line-remove.size+1),edits:[...remove].sort((a,b)=>b-a).map(n=>({op:'delete',from:n-1,to:n-1})),
        afterApply:()=>{
          const ov=doc.overrides ||= {lines:{}};
          ov.markers=plan.markers;
          for(const v of plan.voices){const c=ov.lines?.[relocate(v.line)]?.voiceClip;if(c)c.start=v.start;}
          MW.emit('markers',{count:plan.markers.length});
        },
      });
      MW.seekFrame(plan.frame,{select:false});render();
      MW.toast('已收拢 '+plan.removed+' 帧 · Ctrl+Z 可撤销','ok');
    }
    async function remove(s = getSelectedClip()) {
      if (!s) return warn('请先点选要删除的片段');
      if (!editable(s)) return;
      const {line, lane} = s;
      const raw = MW.getLine(line), el = findSelectedClipEl();
      if (!raw.trim() || raw.trim().startsWith('#')) return warn('这里没有可删除的片段');
      let run;
      if (sound(s)) {
        const patch = lane === 'voice' ? {voiceClip:null, voiceMontage:null, suppressVoiceFallback:true} : {};
        if (s.generated) {
          if (MW.S.tl.audio?.some(e => e.line === line && e.voice)) return warn('这一句用节奏音替换了原声，请在声音魔术师切回原声');
          run = () => MW.setOv(line, patch, {label:'移除本句节奏音'});
        } else {
          if (!s.box) return warn('找不到这条声音的原始标记，已保留整句');
          run = () => writeAudio(line, removeSoundBox(raw, s.token), '删除' + labels[lane], patch);
        }
      } else if (s.cue != null && MW.S.tl.cues[s.cue]?.id === 'line.fade') {
        run = () => MW.setLineFade(line, 0);
      } else if (lineEdit(s)) {
        run = () => MW.deleteLine(line, whole(s) ? '删除剧本大节' : '删除独立素材');
      } else {
        const c = independentClip(el);
        if (!c?.key || locked(c.line) || (el.dataset.dragLine && locked(+el.dataset.dragLine))) return warn('这项没有可单独删除的来源，已保留整段');
        const st = MW.stmtOfLine(c.line);
        if (!st || c.origin < st.start) return warn('片段位置已变化，请重选');
        const visualTrims = {...MW.getOv(c.line).visualTrims,
          [c.key]: {offset:c.origin-st.start, span:c.span, from:0, to:0}};
        run = () => MW.setOv(c.line, {visualTrims}, {label:'删除'+label(s)});
      }
      ctx.armTimeline();
      clear();
      await run();
      render();
      MW.toast((whole(s) ? '已删除整段' : '仅删除' + label(s).slice(5)) + ' · Ctrl+Z 可撤销', 'ok', 1750);
    }
    function copy(s) {
      if (!editable(s)) return false;
      if (!sound(s) || !s.box) { warn('这项不能单独复制。要复制整段，请选大节'); return false; }
      const c = independentClip(findSelectedClipEl());
      ctx.armTimeline();
      setClipboard({ media:s.lane, token:s.box, frames:s.frames, sourceIn:c?.sourceIn || 0, pending:c?.pending });
      MW.toast('已复制' + labels[s.lane] + ' · Ctrl+V 粘到播放头', 'ok', 1600);
      return true;
    }
    async function paste(data) {
      const t = Math.round(MW.S.time), seg = dialogSegmentAtFrame(t);
      const line = seg?.line, st = line && MW.stmtOfLine(line);
      if (!st || t < st.start || t >= st.start + st.frames) return warn('请把播放头放在一句台词内');
      if (locked(line)) return warn('目标轨道已锁定');
      const raw = MW.getLine(line), voice = data.media === 'voice';
      if (voice && (seg.audio?.some(e=>e.voice) || soundBoxes(raw).some(b=>b.name.startsWith('*')) || MW.Sound.tracks(seg).some(c=>c.voice))) return warn('这句已有配音，未覆盖。请先移除或另选一句');
      const next = voice ? raw.trimEnd()+data.token.full+raw.slice(raw.trimEnd().length) : appendSoundBox(raw, data.token.nameRaw, t-st.start);
      if (!next) return warn('这里不能放入声音');
      const patch = voice ? {voiceMontage:null,voiceClip:data.pending ? null : {start:t,frames:data.frames,sourceIn:data.sourceIn}, suppressVoiceFallback:null} : {};
      clear();
      await writeAudio(line, next, '粘贴'+labels[data.media], patch);
      selectSound(line, data.media, soundBoxes(next).length-1);
    }
    function selectSound(line, lane, token) {
      render();
      const el = MW.$(`#tlLanes [data-lane="${lane}"] .clip[data-line="${line}"]`+(lane==='sfx'?`[data-sfx="${token}"]`:''));
      setSelectedClip(el ? identify(el) : null);
      MW.selectLine(line,{seek:false});
      ctx.mark();
    }
    async function offset(s, delta) {
      if (!editable(s)) return;
      if (s.lane === 'sfx' && s.box) {
        const st = MW.stmtOfLine(s.line);
        const delay = clamp(s.start - st.start + delta, 0, Math.max(0, st.frames - 1));
        if (delay === s.start - st.start) return;
        await MW.replaceLine(s.line, updateSoundBoxDelay(s.raw,s.token,delay), '微调音效');
        selectSound(s.line,'sfx',s.token);
      } else {
        const c = independentClip(findSelectedClipEl());
        if (!c || c.pending) return warn('请先选一条已有的配音、音效或画面小节');
        const start = c.key ? clamp(c.start+delta, c.origin, c.origin+c.span-c.frames) : clamp(c.start+delta,0,2160000-c.frames);
        if (start === c.start) return warn(c.key ? '已经到原画面边界，先裁短再移动' : '已到边界');
        await editIndependent(c,start,c.frames);
        render();
      }
    }
    function reset(s = getSelectedClip()) {
      if (!editable(s)) return;
      if (whole(s)) return MW.resetOv(s.line);
      if (s.lane === 'voice') return resetVoice(s);
      if (s.lane === 'sfx') return offset(s, MW.stmtOfLine(s.line).start - s.start);
      const c = independentClip(findSelectedClipEl());
      if (!c?.key || locked(c.line)) return warn('没有可单独还原的裁剪');
      const trims = {...MW.getOv(c.line).visualTrims};
      if (!trims[c.key]) return warn('这个小节还没有裁剪');
      delete trims[c.key];
      return MW.setOv(c.line, {visualTrims:Object.keys(trims).length ? trims : null}, {label:'还原'+label(s)});
    }
    function resetVoice(s) {
      if (s.lane === 'voice' && editable(s) && MW.getOv(s.line).voiceClip) return MW.setOv(s.line,{voiceClip:null},{label:'配音回到原位'});
    }
    function openVoice(line) {
      MW.Features.Timeline.openVoiceStudio(line,{soundBoxes,changeSoundBox:ctx.changeSoundBox,writeAudio,locked});
    }
    return { openVoice,writeAudio,label, whole, sound, identify, lineEdit, valid, editable, clear, parent, ripple, remove, copy, paste, selectSound, offset, reset, resetVoice };
  };
})();
