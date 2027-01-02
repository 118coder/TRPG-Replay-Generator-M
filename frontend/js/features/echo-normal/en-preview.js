/* Layer: feature (echonormal)
 * Responsibility: Right sidebar props/preview target, IPW handle readout/refine, bubble sample text, and `previewContent`/`canvasObjBox`.
 * Depends on: injected ctx from echo-normal.js controller.
 * Exposes: MW.Features.EchoNormal.createPreviewView(ctx) -> { rightHTML, fixedMedia, fixPreview, unfixPreview, canvasTarget, ipwHTML, ipwRefine, rgbaOf, textAppearanceCSS, bubbleTestTextHTML, bubbleSampleLines, previewContent, canvasObjBox }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createPreviewView(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      ECHO_BG_SOLID, ECHO_EMPTY_KEYS, IPW_COLORS, IPW_HELP, S, TYPE_META, esc, icon,
      ipwBoxCorner, ipwBoxCornerPatch, ipwDots, ipwPatch, vec, bubbleGeometry, canvasHTML, displayImage,
      isImagePath, positioned, render, spriteCompositeHTML,
      animMediaOf, patchMedia, portraitOf, propsHTML, videoRightHTML,
    } = ctx;

    function rightHTML(t) {
      if (t && t.kind === 'script') return '';
      if (t && t.type === 'Video') return videoRightHTML(t);
      return `<aside class="en-right">
        ${canvasHTML(t)}
        <div class="en-props" id="enProps">${propsHTML(t)}</div>
      </aside>`;
    }

    /* 固定预览：对齐回声 MDFPreviewCanvas.fixed_media / set_fix
       （GUI_PreviewCanvas.py:286-353,634-644；GUI_SectionElement.py:73-76）。
       固定媒体先绘在画布底层（相当于 empty_canvas），当前选中的媒体再叠在其上层；
       固定预览：Ctrl+Alt+E 固定当前选中，Ctrl+Alt+Q / 右键「解除固定预览」清空固定层（Ctrl+E 全局统一为导出）。 */
    function fixedMedia() {
      return (Array.isArray(S.fixed) ? S.fixed : [])
        .map((name) => S.media.find((m) => m.name === name))
        .filter((m) => m && m.type !== 'Audio' && m.type !== 'BGM');
    }
    function fixPreview(name) {
      const m = name ? S.media.find((x) => x.name === name) : null;
      if (!m) return MW.toast('先选一个材料再固定预览', 'warn');
      if (m.type === 'Audio' || m.type === 'BGM') return MW.toast('音频类不能固定预览', 'warn');
      if (!Array.isArray(S.fixed)) S.fixed = [];
      if (S.fixed.includes(m.name)) return MW.toast('「' + m.name + '」已固定预览', 'ok', 1400);
      S.fixed.push(m.name);
      render();
      return MW.toast('已固定预览「' + m.name + '」· Ctrl+Alt+Q 解除', 'ok', 1600);
    }
    function unfixPreview() {
      if (!fixedMedia().length) return MW.toast('当前没有固定预览', 'warn', 1400);
      S.fixed = [];
      render();
      return MW.toast('已解除固定预览', 'ok', 1400);
    }
    function canvasTarget() {
      // 画布要显示的对象：选中的材料 / 选中的差分；固定层另由 canvasHTML 先绘在底层
      if (S.selDiff) {
        const m = animMediaOf(S.selDiff.name, S.selDiff.diff);
        if (m) return m;
        const p = portraitOf(S.selDiff.name, S.selDiff.diff);
        return p ? { name: S.selDiff.name + '_' + S.selDiff.diff, type: 'Animation', args: { filepath: p, pos: [0, 0], scale: 1 } } : null;
      }
      return S.sel;
    }

    /* ===== 官方 IPW 交互式编辑点（InteractiveDot 六类 + 控制/锚点） =====
     * 源码依据：GUI_PreviewCanvas.py:23-188 InteractiveDot、384-472 update_dotview、
     * 515-623 update_edit / adjust_selected_point。
     * 颜色语义：green=位置+缩放、blue=文本位置、purple=聊天窗子区、
     * magenta=动态气泡文本范围、orange=点网格起止、red=动画左右界、
     * control=贝塞尔控制点、anchor=贝塞尔锚点。
     */
    function ipwHTML(obj) {
      const dots = ipwDots(obj);
      if (!dots.length) return '';
      const box = (d) => {
        if (d.mode !== 'posScale' || !d.p2) return '';
        const x = Math.min(d.p1[0], d.p2[0]), y = Math.min(d.p1[1], d.p2[1]);
        const w = Math.abs(d.p2[0] - d.p1[0]), h = Math.abs(d.p2[1] - d.p1[1]);
        return `<i class="ipw-box ${d.color}" data-ipw-box="${d.id}" title="拖动移动图片 · 拖四角等比例缩放" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;--dot:${IPW_COLORS[d.color]}"></i>`;
      };
      const line = (d) => {
        if (d.mode === 'posScale' || d.mode === 'point' || d.mode === 'xField' || !d.p2) return '';
        const [x1, y1] = d.p1, [x2, y2] = d.p2;
        const len = Math.hypot(x2 - x1, y2 - y1);
        const ang = Math.atan2(y2 - y1, x2 - x1) * 180 / Math.PI;
        return `<i class="ipw-line" data-ipw-line="${d.id}" style="left:${x1}px;top:${y1}px;width:${len}px;transform:rotate(${ang}deg);background:${IPW_COLORS[d.color]}"></i>`;
      };
      const pt = (d, which, p) => {
        const corner = d.mode === 'posScale';
        const names = { p1: corner ? '左上角' : '起点', p2: corner ? '右下角' : '终点', p3: '右上角', p4: '左下角' };
        const resizeCls = corner && (which === 'p1' || which === 'p2') ? 'ipw-nwse' : corner ? 'ipw-nesw' : '';
        return `<i class="ipw-dot ${d.color} ${which} ${resizeCls}" data-ipw="${d.id}" data-p="${which}" title="${IPW_HELP[d.color]} · ${names[which] || which}" style="left:${p[0]}px;top:${p[1]}px;--dot:${IPW_COLORS[d.color]}"></i>`;
      };
      const handles = (d) => {
        if (d.mode === 'posScale' && d.p2) {
          return pt(d, 'p1', d.p1) + pt(d, 'p2', d.p2)
            + pt(d, 'p3', [d.p2[0], d.p1[1]]) + pt(d, 'p4', [d.p1[0], d.p2[1]]);
        }
        return pt(d, 'p1', d.p1) + (!d.noP2 && d.mode !== 'point' && d.mode !== 'xField' && d.mode !== 'control' && d.p2 ? pt(d, 'p2', d.p2) : '');
      };
      return `<div class="ipw-layer" id="ipwLayer">${dots.map(box).join('')}${dots.map(line).join('')}${dots.map(handles).join('')}</div>`;
    }
    function ipwRefine(deltaKeys) {
      const sel = S.ipwSel;
      if (!sel) return false;
      const obj = canvasTarget();
      if (!obj) return false;
      const d = ipwDots(obj).find((x) => x.id === sel.id);
      if (!d) return false;
      const cur = d.mode === 'posScale' ? ipwBoxCorner(d, sel.which) : (sel.which === 'p1' ? d.p1 : (d.p2 || d.p1));
      const np = [cur[0] + deltaKeys[0], cur[1] + deltaKeys[1]];
      const patch = d.mode === 'posScale'
        ? ipwBoxCornerPatch(d, sel.which, np)
        : ipwPatch(d, sel.which, sel.which === 'p1' ? np : d.p1, sel.which === 'p2' ? np : (d.p2 || np), obj);
      patchMedia(obj.name, patch, '微调交互点');
      return true;
    }

    function rgbaOf(c, fallback) {
      if (!Array.isArray(c)) return fallback || 'rgba(0,0,0,1)';
      return `rgba(${c[0] || 0},${c[1] || 0},${c[2] || 0},${(c[3] == null ? 255 : c[3]) / 255})`;
    }
    /* 回声内置色键（MediaObj.cmap） */
    function textAppearanceCSS(obj){
      const style=MW.Rules.call('textStyle',{type:obj.type,args:obj.args||{}}),family=MW.Stage?.fontFamily?.(style.font)||'';
      const ws=Array.isArray(style.strokes)&&style.strokes.length?style.strokes:[];
      const widest=ws.length?ws.reduce((a,b)=>(+b.width||0)>(+a.width||0)?b:a):{width:style.strokeWidth,color:style.strokeColor};
      const stroke=widest.width>0?`-webkit-text-stroke:${widest.width*2}px ${widest.color};paint-order:stroke fill;`:'';
      return `color:${style.color};${family?'font-family:'+family+';':''}${stroke}text-shadow:none;`;
    }
    // 只造测试内容，不在 CSS 重算宽高、行距、旋转或字体。真实字形在 bindCanvas 内绘制。
    // opts.headerPos 用于 DynamicBubble：Echo 撑开时头文本在 ht_pos 超过 mt_end 后会随拉伸区顺移。
    function bubbleTestTextHTML(obj, opts = {}) {
      const geom=opts.geom||bubbleGeometry(obj);
      if(!geom)return '';
      const unit='测试文本';
      function sampleLines(b,count){
        const out=[];
        const limit=Math.min(4096,Math.max(1,b.lineLimit));
        for(let i=0;i<count;i++){
          const n=Math.max(1,Math.floor(limit*(count-i)/count));
          out.push(b.mainHpStyle?`${i+5}/${count+5}`:unit.repeat(Math.ceil(n/unit.length)).slice(0,n));
        }
        return out;
      }
      function layer(b,slot,count){
        const fs=b.fontSize,limit=Math.min(4096,Math.max(1,b.lineLimit));
        const ld=b.lineDistance,est=b.lineNumEst;
        let body='';
        for(const sample of sampleLines(b,count)) body+=`<div style="opacity:0">${esc(sample)}</div>`;
        const style=`left:${b.textX}px;top:${b.textY}px;width:${fs*limit}px;height:${fs*ld*est}px;font-size:${fs}px;line-height:${fs*ld}px;transform:rotate(${b.textRotate||0}deg)`;
        return `<div class="cv-bubble-text" data-slot="${slot}" data-type-plan="${esc(JSON.stringify(b))}" style="${esc(style)}">${body}</div>`;
      }
      const {font,fontSize,lineLimit,lineDistance,lineNumEst,align,verticalAlign,textX,textY,textRotate,textColor,textStyle,mainHpStyle}=geom;
      const main={shape:'none',font,fontSize,lineLimit,lineDistance,lineNumEst,align,verticalAlign,textX,textY,textRotate,textColor,textStyle,mainHpStyle};
      let out=layer(main,'main',Math.min(256,Math.max(1,Math.floor(lineNumEst)-1)));
      const hp=opts.headerPos||null;
      geom.headers.forEach((h,i)=>{
        const hx=hp&&Number.isFinite(hp.x)?hp.x:h.x;
        const hy=hp&&Number.isFinite(hp.y)?hp.y:h.y;
        out+=layer({...MW.Stage.headerBubble(h,geom),textX:hx,textY:hy,textRotate:h.rotate,
          textStyle:h.textStyle,textColor:h.color,lineNumEst:1,mainHpStyle:h.hpStyle},i,1);
      });
      return out;
    }
    function bubbleSampleLines(geom){
      const count=Math.min(256,Math.max(1,Math.floor(geom.lineNumEst)-1));
      const limit=Math.min(4096,Math.max(1,geom.lineLimit));
      const unit='测试文本';
      const out=[];
      for(let i=0;i<count;i++){
        const n=Math.max(1,Math.floor(limit*(count-i)/count));
        out.push(geom.mainHpStyle?`${i+5}/${count+5}`:unit.repeat(Math.ceil(n/unit.length)).slice(0,n));
      }
      return out.join('\n');
    }
    function previewContent(obj) {
      if (!obj) return '';
      const a = obj.args || {};
      const ty = obj.type;
      const W = (MW.S.tl && MW.S.tl.width) || 1920;
      const H = (MW.S.tl && MW.S.tl.height) || 1080;
      const source = a.filepath || a.image || '';
      const srcLow = String(source || '').trim().toLowerCase();
      if (ty === 'Background' && /^bg:/.test(source)) {
        return `<canvas data-en-bg="${esc(source)}" width="${W}" height="${H}"></canvas>`;
      }
      if (/^prop:/.test(source)) return `<canvas data-en-prop="${esc(source)}" width="320" height="260"></canvas>`;
      if (ty === 'Background') {
        if (ECHO_BG_SOLID[srcLow]) return `<div class="cv-demo-bgsolid" style="width:${W}px;height:${H}px;background:${ECHO_BG_SOLID[srcLow]}"></div>`;
        if (!srcLow || ECHO_EMPTY_KEYS.has(srcLow)) return `<div class="cv-demo-bgempty" style="width:${W}px;height:${H}px"></div>`;
      }
      const path = displayImage(source, S.selDiff);
      if ((ty === 'Animation' || ty === 'Sprite') && (/^char:/.test(source) || /^(bai|hei)-[a-z]+$/.test(path) || isImagePath(path))) {
        if(MW.Live2D?.is(source))return `<canvas data-l2d-path="${esc(source)}" class="sp-live" aria-label="Live2D 动态预览"></canvas>`;
        if(MW.Spine.is(source))return `<canvas data-sp-path="${esc(source)}" class="sp-live" aria-label="Spine 动态预览"></canvas>`;
        // 回声 Animation/Sprite：media = 原图像素 × scale，左上角贴在 pos，不能强加 1000px 高度。
        // 兼容摸工坊旧原生媒体：显式 height + anchor='bottom' 时保留 height 属性与底部锚点。
        const extra = a.height != null
          ? `height="${Math.max(1, Number(a.height) || 1000)}" draggable="false"`
          : 'draggable="false"';
        if (/^char:/.test(source) || /^(bai|hei)-[a-z]+$/.test(path) || isImagePath(path)) return spriteCompositeHTML(obj, source, extra, S.selDiff);
      }
      if (ty === 'GroupedAnimation') {
        const gHtml = spriteCompositeHTML(obj, '', 'draggable="false"');
        if (gHtml) return gHtml;
      }
      if ((ty === 'Animation' || ty === 'Sprite') && (!srcLow || ECHO_EMPTY_KEYS.has(srcLow))) return '';
      const hasImg = isImagePath(path);
      if (['Text', 'RichText', 'StrokeText', 'HPLabel'].includes(ty)) {
        const size = Number(a.fontsize) || 40;
        const txt = ty === 'HPLabel' ? (a.marker || 'A/B').replace('A', '5').replace('B', '10') : '测试文本 Aa 123';
        const color = rgbaOf(a.color, 'rgba(0,0,0,1)');
        const edge = textAppearanceCSS(obj);
        // 用工程里填的 fontfile（与舞台绘制同一套 FontFace 加载）而非系统 --font-ui，
        // 保证媒体检查器预览字形与预览播放一致；字体就绪后由 asset-loaded 重绘。
        // 字段优先级对齐内核 bubble_geom：fontfile → font_file。
        const family = MW.Stage?.fontFamily?.(a.fontfile || a.font_file) || '';
        const sample=MW.Stage.textSample(obj,txt);
        const txtStyle = `font-size:${size}px;color:${color};${family ? 'font-family:' + family + ';' : ''}${edge}`;
        return `<div class="cv-demo-text" style="${esc(txtStyle)}"><img alt="${esc(txt)}" src="${sample.url}" width="${sample.width}" height="${sample.height}" draggable="false"></div>`;
      }
      if (['Bubble', 'Balloon', 'DynamicBubble'].includes(ty)) {
        const geom=bubbleGeometry(obj);
        if (hasImg) {
          // 回声 Bubble.load_image 只缩放底图（int(原图*scale)），mt_pos/ht_pos 与字号保持绝对像素（不随 scale 缩放）；
          // 文字画在缩放后底图表面内，超出底图边界的字形按 Echo 语义裁掉。
          const sc = Math.max(0.001, geom?.imageScale ?? (Number(a.scale)||1));
          const rec = MW.Stage?.compositeTools?.getImage?.(path);
          const iw = rec?.img?.naturalWidth || 0, ih = rec?.img?.naturalHeight || 0;
          if (ty === 'DynamicBubble' && geom?.isDynamic && geom?.mtEnd && iw && ih) {
            const lay = MW.Stage?.dynamicSample?.(geom, bubbleSampleLines(geom), iw, ih);
            if (lay) {
              const textHTML = bubbleTestTextHTML(obj, {geom, headerPos:{x:lay.headerX, y:lay.headerY}});
              return `<div class="cv-bubble-preview cv-bubble-dyn" style="width:${lay.W}px;height:${lay.H}px"><canvas class="cv-dyn-bg" width="${lay.W}" height="${lay.H}" data-dyn-bg="${esc(path)}" data-dyn-lay="${esc(JSON.stringify(lay))}"></canvas>${textHTML}</div>`;
            }
          }
          if (iw && ih) {
            const sw=Math.max(1,Math.trunc(iw*sc)), sh=Math.max(1,Math.trunc(ih*sc));
            return `<div class="cv-bubble-preview" style="width:${sw}px;height:${sh}px">${MW.imgAttrs(path, '', `draggable="false" style="position:absolute;left:0;top:0;width:${sw}px;height:${sh}px"`)}${bubbleTestTextHTML(obj, {geom})}</div>`;
          }
          return `<div class="cv-bubble-preview cv-unclipped" style="width:0;height:0">${MW.imgAttrs(path, '', `draggable="false" style="position:absolute;left:0;top:0;transform:scale(${sc});transform-origin:0 0"`)}${bubbleTestTextHTML(obj, {geom})}</div>`;
        }
        if(geom&&geom.shape!=='none'&&!geom.image){
          return `<div style="position:relative;width:${geom.w}px;height:${geom.h}px"><canvas data-native-bubble="${esc(JSON.stringify(geom))}"></canvas></div>`;
        }
        // 回声 Bubble(filepath=None/'empty'/内置色键)：全透明 1920×1080 底，只绘制测试文本。
        return `<div class="cv-bubble-preview cv-bubble-empty" style="width:${W}px;height:${H}px">${bubbleTestTextHTML(obj, {geom})}</div>`;
      }
      if (ty === 'ChatWindow') {
        if (hasImg) return MW.imgAttrs(path, '', 'draggable="false"');
        return `<div class="cv-demo-bubble">测试气泡文本<br>Test Bubble</div>`;
      }
      if (ty === 'PosGrid') {
        const p = Array.isArray(a.pos) ? a.pos : [0, 0];
        const e = Array.isArray(a.end) ? a.end : [p[0] + 200, p[1] + 200];
        const xs = Math.max(1, Number(a.x_step) || 1), ys = Math.max(1, Number(a.y_step) || 1);
        let lines = '';
        for (let x = p[0]; x <= e[0]; x += Math.max(1, xs) * 20) lines += `<line x1="${x}" y1="${p[1]}" x2="${x}" y2="${e[1]}" />`;
        for (let y = p[1]; y <= e[1]; y += Math.max(1, ys) * 20) lines += `<line x1="${p[0]}" y1="${y}" x2="${e[0]}" y2="${y}" />`;
        return `<svg class="cv-svg" width="1" height="1" style="overflow:visible"><g stroke="#ddaa00" stroke-width="1">${lines}</g><rect x="${p[0]}" y="${p[1]}" width="${e[0] - p[0]}" height="${e[1] - p[1]}" fill="none" stroke="#ddaa00"/></svg>`;
      }
      if (ty === 'BezierCurve') {
        const anchors = Array.isArray(a.anchor) ? a.anchor : [];
        const left = Array.isArray(a.control_left) ? a.control_left : [];
        const right = Array.isArray(a.control_right) ? a.control_right : [];
        let d = '';
        anchors.forEach((an, i) => {
          if (!Array.isArray(an) || an.length < 2) return;
          const c1 = Array.isArray(right[i]) ? [an[0] + right[i][0], an[1] + right[i][1]] : an;
          const nxt = anchors[i + 1] || an;
          const c2 = Array.isArray(left[i + 1]) ? [nxt[0] + left[i + 1][0], nxt[1] + left[i + 1][1]] : nxt;
          d += (i === 0 ? `M ${an[0]} ${an[1]} ` : '') + `C ${c1[0]} ${c1[1]}, ${c2[0]} ${c2[1]}, ${nxt[0]} ${nxt[1]} `;
        });
        return `<svg class="cv-svg" width="1" height="1" style="overflow:visible"><path d="${d}" fill="none" stroke="#00aaaa" stroke-width="2"/>${anchors.map((an) => Array.isArray(an) ? `<circle cx="${an[0]}" cy="${an[1]}" r="4" fill="#00aaaa"/>` : '').join('')}</svg>`;
      }
      if (ty === 'FreePos' || ty === 'Pos') {
        const p = Array.isArray(a.pos) ? a.pos : [0, 0];
        return `<div class="cv-cross" style="left:${p[0]}px;top:${p[1]}px"></div>`;
      }
      if (ty === 'Audio' || ty === 'BGM') {
        return `<div class="cv-demo-audio">${icon(ty === 'BGM' ? 'music' : 'volume')}<span>${esc(obj.name)}</span></div>`;
      }
      if (hasImg) return MW.imgAttrs(path, '', 'draggable="false"');
      return `<div class="ph">${icon((TYPE_META[ty] || {}).icon || 'layers')}</div>`;
    }
    function canvasObjBox(obj, extra = '', cls = '') {
      const W = (MW.S.tl && MW.S.tl.width) || 1920;
      const H = (MW.S.tl && MW.S.tl.height) || 1080;
      const pos = vec(positioned(obj)?.args.pos)||[0,0];
      const scale = obj.args.scale != null ? Number(obj.args.scale) : 1;
      const isText = ['Text', 'RichText', 'StrokeText', 'HPLabel'].includes(obj.type);
      const isAbs = ['Pos', 'FreePos', 'PosGrid', 'BezierCurve'].includes(obj.type);
      const srcLow = String(obj.args?.filepath || obj.args?.image || '').trim().toLowerCase();
      const isEchoEmptyBg = obj.type === 'Background' && (!srcLow || ECHO_EMPTY_KEYS.has(srcLow) || !!ECHO_BG_SOLID[srcLow]);
      // 回声 Background(empty/黑色/白色等) 固定 1920×1080、scale=1；普通背景按 pos/scale 排布。
      const left = isText ? W / 2 : isAbs ? 0 : isEchoEmptyBg ? (Array.isArray(pos) ? pos[0] : 0) : pos[0];
      const top = isText ? H / 2 : isAbs ? 0 : isEchoEmptyBg ? (Array.isArray(pos) ? pos[1] : 0) : pos[1];
      const tf = isText ? 'translate(-50%,-50%) scale(' + scale + ')' : isAbs ? 'none' : `scale(${isEchoEmptyBg ? 1 : scale})`;
      const anchor = obj.type === 'Animation' && obj.args.anchor === 'bottom' ? ' translate(-50%,-100%)' : '';
      // 回声透明底气泡：媒体尺寸就是舞台 1920×1080，scale 固定 1。
      const geometry = bubbleGeometry(obj);
      const isEchoEmptyBubble = geometry?.shape === 'none' && !geometry.image;
      const bubbleBlankTf = geometry ? 'none' : tf;
      return `<div class="cv-obj ${cls} ${isText ? 'textish' : ''} ${isEchoEmptyBubble ? 'bubble-empty' : ''}"${extra} style="left:${left}px;top:${top}px;transform:${bubbleBlankTf}${anchor}">
          ${previewContent(obj)}
          ${isAbs ? '' : '<i class="h tl"></i><i class="h tr"></i><i class="h bl"></i><i class="h br"></i>'}
        </div>`;
    }

    return { rightHTML, fixedMedia, fixPreview, unfixPreview, canvasTarget, ipwHTML, ipwRefine, rgbaOf, textAppearanceCSS, bubbleTestTextHTML, bubbleSampleLines, previewContent, canvasObjBox };
  }

  MW.Features.EchoNormal.createPreviewView = createPreviewView;
})();
