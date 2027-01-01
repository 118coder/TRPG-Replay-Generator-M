/* Layer: feature (echo-normal)
 * Responsibility: Script-file (episode) page logic: activate script tabs, create new episode draft, episode context menu, reorder/delete episode and switch/open episode.
 * Depends on: injected { MW, S, render, openTab, syncMedia, currentEp } from echo-normal controller.
 * Exposes: MW.Features.EchoNormal.createEpisodes(ctx) -> { activateScript, newEpisode, openEpisodeMenu, moveEpisode, deleteEpisode, openEpisode }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createEpisodes(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const S = ctx.S || {};
    const render = (...args) => { if (typeof ctx.render === 'function') return ctx.render(...args); };
    const openTab = (...args) => { if (typeof ctx.openTab === 'function') return ctx.openTab(...args); };
    const syncMedia = (...args) => { if (typeof ctx.syncMedia === 'function') return ctx.syncMedia(...args); };
    const currentEp = (...args) => (typeof ctx.currentEp === 'function' ? ctx.currentEp(...args) : '');

  /* ---------- 会话内切集缓存与空闲预取：点过的剧本直接内存秒切，未点的提前后台拉好 ----------
   * 安全边界：只缓存同一工程未落盘变化前的读取结果；保存成功、剧本排序/删除/新增、
   * 换到另一个工程文件或窗口重新获得系统焦点（可能在外部编辑器改过 .emprojects）时清空。
   * 注意：MW 的 'project' 事件在同工程内切集时也会派发，不能据此清缓存。 */
  const epCache = new Map();        // ep -> { value, promise }
  const compiledByEp = new Map();   // ep -> { rgl, media, timeline, summary, diags }（只存真实访问并编译过的结果）
  const epLru = [];
  let epCacheRoot = '';
  let prefetchTimer = null, prefetchToken = 0;
  const EP_CACHE_MAX = 16;
  function epRootKey() {
    const b = MW.S.localBundle, s = MW.S.source;
    if (b && (b.path || b.name)) return 'b:' + (b.path || b.name);
    if (s && s.path) return 'r:' + s.path;
    return '';
  }
  function clearEpisodeCache() {
    // 只清数据缓存与根标记，不动 prefetchToken/定时器
    epCache.clear(); compiledByEp.clear(); epLru.length = 0; epCacheRoot = epRootKey();
  }
  function stopPrefetch() {
    prefetchToken++;
    if (prefetchTimer) { clearTimeout(prefetchTimer); prefetchTimer = null; }
  }
  function captureCurrentCompiled() {
    const cur = currentEp();
    if (!cur || !MW.S.doc || !MW.S.tl || MW.S.ui?.compileBusy) return;
    compiledByEp.set(cur, { rgl: MW.S.doc.rgl || '', media: MW.S.doc.media || '', timeline: MW.S.tl, summary: MW.S.summary, diags: MW.S.diags || { errors: [], warnings: [] } });
  }
  function touchEpLru(ep) {
    const i = epLru.indexOf(ep);
    if (i >= 0) epLru.splice(i, 1);
    epLru.push(ep);
    while (epLru.length > EP_CACHE_MAX) {
      const old = epLru.shift();
      epCache.delete(old);
      compiledByEp.delete(old);
    }
  }
  function handoutEpisode(ep, r) {
    if (!r) return r;
    const copy = structuredClone(r);
    const c = compiledByEp.get(ep);
    if (c && copy.doc && c.rgl === (copy.doc.rgl || '') && c.media === (copy.doc.media || '')) {
      // 深拷贝给新文档使用；缓存里的母本绝不被后续编辑污染（非枚举属性不影响序列化）
      Object.defineProperty(copy, '__precompiled', { value: structuredClone({ timeline: c.timeline, summary: c.summary, diagnostics: c.diags }), enumerable: false, configurable: true });
    }
    return copy;
  }
  function loadEpisodeCached(ep, opts = {}) {
    const root = epRootKey();
    if (root !== epCacheRoot) clearEpisodeCache();
    const hit = epCache.get(ep);
    if (!opts.skipCache && hit?.value) {
      touchEpLru(ep);
      return Promise.resolve(handoutEpisode(ep, hit.value));
    }
    if (!opts.skipCache && hit?.promise) return hit.promise.then(r => handoutEpisode(ep, r));
    const active = MW.S.localBundle;
    const src = MW.S.source;
    const canBundleNow = !!(active?.name && (!active.episodes?.length || active.episodes.includes(ep)));
    // 后台预取必须 readOnly=true：不改服务端当前文档快照、last.local 与工程会话记录；用户点击切换才写会话
    const readOnly = !!opts.readOnly;
    const fetcher = canBundleNow
      ? MW.api.loadEpisode(active, ep, readOnly)
      : MW.api.rgpjOpen(src.path, ep, false, readOnly);
    const entry = { value: null, promise: null };
    entry.promise = fetcher.then(r => {
      entry.value = (r && r.doc) ? r : null;
      entry.promise = null;
      if (entry.value) { epCache.set(ep, entry); touchEpLru(ep); }
      return r;
    }).catch(err => {
      if (epCache.get(ep) === entry) { epCache.delete(ep); const i = epLru.indexOf(ep); if (i >= 0) epLru.splice(i, 1); }
      throw err;
    });
    epCache.set(ep, entry);
    return entry.promise.then(r => handoutEpisode(ep, r));
  }
  function prefetchEpisodes() {
    if (prefetchTimer) clearTimeout(prefetchTimer);
    const token = ++prefetchToken;
    prefetchTimer = setTimeout(function step() {
      if (token !== prefetchToken || MW.S.playing || document.hidden || !MW.S.doc) { prefetchTimer = null; return; }
      const nextEp = (MW.S.episodes || []).find(e => e && !epCache.get(e)?.value && !epCache.get(e)?.promise && e !== currentEp());
      if (!nextEp) { prefetchTimer = null; return; }
      loadEpisodeCached(nextEp, { readOnly: true })
        .catch(() => {})
        .finally(() => {
          if (token !== prefetchToken) return;
          prefetchTimer = setTimeout(step, 120);
        });
    }, 600);
  }
  if (typeof MW.on === 'function') {
    let lastSavedStamp = MW.S.ui?.lastSaved || 0;
    MW.on('save-state', () => {
      const now = MW.S.ui?.lastSaved || 0;
      const prev = lastSavedStamp;
      lastSavedStamp = now;
      // 只有真正写入保存（lastSaved 更新为新的有效时间戳）才清缓存；replaceProject 切集重置 lastSaved=0 不算
      if (now > 0 && now !== prev) { clearEpisodeCache(); prefetchEpisodes(); }
    });
    MW.on('project', () => {
      const root = epRootKey();
      if (epCacheRoot && root !== epCacheRoot) {
        stopPrefetch();
        clearEpisodeCache();
      }
      prefetchEpisodes();
    });
  }
  if (typeof window !== 'undefined' && window.addEventListener) {
    window.addEventListener('focus', () => { if (epCache.size) { clearEpisodeCache(); prefetchEpisodes(); } });
  }
  function activateScript(ep){
    const id='script-'+ep;
    if(!S.tabs.some(t=>t.id===id))S.tabs.push({id,kind:'script',ep});
    S.active=id;S.lineSel=MW.S.selection.line;S.sel=S.selDiff=null;
    if(MW.S.mode==='normal' && ep) MW.emit('script-selected',{episode:ep});
  }
  function newEpisode(){
    const owner=MW.S.doc;
    MW.Dialogs.open({title:'新增剧本',sub:'先保存当前集，再在同一个本机工程里添加剧本。不会改写外部原件。',body:'<label>剧集名<input class="input" id="episodeName" maxlength="80" placeholder="例如：第二集 · 归途"></label>',footer:'<button class="btn ghost" data-close="1">取消</button><button class="btn primary" id="episodeCreate">新增剧本</button>',mount(box){
      const input=box.querySelector('#episodeName');input.focus();const create=box.querySelector('#episodeCreate');
      input.onkeydown=e=>{if(!e.isComposing&&e.key==='Enter')create.click();};
      create.onclick=async()=>{
        if(owner!==MW.S.doc)return;
        create.disabled=true;
        try{
          const r=await MW.addEpisode(input.value.trim());
          if(!r)return;
          MW.Dialogs.close();activateScript(r.episode);render();
          MW.Home?.remember({kind:'local',name:r.name,title:r.doc.meta.name,path:r.mediaSource});
          MW.toast('已在当前工程新增「'+r.episode+'」');
        }catch(e){MW.toast(e.message,'err');}finally{create.disabled=false;}
      };
    }});
  }
  /* ---------- 剧本文件切换（修掉 source 被置空的 bug）与顺序/删除 ---------- */
  function openEpisodeMenu(e, ep) {
    if (!MW.showContext) return;
    const eps = MW.S.episodes || [];
    const idx = eps.indexOf(ep);
    const cur = currentEp() === ep;
    const canMove = eps.length > 1 && idx >= 0;
    const playing = !!(MW.S && MW.S.playing);
    const items = [
      { label: '切换到此剧本', icon: 'note', disabled: cur || !eps.length, action: () => openEpisode(ep) },
      { sep: true },
      { label: '上移', icon: 'arrow-up', disabled: !canMove || idx <= 0, action: () => moveEpisode(ep, -1) },
      { label: '下移', icon: 'arrow-down', disabled: !canMove || idx >= eps.length - 1, action: () => moveEpisode(ep, 1) },
      { label: '删除', icon: 'trash', danger: true, disabled: !eps.length || eps.length <= 1, action: () => deleteEpisode(ep) },
      { sep: true },
      { label: playing ? '暂停' : '播放', kbd: 'Space', icon: playing ? 'pause' : 'play', action: () => MW.togglePlay && MW.togglePlay() },
      { label: '保存工程', kbd: 'Ctrl+S', icon: 'save', action: () => MW.saveProject && MW.saveProject() },
      { label: '导出…', kbd: 'Ctrl+E', icon: 'export', action: () => MW.Dialogs && MW.Dialogs.openExport && MW.Dialogs.openExport() },
      { sep: true },
      { label: '重绘当前画面', icon: 'refresh', action: () => { if (MW.Stage) { MW.Stage.invalidate && MW.Stage.invalidate(); MW.Stage.draw && MW.S && MW.Stage.draw(MW.S.time); } } },
      { label: '设置…', icon: 'settings', action: () => MW.Dialogs && MW.Dialogs.openSettings && MW.Dialogs.openSettings() },
    ];
    MW.showContext(e.clientX, e.clientY, items);
  }

  async function ensureEditable(){
    if(!MW.S.localBundle?.portable)return true;
    try{return !!await MW.saveProject(true,'',{interactive:true});}catch(e){MW.toast(e.message,'warn');return false;}
  }
  // 只把用户的排序意图发给服务，列表只使用 Rust 实际写入并返回的版本。
  async function updateDirectory(action, args){
    const {doc,localBundle:bundle,source:src}=MW.S;
    if(!bundle?.name&&!src?.path)throw Error('请先保存工程');
    const r=bundle?.name?await MW.api.projectEpisodes(action,args):await MW.api.rgpjEpisodes(action,args);
    if(MW.S.doc!==doc)return null;
    MW.S.episodes=r.episodes;
    if(bundle)bundle.episodes=r.episodes;
    if(src)src.episodes=r.episodes;
    clearEpisodeCache();
    return r;
  }
  async function moveEpisode(ep, dir) {
    if(!await ensureEditable())return;
    const order = [...(MW.S.episodes || [])];
    const i=order.indexOf(ep), j=i+dir;
    if(i<0||j<0||j>=order.length)return;
    [order[i],order[j]]=[order[j],order[i]];
    try {
      const r=await updateDirectory('reorder',{order});
      if(!r)return;
      render();
      MW.toast(`已${dir<0?'上':'下'}移「${ep}」`+(r.backup?'（原工程已备份）':''),'ok',1800);
    } catch(err){MW.toast('调整剧本顺序失败：'+err.message,'err',3200);}
  }

  async function deleteEpisode(ep) {
    const eps=MW.S.episodes||[];
    const idx=eps.indexOf(ep);
    if(idx<0)return;
    if(eps.length<=1)return MW.toast('至少保留一个剧本，不能删除最后一个','warn',2600);
    const cur=currentEp()===ep;
    const msg=`删除${cur?'当前正在编辑的':''}剧本「${ep}」？\n${MW.S.localBundle?'将更新本机工程。':'会先备份原 .rgpj。'}${cur?'未保存的当前改动会丢弃。':''}`;
    if(!await MW.native.confirm(msg,'删除剧本')||!await ensureEditable())return;
    let r;
    try{r=await updateDirectory('delete',{episode:ep});}catch(err){return MW.toast('删除剧本失败：'+err.message,'err',3400);}
    if(!r)return;
    const target=r.episodes[idx]||r.episodes.at(-1);
    const removedTab = S.tabs.find((t) => t.kind === 'script' && t.ep === ep);
    if (removedTab) {
      const ti = S.tabs.indexOf(removedTab);
      S.tabs.splice(ti, 1);
      if (!cur && S.active === removedTab.id) S.active = S.tabs[Math.max(0, ti - 1)]?.id || S.active;
    }
    if (cur && target) {
      await openEpisode(target, { skipConfirm: true });
      return;
    }
    render();
    MW.emit('doc');
    MW.toast(`已删除剧本「${ep}」` + (r.backup ? '（原工程已备份）' : ''), 'ok', 2200);
  }

  async function openEpisode(ep, opts = {}) {
    if (!ep) return;
    const src = MW.S.source;
    const bundle = MW.S.localBundle;
    const cur = currentEp();
    if (ep === '当前剧本' && !cur) { S.lineSel=MW.S.selection.line; openTab({id:'script-current',kind:'script',ep:''});return; }
    if (ep === cur) {
      activateScript(ep);
      render();
      return;
    }
    let canBundle = !!(bundle?.name && (!bundle.episodes?.length || bundle.episodes.includes(ep)));
    const canRgpj = !!(src && src.path);
    if (!canBundle && !canRgpj) {
      MW.toast('当前文档不是多剧本工程，只能查看当前剧本', 'warn', 2600);
      return;
    }
    if(!opts.skipConfirm){
      // 刚输入/改词可能还有一轮异步编译在跑：先等编译落地再判脏与保存，避免保存快照与编译回写错拍
      if (MW.S.ui?.compileBusy && MW.compileNow) { try { await MW.compileNow(); } catch (_) {} }
      // 各期剧本都在同一份 .emprojects 工程文件里：切集前把当前集的改动静默写回工程，
      // 这样来回切集不会误弹“工程未保存”，也不会丢掉刚编辑的内容。
      if (MW.hasUnsavedDocChanges?.() && MW.S.doc && !MW.S.ui.previewDoc) {
        try {
          if(!await MW.saveProject(true,'',{interactive:true}))return;
          // 保存过程中若又有新改动/回写导致仍未保存，绝不带着未落盘内容硬切，保护现场
          if (MW.hasUnsavedDocChanges?.()) {
            return MW.toast('当前剧本还有正在写入的改动，请稍候或按 Ctrl+S 保存后再切换', 'warn', 3000);
          }
          const lb = MW.S.localBundle;
          canBundle = !!(lb?.name && (!lb.episodes?.length || lb.episodes.includes(ep)));
        } catch (e) {
          return MW.toast('切集前保存当前剧本失败：' + (e && e.message ? e.message : e), 'warn', 3600);
        }
      }
      if(!await MW.confirmReplace())return;
    }
    // 点击行本身立即给视觉反馈；只有超过 280ms 还没切完才补忙碌提示，切得快就一条提示也不弹
    let busyToast = false;
    const busyTimer = setTimeout(() => { busyToast = true; MW.toast('正在切换到 ' + ep + ' …', 'ok', 4000); }, 280);
    // 切集前把当前集页签的内容存成快照（多页签并存，读旧集不乱）
    if (cur && MW.S.doc) {
      const oldTab = S.tabs.find((x) => x.kind === 'script' && x.ep === cur);
      if (oldTab) oldTab.rgl = MW.S.doc.rgl;
    }
    try {
      // 记录当前集已编译好的时间轴，下次切回时直接复用免编译（内容按 rgl/media 严格比对）
      captureCurrentCompiled();
      const r = canBundle
        ? await MW.replaceProject(() => loadEpisodeCached(ep), { keepTabs: true, keepSource: canRgpj })
        : await MW.replaceProject(() => loadEpisodeCached(ep), { source: true, keepTabs: true });
      clearTimeout(busyTimer);
      const busyText = '正在切换到 ' + ep + ' …';
      document.querySelectorAll('#toastRoot .toast').forEach((el) => { if (el.dataset.toastMsg === busyText) el.remove(); });
      if (!r) { prefetchEpisodes(); return; }
      const realEp = r.episode || ep;
      const nid = 'script-' + realEp;
      if (!S.tabs.some((t) => t.id === nid)) S.tabs.push({ id: nid, kind: 'script', ep: realEp });
      S.active = nid;
      S.lineSel = 0; S.sel = null; S.selDiff = null;
      syncMedia();
      if (MW.S.mode === 'normal') {
        render();
        MW.emit('script-selected', { episode: realEp });
      }
      if (busyToast) MW.toast('已切换到 ' + (currentEp() || realEp), 'ok', 1200);
      prefetchEpisodes();
      return r;
    } catch (e) {
      clearTimeout(busyTimer);
      document.querySelectorAll('#toastRoot .toast').forEach((el) => { if (el.dataset.toastMsg === '正在切换到 ' + ep + ' …') el.remove(); });
      MW.toast('切集失败：' + (e && e.message ? e.message : e), 'err', 3200);
    }
  }
    return { activateScript, newEpisode, openEpisodeMenu, moveEpisode, deleteEpisode, openEpisode, prefetchEpisodes, clearEpisodeCache };
  }

  MW.Features.EchoNormal.createEpisodes = createEpisodes;
})();
