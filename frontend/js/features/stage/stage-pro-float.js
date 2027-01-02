/* Layer: feature (stage)
 * Responsibility: Second-screen floating preview window / PiP / popup transport and canvas mirroring.
 * Depends on: injected ctx from stage-pro.js controller.
 * Exposes: MW.Features.Stage.createStageProFloat(ctx) -> { floatBody, fmtClock, wireFloating, drawFloating, cleanupFloating, closeFloating, startFloatingLoop, pickSecondScreen, tryPiP, openPopupWindow, openFloating }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStageProFloat(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { FLOAT_CSS, S, clamp, floating, updateToolbar } = ctx;

    function floatBody() {
      return `<div class="fp-top"><b>摸工坊 · 副屏工作区</b><span class="meta" id="fpLine">—</span><span class="grow"></span>
          <button class="fp-btn" data-fp="fullscreen" title="全屏">全屏</button><button class="fp-btn" data-fp="close" title="关闭副屏窗口">收回</button></div>
        <div class="fp-stage"><canvas id="fpPreview" width="1280" height="720"></canvas></div>
        <div class="fp-bar">
          <button class="fp-btn" data-fp="prev" title="上一句">⏮</button>
          <button class="fp-btn primary" data-fp="toggle" id="fpPlay" title="播放 / 暂停">▶</button>
          <button class="fp-btn" data-fp="next" title="下一句">⏭</button>
          <span class="meta" id="fpTime">00:00.00 / 00:00.00</span>
          <span class="name" id="fpNow">—</span>
        </div>
        <div class="fp-tlwrap"><canvas id="fpTimeline" class="fp-tl" width="1200" height="96"></canvas>
          <div class="fp-hint"><span>点时间轴或拖动定位；预览与主窗口同步</span><span id="fpState">已连接</span></div></div>`;
    }
    function fmtClock(frames, fps) {
      const f = Math.max(0, Number(frames) || 0) / Math.max(1, fps || 30);
      const m = Math.floor(f / 60), s = Math.floor(f % 60), cs = Math.floor((f % 1) * 100);
      return String(m).padStart(2, '0') + ':' + String(s).padStart(2, '0') + '.' + String(cs).padStart(2, '0');
    }
    function wireFloating(win, mode) {
      const doc = win.document;
      const on = (el, ev, fn) => { if (!el) return; el.addEventListener(ev, fn); floating.cleanup.push(() => { try { el.removeEventListener(ev, fn); } catch (_) {} }); };
      on(doc, 'click', (e) => {
        const b = e.target.closest('[data-fp]'); if (!b) return;
        const act = b.dataset.fp;
        if (act === 'close') { closeFloating(); return; }
        if (act === 'fullscreen') { try { doc.documentElement.requestFullscreen?.().catch?.(() => {}); } catch (_) {} return; }
        if (S.playing && act === 'toggle') { MW.pause(); return; }
        if (act === 'toggle') { MW.togglePlay(); return; }
        if (act === 'prev') { MW.pause(); MW.gotoSeg(-1); return; }
        if (act === 'next') { MW.pause(); MW.gotoSeg(1); return; }
      });
      const tl = doc.getElementById('fpTimeline');
      const seekAt = (e) => {
        if (!tl || !S.tl) return;
        const r = tl.getBoundingClientRect();
        const ratio = clamp((e.clientX - r.left) / Math.max(1, r.width), 0, 1);
        MW.seekFrame(Math.round(ratio * Math.max(0, (S.tl.totalFrames || 1) - 1)));
      };
      on(tl, 'pointerdown', (e) => { try { tl.setPointerCapture(e.pointerId); } catch (_) {} seekAt(e); });
      on(tl, 'pointermove', (e) => { if (e.buttons & 1) seekAt(e); });
      on(win, 'pagehide', () => { if (floating.win === win) cleanupFloating(); });
    }
    function drawFloating(doc, srcCanvas) {
      const pv = doc.getElementById('fpPreview');
      if (pv) {
        const ctx = pv.getContext('2d');
        ctx.fillStyle = '#050607'; ctx.fillRect(0, 0, pv.width, pv.height);
        if (srcCanvas && srcCanvas.width) {
          const r = Math.min(pv.width / srcCanvas.width, pv.height / srcCanvas.height);
          const dw = srcCanvas.width * r, dh = srcCanvas.height * r;
          ctx.imageSmoothingEnabled = true;
          ctx.drawImage(srcCanvas, (pv.width - dw) / 2, (pv.height - dh) / 2, dw, dh);
        }
      }
      const tl = doc.getElementById('fpTimeline');
      const fps = (S.tl && S.tl.fps) || 30;
      const total = Math.max(1, (S.tl && S.tl.totalFrames) || 1);
      if (tl) {
        const g = tl.getContext('2d'), w = tl.width, h = tl.height;
        g.clearRect(0, 0, w, h);
        g.fillStyle = '#0e1218'; g.fillRect(0, 0, w, h);
        // 刻度背景
        g.fillStyle = '#151b24';
        const step = total > 3000 ? 300 : total > 900 ? 90 : total > 300 ? 30 : 10;
        for (let f = 0; f < total; f += step) { const x = f / total * w; g.fillRect(x, 0, 1, h); }
        // 片段条
        const segs = (S.tl && S.tl.segments) || [];
        for (const s of segs) {
          if (!(s.frames > 0)) continue;
          const x = s.start / total * w, sw = Math.max(1, s.frames / total * w);
          const hasDlg = !!s.dialogue;
          const isCur = s.line === S.selection.line;
          g.fillStyle = hasDlg ? (isCur ? '#2f8fe0' : '#27506f') : (isCur ? '#3e4c60' : '#27313e');
          g.fillRect(x, 16, sw, 34);
          if (sw > 2) { g.fillStyle = hasDlg ? '#7fc0f0' : '#56667a'; g.fillRect(x, 50, sw, 3); }
          if (s.chapter) { g.fillStyle = 'rgba(228,180,95,.5)'; g.fillRect(x, 12, 1, 42); }
        }
        // 当前句
        const seg = MW.segAt ? MW.segAt(S.time) : null;
        if (seg && seg.frames > 0) {
          const x = seg.start / total * w, sw = Math.max(1, seg.frames / total * w);
          g.strokeStyle = 'rgba(255,255,255,.55)'; g.lineWidth = 1; g.strokeRect(x + .5, 16.5, Math.max(1, sw - 1), 38);
        }
        // 播放头
        const px = clamp(S.time / total, 0, 1) * w;
        g.fillStyle = '#ffb454'; g.fillRect(px - 1, 6, 2, 62);
        g.beginPath(); g.moveTo(px - 5, 6); g.lineTo(px + 5, 6); g.lineTo(px, 14); g.closePath(); g.fill();
        // 文字刻度
        g.fillStyle = '#8a95a6'; g.font = '11px "Microsoft YaHei",sans-serif'; g.textBaseline = 'bottom';
        for (let f = 0; f <= total; f += step * 4) { const x = Math.min(w - 34, f / total * w + 3); g.fillText(fmtClock(f, fps).slice(0, 5), x, h - 6); }
        g.fillStyle = '#667182'; g.textBaseline = 'top';
        if (S.selection.line) g.fillText('选中：第 ' + S.selection.line + ' 行', 8, 20);
      }
      const elLine = doc.getElementById('fpLine'), elTime = doc.getElementById('fpTime'), elNow = doc.getElementById('fpNow'), elPlay = doc.getElementById('fpPlay'), elState = doc.getElementById('fpState');
      const seg = MW.segAt ? MW.segAt(S.time) : null;
      if (elLine) elLine.textContent = seg ? (seg.label || ('第 ' + seg.line + ' 行')) : '暂无画面';
      if (elTime) elTime.textContent = fmtClock(S.time, fps) + ' / ' + fmtClock(total, fps);
      if (elNow) elNow.textContent = seg && seg.dialogue ? (seg.dialogue.text || '').replace(/\s+/g, ' ').slice(0, 60) : '';
      if (elPlay) elPlay.textContent = S.playing ? '⏸' : '▶';
      if (elState) elState.textContent = S.playing ? '播放中' : '已暂停 · 与主窗口同步';
    }
    function cleanupFloating() {
      cancelAnimationFrame(floating.raf); floating.raf = 0;
      for (const off of floating.cleanup.splice(0)) { try { off(); } catch (_) {} }
      const win = floating.win; floating.win = null; floating.mode = ''; floating.lastTs = 0;
      if (win && !win.closed) { try { win.close(); } catch (_) {} }
      updateToolbar();
    }
    function closeFloating() { cleanupFloating(); }
    function startFloatingLoop(win) {
      const tick = (ts) => {
        if (floating.win !== win || win.closed) { if (floating.win === win) cleanupFloating(); return; }
        if (!floating.lastTs || ts - floating.lastTs >= 33) {
          floating.lastTs = ts;
          try {
            const doc = win.document;
            const src = document.getElementById('stageCanvas');
            drawFloating(doc, src);
          } catch (_) {}
        }
        floating.raf = requestAnimationFrame(tick);
      };
      floating.raf = requestAnimationFrame(tick);
    }
    async function pickSecondScreen() {
      if (!('getScreenDetails' in window)) return null;
      try {
        const sd = await window.getScreenDetails();
        const list = sd.screens || [];
        const cur = sd.currentScreen || window.screen;
        return list.find((s) => s !== cur) || list.find((s) => s !== window.screen) || null;
      } catch (_) { return null; }
    }
    async function tryPiP() {
      if (!(window.documentPictureInPicture && typeof window.documentPictureInPicture.requestWindow === 'function')) return '';
      try {
        const pw = await window.documentPictureInPicture.requestWindow({ width: 1180, height: 760 });
        pw.document.title = '摸工坊 · 副屏工作区';
        pw.document.head.innerHTML = '<meta charset="utf-8"><style>' + FLOAT_CSS + '</style>';
        pw.document.body.innerHTML = floatBody();
        floating.win = pw; floating.mode = 'pip';
        wireFloating(pw, 'pip'); startFloatingLoop(pw); updateToolbar();
        MW.toast('副屏工作区已打开（置顶浮窗）：可直接拖到第二显示器', 'ok', 2400);
        return 'pip';
      } catch (_) { return ''; }
    }
    function openPopupWindow() {
      // 必须在用户点击的同步激活期内调用，不能先 await 屏幕权限或 PiP。
      const w = 1180, h = 760;
      const left = Math.round(Math.max(0, (window.screenX ?? 60) + 48));
      const top = Math.round(Math.max(0, (window.screenY ?? 60) + 48));
      let pw = null;
      try {
        pw = window.open('', 'mwStageFloating', `popup=yes,width=${w},height=${h},left=${left},top=${top}`);
      } catch (_) { pw = null; }
      if (!pw) return null;
      try {
        pw.document.open();
        pw.document.write('<!doctype html><html><head><meta charset="utf-8"><title>摸工坊 · 副屏工作区</title><style>' + FLOAT_CSS + '</style></head><body>' + floatBody() + '</body></html>');
        pw.document.close();
      } catch (_) { try { pw.close(); } catch (__) {} return null; }
      floating.win = pw; floating.mode = 'window';
      try { pw.focus(); } catch (_) {}
      wireFloating(pw, 'window'); startFloatingLoop(pw); updateToolbar();
      return pw;
    }
    async function openFloating(prefer) {
      if (floating.win && !floating.win.closed) { closeFloating(); return 'closed'; }
      if (prefer === 'pip') {
        const r = await tryPiP();
        if (r) return r;
      }
      // 浏览器版：直接同步开独立 OS 窗口，最稳且可由系统拖到第二显示器；
      // 桌面壳（Tauri 拒绝 window.open）返回 null 时，再尝试 Document PiP 置顶浮窗。
      const pw = openPopupWindow();
      if (pw) {
        let second = null;
        try {
          second = await pickSecondScreen();
          if (second && floating.win === pw) {
            const w = 1180, h = 760;
            const sx = Math.round((second.availLeft ?? second.left ?? 0) + Math.max(0, ((second.availWidth ?? second.width ?? 1280) - w) / 2));
            const sy = Math.round((second.availTop ?? second.top ?? 0) + Math.max(0, ((second.availHeight ?? second.height ?? 800) - h) / 2));
            pw.moveTo(sx, sy);
            pw.resizeTo(Math.min(w, second.availWidth || w), Math.min(h, second.availHeight || h));
          }
        } catch (_) {}
        MW.toast(second ? '副屏工作区已打开，并放到另一块显示器' : '副屏工作区已打开：可拖到第二显示器（预览 + 时间轴同步）', 'ok', 2400);
        return 'window';
      }
      if (prefer !== 'window') {
        const r = await tryPiP();
        if (r) return r;
      }
      MW.toast('副屏窗口被拦截，或当前桌面壳不允许新窗口；请用浏览器版或允许弹出窗口', 'warn', 2800);
      return '';
    }


    return { floatBody, fmtClock, wireFloating, drawFloating, cleanupFloating, closeFloating, startFloatingLoop, pickSecondScreen, tryPiP, openPopupWindow, openFloating };
  }

  MW.Features.Stage.createStageProFloat = createStageProFloat;
})();
