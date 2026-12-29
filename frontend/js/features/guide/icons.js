/* 引导模式图标库：统一 24×24 SVG，全部使用 currentColor（镂空采用 fill-rule="evenodd" 真实透明孔洞），自动适配浅/深主题与皮肤。 */
(function (MW) {
  'use strict';

  const ESC_MAP = {'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'};
  const esc = s => String(s == null ? '' : s).replace(/[&<>"']/g, c => ESC_MAP[c]);

  const ICONS = {
    /* ── 7 大卷图标（Solid 徽标风格，适配 20px 列表与 46px 页头） ── */
    'vol-first':
      '<path fill="currentColor" stroke="none" fill-rule="evenodd" clip-rule="evenodd" d="M12 2.4a6.8 6.8 0 1 0 0 13.6 6.8 6.8 0 0 0 0-13.6ZM12 5.4l.95 2.49 2.66.14-2.07 1.67.69 2.57L12 10.82l-2.23 1.45.69-2.57-2.07-1.67 2.66-.14L12 5.4Z"/>' +
      '<path fill="currentColor" stroke="none" d="M6.6 15.37L5.3 21.5l2.9-1.4 2.9 1.4v-4.15a8.2 8.2 0 0 1-4.5-1.98Z"/>' +
      '<path fill="currentColor" stroke="none" d="M17.4 15.37l1.3 6.13-2.9-1.4-2.9 1.4v-4.15a8.2 8.2 0 0 0 4.5-1.98Z"/>',

    'vol-basic':
      '<path fill="currentColor" stroke="none" fill-rule="evenodd" clip-rule="evenodd" d="M6.1 3H13.4c2.8 0 4.9 1.9 4.9 4.45 0 1.65-.95 3.05-2.35 3.7 1.95.6 3.35 2.3 3.35 4.45C19.3 18.6 16.9 21 13.7 21H6.1A1.6 1.6 0 0 1 4.5 19.4V4.6A1.6 1.6 0 0 1 6.1 3ZM8.4 6.3h4.3a1.8 1.8 0 0 1 0 3.6H8.4V6.3ZM8.4 13.2h4.7a2.1 2.1 0 0 1 0 4.2H8.4v-4.2Z"/>',

    'vol-advanced':
      '<path fill="currentColor" stroke="none" fill-rule="evenodd" clip-rule="evenodd" d="M10.3 3h3.4l7.5 18h-4.3l-1.6-3.8H8.7L7.1 21H2.8L10.3 3ZM12 7.2L9.4 13.8h5.2L12 7.2Z"/>',

    'vol-courses':
      '<path fill="currentColor" stroke="none" fill-rule="evenodd" clip-rule="evenodd" d="M6.3 4h11.4A3.8 3.8 0 0 1 21.5 7.8v8.4a3.8 3.8 0 0 1-3.8 3.8H6.3a3.8 3.8 0 0 1-3.8-3.8V7.8A3.8 3.8 0 0 1 6.3 4ZM9.6 8.35a.8.8 0 0 1 1.22-.68l5.85 3.65a.8.8 0 0 1 0 1.36l-5.85 3.65a.8.8 0 0 1-1.22-.68V8.35Z"/>',

    'vol-detail':
      '<path fill="currentColor" stroke="none" fill-rule="evenodd" clip-rule="evenodd" d="M6.1 3H10.5a9 9 0 0 1 0 18H6.1A1.6 1.6 0 0 1 4.5 19.4V4.6A1.6 1.6 0 0 1 6.1 3ZM8.5 6.8h1.8a5.2 5.2 0 0 1 0 10.4H8.5V6.8Z"/>',

    'vol-qa':
      '<path fill="currentColor" stroke="none" fill-rule="evenodd" clip-rule="evenodd" d="M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19ZM8.4 9.1A3.6 3.6 0 1 1 13.7 12.28Q13 12.55 13 13a1 1 0 0 1-2 0v-.95c0-.85.5-1.25 1.2-1.35A1.6 1.6 0 1 0 10.4 9.1a1 1 0 0 1-2 0ZM12 15.6a1.25 1.25 0 1 0 0 2.5 1.25 1.25 0 0 0 0-2.5Z"/>',

    'vol-intro':
      '<path fill="currentColor" stroke="none" fill-rule="evenodd" clip-rule="evenodd" d="M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19ZM12 5.85a1.45 1.45 0 1 0 0 2.9 1.45 1.45 0 0 0 0-2.9ZM12 10.5a1.25 1.25 0 0 1 1.25 1.25v4.6a1.25 1.25 0 0 1-2.5 0v-4.6A1.25 1.25 0 0 1 12 10.5Z"/>',

    /* ── 7 种模式 / 条目图标（加粗提实，沉稳耐看） ──────────────── */
    'mode-start':
      '<line x1="6" y1="3.5" x2="6" y2="20.5" stroke-width="2.2"/>' +
      '<path d="M6 4.2h12.2l-2.9 4.3 2.9 4.3H6Z" fill="currentColor" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>',

    'mode-normal':
      '<path d="M5.5 4h4.1v16H5.5A2.5 2.5 0 0 1 3 17.5v-11A2.5 2.5 0 0 1 5.5 4Z" fill="currentColor" stroke="none"/>' +
      '<rect x="3" y="4" width="18" height="16" rx="2.5" stroke-width="2"/>' +
      '<line x1="9.6" y1="10.5" x2="21" y2="10.5" stroke-width="2"/>',

    'mode-pro':
      '<rect x="2.8" y="4.5" width="10.2" height="3.6" rx="1.8" fill="currentColor" stroke="none"/>' +
      '<rect x="15.4" y="4.5" width="5.8" height="3.6" rx="1.8" fill="currentColor" stroke="none"/>' +
      '<rect x="7.4" y="10.2" width="13.8" height="3.6" rx="1.8" fill="currentColor" stroke="none"/>' +
      '<rect x="2.8" y="15.9" width="14.2" height="3.6" rx="1.8" fill="currentColor" stroke="none"/>',

    'mode-avg':
      '<path fill="currentColor" stroke="none" fill-rule="evenodd" clip-rule="evenodd" d="M5.5 4h13a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3h-13a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3ZM8 7.5a1.9 1.9 0 1 0 0 3.8 1.9 1.9 0 0 0 0-3.8ZM5 15.6a3 3 0 0 1 6 0 .6.6 0 0 1-.6.6H5.6a.6.6 0 0 1-.6-.6ZM13.75 9h3.9a.95.95 0 0 1 0 1.9h-3.9a.95.95 0 0 1 0-1.9ZM13.75 13.1h2.3a.95.95 0 0 1 0 1.9h-2.3a.95.95 0 0 1 0-1.9Z"/>',

    'mode-stage':
      '<rect x="3" y="4.5" width="18" height="15" rx="2.6" stroke-width="2"/>' +
      '<polygon points="12 7.5 16.5 12 12 16.5 7.5 12" fill="currentColor" stroke="none"/>' +
      '<line x1="3" y1="12" x2="8.2" y2="12" stroke-width="2"/>' +
      '<line x1="15.8" y1="12" x2="21" y2="12" stroke-width="2"/>',

    'mode-battle':
      '<path d="M5 19L18.5 5.5" stroke-width="2.3"/>' +
      '<path d="M19 19L5.5 5.5" stroke-width="2.3"/>' +
      '<path d="M5.8 13.3l4.7 4.7" stroke-width="2.2"/>' +
      '<path d="M18.2 13.3l-4.7 4.7" stroke-width="2.2"/>',

    'mode-reference':
      '<polyline points="8.2 6.8 3.2 12 8.2 17.2" stroke-width="2.2"/>' +
      '<polyline points="15.8 6.8 20.8 12 15.8 17.2" stroke-width="2.2"/>' +
      '<line x1="13.9" y1="5.2" x2="10.1" y2="18.8" stroke-width="2.1"/>',

    /* ── 6 种提示块图标 ────────────────────────────────────────── */
    'callout-danger':
      '<polygon points="8.3 3 15.7 3 21 8.3 21 15.7 15.7 21 8.3 21 3 15.7 3 8.3" fill="currentColor" fill-opacity="0.14"/>' +
      '<line x1="12" y1="8" x2="12" y2="12.8"/>' +
      '<circle cx="12" cy="16.2" r="0.9" fill="currentColor" stroke="none"/>',

    'callout-warn':
      '<path d="M10.45 4.2a1.8 1.8 0 0 1 3.1 0l7.15 12.6A1.8 1.8 0 0 1 19.15 19.5H4.85A1.8 1.8 0 0 1 3.3 16.8Z" fill="currentColor" fill-opacity="0.14"/>' +
      '<line x1="12" y1="9.2" x2="12" y2="13.2"/>' +
      '<circle cx="12" cy="16.3" r="0.9" fill="currentColor" stroke="none"/>',

    'callout-tip':
      '<path d="M9.2 14.8c-.1-.9-.45-1.6-1.15-2.3a5.5 5.5 0 1 1 7.9 0c-.7.7-1.05 1.4-1.15 2.3Z" fill="currentColor" fill-opacity="0.14"/>' +
      '<line x1="9.5" y1="17.6" x2="14.5" y2="17.6"/>' +
      '<line x1="10.5" y1="20.4" x2="13.5" y2="20.4"/>',

    'callout-important':
      '<path d="M12 3c.5 5 4 8.5 9 9-5 .5-8.5 4-9 9-.5-5-4-8.5-9-9 5-.5 8.5-4 9-9Z" fill="currentColor" fill-opacity="0.14"/>',

    'callout-example':
      '<circle cx="12" cy="12" r="9"/>' +
      '<polygon points="10.2 8.2 16.2 12 10.2 15.8" fill="currentColor" fill-opacity="0.14"/>',

    'callout-note':
      '<circle cx="12" cy="12" r="9" fill="currentColor" fill-opacity="0.14"/>' +
      '<line x1="12" y1="11.2" x2="12" y2="16.2"/>' +
      '<circle cx="12" cy="8" r="0.9" fill="currentColor" stroke="none"/>',

    /* ── 通用 UI 图标 ──────────────────────────────────────────── */
    'brand':
      '<path d="M4.5 19V5.5A2.5 2.5 0 0 1 7 3h11.5a1.5 1.5 0 0 1 1.5 1.5V16.5H7A2.5 2.5 0 0 0 4.5 19Z" fill="currentColor" fill-opacity="0.14"/>' +
      '<path d="M4.5 19A2.5 2.5 0 0 0 7 21.5h12.5"/>' +
      '<polygon points="10.5 6.8 15.6 9.75 10.5 12.7"/>',

    'search':
      '<circle cx="10.8" cy="10.8" r="6.8"/>' +
      '<line x1="20" y1="20" x2="15.7" y2="15.7"/>',

    'tree':
      '<path d="M5.5 4H9v16H5.5A2.5 2.5 0 0 1 3 17.5v-11A2.5 2.5 0 0 1 5.5 4Z" fill="currentColor" fill-opacity="0.14" stroke="none"/>' +
      '<rect x="3" y="4" width="18" height="16" rx="2.5"/>' +
      '<line x1="9" y1="4" x2="9" y2="20"/>',

    'toc':
      '<line x1="4" y1="6.5" x2="20" y2="6.5"/>' +
      '<line x1="8.5" y1="12" x2="20" y2="12"/>' +
      '<line x1="8.5" y1="17.5" x2="17" y2="17.5"/>',

    'collapse-left':
      '<polyline points="11.5 7 6.5 12 11.5 17"/>' +
      '<polyline points="17.5 7 12.5 12 17.5 17"/>',

    'collapse-right':
      '<polyline points="6.5 7 11.5 12 6.5 17"/>' +
      '<polyline points="12.5 7 17.5 12 12.5 17"/>',

    'back':
      '<line x1="19" y1="12" x2="5" y2="12"/>' +
      '<polyline points="11 6 5 12 11 18"/>',

    'forward':
      '<line x1="5" y1="12" x2="19" y2="12"/>' +
      '<polyline points="13 6 19 12 13 18"/>',

    'exit':
      '<path d="M9.5 4H6a2.5 2.5 0 0 0-2.5 2.5v11A2.5 2.5 0 0 0 6 20h3.5"/>' +
      '<polyline points="15.5 7.5 20 12 15.5 16.5"/>' +
      '<line x1="9" y1="12" x2="20" y2="12"/>',

    'practice':
      '<path d="M16.2 4.3a2.1 2.1 0 0 1 3 3L8.8 17.7 4 19l1.3-4.8L16.2 4.3Z" fill="currentColor" fill-opacity="0.14"/>' +
      '<line x1="14.2" y1="6.3" x2="17.2" y2="9.3"/>',

    'anim':
      '<rect x="3" y="4.5" width="18" height="15" rx="3" fill="currentColor" fill-opacity="0.14"/>' +
      '<polygon points="10.2 8.7 15.6 12 10.2 15.3"/>',

    'zoom':
      '<path d="M4 9V6a2 2 0 0 1 2-2h3"/>' +
      '<path d="M15 4h3a2 2 0 0 1 2 2v3"/>' +
      '<path d="M20 15v3a2 2 0 0 1-2 2h-3"/>' +
      '<path d="M9 20H6a2 2 0 0 1-2-2v-3"/>',

    'copy':
      '<rect x="9" y="9" width="11" height="11" rx="2" fill="currentColor" fill-opacity="0.14"/>' +
      '<path d="M5.5 15H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v.5"/>',

    'check':
      '<polyline points="4.5 12.5 9.5 17.5 19.5 6.5"/>',

    'close':
      '<line x1="6" y1="6" x2="18" y2="18"/>' +
      '<line x1="18" y1="6" x2="6" y2="18"/>',

    'cmd':
      '<path d="M15 6a3 3 0 1 1 3 3H6a3 3 0 1 1 3-3v12a3 3 0 1 1-3-3h12a3 3 0 1 1-3 3Z"/>',

    'term':
      '<path fill="currentColor" stroke="none" fill-rule="evenodd" clip-rule="evenodd" d="M12.2 3H5.2A2.2 2.2 0 0 0 3 5.2v7a2.2 2.2 0 0 0 .64 1.56l6.8 6.8a2.2 2.2 0 0 0 3.12 0l7-7a2.2 2.2 0 0 0 0-3.12l-6.8-6.8A2.2 2.2 0 0 0 12.2 3ZM8.1 6.35a1.75 1.75 0 1 0 0 3.5 1.75 1.75 0 0 0 0-3.5Z"/>',

    'link':
      '<path d="M10 13.5a4 4 0 0 0 5.66 0l3.18-3.18a4 4 0 0 0-5.66-5.66l-1.41 1.41"/>' +
      '<path d="M14 10.5a4 4 0 0 0-5.66 0l-3.18 3.18a4 4 0 0 0 5.66 5.66l1.41-1.41"/>',

    'link-up-right':
      '<polyline points="8 6 18 6 18 16" stroke-width="2.6"/>' +
      '<line x1="6" y1="18" x2="17.5" y2="6.5" stroke-width="2.6"/>',

    'doc':
      '<path d="M14 3.5H7a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8.5L14 3.5Z" fill="currentColor" fill-opacity="0.14"/>' +
      '<polyline points="14 3.5 14 8.5 19 8.5"/>' +
      '<line x1="8.8" y1="12.5" x2="15.2" y2="12.5"/>' +
      '<line x1="8.8" y1="16" x2="13.2" y2="16"/>',

    'chevron-right':
      '<polyline points="9.5 6.5 15 12 9.5 17.5"/>',

    'chevron-down':
      '<polyline points="6.5 9.5 12 15 17.5 9.5"/>'
  };

  const has = name => typeof name === 'string' && Object.prototype.hasOwnProperty.call(ICONS, name);

  const names = Object.freeze(Object.keys(ICONS));

  function svg(name, size, cls) {
    const body = has(name) ? ICONS[name] : ICONS.doc;
    const n = Number(size);
    const s = Number.isFinite(n) && n > 0 ? n : 16;
    const extra = cls ? ' ' + esc(String(cls).trim()) : '';
    return `<svg class="mg-svg${extra}" width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
  }

  MW.Features = MW.Features || {};
  MW.Features.GuideIcons = { svg, has, names };
})(window.MW);
