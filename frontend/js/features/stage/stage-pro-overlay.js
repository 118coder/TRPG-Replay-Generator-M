/* Layer: feature (stage)
 * Responsibility: Pro canvas DOM overlay, SVG guides/handles, coordinate card, and composition issue panel.
 * Depends on: injected ctx from stage-pro.js controller.
 * Exposes: MW.Features.Stage.createStageProOverlay(ctx) -> { ensureDom, onIssueChange, tagHTML, rectSVG, anchorSVG, paintOverlay, objIssues, cardHTML, updateCard, onCardClick, updateIssuePanel, onIssueClick }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStageProOverlay(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, H, S, W, clamp, esc, fmt, fmtS,
      icon, objectMap, ui, alignSelection, clearSelection, distributeSelection, refresh, resolveTargets,
      scaleSelection, select, togglePrimaryLock, updateToolbar,
    } = ctx;

    function ensureDom() {
      if (ui.ready) return;
      const shell = document.getElementById('stageShell');
      const area = document.getElementById('stageArea');
      if (!shell || !area) return;
      st.overlay = document.createElement('div');
      st.overlay.id = 'stageProOverlay';
      st.overlay.className = 'stage-pro-overlay';
      st.overlay.setAttribute('aria-hidden', 'true');
      st.overlay.innerHTML = '<svg viewBox="0 0 1920 1080" preserveAspectRatio="none"></svg><div class="stage-pro-tags"></div>';
      shell.appendChild(st.overlay);
      st.svg = st.overlay.querySelector('svg'); st.tags = st.overlay.querySelector('.stage-pro-tags');

      st.card = document.createElement('section');
      st.card.id = 'stageGeoCard';
      st.card.className = 'stage-geo-card';
      st.card.hidden = true;
      st.card.setAttribute('aria-label', '坐标与组合变换');
      area.appendChild(st.card);

      st.issuePanel = document.createElement('section');
      st.issuePanel.id = 'stageIssuePanel';
      st.issuePanel.className = 'stage-issue-panel';
      st.issuePanel.hidden = true;
      st.issuePanel.setAttribute('aria-label', '构图检查');
      area.appendChild(st.issuePanel);
      st.card.addEventListener('click', onCardClick);
      st.issuePanel.addEventListener('click', onIssueClick);
      st.issuePanel.addEventListener('change', onIssueChange);
      ui.ready = true;
    }
    function onIssueChange(e) {
      if (e.target.matches('[data-sp-act="inspect-view"]')) {
        S.view.inspect = e.target.checked;
        try { localStorage.setItem('mw.stageInspect', S.view.inspect ? '1' : '0'); } catch (_) {}
        MW.Stage?.invalidate?.();
        refresh();
      }
    }
    const pct = (v, total) => (clamp(v / total * 100, 0, 100)).toFixed(2) + '%';
    function tagHTML(text, x, y, cls, key, below) {
      const left = clamp(x / W * 100, 1.2, 82);
      const top = clamp(y / H * 100, 2.2, 95);
      return `<span class="sp-tag ${cls || ''}${below ? ' below' : ''}" data-sp-key="${esc(key || '')}" style="left:${left.toFixed(2)}%;top:${top.toFixed(2)}%">${esc(text)}</span>`;
    }
    const rnum = (n) => Number.isFinite(Number(n)) ? (Math.round(Number(n) * 100) / 100) : 0;
    function rectSVG(b, cls) {
      if (!b || !(b.w > 0) || !(b.h > 0)) return '';
      return `<rect class="sp-shape ${cls}" x="${rnum(b.x)}" y="${rnum(b.y)}" width="${rnum(b.w)}" height="${rnum(b.h)}"/>`;
    }
    function anchorSVG(x, y, hollow) {
      return `<g class="sp-anchor${hollow ? ' hollow' : ''}"><path d="M ${rnum(x - 15)} ${rnum(y)} H ${rnum(x + 15)} M ${rnum(x)} ${rnum(y - 15)} V ${rnum(y + 15)}"/><circle cx="${rnum(x)}" cy="${rnum(y)}" r="${hollow ? 6.5 : 4.5}"/></g>`;
    }
    function paintOverlay() {
      if (!ui.ready) return;
      if (S.mode !== 'pro' || !st.last.frame || !st.last.seg || S.playing || S.ui.cleanPreview) {
        st.svg.innerHTML = ''; st.tags.innerHTML = '';
        return;
      }
      const objs = objectMap();
      const selected = st.sel.map((k) => objs.get(k)).filter(Boolean);
      const selKeys = new Set(selected.map((o) => o.key));
      const parts = [], labels = [];
      // 选中对象：原始锚点、实际边界、文字区域
      for (const o of selected) {
        const b = o.box;
        if (o.kind === 'sprite') {
          parts.push(rectSVG(b, 'sp-bounds selected'));
          if (Math.hypot(o.anchorActual.x - o.anchor.x, o.anchorActual.y - o.anchor.y) > 0.8) {
            parts.push(`<path class="sp-link" d="M ${rnum(o.anchor.x)} ${rnum(o.anchor.y)} L ${rnum(o.anchorActual.x)} ${rnum(o.anchorActual.y)}"/>`);
            parts.push(anchorSVG(o.anchor.x, o.anchor.y, true));
            parts.push(anchorSVG(o.anchorActual.x, o.anchorActual.y, false));
          } else parts.push(anchorSVG(o.anchor.x, o.anchor.y, false));
          labels.push(tagHTML(`锚点 (${fmt(o.original.x)}, ${fmt(o.original.y)})`, o.anchor.x + 10, o.anchor.y - 8, 'anchor', o.key));
          labels.push(tagHTML(`边界 ${fmt(b.x)},${fmt(b.y)} ${fmt(b.w)}×${fmt(b.h)}`, b.x + 6, b.y + 5, 'bounds below', o.key));
          if (Math.hypot(o.anchorActual.x - o.anchor.x, o.anchorActual.y - o.anchor.y) > 1) {
            labels.push(tagHTML(`实际 (${fmt(o.actual.x)}, ${fmt(o.actual.y)})`, o.anchorActual.x + 10, o.anchorActual.y + 16, 'anchor below', o.key));
          }
          if (o.locked) labels.push(tagHTML('已锁定', Math.min(b.x + b.w, W) - 4, b.y + 22, 'warn below', o.key));
        } else {
          parts.push(rectSVG(b, 'sp-bounds selected'));
          const srcDiff = Math.hypot(o.actual.x - o.original.x, o.actual.y - o.original.y) > 0.8;
          if (srcDiff) parts.push(`<path class="sp-link" d="M ${rnum(o.anchor.x)} ${rnum(o.anchor.y)} L ${rnum(o.actual.x)} ${rnum(o.actual.y)}"/>`);
          parts.push(anchorSVG(o.anchor.x, o.anchor.y, true));
          if (srcDiff) parts.push(`<circle class="sp-dot" cx="${rnum(o.actual.x)}" cy="${rnum(o.actual.y)}" r="4.5"/>`);
          labels.push(tagHTML(`锚点 (${fmt(o.original.x)}, ${fmt(o.original.y)})`, o.anchor.x + 10, o.anchor.y - 8, 'anchor', o.key));
          labels.push(tagHTML(`边界 ${fmt(b.x)},${fmt(b.y)} ${fmt(b.w)}×${fmt(b.h)}`, b.x + 6, b.y + 5, 'bounds below', o.key));
          const t = o.text;
          if (t && t.hasText && t.w > 0 && t.h > 0) {
            const bad = t.overflowX || t.overflowY || (t.x + t.w > b.x + b.w + 0.5) || (t.y + t.h > b.y + b.h + 0.5);
            parts.push(rectSVG({ x: t.x, y: t.y, w: t.w, h: t.h }, 'sp-text' + (bad ? ' over' : '')));
            labels.push(tagHTML(`文字区 ${fmt(t.x)},${fmt(t.y)} ${fmt(t.w)}×${fmt(t.h)}${bad ? ' · 溢出' : ''}`, t.x + 6, t.y - 4, bad ? 'bad' : 'text', o.key));
            if (bad) {
              const overX = Math.max(0, t.x + t.w - (b.x + b.w), t.w - t.innerW);
              const overY = Math.max(0, t.y + t.h - (b.y + b.h), t.h - t.available);
              labels.push(tagHTML(`文字溢出${overX > 0.5 ? ' 右' + fmt(overX) + 'px' : ''}${overY > 0.5 ? ' 下' + fmt(overY) + 'px' : ''}`, t.x + t.w + 4, t.y + t.h + 14, 'bad below', o.key));
            }
          }
          if (o.locked) labels.push(tagHTML('已锁定', Math.min(b.x + b.w, W) - 4, b.y + 22, 'warn below', o.key));
        }
      }
      // 未选中对象的问题标记（构图检查）
      if (S.view.inspect !== false) {
        const byKey = new Map();
        for (const it of st.last.analysis.issues) {
          if (selKeys.has(it.key)) continue;
          if (!byKey.has(it.key)) byKey.set(it.key, []);
          byKey.get(it.key).push(it);
        }
        for (const [key, list] of byKey) {
          const o = objs.get(key); if (!o) continue;
          const worst = list.some((it) => it.severity === 'error') ? 'error' : 'warn';
          const b = o.box;
          parts.push(rectSVG({ x: b.x - 5, y: b.y - 5, w: b.w + 10, h: b.h + 10 }, 'sp-issue-outline ' + worst));
          if (o.kind === 'bubble' && o.text && o.text.hasText && list.some((it) => it.kind === 'text')) {
            const t = o.text;
            parts.push(rectSVG({ x: t.x, y: t.y, w: t.w, h: t.h }, 'sp-text over'));
          }
          const first = list[0];
          labels.push(tagHTML(first.title + (list.length > 1 ? ` +${list.length - 1}` : ''), b.x + 4, b.y - 4, worst === 'error' ? 'bad' : 'warn', key));
        }
      }
      // 拖动吸附参考线
      if (st.guides) {
        for (const g of st.guides.x || []) {
          parts.push(`<line class="sp-guide" x1="${rnum(g.pos)}" y1="0" x2="${rnum(g.pos)}" y2="${H}"/>`);
          labels.push(tagHTML(g.label, g.pos + 4, 40, 'guide', 'guide'));
        }
        for (const g of st.guides.y || []) {
          parts.push(`<line class="sp-guide" x1="0" y1="${rnum(g.pos)}" x2="${W}" y2="${rnum(g.pos)}"/>`);
          labels.push(tagHTML(g.label, 14, g.pos - 4, 'guide', 'guide'));
        }
      }
      // 框选矩形
      if (st.marquee) parts.push(rectSVG(st.marquee, 'sp-marquee'));
      // 拖动实时坐标提示（跟手显示，不重建整张卡片）
      if (st.dragTip) labels.push(tagHTML(st.dragTip.text, st.dragTip.x + 14, st.dragTip.y + 22, 'dragtip', 'dragtip', true));
      st.svg.innerHTML = parts.join('');
      st.tags.innerHTML = labels.join('');
    }

    /* ---------------- 坐标卡片 ---------------- */
    function objIssues(key) { return st.last.analysis.issues.filter((it) => it.key === key); }
    function cardHTML() {
      const objs = resolveTargets(st.last.frame, st.sel);
      if (!objs.length) return '';
      if (objs.length === 1) {
        const o = objs[0];
        const rows = [];
        rows.push(`<div class="sp-row"><span>原稿锚点</span><b data-geo="anchor">(${fmt(o.original.x)}, ${fmt(o.original.y)})${o.kind === 'sprite' ? ' · 缩放 ' + fmtS(o.original.scale) : ''}</b></div>`);
        rows.push(`<div class="sp-row"><span>实际边界</span><b data-geo="bounds">(${fmt(o.box.x)}, ${fmt(o.box.y)}) ${fmt(o.box.w)}×${fmt(o.box.h)}</b></div>`);
        if (o.kind === 'sprite') {
          if (Math.abs(o.actual.x - o.original.x) > 0.05 || Math.abs(o.actual.y - o.original.y) > 0.05 || Math.abs(o.actual.scale - o.original.scale) > 0.001) {
            rows.push(`<div class="sp-row"><span>实际绘制</span><b data-geo="actual">(${fmt(o.actual.x)}, ${fmt(o.actual.y)}) · 缩放 ${fmtS(o.actual.scale)}</b></div>`);
          }
        } else {
          const t = o.text;
          if (t && t.hasText) {
            const bad = t.overflowX || t.overflowY || (t.x + t.w > o.box.x + o.box.w + 0.5) || (t.y + t.h > o.box.y + o.box.h + 0.5);
            rows.push(`<div class="sp-row${bad ? ' bad' : ''}"><span>文字区域</span><b data-geo="text">(${fmt(t.x)}, ${fmt(t.y)}) ${fmt(t.w)}×${fmt(t.h)} · ${t.lineCount} 行${bad ? ' · 溢出' : ''}</b></div>`);
          }
        }
        const its = objIssues(o.key);
        if (its.length) {
          for (const it of its) rows.push(`<div class="sp-row ${it.severity}"><span>${it.severity === 'error' ? '问题' : '提示'}</span><b data-geo="issue">${esc(it.title)}：${esc(it.detail)}</b></div>`);
        } else rows.push(`<div class="sp-row ok"><span>构图</span><b data-geo="ok">当前帧未发现文字溢出、越界或异常缩放</b></div>`);
        return `<div class="sp-card-head"><b>坐标</b><span class="sp-kind">${o.kind === 'sprite' ? '立绘' : '气泡'} · ${esc(o.name)}</span><button class="sp-x" type="button" data-sp-act="clear" aria-label="取消选择" title="取消选择">×</button></div>
          <div class="sp-rows">${rows.join('')}</div>
          <div class="sp-card-foot">
            <button type="button" class="sp-btn" data-sp-act="lock" data-locked="${o.locked ? '1' : '0'}" title="锁定后不会被误拖（快捷键 L）">${icon(o.locked ? 'lock' : 'unlock')}<span>${o.locked ? '已锁定 · 点击解锁' : '未锁定 · 点击锁定'}</span></button>
            <span class="sp-note">只提示，不自动改坐标</span>
          </div>`;
      }
      const lockedN = objs.filter((o) => o.locked).length;
      const names = objs.map((o) => o.name).slice(0, 4).join('、') + (objs.length > 4 ? '…' : '');
      return `<div class="sp-card-head"><b>已选 ${objs.length} 个对象</b><span class="sp-kind">${esc(names)}</span><button class="sp-x" type="button" data-sp-act="clear" aria-label="取消选择" title="取消选择">×</button></div>
        <div class="sp-rows"><div class="sp-row"><span>状态</span><b>${lockedN ? `其中 ${lockedN} 个已锁定（不会移动）` : '全部可移动'} · 按住 Shift 点击增减</b></div></div>
        <div class="sp-actions">
          <div class="sp-group"><span>对齐</span>
            <button type="button" class="sp-mini" data-sp-act="align-left" title="左对齐">左</button>
            <button type="button" class="sp-mini" data-sp-act="align-hcenter" title="水平居中">中</button>
            <button type="button" class="sp-mini" data-sp-act="align-right" title="右对齐">右</button>
            <button type="button" class="sp-mini" data-sp-act="align-top" title="顶对齐">上</button>
            <button type="button" class="sp-mini" data-sp-act="align-vcenter" title="垂直居中">中</button>
            <button type="button" class="sp-mini" data-sp-act="align-bottom" title="底对齐">下</button>
          </div>
          <div class="sp-group"><span>等距</span>
            <button type="button" class="sp-mini" data-sp-act="dist-h" title="横向等距（至少 3 个）"${objs.length < 3 ? ' disabled' : ''}>横</button>
            <button type="button" class="sp-mini" data-sp-act="dist-v" title="纵向等距（至少 3 个）"${objs.length < 3 ? ' disabled' : ''}>纵</button>
          </div>
          <div class="sp-group"><span>整体缩放</span>
            <button type="button" class="sp-mini" data-sp-act="scale-down" title="围绕组合中心缩小 10%（立绘缩放，气泡只移动）">−10%</button>
            <button type="button" class="sp-mini" data-sp-act="scale-up" title="围绕组合中心放大 10%">+10%</button>
          </div>
        </div>
        <div class="sp-card-foot">
          <button type="button" class="sp-btn" data-sp-act="lock">${icon(lockedN === objs.length ? 'lock' : 'unlock')}<span>${lockedN === objs.length ? '解锁全部' : '锁定全部'}</span></button>
          <span class="sp-note">只提示，不自动改坐标</span>
        </div>`;
    }
    function updateCard() {
      if (!ui.ready) return;
      const show = S.mode === 'pro' && !S.playing && !S.ui.cleanPreview && st.sel.length > 0 && st.last.frame;
      st.card.hidden = !show;
      if (show) st.card.innerHTML = cardHTML();
    }
    async function onCardClick(e) {
      const btn = e.target.closest('[data-sp-act]');
      if (!btn || btn.disabled) return;
      e.preventDefault(); e.stopPropagation();
      const act = btn.dataset.spAct;
      if (act === 'clear') { clearSelection(); return; }
      if (act === 'lock') { togglePrimaryLock(); return; }
      if (act.startsWith('align-')) { await alignSelection(act.slice(6)); return; }
      if (act === 'dist-h') { await distributeSelection('h'); return; }
      if (act === 'dist-v') { await distributeSelection('v'); return; }
      if (act === 'scale-down') { await scaleSelection(0.9); return; }
      if (act === 'scale-up') { await scaleSelection(1.1); return; }
    }

    /* ---------------- 构图检查面板 ---------------- */
    function updateIssuePanel() {
      if (!ui.ready) return;
      const open = !!S.ui.issuePanel && S.mode === 'pro' && !S.ui.cleanPreview;
      st.issuePanel.hidden = !open;
      if (!open) return;
      const issues = st.last.analysis.issues;
      const errs = issues.filter((i) => i.severity === 'error').length;
      const warns = issues.length - errs;
      const objs = objectMap();
      const rows = issues.map((it) => {
        const o = objs.get(it.key);
        return `<button type="button" class="sp-issue ${it.severity}${st.sel.includes(it.key) ? ' on' : ''}" data-sp-issue="${esc(it.key)}" title="点击选中该对象查看坐标">
          <i></i><span><b>${esc(it.title)}</b><small>${esc(it.detail)}</small></span></button>`;
      }).join('');
      st.issuePanel.innerHTML = `<div class="sp-issues-head"><b>构图检查</b>${errs || warns ? `<em class="err">${errs ? errs + ' 问题' : ''}</em>${warns ? `<em class="warn">${warns} 提示</em>` : ''}` : '<em class="ok">无异常</em>'}
          <label class="sp-toggle"><input type="checkbox" data-sp-act="inspect-view" ${S.view.inspect !== false ? 'checked' : ''}>画面标记</label>
          <button class="sp-x" type="button" data-sp-act="close-issues" aria-label="关闭构图检查">×</button></div>
        <div class="sp-issues-list">${rows || '<div class="sp-empty">当前帧未发现文字溢出、素材越界或异常缩放。</div>'}</div>
        <div class="sp-issues-foot">检查器只提示，不自动修改任何已设置的坐标；需要调整时请主动拖动或使用对齐按钮。</div>`;
    }
    async function onIssueClick(e) {
      const actEl = e.target.closest('[data-sp-act]');
      if (actEl) {
        if (actEl.dataset.spAct === 'close-issues') { S.ui.issuePanel = false; updateIssuePanel(); updateToolbar(); return; }
        return;
      }
      const btn = e.target.closest('[data-sp-issue]');
      if (!btn) return;
      const key = btn.dataset.spIssue;
      if (key) {
        select([key]);
        updateIssuePanel();
        if (MW.Stage?.invalidate) MW.Stage.invalidate();
      }
    }

    return { ensureDom, onIssueChange, tagHTML, rectSVG, anchorSVG, paintOverlay, objIssues, cardHTML, updateCard, onCardClick, updateIssuePanel, onIssueClick };
  }

  MW.Features.Stage.createStageProOverlay = createStageProOverlay;
})();
