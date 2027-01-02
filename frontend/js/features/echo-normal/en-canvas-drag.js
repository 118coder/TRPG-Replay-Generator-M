/* Layer: feature (echonormal)
 * Responsibility: Canvas pointer drag/resize handling, `refreshCanvasOnly`, refocus helper, and tab/card/canvas context menus.
 * Depends on: injected ctx from echo-normal.js controller.
 * Exposes: MW.Features.EchoNormal.createCanvasDrag(ctx) -> { refocus, refreshCanvasOnly, bindCanvas, onDragMove, onDragEnd, menuItem, openTabMenu, openCardMenu, openCanvasMenu, lineOrOne, openSoundStudioWithAudio }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createCanvasDrag(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, S, Folders, activeTab, canvasHTML, act, audioMagicFor, canvasTarget, closeTab, ipwBoxCorner, ipwBoxCornerPatch, ipwDots, ipwPatch, patchMedia, pickNewTab, positioned, render, vec, IPW_HELP } = ctx;
    // 画布拖拽状态：原 echo-normal.js 工厂级 let drag，拆分后仍需跨 handler 共享。
    let drag = null;

    function refocus(sel, pos) {
      const el = st.root.querySelector(sel);
      if (el) {
        el.focus();
        const s = Array.isArray(pos) && Number.isFinite(pos[0]) ? Math.min(pos[0], el.value.length) : el.value.length;
        const e = Array.isArray(pos) && Number.isFinite(pos[1]) ? Math.min(pos[1], el.value.length) : s;
        el.setSelectionRange(s, e);
      }
    }

    function refreshCanvasOnly() {
      if (!st.root) return;
      const old = st.root.querySelector('#enCanvas');
      if (!old) return;
      const tmp = document.createElement('div');
      tmp.innerHTML = canvasHTML();
      const fresh = tmp.firstElementChild;
      if (!fresh) return;
      old.replaceWith(fresh);
      MW.hydrateWildcardImgs?.(fresh);
      fresh.querySelectorAll('canvas[data-sp-path]').forEach(cv=>MW.SpineStudio.preview(cv,cv.dataset.spPath));
      fresh.querySelectorAll('canvas[data-l2d-path]').forEach(cv=>MW.Live2DStudio?.preview(cv,cv.dataset.l2dPath));
      fresh.querySelectorAll('canvas[data-en-prop]').forEach((cv) => {
        try { MW.Stage.propThumb(cv, cv.dataset.enProp); } catch (e) { /* 单张缩略图失败不影响画布 */ }
      });
      fresh.querySelectorAll('canvas[data-en-bg]').forEach((cv) => {
        try {
          const frame = MW.Stage.backgroundThumb(cv.dataset.enBg, cv.width, cv.height);
          cv.getContext('2d').drawImage(frame, 0, 0);
        } catch (e) { /* 忽略 */ }
      });
      if (S.ipwSel) {
        const dot = fresh.querySelector(`.ipw-dot[data-ipw="${String(S.ipwSel.id).replace(/"/g, '\\"')}"][data-p="${String(S.ipwSel.which).replace(/"/g, '\\"')}"]`);
        if (dot) dot.classList.add('selected'); else S.ipwSel = null;
      }
      bindCanvas();
    }

    let canvasResizeObserver;
    function bindCanvas() {
      canvasResizeObserver?.disconnect();
      const cv = st.root.querySelector('#enCanvas');
      if (!cv) return;
      cv.addEventListener('contextmenu', (e) => {
        e.preventDefault(); e.stopPropagation();
        openCanvasMenu(e);
      });
      const vp = cv.querySelector('#cvViewport');
      const inner = cv.querySelector('#cvInner');
      const W = (MW.S.tl && MW.S.tl.width) || 1920;
      const H = (MW.S.tl && MW.S.tl.height) || 1080;
      if (!vp || !inner) return;
      for(const cv of inner.querySelectorAll('[data-native-bubble]'))MW.Stage.paintNativeBubble(cv,JSON.parse(cv.dataset.nativeBubble));
      for(const cv of inner.querySelectorAll('canvas[data-dyn-bg]')){
        let lay=null;try{lay=JSON.parse(cv.dataset.dynLay||'null');}catch{}
        const rec=MW.Stage?.compositeTools?.getImage?.(cv.dataset.dynBg);
        if(lay&&rec?.ready&&rec.img&&MW.Stage?.paintDynamicSample)MW.Stage.paintDynamicSample(cv,rec.img,lay);
      }
      for(const layer of inner.querySelectorAll('.cv-bubble-text[data-type-plan]')){
        const b=JSON.parse(layer.dataset.typePlan),lines=[...layer.querySelectorAll(':scope > div')];
        b.text=lines.map(el=>el.textContent).join('\n');b.spans=[{text:b.text}];
        const canvas=document.createElement('canvas');
        // 外层已放在原点并应用旋转；画布只画本地的行框。
        Object.assign(b,{textX:0,textY:0,textRotate:0,w:b.fontSize*b.lineLimit,h:b.fontSize*b.lineDistance*b.lineNumEst});
        if(MW.Stage.paintBubbleSample(canvas,b)){
          canvas.setAttribute('aria-hidden','true');
          layer.querySelector('canvas')?.remove();layer.append(canvas);
        }else{
          layer.style.color=b.textColor;layer.style.fontFamily=MW.Stage.fontFamily(b.font);
          for(const line of lines)line.style.opacity='1';
        }
      }
      const fitCanvas=()=>{
        const fitted=MW.Coordinates.fit(vp.clientWidth,vp.clientHeight,W,H);
        inner.style.left=(vp.clientWidth-fitted.width)/2+'px';
        inner.style.top=(vp.clientHeight-fitted.height)/2+'px';
        inner.style.transform=`scale(${fitted.scale})`;
        // IPW 手柄/选框在画布内部，随画布缩放会缩到点不中；反缩放使其保持固定屏幕尺寸
        inner.style.setProperty('--ipw-inv-scale', String(1 / Math.max(0.05, fitted.scale)));
      };
      fitCanvas();canvasResizeObserver=new ResizeObserver(fitCanvas);canvasResizeObserver.observe(vp);
      const obj = canvasTarget();
      if (!obj) return;
      const toStage = (cx, cy) => (MW.Coordinates.fromClient(inner.getBoundingClientRect(),cx,cy,W,H)||[0,0]).map(Math.round);
      const objEl = cv.querySelector('.cv-obj:not(.cv-fixed)');
      cv.addEventListener('pointerdown', (e) => {
        if (e.button !== 0) return;
        if (S.pickPos || e.altKey) {
          const key = (S.pickPos && S.pickKey) || 'pos';
          const point=toStage(e.clientX,e.clientY);
          // 未显式写 mt_pos/ht_pos 的老工程还没有手柄，首次点选也必须从舞台转为局部坐标。
          const local=['mt_pos','mt_end','ht_pos'].includes(key)&&['Bubble','Balloon','DynamicBubble'].includes(obj.type);
          const handle=ipwDots(obj).find(d=>d.fields?.includes(key))||
            (local?{mode:'point',fields:[key],offset:vec(obj.args.pos)||[0,0]}:null);
          const end=handle?.mode==='pair'&&handle.fields[1]===key;
          const patch=handle?ipwPatch(handle,end?'p2':'p1',end?handle.p1:point,end?point:handle.p2,obj):{[key]:point};
          patchMedia(obj.name, patch, '设置位置');
          S.pickPos = false; S.pickKey = 'pos';
          render();
          return;
        }
        // 官方 IPW：命中彩色交互点优先
        const dotEl = e.target.closest && e.target.closest('.ipw-dot');
        if (dotEl) {
          e.preventDefault(); e.stopPropagation();
          const id = dotEl.dataset.ipw, which = dotEl.dataset.p;
          const def = ipwDots(obj).find((x) => x.id === id);
          if (!def) return;
          const base = def.mode === 'posScale' ? ipwBoxCorner(def, which) : (which === 'p1' ? def.p1 : (def.p2 || def.p1));
          S.ipwSel = { id, which };
          cv.querySelectorAll('.ipw-dot').forEach((x) => x.classList.remove('selected'));
          dotEl.classList.add('selected');
          drag = { kind: 'ipw', name: obj.name, obj, def, which, base: base.slice(), el: dotEl, p2: (def.p2 || base).slice() };
          return;
        }
        // 清空交互点选中
        if (S.ipwSel) { S.ipwSel = null; cv.querySelectorAll('.ipw-dot.selected').forEach((x) => x.classList.remove('selected')); }
        // 绿色选取框内部也可拖动移动整张图片（不必点到图像不透明像素）
        const onBox = !!(e.target.closest && e.target.closest('.ipw-box'));
        if (!objEl || !(onBox || e.target.closest('.cv-obj:not(.cv-fixed)'))) return;
        // 官方：字体/音频类没有 pos 字段，不能整体拖动；位置类通过橙色点编辑
        if (['Text', 'RichText', 'StrokeText', 'HPLabel', 'Audio', 'BGM'].includes(obj.type)) return;
        e.preventDefault();
        const p0=vec(positioned(obj).args.pos)||[0,0];
        drag = { kind: 'obj', name: obj.name, base: p0, start:toStage(e.clientX,e.clientY), el: objEl };
        objEl.classList.add('dragging');
      });
    }
    function onDragMove(e) {
      if (!drag) return;
      if (drag.kind === 'ipw') {

        // 以舞台坐标换算（复用与 bindCanvas 一致的缩放）
        const cv = st.root && st.root.querySelector('#enCanvas');
        const vp = cv && cv.querySelector('#cvViewport');
        if (!vp) return;
        const inner=cv.querySelector('#cvInner');
        const W=(MW.S.tl&&MW.S.tl.width)||1920,H=(MW.S.tl&&MW.S.tl.height)||1080;
        const mapped=MW.Coordinates.fromClient(inner.getBoundingClientRect(),e.clientX,e.clientY,W,H);
        if(!mapped)return;
        const np=mapped.map(Math.round);
        drag.el.style.left = np[0] + 'px'; drag.el.style.top = np[1] + 'px';
        const key=drag.def.fields?.[0];
        if(drag.which==='p1'&&(key==='mt_pos'||key==='ht_pos'||key?.startsWith('ht_pos['))){
          const index=key==='mt_pos'?'main':String(Math.max(0,drag.def.listIndex||0));
          const layer=inner.querySelector(`.cv-bubble-text[data-slot="${index}"]`);
          if(layer){
            const [x,y]=MW.Coordinates.localPoint(np,drag.def.offset||[0,0]);
            layer.style.left=x+'px';layer.style.top=y+'px';
          }
        }
        drag.now = np;
        return;
      }
      const inner=st.root.querySelector('#cvInner');if(!inner)return;
      const mapped=MW.Coordinates.fromClient(inner.getBoundingClientRect(),e.clientX,e.clientY,(MW.S.tl&&MW.S.tl.width)||1920,(MW.S.tl&&MW.S.tl.height)||1080);
      if(!mapped)return;
      const dx=Math.round(mapped[0]-drag.start[0]),dy=Math.round(mapped[1]-drag.start[1]);
      drag.now = [drag.base[0] + dx, drag.base[1] + dy];
      drag.el.style.left = drag.now[0] + 'px';
      drag.el.style.top = drag.now[1] + 'px';
    }
    function onDragEnd() {
      if (!drag) return;
      const d = drag;
      drag = null;
      if (d.el) d.el.classList.remove('dragging');
      if (d.kind === 'ipw' && d.now) {
        const p1 = d.which === 'p1' ? d.now : d.base;
        const p2 = d.which === 'p2' ? d.now : d.p2;
        const patch = d.def.mode === 'posScale'
          ? ipwBoxCornerPatch(d.def, d.which, d.now)
          : ipwPatch(d.def, d.which, p1, p2, d.obj);
        patchMedia(d.name, patch, '调整' + IPW_HELP[d.def.color]);
        return;
      }
      if (d.now) patchMedia(d.name, { pos: d.now }, '拖动位置');
    }

    /* ---------------- 右键菜单 ---------------- */
    function menuItem(label, action, opts = {}) {
      return { label, act: action, icon: opts.icon || '', kbd: opts.kbd || '', danger: !!opts.danger, action: () => act(action) };
    }
    function openTabMenu(e, tabId) {
      const idx = S.tabs.findIndex((x) => x.id === tabId);
      if (idx < 0) return;
      const hasOthers = S.tabs.length > 1;
      const hasRight = idx < S.tabs.length - 1;
      MW.showContext(e.clientX, e.clientY, [
        { label: '关闭此页签', icon: 'close', disabled: S.tabs.length <= 1, action: () => closeTab(tabId) },
        { label: '关闭其他页签', icon: 'close', disabled: !hasOthers, action: () => { S.tabs = [S.tabs[idx]]; S.active = tabId; render(); } },
        { label: '关闭右侧页签', icon: 'chevron-right', disabled: !hasRight, action: () => { S.tabs = S.tabs.slice(0, idx + 1); if (!S.tabs.some((x) => x.id === S.active)) S.active = tabId; render(); } },
        { sep: true },
        { label: '新开媒体页签', icon: 'plus', action: () => pickNewTab() },
      ]);
    }
    function openCardMenu(e) {
      const m = S.sel;
      const items = [];
      if (m) items.push(menuItem(`插入到第 ${lineOrOne()} 行后`, 'apply', { icon: 'plus' }));
      if (m && (m.type === 'Audio' || m.type === 'BGM')) items.push(menuItem('试听', 'preview', { icon: 'play' }));
      if (m) items.push(menuItem('重命名', 'rename', { icon: 'pencil-line', kbd: 'F2' }));
      if (m) items.push(menuItem('设置标色…', 'pickLabelColor', { icon: 'palette' }));
      items.push(menuItem('复制名称', 'copyName', { icon: 'copy' }));
      items.push(menuItem('复制路径', 'copyPath', { icon: 'copy' }));
      items.push(menuItem('复制语法', 'copySyntax', { icon: 'code' }));
      items.push({ sep: true });
      items.push(menuItem('复制属性', 'copyAttrs', { icon: 'copy' }));
      items.push(menuItem('粘贴属性', 'pasteAttrs', { icon: 'plus', kbd: 'Alt+V' }));
      items.push(menuItem('按名称排序', 'sortByName', { icon: 'filter' }));
      items.push(menuItem('按类型排序', 'sortByType', { icon: 'filter' }));
      items.push(menuItem('按标签色排序', 'sortByLabel', { icon: 'filter' }));
      items.push({ sep: true });
      if (m) items.push(menuItem('固定预览', 'fixPreview', { icon: 'eye', kbd: 'Ctrl+Alt+E' }));
      items.push(menuItem('解除固定预览', 'unfixPreview', { icon: 'eye-off', kbd: 'Ctrl+Alt+Q' }));
      items.push(menuItem('画布全屏', 'canvasFull', { icon: 'fullscreen', kbd: 'Tab' }));
      if (m) {
        const curTab = activeTab?.();
        const typeKey = curTab && curTab.kind === 'media' ? curTab.type : '';
        if (typeKey && Folders) {
          const pickedNames = (Array.isArray(S.multi) && S.multi.length > 1 && S.multi.includes(m.name))
            ? S.multi.slice()
            : [m.name];
          const baseName = Folders.folderBaseName(m.name);
          const owner = pickedNames.length === 1 ? Folders.folderOf(typeKey, m.name) : null;
          const groupLabel = pickedNames.length > 1
            ? `将选中的 ${pickedNames.length} 项放入「${baseName}」文件夹`
            : `放入「${baseName}」文件夹`;
          items.push({ sep: true });
          if (!owner || owner.name !== baseName) {
            items.push({
              label: groupLabel,
              icon: 'folder',
              action: () => Folders.groupIntoNamedFolder(typeKey, pickedNames, m.name),
            });
          }
          items.push({
            label: '移到文件夹',
            icon: 'boxes',
            children: Folders.moveSubmenuItems(typeKey, pickedNames),
          });
          if (owner) {
            items.push({
              label: `移出「${owner.name}」文件夹`,
              icon: 'chevron-left',
              action: () => Folders.removeFromFolder(typeKey, pickedNames),
            });
          }
        }
      }
      items.push({ sep: true });
      if (m) items.push(menuItem('复制一份', 'dupMedia', { icon: 'copy' }));
      if (m) items.push(menuItem('删除', 'deleteMedia', { icon: 'trash', kbd: 'Delete', danger: true }));
      items.push(menuItem('去专业模式', 'pro', { icon: 'settings' }));
      MW.showContext(e.clientX, e.clientY, items);
    }
    function openCanvasMenu(e) {
      const obj = canvasTarget();
      const fitTypes = ['Animation', 'Sprite', 'Background', 'Bubble', 'Balloon', 'DynamicBubble'];
      const items = [];
      if (obj && fitTypes.includes(obj.type)) {
        items.push(menuItem('适配画布大小', 'fitCanvas', { icon: 'fullscreen' }));
        items.push(menuItem('填充画布大小', 'fitCover', { icon: 'fullscreen' }));
        if (S.fitRestore[obj.name]) items.push(menuItem('恢复适配前位置', 'fitRestore', { icon: 'refresh' }));
      }
      if (items.length) items.push({ sep: true });
      if (obj) items.push(menuItem('固定预览', 'fixPreview', { icon: 'eye', kbd: 'Ctrl+Alt+E' }));
      items.push(menuItem('解除固定预览', 'unfixPreview', { icon: 'eye-off', kbd: 'Ctrl+Alt+Q' }));
      items.push(menuItem('画布全屏', 'canvasFull', { icon: 'fullscreen', kbd: 'Tab' }));
      MW.showContext(e.clientX, e.clientY, items);
    }
    function lineOrOne() { return (MW.S.selection && MW.S.selection.line) || 1; }
    function openSoundStudioWithAudio() {
      if (!MW.SoundStudio?.open) return MW.toast('音效魔术师不可用', 'warn');
      const m = S.sel && S.sel.type === 'Audio' ? S.sel : null;
      const am = audioMagicFor(m?.name || '');
      const count = String(MW.S.doc?.rgl || '').split('\n').length;
      const line = S.lineSel && S.lineSel <= count ? S.lineSel : 0;
      const opts = m && am.mode === 'beat' ? { beatName: m.name }
        : m && am.mode === 'magic' ? { beatName: m.name, fxName: am.fx } : undefined;
      MW.SoundStudio.open(line, line, null, null, opts);
    }


    return { refocus, refreshCanvasOnly, bindCanvas, onDragMove, onDragEnd, menuItem, openTabMenu, openCardMenu, openCanvasMenu, lineOrOne, openSoundStudioWithAudio };
  }

  MW.Features.EchoNormal.createCanvasDrag = createCanvasDrag;
})();
