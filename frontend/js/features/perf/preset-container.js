/* Layer: feature (perf)
 * Responsibility: 把任意单效果/内置预设无损包装为 `<compose>` v2 参数化容器（薄壳委托 Rust `perf.presetContainer`）。
 * Depends on: MW.Rules（WASM/原生同源规则内核）。
 * Exposes: MW.Features.Perf.buildPresetContainer({ id, name, def, params, fps, bgSrc, charSrc }) -> composeDoc
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Perf = MW.Features.Perf || {};

  function buildPresetContainer({ id, name, def, params, fps, bgSrc, charSrc } = {}) {
    return MW.Rules.call('perf.presetContainer', {
      id: id == null ? '' : String(id),
      name: name == null ? '' : String(name),
      def: def || null,
      params: params || {},
      fps: fps == null ? 30 : fps,
      bgSrc: bgSrc || '',
      charSrc: charSrc || '',
    });
  }

  MW.Features.Perf.buildPresetContainer = buildPresetContainer;
})();
