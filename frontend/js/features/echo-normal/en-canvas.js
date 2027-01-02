/* Layer: feature (echonormal)
 * Responsibility: Interactive canvas HTML, fit/restore snapshots, undo guard, and bottom variant footer bar.
 * Depends on: injected ctx from echo-normal.js controller.
 * Exposes: MW.Features.EchoNormal.createCanvasView(ctx) -> { canvasHTML, fitSnapshot, clearFitRestore, bindFitUndoGuard, fitCanvasObject, restoreFitCanvas, footerHTML }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createCanvasView(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, CanvasFit, ECHO_BG_SOLID, ECHO_EMPTY_KEYS, IPW_COLORS, IPW_HELP, MEDIA_DEFAULTS, NEW_BUTTONS,
      S, TYPE_META, esc, icon, ipwDots, vec, activeTab, bubbleGeometry,
      canvasObjBox, canvasTarget, displayImage, fixedMedia, ipwHTML, positioned, previewContent, render,
      charsRows, patchMedia, videoFooterHTML,
    } = ctx;

    function canvasHTML() {
      const W = (MW.S.tl && MW.S.tl.width) || 1920;
      const H = (MW.S.tl && MW.S.tl.height) || 1080;
      const obj = canvasTarget();
      const fixed = fixedMedia();
      const t = activeTab();
      const scale = obj && obj.args.scale != null ? Number(obj.args.scale) : 1;
      const isCharPage = !!(t && t.kind === 'char' && S.selDiff);
      // 固定预览层：回声 MDFPreviewCanvas.update_empty_canvas，先绘在底层，当前选中媒体叠在其上
      const fixedLayers = fixed.map((fm) => canvasObjBox(fm, ` data-fixed-preview="${esc(fm.name)}"`, 'cv-fixed'));
      const box = obj ? canvasObjBox(obj, isCharPage ? ' data-echo-layer="Am1"' : '') : '';
      // 角色页：官方 CTBPreviewCanvas 会叠一层默认气泡
      let bubbleBox = '';
      if (isCharPage) {
        const row = charsRows().find((r) => r.Name === t.name && (r.Subtype || 'default') === S.selDiff.diff);
        const rawBubble = row && row.Bubble && row.Bubble !== 'NA' ? String(row.Bubble) : '';
        // 回声角色表 Bubble 可写 'ChatWindow:key'，预览取 ':' 前的媒体名。
        const bm = rawBubble ? S.media.find((m) => m.name === rawBubble.split(':')[0]) : null;
        if (bm) {
          const bp=vec(positioned(bm).args.pos)||[0,0];
          const bs = bm.args.scale != null ? Number(bm.args.scale) : 1;
          bubbleBox = `<div class="cv-obj en-char-bubble" data-echo-layer="Bb" style="left:${bp[0]}px;top:${bp[1]}px;transform:${bubbleGeometry(bm)?'none':`scale(${bs})`}">
            ${previewContent(bm)}<i class="h tl"></i><i class="h tr"></i><i class="h bl"></i><i class="h br"></i></div>`;
        }
      }
      // 回声 CTBPreviewCanvas.preview：按 config.zorder 逐层绘制 Am1（立绘）与 Bb（默认气泡），
      // 不是固定「气泡在下、立绘在上」。普通模式与后续模式共用 EchoOrder。
      const previewOrder = isCharPage ? (MW.EchoOrder?.previewLayers ? MW.EchoOrder.previewLayers(MW.S.doc) : ['char', 'bubble']) : [];
      const stageLayers = [...fixedLayers];
      if (isCharPage) {
        for (const kind of previewOrder) {
          if (kind === 'char' && box) stageLayers.push(box);
          else if (kind === 'bubble' && bubbleBox) stageLayers.push(bubbleBox);
        }
      } else if (box) stageLayers.push(box);
      const isAudioObj = !!(obj && (obj.type === 'Audio' || obj.type === 'BGM'));
      if (isAudioObj) {
        const playingThis = !!(st.previewAudio && !st.previewAudio.paused && !st.previewAudio.ended);
        const srcPath = String(obj.args?.filepath || obj.args?.audio || '（未设置文件）');
        const vol = obj.args?.volume != null ? obj.args.volume : 1;
        const loopTxt = obj.type === 'BGM' ? (obj.args?.loop !== false ? ' · 循环播放' : ' · 单次播放') : '';
        return `<div class="en-canvas ${S.canvasFull ? 'full' : ''}" id="enCanvas">
          <div class="cv-viewport" id="cvViewport">
            <div class="cv-audio-panel">
              <div class="cv-audio-ico">${icon(obj.type === 'BGM' ? 'music' : 'volume')}</div>
              <div class="cv-audio-name" title="${esc(obj.name)}">${esc(obj.name)}</div>
              <div class="cv-audio-meta" title="${esc(srcPath)}">${esc(srcPath)}</div>
              <div class="cv-audio-meta">${obj.type === 'BGM' ? '背景音乐' : '音效'} · 音量 ${esc(String(vol))}${loopTxt}</div>
              <div class="cv-audio-actions">
                <button type="button" class="primary" data-act="preview">${icon('play')}试听</button>
                <button type="button" data-act="stopPreview">${icon('pause')}${playingThis ? '停止' : '静音/停止'}</button>
              </div>
            </div>
          </div>
          <div class="cv-hint">${fixedLayers.length ? `已固定预览 · Ctrl+Alt+Q 解除 · ` : ''}双击左侧音频卡片也可快速试听 · 再双击停止所有播放</div>
          <div class="cv-zoom">${obj.type === 'BGM' ? 'BGM' : 'SFX'}</div>
        </div>`;
      }
      const emptyMsg = isCharPage ? '该差分暂未绑定立绘或气泡' : '选一个材料后在此预览';
      const hint = (obj || fixedLayers.length)
        ? `${S.pickPos && obj ? '在画布上点一下设置位置（Esc 取消）' : fixedLayers.length ? '已固定预览 · Ctrl+Alt+Q 解除' : '拖彩色点调位置 · Ctrl+Alt+E 固定预览'} · Tab 全屏${S.canvasFull ? '（再按退出）' : ''}`
        : '1920×1080 舞台';
      return `<div class="en-canvas ${S.pickPos ? 'picking' : ''} ${S.canvasFull ? 'full' : ''}" id="enCanvas">
        <div class="cv-viewport" id="cvViewport">
          <div class="cv-inner" id="cvInner" style="width:${W}px;height:${H}px">
            <div class="cv-grid"></div>
            ${stageLayers.join('\n          ')}
            ${ipwHTML(obj)}
          </div>
          ${obj || bubbleBox || fixedLayers.length ? '' : `<div class="cv-empty">${emptyMsg}</div>`}
        </div>
        <div class="cv-hint">${hint}</div>
        <div class="cv-zoom">${W}×${H}${obj ? ` · ${Math.round(scale * 100)}%` : ''}</div>
        ${obj && ipwDots(obj).length ? `<div class="ipw-legend">${ipwDots(obj).filter((d, i, arr) => arr.findIndex((x) => x.color === d.color) === i).map((d) => `<span><i style="background:${IPW_COLORS[d.color]}"></i>${IPW_HELP[d.color]}</span>`).join('')}</div>` : ''}
      </div>`;
    }

    /* 媒体画布“适配画布大小”：PR“设为缩放大小” / AE“适应复合”语义。
       contain 等比缩放公式：Math.min(W / iw, H / ih)，缩放后居中；旧 height + bottom 锚点模式按底部中心/居中适配。
       cover（“填充画布大小”）等比缩放到铺满画布并居中，超出部分裁切。
       数学实现在 domain/canvas-fit.js。适配前的 pos/scale 只记在会话状态 S.fitRestore，不写工程；撤销后清空。 */
    function fitSnapshot(obj) {
      const a = obj.args || {};
      const defaults = MEDIA_DEFAULTS[obj.type] || [];
      const defVal = (key) => (defaults.find(([k]) => k === key) || [])[1];
      const defPos = defVal('pos');
      const defScale = defVal('scale');
      const pos = Array.isArray(a.pos) && a.pos.length >= 2
        ? a.pos.slice(0, 2).map(Number)
        : (Array.isArray(defPos) ? defPos.slice() : [0, 0]);
      const scale = a.scale != null && Number.isFinite(Number(a.scale))
        ? Number(a.scale)
        : (Number.isFinite(Number(defScale)) ? Number(defScale) : 1);
      return { pos, scale };
    }
    function clearFitRestore() {
      S.fitRestore = {};
      if (S.menu) {
        S.menu = null;
        if (st.root && S.ready && MW.S.mode === 'normal') render();
      }
    }
    function bindFitUndoGuard() {
      if (typeof MW.undo !== 'function' || MW.undo.__mwFitGuard) return;
      const orig = MW.undo;
      const wrapped = function () {
        const before = MW.S.undo ? MW.S.undo.length : 0;
        const result = orig.apply(this, arguments);
        const after = MW.S.undo ? MW.S.undo.length : 0;
        if (after < before) clearFitRestore();
        return result;
      };
      wrapped.__mwFitGuard = true;
      MW.undo = wrapped;
    }
    async function fitCanvasObject(mode = 'contain') {
      const coverMode = mode === 'cover';
      const fitLabel = coverMode ? '填充画布大小' : '适配画布大小';
      const doneLabel = coverMode ? '已填充画布大小' : '已适配画布大小';
      const obj = canvasTarget();
      if (!obj) return;
      const a = obj.args || {};
      const ty = obj.type;
      const fitTypes = ['Animation', 'Sprite', 'Background', 'Bubble', 'Balloon', 'DynamicBubble'];
      if (!fitTypes.includes(ty)) return MW.toast('当前对象不是可适配的图片','warn');
      const W = (MW.S.tl && MW.S.tl.width) || 1920;
      const H = (MW.S.tl && MW.S.tl.height) || 1080;
      const source = String(a.filepath || a.image || '').trim();
      const low = source.toLowerCase();
      const stageSized = ['Bubble', 'Balloon', 'DynamicBubble', 'Background'].includes(ty)
        && (!source || MW.isBuiltinMedia?.(source) || /^bg:/i.test(source));
      const commit = (patch) => {
        const prev = fitSnapshot(obj);
        const ok = patchMedia(obj.name, patch, fitLabel);
        if (ok) S.fitRestore[obj.name] = prev;
        return ok;
      };
      if (stageSized) {
        if (commit({ pos: [0, 0], scale: 1 })) MW.toast(doneLabel,'ok',1400);
        return;
      }
      let iw = 0, ih = 0;
      const shown = st.root && st.root.querySelector('#cvInner .cv-obj:not(.cv-fixed) img');
      if (shown && shown.naturalWidth > 0 && shown.naturalHeight > 0) {
        iw = shown.naturalWidth; ih = shown.naturalHeight;
      }
      if ((!iw || !ih) && source && !MW.isBuiltinMedia?.(source)) {
        const rec = MW.Stage?.compositeTools?.getImage?.(source);
        if (rec?.img?.naturalWidth) { iw = rec.img.naturalWidth; ih = rec.img.naturalHeight; }
      }
      if ((!iw || !ih) && source && !MW.isBuiltinMedia?.(source)) {
        const loaded = await new Promise((resolve) => {
          const img = new Image();
          img.onload = () => resolve([img.naturalWidth || 0, img.naturalHeight || 0]);
          img.onerror = () => resolve(null);
          const shownPath = displayImage(source, S.selDiff) || source;
          img.src = MW.assetURL?.(shownPath) || shownPath;
        });
        if (loaded) { iw = loaded[0]; ih = loaded[1]; }
      }
      if (!(iw > 0 && ih > 0)) {
        if (ty === 'Background' && (ECHO_BG_SOLID[low] || ECHO_EMPTY_KEYS.has(low))) {
          if (commit({ pos: [0, 0], scale: 1 })) MW.toast(doneLabel,'ok',1400);
          return;
        }
        return MW.toast('找不到图片尺寸，无法适配画布','warn');
      }
      let fit;
      if (coverMode) fit = CanvasFit.cover(W, H, iw, ih);
      else if (CanvasFit.usesHeightAnchor(a, ty)) fit = CanvasFit.heightAnchor(W, H, a.height, iw, ih);
      else fit = CanvasFit.contain(W, H, iw, ih);
      if (commit({ pos: fit.pos, scale: fit.scale })) MW.toast(doneLabel,'ok',1400);
    }
    async function restoreFitCanvas() {
      const obj = canvasTarget();
      if (!obj) return;
      const saved = S.fitRestore[obj.name];
      if (!saved) return MW.toast('没有可恢复的适配前位置','warn');
      const patch = {};
      if (Array.isArray(saved.pos)) patch.pos = saved.pos.slice(0, 2);
      if (saved.scale != null) patch.scale = saved.scale;
      if (!Object.keys(patch).length) return;
      if (patchMedia(obj.name, patch, '恢复适配前位置')) {
        delete S.fitRestore[obj.name];
        MW.toast('已恢复适配前位置','ok',1400);
      }
    }


    /* ---------------- 底部：变体条 ---------------- */
    function footerHTML(t) {
      if (t.type === 'Video') return videoFooterHTML();
      if (t.kind === 'char') {
        // 对标回声工坊：底部只保留【角色差分】（新增差分）；插入/复制/删除等都在右键菜单。
        return `<footer class="en-actions en-newbar en-diffbar">
          <button class="variant" data-act="newDiff" title="角色差分：新增一个立绘 / 气泡 / 语音差分">${icon('user')}角色差分</button>
        </footer>`;
      }
      // 音频页底部：保留【音效】【背景音乐】两个新增入口 + 音效魔术师；删除/复制走右键菜单。
      if (t.type === 'Audio') {
        const list = NEW_BUTTONS.Audio || [{ t: 'Audio', n: '音效' }, { t: 'BGM', n: '背景音乐' }];
        return `<footer class="en-actions en-newbar">
          ${list.map((v) => `<button class="variant" data-newmedia="${v.t}" data-name="${esc(v.n)}"
            title="${v.t==='Spine'?'导入骨骼、图集和贴图，选择动作差分':'左键选择本机文件导入；右键从文件批量新增'}">${icon(v.t==='Spine'?'layers':(TYPE_META[v.t] || {}).icon || 'plus')}${esc(v.n)}</button>`).join('')}
          <button class="variant primary" data-act="openSoundStudio" title="打开音效魔术师，按对白范围设置变声与节奏音">${icon('sliders-horizontal')}音效魔术师</button>
          <span class="sp"></span>
          <span class="status">${S.sel ? '已选：' + esc(S.sel.name) : '未选音频'}</span>
        </footer>`;
      }
      const list = NEW_BUTTONS[t.type] || [];
      return `<footer class="en-actions en-newbar">
        ${list.length ? list.map((v) => `<button class="variant" data-newmedia="${v.t}" data-name="${esc(v.n)}"
          title="${v.t==='Spine'?'导入骨骼、图集和贴图，选择动作差分':v.t==='Live2D'?'导入 Cubism .model3.json / .moc3 及贴图（PurismCore 开源驱动）':'左键选择本机文件导入；右键从文件批量新增'}">${icon((v.t==='Spine'||v.t==='Live2D')?'layers':(TYPE_META[v.t] || {}).icon || 'plus')}${esc(v.n)}</button>`).join('') : '<span class="en-newlabel">新增</span>'}
        <span class="sp"></span>
        ${t.type==='Animation'&&MW.Spine.is(S.sel?.args.filepath)?'<button class="btn small" data-sp-edit>切换差分</button>':''}
        ${t.type==='Animation'&&MW.Live2D?.is(S.sel?.args.filepath)?'<button class="btn small" data-l2d-edit>切换差分/参数</button>':''}
        <span class="status">${S.sel ? '已选：' + esc(S.sel.name) : '未选材料'}</span>
      </footer>`;
    }


    return { canvasHTML, fitSnapshot, clearFitRestore, bindFitUndoGuard, fitCanvasObject, restoreFitCanvas, footerHTML };
  }

  MW.Features.EchoNormal.createCanvasView = createCanvasView;
})();
