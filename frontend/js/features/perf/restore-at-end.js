/* Layer: feature (perf)
 * Responsibility: 「结尾还原」：薄壳委托 Rust 内核 `perf.restore*` op（`crates/kernel/src/features/perf/restore.rs`）。
 *                 保留原公开工厂签名，不碰 DOM 和工程状态。
 * Depends on: MW.Rules（WASM/原生同源规则内核）；注入的效果目录查询 find(id)。
 * Exposes: MW.Features.Perf.createRestore({ find }) -> { supports, plan, inlineTime, timeOf, idOf }
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Perf = MW.Features.Perf || {};

  const rule = (op, args) => MW.Rules.call(op, args);
  const inlineTime = (text) => rule('perf.restoreInlineTime', { text: String(text || '') });
  const idOf = (text) => rule('perf.restoreIdOf', { text: String(text || '') });

  function createRestore({ find } = {}) {
    const lookup = (id) => (typeof find === 'function' ? find(id) : null);

    function supports(id) {
      const def = lookup(id);
      return def ? rule('perf.restoreSupports', { id: String(id || ''), def }) : null;
    }

    function timeOf(info, text, before) {
      return rule('perf.restoreTimeOf', { info: info || null, text: String(text || ''), before: String(before || '') });
    }

    function plan(info, text, before, prev) {
      const id = (info && info.id) || idOf(text);
      const def = lookup(id);
      if (!def) return null;
      return rule('perf.restorePlan', {
        def,
        info: info || null,
        text: String(text || ''),
        before: String(before || ''),
        prev: prev || null,
      });
    }

    return { supports, plan, inlineTime, timeOf, idOf };
  }

  MW.Features.Perf.createRestore = createRestore;
})();
