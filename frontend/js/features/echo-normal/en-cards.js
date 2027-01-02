/* Layer: feature (echonormal)
 * Responsibility: Center workspace tabs/toolbar/filters, media grid, rig studio launcher, sprite composite preview, and card HTML rendering.
 * Depends on: injected ctx from echo-normal.js controller.
 * Exposes: MW.Features.EchoNormal.createCardsView(ctx) -> { centerHTML, toolbarHTML, filterOptions, mediaOf, shownMediaOf, openRigStudio, openLive2D, openSpine, mediaBody, displayImage, isImagePath, groupedPreviewPath, spriteCompositeHTML, cardKindLabel, cardKindTag, cardHTML }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createCardsView(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      ECHO_BG_SOLID, ECHO_EMPTY_KEYS, EDITORS, Folders, MediaCodec, S, TYPE_META, esc, icon,
      parseMediaText, render, syncMedia, tabIcon, tabTitle,
      charBody, charTableLines, charsRows, diffsOf, ensureCharHead, portraitOf, videoBody,
    } = ctx;

    function centerHTML(t) {
      const bar = `<div class="en-tabbar">
        ${S.tabs.map((x) => `<div class="en-tab ${x.id === S.active ? 'active' : ''}" data-tab="${esc(x.id)}" title="${esc(tabTitle(x))}（右键查看更多页签操作）">
          ${icon(tabIcon(x), 'en-tab-ico')}
          <span>${esc(tabTitle(x))}</span>
          <button class="x" data-close="${esc(x.id)}" title="关闭">${icon('close')}</button>
        </div>`).join('')}
        <button class="en-tab-new" data-act="newTab" title="新开媒体页签">${icon('plus')}</button>
      </div>`;

      if(t?.type==='Video')return `<section class="en-center">${bar}${videoBody(t)}</section>`;
      if (!t) return `<section class="en-center full">${bar}${MW.UIState ? MW.UIState.emptyHTML({ icon: 'panel-left-open', title: '从左侧媒体库打开一个页签', hint: '支持角色、背景、音频、视频、气泡和文字等素材。', className: 'en-empty' }) : '<div class="en-empty">从左侧媒体库打开一个页签</div>'}</section>`;
      if (t.kind === 'script') return `<section class="en-center full">${bar}</section>`;
      if (t.kind === 'char') return `<section class="en-center">${bar}${charBody(t)}</section>`;
      return `<section class="en-center">${bar}${mediaBody(t)}</section>`;
    }


    function toolbarHTML(t, count, placeholder) {
      const opts = filterOptions(t);
      const cur = opts.some((o) => o.value === S.filter) ? S.filter : '';
      return `<div class="en-toolbar">
        <div class="en-search">
          <input id="enSearch" placeholder="${esc(placeholder || '搜索材料名…')}" value="${esc(S.q)}">
          <button data-act="search">搜索</button>
        </div>
        ${opts.length ? `<select class="en-filter" id="enFilter" title="按素材类型筛选">
          <option value="">全部</option>
          ${opts.map((o) => `<option value="${esc(o.value)}" ${cur === o.value ? 'selected' : ''}>${esc(o.label)}</option>`).join('')}
        </select>` : ''}
        ${t.kind === 'media' && t.type !== 'Video' ? `<button type="button" class="en-smart-btn" data-act="smartFolders" title="根据名称算法自动匹配并整理未分组素材到文件夹">${icon('sparkle')}<span>智能整理</span></button>` : ''}
        <span class="en-count">${count}</span>
      </div>`;
    }
    function filterOptions(t) {
      if (t.kind === 'char' || t.type === 'Video') return [];
      const ed = EDITORS.find((e) => e.key === t.type);
      if (!ed || !ed.types.length) return [];
      if (t.type === 'Audio') return [{ value: 'BGM', label: '背景音乐' }, { value: 'Audio', label: '音频' }];
      const labels = {
        Pos: { Pos: '固定点', FreePos: '自由点', PosGrid: '点网格', BezierCurve: '曲线' },
        Text: { Text: '字体', StrokeText: '描边字体', RichText: '富文本', HPLabel: '血条标签' },
        Bubble: { Bubble: '气泡', Balloon: '气球', DynamicBubble: '动态气泡', ChatWindow: '聊天窗' },
        Animation: { Animation: '立绘', Sprite: '简易精灵立绘', GroupedAnimation: '组合立绘', BuiltInAnimation: '内置动画' },
        Background: { Background: '背景' },
      }[t.type] || {};
      const order = Object.keys(labels);
      const types = order.length ? order.filter((type) => ed.types.includes(type)) : ed.types;
      return types.filter((type) => TYPE_META[type]).map((type) => ({ value: type, label: labels[type] || TYPE_META[type].label || type }));
    }

    function mediaOf(t) {
      const ed = EDITORS.find((e) => e.key === t.type) || { types: [] };
      let list = S.media.filter((m) => ed.types.indexOf(m.type) >= 0);
      const q = (S.q || '').trim().toLowerCase();
      if (q) list = list.filter((m) => String(m.name).toLowerCase().includes(q));
      if (S.filter && filterOptions(t).some((o) => o.value === S.filter)) list = list.filter((m) => m.type === S.filter);
      return list;
    }

    function shownMediaOf(t) {
      const list = mediaOf(t);
      if (!t || t.kind !== 'media' || !Folders) return list;
      return Folders.viewEntries(t.type, list).items;
    }

    function openRigStudio(kind, editing) {
      const isLive2D = kind === 'live2d';
      const label = isLive2D ? 'Live2D' : 'Spine';
      const studio = isLive2D ? MW.Live2DStudio : MW.SpineStudio;
      const characters = [...new Set(charsRows().map((r) => r.Name).filter(Boolean))];
      studio.open({
        editing,
        characters,
        commit(rows, actor) {
          const doc = MW.S.doc, used = new Set(S.media.map((m) => m.name)), portraits = { ...doc.portraits };
          const claim = (base, set) => { let n = base, i = 2; while (set.has(n)) n = base + '_' + i++; set.add(n); return n; };
          let media = doc.media || '', chars = doc.chars;
          if (editing) {
            media = MediaCodec.patchMediaText(media, editing.name, 'filepath', rows[0].path);
            if (!parseMediaText(media).some((m) => m.name === editing.name && m.args.filepath === rows[0].path)) throw Error('原立绘已改变，请重新打开');
            for (const r of charsRows()) if (r.Animation === editing.name) portraits[r.Name] = { ...portraits[r.Name], [r.Subtype || 'default']: rows[0].path };
          } else {
            for (const row of rows) {
              row.name = claim(row.name, used);
              const x = Math.round((1920 - row.view.w) / 2), y = 1080 - row.view.h;
              media += `${media && !media.endsWith('\n') ? '\n' : ''}${row.name} = Animation(filepath=${MediaCodec.ser(row.path)}, scale=1, pos=(${x},${y}), tick=1, loop=True)\n`;
            }
            if (actor) {
              const lines = charTableLines(), head = ensureCharHead(lines), base = charsRows().filter((r) => r.Name === actor);
              if (!base.length || !head.includes('Animation') || !head.includes('Subtype')) throw Error('请检查角色表的差分与立绘列');
              const template = base.find((r) => r.Subtype === 'default') || base[0], diffs = new Set(diffsOf(actor));
              portraits[actor] = { ...portraits[actor] };
              for (const row of rows) {
                row.diff = claim(row.diff, diffs);
                const record = { ...template, Name: actor, Subtype: row.diff, Animation: row.name };
                lines.push(head.map((k) => record[k] ?? '').join('\t'));
                portraits[actor][row.diff] = row.path;
              }
              chars = lines.join('\n');
            }
          }
          MW.mark(editing ? `切换 ${label} 差分` : `导入 ${label} 立绘`);
          Object.assign(doc, { media, chars, portraits });
          S.q = ''; S.filter = ''; S.multi = []; syncMedia(); S.sel = S.media.find((m) => m.name === rows[0].name);
          if (isLive2D) {
            MW.compileSoon();
            render();
            return editing ? `已更新 ${editing.name}` : `已导入 ${rows.length} 个 Live2D 立绘`;
          }
          MW.S.ui.dirty = true; MW.compileNow(); MW.emit('doc'); render();
          return editing ? '已更新 ' + editing.name : `已导入 ${rows.length} 个立绘` + (actor ? `，用 [${actor}.${rows[0].diff}] 切换` : '');
        },
      });
    }
    function openLive2D(editing) { return openRigStudio('live2d', editing); }
    function openSpine(editing) { return openRigStudio('spine', editing); }

    function mediaBody(t) {
      const list = mediaOf(t);
      const view = Folders
        ? Folders.viewEntries(t.type, list)
        : { folder: null, folders: [], items: list, searching: false, ownerByName: new Map() };
      const ed = EDITORS.find((e) => e.key === t.type) || { label: t.type };
      const qText = (S.q || '').trim();
      const hasTypeFilter = !!(S.filter && filterOptions(t).some((o) => o.value === S.filter));
      const filtering = !!(qText || hasTypeFilter);
      const folderCards = view.folders.map((f) => Folders.folderCardHTML(f, t.type)).join('');
      const itemCards = view.items.map((m, i) => {
        const owner = view.searching ? view.ownerByName.get(m.name) : null;
        return cardHTML(m, i, t, owner);
      }).join('');
      const emptyEl = view.folder
        ? (MW.UIState
            ? MW.UIState.emptyHTML({
                icon: 'folder',
                title: '文件夹是空的',
                hint: '右键其他立绘选择「移到文件夹」或直接拖入这个文件夹。',
                className: 'en-empty',
              })
            : '<div class="en-empty">文件夹是空的</div>')
        : filtering
        ? (MW.UIState
            ? MW.UIState.emptyHTML({
                icon: 'search',
                title: '没有匹配的素材',
                hint: qText ? `关键词「${qText}」没有命中结果，清空筛选可查看全部分类。` : '当前类型筛选下没有素材，清空筛选可查看全部。',
                className: 'en-empty',
                actions: [{ html: '<button type="button" class="btn sm" data-act="clear-filter">清空筛选</button>' }],
              })
            : '<div class="en-empty">没有匹配的素材</div>')
        : (MW.UIState ? MW.UIState.emptyHTML({ icon: 'library-big', title: '这个分类下没有材料', hint: '可以在左侧切换分类，或导入新的素材。', className: 'en-empty' }) : '<div class="en-empty">这个分类下没有材料</div>');
      const crumb = view.folder ? Folders.folderCrumbHTML(t.type, view.folder) : '';
      const countText = view.folder
        ? view.items.length
        : (view.folders.length ? `${view.folders.length} 文件夹 · ${list.length}` : list.length);
      return `${toolbarHTML(t, countText, '搜索' + ed.label + '名…')}
        ${crumb}
        <div class="en-grid-wrap">
          <div class="en-grid">
            ${(folderCards || itemCards) ? (folderCards + itemCards) : emptyEl}
          </div>
        </div>`;
    }


    function displayImage(path, selection) {
      if (!path || MW.isBuiltinMedia?.(path)) return '';
      if (!/^char:/.test(path)) return path;
      const variant = selection && portraitOf(selection.name, selection.diff);
      return variant && !/^char:/.test(variant) ? variant : path.slice(5).replace(/^(bai|hei)$/, '$1-normal');
    }
    function isImagePath(p) {

      const k = String(p || '').trim();
      if (!k || MW.isBuiltinMedia?.(k)) return false;
      return /\.(png|jpe?g|webp|gif|bmp)$/i.test(k);
    }
    function groupedPreviewPath(m) {
      const subs = Array.isArray(m?.args?.subanimation_list) ? m.args.subanimation_list : [];
      for (const sref of subs) {
        const cname = String(sref || '').trim().replace(/^\$/, '');
        if (!cname || cname === 'None') continue;
        const sub = S.media.find((x) => x.name === cname);
        if (sub) {
          const p = displayImage(sub.args?.filepath || sub.args?.image || '');
          if (p) return p;
        }
      }
      return '';
    }
    function spriteCompositeHTML(m, path, extraAttrs = '', selection = null) {
      const a = m?.args || {};
      const base = path ? displayImage(path, selection) : (m?.type === 'GroupedAnimation' ? groupedPreviewPath(m) : '');
      if (!base) return '';
      const baseImg = MW.imgAttrs(base, '', extraAttrs);
      if (m?.type !== 'Sprite') return baseImg;
      // 分层图规则统一走 MW.spriteFaceSpec（与内核 sprite_anim_meta 对齐）。
      const { eye, mouth } = MW.spriteFaceSpec(a);
      if (!eye && !mouth) return baseImg;
      return `<div class="en-sprite-stack">${baseImg}${eye ? MW.imgAttrs(eye, 'overlay', 'draggable="false"') : ''}${mouth ? MW.imgAttrs(mouth, 'overlay', 'draggable="false"') : ''}</div>`;
    }
    /* 媒体卡片类型标识：角色立绘细分 Spine / 简易精灵 / 普通立绘，其余媒体按原版类型名显示。 */
    const CARD_KIND_LABEL = {
      Pos: '固定点', FreePos: '自由点', PosGrid: '点网格', BezierCurve: '贝塞尔曲线',
      Text: '字体', RichText: '富文本', StrokeText: '描边字体', HPLabel: '血条标签',
      Bubble: '气泡', Balloon: '气球', DynamicBubble: '动态气泡', ChatWindow: '聊天窗',
      Animation: '普通立绘', Sprite: '简易精灵立绘', GroupedAnimation: '组合立绘', BuiltInAnimation: '内置动画',
      Background: '背景', Audio: '音效', BGM: '背景音乐', Video: '视频',
    };
    function cardKindLabel(type, source) {
      if (type === 'Animation' && MW.Live2D?.is?.(source)) return 'Live2D立绘';
      if (type === 'Animation' && MW.Spine?.is?.(source)) return 'Spine立绘';
      return CARD_KIND_LABEL[type] || (TYPE_META[type] && TYPE_META[type].label) || String(type || '');
    }
    function cardKindTag(type, source) {
      const label = cardKindLabel(type, source);
      if (!label) return '';
      return `<small class="en-card-type" data-card-kind="${esc(type || '')}" title="素材类型：${esc(label)}">${esc(label)}</small>`;
    }

    function cardHTML(m, i, t, ownerFolder = null) {
      const meta = TYPE_META[m.type] || { label: m.type, color: '#d4529c', icon: 'layers' };
      const source = m.args.filepath || m.args.image || '';
      const path = displayImage(source);
      const isImg = /^char:/.test(source) || isImagePath(path) || (m.type === 'GroupedAnimation' && !!groupedPreviewPath(m));
      const fit = m.type === 'Background' ? 'cover' : 'contain';
      const sel = (S.multi.indexOf(m.name) >= 0 || (S.sel && S.sel.name === m.name)) ? 'sel' : '';
      let body;
      if (m.type === 'Background' && /^bg:/.test(path)) body = `<canvas data-en-bg="${esc(path)}" width="384" height="216"></canvas>`;
      else if (m.type === 'Background' && ECHO_BG_SOLID[String(source || '').trim().toLowerCase()]) {
        const col = ECHO_BG_SOLID[String(source).trim().toLowerCase()];
        body = `<div class="card-bg-solid" style="width:100%;height:100%;background:${col}"></div>`;
      } else if (m.type === 'Background' && ECHO_EMPTY_KEYS.has(String(source || '').trim().toLowerCase())) {
        body = `<div class="card-bg-empty"><span>透明底</span></div>`;
      }
      else if (/^prop:/.test(source)) body=`<canvas data-en-prop="${esc(source)}" width="384" height="216"></canvas>`;
      else if (isImg) body = spriteCompositeHTML(m, source, `loading="lazy" style="object-fit:${fit}" onerror="this.style.display='none'"`);
      else if (['Text', 'RichText', 'StrokeText', 'HPLabel'].includes(m.type)) {
        const sample=MW.Stage.textSample(m,'测试文本 Aa 123');
        body = `<div class="card-text-preview"><img data-font-card="${esc(m.name)}" alt="测试文本 Aa 123" src="${sample.url}" width="${sample.width}" height="${sample.height}" draggable="false"></div>`;
      } else if (['Bubble', 'Balloon', 'DynamicBubble', 'ChatWindow'].includes(m.type)) {
        body = `<div class="card-bubble-preview">${icon('bubble')}<span>${esc(meta.label)} · 测试气泡</span></div>`;
      } else if (m.type === 'PosGrid') {
        body = `<div class="card-grid-preview"></div>`;
      } else if (m.type === 'BezierCurve') {
        body = `<div class="card-curve-preview"><svg viewBox="0 0 100 60"><path class="en-card-curve-path" d="M8 52 C 25 5, 70 5, 92 44" fill="none" stroke-width="2"/></svg></div>`;
      } else if (m.type === 'BGM' || m.type === 'Audio') {
        body = `<div class="card-audio-preview">${icon(m.type === 'BGM' ? 'music' : 'volume')}<span>${esc(m.type)}</span></div>`;
      } else {
        body = `<div class="ph">${icon(meta.icon)}</div>`;
      }
      const lbl = MW.EchoLabels?.resolve ? MW.EchoLabels.resolve(m.args?.label_color) : null;
      const headAttr = lbl ? ` data-label-color="${esc(lbl.key)}" style="background:${lbl.hex};color:${lbl.ink}" title="标色：${esc(lbl.zh)}（${esc(lbl.key)}）"` : '';
      const dot = lbl ? '' : `<span class="en-card-kind" style="--kind:${meta.color}"></span>`;
      const folderBadge = ownerFolder ? `<span class="en-card-folder" title="所在文件夹：${esc(ownerFolder.name)}">${icon('folder')}${esc(ownerFolder.name)}</span>` : '';
      return `<button class="en-card ${sel}" data-card="${i}" data-media-name="${esc(m.name)}" draggable="true" aria-pressed="${!!sel}" title="${esc(m.name)}">
        <div class="head en-card-head"${headAttr}>${dot}<span class="en-card-title">${esc(m.name)}</span>${cardKindTag(m.type, source)}</div>
        <div class="body">${body}${folderBadge}</div>
      </button>`;
    }


    return { centerHTML, toolbarHTML, filterOptions, mediaOf, shownMediaOf, openRigStudio, openLive2D, openSpine, mediaBody, displayImage, isImagePath, groupedPreviewPath, spriteCompositeHTML, cardKindLabel, cardKindTag, cardHTML };
  }

  MW.Features.EchoNormal.createCardsView = createCardsView;
})();
