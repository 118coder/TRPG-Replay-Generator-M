/* Layer: feature (stage)
 * Responsibility: Pro canvas snapping, alignment, distribution, uniform scaling, object edits, and lock toggles.
 * Depends on: injected ctx from stage-pro.js controller.
 * Exposes: MW.Features.Stage.createStageProEdit(ctx) -> { snapAdjust, screenDeltaToLocal, spriteMediaName, mediaOf, editableSelection, alignSelection, distributeSelection, scaleSelection, applyObjectEdits, toggleLocks, togglePrimaryLock }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStageProEdit(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, H, S, W, clamp, afterSelectionChange, resolveTargets, setLocked } = ctx;

    function snapAdjust({ boxes, threshold = 12, exclude = [] } = {}) {
      const ex = new Set(exclude);
      const vlines = [], hlines = [];
      const push = (arr, pos, label, strong) => arr.push({ pos, label, strong: !!strong });
      // 画布边缘 / 中心 / 安全线
      push(vlines, 0, '画布左边缘', true); push(vlines, W / 2, '画布水平中心', true); push(vlines, W, '画布右边缘', true);
      push(vlines, W * 0.05, '安全线左', false); push(vlines, W * 0.95, '安全线右', false);
      push(hlines, 0, '画布上边缘', true); push(hlines, H / 2, '画布垂直中心', true); push(hlines, H, '画布下边缘', true);
      push(hlines, H * 0.05, '安全线上', false); push(hlines, H * 0.95, '安全线下', false);
      // 其它对象（只取当前帧实际可见的边界）
      for (const o of st.last.analysis.objects) {
        if (ex.has(o.key)) continue;
        const b = o.box; if (!b || b.w <= 0 || b.h <= 0) continue;
        // 整屏透明底气泡的几何框就是整块画布，不能当作吸附参考线（否则任何位置都会被它吸走）。
        if (o.kind === 'bubble' && b.w >= W - 1 && b.h >= H - 1) continue;
        const label = o.name || (o.kind === 'sprite' ? '立绘' : '气泡');
        push(vlines, b.x, '「' + label + '」左边', false);
        push(vlines, b.x + b.w / 2, '「' + label + '」中心', false);
        push(vlines, b.x + b.w, '「' + label + '」右边', false);
        push(hlines, b.y, '「' + label + '」上边', false);
        push(hlines, b.y + b.h / 2, '「' + label + '」中心', false);
        push(hlines, b.y + b.h, '「' + label + '」下边', false);
      }
      if (!boxes || !boxes.length) return { dx: 0, dy: 0, guides: { x: [], y: [] } };
      const bestAxis = (anchors, lines) => {
        let best = null;
        for (const a of anchors) {
          for (const ln of lines) {
            const d = ln.pos - a.pos;
            if (Math.abs(d) > threshold) continue;
            const score = Math.abs(d) - (ln.strong ? 0.4 : 0);
            if (!best || score < best.score) best = { delta: d, line: ln, anchor: a.label, score };
          }
        }
        return best;
      };
      let bestX = null, bestY = null;
      for (const b of boxes) {
        const ax = [
          { pos: b.x, label: '左边' }, { pos: b.x + b.w / 2, label: '中心' }, { pos: b.x + b.w, label: '右边' },
        ];
        const ay = [
          { pos: b.y, label: '上边' }, { pos: b.y + b.h / 2, label: '中心' }, { pos: b.y + b.h, label: '下边' },
        ];
        const bx = bestAxis(ax, vlines), by = bestAxis(ay, hlines);
        if (bx && (!bestX || bx.score < bestX.score)) bestX = bx;
        if (by && (!bestY || by.score < bestY.score)) bestY = by;
      }
      const out = { dx: 0, dy: 0, guides: { x: [], y: [] } };
      if (bestX) { out.dx = bestX.delta; out.guides.x.push({ pos: bestX.line.pos, label: bestX.line.label + ' · 吸附' + bestX.anchor }); }
      if (bestY) { out.dy = bestY.delta; out.guides.y.push({ pos: bestY.line.pos, label: bestY.line.label + ' · 吸附' + bestY.anchor }); }
      return out;
    }

    /* ---------------- 编辑动作：对齐 / 等距 / 整体缩放 / 锁定 ---------------- */
    function screenDeltaToLocal(obj, dx, dy) {
      if (obj.kind === 'bubble') return { x: dx, y: dy };
      const world = st.last.frame && st.last.frame.world;
      if (!world) return { x: dx, y: dy };
      try {
        const inv = world.inverse();
        return { x: inv.a * dx + inv.c * dy, y: inv.b * dx + inv.d * dy };
      } catch (_) { return { x: dx, y: dy }; }
    }
    function spriteMediaName(src) {
      const name = src.name || '';
      try {
        const info = MW.charInfo ? MW.charInfo(name, src.expression) : null;
        if (info && info.animation && info.animation !== 'NA') return info.animation;
      } catch (_) {}
      if (S.summary?.mediaByType?.Animation?.includes(name)) return name;
      return '';
    }
    function mediaOf(obj) {
      if (obj.kind === 'bubble') return obj.source && obj.source.media ? obj.source.media : '';
      return spriteMediaName(obj.source);
    }
    function editableSelection() {
      const objs = resolveTargets(st.last.frame, st.sel).filter((o) => !o.locked);
      if (!objs.length && st.sel.length) MW.toast('所选对象已锁定，请先在坐标卡片里解锁', 'warn');
      return objs;
    }
    async function alignSelection(mode) {
      if (!st.last.frame) return;
      const objs = editableSelection(); if (objs.length < 2) { if (objs.length === 1) MW.toast('对齐至少需要选中两个对象', 'warn'); return; }
      const minX = Math.min(...objs.map((o) => o.box.x)), maxX = Math.max(...objs.map((o) => o.box.x + o.box.w));
      const minY = Math.min(...objs.map((o) => o.box.y)), maxY = Math.max(...objs.map((o) => o.box.y + o.box.h));
      const cx = (minX + maxX) / 2, cy = (minY + maxY) / 2;
      const edits = objs.map((o) => {
        let dx = 0, dy = 0;
        if (mode === 'left') dx = minX - o.box.x;
        else if (mode === 'right') dx = maxX - (o.box.x + o.box.w);
        else if (mode === 'hcenter') dx = cx - (o.box.x + o.box.w / 2);
        else if (mode === 'top') dy = minY - o.box.y;
        else if (mode === 'bottom') dy = maxY - (o.box.y + o.box.h);
        else if (mode === 'vcenter') dy = cy - (o.box.y + o.box.h / 2);
        const d = screenDeltaToLocal(o, dx, dy);
        return { kind: o.kind, media: mediaOf(o), x: o.original.x + d.x, y: o.original.y + d.y };
      });
      const names = { left: '左对齐', right: '右对齐', hcenter: '水平居中', top: '顶对齐', bottom: '底对齐', vcenter: '垂直居中' };
      const ok = await applyObjectEdits(edits, names[mode] || '对齐对象');
      if (ok) MW.toast(`已${names[mode] || '对齐'} ${objs.length} 个对象`);
    }
    async function distributeSelection(axis) {
      if (!st.last.frame) return;
      const objs = editableSelection(); if (objs.length < 3) { if (objs.length) MW.toast('等距排列至少需要选中三个对象', 'warn'); return; }
      const key = axis === 'v' ? 'y' : 'x', size = axis === 'v' ? 'h' : 'w';
      const sorted = [...objs].sort((a, b) => (a.box[key] + a.box[size] / 2) - (b.box[key] + b.box[size] / 2));
      const first = sorted[0], lastOne = sorted[sorted.length - 1];
      const c0 = first.box[key] + first.box[size] / 2, c1 = lastOne.box[key] + lastOne.box[size] / 2;
      const edits = sorted.map((o, i) => {
        if (i === 0 || i === sorted.length - 1) return null;
        const want = c0 + (c1 - c0) * i / (sorted.length - 1);
        const cur = o.box[key] + o.box[size] / 2;
        const d = axis === 'v' ? screenDeltaToLocal(o, 0, want - cur) : screenDeltaToLocal(o, want - cur, 0);
        return { kind: o.kind, media: mediaOf(o), x: o.original.x + d.x, y: o.original.y + d.y };
      }).filter(Boolean);
      const ok = await applyObjectEdits(edits, axis === 'v' ? '纵向等距排列' : '横向等距排列');
      if (ok) MW.toast(`${axis === 'v' ? '纵向' : '横向'}等距排列已应用`);
    }
    async function scaleSelection(factor) {
      if (!st.last.frame) return;
      const objs = editableSelection(); if (!objs.length) return;
      const minX = Math.min(...objs.map((o) => o.box.x)), maxX = Math.max(...objs.map((o) => o.box.x + o.box.w));
      const minY = Math.min(...objs.map((o) => o.box.y)), maxY = Math.max(...objs.map((o) => o.box.y + o.box.h));
      const cx = (minX + maxX) / 2, cy = (minY + maxY) / 2;
      const world = st.last.frame.world;
      const edits = [];
      for (const o of objs) {
        const bcx = o.box.x + o.box.w / 2, bcy = o.box.y + o.box.h / 2;
        const tcx = cx + (bcx - cx) * factor, tcy = cy + (bcy - cy) * factor;
        if (o.kind === 'sprite') {
          const newScale = clamp(o.original.scale * factor, 0.05, 10);
          const k = newScale / (o.original.scale || 1);
          // 世界坐标中的新中心 -> 反推锚点，使缩放围绕组合中心进行
          let tx = tcx, ty = tcy;
          if (world) { try { const inv = world.inverse(); const p = inv.transformPoint({ x: tcx, y: tcy }); tx = p.x; ty = p.y; } catch (_) {} }
          const bcxW = o.item.box ? o.item.box.x + o.item.box.w / 2 : o.original.x;
          const bcyW = o.item.box ? o.item.box.y + o.item.box.h / 2 : o.original.y;
          const nx = tx - (bcxW - o.original.x) * k;
          const ny = ty - (bcyW - o.original.y) * k;
          edits.push({ kind: 'sprite', media: mediaOf(o), x: nx, y: ny, scale: newScale });
        } else {
          const d = screenDeltaToLocal(o, tcx - bcx, tcy - bcy);
          edits.push({ kind: 'bubble', media: mediaOf(o), x: o.original.x + d.x, y: o.original.y + d.y });
        }
      }
      const ok = await applyObjectEdits(edits, factor >= 1 ? '整体放大' : '整体缩小');
      if (ok) MW.toast(`已按 ${Math.round(factor * 100)}% 变换 ${objs.length} 个对象（气泡只移动位置，立绘同步缩放）`);
    }
    async function applyObjectEdits(edits, label) {
      if (MW.Stage && MW.Stage.applyEdits) return MW.Stage.applyEdits(edits, label);
      return false;
    }
    function toggleLocks() {
      if (!st.sel.length) return;
      const objs = resolveTargets(st.last.frame, st.sel);
      if (!objs.length) return;
      const lockNow = objs.some((o) => !o.locked); // 有未锁定的就全部锁定，否则全部解锁
      for (const o of objs) setLocked(o.kind, o.source, lockNow);
      MW.toast(lockNow ? `已锁定 ${objs.length} 个图层，防止误拖` : `已解锁 ${objs.length} 个图层`, 'ok', 1600);
      afterSelectionChange();
    }
    function togglePrimaryLock() {
      if (!st.sel.length) return;
      const objs = resolveTargets(st.last.frame, st.sel);
      if (!objs.length) return;
      const allLocked = objs.every((o) => o.locked);
      for (const o of objs) setLocked(o.kind, o.source, !allLocked);
      MW.toast(!allLocked ? `已锁定 ${objs.length} 个图层` : `已解锁 ${objs.length} 个图层`, 'ok', 1600);
      afterSelectionChange();
    }


    return { snapAdjust, screenDeltaToLocal, spriteMediaName, mediaOf, editableSelection, alignSelection, distributeSelection, scaleSelection, applyObjectEdits, toggleLocks, togglePrimaryLock };
  }

  MW.Features.Stage.createStageProEdit = createStageProEdit;
})();
