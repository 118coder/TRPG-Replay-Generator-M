/* Layer: shared
 * Responsibility: Shared PNG private-chunk codec (CRC32 + pack/unpack) and resource path helpers for Spine and Live2D portraits.
 * Depends on: browser Web APIs only.
 * Exposes: MW.Shared.RigPack = { four, crc, packChunk, unpackChunk, keyOf, normalPath, pathOf, directory, imageFile, imgStem, selectSource }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  const enc = new TextEncoder();
  const dec = new TextDecoder();

  const four = (n) => {
    const b = new Uint8Array(4);
    new DataView(b.buffer).setUint32(0, n);
    return b;
  };
  const crcTable = Uint32Array.from({ length: 256 }, (_, i) => {
    for (let j = 0; j < 8; j++) i = i & 1 ? 0xedb88320 ^ (i >>> 1) : i >>> 1;
    return i;
  });
  function crc(bytes) {
    let n = -1;
    for (const b of bytes) n = crcTable[(n ^ b) & 255] ^ (n >>> 8);
    return four(~n);
  }
  const tagWord = (tag) => ((tag.charCodeAt(0) << 24) | (tag.charCodeAt(1) << 16) | (tag.charCodeAt(2) << 8) | tag.charCodeAt(3)) >>> 0;

  async function packChunk({ tag, png, version, options, view, parts, metaErr, fail }) {
    const meta = enc.encode(JSON.stringify({ version, options, view, parts: parts.map((p) => [p.name, p.size]) }));
    if (meta.length > 65536) fail(metaErr || '文件名或动作名过长，请缩短后重新导入');
    const chunk = new Uint8Array(await new Blob([tag, four(meta.length), meta, ...parts]).arrayBuffer());
    return new Blob([png.slice(0, -12), four(chunk.length - 4), chunk, crc(chunk), png.slice(-12)], { type: 'image/png' });
  }

  async function unpackChunk({ tag, blob, limit, versions, maxParts, sizeErr, crcErr, partErr, missingErr, fail }) {
    if (blob.size > limit + 16 * 1024 * 1024) fail(sizeErr || '立绘文件过大');
    const bytes = new Uint8Array(await blob.arrayBuffer());
    const view = new DataView(bytes.buffer);
    const want = tagWord(tag);
    for (let i = 8; i + 12 <= bytes.length;) {
      const n = view.getUint32(i);
      const end = i + n + 8;
      if (end + 4 > bytes.length) break;
      if (view.getUint32(i + 4) === want) {
        if (!crc(bytes.subarray(i + 4, end)).every((v, k) => v === bytes[end + k])) fail(crcErr || '立绘数据校验失败');
        let at = i + 12;
        const len = view.getUint32(i + 8);
        if (len > 65536 || at + len > end) break;
        const info = JSON.parse(dec.decode(bytes.subarray(at, at + len)));
        at += len;
        if (!versions.includes(info.version) || !Array.isArray(info.parts) || info.parts.length > maxParts) break;
        const files = info.parts.map(([name, size]) => {
          if (typeof name !== 'string' || !Number.isSafeInteger(size) || size <= 0 || at + size > end) fail(partErr || '立绘中的素材不完整');
          const part = blob.slice(at, at + size);
          at += size;
          return new File([part], name);
        });
        if (at !== end || !info.options) break;
        return { files, options: info.options, view: info.version === 1 && versions.includes(2) ? null : info.view, version: info.version };
      }
      i = end + 4;
    }
    fail(missingErr || '找不到模型数据，请重新导入');
  }

  const keyOf = (s) => String(s || '').replace(/\\/g, '/').split('/').pop().toLowerCase();
  const normalPath = (value) => {
    const parts = [];
    for (const p of String(value).replace(/\\/g, '/').split('/')) {
      if (!p || p === '.') continue;
      if (p === '..') parts.pop();
      else parts.push(p);
    }
    return parts.join('/');
  };
  const pathOf = (f) => normalPath(f.webkitRelativePath || f.name);
  const directory = (path) => path.slice(0, path.lastIndexOf('/') + 1);
  const imageFile = (f) => /\.(png|jpe?g|webp)$/i.test(f.name);
  const imgStem = (s) => keyOf(s).replace(/\.(png|jpe?g|webp)$/i, '');

  function selectSource(files, test, wanted, kind, opts = {}) {
    const { allowFuzzy = false, singleFallback = false, singleKindFallback = false, dupMsg, fail } = opts;
    const raise = fail || ((m) => { throw Error(m); });
    const target = normalPath(wanted);
    const all = files.filter(test);
    const exact = all.filter((f) => pathOf(f) === target);
    if (exact.length === 1) return exact[0];
    const lower = all.filter((f) => pathOf(f).toLowerCase() === target.toLowerCase());
    if (lower.length === 1) return lower[0];
    const base = all.filter((f) => keyOf(f.name) === keyOf(target));
    if (base.length === 1) return base[0];
    if (allowFuzzy && !base.length) {
      const ws = imgStem(target);
      const same = all.filter((f) => imgStem(f.name) === ws);
      if (same.length === 1) return same[0];
      if (singleFallback && all.length === 1) return all[0];
    }
    if (singleKindFallback && !base.length && all.length === 1) return all[0];
    raise(base.length || exact.length > 1 ? (dupMsg || `${kind}重名，请选择完整文件夹以保留子目录`) : `缺少${kind} ${target}`);
  }

  MW.Shared = MW.Shared || {};
  MW.Shared.RigPack = { four, crc, packChunk, unpackChunk, keyOf, normalPath, pathOf, directory, imageFile, imgStem, selectSource };
})();
