/* 统一「特效动作」语法层（Rust 规则内核薄壳）。
 * 命名范围：`时间=(开始帧,结束帧)`、主数值 `强度=(起始值,结束值)`；键名按当前语言显示。
 *
 * 规范写法（中文显示）：
 *   <特效:闪白>:时间=(0,24),强度=(0.9,0.9),颜色=#fff8ea
 * 内部保存（英文）：
 *   <fx:fx.flash>:time=(0,24),amount=(0.9,0.9),color=#fff8ea
 *
 * 解析/规格/补全状态机的唯一实现在 Rust `features/perf/show/dispatch.rs`（op `show.*`）；
 * 本文件只保留目录查询（读 MW.S.perfCatalog）、多语言显示名与薄包装。
 */
(function (MW) {
  'use strict';
  const TIME_KEYS = new Set(['dur', 'frames', 'at', 'hold', 'track']);
  const SKIP_TAGS = new Set(['at', 'perf']);
  const GROUP_ZH = { lens: '画面滤镜', flash: '瞬时特效', mood: '氛围', camera: '镜头', particle: '粒子天气',
    curtain: '幕布', transition: '转场', act: '立绘表演', text: '文字', video: '视频', audio: '声音', flow: '时间与流程', misc: '天气与道具' };
  const rule = (op, args = {}) => MW.Rules.call(op, args);

  let syntheticDefs = null;
  function synthetic() {
    if (!syntheticDefs) syntheticDefs = rule('show.synthetic');
    return syntheticDefs;
  }
  function catalog() { return MW.S?.perfCatalog?.effects || []; }
  function effects() { return [...catalog().filter((e) => e && !SKIP_TAGS.has(e.tag)), ...synthetic()]; }
  function find(id) {
    return catalog().find((e) => e && e.id === id && !SKIP_TAGS.has(e.tag))
      || synthetic().find((e) => e.id === id) || null;
  }

  const specCache = new WeakMap();
  function spec(def) {
    const empty = { fields: [], primary: null, timeParam: 'dur', supportsTarget: false };
    if (!def || typeof def !== 'object') return empty;
    let s = specCache.get(def);
    if (!s) { s = rule('show.spec', { def }); specCache.set(def, s); }
    return s;
  }
  function fields(def) { return spec(def).fields || []; }
  function timeParam(def) { return spec(def).timeParam || 'dur'; }
  function primary(def) { return spec(def).primary || null; }
  function supportsTarget(def) { return !!def && !!spec(def).supportsTarget; }
  function extraFields(def, used) {
    const p = primary(def), skip = new Set([...TIME_KEYS, ...(p ? [p.key] : []), ...(used || [])]);
    return fields(def).filter((f) => !skip.has(f.key));
  }
  function fieldByKey(def, key) { return rule('show.fieldByKey', { def, key: String(key || '') }); }
  function groupLabel(def) { return GROUP_ZH[def?.group] || def?.group || '特效'; }

  let timeKeyList = null, timeKeyLex = null;
  function timeKeys() {
    const row = MW.CommandLanguages?.LEX?.['时间'] || null;
    if (!timeKeyList || timeKeyLex !== row) { timeKeyLex = row; timeKeyList = ['时间', ...(row || [])]; }
    return timeKeyList;
  }
  function isTimeKey(raw) {
    const t = String(raw == null ? '' : raw).trim();
    return !!t && (t === 'time' || timeKeys().includes(t));
  }

  function splitTop(text, seps = ',，') {
    return rule('show.splitTop', { text: text == null ? '' : String(text), seps: seps == null ? ',，' : String(seps) });
  }
  function splitEq(token) { return rule('show.splitEq', { token: token == null ? '' : String(token) }); }
  function decodeVal(raw) { return rule('show.decodeVal', { raw: raw == null ? '' : String(raw) }); }
  function quoteVal(v) { return rule('show.quoteVal', { value: v == null ? '' : String(v) }); }
  function parseTuple(token) { return rule('show.parseTuple', { token: token == null ? '' : String(token) }); }
  function formatTuple(vals) { return '(' + vals.join(',') + ')'; }
  function num(v) { return v === undefined ? null : rule('show.num', { value: v }); }
  function fmtNum(raw) { return rule('show.fmtNum', { raw: String(raw) }); }

  /** 解析参数体：只接受命名参数 `键=值` / `键=(起始,结束)`。 */
  function parseEntries(def, body) {
    const r = rule('show.parseEntries', { def, body: body == null ? '' : String(body), timeKeys: timeKeys() });
    r.used = new Set(r.used || []);
    return r;
  }
  function parseBody(def, body) {
    const r = parseEntries(def, body);
    const extras = r.extras.map((e) => {
      if (e.kind === 'bare') return e.value;
      if (e.kind === 'named') return e.key + '=' + e.value;
      if (e.kind === 'namedTuple') return e.key + '=' + formatTuple(e.vals);
      if (e.kind === 'partial') return e.key + '=';
      return e.token || '';
    });
    return { time: r.time ? r.time.vals : null, value: r.value ? r.value.vals : null, extras, error: r.error, entries: r.entries };
  }

  // 给 Tab 补全判断当前位置：time / value / extra / extra_value / typing
  function bodyState(def, body) {
    if (!def) return { stage: 'none' };
    const r = rule('show.bodyState', { def, body: body == null ? '' : String(body), timeKeys: timeKeys() });
    r.def = def;
    return r;
  }

  /** 解析内部演出模板行：<compose>:name=...,time=(0,帧数),data={...}。 */
  function composeInfo(line) { return rule('show.composeInfo', { line: line == null ? '' : String(line) }); }

  // 解析内部新语法行：<fx:动作=目标>:参数体
  function parseInternalLine(line) {
    const p = rule('show.parseInternal', { line: line == null ? '' : String(line) });
    if (!p) return null;
    const def = find(p.action);
    if (!def) return null;
    return { def, action: p.action, target: p.target || '', body: p.body || '', raw: p.raw };
  }
  function resolveActionToken(token, lang) {
    const raw = String(token == null ? '' : token).trim();
    if (!raw) return null;
    const byId = find(raw);
    if (byId) return byId;
    for (const def of effects()) {
      if (raw === def.name || raw === displayName(def, lang)) return def;
    }
    return null;
  }
  function displayName(def, lang) {
    const L = MW.CommandLanguages;
    const base = L?.label ? L.label(def.name, lang) : def.name;
    const dups = effects().filter((e) => e.name === def.name);
    if (dups.length <= 1) return base;
    const suffix = L?.label ? L.label(groupLabel(def), lang) : groupLabel(def);
    return base + '·' + suffix;
  }
  function internalLine(def, target, body) {
    return `<fx:${def.id}${target ? '=' + target : ''}>:${body}`;
  }

  MW.ShowSyntax = {
    TIME_KEYS, effects, find, fields, timeParam, primary, supportsTarget, extraFields,
    splitTop, splitEq, decodeVal, quoteVal, parseTuple, formatTuple, num, fmtNum,
    parseEntries, parseBody, bodyState, parseInternalLine, composeInfo, resolveActionToken, displayName, internalLine, groupLabel,
    isTimeKey, fieldByKey, timeParamValue: timeParam,
  };
})(window.MW);
