/* Layer: Feature (Live2D)
 * Responsibility: Isolated WebGL renderer with mask FBO, inverted mask, blend modes, uPma shader,
 *                 and per-model cached static UV/index buffers plus zero-GC order/MVP reuse.
 * Depends on: ctx.{MW, fail, sample}.
 * Exposes: MW.Features.Live2D.createRenderer(ctx) -> { renderer, createTexture, paint, disposeModel, isLost }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Live2D = MW.Features.Live2D || {};

  const VS = 'attribute vec2 aPos;attribute vec2 aUv;uniform mat4 uMvp;varying vec2 vUv;void main(){gl_Position=uMvp*vec4(aPos,0.0,1.0);vUv=vec2(aUv.x,1.0-aUv.y);}';
  const FS_MASK = 'precision mediump float;varying vec2 vUv;uniform sampler2D uTex;void main(){float a=texture2D(uTex,vUv).a;gl_FragColor=vec4(a,a,a,a);}';
  const FS_MAIN = `precision mediump float;
    varying vec2 vUv;
    uniform sampler2D uTex;
    uniform sampler2D uMask;
    uniform float uOpacity;
    uniform float uHasMask;
    uniform float uInvertMask;
    uniform float uPma;
    uniform vec4 uMul;
    uniform vec4 uScr;
    uniform vec2 uRes;
    void main(){
      vec4 tex=texture2D(uTex,vUv);
      if(uPma>0.5&&tex.a>0.0001)tex.rgb/=tex.a;
      tex.rgb*=uMul.rgb;
      tex.rgb=clamp(tex.rgb+uScr.rgb-(tex.rgb*uScr.rgb),0.0,1.0);
      tex.rgb*=tex.a;
      tex*=uOpacity;
      if(uHasMask>0.5){
        float m=texture2D(uMask,gl_FragCoord.xy/uRes).a;
        tex*=mix(m,1.0-m,uInvertMask);
      }
      gl_FragColor=tex;
    }`;

  MW.Features.Live2D.createRenderer = function (ctx) {
    const { fail, sample } = ctx;
    let gpu = null;
    const mvpBuf = new Float32Array(16);
    const modelCache = new WeakMap();

    function compile(gl, type, src) {
      const sh = gl.createShader(type); gl.shaderSource(sh, src); gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) fail(gl.getShaderInfoLog(sh) || 'WebGL shader error');
      return sh;
    }
    function link(gl, vs, fs) {
      const p = gl.createProgram(); gl.attachShader(p, compile(gl, gl.VERTEX_SHADER, vs)); gl.attachShader(p, compile(gl, gl.FRAGMENT_SHADER, fs)); gl.linkProgram(p);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) fail(gl.getProgramInfoLog(p) || 'WebGL link error');
      return p;
    }
    function renderer() {
      if (gpu) return gpu;
      const canvas = document.createElement('canvas');
      const gl = canvas.getContext('webgl', { alpha: true, antialias: true, premultipliedAlpha: true, preserveDrawingBuffer: true });
      if (!gl) fail('当前环境无法启动 WebGL，请启用图形加速后重试');
      gl.disable(gl.DITHER); gl.disable(gl.DEPTH_TEST); gl.disable(gl.CULL_FACE);
      canvas.addEventListener('webglcontextlost', (e) => e.preventDefault());
      canvas.addEventListener('webglcontextrestored', () => { gl.disable(gl.DITHER); MW.Stage?.invalidate(); });
      const progMain = link(gl, VS, FS_MAIN), progMask = link(gl, VS, FS_MASK);
      const posBuf = gl.createBuffer();
      const maskFbo = gl.createFramebuffer(), maskTex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, maskTex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 512, 512, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, maskFbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, maskTex, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gpu = {
        canvas, gl, progMain, progMask, posBuf, maskFbo, maskTex, maskW: 512, maskH: 512,
        locM: {
          aPos: gl.getAttribLocation(progMain, 'aPos'), aUv: gl.getAttribLocation(progMain, 'aUv'),
          uMvp: gl.getUniformLocation(progMain, 'uMvp'), uTex: gl.getUniformLocation(progMain, 'uTex'),
          uMask: gl.getUniformLocation(progMain, 'uMask'), uOpacity: gl.getUniformLocation(progMain, 'uOpacity'),
          uHasMask: gl.getUniformLocation(progMain, 'uHasMask'), uInvertMask: gl.getUniformLocation(progMain, 'uInvertMask'),
          uPma: gl.getUniformLocation(progMain, 'uPma'),
          uMul: gl.getUniformLocation(progMain, 'uMul'), uScr: gl.getUniformLocation(progMain, 'uScr'),
          uRes: gl.getUniformLocation(progMain, 'uRes'),
        },
        locK: {
          aPos: gl.getAttribLocation(progMask, 'aPos'), aUv: gl.getAttribLocation(progMask, 'aUv'),
          uMvp: gl.getUniformLocation(progMask, 'uMvp'), uTex: gl.getUniformLocation(progMask, 'uTex'),
        },
      };
      return gpu;
    }

    // 静态 UV 与三角形索引按模型缓存为 STATIC_DRAW 缓冲；顶点位置每帧变形仍使用 posBuf DYNAMIC_DRAW。
    function getModelBuffers(g, rig) {
      const { gl } = g;
      const D = rig.drawables;
      let cache = modelCache.get(rig);
      if (cache && cache.gl === gl && cache.count === D.count) return cache;
      const count = D.count;
      const uvBufs = new Array(count);
      const idxBufs = new Array(count);
      const idxLens = new Int32Array(count);
      const orderIdx = new Array(count);
      for (let i = 0; i < count; i++) {
        orderIdx[i] = i;
        const len = D.indices[i]?.length || 0;
        idxLens[i] = len;
        if (!len) continue;
        const ub = gl.createBuffer();
        gl.bindBuffer(gl.ARRAY_BUFFER, ub);
        gl.bufferData(gl.ARRAY_BUFFER, D.vertexUvs[i], gl.STATIC_DRAW);
        uvBufs[i] = ub;
        const ib = gl.createBuffer();
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib);
        gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, D.indices[i], gl.STATIC_DRAW);
        idxBufs[i] = ib;
      }
      cache = { gl, count, uvBufs, idxBufs, idxLens, orderIdx };
      modelCache.set(rig, cache);
      return cache;
    }

    function disposeModel(model) {
      const rig = model?.rig;
      if (!rig) return;
      const cache = modelCache.get(rig);
      if (!cache) return;
      const { gl } = cache;
      try {
        for (let i = 0; i < cache.count; i++) {
          if (cache.uvBufs[i]) gl.deleteBuffer(cache.uvBufs[i]);
          if (cache.idxBufs[i]) gl.deleteBuffer(cache.idxBufs[i]);
        }
      } catch (_) {}
      modelCache.delete(rig);
    }

    function ensureMaskSize(g, w, h) {
      if (g.maskW === w && g.maskH === h) return;
      const { gl } = g; g.maskW = w; g.maskH = h;
      gl.bindTexture(gl.TEXTURE_2D, g.maskTex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    }
    function orthoMvp(v) {
      const sx = 2 / Math.max(1e-5, v.spanX), sy = 2 / Math.max(1e-5, v.spanY);
      mvpBuf[0] = sx; mvpBuf[1] = 0; mvpBuf[2] = 0; mvpBuf[3] = 0;
      mvpBuf[4] = 0; mvpBuf[5] = sy; mvpBuf[6] = 0; mvpBuf[7] = 0;
      mvpBuf[8] = 0; mvpBuf[9] = 0; mvpBuf[10] = 1; mvpBuf[11] = 0;
      mvpBuf[12] = -v.cx * sx; mvpBuf[13] = -v.cy * sy; mvpBuf[14] = 0; mvpBuf[15] = 1;
      return mvpBuf;
    }
    function drawMeshCached(g, D, cache, i, loc) {
      const { gl } = g;
      const len = cache.idxLens[i];
      if (!len) return;
      gl.bindBuffer(gl.ARRAY_BUFFER, g.posBuf);
      gl.bufferData(gl.ARRAY_BUFFER, D.vertexPositions[i], gl.DYNAMIC_DRAW);
      gl.enableVertexAttribArray(loc.aPos);
      gl.vertexAttribPointer(loc.aPos, 2, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ARRAY_BUFFER, cache.uvBufs[i]);
      gl.enableVertexAttribArray(loc.aUv);
      gl.vertexAttribPointer(loc.aUv, 2, gl.FLOAT, false, 0, 0);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, cache.idxBufs[i]);
      gl.drawElements(gl.TRIANGLES, len, gl.UNSIGNED_SHORT, 0);
    }
    function createTexture(gl, image) {
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      return tex;
    }
    function paint(model, opts, seconds, extra) {
      const g = renderer(), { gl, canvas } = g, { view: v } = model;
      if (gl.isContextLost()) fail('Live2D 图形设备暂时不可用');
      sample(model, opts, seconds, extra);
      if (canvas.width !== v.w || canvas.height !== v.h) { canvas.width = v.w; canvas.height = v.h; }
      ensureMaskSize(g, v.w, v.h);
      const mvp = orthoMvp(v);
      const D = model.rig.drawables;
      const cache = getModelBuffers(g, model.rig);
      const orders = typeof model.rig.getRenderOrders === 'function'
        ? model.rig.getRenderOrders()
        : typeof model.rig.getDrawableRenderOrders === 'function'
          ? model.rig.getDrawableRenderOrders()
          : model.rig.renderOrders;
      const orderIdx = cache.orderIdx;
      for (let i = 0; i < D.count; i++) orderIdx[i] = i;
      orderIdx.sort((a, b) => orders[a] - orders[b]);

      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, v.w, v.h); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
      gl.enable(gl.BLEND);

      let mainActive = false;
      let lastTex = null;
      let lastBlend = -1;
      const isPma = model.pmaMode === 'pma' ? 1 : 0;

      for (let k = 0; k < D.count; k++) {
        const i = orderIdx[k];
        if (!(D.dynamicFlags[i] & 1) || D.opacities[i] <= 0.001 || !cache.idxLens[i]) continue;
        const tex = model.textures[D.textureIndices[i]];
        if (!tex) continue;
        const masks = D.masks[i];
        const hasMask = masks && masks.length > 0;
        if (hasMask) {
          gl.bindFramebuffer(gl.FRAMEBUFFER, g.maskFbo);
          gl.viewport(0, 0, v.w, v.h); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
          gl.useProgram(g.progMask); gl.uniformMatrix4fv(g.locK.uMvp, false, mvp);
          gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
          gl.activeTexture(gl.TEXTURE0); gl.uniform1i(g.locK.uTex, 0);
          let lastMaskTex = null;
          for (let miIdx = 0; miIdx < masks.length; miIdx++) {
            const mi = masks[miIdx];
            if (mi < 0 || mi >= D.count || !cache.idxLens[mi]) continue;
            const mtex = model.textures[D.textureIndices[mi]];
            if (!mtex) continue;
            if (mtex !== lastMaskTex) { gl.bindTexture(gl.TEXTURE_2D, mtex); lastMaskTex = mtex; }
            drawMeshCached(g, D, cache, mi, g.locK);
          }
          gl.bindFramebuffer(gl.FRAMEBUFFER, null);
          gl.viewport(0, 0, v.w, v.h);
          mainActive = false;
          lastTex = null;
          lastBlend = -1;
        }
        if (!mainActive) {
          gl.useProgram(g.progMain);
          gl.uniformMatrix4fv(g.locM.uMvp, false, mvp);
          gl.uniform2f(g.locM.uRes, v.w, v.h);
          gl.uniform1f(g.locM.uPma, isPma);
          gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, g.maskTex); gl.uniform1i(g.locM.uMask, 1);
          gl.activeTexture(gl.TEXTURE0); gl.uniform1i(g.locM.uTex, 0);
          mainActive = true;
        }
        gl.uniform1f(g.locM.uOpacity, D.opacities[i]);
        gl.uniform1f(g.locM.uHasMask, hasMask ? 1 : 0);
        const cf = D.constantFlags[i];
        gl.uniform1f(g.locM.uInvertMask, (cf & 8) ? 1 : 0);
        const o = i * 4;
        gl.uniform4f(g.locM.uMul, D.multiplyColors[o], D.multiplyColors[o + 1], D.multiplyColors[o + 2], D.multiplyColors[o + 3]);
        gl.uniform4f(g.locM.uScr, D.screenColors[o], D.screenColors[o + 1], D.screenColors[o + 2], D.screenColors[o + 3]);
        const blendMode = (cf & 1) ? 1 : (cf & 2) ? 2 : 0;
        if (blendMode !== lastBlend) {
          if (blendMode === 1) gl.blendFunc(gl.ONE, gl.ONE);
          else if (blendMode === 2) gl.blendFunc(gl.DST_COLOR, gl.ONE_MINUS_SRC_ALPHA);
          else gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
          lastBlend = blendMode;
        }
        if (tex !== lastTex) { gl.bindTexture(gl.TEXTURE_2D, tex); lastTex = tex; }
        drawMeshCached(g, D, cache, i, g.locM);
      }
      return canvas;
    }

    return { renderer, createTexture, paint, disposeModel, isLost: () => !!gpu?.gl.isContextLost() };
  };
})();
