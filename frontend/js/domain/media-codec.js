/* Layer: domain
 * Responsibility: Thin shell over the Rust rule kernel (`media.*` ops) for parsing/serializing echo-workshop media definition text; keeps the public names, UTF-16 offsets and a one-entry text cache. splitTop/parseVal stay as pure JS helpers for library-files.js replaceMediaPathExact (no rule duplicate).
 * Depends on: MW.Rules (WASM rule kernel); window.MW.Shared (roundTo) only for the kept pure helpers.
 * Exposes: MW.MediaCodec = { MEDIA_DEFAULTS, splitTop, parseVal, mediaArgs, splitArgs, parseMediaText, groupMedia, ser, argRange, patchMediaText }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  const call = (op, args) => MW.Rules.call(op, args);

  /* ---------------- 媒体定义解析（Rust media.parseDefs；前端直读，改完即时生效） ---------------- */
  // 一行缓存：同一份文本重复解析（媒体库/属性页每帧都会问）直接复用
  let cacheKey = null, cacheVal = null;
  function parseDefsCached(text) {
    const key = String(text == null ? '' : text);
    if (cacheKey === key && cacheVal) return cacheVal;
    cacheVal = call('media.parseDefs', { text: key }); cacheKey = key;
    return cacheVal;
  }
  // 默认值表惰性取自内核：模块加载时 MW.Rules 可能还没就绪，且 echo-normal.js 在顶层就捕获了它，故用 Proxy 逐键惰性
  let defaultsTable = null;
  const defaults = () => (defaultsTable || (defaultsTable = call('media.defaults')));
  const MEDIA_DEFAULTS = new Proxy({}, {
    get: (_, k) => defaults()[k],
    has: (_, k) => k in defaults(),
    ownKeys: () => Reflect.ownKeys(defaults()),
    getOwnPropertyDescriptor: (_, k) => Reflect.getOwnPropertyDescriptor(defaults(), k),
  });

  /* 纯工具函数：只给 library-files.js replaceMediaPathExact 用，不算规则重复 */
  function splitTop(s) {
    // 按顶层逗号切分；尊重引号与 () [] {} 嵌套
    const parts = [];
    let depth = 0, cur = '', quote = '';
    for (let i = 0; i < s.length; i++) {
      const ch = s[i];
      if (quote) {
        cur += ch;
        if (ch === quote && s[i - 1] !== '\\') quote = '';
        continue;
      }
      if (ch === "'" || ch === '"') { quote = ch; cur += ch; continue; }
      if (ch === '(' || ch === '[' || ch === '{') depth++;
      if (ch === ')' || ch === ']' || ch === '}') depth--;
      if (ch === ',' && depth === 0) { parts.push(cur); cur = ''; continue; }
      cur += ch;
    }
    if (cur.trim()) parts.push(cur);
    return parts;
  }
  function parseVal(v) {
    v = String(v).trim();
    if (v === 'true' || v === 'True') return true;
    if (v === 'false' || v === 'False') return false;
    if (v === 'None' || v === 'null') return null;
    if (v === 'NA') return 'NA';
    if (/^'(.*)'$/s.test(v) || /^"(.*)"$/s.test(v)) return v.slice(1, -1).replace(/\\'/g, "'").replace(/\\"/g, '"');
    if (v.charAt(0) === '$') return v; // 对象引用，原样保留
    if ((v.charAt(0) === '(' && v.endsWith(')')) || (v.charAt(0) === '[' && v.endsWith(']'))) {
      const inner = v.slice(1, -1).trim();
      if (!inner) return [];
      return splitTop(inner).map(parseVal);
    }
    if (/^-?\d+(\.\d+)?$/.test(v)) return Number(v);
    return v;
  }

  // 单行 body 拼成一条合法定义再交给内核；假名 `x` 保证键名合法
  function defsOfBody(body, type) {
    const prefix = 'x = ' + type + '(';
    const def = call('media.parseDefs', { text: prefix + body + ')' }).defs[0];
    return { def, prefix };
  }
  // 命名和位置参数共用分词。路径里的等号不是参数名，编辑时保留原来的空格。
  function mediaArgs(body, type) {
    const { def, prefix } = defsOfBody(body, type);
    return def ? def.args.map((a) => ({ key: a.key, raw: a.raw, start: a.start - prefix.length, end: a.end - prefix.length })) : [];
  }
  function splitArgs(body, type) {
    const { def } = defsOfBody(body, type);
    return def ? def.named : {};
  }
  function parseMediaText(text) {
    // args 浅拷贝：缓存对象对外只读，调用方临时改字段不会污染下一次解析。
    return parseDefsCached(text).defs.map((d) => ({ name: d.name, type: d.type, args: { ...d.named }, line: d.line }));
  }
  function groupMedia(media, typeMeta) {
    const g = {};
    (media || []).forEach((m) => {
      const ed = typeMeta?.[m.type]?.editor;
      if (!ed) return;
      (g[ed] = g[ed] || []).push(m);
    });
    return g;
  }

  /* ---------------- 写入媒体参数 ---------------- */
  function ser(v) { return call('media.ser', { value: v === undefined ? null : v }); }
  /** 在媒体行里找到某个顶层 key=value 的 value 起止位置；缺失返回 null（line 是单行，偏移相对该行） */
  function argRange(line, key) {
    const def = call('media.parseDefs', { text: String(line) }).defs[0];
    const arg = def ? def.args.filter((a) => a.key === key).pop() : null;
    return arg ? { start: arg.start, end: arg.end } : null;
  }
  function patchMediaText(text, name, key, value, type) {
    const r = call('media.patchArg', { text: String(text || ''), name, key: key == null ? null : key, value: value === undefined ? null : value, ...(type ? { type } : {}) });
    return r.def ? r.text : null;
  }

  MW.MediaCodec = {
    MEDIA_DEFAULTS,
    splitTop,
    parseVal,
    mediaArgs,
    splitArgs,
    parseMediaText,
    groupMedia,
    ser,
    argRange,
    patchMediaText,
  };
})();
