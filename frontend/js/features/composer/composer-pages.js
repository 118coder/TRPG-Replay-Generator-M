/* Layer: feature (composer)
 * Responsibility: Composer hub page, fresh composition factory, and templates overview page rendering.
 * Depends on: injected callbacks/getters ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerPages(ctx) -> { hubStats, renderHubPage, createFreshComp, renderTemplatesPage }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerPages(ctx = {}) {
    const {
      $, esc, icon, btn, E, StageHub, RackHall, compTabs,
      getState, setState, draftText, displayTime, getTplDoc, nameOf,
      stop, fresh, make, replace, render,
      stopTplHover, paintTemplateCards, startTplHover, getTplHoverCard,
    } = ctx;

    function hubStats() {
      const { doc, templates } = getState();
      const allSlots = (doc?.layers || []).filter(MW.Containers.isSlot);
      const mine = templates.filter((x) => !x.builtIn).length;
      const builtin = templates.filter((x) => x.builtIn).length;
      const sys = (MW.SystemPanels?.list?.() || []).length;
      const used = MW.lines().filter((s) => s.trim().startsWith('<compose>:')).length;
      return { containers: allSlots.length, onStage: allSlots.filter((l) => !l.off).length, mine, sys, builtin, used };
    }

    function renderHubPage() {
      const host = $('#cmRack');
      if (!host || !StageHub) return;
      const { doc, savedState, selectedTemplate, instance, head } = getState();
      const dirty = savedState !== draftText(doc);
      const stateLabel = dirty ? '有修改' : selectedTemplate ? '已保存' : instance ? '剧本实例' : '草稿';
      const onStageN = doc ? doc.layers.filter((l) => MW.Containers.enabled(l, doc)).length : 0;
      StageHub.renderHub(host, {
        esc, icon, doc,
        stats: hubStats(),
        resume: doc ? {
          name: doc.name || '未命名演出',
          dirty,
          stateLabel,
          summary: `${displayTime(doc.n)} 秒 · ${onStageN} 个图层 · 停在第 ${head} 帧`,
        } : null,
      });
    }

    function createFreshComp(kind, opt = {}) {
      stop();
      let d;
      if (kind === 'impact') {
        d = fresh(false);
        d.name = opt.name || '全屏震屏 / 闪烁';
        const sh = make(d, '效果', '', 0, Math.min(d.n, Math.max(12, Math.round(d.fps * 0.5))), 'fx.shake', '震屏');
        sh.p.strength = '22';
        const fl = make(d, '效果', '', 0, Math.min(d.n, Math.max(6, Math.round(d.fps * 0.25))), 'fx.flash', '白闪');
        fl.p.alpha = '0.6';
      } else if (kind === 'duet') {
        d = fresh(false);
        d.name = opt.name || '双人立绘互动';
        d.avoid = false;
        const a = make(d, '角色', 'bai-normal'), b = make(d, '角色', 'hei-normal');
        a.keys = [E.numKey(0, 520, 580, 95, 0, 100), E.numKey(Math.min(d.n - 1, Math.round(d.fps * 0.4)), 580, 570, 100, 0, 100)];
        b.keys = [E.numKey(0, 1400, 580, 95, 0, 100)];
      } else {
        d = fresh(false);
        if (opt.name) d.name = opt.name;
        if (Number.isFinite(opt.seconds) && opt.seconds > 0) d = E.retime(d, Math.max(1, Math.round(opt.seconds * d.fps)));
      }
      replace(d);
      setState({ page: 'edit', group: '效果预设', inspTab: 'fx' });
      compTabs.openMain(d.name || '主演出');
      render();
      MW.toast(`已创建「${d.name}」，可从右侧素材箱拖入图片，也可以打开「编辑容器」`, 'ok', 2000);
    }

    function renderTemplatesPage() {
      const host = $('#cmRack');
      if (!host) return;
      const { templates, tplTab, tplSysGroup, tplQuery } = getState();
      const rows = templates.map((item, i) => ({ item, i }));
      const mineAll = rows.filter((x) => !x.item.builtIn);
      const builtinAll = rows.filter((x) => x.item.builtIn);
      const sysAll = MW.SystemPanels?.list?.() || [];
      const scriptAll = MW.lines().map((s, i) => ({ s, i })).filter((x) => x.s.trim().startsWith('<compose>:'));
      const q = tplQuery.trim().toLowerCase();
      const sysGroupName = (g) => MW.SystemPanels?.groupOf?.(g)?.name || RackHall?.groupLabel?.(g) || g || '规则模板';
      const sysGroupOrder = [];
      const sysCounts = new Map();
      for (const p of sysAll) {
        const g = p.group || 'other';
        if (!sysCounts.has(g)) { sysGroupOrder.push(g); sysCounts.set(g, 0); }
        sysCounts.set(g, sysCounts.get(g) + 1);
      }
      const matchText = (...parts) => !q || parts.some((v) => String(v || '').toLowerCase().includes(q));
      const mine = mineAll.filter(({ item }) => matchText(item.name, item.doc, item.desc));
      const builtin = builtinAll.filter(({ item }) => matchText(item.name, item.doc, item.desc));
      const sysFiltered = sysAll.filter((p) => {
        if (tplTab === 'sys' && tplSysGroup !== 'all' && (p.group || 'other') !== tplSysGroup) return false;
        return matchText(p.name, p.doc, sysGroupName(p.group), p.id);
      });
      const scriptLines = scriptAll.filter(({ s, i }) => matchText(nameOf(s), s, `第 ${i + 1} 行`));
      const totalAll = mineAll.length + builtinAll.length + sysAll.length + scriptAll.length;
      const show = (k) => tplTab === 'all' || tplTab === k;
      const cardMetaOf = (item) => {
        const d = getTplDoc(item);
        if (!d) return { layers: 0, dur: '' };
        const layers = d.layers.filter(MW.Containers.isSlot).length;
        const sec = Math.max(0.1, d.n / (d.fps || 30));
        return { layers, dur: (sec >= 10 ? sec.toFixed(0) : sec.toFixed(1)) + 's' };
      };
      const card = ({ item, i }) => {
        const meta = cardMetaOf(item);
        const desc = MW.Containers.cleanTplDoc ? MW.Containers.cleanTplDoc(item) : String(item.doc || item.desc || '预设动作与图层编排').slice(0, 36);
        const metaText = [meta.layers ? meta.layers + ' 层' : '', meta.dur].filter(Boolean).join(' · ');
        const actions = item.builtIn
          ? `${btn('open:' + i, '预览', 'eye', 'is-primary-ghost', '预览并替换容器')}${btn('reuse:' + i, '复制', 'copy', '', '复制为我的演出')}${btn('cast:' + i, '换角', 'user', '', '换角套用')}`
          : `${btn('open:' + i, '预览', 'eye', 'is-primary-ghost', '预览并替换容器')}${btn('reuse:' + i, '套用', 'copy', '', '套用副本')}${btn('cast:' + i, '换角', 'user', '', '换角套用')}${btn('delete:' + i, '', 'trash', 'danger is-icon', '删除模板')}`;
        return `<article class="cm-tpl-card${item.builtIn ? ' is-builtin' : ''}" data-tpl-card="${esc(item.id || i)}">
          <button type="button" class="cm-tpl-card-main" data-cm="open:${i}" title="${esc(item.name + ' · ' + desc)}">
            <div class="cm-tpl-cover" aria-hidden="true">
              <canvas class="cm-tpl-cv" width="384" height="216" data-tpl-idx="${i}"></canvas>
              ${metaText ? `<span class="cm-tpl-cv-meta">${esc(metaText)}</span>` : ''}
              <span class="cm-tpl-play-bar"><i></i></span>
            </div>
            <span class="cm-tpl-meta"><b>${esc(item.name)}</b><small>${esc(desc)}</small></span>
          </button>
          <div class="cm-tpl-card-actions">${actions}</div>
        </article>`;
      };
      const groupedSysHTML = () => {
        if (!sysFiltered.length || !RackHall) return '';
        if (tplTab === 'sys' && tplSysGroup !== 'all') {
          return `<div class="cr-tpl-grid" data-cards="tpl">${sysFiltered.map((p) => RackHall.templateCardHTML(p, { esc, active: false })).join('')}</div>`;
        }
        const buckets = new Map();
        for (const p of sysFiltered) {
          const g = p.group || 'other';
          if (!buckets.has(g)) buckets.set(g, []);
          buckets.get(g).push(p);
        }
        return sysGroupOrder.filter((g) => buckets.has(g)).map((g) => {
          const list = buckets.get(g);
          return `<div class="cm-tpl-subsec">
            <div class="cm-tpl-subhead"><span>${esc(sysGroupName(g))}</span><em>${list.length}</em></div>
            <div class="cr-tpl-grid" data-cards="tpl">${list.map((p) => RackHall.templateCardHTML(p, { esc, active: false })).join('')}</div>
          </div>`;
        }).join('');
      };
      const navItem = (k, label, ic, count, active) => `<button type="button" role="tab" aria-selected="${active}" class="cm-tpl-nav-item${active ? ' active' : ''}" data-cm="tplTab:${k}"><span class="cm-tpl-nav-lbl">${icon(ic)}<span>${esc(label)}</span></span><em class="cm-tpl-count">${count}</em></button>`;
      const subNavHTML = sysGroupOrder.map((g) => {
        const on = tplTab === 'sys' && tplSysGroup === g;
        return `<button type="button" class="cm-tpl-subnav-item${on ? ' active' : ''}" data-cm="tplSys:${esc(g)}"><span>${esc(sysGroupName(g))}</span><em class="cm-tpl-count">${sysCounts.get(g)}</em></button>`;
      }).join('');
      const headTitle = tplTab === 'mine' ? '我的模板'
        : tplTab === 'builtin' ? '内置示例'
        : tplTab === 'used' ? '当前剧本已用'
        : tplTab === 'sys' ? (tplSysGroup === 'all' ? '系统规则模板' : `系统规则 · ${sysGroupName(tplSysGroup)}`)
        : '全部模板';
      const shownCount = (show('mine') ? mine.length : 0) + (show('builtin') ? builtin.length : 0) + (show('sys') ? sysFiltered.length : 0) + (show('used') ? scriptLines.length : 0);
      const mineSection = show('mine') ? (() => {
        if (mine.length) {
          return `<section class="cm-tpl-sec"><header class="cr-sec-head"><b>${icon('sparkle')}我的模板</b><small>${mine.length} 个</small></header><div class="cm-tpl-grid">${mine.map((r, idx) => card(r, idx)).join('')}</div></section>`;
        }
        if (q) return '';
        if (tplTab === 'all') {
          return `<div class="cm-tpl-empty-strip" role="status">
            <span class="cm-tpl-strip-ico">${icon('sparkle')}</span>
            <div class="cm-tpl-strip-copy"><b>还没有自存模板</b><small>在时间轴调好动作后保存到这里，方便跨剧本一键套用与换角。</small></div>
            <div class="cm-tpl-strip-acts">${btn('save', '保存当前', 'save', '')}${btn('newCompPreset', '新建演出', 'plus', 'primary')}</div>
          </div>`;
        }
        return `<section class="cm-tpl-sec"><div class="cm-tpl-empty-card" role="status"><span class="cm-tpl-empty-ico">${icon('layers')}</span><b>还没有我的模板</b><p>在时间轴或编辑容器里调整好动作后，点击「保存当前为模板」就会出现在这里。</p><div class="cm-tpl-empty-acts">${btn('save', '保存当前为模板', 'save', '')}${btn('newCompPreset', '新建演出项目', 'plus', 'primary')}</div></div></section>`;
      })() : '';
      const builtinSection = show('builtin') && (!q || builtin.length) ? `<section class="cm-tpl-sec"><header class="cr-sec-head"><b>${icon('film')}内置示例</b><small>${builtin.length} 个 · 开箱即用，点击预览替换容器</small></header>${builtin.length ? `<div class="cm-tpl-grid">${builtin.map((r, idx) => card(r, idx)).join('')}</div>` : '<p class="cm-tpl-note">暂无内置示例模板。</p>'}</section>` : '';
      const sysSingle = tplTab === 'sys' && tplSysGroup !== 'all';
      const sysSection = show('sys') && (!q || sysFiltered.length) ? `<section class="cm-tpl-sec">${sysSingle ? '' : `<header class="cr-sec-head"><b>${icon('sliders-horizontal')}系统规则模板</b><small>${sysFiltered.length} 个 · 悬停预览微动画</small></header>`}${sysFiltered.length ? groupedSysHTML() : '<p class="cm-tpl-note">当前没有可用的系统规则模板。</p>'}</section>` : '';
      const usedSection = show('used') && ((tplTab === 'used') || scriptLines.length > 0) && (!q || scriptLines.length) ? `<section class="cm-tpl-sec"><header class="cr-sec-head"><b>${icon('book-open-text')}当前剧本已用演出</b><small>${scriptLines.length} 条</small></header>${scriptLines.length ? `<div class="cm-tpl-scripts">${scriptLines.map(({ s, i }) => `<button type="button" class="cm-tpl-script" data-cm="edit:${i + 1}"><span class="cm-tpl-script-no">第 ${i + 1} 行</span><b>${esc(nameOf(s) || '未命名演出')}</b><span class="cm-tpl-script-go">编辑${icon('chevron-right')}</span></button>`).join('')}</div>` : `<div class="cm-tpl-empty-card is-slim" role="status"><span class="cm-tpl-empty-ico">${icon('book-open-text')}</span><b>当前剧本还没有插入演出</b><p>在时间轴编排完成后点击右上角「应用到剧本」，这里就会列出每一条已用演出。</p></div>`}</section>` : '';
      const noHits = q && shownCount === 0 ? `<div class="cm-tpl-empty-card" role="status"><span class="cm-tpl-empty-ico">${icon('search')}</span><b>没有找到「${esc(tplQuery)}」相关模板</b><p>试试更换关键词，或清空搜索查看全部分类。</p><div class="cm-tpl-empty-acts">${btn('tplClearSearch', '清空搜索', 'close', 'primary')}</div></div>` : '';
      const headHint = q ? `筛选中 · 「${esc(tplQuery)}」` : '点卡片先预览与替换容器，不抢占时间轴';
      host.innerHTML = `<div class="cm-tpl-page">
        <aside class="cm-tpl-rail" aria-label="模板分类与操作">
          <div class="cm-tpl-search">
            ${icon('search')}
            <input id="cmTplSearch" type="text" autocomplete="off" value="${esc(tplQuery)}" placeholder="搜索模板名称或说明…" aria-label="搜索模板">
            ${q ? `<button type="button" class="cm-tpl-search-clr" data-cm="tplClearSearch" title="清空搜索" aria-label="清空搜索">${icon('close')}</button>` : ''}
          </div>
          <nav class="cm-tpl-nav" role="tablist" aria-label="模板分类">
            ${navItem('all', '全部模板', 'grid', totalAll, tplTab === 'all')}
            ${navItem('mine', '我的模板', 'sparkle', mineAll.length, tplTab === 'mine')}
            ${navItem('builtin', '内置示例', 'film', builtinAll.length, tplTab === 'builtin')}
            ${navItem('sys', '系统规则', 'sliders-horizontal', sysAll.length, tplTab === 'sys' && tplSysGroup === 'all')}
            ${subNavHTML ? `<div class="cm-tpl-subnav" role="group" aria-label="系统规则子类">${subNavHTML}</div>` : ''}
            ${navItem('used', '当前剧本已用', 'book-open-text', scriptAll.length, tplTab === 'used')}
          </nav>
          <div class="cm-tpl-rail-foot">
            ${btn('newCompPreset', '新建演出项目', 'plus', 'cm-tpl-foot-primary')}
            ${btn('save', '保存当前为模板', 'save', 'cm-tpl-foot-btn')}
            <div class="cm-tpl-foot-row">
              ${btn('import', '导入', 'import', 'cm-tpl-foot-btn', '导入模板文件')}
              ${btn('download', '导出', 'download', 'cm-tpl-foot-btn', '导出当前模板')}
            </div>
          </div>
        </aside>
        <section class="cm-tpl-main" aria-label="${esc(headTitle)}">
          <header class="cm-tpl-head">
            <div class="cm-tpl-head-title"><h2>${esc(headTitle)}</h2><span class="cm-tpl-head-badge">${shownCount} 项</span></div>
            <div class="cm-tpl-head-side"><small>${headHint}</small>${q ? btn('tplClearSearch', '清空搜索', 'close', 'cm-tpl-mini') : ''}</div>
          </header>
          <div class="cm-tpl-body">
            ${noHits || `${mineSection}${builtinSection}${sysSection}${usedSection}`}
          </div>
        </section>
      </div>`;
      stopTplHover();
      paintTemplateCards(host);
      host.querySelectorAll('.cm-tpl-card').forEach((cardEl) => {
        cardEl.addEventListener('pointerenter', () => startTplHover(cardEl));
        cardEl.addEventListener('pointerleave', () => { if (getTplHoverCard() === cardEl) stopTplHover(); });
      });
    }

    return { hubStats, renderHubPage, createFreshComp, renderTemplatesPage };
  }

  MW.Features.Composer.createComposerPages = createComposerPages;
})();
