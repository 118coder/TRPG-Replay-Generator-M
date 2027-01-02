/* Layer: feature (timeline)
 * Responsibility: Add/edit video overlay modal dialog (`openAddVideo`).
 * Depends on: injected ctx from timeline.js controller.
 * Exposes: MW.Features.Timeline.createTimelineVideoDialog(ctx) -> { openAddVideo }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Timeline = MW.Features.Timeline || {};

  function createTimelineVideoDialog(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { clamp, esc, insertionPoint, videoAssetPrefsAsync, videoKeyScriptParams } = ctx;

    function openAddVideo(preferred='video.bg', existing='') {
      if (!MW.S.doc) return;
      if (MW.S.ui.previewDoc) return MW.toast('请先退出示例预览', 'warn');
      if (!MW.Perf) return MW.toast('演出台还没装好', 'warn');
      const fps = (MW.S.tl && MW.S.tl.fps) || 30;
      const modes = [['video.bg', '背景视频', '铺满背景，剧情照常继续'], ['video.play', '整屏播放', '占满画面，剧情停下来'], ['video.insert', '画中画', '角落里放一小块，剧情照常']];
      const scaleOpts = [['0.3', '小'], ['0.5', '中'], ['0.75', '大']];
      MW.Dialogs.open({
        title: '加视频', eyebrow: '时间轴',
        body: `<div class="form-grid">
          <div class="field"><label>怎么放</label><div class="seg seg-mini" id="vdMode" role="group" aria-label="视频方式">${modes.map(([id, n], i) => `<button data-vmode="${id}" class="${i === 0 ? 'active' : ''}" aria-pressed="${i === 0}">${n}</button>`).join('')}</div></div>
          <div class="field"><label for="vdFile">本地视频</label><input type="file" class="input" id="vdFile" accept=".mp4,.m4v,.webm,.mov,.mkv"></div>
          <div class="field"><label for="vdSrc">或用已有素材</label><input type="text" class="input" id="vdSrc" placeholder="选择素材或输入路径" list="vdList"><datalist id="vdList"></datalist></div>
          <div class="field"><label>时长（秒）</label><div class="row"><input type="number" class="input" id="vdSec" value="5" min="0.1" max="36000" step="0.1"><button class="btn small ghost" id="vdProbe" title="用 ffprobe 量一下视频多长">量一下</button></div></div>
          <div class="field" id="vdScaleWrap" hidden><label>画中画大小</label><div class="seg seg-mini" id="vdScale" role="group" aria-label="画中画大小">${scaleOpts.map(([v, n], i) => `<button data-vscale="${v}" class="${i === 1 ? 'active' : ''}" aria-pressed="${i === 1}">${n}</button>`).join('')}</div></div>
          <div class="field"><label>声音</label><div class="row"><input type="range" id="vdVol" min="0" max="100" step="5" value="0"><span class="val mono" id="vdVolVal">静音</span></div></div>
          <div class="field"><label>静音</label><label class="vd-mute"><input type="checkbox" id="vdMute"> 拖入时间轴后始终静音</label></div>
          <div class="field"><label for="vdLoopMode">循环方式</label><select class="select" id="vdLoopMode"><option value="0">不循环（播一遍）</option><option value="1">从头循环</option><option value="2">倒退循环（播完倒放再正放）</option></select></div>
        </div>
        <div class="form-grid"><div class="field"><label for="vdIn">素材入点（秒）</label><input class="input" type="number" id="vdIn" value="0" min="0" step="0.1"></div>
        <div class="field"><label for="vdRate">播放速度</label><select class="select" id="vdRate">${[.25,.5,.75,1,1.25,1.5,2,3,4].map(n=>`<option value="${n}" ${n===1?'selected':''}>${n}×</option>`).join('')}</select></div></div>
        <div class="form-note" id="vdNote">背景视频不占剧情时间；整屏视频会占时间（剧情停下等它播完）；画中画也不占。</div>
        <div class="form-note" id="vdLoopNote" style="margin-top:6px">不循环=播一遍；从头循环=播完从头重播；倒退循环=播到末尾倒放再正放往复。选循环后片段可在时间轴上无限拉长。</div>`,
        footer: '<div class="right"><button class="btn ghost" data-close="1">取消</button><button class="btn primary" id="vdOk">插入视频</button></div>',
        mount(box) {
          let mode = 'video.bg', loopMode = '1', scale = '0.5', mute = false;
          const $ = (s) => box.querySelector(s);
          const sec = $('#vdSec'), vol = $('#vdVol'), volVal = $('#vdVolVal');
          const source = $('#vdSrc'), fileInput = $('#vdFile'), ok = $('#vdOk');
          const loopSel = $('#vdLoopMode'), muteBox = $('#vdMute');
          source.value=existing;
          const applyPrefs = (prefs) => {
            if (!prefs) return;
            loopMode = prefs.loop; mute = !!prefs.mute;
            loopSel.value = loopMode;
            muteBox.checked = mute;
          };
          const prefsFor = async (p) => {
            if (!p) return;
            const prefs = await videoAssetPrefsAsync(p, String(p).split(/[\/]/).pop());
            if (source.value.trim() === p || (!source.value.trim() && !fileInput.files[0])) applyPrefs(prefs);
          };
          prefsFor(existing);
          source.addEventListener('change', () => prefsFor(source.value.trim()));
          let loading = false;
          source.addEventListener('input', () => { fileInput.value = ''; });
          fileInput.onchange = () => {
            const file = fileInput.files[0];
            if (!file) return;
            source.value = '';
            const video = document.createElement('video');
            const url = URL.createObjectURL(file);
            const done = () => { video.removeAttribute('src'); video.load(); URL.revokeObjectURL(url); };
            video.preload = 'metadata';
            video.onloadedmetadata = () => { if (fileInput.files[0] === file && Number.isFinite(video.duration)) sec.value = String(Math.max(.1, Math.round(video.duration * 10) / 10)); done(); };
            video.onerror = () => { if (fileInput.files[0] === file) MW.toast('浏览器无法读取此编码，推荐 MP4（H.264）或 WebM', 'warn'); done(); };
            video.src = url;
          };
          const paintVol = () => { volVal.textContent = Number(vol.value) ? vol.value : '静音'; const p = Number(vol.value) + '%'; vol.style.setProperty('--fill', p); };
          paintVol();
          vol.oninput = paintVol;
          box.querySelectorAll('[data-vmode]').forEach((b) => b.onclick = () => {
            mode = b.dataset.vmode;
            box.querySelectorAll('[data-vmode]').forEach((x) => { const on = x === b; x.classList.toggle('active', on); x.setAttribute('aria-pressed', on); });
            $('#vdScaleWrap').hidden = mode !== 'video.insert';
            $('#vdNote').textContent = mode === 'video.play'
              ? '整屏视频插在当前句前，剧情顺延；背景和画中画则从播放头精确开始。'
              : mode === 'video.bg' ? '背景视频不占剧情时间，剧情照常往下走；可以循环。' : '画中画不占剧情时间，放在画面角落，剧情照常。';
          });
          box.querySelectorAll('[data-vscale]').forEach((b) => b.onclick = () => {
            scale = b.dataset.vscale;
            box.querySelectorAll('[data-vscale]').forEach((x) => { const on = x === b; x.classList.toggle('active', on); x.setAttribute('aria-pressed', on); });
          });
          loopSel.onchange = () => { loopMode = loopSel.value; };
          muteBox.onchange = () => { mute = !!muteBox.checked; if (mute) { vol.value = '0'; paintVol(); } };
          box.querySelector(`[data-vmode="${modes.some(([k])=>k===preferred)?preferred:'video.bg'}"]`)?.click();
          // 工程目录里的视频列出来当候选
          MW.api.perfVideos().then((r) => {
            const list = r.videos || [];
            $('#vdList').innerHTML = list.map((v) => `<option value="${esc(v.path)}">${esc(v.name)}${v.mb != null ? ' · ' + v.mb + ' MB' : ''}</option>`).join('');
          }).catch(() => {});
          $('#vdProbe').onclick = async () => {
            const src = $('#vdSrc').value.trim();
            if (!src) return MW.toast('先选视频', 'warn');
            try {
              const r = await MW.api.perfProbe(src, fps);
              if (r.seconds) { sec.value = String(Math.round(r.seconds * 10) / 10); MW.toast(`视频长 ${r.seconds.toFixed(1)} 秒`, 'ok'); }
              else MW.toast(r.available ? '量不出时长，按填的秒数来' : '没有 ffprobe，按填的秒数来', 'warn', 2600);
            } catch (e) { MW.toast(e.message, 'err'); }
          };
          ok.onclick = async () => {
            if (loading) return;
            let src = source.value.trim();
            const file = fileInput.files[0];
            const seconds = Number(sec.value);
            if (!src && !file) return MW.toast('先选视频文件', 'warn');
            if (!Number.isFinite(seconds) || seconds < .1 || seconds > 36000) return MW.toast('请填写 0.1 到 36000 秒', 'warn');
            const doc = MW.S.doc, head=MW.S.time, selection=MW.S.selection.line;
            MW.pause();
            loading = true; ok.disabled = true;
            try {
              if (file) {
                ok.textContent = '正在复制视频…';
                src = await MW.VideoLibrary.upload(file);
                fileInput.value = ''; source.value = src;
              }
              if (!ok.isConnected || !box.closest('.open') || MW.S.doc !== doc) return;
              const params = { src, in:String(clamp(Number($('#vdIn').value),0,36000)), rate:$('#vdRate').value, dur: String(Math.max(1, Math.round(seconds * fps))), loop: loopMode, volume: mute ? '0' : String(Number(vol.value)) };
              if (mute) params.mute = '1';
              if (mode === 'video.insert') Object.assign(params, { scale, x:'1500', y:'300' });
              // 视频资产在普通模式视频页保存过「超级键」时，新插入的引用自动带上同一套抠像参数。
              try {
                let videos = MW.VideoLibrary?.videos?.() || [];
                const findVideo = (list) => list.find(v => v.path === src) || list.find(v => v.name === String(src).split(/[\/]/).pop());
                let asset = findVideo(videos);
                if (!asset) {
                  const r = await MW.api.perfVideos();
                  videos = r.videos || [];
                  asset = findVideo(videos);
                }
                Object.assign(params, videoKeyScriptParams(asset?.superkey));
              } catch (_) {}
              const stmts=MW.S.tl.stmts;
              const main=stmts.filter(s=>s.block==null && s.advances && s.frames>0 && s.start<=head).at(-1);
              const block=MW.S.tl.blocks?.find(b=>!b.background && b.start<=head && head<b.end);
              // 三种视频都按播放头定位：挂在当前主线片段之后，用偏移时间落进它内部（内核会把等待/剧情段
              // 在视频处切开再续上，不再依赖可能过期的 selection，也不会把第二次插入甩到时间轴末尾）。
              let at;
              if (block) {
                at=block.firstLine; params.at=String(Math.max(0,head-block.start));
              } else if (main) {
                const off=Math.max(0,head-main.start);
                params.at=String(off);
                if (off===0) {
                  // 播放头正好在主线片段开头：插到该片段（连同它前面的 <at> 排程）之前，
                  // 偏移 0 的定时视频才会从这一刻开始，而不是被排到该片段结束之后。
                  let beforeLine=main.line;
                  while(beforeLine>1 && /^\s*<at>:/i.test(MW.getLine(beforeLine-1)||'')) beforeLine--;
                  at=Math.max(0,beforeLine-1);
                } else at=main.line;
              } else {
                const ip=insertionPoint(head);
                at=Math.max(0,ip.beforeLine-1); params.at=String(Math.max(0,head));
              }
              const { line } = await MW.api.perfRender(mode, params);
              if (!ok.isConnected || !box.closest('.open') || MW.S.doc!==doc) return;
              MW.Dialogs.close();
              await MW.mutateScript(a=>{a.splice(at,0,line)},'加视频',{select:at+1});
              const inserted=MW.stmtOfLine(at+1);MW.selectLine(at+1);
              if(MW.S.mode==='stage') MW.Perf.editLine(at+1);
              if(MW.S.mode==='avg') MW.AVG.enter();
              MW.toast(inserted ? '已插入视频 · Ctrl+Z 可撤销' : '没有插入视频', inserted ? 'ok' : 'warn');
            } catch (e) { MW.toast(e.message, 'warn'); }
            finally { loading = false; ok.disabled = false; ok.textContent = '插入视频'; }
          };
        },
      });
    }

    return { openAddVideo };
  }

  MW.Features.Timeline.createTimelineVideoDialog = createTimelineVideoDialog;
})();
