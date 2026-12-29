/* 光学像素通道（WebGL2 加速 + Canvas2D 确定性回退）。
 * 着色器源码与软件回退定义在 features/stage/lens-shaders.js；
 * 全局仅复用 1 个 WebGL2 上下文（避免多尺寸重复建上下文与重编着色器），
 * 按模式号特化 `const int mode = N` 并懒编译缓存，让编译器立即裁剪其余 59 个分支，
 * 将首次进入演出编辑时的 10s+ 巨型着色器链接阻塞降到毫秒级。 */
(function (MW) {
  'use strict';
  const S = MW.Features?.Stage?.LensShaders;
  const MAX_TEX = 8;
  let shared = null;
  let disabled = false;
  let lastBackend = 'none';

  let fragParts = null;
  function parseFragParts() {
    if (fragParts !== null) return fragParts;
    fragParts = false;
    if (!S?.FRAGMENT) return fragParts;
    const src = S.FRAGMENT.replace(/\r\n/g, '\n');
    const startIdx = src.indexOf('\n  if(mode <= 1){');
    const footIdx = src.indexOf('\n  pixel = vec4(clamp(c, 0.0, 1.0), a.a);');
    if (startIdx < 0 || footIdx <= startIdx) return fragParts;
    const header = src.slice(0, startIdx + 1).replace(/\buniform\s+int\s+mode\s*;/, '');
    const footer = src.slice(footIdx);
    const body = src.slice(startIdx + 1, footIdx);
    const closing = body.lastIndexOf('\n  }');
    if (closing < 0) return fragParts;
    const inner = body.slice(0, closing);
    const map = new Map();
    const re = /(?:^|\n  \}else )if\(([^)]+)\)\{\n/g;
    const matches = [];
    let m;
    while ((m = re.exec(inner))) {
      matches.push({ cond: m[1].trim(), headerStart: m.index, bodyStart: m.index + m[0].length });
    }
    if (!matches.length) return fragParts;
    for (let k = 0; k < matches.length; k++) {
      const cur = matches[k];
      const bodyEnd = k + 1 < matches.length ? matches[k + 1].headerStart : inner.length;
      const chunk = inner.slice(cur.bodyStart, bodyEnd);
      if (cur.cond === 'mode <= 1') {
        map.set(0, chunk);
        map.set(1, chunk);
      } else {
        for (const nm of cur.cond.matchAll(/mode\s*==\s*(\d+)/g)) {
          map.set(Number(nm[1]), chunk);
        }
      }
    }
    fragParts = { header, footer, map };
    return fragParts;
  }

  function buildModeFragment(i) {
    const parts = parseFragParts();
    if (parts && parts.map.has(i)) {
      return parts.header.replace('out vec4 pixel;', `const int mode = ${i};\nout vec4 pixel;`)
        + parts.map.get(i) + '\n' + parts.footer;
    }
    return S.FRAGMENT.replace(/\buniform\s+int\s+mode\s*;/, `const int mode = ${i};`);
  }

  function initShared() {
    if (shared && !shared.gl.isContextLost()) return shared;
    if (disabled) return null;
    const canvas = document.createElement('canvas');
    canvas.width = 16;
    canvas.height = 16;
    const gl = canvas.getContext('webgl2', {
      antialias: false,
      depth: false,
      stencil: false,
      premultipliedAlpha: false,
      preserveDrawingBuffer: false,
      powerPreference: MW.GPU?.on ? 'high-performance' : 'default',
    });
    if (!gl) {
      disabled = true;
      return null;
    }

    const vs = gl.createShader(gl.VERTEX_SHADER);
    gl.shaderSource(vs, S.VERTEX);
    gl.compileShader(vs);
    if (!gl.getShaderParameter(vs, gl.COMPILE_STATUS)) {
      const msg = gl.getShaderInfoLog(vs) || 'vertex shader compile error';
      gl.deleteShader(vs);
      throw Error(msg);
    }

    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    const lutTex = gl.createTexture();
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_3D, lutTex);
    for (const u of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_3D, u, gl.LINEAR);
    for (const u of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T, gl.TEXTURE_WRAP_R]) gl.texParameteri(gl.TEXTURE_3D, u, gl.CLAMP_TO_EDGE);
    gl.texImage3D(gl.TEXTURE_3D, 0, gl.RGB8, 1, 1, 1, 0, gl.RGB, gl.UNSIGNED_BYTE, new Uint8Array(3));
    gl.activeTexture(gl.TEXTURE0);

    const programs = new Map();
    const texCache = new Map();
    const usedSizes = new Set();
    let curW = 16, curH = 16, previousMap = null, lastProgram = null;

    canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); shared = null; });
    canvas.addEventListener('webglcontextrestored', () => { shared = null; });

    function getTexture(w, h) {
      const key = w + 'x' + h;
      if (texCache.has(key)) {
        const tex = texCache.get(key);
        texCache.delete(key);
        texCache.set(key, tex);
        return tex;
      }
      if (texCache.size >= MAX_TEX) {
        const oldKey = texCache.keys().next().value;
        const oldTex = texCache.get(oldKey);
        texCache.delete(oldKey);
        try { gl.deleteTexture(oldTex); } catch (_) {}
      }
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      for (const u of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, u, gl.LINEAR);
      for (const u of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, u, gl.CLAMP_TO_EDGE);
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, w, h);
      texCache.set(key, tex);
      return tex;
    }

    function getProgram(i) {
      if (programs.has(i)) return programs.get(i);
      // 仅提取当前 mode 分支送入 GLSL 编译器（解析行数从 900+ 降至 ~85），消除首次切换演出编辑的数秒卡顿
      const fsSrc = buildModeFragment(i);
      const fs = gl.createShader(gl.FRAGMENT_SHADER);
      gl.shaderSource(fs, fsSrc);
      gl.compileShader(fs);
      if (!gl.getShaderParameter(fs, gl.COMPILE_STATUS)) {
        const msg = gl.getShaderInfoLog(fs) || `shader mode ${i} compile error`;
        gl.deleteShader(fs);
        throw Error(msg);
      }
      const program = gl.createProgram();
      gl.attachShader(program, vs);
      gl.attachShader(program, fs);
      gl.deleteShader(fs);
      gl.linkProgram(program);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
        const msg = gl.getProgramInfoLog(program) || `shader mode ${i} link error`;
        gl.deleteProgram(program);
        throw Error(msg);
      }
      gl.useProgram(program);
      const loc = {};
      for (const key of S.UNIFORMS) {
        if (key === 'mode') continue;
        loc[key] = gl.getUniformLocation(program, key);
      }
      if (loc.photo) gl.uniform1i(loc.photo, 0);
      if (loc.palette) gl.uniform1i(loc.palette, 1);
      const entry = { program, loc, mapSide: -1, w: -1, h: -1 };
      programs.set(i, entry);
      lastProgram = program;
      return entry;
    }

    const run = (g, src, i, kind, p, clock, map) => {
      if (gl.isContextLost()) return false;
      const w = src.width, h = src.height;
      const entry = getProgram(i);
      const { program, loc } = entry;
      if (lastProgram !== program) {
        gl.useProgram(program);
        lastProgram = program;
      }
      if (w !== curW || h !== curH) {
        canvas.width = w;
        canvas.height = h;
        curW = w;
        curH = h;
      }
      if (entry.w !== w || entry.h !== h) {
        if (loc.size) gl.uniform2f(loc.size, w, h);
        entry.w = w;
        entry.h = h;
      }
      usedSizes.add(w + 'x' + h);
      if (map) {
        if (previousMap !== map) {
          gl.activeTexture(gl.TEXTURE1);
          gl.bindTexture(gl.TEXTURE_3D, lutTex);
          gl.texImage3D(gl.TEXTURE_3D, 0, gl.RGB8, map.n, map.n, map.n, 0, gl.RGB, gl.UNSIGNED_BYTE, map.bytes);
          gl.activeTexture(gl.TEXTURE0);
          previousMap = map;
        }
        if (entry.mapSide !== map.n) {
          if (loc.side) gl.uniform1f(loc.side, map.n);
          entry.mapSide = map.n;
        }
      }
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, getTexture(w, h));
      gl.viewport(0, 0, w, h);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, src);
      const u = S.packUniforms(kind, p);
      if (loc.center) gl.uniform2f(loc.center, p.cx != null ? +p.cx : 0.5, p.cy != null ? +p.cy : 0.5);
      if (loc.strength) gl.uniform1f(loc.strength, u.amount);
      if (loc.clock) gl.uniform1f(loc.clock, clock);
      if (loc.freq) gl.uniform1f(loc.freq, p.freq || 1);
      if (loc.scale) gl.uniform1f(loc.scale, u.scale);
      if (loc.angle) gl.uniform1f(loc.angle, u.angle);
      if (loc.levels) gl.uniform1f(loc.levels, u.levels);
      if (loc.color1) gl.uniform3f(loc.color1, u.c1[0], u.c1[1], u.c1[2]);
      if (loc.color2) gl.uniform3f(loc.color2, u.c2[0], u.c2[1], u.c2[2]);
      if (loc.extra0) gl.uniform4f(loc.extra0, u.e0[0], u.e0[1], u.e0[2], u.e0[3]);
      if (loc.extra1) gl.uniform4f(loc.extra1, u.e1[0], u.e1[1], u.e1[2], u.e1[3]);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      if (gl.isContextLost()) return false;
      g.clearRect(0, 0, 1920, 1080);
      g.drawImage(canvas, 0, 0, 1920, 1080);
      return true;
    };

    shared = { run, gl, usedSizes };
    return shared;
  }

  function draw(g, src, kind, p, clock) {
    if (!S) return false;
    const i = S.MODES.indexOf(kind);
    if (i < 0) return false;
    const map = i <= 1 ? MW.FilmColor?.table(p) : null;
    if ((p.amount != null && !p.amount) || (i <= 1 && !map)) return true;
    const w = src.width, h = src.height;
    if (!w || !h) return true;
    try {
      const entry = initShared();
      if (entry && entry.run(g, src, i, kind, p, clock, map)) {
        lastBackend = 'webgl2';
        return true;
      }
    } catch (error) {
      disabled = true;
      shared = null;
      console.warn('改用画布着色器回退：', error.message);
    }
    lastBackend = 'canvas2d';
    S.software(g, i, kind, p, clock, map);
    return true;
  }

  MW.LensPixels = {
    draw,
    modes: S ? S.MODES.slice() : [],
    accelerated: (w, h) => {
      if (!shared || shared.gl.isContextLost()) return false;
      if (w == null) return true;
      if (h != null) return shared.usedSizes.has(w + 'x' + h);
      for (const k of shared.usedSizes) if (k.startsWith(w + 'x')) return true;
      return false;
    },
    backend: () => lastBackend,
  };
})(window.MW);
