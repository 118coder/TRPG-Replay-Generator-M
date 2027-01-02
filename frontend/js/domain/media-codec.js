/* Layer: domain
 * Responsibility: Thin shell over the Rust rule kernel (`media.*` ops) for parsing/serializing echo-workshop media definition text; keeps the public names, UTF-16 offsets and a one-entry text cache.
 * Depends on: MW.Rules (WASM rule kernel).
 * Exposes: MW.MediaCodec = { MEDIA_DEFAULTS, mediaArgs, splitArgs, parseMediaText, groupMedia, ser, argRange, patchMediaText, appendBackground }.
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

  // 单行 body 拼成一条合法定义再交给内核；假名 `x` 保证键名合法
  function defsOfBody(body, type) {
    const prefix = 'x = ' + type + '(';
    const def = call('media.parseDefs', { text: prefix + body + ')' }).defs[0];
    return { def, prefix };
  }
  // 命名和位置参数共用分词。路径里的等号不是参数名，编辑时保留原来的空格。
  function mediaArgs(body, type) {
    const { def, prefix } = defsOfBody(body, type);
    return def ? def.args.map((a) => ({ key: a.key, raw: a.raw, value: a.value, start: a.start - prefix.length, end: a.end - prefix.length })) : [];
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

  function appendBackground(doc, src, wantedName) {
    if (!doc) return null;
    const defs = MEDIA_DEFAULTS.Background;
    if (!defs) return null;
    const media = parseMediaText(doc.media || '');
    const existing = media.find((m) => m.args?.filepath === src);
    if (existing?.name) return existing.name;
    let name = wantedName || '新建背景';
    while (media.some((m) => m.name === name)) name += '_new';
    const body = defs.map(([k, v]) => {
      const val = k === 'filepath' && src != null ? src : (Array.isArray(v) ? JSON.parse(JSON.stringify(v)) : v);
      return k + '=' + ser(val);
    }).join(',');
    if (MW.mark) MW.mark('新建背景');
    doc.media = String(doc.media || '').replace(/\s*$/, '') + '\n' + name + ' = Background(' + body + ')';
    if (MW.S?.ui) MW.S.ui.dirty = true;
    MW.compileNow?.();
    MW.emit?.('doc');
    return name;
  }

  MW.MediaCodec = {
    MEDIA_DEFAULTS,
    mediaArgs,
    splitArgs,
    parseMediaText,
    groupMedia,
    ser,
    argRange,
    patchMediaText,
    appendBackground,
  };
})();
