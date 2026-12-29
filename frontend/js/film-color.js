/* 晴窗调色表（Rust/WASM 薄桥）。
 * 内置 28 款色表配方、基础调色 3D LUT 构建、Adobe .cube 解析与三线性重采样均固化在
 * Rust `crates/kernel/src/film_color.rs`，原生 `/api/rules` 与浏览器 WASM 共用同一真值。
 * RGB 顺序：红最快、蓝最慢。自定义色表内嵌在合成行，换电脑无需再找源文件。 */
(function (MW) {
  'use strict';
  const clamp = (x) => Math.min(1, Math.max(0, x));
  // 需与 Rust `film_color::look_names()` 严格一致（由 test_kernel_rules.mjs 强制校验）。
  // 脚本同步解析时即提供给 optics.js 构建下拉菜单，无需等待 WASM 异步初始化。
  const looks = [
    '原始色彩', '室内暖调', '冷夜色调', '棕褐回忆', '胶片暖黄', '褪色回忆',
    '复古港风', '青橙电影', '黄昏金调', '月夜蓝调', '阴郁冷灰', '经典黑白',
    '高反差黑白', '清新日系', '樱花粉调', '森林绿调', '赛博霓虹', '梦境柔光',
    '克苏鲁幽绿', '猩红警戒', '雪国冰蓝', '蒸汽波紫青', '深海幽影', '和风浮世绘',
    '老报纸泛黄', '翡翠森林', '暮紫幻境', '胶片高感',
  ];

  function bytesToB64(bytes) {
    let s = '';
    for (let j = 0; j < bytes.length; j += 8192) {
      s += String.fromCharCode(...bytes.subarray(j, j + 8192));
    }
    return btoa(s);
  }
  function b64ToBytes(b64) {
    const s = atob(b64);
    const out = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
    return out;
  }

  function sample(out, a, n, r, g, b) {
    const x = clamp(r) * (n - 1), y = clamp(g) * (n - 1), z = clamp(b) * (n - 1);
    const x0 = Math.min(n - 2, Math.floor(x)), y0 = Math.min(n - 2, Math.floor(y)), z0 = Math.min(n - 2, Math.floor(z));
    const dx = x - x0, dy = y - y0, dz = z - z0, row = n * 3, slice = row * n, base = z0 * slice + y0 * row + x0 * 3;
    for (let j = 0; j < 3; j++) {
      const m = base + j, h = m + slice;
      const lo = (a[m] * (1 - dx) + a[m + 3] * dx) * (1 - dy) + (a[m + row] * (1 - dx) + a[m + row + 3] * dx) * dy;
      const hi = (a[h] * (1 - dx) + a[h + 3] * dx) * (1 - dy) + (a[h + row] * (1 - dx) + a[h + row + 3] * dx) * dy;
      out[j] = lo + (hi - lo) * dz;
    }
    return out;
  }

  function cube(text) {
    if (!MW.Rules?.ready) throw Error('调色规则内核尚未就绪，请稍后重试');
    return MW.Rules.call('film.parseCube', { text });
  }

  async function png(file) {
    const header = new DataView(await file.slice(0, 24).arrayBuffer());
    if (header.byteLength < 24 || header.getUint32(0) !== 0x89504e47) throw Error('不是有效的 PNG 色表');
    const w = header.getUint32(16), h = header.getUint32(20), n = Math.round(Math.cbrt(w * h));
    if (n < 2 || n > 65 || n ** 3 !== w * h || w % n || h % n) throw Error('请选择规范的色表图，如 512×512 宫格或 256×16 长条');
    const img = await createImageBitmap(file, { colorSpaceConversion: 'none' });
    try {
      if (img.width !== w || img.height !== h) throw Error('色表图片尺寸不符');
      const c = document.createElement('canvas'); c.width = w; c.height = h;
      const g = c.getContext('2d'); g.drawImage(img, 0, 0);
      const px = g.getImageData(0, 0, w, h).data;
      const rgb = new Uint8Array(n ** 3 * 3);
      let i = 0;
      for (let b = 0; b < n; b++) for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
        const j = 4 * ((Math.floor(b / (w / n)) * n + y) * w + (b * n) % w + x);
        if (px[j + 3] !== 255) throw Error('色表不能含透明像素');
        rgb[i++] = px[j]; rgb[i++] = px[j + 1]; rgb[i++] = px[j + 2];
      }
      if (!MW.Rules?.ready) throw Error('调色规则内核尚未就绪，请稍后重试');
      return MW.Rules.call('film.pack', { n, dataB64: bytesToB64(rgb) });
    } finally { img.close(); }
  }

  async function read(file) {
    if (!file.size || file.size > 20 * 1024 * 1024) throw Error('色表文件为空或超过 20 MB');
    if (/\.cube$/i.test(file.name)) return cube(await file.text());
    if (/\.png$/i.test(file.name)) return png(file);
    throw Error('请选择 .cube 或 PNG 格式的色表');
  }

  function unpack(raw) {
    if (typeof raw !== 'string' || raw.length > 144000) return null;
    const colon = raw.indexOf(':');
    if (colon < 1) return null;
    const n = +raw.slice(0, colon);
    if (!Number.isInteger(n) || n < 2 || n > 33) return null;
    const expectedB64 = Math.ceil((3 * n ** 3) / 3) * 4;
    if (raw.length !== colon + 1 + expectedB64) return null;
    try {
      const bytes = b64ToBytes(raw.slice(colon + 1));
      if (bytes.length === 3 * n ** 3) return { n, bytes };
    } catch {}
    return null;
  }

  const cache = new Map();
  function table(p) {
    const id = p.look === '自定义' ? 'custom:' + p.lutdata : p.look ? 'look:' + p.look : 'basic:' + JSON.stringify([p.exposure, p.brightness, p.contrast, p.saturation, p.warmth, p.tone, p.mix]);
    if (cache.has(id)) return cache.get(id);
    let t = null;
    if (p.look === '自定义') {
      t = unpack(p.lutdata);
    } else if (MW.Rules?.ready) {
      const res = !p.look
        ? MW.Rules.call('film.basicTable', {
            exposure: +p.exposure || 0,
            brightness: +p.brightness || 0,
            contrast: +p.contrast || 0,
            saturation: p.saturation == null ? 1 : +p.saturation,
            warmth: +p.warmth || 0,
            tone: p.tone || '原色',
            mix: p.mix == null ? 1 : +p.mix,
          })
        : MW.Rules.call('film.lookTable', { look: looks.includes(p.look) ? p.look : looks[0] });
      if (res && res.n && res.bytesB64) t = { n: res.n, bytes: b64ToBytes(res.bytesB64) };
    }
    if (!t) return null;
    if (cache.size >= 36) cache.delete(cache.keys().next().value);
    cache.set(id, t);
    return t;
  }

  function pixels(buf, map, mix) {
    const out = [0, 0, 0], a = map.bytes, n = map.n;
    for (let i = 0; i < buf.length; i += 4) {
      if (!buf[i + 3]) continue;
      sample(out, a, n, buf[i] / 255, buf[i + 1] / 255, buf[i + 2] / 255);
      for (let j = 0; j < 3; j++) buf[i + j] += (out[j] - buf[i + j]) * mix;
    }
  }

  function exportCube(p, title) {
    if (!MW.Rules?.ready) throw Error('调色规则内核尚未就绪，请稍后重试');
    const q = p || {};
    const payload = q.look === '自定义' && q.lutdata
      ? { raw: q.lutdata, title: title || '自定义色表' }
      : q.look
        ? { look: looks.includes(q.look) ? q.look : looks[0], title: title || q.look }
        : {
            title: title || '基础调色',
            exposure: +q.exposure || 0,
            brightness: +q.brightness || 0,
            contrast: +q.contrast || 0,
            saturation: q.saturation == null ? 1 : +q.saturation,
            warmth: +q.warmth || 0,
            tone: q.tone || '原色',
            mix: q.mix == null ? 1 : +q.mix,
          };
    return MW.Rules.call('film.exportCube', payload);
  }

  function rgbaToB64(rgbaBytes) {
    const bytes = rgbaBytes instanceof Uint8Array
      ? rgbaBytes
      : new Uint8Array(rgbaBytes.buffer, rgbaBytes.byteOffset || 0, rgbaBytes.byteLength);
    return bytesToB64(bytes);
  }

  function histogram(rgbaBytes) {
    if (!MW.Rules?.ready) throw Error('调色规则内核尚未就绪，请稍后重试');
    return MW.Rules.call('film.histogram', { rgbaB64: rgbaToB64(rgbaBytes) });
  }

  function autoWhiteBalance(rgbaBytes) {
    if (!MW.Rules?.ready) throw Error('调色规则内核尚未就绪，请稍后重试');
    return MW.Rules.call('film.autoWhiteBalance', { rgbaB64: rgbaToB64(rgbaBytes) });
  }

  function cdlTable(params) {
    if (!MW.Rules?.ready) throw Error('调色规则内核尚未就绪，请稍后重试');
    return MW.Rules.call('film.cdlTable', params || {});
  }

  function vectorscope(rgbaBytes) {
    if (!MW.Rules?.ready) throw Error('调色规则内核尚未就绪，请稍后重试');
    return MW.Rules.call('film.vectorscope', { rgbaB64: rgbaToB64(rgbaBytes) });
  }

  MW.FilmColor = { looks, table, read, pixels, parseCube: cube, unpack, exportCube, histogram, autoWhiteBalance, cdlTable, vectorscope };
})(window.MW);
