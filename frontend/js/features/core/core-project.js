/* Layer: feature (core)
 * Responsibility: Document signature, dirty tracking, save/load/replace/episode workflows.
 * Depends on: injected ctx from core.js controller.
 * Exposes: MW.Features.Core.createCoreProject(ctx) -> { docSignature }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Core = MW.Features.Core || {};

  function createCoreProject(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, S, API, compileNow, projectContext } = ctx;

    function docSignature(doc) {
      if (!doc) return '';
      try {
        return JSON.stringify([doc.meta, doc.config, doc.media, doc.chars, doc.rgl, doc.overrides, doc.portraits, MW.EditWorkspace?.signature(doc)]);
      } catch (e) { return ''; }
    }
    let savedSig = '';
    MW.markSaved = (doc) => { savedSig = docSignature(doc); };
    MW.hasUnsavedDocChanges = () => {
      if (!S.ui.dirty || !S.doc) return false;
      if (savedSig && docSignature(S.doc) === savedSig) {
        S.ui.dirty = false; MW.emit('save-state');
        return false;
      }
      return true;
    };
    // 冲突时原样重发来源和操作，只补用户的选择；由 Rust 决定可用名称、校验目标版本、写整本。
    MW.saveWithChoice = async (name, doc, mediaSource, intent, interactive = true) => {
      const current = S.doc;
      try { return await API.save(name, doc, mediaSource, intent); }
      catch (err) {
        const conflict = err.payload?.error;
        if (!interactive || err.code !== 'E_CONFLICT' || conflict?.reason !== 'nameOccupied') throw err;
        if (current !== S.doc) return null;
        const choice = await MW.Dialogs.resolveSaveConflict(conflict);
        if (!choice || current !== S.doc) return null;
        const result = await API.save(name, doc, mediaSource, {...intent, ...choice.request});
        if (choice.guarded) MW.toast('旧版本已留作恢复点；可在首页「恢复点」找回','ok',4200);
        return result;
      }
    };
    // 取消后保留未存提示，继续编辑同名稿时不反复打断；手动保存随时可以重新选择。
    const deferredConflicts = new WeakMap();
    // 新增剧本由 Rust 保存原集并创建新集。返回成功后才切换编辑器。
    MW.addEpisode = async newEpisode => {
      if(!S.doc || S.ui.saving || MW.Atelier?.practicing || S.ui.previewDoc)throw Error('请先结束预览、练习或保存');
      const owner=S.doc;
      return MW.replaceProject(async()=>{
        const name=S.localBundle?.name||owner.meta.name||'未命名工程';
        const r=await MW.saveWithChoice(name,owner,S.mediaSource,{...projectContext(),action:'addEpisode',newEpisode});
        return r ? API.load(r.name,r.episode) : null;
      },{keepTabs:true});
    };
    MW.saveProject = async (silent,asName='',options={}) => {
      if(MW.Atelier?.practicing){if(!silent)MW.Atelier.finish();return;}
      if (S.mode==='stage' && MW.Perf?.pending) await MW.Perf.pending;
      if (!S.doc) return;
      if (!silent && MW.BattleWorkspace?.flushDatabase()===false) return;
      if (S.ui.previewDoc) return MW.toast('示例画面只是预览，没有需要保存的改动', 'warn');
      if(S.ui.saving){if(!silent)return;throw Error('工程正在保存，请稍后再试');}
      S.ui.saving = true; MW.emit('save-state');
      try {
        const title=S.doc.meta.name||'未命名工程';
        const episode=MW.currentEpisode();
        const b=S.localBundle;
        const changedTitle=b?.title && b.title!==title;
        const action=options.action || (asName?'copy':changedTitle?'rename':'save');
        const name=asName||(changedTitle?title:b?.name)||title;
        MW.Composer?.persistDraft?.();
        const owner=S.doc, sentSig=docSignature(owner), context=projectContext();
        // 保存前先在本机留一份完整快照；即使随后磁盘写入失败，也能从这里恢复。
        try {
          await MW.Recovery?.checkpoint?.({
            doc: owner, title: title,
            nameOverride: title,
            source: S.source, episode, time: S.time,
            kind: silent ? 'auto' : 'manual', force: !silent,
          });
        } catch (_) {}
        if(owner!==S.doc)throw Error('已经切换到另一工程，已取消保存');
        const r=await MW.saveWithChoice(name,owner,S.mediaSource,{...context,action},!silent || options.interactive===true);
        if(owner!==S.doc)return r;
        if(!r){
          S.ui.saveError=null;
          if(name===(b?.name && !changedTitle?b.name:title))deferredConflicts.set(owner,title);
          return null;
        }
        deferredConflicts.delete(owner);
        const edited=docSignature(owner)!==sentSig;
        if(r.detached){
          S.source=null;
          if(owner.meta.name===title)owner.meta.name=r.title;
        }
        S.mediaSource=r.path;
        S.episodes=r.episodes;
        S.localBundle={name:r.name,title:r.title,path:r.path,episode:r.episode,episodes:r.episodes};
        MW.Home?.remember({name:r.name,title:r.title,kind:'local',path:r.path},r.renamedFrom);
        if(r.detached){document.title=owner.meta.name+' · 回声工坊：M';MW.emit('doc');}
        if(edited){S.ui.dirty=true;MW.autosave();if(!silent)MW.toast('上一次已保存，新修改还未保存','warn');return r;}
        S.ui.dirty = false;
        savedSig = docSignature(owner);
        S.ui.lastSaved = Date.now();
        S.ui.saveError = null;
        MW.emit('save-state');
        if (!silent && MW.BattleWorkspace?.unsaved) MW.toast('工程已保存，仍有战斗排演改动未保存。请先点「暂存排演」或写入剧本，再保存工程。','warn',5000);
        else if (!silent) MW.toast(`已保存到 ${r.path || 'projects/' + name}`);
        return r;
      } catch (e) {
        S.ui.saving = false;
        S.ui.saveError = e.message;
        MW.emit('save-state');
        if (!silent) { MW.toast('保存失败：' + e.message, 'err'); return null; }
        throw e;
      } finally { S.ui.saving = false; MW.emit('save-state'); }
    };
    // 切工程不是普通编辑。不能从上一本撤销回来，也不能借服务端上一次探测的路径写回。
    MW.confirmReplace = async () => {
      if(MW.Atelier?.practicing){MW.Atelier.finish();return false;}
      const docDirty = MW.hasUnsavedDocChanges();
      const what=[docDirty?'工程改动':'',MW.Composer?.unsaved?'演出草稿或候场内容':'',MW.BattleWorkspace?.unsaved?'尚未提交的战斗排演':''].filter(Boolean);
      return !what.length || await MW.native.confirm(what.join('、')+'还未保存。继续会丢弃这些改动。要继续吗？', '未保存改动');
    };
        MW.replaceProject = async (load,{dirty=false,source=false,focus,keepTabs=false,keepSource=false}={}) => {
      if(st.replacing||MW.Atelier?.practicing)return false;
      st.replacing=true;
      try{
        if(S.doc && MW.hasUnsavedDocChanges?.()) await MW.Recovery?.captureCurrent?.({kind:'switch',force:true}).catch(()=>{});
        if(MW.Perf?.pending)await MW.Perf.pending;
        if(MW.Composer?.pending)await MW.Composer.pending;
        MW.pause();MW.Perf?.exit();
        const owner=S.doc, raw=owner?.rgl;
        const prevSource=S.source, prevBundle=S.localBundle;
        const r=await load();if(r===null)return false;if(!r?.doc)throw Error('工程为空');MW.EditWorkspace?.restore(r.doc);
        if(owner!==S.doc||raw!==owner?.rgl||MW.Atelier?.practicing)throw Error('打开时原稿有变化，已取消切换，请重试。');
        if(MW.Composer?.active)MW.Composer.exit();
        if(MW.Composer?.pending)await MW.Composer.pending;
        MW.Composer?.suspend();
        const eps=r.episodes||[];
        const asSource=!!source && r.kind !== 'emprojects';
        S.mediaSource=r.mediaSource || (asSource?r.sourcePath:null);
        if(asSource){
          S.source={kind:'rgpj',path:r.sourcePath,episode:r.episode,episodes:eps};
          S.episodes=eps;S.localBundle=null;
        }else if(keepSource&&(prevSource||prevBundle)){
          const nextEps=eps.length?eps:(prevSource?.episodes||prevBundle?.episodes||[]);
          S.source=prevSource?{...prevSource,episode:r.episode||prevSource.episode,episodes:nextEps}:null;
          S.episodes=nextEps;
          S.localBundle=(r.bundle||eps.length||prevBundle)?{title:r.doc.meta.name,portable:!!r.portable,name:r.name||prevBundle?.name||'',path:r.mediaSource||prevBundle?.path||'',episode:r.episode||prevBundle?.episode||'',episodes:nextEps}:null;
        }else{
          S.source=null;
          S.episodes=eps;
          S.localBundle=(r.bundle||eps.length)?{title:r.doc.meta.name,portable:!!r.portable,name:r.name||'',path:r.mediaSource||r.path||'',episode:r.episode||'',episodes:eps}:null;
        }
        S.doc=r.doc;S.undo=[];S.redo=[];S.time=0;S.selection.line=0;
        // 新建/应用工坊等以“未保存草稿”打开时不能把当前内容记成已保存，否则关闭会漏问。
        savedSig = dirty ? '' : docSignature(r.doc);
        MW.EchoOrder?.ensure?.(S.doc);
        S.tl=null;S.summary=r.summary||null;S.diags=r.diagnostics||{errors:[],warnings:[]};
        Object.assign(S.ui,{dirty,saveError:null,lastSaved:0,search:'',filterIssues:false});
        MW.Home?.enter();
        MW.emit('project',{keepTabs});
        const pre = r.__precompiled;
        if (pre && pre.timeline && pre.summary && !S.ui.previewDoc) {
          // 复用本集此前已编译且正文/媒体未变的时间轴：取消挂起编译，直接套用并按完整刷新通知各面板。
          // previewHead 置空，下次编辑自动回退 base:0 全量编译，不影响增量预览基线。
          clearTimeout(st.compileTimer); st.compileTimer = null; st.pendingCompile = null; S._seq++; st.previewHead = null;
          S.tl = pre.timeline; S.summary = pre.summary; S.diags = pre.diagnostics || { errors: [], warnings: [] };
          const soundWarnings = MW.SoundMagic.warnings();
          if (soundWarnings.length) S.diags = { ...S.diags, warnings: [...(S.diags.warnings || []), ...soundWarnings] };
          S.ui.compileBusy = false; S.ui.compileError = null; S.ui.compileMs = 0;
          if (S.time > S.tl.totalFrames) S.time = Math.max(0, S.tl.totalFrames - 1);
          MW.emit('compiled'); MW.emit('compile-state');
        } else {
          await compileNow();
        }
        // 编译完成后再预载/重画新工程的首帧素材；放在编译前会拿旧时间线预热导致首开立绘空白。
        MW.Stage?.prepare?.();MW.Stage?.invalidate?.();MW.Stage?.draw?.(S.time);
        MW.emit('doc');MW.emit('history');MW.emit('save-state');
        if(!focus)await MW.setMode(S.mode,{contentOnly:true});return r;
      }finally{st.replacing=false;}
    };
    MW.loadProject = async (name) => {
      try {
        if(!await MW.confirmReplace())return;
        const r=await MW.replaceProject(()=>API.load(name));
        if(r){
          MW.Home?.remember({name,title:r.doc.meta.name||name,kind:'local'});
          const pt=r.portability;
          const healed=pt&&pt.autoRelinked>0?`（已自动找回 ${pt.autoRelinked} 个素材${pt.relinkedByFingerprint>0?`，其中 ${pt.relinkedByFingerprint} 个按内容指纹识别`:''}）`:(pt&&pt.missing>0?`（仍有 ${pt.missing} 个素材待定位）`:'');
          MW.toast(`已打开「${r.doc.meta.name || name}」${healed}`,pt&&pt.missing>0?'warn':'ok');
        }
      } catch (e) { MW.toast('打开失败：' + e.message + (MW.Recovery?.available ? '。可从「恢复点」找回之前的版本。' : ''), 'err', 6200); }
    };

    return { docSignature, deferredConflicts };
  }

  MW.Features.Core.createCoreProject = createCoreProject;
})();
