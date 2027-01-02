/* Layer: shared
 * Responsibility: Framework-free tiny pure helpers shared by domain/feature/infra modules.
 * Depends on: window.MW namespace only (creates it when absent).
 * Exposes: MW.Shared = { clamp, roundTo, finiteNumber, esc, fmtSize, normPath, bytesToB64, b64ToBytes, readJSON, writeJSON, fnv1a, copyText }.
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
  const fmtSize = (n) => {
    const v = Number(n);
    if (!Number.isFinite(v) || v <= 0) return '';
    if (v >= 1024 * 1024 * 1024) return (v / 1024 / 1024 / 1024).toFixed(2) + ' GB';
    if (v >= 1024 * 1024) return (v / 1024 / 1024).toFixed(1) + ' MB';
    return Math.max(1, Math.round(v / 1024)) + ' KB';
  };
  const normPath = (s, lower = false) => {
    const out = String(s == null ? '' : s).trim().replace(/\\/g, '/');
    return lower ? out.toLowerCase() : out;
  };
  const bytesToB64 = (bytes) => {
    let s = '';
    for (let j = 0; j < bytes.length; j += 8192) {
      s += String.fromCharCode(...bytes.subarray(j, j + 8192));
    }
    return btoa(s);
  };
  const b64ToBytes = (b64) => {
    const s = atob(b64);
    const out = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
    return out;
  };
  const readJSON = (key, fallback = null) => {
    try {
      const raw = localStorage.getItem(key);
      return raw ? JSON.parse(raw) : fallback;
    } catch {
      return fallback;
    }
  };
  const writeJSON = (key, value) => {
    try {
      localStorage.setItem(key, JSON.stringify(value));
      return true;
    } catch {
      return false;
    }
  };
  const fnv1a = (text, codePoints = false) => {
    const s = String(text == null ? '' : text);
    let hash = 2166136261;
    if (codePoints) {
      for (const ch of s) hash = Math.imul(hash ^ ch.codePointAt(0), 16777619);
    } else {
      for (let i = 0; i < s.length; i++) hash = Math.imul(hash ^ s.charCodeAt(i), 16777619);
    }
    return hash >>> 0;
  };
  const copyText = (text) => {
    const str = String(text == null ? '' : text);
    const fallback = () => {
      try {
        const ta = document.createElement('textarea');
        ta.value = str;
        ta.style.position = 'fixed';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.select();
        const ok = !!document.execCommand?.('copy');
        ta.remove();
        return ok;
      } catch {
        return false;
      }
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      return navigator.clipboard.writeText(str).then(() => true, fallback);
    }
    return Promise.resolve(fallback());
  };

  MW.Shared = Object.assign(MW.Shared || {}, {
    clamp, roundTo, finiteNumber, esc, fmtSize, normPath, bytesToB64, b64ToBytes, readJSON, writeJSON, fnv1a, copyText,
  });
})();
