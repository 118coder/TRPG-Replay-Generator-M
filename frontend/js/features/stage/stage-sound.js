/* Layer: feature (stage)
 * Responsibility: Stage audio engine: BGM crossfade plan, synth fallback, SFX/voice playback, custom-track audio cues, recording stream routing, and TTS / SoundMagic coordination.
 * Depends on: injected ctx { MW, clamp, StageDomain }; MW.Features.Stage.{createSoundTts, createSoundMagic}.
 * Exposes: MW.Features.Stage.createStageSound(ctx) -> Sound API.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStageSound(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const clamp = ctx.clamp || MW.Shared.clamp;
    const StageDomain = ctx.StageDomain || MW.StageDomain;

    let ac = null, master = null, bgmNodes = [], currentBgm = null, currentUrl = '';
    // bgmAudio 常驻复用（同一 URL 不重新 new Audio，避免每次预览重新加载/解码）；bgmSrc 记录它对应的地址。
    let bgmAudio = null, bgmSrc = '';
    // 全局 BGM 计划：同一时间轴可同时有旧曲淡出、新曲淡入两个 <audio> 交叉淡化。
    const bgmVoices = new Map(); // track -> { audio, url, name, track, lastFrame }
    let bgmPlanTl = null, bgmPlanData = null, bgmSynthName = '', bgmSynthGain = null;
    let voices = [];
    let current = null, delayed = [], lastFrame = -1, playbackRate = 1;
    const playingRate = () => clamp(Number(MW.S.speed) || 1, 0.25, 4);
    const cleanName = (name) => String(name ?? '').trim().replace(/^(['"])(.*)\1$/, '$2').trim();
    const silent = (name) => /^(?:NA|none|stop|\*)?$/i.test(cleanName(name));
    // 录制用：把 master 同时接到一个 MediaStreamDestination，导出视频可带声音
    let recordDest = null;
    const elementSources = new WeakMap();

    function assetURLFor(name) {
      if (silent(name)) return '';
      // 回声的配音通常是带引号的 '@/voice/xxx.wav'，引号不是文件名。
      const raw = cleanName(name).replace(/^\{@?(?:voice|audio):/i, '').replace(/\}$/, '');
      const map = MW.S.summary?.mediaAssets || {};
      const key = raw.replace(/^@?(voice|audio|sfx|music)\//i, '');
      for (const k of [raw, key]) if (Object.hasOwn(map, k) && map[k]) return MW.assetURL(cleanName(map[k]));
      if (/^(?:bgm|sfx|tone):/i.test(raw)) return MW.assetURL(raw);
      if (MW.isFilePath(raw) || /\.(mp3|wav|ogg|m4a|flac|aac|opus|wma|aiff|aif|m4b)$/i.test(raw)) return MW.assetURL(raw);
      return '';
    }
    function ensure() {
      if (ac) return ac;
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return null;
      ac = new AC();
      master = ac.createGain();
      master.gain.value = MW.S.volume * 0.55;
      master.connect(ac.destination);
      try {
        recordDest = ac.createMediaStreamDestination();
        master.connect(recordDest);
      } catch (e) { recordDest = null; }
      return ac;
    }
    // 把 <audio> 元素接入 Web Audio 图，使其声音进入录制流（同一元素只接一次）
    function routeElement(audio) {
      if (!audio || !ac || !master) return;
      try {
        let src = elementSources.get(audio);
        if (!src) {
          src = ac.createMediaElementSource(audio);
          elementSources.set(audio, src);
          src.connect(master);
        }
      } catch (e) { /* 已连接或不支持时忽略 */ }
    }
    function audioStream() {
      ensure();
      return recordDest ? recordDest.stream : null;
    }
    function unlock() { const a = ensure(); if (a && a.state === 'suspended') a.resume(); }
    function bgmPlanFor(tl) {
      if (bgmPlanTl !== tl) {
        bgmPlanTl = tl;
        bgmPlanData = StageDomain.bgmPlan
          ? StageDomain.bgmPlan(tl?.cues, StageDomain.bgmRunsFromTimeline(tl))
          : { cues: [], tracks: [] };
      }
      return bgmPlanData;
    }
    const elementVolume = (audio, gain) => clamp(elementSources.has(audio) ? gain : (MW.S.volume || 0) * gain, 0, 1);
    function updateBgmVolume(frame = MW.S.time) {
      for (const v of bgmVoices.values()) {
        const mediaGain = MW.mediaVolumeGain ? MW.mediaVolumeGain(v.name) : 1;
        v.audio.volume = elementVolume(v.audio, 0.9 * mediaGain * StageDomain.bgmTrackGain(v.track, frame));
      }
    }
    function setVolume(v) {
      if (master) master.gain.value = v * 0.55;
      updateBgmVolume(MW.S.time);
    }
    function seekBgm(audio, seconds) {
      // 元数据未到时先记下默认起始位置，加载完再按真实时长取模；连续的定位只让最后一次生效。
      const token = audio.__bgmSeek = (audio.__bgmSeek || 0) + 1;
      const apply = () => {
        if (audio.__bgmSeek !== token) return;
        const d = audio.duration;
        const at = Number.isFinite(d) && d > 0 ? seconds % d : seconds;
        if (!Number.isFinite(at) || at < 0) return;
        if (Math.abs((Number(audio.currentTime) || 0) - at) > 0.001) { try { audio.currentTime = at; } catch (e) {} }
      };
      apply();
      if (!(audio.readyState >= 1 && Number.isFinite(audio.duration))) audio.addEventListener('loadedmetadata', apply, { once: true });
    }
    function stopSynth() {
      bgmNodes.forEach((n) => { try { n.stop ? n.stop() : n.disconnect(); } catch (e) {} });
      bgmNodes = []; bgmSynthName = ''; bgmSynthGain = null;
    }
    function stopBgm() {
      for (const v of bgmVoices.values()) { try { v.audio.pause(); } catch (e) {} }
      bgmVoices.clear();
      if (bgmAudio) { try { bgmAudio.pause(); } catch (e) {} }
      stopSynth(); currentBgm = null; currentUrl = '';
    }
    function releaseBgm() {
      stopBgm();
      if (bgmAudio) { try { bgmAudio.pause(); bgmAudio.removeAttribute('src'); bgmAudio.load(); } catch (e) {} }
      bgmAudio = null; bgmSrc = '';
    }
    function disposeAudio(audio) {
      if (!audio) return;
      try { audio.pause(); audio.removeAttribute('src'); audio.load(); } catch (e) {}
    }
    function ensureSynth(name, track, frame) {
      if (bgmNodes.length && bgmSynthName === name) {
        const mediaGain = MW.mediaVolumeGain ? MW.mediaVolumeGain(name) : 1;
        if (bgmSynthGain) bgmSynthGain.gain.value = clamp(0.11 * mediaGain * StageDomain.bgmTrackGain(track, frame), 0, 1);
        return;
      }
      stopSynth();
      if (MW.echoCast()) return; // 真实工程未找到音乐时不凭空添加嗡鸣。
      const a = ensure(); if (!a) return;
      const roots = { '音乐_雪夜': 146.83, '音乐_弦乐': 110.0, 'bgm:snow': 146.83, 'bgm:tension': 110.0 };
      const root = roots[name] || 130.81;
      const filter = a.createBiquadFilter(); filter.type = 'lowpass'; filter.frequency.value = 520; filter.Q.value = 0.7;
      const g = a.createGain(); g.gain.value = 0;
      filter.connect(g); g.connect(master);
      [1, 1.5, 2.01].forEach((m, i) => {
        const o = a.createOscillator(); o.type = i === 0 ? 'sawtooth' : 'triangle'; o.frequency.value = root * m; o.detune.value = i * 4 - 4;
        const lfo = a.createOscillator(); lfo.frequency.value = 0.06 + i * 0.03;
        const lg = a.createGain(); lg.gain.value = 2.2; lfo.connect(lg); lg.connect(o.detune); lfo.start();
        o.connect(filter); o.start(); bgmNodes.push(o, lfo);
      });
      bgmNodes.push(g); bgmSynthName = name; bgmSynthGain = g;
      const mediaGain = MW.mediaVolumeGain ? MW.mediaVolumeGain(name) : 1;
      g.gain.value = clamp(0.11 * mediaGain * StageDomain.bgmTrackGain(track, frame), 0, 1);
    }
    // 按全局 BGM 计划同步所有正在发声的音乐层：旧曲尾巴、新曲淡入同时存在，每层独立音量。
    function syncBgmLayers(frame = MW.S.time, forceSeek = false) {
      const tl = MW.S.tl;
      if (!tl) return;
      const plan = bgmPlanFor(tl);
      const fps = Number(tl.fps) || 30, speed = playingRate(), now = Number(frame) || 0;
      const active = plan.tracks.filter((t) => {
        const a = Math.max(0, Number(t.audioStart) || 0);
        return now >= a - 1e-6 && (!Number.isFinite(t.audioEnd) || now < Number(t.audioEnd) - 1e-6);
      });
      const oldVoices = [...bgmVoices.values()];
      const oldByAudio = new Map(oldVoices.map((v) => [v.audio, v]));
      const usedAudios = new Set();
      const chosen = new Map();
      let synthTrack = null;
      const seekThreshold = Math.max(6, fps * 0.24 * speed);
      const pick = (t, url) => {
        let v = oldVoices.find((x) => x.track === t && x.url === url && !usedAudios.has(x.audio));
        if (!v) v = oldVoices.find((x) => x.url === url && !usedAudios.has(x.audio));
        if (!v && bgmAudio && bgmSrc === url && !usedAudios.has(bgmAudio)) {
          v = oldByAudio.get(bgmAudio) || { audio: bgmAudio, url, name: t.name, track: t, lastFrame: null };
          v.url = url;
        }
        let fresh = false;
        if (!v) {
          const audio = new Audio(url);
          audio.crossOrigin = 'anonymous';
          routeElement(audio);
          v = { audio, url, name: t.name, track: t, lastFrame: null };
          fresh = true;
        }
        usedAudios.add(v.audio);
        const trackChanged = v.track !== t;
        const last = v.lastFrame;
        const jumped = last === null || Math.abs(now - last) > seekThreshold || now < last - 0.1;
        v.track = t; v.name = t.name; v.url = url; v.lastFrame = now;
        if (fresh || trackChanged || jumped || forceSeek) {
          seekBgm(v.audio, Math.max(0, (now - Math.max(0, Number(t.audioStart) || 0)) / fps));
        }
        v.audio.loop = true;
        v.audio.playbackRate = speed;
        const mediaGain = MW.mediaVolumeGain ? MW.mediaVolumeGain(t.name) : 1;
        v.audio.volume = elementVolume(v.audio, 0.9 * mediaGain * StageDomain.bgmTrackGain(t, now));
        if (MW.S.playing && MW.S.sound && v.audio.paused) v.audio.play().catch(() => {});
        return v;
      };
      for (const t of active) {
        const url = assetURLFor(t.name) || '';
        if (url) chosen.set(t, pick(t, url));
        else synthTrack = { name: t.name, track: t };
      }
      const nominal = active.filter((t) => now >= t.start - 1e-6 && (!Number.isFinite(t.end) || now < t.end - 1e-6)).pop() || active[active.length - 1];
      const primary = nominal && chosen.get(nominal) || [...chosen.values()].pop() || null;
      for (const v of oldVoices) {
        if (!usedAudios.has(v.audio)) {
          try { v.audio.pause(); } catch (e) {}
          const keep = primary ? v.audio === primary.audio : v.audio === bgmAudio;
          if (!keep) disposeAudio(v.audio);
        }
      }
      if (primary) {
        if (bgmAudio && bgmAudio !== primary.audio && !usedAudios.has(bgmAudio)) disposeAudio(bgmAudio);
        bgmAudio = primary.audio; bgmSrc = primary.url;
        currentBgm = primary.name; currentUrl = primary.url;
      } else if (!active.length) {
        if (bgmAudio) { try { bgmAudio.pause(); } catch (e) {} }
        currentBgm = null; currentUrl = '';
      }
      if (synthTrack) {
        currentBgm = synthTrack.name; currentUrl = '';
        ensureSynth(synthTrack.name, synthTrack.track, now);
      } else stopSynth();
      bgmVoices.clear();
      for (const [t, v] of chosen) bgmVoices.set(t, v);
    }
    function startBgm(name) {
      if (name !== undefined && silent(name)) { stopBgm(); return; }
      syncBgmLayers(MW.S.time);
    }
    function noise(dur, freq, gain, type = 'sine') {
      const a = ensure(); if (!a) return;
      const o = a.createOscillator(); o.type = type; o.frequency.value = freq;
      const g = a.createGain(); g.gain.value = gain;
      const f = a.createBiquadFilter(); f.type = 'bandpass'; f.frequency.value = freq * 1.6; f.Q.value = 1.2;
      o.connect(f); f.connect(g); g.connect(master);
      o.start(); g.gain.exponentialRampToValueAtTime(0.0001, a.currentTime + dur); o.stop(a.currentTime + dur + 0.05);
    }
    function synthSfx(name) {
      const a = ensure(); if (!a) return;
      if (name.includes('雷') || name.includes('thunder')) {
        const b = a.createBufferSource();
        const len = a.sampleRate * 1.2, data = a.createBuffer(1, len, a.sampleRate), ch = data.getChannelData(0);
        for (let i = 0; i < len; i++) ch[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / len, 2.2);
        b.buffer = data; const f = a.createBiquadFilter(); f.type = 'lowpass'; f.frequency.value = 700;
        const g = a.createGain(); g.gain.value = 0.5; b.connect(f); f.connect(g); g.connect(master); b.start();
      } else if (name.includes('门') || name.includes('door')) {
        noise(0.5, 180, 0.25, 'sawtooth'); setTimeout(() => noise(0.3, 90, 0.18), 120);
      } else if (name.includes('翻页') || name.includes('paper')) {
        noise(0.18, 1800, 0.12, 'triangle');
      } else {
        noise(0.35, 320, 0.16, 'sine');
      }
    }
    function sfx(name, offset = 0) {
      if (!MW.S.sound || silent(name)) return;
      const url = assetURLFor(name);
      if (!url) { if (!MW.echoCast() && offset < 0.25) synthSfx(String(name)); return; }
      try {
        const a = new Audio(url);
        const mediaGain = MW.mediaVolumeGain ? MW.mediaVolumeGain(name) : 1;
        a.crossOrigin = 'anonymous'; a.playbackRate = playingRate();
        routeElement(a); a.volume = elementVolume(a, mediaGain); voices.push(a);
        const release = () => { voices = voices.filter((x) => x !== a); };
        a.onended = a.onerror = release;
        if (offset > 0.07) a.currentTime = offset;
        a.play().catch((e) => { if (e.name !== 'AbortError') release(); });
      } catch { /* 无法解码的录音不应变成提示音 */ }
    }
    function stopVoices() {
      for (const a of voices) { a.onended = a.onerror = null; a.pause(); a.removeAttribute('src'); a.load(); }
      voices = []; delayed = []; stopMagic(); cancelSpeak();
    }
    function originalTracks(seg) {
      // 内核真值优先：Segment.audio 已按 Echo 规则算好 SE/Voice 分类、星标延迟与 min(delay, duration-1) 截断。
      if (Array.isArray(seg.audio)) {
        return seg.audio
          .filter((e) => e && e.kind !== 'bgm' && !silent(e.name))
          .map((e) => ({
            name: e.name,
            voice: !!e.voice || e.kind === 'voice',
            kind: e.kind || (e.voice ? 'voice' : 'se'),
            seconds: e.asterisk != null ? Number(e.asterisk) : 0,
            delay: Math.max(0, Number(e.delay) || 0),
          }));
      }
      const cues = MW.parseLine(seg.raw || MW.getLine(seg.line)).sounds || [];
      const pending = cues.map((raw) => { const [name, hint = ''] = raw.split(';'); return { name: cleanName(name), hint: hint.trim() }; });
      return (seg.scene.sfx || []).filter((name) => !silent(name)).map((name) => {
        const i = pending.findIndex((s) => s.name === cleanName(name)), hint = i < 0 ? '' : pending.splice(i, 1)[0].hint;
        const voice = hint.startsWith('*') || /^(?:@?voice[:/]|@\/(?:voice|convert)\/)/i.test(cleanName(name));
        return { name, voice, seconds: voice && /^\*\d+(?:\.\d+)?$/.test(hint) ? Number(hint.slice(1)) : 0, delay: /^\d+$/.test(hint) ? Number(hint) : 0 };
      });
    }
    // TTS 与声音魔术师由 features/stage 的独立模块提供；BGM/音效/媒体音量仍统一在此处。
    const Tts = MW.Features.Stage.createSoundTts({
      MW, clamp, assetURLFor: (name) => assetURLFor(name), playingRate,
    });
    const { cancelSpeak, scriptSkipsSpeech, speak, speakDialogue, pauseSpeech, resumeSpeech, isSpeaking } = Tts;
    const mediaGainFor = (c) => (MW.mediaVolumeGain ? MW.mediaVolumeGain(c.name) : 1);
    const Magic = MW.Features.Stage.createSoundMagic({
      MW, assetURLFor: (name) => assetURLFor(name), cleanName, originalTracks, ensure,
      getAc: () => ac, getMaster: () => master, playingRate, cancelSpeak, unlock, mediaGainFor,
    });
    const { tracks: rawTracks, trackURL, stopMagic, stopAudition, startMagic, auditionVoice } = Magic;
    let soloGroups = new Set();
    function setSoloGroups(groups) {
      soloGroups = groups instanceof Set ? new Set(groups) : new Set(Array.isArray(groups) ? groups : []);
    }
    function tracks(seg) {
      const list = rawTracks(seg) || [];
      if (!soloGroups.size) return list;
      const out = list.map((t) => {
        const g = t.voice ? 'voice' : (/bgm|music/i.test(t.kind || t.type || '') ? 'music' : 'sfx');
        return soloGroups.has(g) ? t : { ...t, muted: true };
      });
      if (list.noSpeech) out.noSpeech = list.noSpeech;
      return out;
    }
    // 自定义轨道上的音频 cue：进入片段时播放，离开/暂停时停下
    const cueAudios = new Map();
    function stopCueAudios() {
      for (const it of cueAudios.values()) { try { it.a.pause(); } catch (e) {} }
      cueAudios.clear();
    }
    function syncCueAudio(frame) {
      const tl = MW.S.tl, list = (tl && tl.cues) || [], fps = (tl && tl.fps) || 30;
      const live = new Set();
      for (let i = 0; i < list.length; i++) {
        const c = list[i];
        if (c.kind !== 'audio' || c.muted) continue;
        const len = Math.max(1, c.frames || 0);
        if (frame < c.start || frame >= c.start + len) continue;
        const P = c.params || {};
        const url = assetURLFor(P.src) || '';
        if (!url) continue;
        const key = i + ':' + P.src;
        live.add(key);
        let it = cueAudios.get(key);
        if (!it) { const a = new Audio(url); a.crossOrigin = 'anonymous'; routeElement(a); it = { a }; cueAudios.set(key, it); }
        const a = it.a, timing = StageDomain.mediaTiming(P);
        a.volume = clamp((MW.S.volume || 0) * timing.volume, 0, 1);
        a.playbackRate = clamp(timing.rate * playingRate(), 0.125, 8);
        a.loop = timing.loopMode === 'loop';
        const dur = Number.isFinite(a.duration) ? a.duration : 0;
        const offset = StageDomain.mediaOffset(timing.from, (frame - c.start) / fps * timing.rate, dur, timing.loopMode);
        if (dur > 0 && Math.abs((a.currentTime || 0) - offset) > 0.35) { try { a.currentTime = offset; } catch (e) {} }
        if (a.paused) a.play().catch(() => {});
      }
      for (const [key, it] of cueAudios) if (!live.has(key)) { try { it.a.pause(); } catch (e) {} cueAudios.delete(key); }
    }
    function onSegment(seg) {
      const { S } = MW;
      if (!S.playing || !S.sound || !seg) return;
      if (!ac) unlock();
      syncBgmLayers(S.time);
      syncCueAudio(S.time);
      const frame = S.time, fps = S.tl?.fps || 30, start = seg.stmtStart ?? seg.start;
      const jumped = lastFrame >= 0 && (frame < lastFrame - 0.1 || frame - lastFrame > Math.max(6, fps * 0.24 * playingRate()));
      Magic.syncDetached(frame, fps, jumped || playbackRate !== playingRate());
      const changed = !current || current.start !== start || current.doc !== S.doc || current.raw !== seg.raw || jumped;
      if (changed || current.tl !== S.tl || current.line !== seg.line) {
        const next = tracks(seg), signature = JSON.stringify([fps, seg.stmtEnd || seg.end, !!next.noSpeech, next]);
        const reset = changed || signature !== current.signature;
        if (reset) {
          stopVoices(); delayed = next.filter((c) => !c.clip);
          if (S.tts && seg.dialogue && !next.noSpeech && !scriptSkipsSpeech() && !next.some((x) => x.voice && trackURL(x))) speakDialogue(seg.dialogue);
        }
        current = { line: seg.line, start, doc: S.doc, raw: seg.raw, tl: S.tl, signature, resumeMagic: !reset && current.resumeMagic };
      }
      if (current.resumeMagic || playbackRate !== playingRate()) {
        stopMagic(); current.resumeMagic = false;
        delayed = delayed.filter((c) => !c.magic).concat(tracks(seg).filter((c) => c.magic && !c.clip));
      }
      if (delayed.length) delayed = delayed.filter((c) => {
        const delta = frame - start - c.delay;
        if (delta < 0) return true;
        if (c.magic) startMagic(c, start + c.delay, seg.stmtEnd || seg.end, fps);
        else sfx(c.name, delta / fps);
        return false;
      });
      lastFrame = frame;
      const speed = playingRate();
      if (playbackRate !== speed) { playbackRate = speed; for (const v of bgmVoices.values()) v.audio.playbackRate = speed; for (const a of voices) a.playbackRate = speed; }
    }
    function setPlaying(playing) {
      const { S } = MW;
      if (playing || !S.sound) stopAudition();
      if (!playing || !S.sound) {
        for (const v of bgmVoices.values()) { try { v.audio.pause(); } catch (e) {} }
        bgmAudio?.pause();
        if (bgmNodes.length) stopSynth();
        for (const it of cueAudios.values()) { try { it.a.pause(); } catch (e) {} }
        Magic.resetDetached(); stopMagic(); if (current) current.resumeMagic = true;
        for (const a of voices) a.pause();
        pauseSpeech();
        if (!S.sound) restart();
        return;
      }
      unlock();
      const seg = MW.segAt(S.time);
      if (current && Math.abs(lastFrame - S.time) > 0.1) restart();
      if (current) {
        resumeSpeech();
        for (const a of voices) if (a.paused && !a.ended) a.play().catch(() => {});
      }
      onSegment(seg);
    }
    function restart() {
      current = null; lastFrame = -1; Magic.resetDetached(); stopVoices(); stopBgm(); stopCueAudios();
    }
    MW.on('project', () => { restart(); releaseBgm(); });
    MW.on('doc', () => { if (isSpeaking() && scriptSkipsSpeech()) cancelSpeak(); });
    return { tracks, trackURL, originalTracks, auditionVoice, stopAudition, assetURLFor, routeElement, unlock, setVolume, startBgm, stopBgm, onSegment, ensure, setPlaying, restart, sfx, audioStream, speak, speakDialogue, cancelSpeak, scriptSkipsSpeech, setSoloGroups };
  }

  MW.Features.Stage.createStageSound = createStageSound;
})();
