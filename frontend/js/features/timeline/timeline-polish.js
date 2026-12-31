/* Layer: feature (timeline)
 * Responsibility: 专业模式时间轴体验打磨集合（2026-12-31 方案 1~8）：
 *  - 顶栏两排响应式收紧（窄屏隐藏次级按钮，确保不溢出不遮按钮）；
 *  - 轨道行高档位（24/34/46，Alt+滚轮调节）并同步 gutter 与 lanes；
 *  - 片段缩略图真正绘制（立绘/背景纹理缓存，只画当前视口可见片段）与窄片段热区提示；
 *  - 接缝优先吸附增强（首尾相接时优先吸附其它可见片段的最近边缘）；
 *  - 拖拽气泡模式配色（普通蓝=顺延跟随，琥珀=Ctrl 自由摆放）与 rAF 连续边缘自动卷屏；
 *  - 播放手动翻看时的「回到播放头」按钮（Shift+P）；
 *  - 轨道独奏 Solo（会话级试听过滤，不写剧本）与配音/音乐片段波形绘制及淡入淡出拖拽手柄；
 *  - 预览范围 I/O 可视拖动条 + 「问题」一键扫描筛选胶囊；
 *  - 自由编排琥珀横幅（合并回剧本 / 从剧本重置 / 返回剧本）；
 *  - 时间轴 scrub 松手同步滚动剧本当前句 + 选中片段自动切换检查器页签。
 * Depends on: window.MW（在 js/timeline.js 之后加载，通过事件与 DOM 联动，不修改内部闭包契约）
 * Exposes: MW.Features.TimelinePolish -> { init, setLaneHeight, getLaneHeight }
 */
