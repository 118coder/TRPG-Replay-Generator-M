/* Layer: feature (editor)
 * Responsibility: 剧本坞右上角「齿轮设置菜单」（卡片头像开关、时间轴片段头像开关，后续新开关往这里加）
 *   与「从素材箱拖角色立绘/差分到台词卡片自动替换说话人立绘」（专业模式 #scriptList / AVG #avgBlocks 共用）。
 * Depends on: window.MW（MW.ScriptCard、MW.getLine、MW.replaceLine、MW.insertLine、MW.showContext、MW.parseLine）。
 * Exposes: MW.ScriptCardDrop = { init, openGearMenu, refreshSettingsUI, applyCastDrop, attach }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Editor = MW.Features.Editor || {};

  const ASSET_MIME = 'application/x-mw-asset';
  let gearBound = false;

  function gearBtn() { return document.getElementById('scriptGearBtn'); }

  function refreshSettingsUI() {
    if (!MW.ScriptCard) return;
    const cfg = MW.ScriptCard.avatarSettings();
    document.querySelectorAll('#scriptGearBtn, [data-avg-gear]').forEach((btn) => {
      btn.classList.toggle('active', cfg.cardAvatar);
      btn.setAttribute('aria-pressed', cfg.cardAvatar ? 'true' : 'false');
      btn.title = cfg.cardAvatar ? '剧本显示设置（已开启头像显示）' : '剧本显示设置';
    });
  }

  function refreshViews() {
    const cfg = MW.ScriptCard.avatarSettings();
    // 广播偏好变化：时间轴模块监听后只增量刷新片段头像角标，不重建整棵轨道 DOM
    if (MW.emit) MW.emit('avatar-pref-change', cfg);
    try {
      if (MW.S && MW.S.mode === 'avg' && MW.AVG) {
        if (MW.AVG.render) MW.AVG.render();
        else if (MW.AVG.enter) MW.AVG.enter(true);
      } else if (MW.Editor && MW.Editor.render) {
        // restoreScroll: true 跳过 page.html 短路缓存；jump 到当前行保证 drawPage 不提前 return 且视口不跳
        const ln = (MW.S.selection && MW.S.selection.line) || 0;
        MW.Editor.render({ restoreScroll: true, jump: ln });
      }
    } catch (_) {}
  }

  function openGearMenu(anchor, x, y) {
    const cfg = MW.ScriptCard.avatarSettings();
    const r = anchor ? anchor.getBoundingClientRect() : null;
    const px = x != null ? x : (r ? r.right - 6 : window.innerWidth - 200);
    const py = y != null ? y : (r ? r.bottom + 4 : 60);
    const clean = [
      {
        label: '开启头像显示', icon: 'user', checked: cfg.cardAvatar, act: 'toggle-card-avatar',
        action: () => {
          MW.ScriptCard.setAvatarSetting('cardAvatar', !MW.ScriptCard.avatarSettings().cardAvatar);
          refreshSettingsUI();
          refreshViews();
        },
      },
      {
        label: '时间轴片段显示头像', icon: 'image', checked: cfg.timelineAvatar, act: 'toggle-timeline-avatar',
        action: () => {
          MW.ScriptCard.setAvatarSetting('timelineAvatar', !MW.ScriptCard.avatarSettings().timelineAvatar);
          refreshSettingsUI();
          refreshViews();
        },
      },
    ];
    MW.showContext(px, py, clean);
  }

  function initGear() {
    const btn = gearBtn();
    if (!btn || gearBound) return;
    gearBound = true;
    btn.addEventListener('click', (e) => {
      e.preventDefault(); e.stopPropagation();
      openGearMenu(btn);
    });
    refreshSettingsUI();
  }

  /* ---------------- 素材拖拽：把角色立绘/差分拖进台词框替换角色立绘 ---------------- */
  function readPick(e) {
    try {
      const raw = e.dataTransfer && e.dataTransfer.getData(ASSET_MIME);
      if (raw) return JSON.parse(raw);
    } catch (_) {}
    if (MW.S && MW.S.ui && MW.S.ui.dragAsset) return MW.S.ui.dragAsset;
    return null;
  }

  function isCastDrag(e) {
    if (e && e.dataTransfer && Array.from(e.dataTransfer.types || []).includes(ASSET_MIME)) {
      const p = readPick(e);
      return !p || p.kind === 'cast';
    }
    const p = readPick(e);
    return !!(p && p.kind === 'cast');
  }

  function isDialogCard(target) {
    if (!target) return null;
    // AVG 卡片（.avg-blk[data-blk]）或专业模式卡片（#scriptList .srow[data-line]）
    const av = target.closest('#avgBlocks .avg-blk[data-blk]');
    const pro = target.closest('#scriptList .srow[data-line]');
    const el = av || pro;
    if (!el || el.classList.contains('chapter') || el.classList.contains('blank')) return null;
    const line = Number(el.dataset.line);
    if (!line) return null;
    const raw = MW.getLine(line) || '';
    const p = MW.parseLine(raw);
    if (!p || p.type !== 'dialog') return null;
    return { el, line, raw, mode: av ? 'avg' : 'pro' };
  }

  function isNonDialogRow(target) {
    if (!target) return false;
    const el = target.closest('#avgBlocks .avg-blk[data-line], #scriptList .srow[data-line]');
    return !!(el && !el.classList.contains('chapter'));
  }

  function clearMarks(root) {
    const scope = root || document;
    scope.querySelectorAll('.mw-cast-drop-over, .mw-cast-drop-insert').forEach((el) => {
      el.classList.remove('mw-cast-drop-over', 'mw-cast-drop-insert');
    });
  }

  async function applyCastDrop(targetLine, pick, opts) {
    const o = opts || {};
    if (!pick || pick.kind !== 'cast' || !pick.name) return false;
    const name = String(pick.name).trim();
    const sub = pick.subtype || 'default';
    const validSubs = MW.variantsOf ? MW.variantsOf(name) : [];
    const realSub = validSubs.length && !validSubs.includes(sub) ? (validSubs[0] || 'default') : sub;
    const label = `${name}${realSub !== 'default' ? ' · ' + realSub : ''}`;

    const line = Number(targetLine) || 0;
    const raw = line ? MW.getLine(line) : '';
    const p = raw ? MW.parseLine(raw) : null;
    if (p && p.type === 'dialog') {
      const next = MW.ScriptCard.replaceSpeakerInRaw(raw, { name, subtype: realSub });
      if (next == null || next === raw) {
        MW.toast && MW.toast(`已是「${label}」立绘`, 'ok', 1400);
        return false;
      }
      await MW.replaceLine(line, next, `拖入替换立绘为「${label}」`);
      MW.toast && MW.toast(`第 ${line} 行立绘已替换为「${label}」`, 'ok', 1800);
      return true;
    }
    // 非台词卡片（如刚「加台词」前的指令行，或空白行）：在目标行处插入一条新台词
    const nextText = `[${name}${realSub !== 'default' ? '.' + realSub : ''}]:${o.defaultText || '新台词'}`;
    if (line > 0 && o.insertAtRow) {
      await MW.insertLine(line - 1, nextText, `拖入插入台词「${label}」`);
    } else {
      await MW.insertLine(line, nextText, `拖入插入台词「${label}」`);
    }
    MW.toast && MW.toast(`已插入「${label}」台词`, 'ok', 1800);
    return true;
  }

  function attach(root) {
    if (!root || root.dataset.mwCastDropBound === '1') return;
    root.dataset.mwCastDropBound = '1';
    let overEl = null;

    root.addEventListener('dragover', (e) => {
      if (!isCastDrag(e)) return;
      e.preventDefault();
      try { if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy'; } catch (_) {}
      const card = isDialogCard(e.target);
      if (overEl && overEl !== (card && card.el)) {
        overEl.classList.remove('mw-cast-drop-over');
        overEl = null;
      }
      if (card) {
        card.el.classList.add('mw-cast-drop-over');
        overEl = card.el;
      } else if (isNonDialogRow(e.target)) {
        const row = e.target.closest('#avgBlocks .avg-blk[data-line], #scriptList .srow[data-line]');
        row.classList.add('mw-cast-drop-insert');
      }
    });

    root.addEventListener('dragleave', (e) => {
      if (!root.contains(e.relatedTarget)) {
        clearMarks(root);
        overEl = null;
      }
    });

    root.addEventListener('drop', (e) => {
      const pick = readPick(e);
      if (!pick || pick.kind !== 'cast') return;
      e.preventDefault();
      e.stopPropagation();
      clearMarks(root);
      overEl = null;
      const card = isDialogCard(e.target);
      const rowEl = !card && e.target.closest('#avgBlocks .avg-blk[data-line], #scriptList .srow[data-line]');
      if (card) {
        if (MW.selectLine) MW.selectLine(card.line, { seek: false });
        applyCastDrop(card.line, pick);
      } else if (rowEl) {
        const ln = Number(rowEl.dataset.line);
        if (MW.selectLine) MW.selectLine(ln, { seek: false });
        applyCastDrop(ln, pick, { insertAtRow: true });
      }
    });
  }

  function init() {
    initGear();
    document.addEventListener('click', (e) => {
      const g = e.target.closest && e.target.closest('[data-avg-gear]');
      if (!g) return;
      e.preventDefault(); e.stopPropagation();
      openGearMenu(g);
    });
    attach(document.getElementById('scriptList'));
    attach(document.getElementById('avgBlocks'));
    MW.on('avatar-pref-change', () => { refreshSettingsUI(); });
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init, { once: true });
  else setTimeout(init, 0);

  MW.ScriptCardDrop = { init, openGearMenu, refreshSettingsUI, applyCastDrop, attach };
  MW.Features.Editor.scriptCardAvatarDrop = MW.ScriptCardDrop;
})();
