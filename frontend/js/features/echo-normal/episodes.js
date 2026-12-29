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
      // 各期剧本都在同一份 .emprojects 工程文件里：切集前把当前集的改动静默写回工程，
      // 这样来回切集不会误弹“工程未保存”，也不会丢掉刚编辑的内容。
      if (MW.hasUnsavedDocChanges?.() && MW.S.doc && !MW.S.ui.previewDoc) {
        try {
          if(!await MW.saveProject(true,'',{interactive:true}))return;
          const lb = MW.S.localBundle;
          canBundle = !!(lb?.name && (!lb.episodes?.length || lb.episodes.includes(ep)));
        } catch (e) {
          return MW.toast('切集前保存当前剧本失败：' + (e && e.message ? e.message : e), 'warn', 3600);
        }
      }
      if(!await MW.confirmReplace())return;
    }
    MW.toast('正在切换到 ' + ep + ' …', 'ok', 1500);
    // 切集前把当前集页签的内容存成快照（多页签并存，读旧集不乱）
    if (cur && MW.S.doc) {
      const oldTab = S.tabs.find((x) => x.kind === 'script' && x.ep === cur);
      if (oldTab) oldTab.rgl = MW.S.doc.rgl;
    }
    try {
      const active=MW.S.localBundle||bundle;
      const r = canBundle
        ? await MW.replaceProject(()=>MW.api.loadEpisode(active,ep),{keepTabs:true,keepSource:canRgpj})
        : await MW.replaceProject(()=>MW.api.rgpjOpen(src.path,ep),{source:true,keepTabs:true});
      if(!r)return;
      const realEp = r.episode || ep;
      const nid = 'script-' + realEp;
      if (!S.tabs.some((t) => t.id === nid)) S.tabs.push({ id: nid, kind: 'script', ep: realEp });
      S.active = nid;
      S.lineSel = 0; S.sel = null; S.selDiff = null;
      syncMedia();
      render();
      if(MW.S.mode==='normal') MW.emit('script-selected',{episode:realEp});
      MW.toast('已切换到 ' + (currentEp() || realEp), 'ok', 1800);
    } catch (e) {
      MW.toast('切集失败：' + (e && e.message ? e.message : e), 'err', 3200);
    }
  }
    return { activateScript, newEpisode, openEpisodeMenu, moveEpisode, deleteEpisode, openEpisode };
  }

  MW.Features.EchoNormal.createEpisodes = createEpisodes;
})();
