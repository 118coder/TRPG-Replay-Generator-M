/* Layer: feature (echo-normal)
 * Responsibility: Character table (TSV) row lookup/edit/add/delete operations; state access and rows callback are injected.
 *   纯 split 的查表函数（charTableLines/charTableHead/charRowIndex/ensureCharHead）留在本地；
 *   写操作全部下沉为 Rust 规则 op（chars.patchCell/addRow/deleteRows/addColumn/deleteColumn），这里只负责副作用（mark/compile/emit/portraits 清理）。
 * Depends on: injected { MW, S, charsRows } from echo-normal controller; MW.Rules (WASM 规则内核).
 * Exposes: MW.Features.EchoNormal.createCharOps(ctx) -> { charTableLines, charTableHead, commitChars, charRowIndex, ensureCharHead, setCharCell, addChar, addDiff, deleteCharOrDiff, addCustomColumn, deleteCustomColumn }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createCharOps(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const S = ctx.S || {};
    const charsRows = () => (typeof ctx.charsRows === 'function' ? ctx.charsRows() : []);
    const call = (op, args) => MW.Rules.call(op, args);

    function commitChars(lines) {
      if (!MW.S.doc) return;
      MW.S.doc.chars = Array.isArray(lines) ? lines.join('\n') : String(lines);
      MW.S.ui.dirty = true;
      if (MW.compileNow) MW.compileNow();
      if (MW.emit) MW.emit('doc');
    }

    /* ===== CharTable 查表（纯 split，不是规则） ===== */
    function charTableLines() {
      return String((MW.S.doc && MW.S.doc.chars) || '').replace(/\r/g, '').split('\n').filter((l) => l.length);
    }
    function charTableHead() {
      const l = charTableLines();
      return l.length ? l[0].split('\t').map((h) => h.trim()) : ['Name', 'Subtype', 'Animation', 'Bubble', 'Voice', 'SpeechRate', 'PitchRate'];
    }
    function charRowIndex(name, subtype) {
      const lines = charTableLines();
      if (!lines.length) return -1;
      const head = lines[0].split('\t').map((h) => h.trim());
      const ni = Math.max(0, head.indexOf('Name'));
      const si = Math.max(0, head.indexOf('Subtype'));
      return lines.findIndex((l, i) => {
        if (i === 0) return false;
        const c = l.split('\t');
        return (c[ni] || '') === name && (c[si] || 'default') === (subtype || 'default');
      });
    }
    function ensureCharHead(lines) {
      const std = ['Name', 'Subtype', 'Animation', 'Bubble', 'Voice', 'SpeechRate', 'PitchRate'];
      if (!lines.length) lines.push(std.join('\t'));
      const head = lines[0].split('\t').map((h) => h.trim());
      const defOf = (k) => (['Animation', 'Bubble', 'Voice'].includes(k) ? 'NA' : (['SpeechRate', 'PitchRate'].includes(k) ? '0' : 'init'));
      std.forEach((k) => {
        if (head.indexOf(k) >= 0) return;
        head.push(k);
        for (let i = 1; i < lines.length; i++) {
          const c = lines[i].split('\t');
          while (c.length < head.length - 1) c.push('');
          c.push(defOf(k));
          lines[i] = c.join('\t');
        }
      });
      lines[0] = head.join('\t');
      return head;
    }

    /* ===== CharTable 写回（官方 CharTable.new_subtype / delete / rename）：TSV 文本运算在 Rust chars.* op ===== */
    function setCharCell(name, subtype, key, value) {
      const lines = charTableLines();
      if (!lines.length) return false;
      ensureCharHead(lines);
      const r = call('chars.patchCell', { text: lines.join('\n'), name, subtype: subtype == null ? null : subtype, key, value: value == null ? null : value });
      if (!r.ok) return false;
      if (MW.mark) MW.mark('修改角色表');
      commitChars(r.text);
      return true;
    }
    function addChar(name) {
      const lines = charTableLines();
      ensureCharHead(lines);
      const exists = charsRows().some((r) => r.Name === name);
      if (exists) return name;
      const r = call('chars.addRow', { text: lines.join('\n'), name, subtype: 'default' });
      if (MW.mark) MW.mark('新增角色');
      commitChars(r.text);
      return name;
    }
    function addDiff(name, subtype) {
      const lines = charTableLines();
      ensureCharHead(lines);
      let sub = subtype || '新建差分';
      while (charsRows().some((r) => r.Name === name && r.Subtype === sub)) sub += '_new';
      const r = call('chars.addRow', { text: lines.join('\n'), name, subtype: sub });
      if (MW.mark) MW.mark('新增差分');
      commitChars(r.text);
      return sub;
    }
    function deleteCharOrDiff(name, subtype, wholeChar) {
      const r = call('chars.deleteRows', { text: charTableLines().join('\n'), name, subtype: subtype == null ? null : subtype, whole: !!wholeChar });
      if (!r.ok) return false;
      if (MW.mark) MW.mark('删除角色');
      commitChars(r.text);
      const p = MW.S.doc.portraits || {};
      if (wholeChar) delete p[name];
      else if (p[name]) delete p[name][subtype || 'default'];
      return true;
    }
    const STD_COLS = ['Name', 'Subtype', 'Animation', 'Bubble', 'Voice', 'SpeechRate', 'PitchRate'];
    /** 自定义列：与回声工坊角色表一致，新增列所有行填 'init'，删除列整列移除。 */
    function addCustomColumn(colname) {
      const name = String(colname == null ? '' : colname).trim();
      if (!name) return { ok: false, error: '请输入自定义列名' };
      if (/[\t\r\n]/.test(name)) return { ok: false, error: '列名不能包含制表符或换行' };
      const lines = charTableLines();
      const head = ensureCharHead(lines);
      if (STD_COLS.includes(name) || head.includes(name)) return { ok: false, error: '这个列名已经使用过了！' };
      const r = call('chars.addColumn', { text: lines.join('\n'), name });
      if (!r.ok) return r;
      if (MW.mark) MW.mark('新增自定义列');
      commitChars(r.text);
      return { ok: true, column: name };
    }
    function deleteCustomColumn(colname) {
      const name = String(colname == null ? '' : colname).trim();
      if (STD_COLS.includes(name)) return { ok: false, error: '固定列不能删除' };
      const r = call('chars.deleteColumn', { text: charTableLines().join('\n'), name });
      if (!r.ok) return r;
      if (MW.mark) MW.mark('删除自定义列');
      commitChars(r.text);
      return { ok: true, column: name };
    }

    return { charTableLines, charTableHead, commitChars, charRowIndex, ensureCharHead, setCharCell, addChar, addDiff, deleteCharOrDiff, addCustomColumn, deleteCustomColumn };
  }

  MW.Features.EchoNormal.createCharOps = createCharOps;
})();