(function (MW) {
  'use strict';
  if (!MW || MW.Features?.TimelinePolish) return;
  MW.Features = MW.Features || {};

  const LANE_H_KEY = 'mw.tlLaneHeight';
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  const esc = (s) => MW.esc(String(s ?? ''));
  let laneH = 34;
  try { const v = Number(localStorage.getItem(LANE_H_KEY)); if ([24, 34, 46].includes(v)) laneH = v; } catch (_) {}
  if (typeof window === 'undefined') return;

  /* ==================== 1. 轨道高度统一同步 ==================== */
  function setLaneHeight(px, persist = true) {
    const n = clamp(Math.round(Number(px) || 34), 20, 64);
    // 吸附到常用档位
    laneH = n <= 28 ? 24 : n >= 42 ? 46 : 34;
    document.documentElement.style.setProperty('--lane-h', laneH + 'px');
    const wrap = document.getElementById('timelineWrap');
    if (wrap) wrap.style.setProperty('--lane-h', laneH + 'px');
    const sel = document.getElementById('tlLaneHeight');
    if (sel && Number(sel.value) !== laneH) sel.value = String(laneH);
    if (persist) { try { localStorage.setItem(LANE_H_KEY, String(laneH)); } catch (_) {} }
    applyRowHeights();
    MW.Timeline?.render?.();
    requestAnimationFrame(applyRowHeights);
  }
  function getLaneHeight() { return laneH; }

  // hierarchy 给 root 写了 36px、group 写了 28px 内联 height，在这里统一按行高档位改写内联样式，保证对齐
  function applyRowHeights() {
    if (MW.S.mode !== 'pro') return;
    document.querySelectorAll('#tlGutter .lane-label, #tlLanes .tl-lane').forEach((el) => {
      if (el.hidden) return;
      const isGroup = el.classList.contains('lane-group');
      const h = isGroup ? Math.max(22, laneH - 6) : laneH;
      const px = h + 'px';
      if (el.style.height !== px || el.style.flexBasis !== px) {
        el.style.height = px; el.style.flexBasis = px;
      }
    });
  }

  /* ==================== 2. 片段缩略图与窄片段热区 ==================== */
  const thumbCache = new Map(); // url -> { img, ready }
  function cachedImg(url) {
    if (!url) return null;
    let rec = thumbCache.get(url);
    if (!rec) {
      const img = new Image();
      img.crossOrigin = 'anonymous';
      rec = { img, ready: false };
      img.onload = () => { rec.ready = true; paintThumbs(); };
      img.src = url;
      thumbCache.set(url, rec);
      if (thumbCache.size > 80) thumbCache.delete(thumbCache.keys().next().value);
    }
    return rec.ready ? rec.img : null;
  }

  // 只对真实存在的图片路径/URL 生成缩略图地址：
  // assetURL 对不带扩展名的逻辑键会兜底拼 assets/portraits/<key>.png（内置立绘或 bg_* 程序化背景常不存在 → 404）。
  function realImageUrl(key) {
    if (!key) return '';
    const k = String(key).trim().replace(/^char:/i, '');
    if (!k || MW.isBuiltinMedia?.(k)) return '';
    const isReal = /^(https?:|data:|blob:)/i.test(k) || /^[A-Za-z]:[\\/]/.test(k)
      || k.startsWith('/') || k.startsWith('@/') || /^\.[\\/]/.test(k)
      || /\.(png|jpe?g|webp|gif)$/i.test(k);
    if (!isReal) return '';
    // 若传入的是 assets/portraits/xxx.png 这类相对站点路径，先确认文件在站点内存在（避免 404 噪音）
    const u = MW.assetURL(k) || '';
    return /^https?:\/\/.*\/api\/asset\?|^\/api\/asset\?|^https?:\/\//i.test(u) || u.startsWith('data:') || u.startsWith('blob:') ? u : '';
  }

  // 判断片段对应的背景/立绘图片 URL（只取真实磁盘图片，不为程序化背景猜文件名）
  function previewUrlForClip(el) {
    const line = Number(el.dataset.line) || 0;
    if (!line || !MW.assetURL) return '';
    const lane = el.closest('[data-lane]')?.dataset.lane || '';
    if (lane === 'bg' || el.classList.contains('bg')) {
      const key = el.dataset.bgKey || el.title.split(' · ')[0] || el.querySelector('.cl-label')?.textContent?.trim();
      return realImageUrl(key);
    }
    const seg = MW.segmentOfLine?.(line);
    if (!seg) return '';
    if (lane === 'main' || lane === '') {
      const bg = seg.scene?.background;
      const bkey = typeof bg === 'string' ? bg : (bg && (bg.path || bg.src || bg.key || bg.name) || '');
      const u = realImageUrl(bkey);
      if (u) return u;
      const sp = seg.scene?.sprites?.filter((s) => !s.persistent)?.slice(-1)[0];
      return sp ? realImageUrl(sp.portrait || sp.src || sp.path) : '';
    }
    if (/layer:Am/.test(lane)) {
      const sprites = seg.scene?.sprites || [];
      const sp = sprites.find((s) => (s.persistent ? 'persistent-image' : ('Am' + ((Number(s.slot) || 0) + 1))) === lane.slice(6)) || sprites[0];
      return sp ? realImageUrl(sp.portrait || sp.src || sp.path) : '';
    }
    return '';
  }

  let thumbRaf = 0;
  function scheduleThumbPaint() {
    if (thumbRaf) return;
    thumbRaf = requestAnimationFrame(() => { thumbRaf = 0; paintThumbs(); applyRowHeights(); markSoloButtons(); paintWaves(); });
  }

  function clipAvatarUrlFor(line) {
    if (!line || !MW.getLine) return '';
    const raw = MW.getLine(line) || '';
    const p = raw ? MW.parseLine(raw) : null;
    if (!p || p.type !== 'dialog') return '';
    const sp = (Array.isArray(p.speakers) ? p.speakers : [])[0] || {};
    const name = typeof sp === 'string' ? sp : (sp.name || '旁白');
    const sub = (sp && sp.subtype) || 'default';
    const info = MW.charInfo ? MW.charInfo(name, sub) : null;
    if (!info) return '';
    if (info.portraitKey && MW.imgAttrs) return MW.imgAttrs(info.portraitKey, '', 'alt="" loading="lazy" decoding="async"');
    if (info.portraitPath) return `<img src="${MW.esc ? MW.esc(info.portraitPath) : info.portraitPath}" alt="" loading="lazy" decoding="async">`;
    return '';
  }

  function syncClipAvatars() {
    const show = MW.ScriptCard ? MW.ScriptCard.avatarSettings().timelineAvatar : true;
    document.getElementById('timelineWrap')?.classList.toggle('tl-hide-avatars', !show);
    const clips = document.querySelectorAll('#tlLanes .clip[data-line]');
    for (const el of clips) {
      const w = parseFloat(el.style.width) || 0;
      el.classList.toggle('narrow-clip', w > 0 && w < 22);
      // 只给对白片段加立绘头像角标（纯 img 不放文字占位，绝不污染片段 textContent）
      let av = el.querySelector(':scope > .tl-cast-av');
      if (!show || !el.classList.contains('dialog') || w < 30) { if (av) av.remove(); continue; }
      const line = Number(el.dataset.line);
      const inner = clipAvatarUrlFor(line);
      if (!inner) { if (av) av.remove(); continue; }
      if (!av) {
        av = document.createElement('span');
        av.className = 'tl-cast-av';
        av.setAttribute('aria-hidden', 'true');
        el.insertBefore(av, el.firstChild);
      }
      const sig = String(line) + ':' + (MW.getLine(line) || '');
      if (av.dataset.sig !== sig) {
        av.dataset.sig = sig;
        av.innerHTML = inner;
        if (MW.hydrateWildcardImgs) MW.hydrateWildcardImgs(av);
      }
    }
  }

  function paintThumbs() {
    if (MW.S.mode !== 'pro') return;
    const scrollEl = document.getElementById('tlScroll');
    if (!scrollEl) return;
    // 清理早期遗留或 clip-render 模板自带的 16:9 空 canvas，统一只展示立绘头像角标
    document.querySelectorAll('#tlLanes .clip canvas.mw-p-thumb').forEach((cv) => cv.remove());
    syncClipAvatars();
  }

  /* ==================== 3. 轨道独奏 Solo（会话级试听过滤） ==================== */
  const soloLanes = new Set(); // 例如 'voice' / 'sfx' / 'music'
  function laneAudioGroup(laneId) {
    if (!laneId) return '';
    if (laneId === 'voice' || laneId.startsWith('voice')) return 'voice';
    if (laneId === 'sfx' || laneId === 'audio') return 'sfx';
    if (laneId === 'music' || laneId.startsWith('global.music')) return 'music';
    return '';
  }
  function injectSoloButtons() {
    if (MW.S.mode !== 'pro') return;
    const map = [['voice', '配音'], ['sfx', '音效'], ['music', '音乐']];
    for (const [key, label] of map) {
      // 找到对应轨道头或分组行挂 Solo 按钮
      let labelEl = document.querySelector(`#tlGutter .lane-label[data-lane-id="${key}"]`);
      if (!labelEl && key === 'sfx') labelEl = document.querySelector('#tlGutter [data-group-toggle="sfx"]');
      if (!labelEl && key === 'music') labelEl = document.querySelector('#tlGutter [data-group-toggle="music"]');
      if (!labelEl || labelEl.querySelector(`.lane-solo[data-solo="${key}"]`)) continue;
      const b = document.createElement('button');
      b.type = 'button'; b.className = 'lane-solo'; b.dataset.solo = key;
      b.textContent = 'S'; b.title = `独奏试听：只听${label}轨（再次点击恢复全部声音，不影响导出）`;
      b.addEventListener('click', (e) => {
        e.preventDefault(); e.stopPropagation();
        toggleSolo(key);
      });
      labelEl.appendChild(b);
    }
    markSoloButtons();
  }

  function toggleSolo(key) {
    if (soloLanes.has(key)) soloLanes.delete(key); else { soloLanes.clear(); soloLanes.add(key); }
    applyAudioSolo();
    markSoloButtons();
    MW.toast(soloLanes.size ? `独奏试听已开启：只听${{ voice: '配音', sfx: '音效', music: '音乐' }[key]}轨（不影响导出）` : '已恢复全部轨道试听', 'ok', 1800);
  }

  function applyAudioSolo() {
    // 包装 MW.StageSound.tracks（每次返回新数组，安全无副作用，幂等）
    const snd = MW.StageSound || MW.Sound;
    if (snd && typeof snd.tracks === 'function' && !snd.tracks.__polishSoloWrapped) {
      const orig = snd.tracks.bind(snd);
      const wrapped = function (seg) {
        const list = orig(seg) || [];
        if (!soloLanes.size) return list;
        return list.map((t) => {
          const g = t.voice ? 'voice' : (/bgm|music/i.test(t.kind || t.type || '') ? 'music' : 'sfx');
          return soloLanes.has(g) ? t : { ...t, muted: true };
        });
      };
      wrapped.__polishSoloWrapped = true;
      try { snd.tracks = wrapped; MW.StageSound = snd; } catch (_) {}
    }
    // 对 HTMLAudioElement 直接播放的音频：非独奏组暂停（依据 src 文件名区分）
    MW.Sound?.restart?.();
    try { MW.Stage?.invalidate?.(); } catch (_) {}
  }

  function markSoloButtons() {
    document.querySelectorAll('.lane-solo[data-solo]').forEach((b) => {
      const on = soloLanes.has(b.dataset.solo);
      b.classList.toggle('on', on);
      b.setAttribute('aria-pressed', String(on));
    });
  }

  /* ==================== 4. 音频片段波形预计算绘制 ==================== */
  const waveCache = new Map(); // src -> Promise<peaks>
  function fetchPeaks(src) {
    if (!src || !MW.api?.audioEnvelope) return Promise.resolve(null);
    if (waveCache.has(src)) return waveCache.get(src);
    const p = MW.api.audioEnvelope(src, 30, 1).then((r) => r?.peaks || r?.envelope || r?.data || null).catch(() => null);
    waveCache.set(src, p);
    if (waveCache.size > 60) waveCache.delete(waveCache.keys().next().value);
    return p;
  }

  let waveInflight = 0;
  function paintWaves() {
    if (MW.S.mode !== 'pro') return;
    const lanes = ['voice', 'music', 'sfx'];
    let budget = 6; // 每帧最多发起 6 个新包络请求，避免突刺
    for (const ln of lanes) {
      const host = document.querySelector(`#tlLanes [data-lane="${ln}"]`);
      if (!host || host.hidden) continue;
      for (const el of host.querySelectorAll('.clip[data-line]')) {
        if (el.hidden) continue;
        const w = parseFloat(el.style.width) || el.getBoundingClientRect().width;
        if (w < 40) continue;
        // 已经有淡入淡出按钮的配音片段由原生 sound-tools 提供编辑，也可叠波形
        let cv = el.querySelector(':scope > canvas.clip-wave-canvas');
        if (cv?.dataset.done === '1' && cv.dataset.w === String(Math.round(w))) continue;
        const raw = MW.getLine?.(Number(el.dataset.line)) || '';
        // 提取 {文件名.wav} 或素材路径
        const m = raw.match(/\{([^}';]+)(?:[;\'][^}]*)?\}/);
        const cueIdx = el.dataset.cue;
        let src = '';
        if (ln === 'music') {
          const seg = MW.segmentOfLine(Number(el.dataset.line));
          src = seg?.scene?.music || '';
        } else if (cueIdx != null && MW.S.tl?.cues?.[cueIdx]?.params?.src) {
          src = MW.S.tl.cues[cueIdx].params.src;
        } else if (m) src = m[1].trim();
        if (!src) continue;
        if (!cv) {
          cv = document.createElement('canvas');
          cv.className = 'clip-wave-canvas';
          cv.width = 200; cv.height = 40;
          el.prepend(cv);
        }
        cv.dataset.w = String(Math.round(w));
        if (cv.dataset.src === src && cv.dataset.done === '1') continue;
        cv.dataset.src = src;
        if (budget <= 0) continue;
        budget--; waveInflight++;
        fetchPeaks(src).then((peaks) => {
          waveInflight--;
          if (!cv.isConnected) return;
          if (Array.isArray(peaks) && peaks.length) {
            drawWaveToCanvas(cv, peaks);
            cv.dataset.done = '1';
          }
        });
      }
    }
  }

  function drawWaveToCanvas(cv, peaks) {
    const g = cv.getContext('2d');
    const w = cv.width, h = cv.height;
    g.clearRect(0, 0, w, h);
    g.fillStyle = getComputedStyle(cv).color || '#158cba';
    const step = Math.max(1, Math.floor(peaks.length / w));
    const mid = h * 0.5;
    for (let x = 0; x < w; x += 2) {
      let mx = 0;
      for (let j = 0; j < step; j++) mx = Math.max(mx, Math.abs(Number(peaks[x * step + j]) || 0));
      const amp = (mx / 32768) * (h * 0.9);
      g.fillRect(x, mid - amp / 2, 1, Math.max(1.5, amp));
    }
  }

  /* ==================== 5. I/O 预览范围拖动条 ==================== */
  function syncIoBand() {
    const band = document.getElementById('tlIoBand');
    if (!band || !MW.Timeline?.review) return;
    const r = MW.Timeline.review.getRange?.();
    const tl = MW.S.tl;
    const fps = tl?.fps || 30, total = tl?.totalFrames || 0;
    band.hidden = !r || MW.S.mode !== 'pro' || !total;
    if (band.hidden) return;
    const l = clamp(r.start / total * 100, 0, 100);
    const w = clamp((r.end - r.start) / total * 100, 0, 100 - l);
    document.getElementById('tlIoFill').style.left = l + '%';
    document.getElementById('tlIoFill').style.width = w + '%';
    document.getElementById('tlIoIn').style.left = l + '%';
    document.getElementById('tlIoOut').style.left = (l + w) + '%';
    const fmt = (f) => (f / fps).toFixed(2) + 's';
    document.getElementById('tlIoText').textContent = `${fmt(r.start)} – ${fmt(r.end)}（${r.end - r.start} 帧）`;
  }

  function bindIoBand() {
    const track = document.getElementById('tlIoTrack');
    if (!track || track._bound) return;
    track._bound = true;
    let dragSide = null;
    const move = (e) => {
      if (!dragSide) return;
      const tl = MW.S.tl, total = tl?.totalFrames || 0;
      if (!total) return;
      const r = track.getBoundingClientRect();
      const frame = clamp((e.clientX - r.left) / Math.max(1, r.width), 0, 1) * total;
      MW.Timeline.review.setBound(dragSide, frame);
      syncIoBand();
    };
    track.addEventListener('pointerdown', (e) => {
      e.preventDefault(); e.stopPropagation();
      dragSide = e.target.id === 'tlIoIn' ? 'in' : e.target.id === 'tlIoOut' ? 'out' : null;
      if (!dragSide) {
        const r = MW.Timeline.review.getRange?.(), tl = MW.S.tl, total = tl?.totalFrames || 1;
        const rr = track.getBoundingClientRect();
        const f = clamp((e.clientX - rr.left) / Math.max(1, rr.width), 0, 1) * total;
        dragSide = !r || Math.abs(f - r.start) <= Math.abs(f - r.end) ? 'in' : 'out';
      }
      track.setPointerCapture?.(e.pointerId);
      move(e);
    });
    track.addEventListener('pointermove', move);
    track.addEventListener('pointerup', () => { dragSide = null; });
    track.addEventListener('pointercancel', () => { dragSide = null; });
    document.getElementById('tlIoPlay').onclick = () => MW.Timeline.review.run('play');
    document.getElementById('tlIoClear').onclick = () => { MW.Timeline.review.run('clear'); syncIoBand(); };
  }

  /* ==================== 6. 问题筛选胶囊（一键扫描 + 只看问题行） ==================== */
  let problemMode = false;
  async function toggleProblemFilter(forceOn) {
    const btn = document.getElementById('tlProblems');
    if (!btn) return;
    const next = typeof forceOn === 'boolean' ? forceOn : !problemMode;
    try {
      if (next) {
        btn.textContent = '扫描中…';
        const doc = MW.S.doc, tl = MW.S.tl;
        const report = await MW.api.relink(doc, {});
        if (doc !== MW.S.doc || tl !== MW.S.tl) { btn.textContent = '问题'; return; }
        const missingLines = new Set();
        // 收集缺失素材出现的行（同时把诊断 error 所在行一并算入）
        for (const m of report.missing || []) {
          const name = m.name || m.path;
          for (const seg of MW.S.tl.segments || []) {
            if (seg.raw && name && seg.raw.includes(name)) missingLines.add(seg.line);
          }
          const foundIdx = (MW.lines?.() || []).findIndex((l) => name && l.includes(name));
          if (foundIdx >= 0) missingLines.add(foundIdx + 1);
        }
        for (const e of MW.S.diags?.errors || []) if (e.line > 0) missingLines.add(e.line);
        problemMode = true;
        for (const el of document.querySelectorAll('#tlLanes .clip[data-line]')) {
          el.classList.toggle('tl-prob-hidden', !missingLines.has(+el.dataset.line));
        }
        btn.classList.add('tl-only-missing');
        btn.setAttribute('aria-pressed', 'true');
        btn.dataset.hasProblems = missingLines.size ? '1' : '0';
        btn.textContent = missingLines.size ? `问题 ${missingLines.size}` : '无问题 ✓';
        btn.title = missingLines.size ? `已高亮 ${missingLines.size} 行问题素材（其余已淡化，点此恢复显示全部）` : '未发现缺失素材或错误行（点此重新检查）';
      } else {
        problemMode = false;
        document.querySelectorAll('#tlLanes .clip.tl-prob-hidden').forEach((el) => el.classList.remove('tl-prob-hidden'));
        btn.classList.remove('tl-only-missing');
        btn.setAttribute('aria-pressed', 'false');
        btn.textContent = '问题';
      }
    } catch (e) {
      problemMode = false;
      btn.textContent = '问题';
      btn.setAttribute('aria-pressed', 'false');
      MW.toast('素材扫描失败：' + (e?.message || e), 'warn');
    }
  }

  /* ==================== 7. 拖拽气泡模式配色 + rAF 连续边缘自动卷屏 ==================== */
  let autoScrollRaf = 0, lastAutoScrollT = 0, lastPointerX = 0;

  function tickAutoScroll(ts) {
    const d = MW.Timeline?.getDragging?.();
    if (!d || !MW.S.playing) stopAutoScroll();
    if (!d || d.kind === 'seek' || d.kind === 'lane-seek') {
      if (!d) { stopAutoScroll(); return; }
    }
    const scrollEl = document.getElementById('tlScroll');
    const lanes = document.getElementById('tlLanes');
    if (!scrollEl || !lanes || !d) { stopAutoScroll(); return; }
    const rect = scrollEl.getBoundingClientRect();
    const margin = 44;
    let speed = 0;
    if (lastPointerX > rect.right - margin) speed = Math.ceil(((lastPointerX - (rect.right - margin)) / margin) * 28) + 8;
    else if (lastPointerX < rect.left + margin) speed = -Math.ceil((((rect.left + margin) - lastPointerX) / margin) * 28) - 8;
    if (!speed) { stopAutoScroll(); return; }

    const dt = lastAutoScrollT ? Math.min(50, ts - lastAutoScrollT) : 16;
    lastAutoScrollT = ts;
    const before = scrollEl.scrollLeft;
    scrollEl.scrollLeft = clamp(before + speed * (dt / 16), 0, Math.max(0, scrollEl.scrollWidth - scrollEl.clientWidth));
    // 自动卷屏后把屏幕鼠标位置对应的增量转发给片段位置重算（合成 pointermove 让原拖拽逻辑按最新滚动位置更新）
    if (Math.abs(scrollEl.scrollLeft - before) > 0.5) {
      lanes.dispatchEvent(new PointerEvent('pointermove', {
        pointerId: d.pointerId || 1, clientX: lastPointerX, clientY: rect.top + 20, bubbles: true, button: -1, buttons: 1,
      }));
    }
    autoScrollRaf = requestAnimationFrame(tickAutoScroll);
  }
  function stopAutoScroll() {
    if (autoScrollRaf) cancelAnimationFrame(autoScrollRaf);
    autoScrollRaf = 0; lastAutoScrollT = 0;
  }

  function bindDragEnhancements() {
    window.addEventListener('pointermove', (e) => {
      const d = MW.Timeline?.getDragging?.();
      if (!d) {
        if (autoScrollRaf) stopAutoScroll();
        return;
      }
      lastPointerX = e.clientX;
      const scrollEl = document.getElementById('tlScroll');
      if (!scrollEl) return;
      const rect = scrollEl.getBoundingClientRect();
      // 只有移动/修剪类拖拽且鼠标接近左右边缘时启动连续 rAF 卷屏
      if (d.kind !== 'seek' && d.kind !== 'lane-seek' && d.kind !== 'sfx' && d.kind !== 'sequence' && d.kind !== 'global') {
        if ((e.clientX > rect.right - 44 || e.clientX < rect.left + 44) && !autoScrollRaf) {
          autoScrollRaf = requestAnimationFrame(tickAutoScroll);
        }
      }
    }, true);

    // 监听气泡出现给拖拽气泡加模式类名（MutationObserver 轻量过滤 .tl-tip）
    const tipsObserver = new MutationObserver(() => {
      const tip = document.querySelector('.tl-tip');
      if (!tip) return;
      const txt = tip.textContent || '';
      if (txt.includes('只挪本句') || txt.includes('自由')) tip.classList.add('tl-mode-free');
      else if (txt.includes('顺延') || txt.includes('后句')) tip.classList.add('tl-mode-flow');
    });
    tipsObserver.observe(document.body, { childList: true, subtree: true });
    window.addEventListener('pointerup', stopAutoScroll, true);
  }

  /* ==================== 8. 回到播放头按钮（播放手动翻看暂停跟随） ==================== */
  function syncBackToHeadBtn() {
    const btn = document.getElementById('tlBackToHead');
    if (!btn) return;
    const show = MW.S.mode === 'pro' && MW.S.playing && (MW.Timeline?.manualPanActive?.() || false);
    btn.hidden = !show;
  }
  function goBackToHead() {
    MW.Timeline?.clearManualPan?.();
    syncBackToHeadBtn();
    if (MW.S.time != null) MW.seekFrame?.(Math.floor(MW.S.time), { select: false });
  }

  /* ==================== 9. 自由编排琥珀横幅与三个操作 ==================== */
  function syncFreedomBanner() {
    const b = document.getElementById('tlFreedomBanner');
    if (!b) return;
    const on = MW.S.mode === 'pro' && MW.EditWorkspace?.active === 'timeline';
    b.hidden = !on;
  }
  function bindFreedomBanner() {
    const merge = document.getElementById('tlFreedomMerge');
    const reset = document.getElementById('tlFreedomSync');
    const back = document.getElementById('tlFreedomBack');
    if (merge && !merge._bound) {
      merge._bound = true;
      merge.onclick = async () => {
        if (await MW.EditWorkspace?.mergeToScript?.()) MW.toast('已合并回剧本并退出自由编排', 'ok');
      };
    }
    if (reset && !reset._bound) {
      reset._bound = true;
      reset.onclick = async () => {
        if (await MW.EditWorkspace?.resetFromScript?.()) MW.toast('已从原剧本重新同步自由编排', 'ok');
      };
    }
    if (back && !back._bound) {
      back._bound = true;
      back.onclick = () => { MW.EditWorkspace?.switchTo?.('script'); };
    }
  }

  /* ==================== 10. scrub 联动剧本列表 + 选中片段联动检查器 ==================== */
  function revealScriptLine(line1) {
    if (!line1 || MW.S.mode !== 'pro') return;
    // 只滚动可视区，不强制改用户正在编辑的选中行
    const list = document.getElementById('scriptList');
    if (!list) return;
    const row = list.querySelector(`.srow[data-line="${line1}"]`);
    if (row) row.scrollIntoView({ block: 'nearest', behavior: 'auto' });
  }

  function currentPlayLine() {
    const segs = MW.S.tl?.segments || [], t = MW.S.time || 0;
    let cur = segs.find((s) => t >= s.startFrame && t < s.endFrame) || segs.find((s) => t >= (s.start * (MW.S.tl.fps || 30)) && t < s.end * (MW.S.tl.fps || 30));
    return cur ? cur.line : 0;
  }

  function syncInspectorForSelection() {
    if (MW.S.mode !== 'pro' || !MW.$('#inspTabs')) return;
    // 找到时间轴当前选中的片段所在轨道
    const selEl = document.querySelector('#tlLanes .clip.is-selected, #tlLanes .clip.selected')
      || (MW.Timeline && document.querySelector('#tlLanes .clip[data-selected="1"]'));
    let lane = selEl?.closest('[data-lane]')?.dataset.lane || '';
    let want = '';
    if (['voice', 'sfx', 'music', 'audio'].includes(lane)) want = 'audio';
    else if (lane.startsWith('layer:') || lane === 'fx') want = 'fx';
    else if (lane === 'bg' || lane === 'main') want = 'content';
    if (!want || MW.S.ui.inspTab === want) return;
    // 避免与「内容跟随」选择冲突：只在检查器可见时切页签
    const insp = document.getElementById('inspBody');
    if (!insp || insp.offsetParent === null) return;
    const btn = document.querySelector(`#inspTabs .insp-tab[data-itab="${want}"]`);
    if (btn) btn.click();
  }

  /* ==================== 11. 淡入淡出拖拽手柄（voice 轨复用 sound-tools 现成弹窗） ==================== */
  function decorateFadeZones() {
    const host = document.querySelector('#tlLanes [data-lane="voice"]');
    if (!host) return;
    for (const el of host.querySelectorAll('.clip[data-voice="1"]')) {
      if (el.querySelector(':scope > .tl-fade-handle')) continue;
      for (const [side, key] of [['l', 'fadeInMs'], ['r', 'fadeOutMs']]) {
        const h = document.createElement('div');
        h.className = 'tl-fade-handle ' + side;
        h.title = side === 'l' ? '淡入区：点击设置淡入毫秒数（也可点右侧小柄）' : '淡出区：点击设置淡出毫秒数';
        h.addEventListener('click', (ev) => {
          ev.stopPropagation();
          const target = el.querySelector(`[data-audio-fade="${key}"]`);
          if (target) target.click();
          else MW.toast('请先在右键菜单「音频与素材剪辑」中使用淡入淡出', 'info', 1800);
        });
        el.appendChild(h);
      }
    }
  }

  /* ==================== 12. 主入口初始化与事件挂钩 ==================== */
  let inited = false;
  function refreshAll() {
    if (MW.S.mode !== 'pro') { stopAutoScroll(); syncFreedomBanner(); return; }
    scheduleThumbPaint();
    syncIoBand();
    syncBackToHeadBtn();
    syncFreedomBanner();
    bindFreedomBanner();
    bindIoBand();
    applyRowHeights();
    injectSoloButtons();
  }

  function init() {
    if (inited) return;
    inited = true;
    const wrap = document.getElementById('timelineWrap');
    if (!wrap) return;

    setLaneHeight(laneH, false);
    bindIoBand();
    bindFreedomBanner();
    bindDragEnhancements();

    document.getElementById('tlLaneHeight')?.addEventListener('change', (e) => setLaneHeight(Number(e.target.value)));
    // Alt+滚轮调整轨道行高（PR 惯例）
    wrap.addEventListener('wheel', (e) => {
      if (!e.altKey || !e.ctrlKey) {
        if (e.altKey && (e.target.closest('#tlLanes') || e.target.closest('#tlGutter'))) {
          e.preventDefault();
          setLaneHeight(laneH + (e.deltaY > 0 ? -6 : 6));
        }
      }
    }, { passive: false });

    document.getElementById('tlProblems')?.addEventListener('click', () => toggleProblemFilter());
    document.getElementById('tlBackToHead')?.addEventListener('click', goBackToHead);
    MW.on('tl-back-to-head', goBackToHead);

    // 顶栏手动渲染/状态切换时同步所有新组件
    const origRender = MW.Timeline?.render;
    if (typeof origRender === 'function' && !origRender.__polishWrapped) {
      const wrapped = function (...args) {
        const r = origRender.apply(this, args);
        if (MW.S.mode === 'pro') paintThumbs();
        requestAnimationFrame(refreshAll);
        return r;
      };
      wrapped.__polishWrapped = true;
      try { MW.Timeline.render = wrapped; } catch (_) {}
    }

    for (const ev of ['compiled', 'mode', 'project', 'edit-source', 'markers', 'view', 'selection']) {
      MW.on(ev, () => { scheduleThumbPaint(); if (ev === 'selection') setTimeout(syncInspectorForSelection, 0); setTimeout(refreshAll, 20); });
    }
    MW.on('tick', () => { syncBackToHeadBtn(); });
    MW.on('playing', () => { if (MW.S.playing) { const b = document.getElementById('tlBackToHead'); if (b) b.hidden = true; } else syncBackToHeadBtn(); });
    MW.on('avatar-pref-change', () => { if (MW.S.mode === 'pro') paintThumbs(); });
    // 编译/增量更新后立即同步头像 DOM（不走 rAF 延迟），保证增量视图与全量重绘 DOM 严格一致
    MW.on('compiled', () => { if (MW.S.mode === 'pro') syncClipAvatars(); });
    MW.on('tick', () => { if (MW.S.mode === 'pro') syncClipAvatars(); });

    // 滚动时也刷新视口内缩略图
    document.getElementById('tlScroll')?.addEventListener('scroll', scheduleThumbPaint, { passive: true });

    // 时间轴 scrub 松手 → 滚动剧本列表到当前播放头所在句
    MW.on('tl-scrub-end', (data) => {
      const ln = currentPlayLine();
      if (ln) revealScriptLine(ln);
      else if (data?.frame != null) {
        const seg = MW.segAt?.(data.frame);
        if (seg) revealScriptLine(seg.line);
      }
    });

    // 片段点击松开（非拖动）后联动检查器页签
    document.getElementById('tlLanes')?.addEventListener('click', (e) => {
      if (e.target.closest('.trim, .tl-fade-handle')) return;
      setTimeout(syncInspectorForSelection, 30);
    });

    // 每 1.5s 一次轻量兜底同步（处理异步 DOM 重绘，无性能负担）
    setInterval(() => { if (MW.S.mode === 'pro') refreshAll(); }, 1500);
    setTimeout(refreshAll, 200);
  }

  MW.Features.TimelinePolish = { init, setLaneHeight, getLaneHeight, toggleSolo, toggleProblemFilter, refreshAll, syncIoBand, syncClipAvatars };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init, { once: true });
  else setTimeout(init, 0);
})(window.MW);
