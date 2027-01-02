/* Layer: feature (timeline)
 * Responsibility: Playhead edit splitting, playback tick/scroll/locate/jump, video keying/prefs helpers, and custom track drop logic.
 * Depends on: injected ctx from timeline.js controller.
 * Exposes: MW.Features.Timeline.createTimelineHelpers(ctx) -> { addEditAtPlayhead, tick, scrollToTime, locate, jump, videoKeyScriptParams, videoAssetPrefs, videoAssetPrefsAsync, dropOnCustomTrack }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Timeline = MW.Features.Timeline || {};

  function createTimelineHelpers(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, applySplitSpecs, audioTools, clamp, fmtTime, frameToX, insertDroppedScript, insertionPoint,
      render, sections, selectedTimeSpan, splitSpecForLine, splittableLinesAt, startOffsetAt, lineLabel, markersOf,
      maxMarkerFrame, refreshWindow, replayLabel, soundBoxes, soundInfo, totalFrames,
      expandedNodes,
    } = ctx;

    async function addEditAtPlayhead(forceAll = false) {
      if (!MW.S.tl) return MW.toast('时间轴还没准备好', 'warn');
      if (MW.S.playing) MW.pause();
      if (!forceAll && st.selectedClip && !sections.lineEdit(st.selectedClip)) return MW.toast('小节请拖边裁剪，切分整段请选主轨大节', 'warn');
      const cut = Math.round(MW.S.time);
      const candidates = splittableLinesAt(cut);
      if (!candidates.length) return MW.toast('播放头没有落在可裁切的片段中间', 'warn');
      let linesToSplit = candidates;
      if (!forceAll) {
        const sel = st.selectedClip ? Number(st.selectedClip.line) : 0;
        if (sel && candidates.includes(sel)) linesToSplit = [sel];
      }
      const specs = []; let locked = false;
      for (const line of linesToSplit) {
        const spec = splitSpecForLine(line, cut);
        if (!spec) continue;
        if (spec.locked) { locked = true; continue; }
        specs.push(spec);
      }
      if (!specs.length) return MW.toast(locked ? '轨道已锁定，无法裁切' : '播放头没有落在可裁切的片段中间', 'warn');
      await applySplitSpecs(specs, cut);
    }
    function tick() {
      if (!st.playheadEl) return;
      const S=MW.S,fps=S.tl?.fps||30,total=totalFrames();
      // 先读滚动窗口，再写播放头，避免写完样式立即要求浏览器重新排版。
      if(S.playing&&!st.manualPan&&S.mode==='pro')scrollToTime(false);
      const x=frameToX(S.time)+'px';if(st.playheadEl.style.left!==x)st.playheadEl.style.left=x;
      const label=(id,value)=>{const el=MW.$(id);if(el&&el.textContent!==value)el.textContent=value;};
      label('#timeCur',fmtTime(S.time,fps));label('#timeTotal',fmtTime(total,fps));label('#frameTag','帧 '+Math.round(S.time));
      const overview=MW.$('#tlOverview'),max=String(Math.max(1,total-1));
      if(overview.max!==max)overview.max=max;overview.value=S.time;
    }

    function scrollToTime(center) {
      if (!st.scrollEl) return;
      const x = frameToX(MW.S.time);
      const viewW = st.scrollEl.clientWidth;
      if (!viewW) return;
      if (center) {
        if (x < st.scrollEl.scrollLeft + 40 || x > st.scrollEl.scrollLeft + viewW - 40) st.scrollEl.scrollLeft = Math.max(0, x - viewW * .35);
      } else {
        if (x > st.scrollEl.scrollLeft + viewW - 80) st.scrollEl.scrollLeft = x - viewW * .2;
        if (x < st.scrollEl.scrollLeft) st.scrollEl.scrollLeft = Math.max(0, x - 40);
      }
    }

    /* ---------------- 交互 ---------------- */
    const reviewTools=MW.Features.Timeline.reviewTools({locate,render,sections,lanes:()=>st.lanesEl,lineLabel,soundBoxes,audioTools});
    const review=MW.Features.Timeline.createReviewRange({frameToX,locate,extraMenu:reviewTools.menu,getSpan(){
      if(!sections.valid(st.selectedClip))return null;
      if(!sections.whole(st.selectedClip))return selectedTimeSpan();
      const stmt=MW.stmtOfLine(st.selectedClip.line);
      return stmt?.frames>0 ? {start:stmt.start,end:stmt.start+stmt.frames} : null;
    }});
    function locate(frame,select=true){
      MW.pause();MW.seekFrame(clamp(Math.round(frame),0,Math.max(0,totalFrames()-1)),{select});
      st.scrollEl.scrollLeft=Math.max(0,frameToX(MW.S.time)-st.scrollEl.clientWidth*.38);st.refreshTicks?.();refreshWindow();
    }
    function jump(q,reverse=false){
      const tl=MW.S.tl;if(!tl||!q)return;
      const relative=/^([+-](?:\d+(?:\.\d+)?|\.\d+))\s*([fs])$/i.exec(q);
      if(relative){
        const frames=relative[2].toLowerCase()==='f',value=Number(relative[1]);
        if(!Number.isFinite(value)||(frames&&!Number.isInteger(value)))return MW.toast('帧偏移须为整数，秒数可带小数','warn');
        return locate(Math.round(MW.S.time)+Math.round(value*(frames?1:tl.fps)));
      }
      if(/^#\d+$/.test(q)){
        const n=+q.slice(1),st=MW.stmtOfLine(n);if(!st)return MW.toast('行号超出剧本','warn');
        locate(st.start);MW.selectLine(n,{seek:false});return;
      }
      if(/^\d+f$/i.test(q))return locate(+q.slice(0,-1));
      if(/^\d+(?::\d{1,2}){0,3}(?:\.\d+)?$/.test(q)){
        const a=q.split(':').map(Number),frames=a.length===4?a.pop():0;
        if(frames>=tl.fps||a.slice(1).some(v=>v>=60))return MW.toast('请检查分、秒和帧号','warn');
        return locate(a.reduce((n,x)=>60*n+x,0)*tl.fps+frames);
      }
      const term=q.toLowerCase(),matches=[],seen=new Set();
      for(const c of tl.cues)if(c.id?.startsWith('global.')&&(c.params.text||c.params.src||'').toLowerCase().includes(term))matches.push(c);
      for(const c of tl.sequences||[])for(const [name,,t] of c.markers)if(name.toLowerCase().includes(term))matches.push({start:c.start+t,line:c.firstLine});
      for(const m of markersOf()){
        const f=clamp(m.frame,0,maxMarkerFrame());
        if(m.name.toLowerCase().includes(term)||fmtTime(f,tl.fps).toLowerCase().includes(term)){
          const seg=MW.segAt?MW.segAt(f):null;
          matches.push({start:f,line:seg?seg.line:0,marker:m});
        }
      }
      for(const s of tl.segments){
        if(!s.frames||seen.has(s.line))continue;
        seen.add(s.line);
        const names=s.dialogue?.speakers?.map(p=>p.name).join(' ');
        const place=s.scene.bubbles.filter(b=>b.persistent).map(b=>b.text).join(' ');
        const label=[s.label,s.dialogue?.text,names,place,replayLabel(s.scene),soundInfo(s).pending?'待配音':''].join(' ');
        if(label.toLowerCase().includes(term))matches.push(s);
      }
      matches.sort((a,b)=>a.start-b.start);
      if(!matches.length)return MW.toast('没有找到这段文字','warn');
      const last=st.previousHit;
      const again=last?.tl===tl && last.term===term && last.frame===MW.S.time && last.line===MW.S.selection.line && matches.length===last.count;
      const index=again?(last.index+(reverse?-1:1)+matches.length)%matches.length:
        (reverse?matches.findLastIndex(s=>s.start<MW.S.time):matches.findIndex(s=>s.start>MW.S.time));
      const hit=matches[index<0?(reverse?matches.length-1:0):index];
      locate(hit.start);
      if(hit.line)MW.selectLine(hit.line,{seek:false});
      st.previousHit={tl,term,index:matches.indexOf(hit),frame:MW.S.time,line:MW.S.selection.line,count:matches.length};
      if(hit.marker)return MW.toast(`已跳到标记「${hit.marker.name}」· ${fmtTime(hit.start,tl.fps)}`,'ok',1400);
      MW.toast(`第 ${matches.indexOf(hit)+1} / ${matches.length} 处 · 行 ${hit.line}`,'ok',1200);
    }
    function videoKeyScriptParams(sk) {
      if (!sk || !sk.key || sk.key === 'none') return {};
      return {
        key: sk.key,
        keycolor: sk.keycolor || '#00b140',
        tolerance: String(sk.tolerance ?? 35),
        softness: String(sk.softness ?? 12),
        spill: String(sk.spill ?? 40),
        edge: String(sk.edge ?? 0),
        feather: String(sk.feather ?? 0),
      };
    }
    /** 从视频素材的保存设置里取静音/循环（找不到就按默认：换行循环=从头循环，静音）。 */
    function videoAssetPrefs(path, name) {
      let list = (MW.VideoLibrary?.videos?.() || []);
      const hit = list.find(v => v.path === path) || list.find(v => v.name === String(name || '').split(/[\/]/).pop());
      const sk = hit?.superkey || {};
      const loop = sk.loop === 'pingpong' || sk.loop === '2' ? '2' : sk.loop === 'none' || sk.loop === '0' ? '0' : (hit && hit.loop === 'none' ? '0' : '1');
      const mute = !!(hit && (hit.mute || sk.mute));
      return { mute, loop, volume: '0', keyParams: videoKeyScriptParams(sk) };
    }
    async function videoAssetPrefsAsync(path, name) {
      let list = (MW.VideoLibrary?.videos?.() || []);
      let hit = list.find(v => v.path === path) || list.find(v => v.name === String(name || '').split(/[\/]/).pop());
      if (!hit) {
        try { const r = await MW.api.perfVideos(); list = r.videos || []; hit = list.find(v => v.path === path) || list.find(v => v.name === String(name || '').split(/[\/]/).pop()); } catch (_) {}
      }
      const sk = hit?.superkey || {};
      const loopRaw = sk.loop !== undefined ? sk.loop : hit?.loop;
      const loop = loopRaw === 'pingpong' || loopRaw === '2' ? '2' : loopRaw === 'none' || loopRaw === '0' ? '0' : loopRaw === 'loop' || loopRaw === '1' ? '1' : '1';
      const mute = !!((hit && (hit.mute || sk.mute)) || sk.mute);
      return { mute, loop, keyParams: videoKeyScriptParams(sk) };
    }

    /** 把素材箱里的图片 / 视频 / 音频放到自定义轨道上。 */
    async function dropOnCustomTrack(pick, frame, trackN, plan) {
      const LD = MW.LibraryDrop, fps = (MW.S.tl && MW.S.tl.fps) || 30;
      const kind = pick && pick.kind;
      if (!['video', 'bg', 'cast', 'bgm', 'sfx'].includes(kind)) { MW.toast('自定义轨道支持放入图片、视频、音频', 'warn'); return false; }
      const { beforeLine, stmts } = insertionPoint(frame);
      const off = startOffsetAt(beforeLine, frame, stmts).offset;
      const hold = Math.max(1, Math.round(LD.defaultDurationFrames(fps)));
      try {
        let made;
        if (kind === 'video') {
          const asset = await videoAssetPrefsAsync(pick.path, pick.name);
          const params = { src: pick.path, in: '0', rate: '1', dur: String(hold), loop: asset.loop, volume: '0' };
          if (asset.mute) params.mute = '1';
          Object.assign(params, asset.keyParams || {});
          made = await MW.api.perfRender('video.bg', params);
        } else if (kind === 'bg' || kind === 'cast') {
          const variant = kind === 'cast' && pick.subtype && pick.subtype !== 'default'
            ? MW.S.doc.portraits?.[pick.name]?.[pick.subtype] : '';
          const nm = String((kind === 'cast' ? variant || pick.animation : pick.name) || '').trim();
          if (!nm || /^(?:black|white|empty|none|transparent)$/i.test(nm)) { MW.toast('请选择一张图片素材', 'warn'); return false; }
          made = await MW.api.perfRender('layer.image', { src: nm, dur: String(hold), x: '960', y: '540', scale: '1', alpha: '100' });
        } else {
          made = await MW.api.perfRender('layer.audio', { src: pick.name, dur: String(hold), volume: '100', loop: '0' });
        }
        if (!made || !made.line) throw new Error('没有生成素材行');
        const atLine = `<at>:time=(${off},${off + hold}),track=${trackN}`;
        await insertDroppedScript([atLine, made.line], beforeLine, { plan, label: '拖入' + (LD.assetLabel ? LD.assetLabel(pick) : '素材'), duration: hold });
        expandedNodes.set('root', true);
        MW.seekFrame(frame, { select: false });
        MW.toast(`已放到自定义轨道 · ${(hold / fps).toFixed(1)} 秒`, 'ok');
        return true;
      } catch (e) {
        MW.toast(e.message || '放到自定义轨道失败', 'warn');
        return false;
      }
    }


    return { addEditAtPlayhead, tick, scrollToTime, locate, jump, videoKeyScriptParams, videoAssetPrefs, videoAssetPrefsAsync, dropOnCustomTrack, reviewTools, review };
  }

  MW.Features.Timeline.createTimelineHelpers = createTimelineHelpers;
})();
