/* Layer: shared
 * Responsibility: 剧本卡片（专业模式 / AVG）共用的类型标签、角色名、模型与卡片头。
 * Depends on: window.MW (parseLine / CommandZh / esc 在调用时取，不要求加载顺序)。
 * Exposes: MW.ScriptCard = { KIND_LABEL, speakerNames, speakerLabel, speakerField, normalizeSpeakers, kindOf, sentenceRange, model, headerHTML }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});

  const KIND_LABEL = Object.freeze({
    dialog: '对白',
    narration: '旁白',
    scene: '场景',
    perf: '演出',
    logic: '逻辑',
    note: '备注',
    extend: '扩展',
    raw: '原文',
  });
  const ICO = {
    background: 'image', animation: 'user', bubble: 'bubble', music: 'music',
    set: 'settings', move: 'arrow-up', table: 'note', wait: 'clock', dice: 'dice',
    hitpoint: 'heart', clear: 'eraser', comment: 'note', raw: 'text',
    fx: 'wand', camera: 'camera', weather: 'weather', prop: 'wand', title: 'text',
  };
  const NARRATION = /^(?:旁白|narrator|KP)$/i;

  function escHtml(v) {
    if (typeof MW.esc === 'function') return MW.esc(v);
    return String(v == null ? '' : v).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  }

  /** 解析结果或原文 → 角色名数组（保持出现顺序，去掉空名） */
  function speakerNames(p) {
    let obj = p;
    if (typeof p === 'string') obj = typeof MW.parseLine === 'function' ? MW.parseLine(p) : null;
    const list = Array.isArray(p) ? p : Array.isArray(obj && obj.speakers) ? obj.speakers : [];
    return list
      .map((s) => (typeof s === 'string' ? s : s && s.name))
      .map((s) => String(s == null ? '' : s).trim())
      .filter(Boolean);
  }

  /** 多个角色名用中文逗号连接；单个角色原样返回 */
  function speakerLabel(names) {
    if (names == null) return '';
    if (!Array.isArray(names) && typeof names === 'object' && names.speakers) {
      names = speakerNames(names);
    }
    const list = Array.isArray(names) ? names : [names];
    return list
      .map((n) => (typeof n === 'string' ? n : n && n.name))
      .map((s) => String(s == null ? '' : s).trim())
      .filter(Boolean)
      .join('，');
  }

  /** AVG 检查器角色输入框显示值（含 (透明度).差分，角色间用中文逗号） */
  function speakerField(p) {
    const list = p && Array.isArray(p.speakers) ? p.speakers : [];
    return list
      .map((s) => {
        if (typeof s === 'string') return s;
        if (!s || !s.name) return '';
        return String(s.name)
          + (s.alpha != null ? `(${s.alpha})` : '')
          + (s.subtype && s.subtype !== 'default' ? `.${s.subtype}` : '');
      })
      .filter(Boolean)
      .join('，');
  }

  /** 把检查器里输入的全角逗号 / 顿号规范成内核能拆分的 ASCII 逗号 */
  function normalizeSpeakers(value) {
    return String(value == null ? '' : value)
      .split(/[，、,]/)
      .map((s) => s.trim())
      .filter(Boolean)
      .join(',');
  }

  function firstOf(p) {
    const list = p && p.type === 'dialog' && Array.isArray(p.speakers) ? p.speakers.filter((s) => s && s.name) : [];
    if (list.length) return list[0];
    return p && p.type === 'dialog' ? { name: '旁白', subtype: 'default' } : null;
  }

  function normalizeInput(rawOrInput, parsed, seg) {
    if (rawOrInput && typeof rawOrInput === 'object' && !Array.isArray(rawOrInput)) {
      const i = rawOrInput;
      const raw = String(i.raw == null ? '' : i.raw);
      const p = i.parsed || (typeof MW.parseLine === 'function' ? MW.parseLine(raw) : { type: 'blank' });
      const s = i.seg || null;
      const fps = Number(i.fps) || (MW.S && MW.S.tl && MW.S.tl.fps) || 30;
      return {
        line: Number(i.line) || (s && Number(s.line)) || 0,
        raw, parsed: p, seg: s, ov: i.ov || {}, fps, label: i.label || '',
      };
    }
    const raw = String(rawOrInput == null ? '' : rawOrInput);
    const p = parsed || (typeof MW.parseLine === 'function' ? MW.parseLine(raw) : { type: 'blank' });
    const s = seg || null;
    const fps = (MW.S && MW.S.tl && MW.S.tl.fps) || 30;
    return {
      line: Number(s && s.line) || 0,
      raw, parsed: p, seg: s, ov: {}, fps, label: '',
    };
  }

  function kindOfInput(i) {
    const p = i.parsed || {};
    const raw = i.raw || '';
    if (p.type === 'dialog') {
      const first = firstOf(p);
      return NARRATION.test(first ? first.name : '') ? 'narration' : 'dialog';
    }
    if (/^<(background|bubble)>/i.test(raw)) return 'scene';
    if (p.cmd === 'compose') return 'perf';
    if (p.cmd && String(p.cmd).toLowerCase() === 'bgm') return 'perf';
    if (p.type === 'fx' && p.action) return 'perf';
    if (/^<(animation|perf|at|compose)[>:]/i.test(raw)) return 'perf';
    if (/^<(set|dice|hitpoint|table|move|clear|wait)(?:>|:)/i.test(raw)) return 'logic';
    if (p.type === 'comment' || (i.seg && i.seg.kind === 'comment')) return 'note';
    if (p.type === 'command' && /^(at|perf|particle|transition|curtain|video)$/i.test(p.cmd || '')) return 'perf';
    if (!raw.trim()) return 'note';
    if (p.type === 'raw' && raw.trim()) return 'raw';
    return 'extend';
  }

  /** 统一从 raw + parsed + seg 推导卡片 kind（旁白/对白仍按第一人判断） */
  function kindOf(rawOrInput, parsed, seg) {
    return kindOfInput(normalizeInput(rawOrInput, parsed, seg));
  }

  // 归下一句的标记：定时、段落结束、站位 / 轨道 / 对话框 / 分段备注都贴着它下面那一行
  const SENTENCE_PREFIX = /^\s*(?:<at>:|#e\b|#\s*mw-(?:pos|track|dialog|fragment)\b)/i;
  function isSentenceAnchor(raw) {
    const p = typeof MW.parseLine === 'function' ? MW.parseLine(raw) : null;
    return !!p && (p.type === 'dialog' || (p.type === 'place' && p.what === 'background'));
  }
  function sentenceOwnerAll(raw) {
    return isSentenceAnchor(raw) || SENTENCE_PREFIX.test(raw) || kindOf(raw) === 'perf';
  }

  /**
   * 「一句」在源码里占哪些行：台词 / 换背景这一行，加上归它的演出行。定位剧本位置时整句高亮。
   * 演出行按排程归句：在下一句开始之后才生效的算下一句的（放在台词前的雨、滤镜），否则算上一句的
   * （台词后要占时间的闪白、镜头）；没有排程结果时一律算上一句的。
   * 返回 { lines: 升序行号, from, to, anchor: 归属的锚点行（没有锚点时为 0） }。
   */
  function sentenceRange(line) {
    const all = typeof MW.lines === 'function' ? MW.lines() : [];
    const n = all.length;
    const target = Math.max(1, Math.min(Number(line) || 1, Math.max(1, n)));
    const pack = (lines, anchor) => {
      const rows = [...new Set(lines)].filter((k) => k >= 1 && k <= n).sort((a, b) => a - b);
      return { lines: rows, from: rows[0] || target, to: rows[rows.length - 1] || target, anchor: anchor || 0 };
    };
    if (!n) return pack([target], 0);
    const stmts = (MW.S && MW.S.tl && Array.isArray(MW.S.tl.stmts) && MW.S.tl.stmts.length === n) ? MW.S.tl.stmts : null;
    // 每一行之后（含自己）最近的锚点行，0 = 没有
    const nextAnchor = new Array(n + 2).fill(0);
    for (let k = n; k >= 1; k--) nextAnchor[k] = isSentenceAnchor(all[k - 1]) ? k : nextAnchor[k + 1];
    const ownerOf = (k, prev) => {
      if (isSentenceAnchor(all[k - 1])) return k;
      if (!stmts) return SENTENCE_PREFIX.test(all[k - 1]) ? nextAnchor[k] || prev : prev;
      const st = stmts[k - 1], na = nextAnchor[k];
      return st && na && stmts[na - 1] && st.start >= stmts[na - 1].start ? na : prev;
    };
    let prev = 0, owner = 0;
    for (let k = 1; k <= target; k++) if (isSentenceAnchor(all[k - 1])) prev = k;
    owner = ownerOf(target, prev);
    if (!owner) {
      // 前后都没有锚点：只标这一行和它上面的标记
      let head = target;
      while (head > 1 && SENTENCE_PREFIX.test(all[head - 2])) head--;
      return pack(range(head, target), 0);
    }
    const rows = [];
    prev = 0;
    for (let k = 1; k <= n; k++) {
      const raw = all[k - 1];
      if (isSentenceAnchor(raw)) { prev = k; if (k === owner) rows.push(k); continue; }
      if (!sentenceOwnerAll(raw)) continue;
      if (ownerOf(k, prev) === owner) rows.push(k);
    }
    return pack(rows, owner);
  }
  function range(a, b) { const out = []; for (let k = a; k <= b; k++) out.push(k); return out; }

  function commandInfo(i) {
    const p = i.parsed || {};
    const raw = i.raw || '';
    const tag = (raw.match(/^<([A-Za-z]+)/) || [])[1] || '';
    const CZ = MW.CommandZh || {};
    const zhTag = typeof CZ.tag === 'function' ? (s) => CZ.tag(s) : (s) => s;
    const zhBody = typeof CZ.body === 'function' ? (t, s, target) => CZ.body(t, s, target) : (t, s) => s;
    const zhShow = typeof CZ.show === 'function' ? (s) => CZ.show(s) : (s) => s;
    const zhTarget = typeof CZ.target === 'function' ? (t, s) => CZ.target(t, s) : (t, s) => s;
    let title = '扩展', text = '', arg = '', icon = 'settings';
    if (p.type === 'place') {
      if (p.what === 'background') { title = '切换背景'; icon = ICO.background; }
      else if (p.what === 'animation') { title = '放置立绘'; icon = ICO.animation; }
      else { title = '放置气泡'; icon = ICO.bubble; }
      text = p.target || '';
      arg = p.target || '';
    } else if (p.type === 'command') {
      const cmd = p.cmd || '';
      if (cmd === 'compose') {
        title = '演出模板'; text = MW.ShowSyntax?.composeInfo(raw)?.name || ''; icon = 'settings';
      } else if (String(cmd).toLowerCase() === 'bgm') {
        title = '背景音乐'; text = p.body || ''; icon = ICO.music;
      } else {
        const map = { set: '设置', move: '移动', table: '表格', BGM: '背景音乐', bgm: '背景音乐', clear: '清除', wait: '等待' };
        title = map[cmd] || zhTag(cmd) || cmd;
        icon = ICO[cmd] || (cmd === 'compose' ? 'settings' : 'settings');
        text = p.body || '';
      }
      const body = cmd === 'compose' ? (MW.ShowSyntax?.composeInfo(raw)?.name || '') : zhBody(cmd, p.body || '', p.target || '');
      arg = p.target ? `${zhTarget(cmd, p.target)} = ${body}` : body;
    } else if (p.type === 'fx') {
      const S = MW.ShowSyntax, def = p.action ? S?.find(p.action) : null;
      title = def ? (S.displayName(def, 'zh-CN') || def.name) : '特效';
      text = p.body || '';
      arg = zhShow(raw.trim());
      icon = (def && (ICO[def.icon] || ICO[def.group])) || 'wand';
    } else if (p.type === 'dice') {
      title = '骰子检定'; text = p.body || '';
      arg = String(p.body || '').replace(/[()]/g, ' ').trim(); icon = 'dice';
    } else if (p.type === 'hitpoint') {
      title = '血量变化'; text = p.body || ''; arg = p.body || ''; icon = 'heart';
    } else if (p.type === 'raw') {
      title = '原文'; text = String(raw).trim(); arg = p.text != null ? p.text : text; icon = 'warning';
    } else if (p.type === 'comment') {
      title = '备注'; text = p.text || '';
      arg = /^mw-fragment\b/.test(p.text || '') ? zhShow(raw) : (p.text || '');
      icon = 'note';
    } else if (!raw.trim()) {
      title = '空行'; text = ''; arg = '';
    } else if (p.type === 'command' && /^(at|perf|particle|transition|curtain|video)$/i.test(p.cmd || '')) {
      title = '演出'; text = p.body || raw; arg = p.body || raw; icon = ICO[p.cmd] || 'settings';
    } else if (tag && p.type === 'raw') {
      title = KIND_LABEL.raw || '原文';
    }
    return { title, text, arg, icon };
  }

  /**
   * 统一卡片模型。
   * 支持 model({ line, raw, parsed, seg, ov, fps }) 或 model(raw, parsed, seg)。
   * 返回字段：line/raw/parsed/seg/ov, type, kind, kindLabel, isDialog, isNarration,
   * speakers/names/speaker/speakerLabel/first, title/text/arg/icon,
   * start/frames/fps/duration/durationLabel/ovDuration/hasDuration。
   */
  function model(input, parsed, seg) {
    const i = normalizeInput(input, parsed, seg);
    const p = i.parsed || {};
    const kind = kindOfInput(i);
    const isDialog = p.type === 'dialog';
    const speakers = isDialog
      ? (Array.isArray(p.speakers) && p.speakers.filter((s) => s && s.name).length
        ? p.speakers.filter((s) => s && s.name)
        : [{ name: '旁白', subtype: 'default' }])
      : [];
    const first = speakers[0] || null;
    const names = speakers.map((s) => s.name);
    const speaker = first ? first.name : '';
    const label = speakerLabel(names);
    let title = KIND_LABEL[kind] || kind;
    let text = '';
    let arg = '';
    let icon = '';
    if (isDialog) {
      title = label || '对白';
      text = p.text || '';
    } else if (!String(i.raw || '').trim()) {
      title = '空行';
    } else {
      const info = commandInfo(i);
      title = info.title;
      text = info.text;
      arg = info.arg;
      icon = info.icon;
      if (kind === 'extend' && i.label) title = i.label;
    }
    const segStart = i.seg && Number.isFinite(Number(i.seg.start)) ? Number(i.seg.start) : null;
    const frames = i.seg && Number.isFinite(Number(i.seg.frames)) ? Number(i.seg.frames) : 0;
    const ovDuration = Number(i.ov && i.ov.duration) || 0;
    const fps = i.fps || 30;
    const durFrames = ovDuration || frames;
    return {
      line: i.line,
      raw: i.raw,
      parsed: p,
      seg: i.seg,
      ov: i.ov || {},
      type: p.type || '',
      kind,
      kindLabel: KIND_LABEL[kind] || kind,
      isDialog,
      isNarration: kind === 'narration',
      speakers,
      names,
      speaker,
      speakerLabel: label,
      first,
      title,
      text,
      arg,
      icon,
      start: segStart,
      frames,
      fps,
      duration: durFrames / fps,
      durationLabel: durFrames > 0 ? `${(durFrames / fps).toFixed(1)}s` : '',
      ovDuration,
      hasDuration: durFrames > 0,
    };
  }

  /**
   * 统一卡片头：类型徽标 .kind.srow-kind + 标题 <b> + 分隔 + meta（标签 / 时长 / 时间 / #行号）。
   * opts: headClass / titleClass / titleStyle / title / kindLabel / sub / arg / tags(HTML 数组或字符串)
   *       time / duration / line(false 可隐藏) / beforeMeta / afterMeta
   */
  function headerHTML(m, opts) {
    const o = opts || {};
    const card = m && m.kind ? m : model(m || {});
    const label = o.kindLabel != null ? o.kindLabel : (card.kindLabel || KIND_LABEL[card.kind] || card.kind || '');
    const title = o.title != null ? o.title : (card.title || '');
    const sub = o.sub ? `<span class="sub">${escHtml(o.sub)}</span>` : '';
    const arg = o.arg != null && o.arg !== '' ? `<span class="cmd-arg">${escHtml(o.arg)}</span>` : '';
    const tags = o.tags ? (Array.isArray(o.tags) ? o.tags.join('') : String(o.tags)) : '';
    const duration = o.duration ? `<span class="tag mw-card-duration">${escHtml(o.duration)}</span>` : '';
    const time = o.time ? `<span class="mw-card-time">${escHtml(o.time)}</span>` : '';
    const line = o.line === false ? '' : `<span class="srow-line">#${escHtml(String(card.line == null ? '' : card.line))}</span>`;
    const headClass = ['hd', 'mw-card-head', o.headClass || ''].filter(Boolean).join(' ');
    const titleClass = ['mw-card-title', o.titleClass || ''].filter(Boolean).join(' ');
    const titleStyle = o.titleStyle ? ` style="${o.titleStyle}"` : '';
    const before = o.beforeMeta || '';
    const after = o.afterMeta || '';
    const avatar = o.avatar ? String(o.avatar) : '';
    return `<div class="${headClass}">${avatar}<span class="kind srow-kind">${escHtml(label)}</span><b class="${titleClass}"${titleStyle}>${escHtml(title)}</b>${sub}${arg}<span class="sp"></span>${before}<span class="meta">${tags}${duration}${time}${line}</span>${after}</div>`;
  }

  /** 卡片左侧小图标：非对白卡（指令/备注/演出…）与专业模式共用同一套图标和样式 */
  function leadHTML(m) {
    const card = m && m.kind ? m : model(m || {});
    if (card.isDialog) return '';
    const icon = card.icon || (card.kind === 'note' ? 'note' : 'settings');
    return `<div class="cmd-icon mw-card-icon" aria-hidden="true"><svg><use href="#i-${escHtml(icon)}"/></svg></div>`;
  }

  /**
   * 卡片正文（富文本）：[fg:#色] / [b] / [fs:…] 等渲染成同专业模式一致的颜色与样式。
   * 带 data-edit 行号供双击进入共享内联编辑；空白/原文卡仍由各模式自己处理。
   */
  function bodyHTML(m, opts) {
    const o = opts || {};
    const card = m && m.kind ? m : model(m || {});
    const cls = ['mw-card-text', o.cls || ''].filter(Boolean).join(' ');
    const text = String(card.text == null ? '' : card.text);
    const html = (typeof MW.richHTML === 'function' ? MW.richHTML(text) : escHtml(text)).replace(/\^/g, '<br>');
    const title = o.title ? ` title="${escHtml(o.title)}"` : '';
    const edit = o.editable === false ? '' : ` data-edit="${escHtml(String(card.line == null ? '' : card.line))}"`;
    return `<div class="${cls}"${edit}${title}>${html}</div>`;
  }

  /**
   * 共享内联编辑：把正文区替换成 textarea，Enter 保存 / Esc 取消 / Shift+Enter 换行写入 ^。
   * opts: line/raw/text/label/title/commit(v,line,parts)/done(save,v,changed)
   */
  function inlineEdit(el, opts) {
    const o = opts || {};
    if (!el || el.closest('.inline-edit')) return null;
    const holder = el.closest('[data-line]');
    const line = Number(o.line != null ? o.line : (el.dataset && el.dataset.edit) || (holder && holder.dataset.line) || 0);
    if (!line) return null;
    const raw = typeof o.raw === 'string' ? o.raw : (typeof MW.getLine === 'function' ? MW.getLine(line) : '');
    const parts = typeof MW.dialogParts === 'function' ? MW.dialogParts(raw) : null;
    const text = o.text != null ? String(o.text) : (parts ? parts.text : raw);
    const ta = document.createElement('textarea');
    ta.className = 'inline-edit textarea';
    ta.value = text;
    ta.style.cssText = 'width:100%;min-height:52px;resize:vertical;';
    ta.title = o.title || 'Enter 保存，Esc 取消，Shift+Enter 换行（写入 ^）';
    el.replaceWith(ta);
    ta.focus({ preventScroll: true });
    ta.setSelectionRange(ta.value.length, ta.value.length);
    let finished = false, composing = false;
    ta.addEventListener('compositionstart', () => { composing = true; });
    ta.addEventListener('compositionend', () => { composing = false; });
    const finish = (save) => {
      if (finished) return;
      finished = true;
      const v = ta.value.replace(/\r?\n/g, '^');
      const changed = !!save && v !== text;
      if (changed) {
        if (typeof o.commit === 'function') o.commit(v, line, parts);
        else if (parts && typeof MW.setLineText === 'function') MW.setLineText(line, v, { label: o.label || '改台词' });
      }
      if (ta.isConnected) ta.remove();
      if (typeof o.done === 'function') o.done(save, v, changed);
    };
    ta.addEventListener('keydown', (e) => {
      if (e.isComposing || e.keyCode === 229) return;
      if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); finish(true); }
      else if (e.key === 'Escape') { e.preventDefault(); finish(false); }
      else if (e.key === 'Enter' && e.shiftKey) { e.preventDefault(); ta.setRangeText('\n', ta.selectionStart, ta.selectionEnd, 'end'); }
    });
    ta.addEventListener('blur', () => { if (!composing) finish(true); else setTimeout(() => { if (!composing && document.activeElement !== ta) finish(true); }, 60); });
    ta.addEventListener('click', (e) => e.stopPropagation());
    return ta;
  }

  /**
   * 卡片 Tab 快捷选项菜单：专业模式与 AVG 卡片视图共用同一套条目与顺序。
   * 鼠标点选卡片按 Tab、卡片聚焦按 Tab 或双击卡片非正文区时弹出。
   * ctx: line, rect, editText(line), previewFrame(line), insertAbove(line,text,label),
   *      insertBelow(line,text,label), addFx(line), locate(line), duplicate(line),
   *      move(line,dir), remove(line), replaceSpeaker(line,next,label), speaker(), bgName()
   */
  function quickMenu(ctx) {
    const c = ctx || {};
    const line = Number(c.line) || 0;
    if (!line) return [];
    const raw = (MW.getLine ? MW.getLine(line) : '') || '';
    const p = raw && MW.parseLine ? MW.parseLine(raw) : { type: 'raw' };
    const isDialog = p.type === 'dialog';
    const r = c.rect || { left: 220, right: 420, bottom: 200, top: 160 };
    const previewAt = (n) => (c.previewFrame ? c.previewFrame(n) : MW.Stage?.showLinePreview?.(n, { x: r.left + 14, y: r.bottom + 6, pinned: true, playVoice: true }));
    const insertBefore = (text, label) => (c.insertAbove ? c.insertAbove(line, text, label) : MW.insertLineBefore(line, text, label));
    const insertAfter = (text, label) => (c.insertBelow ? c.insertBelow(line, text, label) : MW.insertLine(line, text, label));
    const speaker = c.speaker ? c.speaker() : ((MW.uniqueCharNames?.()?.[0]) || '旁白');
    const bgName = c.bgName ? c.bgName() : ((MW.S?.summary?.mediaByType?.Background?.[0]) || 'black');
    const items = [];

    if (isDialog) {
      items.push({ label: '编辑台词', icon: 'write', kbd: 'Tab', action: () => c.editText?.(line) });
      // 换角色立绘（角色 -> 差分二级菜单），直接复用拖拽换立绘共享的替换逻辑
      const names = MW.uniqueCharNames ? MW.uniqueCharNames() : [];
      const subsMap = (name) => (MW.variantsOf ? MW.variantsOf(name) : ['default']);
      items.push({
        label: '换角色立绘', icon: 'user',
        children: names.slice(0, 30).map((name) => {
          const subs = subsMap(name);
          return {
            label: name,
            children: subs.map((sub) => ({
              label: sub === 'default' ? `${name}（默认立绘）` : `${name} · ${sub}`,
              action: async () => {
                const cur = MW.getLine(line);
                const next = replaceSpeakerInRaw(cur, { name, subtype: sub });
                if (next && next !== cur) {
                  if (c.replaceSpeaker) await c.replaceSpeaker(line, next, `换立绘为「${name}」`);
                  else await MW.replaceLine(line, next, `换立绘为「${name}」`);
                }
              },
            })),
          };
        }),
      });
      items.push({
        label: '录音与人声剪辑…', icon: 'volume',
        action: () => {
          if (MW.Features?.Timeline?.openVoiceStudio) MW.Features.Timeline.openVoiceStudio(line);
          else MW.toast('录音与人声剪辑需在专业模式时间轴中打开', 'warn');
        },
      });
    }

    items.push({ label: '预览此句画面', icon: 'eye', action: () => previewAt(line) });
    items.push({
      label: '上方插入', icon: 'plus',
      children: [
        { label: '台词', icon: 'bubble', action: () => insertBefore(`[${speaker}]:新台词`, '上方插入台词') },
        { label: '旁白', icon: 'text', action: () => insertBefore('[旁白]:新旁白', '上方插入旁白') },
        { label: '背景切换', icon: 'image', action: () => insertBefore(`<background>:${bgName}`, '上方插入背景') },
        { label: '天气', icon: 'weather', action: () => insertBefore('<fx:weather.rain>:amount=(1,1)', '上方插入天气') },
        { label: '镜头', icon: 'camera', action: () => insertBefore('<fx:camera.push>:time=(0,30),amount=(1.12,1.12)', '上方插入镜头') },
        { label: '等待', icon: 'clock', action: () => insertBefore('<wait>:30', '上方插入等待') },
      ],
    });
    items.push({ label: '下方插入新台词', icon: 'bubble', action: () => insertAfter(`[${speaker}]:新台词`, '下方插入台词') });
    items.push({
      label: '给这行加效果', icon: 'wand',
      action: () => (c.addFx ? c.addFx(line) : (MW.Perf && MW.Perf.openAt ? MW.Perf.openAt(line) : MW.Dialogs.openFxPalette(line))),
    });
    items.push({ sep: true });
    items.push({ label: '定位剧本位置', icon: 'crosshair', action: () => (c.locate ? c.locate(line) : MW.locateScriptLine?.(line)) });
    items.push({ label: '创建副本', icon: 'copy', action: () => (c.duplicate ? c.duplicate(line) : MW.duplicateLine(line)) });
    items.push({ label: '上移', icon: 'arrow-up', kbd: 'Alt+↑', action: () => (c.move ? c.move(line, -1) : MW.moveLine(line, -1)) });
    items.push({ label: '下移', icon: 'arrow-down', kbd: 'Alt+↓', action: () => (c.move ? c.move(line, 1) : MW.moveLine(line, 1)) });
    items.push({ sep: true });
    items.push({ label: '删除这行', icon: 'trash', danger: true, kbd: 'Del', action: () => (c.remove ? c.remove(line) : MW.deleteLine(line)) });
    return items;
  }

  /**
   * 卡片右键菜单：专业模式与 AVG 共用同一套条目，差异通过回调或 middle 扩展项注入。
   * ctx: line/lines, previewPlay, previewFrame, locate, insertLine, insertBg, fx,
   *      middle[], duplicate(duplicateKbd), move(moveKbd), copyProps/pasteProps/pasteDisabled,
   *      shortcuts, remove
   */
  function menuItems(ctx) {
    const c = ctx || {};
    const list = (Array.isArray(c.lines) ? c.lines : c.line != null ? [c.line] : [])
      .map((n) => Number(n))
      .filter((n) => Number.isFinite(n) && n > 0)
      .sort((a, b) => a - b);
    const n = list.length;
    const first = list[0] || Number(c.line) || 0;
    const last = list[n - 1] || first;
    const at = last || first;
    const items = [];
    if (typeof c.previewPlay === 'function' && n > 1) {
      items.push({ label: `预览播放所选 ${n} 张`, icon: 'play', action: () => c.previewPlay() });
    }
    items.push(
      { label: first ? `预览第 ${first} 行画面` : '预览当帧画面', icon: 'eye', disabled: !first, action: () => c.previewFrame && c.previewFrame(first) },
      { label: '定位剧本位置', icon: 'crosshair', disabled: !first, action: () => c.locate && c.locate(first) },
      { sep: true },
      { label: '在下方插入台词', icon: 'bubble', action: () => c.insertLine && c.insertLine(at) },
      { label: '插入背景切换', icon: 'image', action: () => c.insertBg && c.insertBg(at) },
      { label: '给这行加效果', icon: 'wand', action: () => c.fx && c.fx(at) },
    );
    if (typeof c.stageEdit === 'function') {
      items.push({ label: '进入演出台编辑', icon: 'sliders-horizontal', disabled: !first, action: () => c.stageEdit(first) });
    }
    items.push({ sep: true });
    if (Array.isArray(c.middle) && c.middle.length) {
      items.push(...c.middle.filter(Boolean), { sep: true });
    }
    items.push(
      { label: '创建副本', icon: 'copy', kbd: c.duplicateKbd || '', action: () => c.duplicate && c.duplicate() },
      { label: '上移', icon: 'arrow-up', kbd: c.moveKbd ? 'Alt+↑' : '', action: () => c.move && c.move(-1) },
      { label: '下移', icon: 'arrow-down', kbd: c.moveKbd ? 'Alt+↓' : '', action: () => c.move && c.move(1) },
      { sep: true },
    );
    if (typeof c.copyProps === 'function' || typeof c.pasteProps === 'function') {
      items.push(
        { label: '复制属性', icon: 'copy', action: () => c.copyProps && c.copyProps() },
        { label: '粘贴属性', icon: 'layers', disabled: !!c.pasteDisabled, action: () => c.pasteProps && c.pasteProps() },
        { sep: true },
      );
    }
    if (typeof c.shortcuts === 'function') {
      items.push({ label: '快捷键清单', icon: 'help', action: () => c.shortcuts() }, { sep: true });
    }
    items.push({ label: n > 1 ? `已选 ${n} 个 · 批量删除` : '删除这行', icon: 'trash', danger: true, action: () => c.remove && c.remove() });
    return items;
  }


  /* ---------------- 角色头像与拖拽换立绘（专业模式 / AVG / 时间轴共用） ---------------- */
  const AVATAR_KEY = 'mw.showCardAvatar';
  const TL_AVATAR_KEY = 'mw.showTimelineAvatar';

  function storageGet(key, fallback) {
    try { const v = localStorage.getItem(key); return v == null ? fallback : v !== '0'; } catch (_) { return fallback; }
  }
  function storageSet(key, on) {
    try { localStorage.setItem(key, on ? '1' : '0'); } catch (_) {}
    MW.emit('avatar-pref-change', avatarSettings());
  }
  function avatarSettings() {
    return {
      cardAvatar: storageGet(AVATAR_KEY, false),
      timelineAvatar: storageGet(TL_AVATAR_KEY, true),
    };
  }
  function setAvatarSetting(which, on) {
    if (which === 'cardAvatar') storageSet(AVATAR_KEY, !!on);
    else if (which === 'timelineAvatar') storageSet(TL_AVATAR_KEY, !!on);
  }

  function pickPortraitTag(info, name, fallbackCls) {
    if (!info) return `<span class="ph">${escHtml(String(name || '?').slice(0, 1))}</span>`;
    if (info.portraitKey) return MW.imgAttrs(info.portraitKey, '', 'loading="lazy" decoding="async" onerror="this.style.display=\'none\'"');
    if (info.portraitPath) return `<img src="${escHtml(info.portraitPath)}" alt="" loading="lazy" decoding="async" onerror="this.style.display='none'">`;
    return `<span class="ph">${escHtml(String(name || '?').slice(0, 1))}</span>`;
  }

  /** 卡片左侧小头像（与媒体库 cast-var-face 同一套立绘头部裁切）；opts.title / opts.cls */
  function avatarHTML(cardOrRaw, opts) {
    const o = opts || {};
    const m = cardOrRaw && cardOrRaw.first !== undefined ? cardOrRaw : model(cardOrRaw || {});
    const first = m.first || { name: m.speaker || '旁白', subtype: 'default' };
    const name = first.name || '旁白';
    let info = null;
    try { info = MW.charInfo ? MW.charInfo(name, first.subtype || 'default') : null; } catch (_) {}
    const title = o.title != null ? o.title : `${name}${first.subtype && first.subtype !== 'default' ? ' · ' + first.subtype : ''}`;
    const cls = ['mw-sc-avatar', o.cls || ''].filter(Boolean).join(' ');
    const lineAttr = m.line ? ` data-line="${escHtml(String(m.line))}"` : '';
    return `<span class="${cls}"${lineAttr} title="${escHtml(title)}">${pickPortraitTag(info, name)}</span>`;
  }

  /** 头像内部 img 片段（给时间轴 .clip 内部直接嵌入用） */
  function avatarInnerHTML(line, first) {
    const name = (first && first.name) || '旁白';
    const sub = (first && first.subtype) || 'default';
    let info = null;
    try { info = MW.charInfo ? MW.charInfo(name, sub) : null; } catch (_) {}
    return pickPortraitTag(info, name);
  }

  /** 从语句行 / 片段 DOM 推导出对白首说话人（供时间轴头像） */
  function speakerOfLine(line) {
    const n = Number(line) || 0;
    if (!n) return null;
    const raw = typeof MW.getLine === 'function' ? MW.getLine(n) : '';
    if (!raw) return null;
    const p = typeof MW.parseLine === 'function' ? MW.parseLine(raw) : null;
    if (!p || p.type !== 'dialog') return null;
    const first = (Array.isArray(p.speakers) ? p.speakers : []).find((s) => s && (s.name || typeof s === 'string'));
    if (typeof first === 'string') return { name: first, subtype: 'default' };
    if (first && first.name) return { name: first.name, subtype: first.subtype || 'default' };
    return { name: '旁白', subtype: 'default' };
  }

  /**
   * 把素材箱角色立绘（pick: {kind:'cast', name, subtype}）替换到第 line 行台词：
   * - 台词行：替换首位说话人为 `名字.差分`（default 省略 .default），保留其它说话人、透明度和台词正文；
   * - 非台词行：在目标行位置插入一条 `[名字.差分]:` 台词行，而不是破坏原指令；
   * 返回新的 RGL 文本（由 applyDropSpeaker 调 MW.replaceLine / MW.insertLine 写回，支持撤销）。
   */
  function speakerToken(name, subtype) {
    const sub = subtype && subtype !== 'default' ? '.' + subtype : '';
    return String(name).trim() + sub;
  }

  function replaceSpeakerInRaw(raw, pick) {
    const name = String((pick && pick.name) || '').trim();
    if (!name) return String(raw || '');
    const token = speakerToken(name, pick.subtype);
    const text = String(raw == null ? '' : raw);
    const p = typeof MW.parseLine === 'function' ? MW.parseLine(text) : null;
    if (!p || p.type !== 'dialog') return null;
    const m = text.match(/^\[([^\]]*)\]/);
    if (!m) return `[${token}]` + text.replace(/^([^:：]*)([:：])/, '$2');
    const items = m[1].split(',').map((s) => s.trim()).filter(Boolean);
    // 替换第一个说话人 token（保留其原有 (透明度) 修饰，或去掉旧差分换成新差分）
    const rest = items.slice(1);
    let firstRep = token;
    if (items[0]) {
      const alpha = items[0].match(/\(\d+(?:\.\d+)?\)/);
      if (alpha) firstRep += alpha[0];
    }
    return '[' + [firstRep, ...rest].join(',') + ']' + text.slice(m[0].length);
  }

  MW.ScriptCard = {
    KIND_LABEL,
    avatarHTML,
    avatarInnerHTML,
    avatarSettings,
    setAvatarSetting,
    speakerOfLine,
    replaceSpeakerInRaw,
    speakerNames,
    speakerLabel,
    speakerField,
    normalizeSpeakers,
    kindOf,
    sentenceRange,
    model,
    headerHTML,
    leadHTML,
    bodyHTML,
    inlineEdit,
    menuItems,
    quickMenu,
  };
})();
