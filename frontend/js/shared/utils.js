/* Layer: shared
 * Responsibility: Framework-free tiny pure helpers shared by domain/feature/infra modules.
 * Depends on: window.MW namespace only (creates it when absent).
 * Exposes: MW.Shared = { clamp, roundTo, finiteNumber, esc }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});

  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const roundTo = (n, digits = 3) => {
    const p = Math.pow(10, digits);
    return Math.round(n * p) / p;
  };
  const finiteNumber = (v, fallback = 0) => {
    const n = Number(v);
    return Number.isFinite(n) ? n : fallback;
  };
  const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  MW.Shared = Object.assign(MW.Shared || {}, { clamp, roundTo, finiteNumber, esc });
})();
