/* Layer: shared
 * Responsibility: Shared small helpers for Spine and Live2D importer/editor studio modals.
 * Depends on: none (pure DOM / string helpers).
 * Exposes: MW.Shared.RigStudio = { cleanName, isValidRigName, bindDropZone, previewLoop, bindPlayerControls, uploadRigBatch }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});

  const cleanName = (s) => String(s || '').replace(/[^\p{L}\p{N}_]+/gu, '_').replace(/^_+|_+$/g, '').slice(0, 52);
  const isValidRigName = (title) => /^[\p{L}_][\p{L}\p{N}_]{0,47}$/u.test(String(title || '').trim());

  function bindDropZone(sourceEl, onFiles, activeClass = 'sp-over') {
    if (!sourceEl || typeof onFiles !== 'function') return;
    const stop = (e) => { e.preventDefault(); e.stopPropagation(); };
    sourceEl.addEventListener('dragover', (e) => { stop(e); sourceEl.classList.add(activeClass); });
    sourceEl.addEventListener('dragleave', (e) => { stop(e); sourceEl.classList.remove(activeClass); });
    sourceEl.addEventListener('drop', (e) => {
      stop(e);
      sourceEl.classList.remove(activeClass);
      const files = [...(e.dataTransfer?.files || [])];
      if (files.length) onFiles(files);
    });
  }

  function bindPlayerControls({ el, canvas, choose, cancelLoop, status, getState, setPlaying, onSeek, onPickReset }) {
    el('pick').onclick = () => el('folder').click();
    el('pick-files').onclick = () => el('files').click();
    el('reselect').onclick = () => {
      el('editor').hidden = true;
      el('source').hidden = false;
      el('save').disabled = true;
      cancelLoop();
      el('source-choice').hidden = true;
      status(onPickReset || '请选择同一套文件');
    };
    for (const id of ['files', 'folder']) {
      el(id).onchange = (e) => {
        const fs = [...e.target.files];
        e.target.value = '';
        if (fs.length) choose(fs);
      };
    }
    bindDropZone(el('source'), choose, 'sp-over');
    el('zoom').onclick = () => {
      const flag = canvas.classList.toggle('sp-zoom');
      el('zoom').setAttribute('aria-pressed', String(flag));
      el('zoom').textContent = flag ? '看全身' : '看表情';
    };
    el('play').onclick = () => {
      const next = !getState().playing;
      setPlaying(next);
      el('play').textContent = next ? '暂停' : '播放';
    };
    el('seek').oninput = () => {
      setPlaying(false);
      el('play').textContent = '播放';
      onSeek(Math.min(0.99999, +el('seek').value / 1000));
    };
  }

  async function uploadRigBatch({ items, doc, isClosed, status, prefix, model, packItem, diffOf, baseName }) {
    const rows = [];
    for (const [i, item] of items.entries()) {
      status(`正在保存 ${i + 1} / ${items.length}`);
      const { index, blob, diff } = await packItem(item, i);
      const filename = `${prefix}_${model.id}_${index}_${crypto.randomUUID().slice(0, 8)}.png`;
      if (isClosed() || doc !== MW.S.doc) throw Error('已切换工程');
      const res = await fetch('/api/media/upload?name=' + encodeURIComponent(filename), { method: 'POST', headers: { 'X-MW-Video': '1' }, body: blob });
      const body = await res.json();
      if (!res.ok || !body.path) throw Error(body.error?.message || '保存失败');
      const label = diff != null ? diff : diffOf(item);
      rows.push({ name: items.length > 1 ? baseName + '_' + label : baseName, diff: label, path: body.path, view: model.view });
    }
    return rows;
  }

  function previewLoop(api, canvas, path) {
    const started = performance.now();
    let last = 0;
    function draw(now) {
      if (!canvas.isConnected) return;
      if (now - last > 33 && canvas.offsetWidth && MW.S.mode === 'normal' && !document.querySelector('.modal-root.open .sp-window') && !document.hidden) {
        const rec = api.entry(path);
        if (rec.loadError) return;
        if (!rec.model) { requestAnimationFrame(draw); return; }
        let img;
        try { img = api.paint(rec.model, rec.options, (now - started) / 1000); } catch (e) { MW.toast(e.message, 'warn'); return; }
        if (canvas.width !== img.width || canvas.height !== img.height) { canvas.width = img.width; canvas.height = img.height; }
        const ctx = canvas.getContext('2d');
        ctx.clearRect(0, 0, img.width, img.height);
        ctx.drawImage(img, 0, 0);
        last = now;
      }
      requestAnimationFrame(draw);
    }
    requestAnimationFrame(draw);
  }

  MW.Shared = MW.Shared || {};
  MW.Shared.RigStudio = { cleanName, isValidRigName, bindDropZone, previewLoop, bindPlayerControls, uploadRigBatch };
})();
