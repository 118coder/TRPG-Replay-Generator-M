/* 回声工坊：M · 前端内核（状态 / API / 剧本编辑 / 撤销 / 诊断） */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});

  // 产品对外版本（检查更新 / 关于页 / 首页统一读这里；与 Cargo.toml / src-tauri/tauri.conf.json 同步，纯数字兼容 updater.rs）。
  MW.PRODUCT_VERSION = '0.2.1';

  /* ---------------- 原生 UI 对话框（替代浏览器 confirm/prompt/alert） ----------------
   * 浏览器原生弹窗在 Tauri 里会带 "127.0.0.1:端口 显示" 的浏览器标题，不是应用原生窗口。
   * 这里用应用自己的 DOM 弹窗，返回 Promise，调用方 await 即可。
   */
  const nativeDialog = MW.Features.Core.createNativeDialogs(MW);
  MW.native = nativeDialog;

  /* ---------------- 工具 ---------------- */
  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const clone = (v) => (typeof structuredClone === 'function' ? structuredClone(v) : JSON.parse(JSON.stringify(v)));
  const uid = (() => { let i = 0; return (p = 'x') => `${p}${++i}`; })();
  const debounce = (fn, ms) => { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; };
  const pad2 = (n) => String(n).padStart(2, '0');

  function fmtTime(frames, fps = 30, withFrames = false) {
    frames = Math.max(0, frames || 0);
    const total = frames / fps;
    const m = Math.floor(total / 60), s = total % 60;
    const base = `${pad2(m)}:${s.toFixed(2).padStart(5, '0')}`;
    return withFrames ? `${base} · ${Math.round(frames)}f` : base;
  }
  function fmtDur(frames, fps = 30) {
    const sec = frames / fps;
    return sec >= 60 ? `${Math.floor(sec / 60)}分${(sec % 60).toFixed(0)}秒` : `${sec.toFixed(1)}s`;
  }
  function niceName(s) { return String(s || '').replace(/^bg:/, '').replace(/\.[a-z]+$/i, ''); }
  const icon = (id, cls = '') => `<svg${cls ? ` class="${cls}"` : ''} aria-hidden="true"><use href="#i-${id}"/></svg>`;
  const escapeRe = (s) => String(s).replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const cleanPath = (s) => {
    const stripMarks = (v) => String(v == null ? '' : v)
      .replace(/[\uFEFF\u200B-\u200F\u202A-\u202E]/g, '')
      .trim();
    let cur = stripMarks(s);
    while (cur.length >= 2) {
      const m = cur.match(/^(?:"(.*)"|'(.*)'|“(.*)”|‘(.*)’)$/s);
      if (!m) break;
      cur = stripMarks(m[1] ?? m[2] ?? m[3] ?? m[4] ?? '');
    }
    return cur.replace(/^["“”]+|["“”]+$/g, '').trim();
  };

  MW.$ = $; MW.$$ = $$; MW.clamp = clamp; MW.esc = esc; MW.clone = clone;
  MW.uid = uid; MW.debounce = debounce; MW.fmtTime = fmtTime; MW.fmtDur = fmtDur; MW.niceName = niceName;
  // 布局后、绘制前执行一次：借助 ResizeObserver 原生投递时机（此时 DOM/Style/Layout 都是干净的），
  // 在其中读几何或写 scrollTop/画 canvas 镜像都不会强排全页。多次同帧调用自动合并。
  const afterLayoutCbs = new Set();
  let afterLayoutRO = null;
  MW.afterLayoutOnce = (fn) => {
    afterLayoutCbs.add(fn);
    if (afterLayoutRO) return;
    afterLayoutRO = new ResizeObserver(() => {
      afterLayoutRO.disconnect(); afterLayoutRO = null;
      const cbs = [...afterLayoutCbs]; afterLayoutCbs.clear();
      for (const cb of cbs) { try { cb(); } catch (e) { console.error(e); } }
    });
    afterLayoutRO.observe(document.documentElement);
  };
  MW.icon = icon; MW.escapeRe = escapeRe; MW.cleanPath = cleanPath;

  /* ---------------- 事件 ---------------- */
  const handlers = new Map();
  MW.on = (name, fn) => {
    const list=handlers.get(name) || handlers.set(name, []).get(name);
    list.push(fn);
    return () => { const i=list.indexOf(fn); if(i>=0) list.splice(i,1); };
  };
  MW.emit = (name, data) => { (handlers.get(name) || []).forEach((fn) => { try { fn(data); } catch (e) { console.error('[event]', name, e); } }); };

  /* ---------------- 全局状态 ---------------- */
  const S = (MW.S = {
    ready: false,
    doc: null, tl: null, summary: null, catalog: null, projects: [], server: null,
    source: null, episodes: [], localBundle: null, avg: null,
    diags: { errors: [], warnings: [] },
    // 简易模式已移除；老用户 localStorage 里残留的 simple 迁移为 normal
    mode: (() => { const m = localStorage.getItem('mw.mode'); return (m === 'simple' ? 'normal' : m) || 'normal'; })(),
    selection: { line: 0 },
    time: 0, playing: false, speed: 1, loop: false,
    sound: localStorage.getItem('mw.sound') !== '0', volume: Number(localStorage.getItem('mw.volume') || 0.7),
    tts: localStorage.getItem('mw.tts') === '1',   // 对白语音朗读（浏览器 SpeechSynthesis），默认关，避免突然出声
    view: { grid: false, safe: false, subtitles: false, full: false, quality: 'preview', zoom: 1, coords: true, inspect: true, snap: true },
    ui: {
      libTab: 'cast', inspTab: 'content', dock: 'script', issuePanel: false,
      dockH: 196, tlH: 238, timelineMode: 'normal', focusInsp: false,
      snap: true, ripple: false, filterIssues: false, search: '',
      compileBusy: false, compileMs: 0, compileError: null,
      dirty: false, saving: false, lastSaved: 0, saveError: null,
      previewDoc: false,        // true = 舞台上现在是演出台的示例画面，不是用户的工程
      libPick: null,            // 素材箱当前选中的素材：右键时间轴片段时「从素材箱中替换」
      pendingScriptReveal: '',  // 普通模式选中剧本后，AVG 剧本树只在该时机自动展开/定位
      assistantOpen: false, startedAt: Date.now(),
    },
    undo: [], redo: [],
    _seq: 0,
  });

  /* ---------------- API ---------------- */
  const coreState = {
    get cachedLines() { return cachedLines; }, set cachedLines(v) { cachedLines = v; },
    get cachedRaw() { return cachedRaw; }, set cachedRaw(v) { cachedRaw = v; },
    get compileTimer() { return compileTimer; }, set compileTimer(v) { compileTimer = v; },
    get compiling() { return compiling; }, set compiling(v) { compiling = v; },
    get editingUntil() { return editingUntil; }, set editingUntil(v) { editingUntil = v; },
    get live() { return live; }, set live(v) { live = v; },
    get pendingCompile() { return pendingCompile; }, set pendingCompile(v) { pendingCompile = v; },
    get pointerBusy() { return pointerBusy; }, set pointerBusy(v) { pointerBusy = v; },
    get polling() { return polling; }, set polling(v) { polling = v; },
    get previewHead() { return previewHead; }, set previewHead(v) { previewHead = v; },
    get replacing() { return replacing; }, set replacing(v) { replacing = v; },
    get realFor() { return realFor; }, set realFor(v) { realFor = v; },
    get indexedTimeline() { return indexedTimeline; }, set indexedTimeline(v) { indexedTimeline = v; },
    get byLine() { return byLine; }, set byLine(v) { byLine = v; },
  };
  const { request, baseURL, timingInput, projectContext, compileForPreview, exportDoc, API } = MW.Features.Core.createCoreApi({
    MW,
    st: coreState,
    S,
    esc,
    editorStamp: (...a) => editorStamp(...a),
    lines: (...a) => lines(...a),
    parseLine: (...a) => parseLine(...a),
  });
  const { lineTable, historySelection, pushUndo, undo, redo, applyScript, mutateScript, dialogParts, lines } = MW.Features.Core.createCoreDoc({
    MW,
    st: coreState,
    S,
    clamp,
    clone,
    compileNow: (...a) => compileNow(...a),
    newLineIdentity: (...a) => newLineIdentity(...a),
    parseLine: (...a) => parseLine(...a),
  });
  const { editorStamp, receiveReady, pullEditor, unpackPreview, compileLatest, drainCompiles, flushCompile, queueCompile, compileNow } = MW.Features.Core.createCoreCompile({
    MW,
    st: coreState,
    S,
    getPreviewClient: () => previewClient,
    request: (...a) => request(...a),
    API: (...a) => API(...a),
    applyScript: (...a) => applyScript(...a),
    newLineIdentity: (...a) => newLineIdentity(...a),
    pushUndo: (...a) => pushUndo(...a),
  });
  const { docSignature, deferredConflicts } = MW.Features.Core.createCoreProject({
    MW,
    st: coreState,
    S,
    API: (...a) => API(...a),
    compileNow: (...a) => compileNow(...a),
    projectContext: (...a) => projectContext(...a),
  });
  /* ---------------- 文档操作 ---------------- */
  // 时轴、卡片和检索经常在一次绘制里按行读上千次。按原文缓存；可写数组仍逐次复制。
  let cachedRaw, cachedLines=[];
  /* ---------------- 富文本 ---------------- */
  // 旧版内核仅在传入图标表时处理手动换行。无图标的文本也走同一 Rust 分支。
  const manualLabel = /\[(?:#|p|n|r|\^)\]/;
  function parseRich(text,glyphs){
    text=String(text??'');
    return MW.Rules.call('richText',{text,glyphs:glyphs??(manualLabel.test(text)?{}:undefined)});
  }
  const normalizedSpans=new WeakMap();
  MW.displaySpans=b=>{
    const spans=b.spans||[];
    if(normalizedSpans.has(spans))return normalizedSpans.get(spans);
    const result=spans.some(s=>manualLabel.test(s.text))&&b.text?parseRich(b.text,b.glyphs):spans;
    normalizedSpans.set(spans,result);return result;
  };
  MW.parseRich = parseRich;
  // 多人同屏时，后面的人是陪衬，不要把一句对白读两次或叠画两个对话框。
  MW.dialogueText = (d) => {
    const sp=d?.speakers?.[0], text=String(d?.text||''), name=sp?.name||'';
    // 无专属气泡的临时人物可以借旁白出场，回声仍能直接显示「姓名：台词」。
    const m=/^(?:旁白|NPC)$/.test(name)&&text.match(/^([\p{L}\d·]{1,12})[：:]\s*(?=[“「『"])/u);
    return m?{name:m[1],text:text.slice(m[0].length)}:{name:name.replace(/^NPC(?=[\u4e00-\u9fff])/u,''),text};
  };
  // 轨道标签和字幕反复取同一行；仅缓存纯字符串，不共享可变样式对象。
  const plainText=new Map();
  MW.on('project',()=>plainText.clear());
  MW.plain = (text) => {
    if(plainText.has(text))return plainText.get(text);
    const result=parseRich(text).map(s=>s.text).join('')||'';
    if(typeof text==='string'&&text.length<=2048){
      if(plainText.size>=1024)plainText.delete(plainText.keys().next().value);
      plainText.set(text,result);
    }
    return result;
  };
  function richHTML(text) {
    return parseRich(text).map((s) => {
      let st = '';
      if (s.fg) st += `color:${esc(s.fg)};`;
      if (s.bg) st += `background:${esc(s.bg)};`;
      if (s.fs) st += `font-size:${clamp(s.fs, 10, 72)}px;`;
      const cls = ['rt' + (s.bold ? '-b' : ''), s.italic ? 'rt-i' : '', s.underline ? 'rt-u' : '', s.strike ? 'rt-x' : ''].filter(Boolean).join(' ');
      return `<span class="${cls}" style="${st}">${esc(s.text).replace(/\n/g,'<br>')}</span>`;
    }).join('');
  }
  MW.richHTML = richHTML;

  /** 行类型解析（用于段落卡片） */
  function parseLine(raw) {
    const s = String(raw == null ? '' : raw);
    const t = MW.SoundMagic?.visual(s.trim())??s.trim();
    if (!t) return { type: 'blank' };
    if (t.startsWith('#')) {
      const isChapter = /^#s(\s|$)/.test(t);
      return { type: 'comment', chapter: isChapter, text: t.slice(1).trim(), title: isChapter ? t.replace(/^#s\s*/, '') : '' };
    }
    if (t.startsWith('[')) {
      const m = t.match(/^\[([^\]]+)\](?:<([^>]+)>)?:([\s\S]*)$/);
      if (m) {
        const speakers = m[1].split(',').map((p) => {
          p = p.trim();
          const cm = p.match(/^(.+?)(?:\((\d*)\))?(?:\.([\w\u4e00-\u9fa5]+))?$/);
          return cm ? { name: cm[1].trim(), alpha: cm[2] ? parseInt(cm[2], 10) : null, subtype: cm[3] || 'default' } : { name: p, subtype: 'default' };
        }).filter((x) => x.name);
        let body = m[3];
        const sounds = [];
        body = body.replace(/\{([^{}]*)\}/g, (_, inner) => { sounds.push(inner); return ''; });
        let effect = null;
        const em = body.match(/<([^<>]+)>(\s*)$/);
        if (em) { effect = em[1]; body = body.slice(0, em.index); }
        return { type: 'dialog', speakers, method: m[2] || null, effect, text: body, sounds, raw };
      }
    }
    let m = t.match(/^<(background|animation|bubble)>(?:<([^>]+)>)?:([\s\S]*)$/);
    if (m) return { type: 'place', what: m[1], method: m[2] || null, target: m[3].trim(), raw };
    m = t.match(/^<(dice|hitpoint)>:([\s\S]*)$/);
    if (m) return { type: m[1], body: m[2], raw };
    m = t.match(/^<fx:([A-Za-z0-9_]+\.[A-Za-z0-9_.-]+)(?:=([^<>]*))?>:([\s\S]*)$/);
    if (m) return { type: 'fx', kind: 'fx', action: m[1], target: m[2] || '', body: m[3], raw };
    m = t.match(/^<([A-Za-z]+|set|move|table)(?::([^>]+))?>:([\s\S]*)$/);
    if (m) return { type: 'command', cmd: m[1], target: m[2] || '', body: m[3], raw };
    return { type: 'raw', text: t, raw };
  }
  MW.parseLine = parseLine;

  /* ---------------- 覆盖层 ---------------- */
  MW.getOv = (line) => (S.doc && S.doc.overrides && S.doc.overrides.lines[String(line)]) || {};
  MW.ensureOv = (line) => {
    const o = S.doc.overrides.lines;
    if (!o[String(line)]) o[String(line)] = {};
    return o[String(line)];
  };
  // 稳定行身份保存在工程覆盖层中，不依赖易变的 RGL 行号；行编辑/移动由 applyScript 同步迁移。
  function newLineIdentity() {
    return globalThis.crypto?.randomUUID?.() || `mw-${Date.now().toString(36)}-${Math.random().toString(36).slice(2,12)}`;
  }
  MW.lineIdentity = (line, create=true) => {
    if (!S.doc || !line) return null;
    const ov=MW.getOv(line);
    const entries=Object.entries(S.doc.overrides?.lines||{});
    const used=new Set(entries.filter(([n])=>Number(n)!==Number(line)).map(([,v])=>v?.id).filter(Boolean));
    if (ov.id && !used.has(ov.id)) return ov.id;
    if (!create) return null;
    let id; do { id=newLineIdentity(); } while(used.has(id));
    MW.ensureOv(line).id=id;
    S.ui.dirty=true;
    return id;
  };
  MW.lineByIdentity = id => {
    if (!id || !S.doc) return 0;
    for (const [line,ov] of Object.entries(S.doc.overrides?.lines||{})) if (ov?.id===id) return Number(line)||0;
    return 0;
  };
  MW.cloneLineOverrideTo = (line, source) => {
    if(!S.doc||!line)return null;
    const copied=clone(source||{});
    if(!Object.keys(copied).length)return copied;
    S.doc.overrides.lines[String(line)]=copied;
    if(copied.id||copied.fade){
      const id=MW.lineIdentity(line,true);
      copied.id=id;
      if(copied.fade)copied.fade={...copied.fade,id};
    }
    S.ui.dirty=true;
    MW.emit('overrides',{line});
    return copied;
  };
  MW.lineIdentityConflicts = () => clone(S.doc?.overrides?.lineConflicts || []);
  MW.resolveLineIdentityConflict = (id, line) => {
    const conflicts=S.doc?.overrides?.lineConflicts||[],index=conflicts.findIndex(x=>x.id===id),item=conflicts[index];
    if(!item||!line||MW.getLine(line)!==item.raw||MW.parseLine(item.raw).type!=='dialog')return false;
    if(Object.keys(MW.getOv(line)).length){MW.toast('目标对白已有覆盖属性，请先选择空白目标行。','warn');return false;}
    pushUndo('恢复对白身份冲突');
    const value=clone(item.overrideData||{}),used=new Set(Object.entries(S.doc.overrides.lines||{}).filter(([n])=>Number(n)!==Number(line)).map(([,v])=>v?.id).filter(Boolean));
    if(!value.id||used.has(value.id))value.id=MW.lineIdentity(line,true);
    if(value.fade)value.fade={...value.fade,id:value.id};
    S.doc.overrides.lines[String(line)]=value;conflicts.splice(index,1);
    S.ui.dirty=true;MW.emit('line-conflicts',{count:conflicts.length});MW.emit('doc');
    compileNow();MW.toast('对白身份和覆盖属性已恢复','ok');return true;
  };
  MW.discardLineIdentityConflict = id => {
    const conflicts=S.doc?.overrides?.lineConflicts||[],index=conflicts.findIndex(x=>x.id===id);
    if(index<0)return false;
    pushUndo('丢弃对白身份冲突');conflicts.splice(index,1);S.ui.dirty=true;
    MW.emit('line-conflicts',{count:conflicts.length});MW.emit('doc');compileNow();MW.toast('已丢弃暂存的对白覆盖属性','warn');return true;
  };

  MW.fadeKeys = fade => fade.keys?.length ? clone(fade.keys) : [{t:0,o:0,e:'匀速'},{t:fade.frames,o:100,e:'匀速'}];
  MW.setFadeKeys = (line,keys) => {
    const fade=MW.getOv(line).fade;
    if(!fade || keys.length<2 || keys[0].t!==0 || keys.at(-1).t!==fade.frames || keys.at(-1).o!==100 ||
       keys.some(({t,o,e},i)=>!Number.isInteger(t)||(i&&t<=keys[i-1].t)||!Number.isInteger(o)||o<0||o>100||!Object.hasOwn(MW.SceneEngine.curves,e))) {
      MW.toast('关键帧需要按时间排列，透明度范围为 0 到 100。','warn');return false;
    }
    MW.setOv(line,{fade:{...fade,keys:clone(keys)}},{label:'编辑本句透明度'});return true;
  };
  MW.setLineFade = (line, durationFrames) => {
    const p=MW.parseLine(MW.getLine(line));
    if (p.type!=='dialog') return MW.toast('淡入只能添加到对白句子上','warn');
    const frames=Math.max(0,Math.min(600,Math.round(Number(durationFrames)||0)));
    const old=MW.getOv(line).fade,keys=old?.keys?.length?MW.fadeKeys(old):null;
    if(frames && keys){
      if(frames<keys.length-1){MW.toast('时长放不下所有透明度关键帧，请先删掉部分中间点。','warn');return false;}
      keys.forEach((k,i)=>{k.t=Math.min(frames-keys.length+1+i,Math.max(i?keys[i-1].t+1:0,Math.round(k.t*frames/old.frames)));});
    }
    const needsId=frames>0&&!MW.lineIdentity(line,false);
    if(needsId)pushUndo('设置本句淡入');
    const id=frames>0?MW.lineIdentity(line,true):null;
    return MW.setOv(line,{fade:frames ? {id,frames,anchor:old?.anchor||'dialogue-start',target:'speakers',...(keys?{keys}:{})} : null},{history:!needsId,label:frames?'设置本句淡入':'移除本句淡入'});
  };
  MW.setOv = (line, patch, opts = {}) => {
    if (!S.doc || !line) return;
    if (opts.history !== false) pushUndo(opts.label || '调整参数');
    const o = MW.ensureOv(line);
    Object.keys(patch).forEach((k) => { if (patch[k] === undefined || patch[k] === null) delete o[k]; else o[k] = patch[k]; });
    S.ui.dirty = true;
    MW.emit('overrides', { line });
    return compileNow();
  };
  MW.resetOv = (line) => {
    if (!S.doc) return;
    pushUndo('重置本行调整');
    delete S.doc.overrides.lines[String(line)];
    S.ui.dirty = true;
    compileNow();
  };

  /* ---------------- 诊断与修复 ---------------- */
  MW.diagFor = (line) => {
    const errors = (S.diags.errors || []).filter((e) => e.line === line);
    const warnings = (S.diags.warnings || []).filter((e) => e.line === line);
    return { errors, warnings };
  };
  MW.diagCount = () => (S.diags.errors || []).length + (S.diags.warnings || []).length;
  MW.diagTotal = () => ({
    errors: (S.diags.errors || []).length,
    warnings: (S.diags.warnings || []).length,
  });

  MW.fixChar = (line, newName) => {
    const raw = MW.getLine(line);
    const m = raw.match(/^\[([^\]]+)\]/);
    if (!m) return;
    const old = m[1].split(',')[0].trim().split('(')[0].split('.')[0];
    const head = m[1].replace(new RegExp('^(\\s*)' + MW.escapeRe(old) + '(?=$|[.,\\s(])'), (_, pad) => pad + newName);
    const next = raw.replace(/^\[[^\]]+\]/, '[' + head + ']');
    MW.replaceLine(line, next, `把「${old}」改成「${newName}」`);
  };
  MW.fixSubtype = (line, name, newSub) => {
    const raw = MW.getLine(line);
    const next = raw.replace(new RegExp('(^|[\\[,，\\s])' + MW.escapeRe(name) + '\\.[\\w\\u4e00-\\u9fa5]+'), (_, pre) => pre + name + '.' + newSub);
    MW.replaceLine(line, next, `换成差分「${newSub}」`);
  };
  MW.fixRemoveSubtype = (line, name) => {
    const raw = MW.getLine(line);
    const next = raw.replace(new RegExp('(^|[\\[,，\\s])' + MW.escapeRe(name) + '\\.[\\w\\u4e00-\\u9fa5]+'), (_, pre) => pre + name);
    MW.replaceLine(line, next, '改用默认差分');
  };
  MW.setPortrait = (name, subtype, key) => {
    if (!S.doc.portraits[name]) S.doc.portraits[name] = {};
    S.doc.portraits[name][subtype || 'default'] = key;
    S.ui.dirty = true;
    compileNow();
  };

  /* ---------------- 编译 ---------------- */
  // 一次只发送一个预览请求。未完成时只保留最后一次输入；不按键排长队，也不等停笔。
  let compileTimer=null, pendingCompile=null, compiling=null, previewHead=null;
  const previewClient=newLineIdentity();
  // 每次打开工程、切换剧本/自由编排都换一个身份；撤销、重做不换。旧窗口的迟到消息一律丢弃。
  let live=null, polling=false, editingUntil=0, pointerBusy=false, replacing=false, realFor=null, indexedTimeline=null, byLine=null;
  const resetLive=()=>{previewHead=null;live=null;};
  MW.on('project',resetLive);MW.on('edit-source',resetLive);
  MW.on('project-closed',()=>{
    const old=live;resetLive();
    if(old)request('/api/editor/sync',{key:old.key,close:true}).catch(()=>{});
  });
  MW.compileNow=compileNow;
  MW.scheduleCompile=(ms=0)=>{
    if(!S.doc)return;
    queueCompile();
    // 直接输入用微任务合并同一轮事件，不再经过浏览器的最小定时器延迟。
    if(ms<=0)flushCompile();
    else if(!compiling&&compileTimer==null)compileTimer=setTimeout(flushCompile,Math.min(6,ms));
  };

  /* ---------------- 选择与时间 ---------------- */
  MW.selectLine = (line, opts = {}) => {
    if (!line) { S.selection.line = 0; MW.emit('selection'); return; }
    const changed=S.selection.line!==line;
    S.selection.line = line;
    if (opts.seek !== false) {
      const seg = MW.stmtOfLine(line) || MW.segmentOfLine(line);
      if (seg) {
        if(S.playing)MW.emit('seeking');
        S.time = clamp(seg.start,0,Math.max(0,S.tl.totalFrames-1));
      }
    }
    MW.emit('selection',{reveal:opts.reveal??(changed&&opts.seek!==false)});
    MW.emit('tick');
  };
  MW.seekFrame = (f, opts = {}) => {
    if(S.playing)MW.emit('seeking');
    const total = S.tl ? S.tl.totalFrames : 0;
    S.time = clamp(Math.round(f), 0, Math.max(0, total - 1));
    if (opts.select !== false) {
      const seg = MW.segAt(S.time);
      if (seg && seg.line !== S.selection.line) { S.selection.line = seg.line; MW.emit('selection',{reveal:opts.reveal!==false,seek:true}); }
    }
    MW.emit('tick');
  };
  MW.play = () => {
    if (!S.tl || S.tl.totalFrames <= 0) return MW.toast('还没有可播放的内容', 'warn');
    S.playing = true;
    try { MW.resetPreviewClock?.(); MW.kickPreviewLoop?.(); } catch (e) {}
    MW.emit('playing');
  };
  MW.pause = () => { S.playing = false; MW.emit('playing'); };
  MW.togglePlay = () => (S.playing ? MW.pause() : MW.play());
  MW.gotoSeg = (dir) => {
    if (!S.tl) return;
    const segs = S.tl.segments.filter((s) => s.frames > 0);
    const cur = MW.segAt(S.time);
    const idx = segs.indexOf(cur);
    const next = clamp((idx < 0 ? 0 : idx + dir), 0, segs.length - 1);
    if (segs[next]) MW.seekFrame(segs[next].start);
  };

  /* ---------------- 媒体音量（媒体定义里的 volume，播放/试听/出片共用） ----------------
   * 回声工坊写 0–100 百分比；旧示例工程里用 0–1 小数（0.5 = 50%）。默认（缺省）按 100% 处理。 */
  function mediaGainNumber(v) {
    if (v == null || v === '') return 1;
    const n = Number(v);
    if (!Number.isFinite(n)) return 1;
    if (n <= 1) return Math.max(0, n);
    return Math.max(0, n / 100);
  }
  let mediaVolKey = null, mediaVolMap = new Map();
  MW.mediaVolumeGain = (name) => {
    const raw = String(name == null ? '' : name).trim().replace(/^(['"])(.*)\1$/, '$2');
    if (!raw) return 1;
    const text = (S.doc && S.doc.media) || '';
    if (mediaVolKey !== text) {
      mediaVolKey = text;
      mediaVolMap = new Map();
      try {
        for (const m of (MW.MediaCodec?.parseMediaText?.(text) || [])) {
          if (m.type === 'Audio' || m.type === 'BGM') {
            mediaVolMap.set(m.name, mediaGainNumber(m.args && m.args.volume));
          }
        }
      } catch (e) { /* 解析失败时按默认音量处理 */ }
    }
    return mediaVolMap.has(raw) ? mediaVolMap.get(raw) : 1;
  };

  /* ---------------- 视频引用同步（重命名视频路径时只改 <fx:video.*> 的 src=…） ----------------
   * 普通正文、其他视频（含前缀相同的路径）和无法确认的视频行都不会被改动；
   * 计划失败时调用方必须不修改文件和工程，并给出明确提示。 */
  function videoRefNorm(p) { return String(p == null ? '' : p).trim().replace(/\\/g, '/').toLowerCase(); }
  function sameVideoRef(a, b) { return videoRefNorm(a) === videoRefNorm(b); }
  function patchVideoLine(raw, matchSrc, patch) {
    const Sx = MW.ShowSyntax;
    const a = Sx?.parseInternalLine?.(raw);
    if (!a || !String(a.action || '').startsWith('video.') || a.action === 'video.stop') return raw;
    const tokens = Sx.splitTop(a.body || '', ',，').map((t) => t.trim()).filter(Boolean);
    if (!tokens.length) return raw;
    const srcTok = tokens.find((tok) => { const eq = Sx.splitEq(tok); return eq && eq[0].trim() === 'src'; });
    if (!srcTok) return raw;
    const srcEq = Sx.splitEq(srcTok);
    if (!matchSrc(Sx.decodeVal(srcEq[1]))) return raw;
    const out = [], seen = new Set();
    for (const tok of tokens) {
      const eq = Sx.splitEq(tok), k = eq ? eq[0].trim() : '';
      if (k && Object.hasOwn(patch, k)) { out.push(k + '=' + Sx.quoteVal(patch[k])); seen.add(k); continue; }
      out.push(tok);
    }
    for (const k of Object.keys(patch)) if (!seen.has(k)) out.push(k + '=' + Sx.quoteVal(patch[k]));
    return Sx.internalLine(a.def, a.target, out.join(','));
  }
  MW.sameVideoRef = sameVideoRef;
  MW.patchVideoLine = patchVideoLine;
  MW.renameVideoScriptPlan = (text, oldPath, newPath) => {
    const src = String(text || '');
    const lines = src.split('\n');
    const changed = [], failed = [];
    const matchSrc = (p) => sameVideoRef(p, oldPath);
    for (let i = 0; i < lines.length; i++) {
      const raw = lines[i];
      const Sx = MW.ShowSyntax;
      const a = Sx?.parseInternalLine?.(raw);
      if (a && String(a.action || '').startsWith('video.') && a.action !== 'video.stop') {
        const tokens = Sx.splitTop(a.body || '', ',，').map((t) => t.trim()).filter(Boolean);
        const srcTok = tokens.find((tok) => { const eq = Sx.splitEq(tok); return eq && eq[0].trim() === 'src'; });
        if (!srcTok) continue;
        const srcEq = Sx.splitEq(srcTok);
        if (!matchSrc(Sx.decodeVal(srcEq[1]))) continue;
        const next = patchVideoLine(raw, matchSrc, { src: newPath });
        let ok = next !== raw;
        if (ok) {
          const check = Sx.parseInternalLine(next);
          const t2 = check ? Sx.splitTop(check.body || '', ',，').map((t) => t.trim()).filter(Boolean) : [];
          const s2 = t2.find((tok) => { const eq = Sx.splitEq(tok); return eq && eq[0].trim() === 'src'; });
          ok = !!check && String(check.action || '').startsWith('video.') &&
            !!s2 && sameVideoRef(Sx.decodeVal(Sx.splitEq(s2)[1]), newPath);
        }
        if (!ok) failed.push(i + 1);
        else { lines[i] = next; changed.push(i + 1); }
      } else if (/<\s*fx\s*[:：]\s*video/i.test(raw) && raw.includes(oldPath)) {
        // 看起来是视频指令但解析失败、又提到旧路径：不能确认是否属于该视频引用，宁可失败不改。
        failed.push(i + 1);
      }
    }
    if (failed.length) {
      return { ok: false, lines: src.split('\n'), changed: [], error: `剧本第 ${failed.slice(0, 5).join('、')} 行无法确认视频引用，未做任何修改` };
    }
    return { ok: true, lines, changed };
  };

  /* ---------------- 工程 ---------------- */
  // 当前剧集名：打开 .rgpj 时来自 source，打开本地完整 .emprojects 时来自 localBundle。
  MW.currentEpisode = () => {
    const direct = S.localBundle?.episode || S.source?.episode || '';
    if (direct) return String(direct);
    const eps = S.episodes?.length ? S.episodes : (S.localBundle?.episodes || []);
    return eps.length === 1 ? String(eps[0] || '') : '';
  };
  // 最近一次载入/保存的文档指纹：用来区分“确实改过”与只亮着脏标记的旧状态。
  MW.autosave = debounce(() => {
    if (!S.doc || !S.ui.dirty || S.ui.saving || S.ui.previewDoc || MW.Atelier?.practicing) return;
    if (localStorage.getItem('mw.autosave') === 'off') return;
    if (deferredConflicts.get(S.doc)===(S.doc.meta.name||'未命名工程')) return;
    MW.saveProject(true,'',{interactive:true}).catch(() => {});
  }, 1600);

  /* ---------------- Toast ---------------- */
  MW.toast = (msg, kind = 'ok', ms) => {
    const root = $('#toastRoot');
    if (!root) return;
    const text = String(msg ?? '');
    const level = kind === 'err' ? 'err' : kind === 'warn' ? 'warn' : 'ok';
    const dur = Number.isFinite(ms) ? ms : (level === 'err' ? 5200 : level === 'warn' ? 3800 : 2600);
    // 相同文案去重，并将同屏数量上限控制在 5 条以内
    const dup = Array.from(root.querySelectorAll('.toast:not(.out)')).find((n) => n.dataset.toastMsg === text && n.dataset.toastKind === level);
    if (dup) { dup.remove(); }
    while (root.children.length >= 5) { root.firstElementChild.remove(); }
    const el = document.createElement('div');
    el.className = 'toast ' + (level === 'err' ? 'err' : level === 'warn' ? 'warn' : '');
    el.dataset.toastMsg = text;
    el.dataset.toastKind = level;
    el.setAttribute('role', level === 'err' || level === 'warn' ? 'alert' : 'status');
    el.innerHTML = `<svg><use href="#i-${level === 'ok' ? 'check' : 'warning'}"/></svg><span>${esc(text)}</span>${level === 'ok' ? '' : '<button type="button" class="toast-x" aria-label="关闭提示" title="关闭">×</button>'}`;
    root.appendChild(el);
    let timer = null, closed = false;
    const dismiss = () => {
      if (closed) return; closed = true;
      clearTimeout(timer);
      el.classList.add('out');
      setTimeout(() => el.remove(), 240);
    };
    const arm = (delay) => { clearTimeout(timer); timer = setTimeout(dismiss, delay); };
    el.querySelector('.toast-x')?.addEventListener('click', dismiss);
    el.querySelector('.toast-x')?.addEventListener('pointerenter', () => clearTimeout(timer));
    el.querySelector('.toast-x')?.addEventListener('pointerleave', () => { if (!closed) arm(1600); });
    arm(dur);
  };

  /* ---------------- 偏好 ---------------- */
  try {
    S.volume = Number(localStorage.getItem('mw.volume') ?? 0.7);
    S.loop = localStorage.getItem('mw.loop') === '1';
    S.ui.snap = localStorage.getItem('mw.snap') !== 'off';
  } catch (e) { /* file:// 下可能不可用 */ }
  MW.pref = (k, v) => { try { localStorage.setItem('mw.' + k, v); } catch (e) {} };

  /* ---------------- 剧本跟随播放（专业/AVG 共用） ----------------
   * 默认开启：播放时剧本列表/卡片跟着播放头滚动并高亮当前行；
   * 顶部【剧本跟随播放】按钮可随时关闭，方便玩家自由滚动、修改别的行。 */
  try { S.ui.followPlay = localStorage.getItem('mw.followPlay') !== '0'; } catch (e) { S.ui.followPlay = true; }
  MW.FollowPlay = {
    get on() { return S.ui.followPlay !== false; },
    set(v) {
      S.ui.followPlay = !!v;
      try { localStorage.setItem('mw.followPlay', S.ui.followPlay ? '1' : '0'); } catch (e) {}
      MW.emit('follow-play', { on: S.ui.followPlay });
    },
    toggle() { MW.FollowPlay.set(!MW.FollowPlay.on); },
    line() {
      if (!S.tl) return 0;
      const seg = MW.segAt(S.time);
      return seg ? seg.line : 0;
    },
  };

  /* ---------------- 精灵分层语义（唯一规则源） ----------------
   * 回声工坊 Sprite 的 body/eye/mouth 三层资源键。规则与内核
   * layout::sprite_anim_meta / sprite_geom 对齐：非空、非 None/NA、非内置逻辑键。
   * 角色表情页、媒体预览等所有需要「差分真实表情」的入口都读这里，
   * 避免每处各写一遍 usable 判定导致不一致。
   */
  const FACE_NULL = new Set(['none', 'na', 'null']);
  const faceKey = (v) => {
    if (v == null) return '';
    const s = String(v).trim();
    if (!s || MW.isBuiltinMedia(s) || FACE_NULL.has(s.toLowerCase())) return '';
    return s;
  };
  MW.spriteFaceSpec = (args = {}) => {
    const body = faceKey(args.filepath) || faceKey(args.image) || '';
    const eye = faceKey(args.eyepath) || faceKey(args.eyedict) || '';
    const mouth = faceKey(args.mouthpath) || faceKey(args.mouthdict) || '';
    return { body, eye, mouth, layered: !!(body && (eye || mouth)) };
  };

  /* 引擎是否就绪 */
  MW.bumpSeq = () => ++S._seq;
  MW.ensureReady = async () => {
    if (S.doc) return true;
    await MW.boot();
    return !!S.doc;
  };
})();
