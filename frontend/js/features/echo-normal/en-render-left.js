/* Layer: feature (echonormal)
 * Responsibility: Workspace scroll capture/restore, left sidebar render signature/sync, and main `render()` + `leftHTML()`.
 * Depends on: injected ctx from echo-normal.js controller.
 * Exposes: MW.Features.EchoNormal.createRenderLeft(ctx) -> { captureScroll, restoreScroll, leftContentKey, syncLeftState, revealInlineOnly, normalRenderSig, render, projName, currentEp, sourceLabel, leftHTML }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createRenderLeft(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, EDITORS, S, bind, esc, icon, openEpisode, activeTab,
      centerHTML, footerHTML, groupMedia, rightHTML,
      pickedDiffs, bindAttrDialog, charGroups, refreshVideoList, scrollCharToActive, syncDiffSelection,
    } = ctx;

    function captureScroll() {
      const g = (sel) => { const el = st.root.querySelector(sel); return el ? el.scrollTop : 0; };
      const tabEl = st.root.querySelector('.en-tabbar');
      return { left: g('.en-left'), chars: g('#enChars'), eps: g('.en-eps'), grid: g('.en-grid-wrap'), props: g('.en-props'), tabsX: tabEl ? tabEl.scrollLeft : 0 };
    }
    function restoreScroll(sc) {
      const s = (sel, v) => { const el = st.root.querySelector(sel); if (el) el.scrollTop = v; };
      s('.en-left', sc.left); s('#enChars', sc.chars); s('.en-eps', sc.eps);
      s('.en-grid-wrap', sc.grid); s('.en-props', sc.props);
      const tabEl = st.root.querySelector('.en-tabbar'); if (tabEl) tabEl.scrollLeft = sc.tabsX || 0;
    }
    // 左栏结构签名：只包含会影响左栏 DOM 结构/文案的数据；激活态、折叠态由 syncLeftState 原位同步
    function leftContentKey() {
      const g = groupMedia(), allGroups = charGroups(true), groups = charGroups();
      const eps = MW.S.episodes?.length ? MW.S.episodes : ['当前剧本'];
      return JSON.stringify([
        projName(), sourceLabel(),
        EDITORS.map((e) => (g[e.key] || []).length),
        allGroups.length > 5 || !!S.charQ,
        groups.map((gr) => [gr.name, gr.color, gr.diffs.length]),
        eps, S.charQ || ''
      ]);
    }
    function syncLeftState() {
      const left = st.root && st.root.querySelector('.en-left');
      if (!left) return;
      left.querySelectorAll('.en-sec-head[data-fold]').forEach((head) => {
        const k = head.dataset.fold, folded = !!S.fold[k], sec = head.closest('.en-sec');
        if (sec) sec.classList.toggle('folded', folded);
        const body = k === 'media' ? left.querySelector('.en-typelist') : k === 'chars' ? left.querySelector('#enChars') : k === 'eps' ? left.querySelector('.en-eps') : null;
        if (body) body.style.display = folded ? 'none' : '';
      });
      left.querySelectorAll('.en-type[data-open^="media-"]').forEach((el) => {
        el.classList.toggle('active', S.tabs.some((t) => t.id === el.dataset.open) && S.active === el.dataset.open);
      });
      left.querySelectorAll('.en-cgroup').forEach((el) => {
        const btn = el.querySelector('.en-char[data-open^="char-"]');
        el.classList.toggle('active', !!(btn && S.active === btn.dataset.open));
      });
      const curEp = currentEp();
      left.querySelectorAll('.en-file[data-script-file]').forEach((el) => {
        el.classList.toggle('active', S.active === el.dataset.open);
        const cur = el.dataset.scriptFile === curEp;
        let dot = el.querySelector('.cur');
        if (cur && !dot) { dot = document.createElement('i'); dot.className = 'cur'; dot.textContent = '●'; el.appendChild(dot); }
        else if (!cur && dot) dot.remove();
      });
      const cq = left.querySelector('#enCharQ');
      if (cq && document.activeElement !== cq && cq.value !== (S.charQ || '')) cq.value = S.charQ || '';
    }
    // 只横向调整指定容器 scrollLeft，绝不调用 scrollIntoView 连带动画/外层滚动
    function revealInlineOnly(el, container) {
      const box = container || el?.closest('.en-tabbar');
      if (!box || !el) return;
      const b = box.getBoundingClientRect(), r = el.getBoundingClientRect();
      if (r.left < b.left) box.scrollLeft += r.left - b.left - 2;
      else if (r.right > b.right) box.scrollLeft += r.right - b.right + 2;
    }
    function normalRenderSig() {
      return JSON.stringify([
        S._normRev || 0, currentEp(), S.active, S.tabs.length, S.tabs.map((t) => t.id).join('|'),
        S.sel?.name || '', S.selDiff?.name || '', S.selDiff?.diff || '', (S.multi || []).join(','),
        JSON.stringify(S.charOpen || {}), JSON.stringify(S.groupFold || {}), JSON.stringify(S.openFolder || {}), S.selFolder || '', S.menu ? 1 : 0, S.videoSel || ''
      ]);
    }

    function render() {
      if (!st.root) return;
      syncDiffSelection();
      const sc = captureScroll();
      const t = activeTab(), old = st.normEditor;
      const isLive=t?.kind==='script' && (!t.ep || t.ep===currentEp());
      // 同一集的树、页签重绘不应重建文本框、清掉撤销栈或抢走光标。
      const keep=old && isLive && !old.input.readOnly && old.owner===MW.S.doc && old.tab===t.id &&
        old.episode===currentEp() && MW.CommandZh.source(old.input)===MW.S.doc.rgl;
      const resume=keep ? old.keepView() : null;
      const lKey = leftContentKey();
      let keepLeft = st.root.querySelector('.en-left');
      keepLeft = keepLeft && keepLeft._contentKey === lKey ? keepLeft : null;
      if (keepLeft) keepLeft.remove();
      if (!keep) { old?.destroy(); st.normEditor = null; }
      S._lastRenderSig = normalRenderSig();
      S._lastBoundTabId = '';
      st.root.innerHTML = `
        ${leftHTML()}
        ${centerHTML(t)}
        ${rightHTML(t)}
        ${t && t.kind !== 'script' ? footerHTML(t) : ''}
        ${S.menu ? `<div class="en-menu" style="left:${S.menu.x}px;top:${S.menu.y}px">${S.menu.items}</div>` : ''}
      `;
      if (keepLeft) {
        const newLeft = st.root.querySelector('.en-left');
        if (newLeft) newLeft.replaceWith(keepLeft);
      }
      const curLeft = st.root.querySelector('.en-left');
      if (curLeft) curLeft._contentKey = lKey;
      bind();
      syncLeftState();
      if (t?.type === 'Video' && S.videoDoc !== MW.S.doc && !S.videoPending) refreshVideoList(true);
      bindAttrDialog();
      MW.hydrateWildcardImgs?.(st.root);
      st.root.querySelectorAll('canvas[data-sp-path]').forEach(cv=>MW.SpineStudio.preview(cv,cv.dataset.spPath));
      st.root.querySelectorAll('canvas[data-l2d-path]').forEach(cv=>MW.Live2DStudio?.preview(cv,cv.dataset.l2dPath));
      restoreScroll(sc);
      // 仅在显示层解析内置逻辑键，保留媒体定义原文，缩略图与舞台共用一套绘制。
      st.root.querySelectorAll('canvas[data-en-prop]').forEach(cv=>MW.Stage.propThumb(cv,cv.dataset.enProp));
      st.root.querySelectorAll('canvas[data-en-bg]').forEach((cv) => {
        const frame = MW.Stage.backgroundThumb(cv.dataset.enBg, cv.width, cv.height);
        cv.getContext('2d').drawImage(frame, 0, 0);
      });
      if (t && t.kind === 'script') {
        // 页签下只挂一份编辑器，不再先构造旧的分页剧本及其事件再销毁。
        const full = st.root.querySelector('.en-center.full');
        if (full && MW.RGLEditor?.mount) {
          if (!isLive) {
            const ro = document.createElement('div');
            ro.className = 'en-readonly';
            ro.innerHTML = `此页签是非当前集（只读快照）· <button data-open="script-${esc(t.ep)}">切回这一集</button>`;
            ro.querySelector('button').onclick=()=>openEpisode(t.ep);
            full.appendChild(ro);
          }
          const wrap = document.createElement('div');
          wrap.className = 'en-editor-wrap';
          if (keep) {
            wrap.appendChild(old.el); full.appendChild(wrap); resume();
            if (MW.S.selection.line && MW.S.selection.line!==old.getLine() && !old.el.contains(document.activeElement)) {
              old.setLine(MW.S.selection.line);
            }
            old.setDiagnostics(MW.S.diags?.errors||[]);
            return;
          }
          const host = document.createElement('div');
          host.className = 'en-editor-host'; host.id = 'enEditorHost';
          wrap.appendChild(host);
          full.appendChild(wrap);
          const ed = MW.RGLEditor.mount(host, {
            value: isLive ? null : String(t.rgl || ''),
            readOnly: !isLive,
            onLine: (n) => { if(isLive && n && MW.S.mode==='normal' && host.contains(document.activeElement) && n!==MW.S.selection.line) { S.lineSel = n; MW.selectLine(n); } },
          });
          if (ed) {
            if (isLive) S.lineSel=MW.S.selection.line;
            if (S.lineSel) ed.setLine(S.lineSel);
            ed.setDiagnostics((MW.S.diags && MW.S.diags.errors) || []);
            ed.owner=MW.S.doc; ed.tab=t.id; ed.episode=currentEp();
            st.normEditor = ed;
          }
        }
        return;
      }
      scrollCharToActive();
    }


    function projName() {
      return (MW.S.doc && MW.S.doc.meta && MW.S.doc.meta.name) || '未命名工程';
    }
    function currentEp() {
      return (MW.currentEpisode && MW.currentEpisode()) || (MW.S.source && MW.S.source.episode) || '';
    }
    function sourceLabel() {
      const s = MW.S.source;
      if (s) return `${s.episode || ''}`;
      const b = MW.S.localBundle;
      return b ? (b.episode || b.name || '本地工程') : '摸工坊示例工程';
    }

    function leftHTML() {
      const g = groupMedia();
      const allGroups = charGroups(true);
      const groups = charGroups();
      const eps = MW.S.episodes?.length ? MW.S.episodes : ['当前剧本'];
      return `
        <aside class="en-left">
          <div class="en-banner">
            <div class="bn-art"></div>
            <div class="bn-name" title="${esc(projName())}">${esc(projName())}</div>
            <div class="bn-sub" title="${esc(sourceLabel())}">${esc(sourceLabel())}</div>
          </div>
          <div class="en-left-tools">
            <button data-act="save" title="保存工程"><span class="echo-ico" data-ico="save"></span></button>
            <button data-act="settings" title="项目设置"><span class="echo-ico" data-ico="setting"></span></button>
            <button data-act="import" title="导入工程文件"><span class="echo-ico" data-ico="import"></span></button>
            <button data-act="export" title="导出工程文件"><span class="echo-ico" data-ico="export"></span></button>
            <button data-act="exportScripts" title="导出媒体库…（可自选媒体库/角色表/剧本/台词表）" aria-label="导出媒体库或自选内容">${icon('echo-download')}</button>
            <button data-act="relocate" title="找回素材（素材重定位）" aria-label="找回素材">${icon('echo-folder-search')}</button>
            <button data-act="closeProj" title="关闭工程，返回首页"><span class="echo-ico" data-ico="close"></span></button>
          </div>

          <div class="en-sec${S.fold.media ? ' folded' : ''}">
            <div class="en-sec-head" data-fold="media"><i>${icon('chevron-down')}</i>媒体库</div>
            <div class="en-typelist" ${S.fold.media ? 'style="display:none"' : ''}>
              ${EDITORS.map((e) => {
                const n = (g[e.key] || []).length;
                const on = S.tabs.some((t) => t.id === 'media-' + e.key) && S.active === 'media-' + e.key;
                return `<button class="en-type ${on ? 'active' : ''}" data-open="media-${e.key}">
                  ${icon(e.icon)}<span>${e.label}</span><em>(${e.hint})</em><i class="c">${e.key==='Video'?'':n}</i>
                </button>`;
              }).join('')}
            </div>
          </div>

          <div class="en-sec${S.fold.chars ? ' folded' : ''}">
            <div class="en-sec-head" data-fold="chars"><i>${icon('chevron-down')}</i>角色配置
              <button class="add" data-act="allDiffs" title="跨角色筛选、框选和批量修改差分">总表${pickedDiffs.size?` · ${pickedDiffs.size}`:''}</button>
              <button class="add" data-act="newChar" title="新增角色">新增+</button></div>
            ${(allGroups.length > 5 || S.charQ) ? `<div class="en-mini-search">${icon('search')}
              <input id="enCharQ" placeholder="筛选角色…" value="${esc(S.charQ || '')}">${S.charQ ? `<button type="button" class="en-search-clear" data-clear-charq aria-label="清除角色筛选" title="清除筛选">×</button>` : ''}</div>` : ''}
            <div class="en-chars" id="enChars" ${S.fold.chars ? 'style="display:none"' : ''}>
              ${groups.length ? groups.map((gr) => {
                const on = S.active === 'char-' + gr.name;
                const open = !!S.charOpen[gr.name];
                return `<div class="en-cgroup ${on ? 'active' : ''}">
                  <button class="en-char" data-open="char-${esc(gr.name)}" title="${esc(gr.name)}">
                    <span class="dot" style="--dot:${esc(gr.color)}"></span>
                    <span class="nm">${esc(gr.name)}</span>
                    ${gr.diffs.length > 1 ? `<i class="sub">${gr.diffs.length}</i>` : ''}
                  </button>
                </div>`;
              }).join('') : `<div class="en-empty-mini">（无角色）</div>`}
            </div>
          </div>

          <div class="en-sec${S.fold.eps ? ' folded' : ''}">
            <div class="en-sec-head" data-fold="eps"><i>${icon('chevron-down')}</i>剧本文件
              <button class="add" data-act="newEp" title="新增剧本">新增+</button></div>
            <div class="en-eps" ${S.fold.eps ? 'style="display:none"' : ''}>
              ${eps.length ? eps.map((e) => {
                const on = S.active === 'script-' + e;
                const cur = currentEp() === e;
                return `<button class="en-file ${on ? 'active' : ''}" data-open="script-${esc(e)}" data-script-file="${esc(e)}" title="${esc(e)}">
                  ${icon('note')}<span>${esc(e)}</span>${cur ? '<i class="cur">●</i>' : ''}
                </button>`;
              }).join('') : `<div class="en-file empty">（未载入回声工程）</div>`}
            </div>
          </div>
        </aside>`;
    }



    return { captureScroll, restoreScroll, leftContentKey, syncLeftState, revealInlineOnly, normalRenderSig, render, projName, currentEp, sourceLabel, leftHTML };
  }

  MW.Features.EchoNormal.createRenderLeft = createRenderLeft;
})();
