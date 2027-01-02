/* Layer: feature (echo-normal · smart-folders)
 * Responsibility: Deterministic 3-tier smart media folder grouping algorithm (delimiter prefix -> character-table match -> common prefix clustering) and preview/confirm modal built on MW.Dialogs.open.
 * Depends on: injected ctx { MW, S, Folders, EDITORS, esc, icon, charNames, syncMedia, render }.
 * Exposes: MW.Features.EchoNormal.createSmartFolders(ctx) -> { computePlan, applyPlan, openSmartDialog }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  const STOP_PREFIXES = new Set([
    '新建', '默认', '未命名', '图片', '立绘', '背景', '音效', '音频', '音乐',
    '气泡', '字体', '位置', '测试', '素材', '人物', '角色',
    'bg', 'se', 'bgm', 'sfx', 'cg', 'ui', 'tmp', 'test', 'new', 'img', 'pic', 'char',
  ]);

  const CJK_RE = /[\u4e00-\u9fff\u3040-\u30ff\uac00-\ud7af]/;

  function createSmartFolders(ctx = {}) {
    const mw = ctx.MW || MW;
    const S = ctx.S || {};
    const Folders = ctx.Folders;
    const EDITORS = ctx.EDITORS || [];
    const esc = typeof ctx.esc === 'function' ? ctx.esc : (mw.esc || mw.Shared.esc);
    const icon = typeof ctx.icon === 'function' ? ctx.icon : () => '';
    const charNames = (...a) => (typeof ctx.charNames === 'function' ? ctx.charNames(...a) : []);
    const syncMedia = (...a) => ctx.syncMedia?.(...a);
    const render = (...a) => ctx.render?.(...a);

    function newFolderId() {
      return 'fld_' + Date.now().toString(36) + '_' + Math.random().toString(36).slice(2, 7);
    }

    function cleanName(raw) {
      return String(raw == null ? '' : raw).trim().replace(/[\r\n]+/g, ' ');
    }

    /** 分隔符前缀提取：优先 `.`，再 `_`/`-`/`－`；若首段是通用词（如 `bg`/`立绘`）且后段还有分隔符，自动剥一层取真实主体名。 */
    function delimiterPrefix(name) {
      const raw = cleanName(name);
      if (!raw) return '';
      const dotIdx = raw.indexOf('.');
      if (dotIdx > 0) {
        const first = raw.slice(0, dotIdx).trim();
        const rest = raw.slice(dotIdx + 1).trim();
        if (first && STOP_PREFIXES.has(first.toLowerCase()) && rest) {
          const inner = delimiterPrefix(rest);
          if (inner) return inner;
        }
        return first;
      }
      const m = raw.match(/^([^_\-－]+)[_\-－](.+)$/);
      if (!m) return '';
      const head = m[1].trim();
      const tail = m[2].trim();
      if (head && STOP_PREFIXES.has(head.toLowerCase()) && tail) {
        const inner = delimiterPrefix(tail);
        if (inner) return inner;
      }
      return head;
    }

    function longestCommonPrefix(a, b) {
      const len = Math.min(a.length, b.length);
      let i = 0;
      while (i < len && a[i] === b[i]) i++;
      return a.slice(0, i).replace(/[_\-－.\s\d]+$/, '').trim();
    }

    function isValidClusterPrefix(prefix) {
      if (!prefix) return false;
      if (STOP_PREFIXES.has(prefix.toLowerCase())) return false;
      return CJK_RE.test(prefix) ? prefix.length >= 2 : prefix.length >= 3;
    }

    /**
     * 计算智能整理方案（仅分析当前分类尚未归入任何文件夹的散落素材，不打乱用户已手工建好的文件夹）。
     * 返回：{ groups: [{ key, name, existingId, reason, members: [...] }], skipped: number }
     */
    function computePlan(typeKey) {
      if (!Folders || !typeKey) return { groups: [], skipped: 0 };
      const ed = EDITORS.find((e) => e.key === typeKey);
      if (!ed || !Array.isArray(ed.types) || !ed.types.length) return { groups: [], skipped: 0 };

      const existingFolders = Folders.foldersOf(typeKey);
      const existingByName = new Map(existingFolders.map((f) => [f.name, f]));
      const groupedAlready = new Set();
      existingFolders.forEach((f) => f.items.forEach((nm) => groupedAlready.add(nm)));

      const loose = (S.media || [])
        .filter((m) => ed.types.includes(m.type) && !groupedAlready.has(m.name))
        .map((m) => m.name);

      if (!loose.length) return { groups: [], skipped: 0 };

      const assigned = new Set();
      const buckets = new Map();

      function pushBucket(name, member, reason) {
        if (!name || assigned.has(member)) return;
        let b = buckets.get(name);
        if (!b) {
          const ex = existingByName.get(name) || null;
          b = { key: name, name, existingId: ex ? ex.id : null, reason, members: [] };
          buckets.set(name, b);
        }
        b.members.push(member);
        assigned.add(member);
      }

      // 第一层：明确分隔符前缀（`.` 优先，其次 `_` / `-` / `－`）
      const tier1Counts = new Map();
      const tier1Of = new Map();
      for (const nm of loose) {
        const pre = delimiterPrefix(nm);
        if (pre && !STOP_PREFIXES.has(pre.toLowerCase())) {
          tier1Of.set(nm, pre);
          tier1Counts.set(pre, (tier1Counts.get(pre) || 0) + 1);
        }
      }
      for (const nm of loose) {
        const pre = tier1Of.get(nm);
        if (!pre) continue;
        // 若同名文件夹已存在，即使单件也归入；否则先暂存候选，等无分隔符同名项合并后再判 >=2
        if (existingByName.has(pre) || (tier1Counts.get(pre) || 0) >= 2) {
          pushBucket(pre, nm, existingByName.has(pre) ? '匹配已有文件夹' : '分隔符前缀');
        }
      }
      // 无分隔符的本体名（如 `阿丽塔`）如果恰好等于一个候选组名，合并进去！
      for (const nm of loose) {
        if (assigned.has(nm)) continue;
        if (existingByName.has(nm)) {
          pushBucket(nm, nm, '匹配已有文件夹');
        } else if (buckets.has(nm)) {
          pushBucket(nm, nm, '本体与差分同组');
        } else if ((tier1Counts.get(nm) || 0) >= 1) {
          // 恰好有一个带分隔符的同名前缀（例如 `阿丽塔` + `阿丽塔_pl`）→ 两项凑成一组！
          pushBucket(nm, nm, '本体与差分同组');
          for (const other of loose) {
            if (!assigned.has(other) && tier1Of.get(other) === nm) {
              pushBucket(nm, other, '分隔符前缀');
            }
          }
        }
      }

      // 第二层：已知角色名匹配（仅立绘页签启用；按长度降序保证 `水上明` 优先于 `水上`）
      if (typeKey === 'Animation') {
        const knownChars = [...new Set((charNames() || []).map(cleanName).filter(Boolean))]
          .sort((a, b) => b.length - a.length);
        const charHits = new Map();
        for (const nm of loose) {
          if (assigned.has(nm)) continue;
          const hit = knownChars.find((cn) => nm === cn || nm.startsWith(cn));
          if (!hit) continue;
          if (!charHits.has(hit)) charHits.set(hit, []);
          charHits.get(hit).push(nm);
        }
        for (const [cn, list] of charHits.entries()) {
          if (existingByName.has(cn) || buckets.has(cn) || list.length >= 2) {
            const reason = existingByName.has(cn) ? '匹配已有文件夹' : '匹配角色表';
            list.forEach((nm) => pushBucket(cn, nm, reason));
          }
        }
      }

      // 第三层：剩余散落项的最长公共前缀聚类（如 `侦探高兴`/`侦探悲伤` → `侦探`）
      const remaining = loose.filter((nm) => !assigned.has(nm));
      const candidatePrefixes = new Set();
      for (let i = 0; i < remaining.length; i++) {
        for (let j = i + 1; j < remaining.length; j++) {
          const lcp = longestCommonPrefix(remaining[i], remaining[j]);
          if (isValidClusterPrefix(lcp)) candidatePrefixes.add(lcp);
        }
      }
      // 长前缀优先，避免过度吞并
      const orderedPrefixes = [...candidatePrefixes].sort((a, b) => b.length - a.length);
      for (const pre of orderedPrefixes) {
        const matched = remaining.filter((nm) => !assigned.has(nm) && nm.startsWith(pre));
        if (existingByName.has(pre) || matched.length >= 2) {
          matched.forEach((nm) => pushBucket(pre, nm, existingByName.has(pre) ? '匹配已有文件夹' : '相似前缀'));
        }
      }

      // 过滤掉最终不足 2 项的新建组（匹配已有文件夹的单件保留）
      const groups = [];
      for (const b of buckets.values()) {
        if (b.existingId || b.members.length >= 2) {
          groups.push(b);
        }
      }
      // 排序：追加到已有文件夹优先，再按成员数降序，再按名称自然序
      groups.sort((a, b) => {
        if (Boolean(a.existingId) !== Boolean(b.existingId)) return a.existingId ? -1 : 1;
        if (b.members.length !== a.members.length) return b.members.length - a.members.length;
        return a.name.localeCompare(b.name, 'zh-Hans-CN');
      });

      const totalGrouped = groups.reduce((acc, g) => acc + g.members.length, 0);
      return { groups, skipped: Math.max(0, loose.length - totalGrouped) };
    }

    /** 原子应用智能整理方案（单步 MW.mark，可一键 Ctrl+Z 撤销）。 */
    function applyPlan(typeKey, selectedGroups) {
      const doc = mw.S.doc;
      if (!doc || !Folders || !Array.isArray(selectedGroups) || !selectedGroups.length) {
        return { folderCount: 0, itemCount: 0 };
      }
      const map = Folders.readFolders(doc.media);
      const list = (map[typeKey] = map[typeKey] || []);
      let folderCount = 0;
      let itemCount = 0;

      const validGroups = selectedGroups
        .map((g) => ({
          name: cleanName(g.name),
          existingId: g.existingId || null,
          members: [...new Set((g.members || []).filter(Boolean))],
        }))
        .filter((g) => g.name && g.members.length > 0);

      if (!validGroups.length) return { folderCount: 0, itemCount: 0 };

      if (mw.mark) mw.mark('智能整理文件夹');
      for (const g of validGroups) {
        let target = g.existingId ? list.find((f) => f.id === g.existingId) : null;
        if (!target) target = list.find((f) => f.name === g.name) || null;
        if (!target) {
          target = { id: newFolderId(), name: g.name, items: [] };
          list.push(target);
        }
        const moveSet = new Set(g.members);
        for (const f of list) {
          f.items = f.items.filter((nm) => !moveSet.has(nm));
        }
        for (const nm of g.members) {
          if (!target.items.includes(nm)) target.items.push(nm);
        }
        folderCount++;
        itemCount += g.members.length;
      }

      doc.media = Folders.writeFolders(doc.media, map);
      if (mw.S.ui) mw.S.ui.dirty = true;
      S.selFolder = null;
      S.sel = null;
      S.multi = [];
      syncMedia();
      if (mw.emit) mw.emit('doc');
      render();
      mw.toast(`已智能整理 ${folderCount} 个文件夹，归入 ${itemCount} 项（可 Ctrl+Z 撤销）`, 'ok', 2400);
      return { folderCount, itemCount };
    }

    function openSmartDialog(typeKey) {
      if (!mw.S.doc) return mw.toast('请先打开工程', 'warn');
      const plan = computePlan(typeKey);
      if (!plan.groups.length) {
        return mw.toast('没有可自动归类的素材（需要至少 2 个相似命名或匹配已有文件夹）', 'ok', 2600);
      }
      const edLabel = (EDITORS.find((e) => e.key === typeKey) || {}).label || typeKey;
      const bodyRows = plan.groups.map((g, idx) => {
        const badge = g.existingId
          ? `<span class="en-sf-badge is-append">追加已有</span>`
          : `<span class="en-sf-badge">新建</span>`;
        const chips = g.members.map((nm) => `<span class="en-sf-chip">${esc(nm)}</span>`).join('');
        return `<div class="en-sf-row" data-sf-idx="${idx}">
          <div class="en-sf-row-head">
            <label class="en-sf-check"><input type="checkbox" data-sf-use="${idx}" checked></label>
            ${icon('folder', 'en-sf-ico')}
            <input type="text" class="en-sf-name" data-sf-name="${idx}" value="${esc(g.name)}" aria-label="文件夹名称">
            ${badge}
            <span class="en-sf-meta">${esc(g.reason)} · ${g.members.length} 项</span>
          </div>
          <div class="en-sf-chips">${chips}</div>
        </div>`;
      }).join('');

      const note = plan.skipped
        ? `仅处理未分组的${edLabel}；另有 ${plan.skipped} 个孤立项保持原样。应用后可一键 Ctrl+Z 撤销。`
        : `仅处理未分组的${edLabel}；不会改动你已手工整理好的文件夹。应用后可一键 Ctrl+Z 撤销。`;

      mw.Dialogs.open({
        title: `智能整理文件夹 · ${edLabel}`,
        sub: note,
        body: `<div class="en-sf-list">${bodyRows}</div>`,
        footer: '<button type="button" class="btn" data-close="1">取消</button><button type="button" class="btn primary" id="enSmartApply">应用整理</button>',
        mount(box) {
          const applyBtn = box.querySelector('#enSmartApply');
          function refreshSummary() {
            let gc = 0;
            let ic = 0;
            plan.groups.forEach((g, idx) => {
              if (box.querySelector(`[data-sf-use="${idx}"]`)?.checked) {
                gc++;
                ic += g.members.length;
              }
            });
            applyBtn.disabled = gc === 0;
            applyBtn.textContent = gc ? `应用（${gc} 组 · ${ic} 项）` : '应用整理';
          }
          box.querySelectorAll('[data-sf-use]').forEach((cb) => {
            cb.onchange = refreshSummary;
          });
          refreshSummary();
          applyBtn.onclick = () => {
            const chosen = [];
            plan.groups.forEach((g, idx) => {
              const use = box.querySelector(`[data-sf-use="${idx}"]`)?.checked;
              if (!use) return;
              const nameInp = box.querySelector(`[data-sf-name="${idx}"]`);
              const nextName = cleanName(nameInp ? nameInp.value : g.name) || g.name;
              chosen.push({
                name: nextName,
                existingId: nextName === g.name ? g.existingId : null,
                members: g.members,
              });
            });
            mw.Dialogs.close();
            applyPlan(typeKey, chosen);
          };
        },
      });
    }

    return { computePlan, applyPlan, openSmartDialog };
  }

  MW.Features.EchoNormal.createSmartFolders = createSmartFolders;
})();
