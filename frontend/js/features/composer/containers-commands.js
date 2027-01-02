/* Layer: feature (composer)
 * Responsibility: Container rack asset drop/replace, copy/reset/reorder, keyboard navigation, and `command(cmd, arg)` dispatch.
 * Depends on: injected ctx from containers.js controller.
 * Exposes: MW.Features.Composer.createContainersCommands(ctx) -> { reset, copyLine, applySource, replaceWithFiles, reorderLayer, assetPickFromDrop, pickSrcForLayer, onAssetDragOver, clearDrop, onAssetDrop, focusSearch, clearFilters, navKey, keyAction, command }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createContainersCommands(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, E, SP, UI, active, add, all, byId,
      change, clone, doc, find, newFromContainer, open, remove,
      root, select, slots, sources, templates, upload, useTemplate, used,
      addMissing, cards, chromeUI, clearMissing, countsUI, label, markDirtyUI, matching,
      openStudio, panelDensity, previewFrame, savePrefs, selectedLayers, syncBinding, toggleFavorite, touchRecent,
      updateSys, write,
      $, ASSET_MIME, SYS, SYS_ID, isSys,
      clamp,
    } = ctx;

      function reset(id,keepGroup=false){
        const keepScroll=$('#crGrid')?.scrollTop??st.gridScroll??0;
        st.focus=id;st.q='';if(!keepGroup)st.group='全部';st.state='全部';st.extra='全部';st.gridScroll=keepScroll;st.picking=null;st.selected=new Set();if(id!=null)st.selected.add(id);
        st.missing.clear();st.dragCtx=null;st.pdrag=null;savePrefs();
      }
      /* ---------- 系统容器复制/写回操作 ---------- */
      async function copyLine(l){
        if(!l||!isSys(l))return;
        try{
          const line=await l.panel.lineOf(l.p,l.extra||''),text=MW.CommandZh.show(line);
          if(navigator.clipboard?.writeText)await navigator.clipboard.writeText(text);
          else throw Error('当前环境不支持剪贴板');
          MW.toast('已复制指令，可粘贴到剧本行','ok',1800);
        }catch(err){MW.toast('复制失败：'+(err?.message||err),'warn',3000);}
      }
      /* ---------- 替换素材（共享引用询问） ---------- */
      async function applySource(l,src,opt={}){
        if(!l||isSys(l)||l.lock||l.type==='文字')return false;
        src=String(src||'');if(!src||src===l.src)return false;
        if(!sources(l.type).some(x=>x[0]===src)&&!src.startsWith('@texture/')&&!src.startsWith('@video/')){
          // 仍允许文档里已有的来源（例如刚上传但尚未刷新 source 列表）
        }
        const same=slots().filter(x=>x!==l&&x.type===l.type&&x.src===l.src);
        let allRefs=false;
        if(same.length&&opt.ask!==false){
          allRefs=await MW.native.confirm(`素材「${label(l)}」还被另外 ${same.length} 个同类型容器引用。\n确定：一起替换全部 ${same.length+1} 个容器；取消：只替换当前这个。`,'替换素材');
        }
        change(()=>{
          for(const x of (allRefs?[l,...same]:[l])){
            if(x.extra)delete x.extra.素材绑定;
            x.src=src;x.sourceName='';x.dy=0;clearMissing(x.id);
          }
        });
        if(l.type==='文字'){/* not used */}
        touchRecent(l);used?.(l);
        MW.toast(allRefs?`已把 ${same.length+1} 个容器替换为同一素材（可撤销）`:'已替换当前容器素材（可撤销）','ok',2200);
        countsUI();cards();
        return true;
      }
      async function replaceWithFiles(targets,files){
        const list=[...files];if(!list.length||!targets.length)return;
        const imgs=/\.(png|jpe?g|webp|bmp|gif)$/i,vids=/\.(mp4|webm|mov|mkv)$/i;
        const pairs=[];const skipped=[];
        let fi=0;
        for(const l of targets){
          if(isSys(l)||!l||l.lock||!['场景','角色','常驻立绘','视频'].includes(l.type)){continue;}
          const wantVideo=l.type==='视频';
          let found=-1;
          for(let i=fi;i<list.length;i++){const f=list[i];if(wantVideo?vids.test(f.name):imgs.test(f.name)){found=i;break;}}
          if(found<0){skipped.push(l.name);continue;}
          const file=list[found];list.splice(found,1);fi=0;pairs.push({l,file});
        }
        if(!pairs.length){MW.toast('没有可用的匹配文件（图片容器需要图片，视频容器需要视频）','warn',3000);return;}
        const host=$('#crMissingBanner');let cancelled=false,bar=null;
        if(host&&UI()){
          host.hidden=false;const wrap=document.createElement('div');wrap.className='cr-progress';
          wrap.innerHTML=UI().progressHTML({label:'正在读取素材 0 / '+pairs.length,value:0,cancel:true});
          bar=wrap.querySelector('.ui-progress');host.appendChild(wrap);
          wrap.querySelector('[data-ui-cancel]')?.addEventListener('click',()=>{cancelled=true;});
          host.querySelector('[data-cm="rackBatchRelink"]')?.setAttribute('disabled','');
        }
        const done=[];
        try{
          for(const [i,p] of pairs.entries()){
            if(cancelled)break;
            if(UI()&&bar)UI().setProgress(bar,{label:`正在读取素材 ${i+1} / ${pairs.length}：${p.file.name}`,value:Math.round(i/Math.max(1,pairs.length)*100)});
            try{
              const path=await MW.Casting.store(p.file,p.l.type==='视频');
              if(doc().layers.includes(p.l))done.push({l:p.l,path,file:p.file});
            }catch(err){MW.toast(`「${p.l.name}」读取失败：${err.message}`, 'warn', 3600);}
          }
          if(done.length){
            change(()=>{for(const x of done){if(x.l.extra)delete x.l.extra.素材绑定;x.l.src=x.path;x.l.sourceName=x.file.name;x.l.dy=0;clearMissing(x.l.id);}});
            used?.(done[0].l);
            MW.toast(cancelled?`已替换 ${done.length} 个，剩余已取消`:`已替换 ${done.length} 个容器素材（可撤销）`,'ok',2400);
            countsUI();cards();
          }
        }finally{
          if(UI()&&bar)UI().setProgress(bar,{label:cancelled?'已取消':'完成',value:100});
          bar?.closest('.cr-progress')?.remove();
          if(host)host.querySelector('[data-cm="rackBatchRelink"]')?.removeAttribute('disabled');
        }
        if(skipped.length)MW.toast(`有 ${skipped.length} 个容器没有匹配到文件：${skipped.slice(0,3).join('、')}`, 'warn', 3200);
      }
      /* ---------- 拖拽排序与素材箱拖入 ---------- */
      function reorderLayer(dragId,targetId){
        const a=byId(dragId),b=byId(targetId);if(!a||!b||a===b||isSys(a)||isSys(b))return;
        const d=doc(),ai=d.layers.indexOf(a),bi=d.layers.indexOf(b);if(ai<0||bi<0)return;
        change(()=>{
          d.layers.splice(ai,1);
          const ni=d.layers.indexOf(b);
          d.layers.splice(bi>ai?ni+1:ni,0,a);
        });
        countsUI();cards();MW.toast('已调整图层顺序（可撤销）','ok',1800);
      }
      function assetPickFromDrop(e){
        try{
          const raw=e.dataTransfer?.getData(ASSET_MIME);if(raw)return JSON.parse(raw);
        }catch{}
        return MW.S?.ui?.dragAsset||null;
      }
      function pickSrcForLayer(l,pick){
        if(!l||isSys(l)||!pick)return '';
        if(pick.kind==='video'&&l.type==='视频')return pick.path||pick.name||'';
        if(pick.kind==='bg'&&l.type==='场景')return pick.name||'';
        if(pick.kind==='sfx'&&l.type==='音效')return pick.name||'';
        if(pick.kind==='cast'&&['角色','常驻立绘'].includes(l.type)){
          const info=MW.charInfo?.(pick.name,pick.subtype);
          const src=pick.animation||info?.animation;
          return src&&src!=='NA'?src:'';
        }
        return '';
      }
      function onAssetDragOver(e){
        if(st.dragCtx?.kind==='card'||st.dragCtx?.kind==='source'||e.dataTransfer?.types?.includes(ASSET_MIME)||MW.S?.ui?.dragAsset){
          if(!e.target.closest?.('#crGrid'))return;
          e.preventDefault();
          try{e.dataTransfer.dropEffect=st.dragCtx?.kind==='card'?'move':'copy';}catch{}
          const card=e.target.closest('[data-container]');
          for(const el of root.querySelectorAll('#crGrid .cr-card.drop-target'))if(el!==card)el.classList.remove('drop-target');
          if(card)card.classList.add('drop-target');
        }
      }
      function clearDrop(){
        st.dragCtx=null;
        for(const el of root.querySelectorAll('#crGrid .cr-card.drop-target,#crGrid .cr-card.dragging'))el.classList.remove('drop-target','dragging');
      }
      async function onAssetDrop(e){
        if(!e.target.closest?.('#crGrid'))return;
        const card=e.target.closest('[data-container]');
        const target=card?byId(card.dataset.container):null;
        const ctx=st.dragCtx;
        clearDrop();
        if(ctx?.kind==='card'){
          if(!target||target.id===ctx.id)return;
          reorderLayer(ctx.id,target.id);return;
        }
        if(ctx?.kind==='source'){
          if(!target||target.type!==ctx.type){MW.toast('类型不匹配：只能拖到同类型容器卡片上','warn',2400);return;}
          await applySource(target,ctx.src);return;
        }
        const pick=assetPickFromDrop(e);
        if(!pick)return;
        if(!target){MW.toast('请把素材拖到具体容器卡片上','warn',2200);return;}
        if(target.lock){MW.toast('容器已锁定，先在时间轴解锁','warn',2200);return;}
        const src=pickSrcForLayer(target,pick);
        if(!src){MW.toast(`类型不匹配：「${pick.kind||'素材'}」不能替换 ${target.type} 容器`,'warn',2600);return;}
        await applySource(target,src);
      }
      /* ---------- 键盘/焦点工具 ---------- */
      function focusSearch(){const el=$('#crSearch');if(el){el.focus();el.select?.();}}
      function clearFilters(){
        st.q='';st.group=st.state='全部';st.extra='全部';st.gridScroll=0;st.picking=null;st.selected=new Set();
        if(st.focus&&byId(st.focus))st.selected.add(st.focus);
        savePrefs();countsUI();cards();
      }
      function navKey(key){
        if(st.picking){if(key==='escape'){st.picking=null;cards();}return;}
        const list=st.gridItems;if(!list.length)return;
        let idx=list.findIndex(l=>l.id===st.focus);if(idx<0)idx=0;
        if(key==='home')idx=0;
        else if(key==='end')idx=list.length-1;
        else if(key==='arrowleft'||key==='arrowright')idx=clamp(idx+(key==='arrowright'?1:-1),0,list.length-1);
        else if(key==='arrowup'||key==='arrowdown'){
          const box=$('#crGrid'),grid=box?.querySelector('.cr-cards');let cols=1;
          if(grid&&getComputedStyle(grid).display.includes('grid')){
            const colsRaw=getComputedStyle(grid).gridTemplateColumns.split(' ').filter(Boolean);
            cols=Math.max(1,colsRaw.length);
          }
          idx=clamp(idx+(key==='arrowdown'?cols:-cols),0,list.length-1);
        }
        const l=list[idx];if(!l)return;
        st.focus=l.id;st.selected=new Set([l.id]);touchRecent(l);
        countsUI();cards();
        const card=st.cardEls.get(String(l.id));
        if(card)card.querySelector('.cr-card-main')?.focus({preventScroll:true});
        card?.scrollIntoView({block:'nearest'});
      }
      function keyAction(k){
        const l=byId(st.focus);
        if(k===' '){if(l&&!isSys(l)&&!l.lock){change(()=>{l.off=!l.off;});if(!l.off)used?.(l);countsUI();cards();}return true;}
        if(k==='enter'){
          if(l&&isSys(l))command('sysWrite',l.id).catch(err=>MW.toast(err.message,'warn'));
          else if(l&&!l.off){open('edit',l.id);select(l);}
          else if(l){open('edit',l.id);select(l);}
          return true;
        }
        if(k==='delete'){command('rackBatchDelete').catch(err=>MW.toast(err.message,'warn'));return true;}
        return false;
      }
      /* ---------- 命令处理 ---------- */
      async function command(cmd,arg){
        const l=all().find(l=>l.id===st.focus);
        st.gridScroll=$('#crGrid')?.scrollTop||0;
        switch(cmd){
          case 'rackPick':st.focus=+arg;st.selected=new Set([st.focus]);{const p=byId(arg);if(p)touchRecent(p);}return cards();
          case 'rackGroup':st.group=arg;st.gridScroll=0;st.picking=null;st.selected=new Set();savePrefs();cards();syncBinding();return;
          case 'rackState':st.state=arg;st.gridScroll=0;st.selected=new Set();savePrefs();cards();syncBinding();return;
          case 'rackExtra':st.extra=arg;st.gridScroll=0;st.picking=null;st.selected=new Set();savePrefs();cards();syncBinding();return;
          case 'rackSort':st.sort=arg;savePrefs();cards();return;
          case 'rackClear':clearFilters();return;
          case 'rackReveal':{
            const id=+arg;if(!byId(id))return;
            st.q='';st.group='全部';st.state='全部';st.extra='全部';st.focus=id;st.selected=new Set([id]);st.gridScroll=0;st.picking=null;touchRecent(byId(id));savePrefs();cards();
            st.cardEls.get(String(id))?.scrollIntoView({block:'nearest'});return;
          }
          case 'rackFav':{
            const id=+arg,f=byId(id);if(!f)return;
            const on=toggleFavorite(f);savePrefs();MW.toast(on?`已收藏「${f.name}」`:`已取消收藏「${f.name}」`,'ok',1500);
            if(st.extra==='已收藏'&&!on){countsUI();cards();}else{countsUI();cards();}return;
          }
          case 'rackDensity':st.density=st.density==='compact'?'comfortable':'compact';savePrefs();panelDensity();return;
          case 'rackToolsToggle':st.toolsOpen=!st.toolsOpen;chromeUI();return;
          case 'rackSideToggle':{
            const panel=$('#cmRack');if(!panel)return;
            if(window.matchMedia?.('(max-width: 1100px)').matches){
              panel.classList.toggle('side-open');
            }else{
              st.sideCollapsed=!st.sideCollapsed;panel.classList.toggle('side-collapsed',st.sideCollapsed);savePrefs();
            }
            chromeUI();return;
          }
          case 'rackNoneSelect':st.selected=new Set();cards();return;
          case 'rackAdd':{
            if(arg===SYS){st.picking='all';cards();return;}
            const made=add(arg);reset(made.id);countsUI();cards();return;
          }
          case 'rackTplOpen':{
            const tpl=((typeof templates==='function'?templates():templates)||[]).find(t=>t.id===arg);
            if(tpl&&typeof useTemplate==='function')useTemplate(tpl);
            return;
          }
          case 'rackTpl':{
            if(!args?.template)return;
            const n=args.template(arg);
            if(n<0)return;
            if(n){markDirtyUI();reset(undefined);const made=slots().at(-1);if(made){st.focus=made.id;st.selected=new Set([st.focus]);}countsUI();cards();MW.toast(`已添加模板容器（${n} 个），可撤销`,'ok',2200);}
            else MW.toast('模板需要的内容已经存在，没有重复添加','ok',1800);
            return;
          }
          case 'rackAll':case 'rackNone':{
            const members=matching().filter(l=>!isSys(l));if(!members.length)return;
            change(()=>members.forEach(l=>l.off=cmd==='rackNone'));
            if(cmd==='rackAll')members.forEach(used);
            MW.toast(cmd==='rackAll'?`已上场 ${members.length} 个容器（可撤销）`:`已移回候场 ${members.length} 个容器，动作保留（可撤销）`,'ok',2000);
            countsUI();cards();return;
          }
          case 'rackToggle':if(l&&!isSys(l)&&!l.lock){change(()=>{l.off=!l.off;});if(!l.off)used?.(l);countsUI();cards();}return;
          case 'rackUpload':if(l&&!isSys(l)&&!l.lock)upload(l);return;
          case 'rackRelink':if(l&&!isSys(l)&&!l.lock){addMissing(l.id);upload(l);}return;
          case 'rackDuplicate':{
            if(!l)return;
            if(isSys(l)){const copy={...l,p:{...l.p},id:SYS_ID+(++st.seq),name:l.name+' 副本',line:0,raw:'',auto:false};st.systems.push(copy);st.focus=copy.id;st.selected=new Set([copy.id]);countsUI();cards();return;}
            const c=clone(l);reset(c.id);countsUI();cards();return;
          }
          case 'rackCopy':return command('rackDuplicate',arg);
          case 'rackDelete':{
            if(!l)return;
            if(isSys(l)){
              if(!await MW.native.confirm(`移除系统设置「${l.name}」？已写入剧本的那一行不会受影响。`,'移除系统容器'))return;
              st.systems=st.systems.filter(x=>x!==l);
            }else{
              if(l.lock){MW.toast('容器已锁定，请先解锁再删除','warn',2400);return;}
              if(!await MW.native.confirm(`从模板中删除「${l.name}」、它的关键帧和关联效果？只想暂时不用，请取消勾选。`,'删除模板'))return;
              remove(l);
            }
            st.selected.delete(l.id);st.focus=undefined;
            const left=matching();if(left.length){st.focus=left[0].id;st.selected.add(st.focus);}
            MW.toast('已删除容器','ok',2000);countsUI();cards();return;
          }
          case 'rackEdit':if(l&&!isSys(l)){if(l.off){MW.toast('这个容器正在候场，先勾选上场再精调','warn',2200);return;}open('edit',l.id);select(l);}return;
          case 'rackNewFrom':{const t=doc().layers.find(x=>x.id===+arg)||l;if(t&&!isSys(t)&&typeof newFromContainer==='function')newFromContainer(t);return;}
          case 'rackGo':{const go=active().includes(byId(st.focus))?byId(st.focus):(active().find(x=>x.type==='角色')||active().at(-1));open('edit',go?.id);return;}
          case 'rackLocateFrame':{
            if(l&&!isSys(l)){const at=previewFrame(l);if(typeof args?.seek==='function')args.seek(at);MW.toast(`已把播放头移到第 ${at} 帧`,'ok',1400);}
            return;
          }
          case 'rackLayerUp':case 'rackLayerDown':{
            if(!l||isSys(l)||l.lock)return;
            const d=doc(),i=d.layers.indexOf(l),j=clamp(i+(cmd==='rackLayerUp'?-1:1),0,d.layers.length-1);
            if(i===j)return;change(()=>{d.layers.splice(i,1);d.layers.splice(j,0,l);});cards();MW.toast('已调整层级（可撤销）','ok',1400);return;
          }
          /* ---- 多选批量（单撤销点） ---- */
          case 'rackBatchOn':case 'rackBatchOff':{
            const sel=selectedLayers().filter(l=>!isSys(l));if(!sel.length)return;
            const toOff=cmd==='rackBatchOff';
            change(()=>sel.forEach(l=>l.off=toOff));
            if(!toOff)sel.forEach(l=>used?.(l));
            MW.toast(toOff?`已把 ${sel.length} 个容器移回候场，关键帧保留`:`已让 ${sel.length} 个容器上场`,'ok',2000);
            countsUI();cards();return;
          }
          case 'rackBatchLock':case 'rackBatchUnlock':{
            const sel=selectedLayers().filter(l=>!isSys(l));if(!sel.length)return;
            const lock=cmd==='rackBatchLock';
            const list=sel.filter(l=>!!l.lock!==lock);if(!list.length)return;
            change(()=>list.forEach(l=>{l.lock=lock;}));
            MW.toast(lock?`已锁定 ${list.length} 个容器`:`已解锁 ${list.length} 个容器`,'ok',1800);
            countsUI();cards();return;
          }
          case 'rackBatchCopy':{
            const sel=selectedLayers();if(!sel.length)return;
            const created=[];
            change(()=>{
              const originals=sel.filter(l=>!isSys(l));
              for(const x of originals)created.push(E.duplicate(doc(),x,!!x.off));
            });
            if(created.length){st.focus=created.at(-1).id;st.selected=new Set(created.map(c=>c.id));}
            MW.toast(created.length?`已复制 ${created.length} 个容器（可撤销）`:'系统容器不能复制，请用单个复制','ok',2000);
            countsUI();cards();return;
          }
          case 'rackBatchDelete':{
            const sel=selectedLayers();if(!sel.length)return;
            const stageSel=sel.filter(l=>!isSys(l)),sysSel=sel.filter(isSys);
            const locked=stageSel.filter(l=>l.lock);if(locked.length){MW.toast(`「${locked[0].name}」已锁定，请先解锁再删除`,'warn',2600);return;}
            const msg=`删除选中的 ${sel.length} 个容器？${stageSel.length?`舞台容器的关键帧和关联效果会一起移除；`:''}${sysSel.length?`${sysSel.length} 个系统容器只是移出面板，不影响已写入剧本的行；`:''}只想暂时不用可以取消勾选。`;
            if(!await MW.native.confirm(msg,'删除容器'))return;
            if(stageSel.length){
              change(()=>{
                const d=doc(),ids=new Set(stageSel.map(l=>l.id));
                d.layers=d.layers.filter(x=>!ids.has(x.id)&&!ids.has(x.target));
              });
            }
            if(sysSel.length)st.systems=st.systems.filter(s=>!sysSel.includes(s));
            for(const x of sel)st.selected.delete(x.id);
            st.focus=undefined;const left=matching();if(left.length){st.focus=left[0].id;st.selected.add(st.focus);}
            MW.toast(`已删除 ${sel.length} 个容器${stageSel.length?'（可撤销）':''}`,'ok',2200);
            countsUI();cards();return;
          }
          case 'rackBatchReplace':case 'rackBatchRelink':{
            const sel=selectedLayers().filter(l=>!isSys(l)&&!l.lock&&['场景','角色','常驻立绘','视频'].includes(l.type));
            if(!sel.length){MW.toast('先选择未锁定的图片/视频容器','warn',2200);return;}
            const input=document.createElement('input');input.type='file';input.multiple=true;
            const video=sel.every(l=>l.type==='视频');
            input.accept=video?'video/mp4,video/webm,.mov,.mkv':'image/png,image/jpeg,image/webp';
            input.onchange=()=>replaceWithFiles(sel,[...input.files]).catch(err=>MW.toast(err.message,'warn'));
            input.click();return;
          }
          case 'rackBatchFav':{
            const sel=selectedLayers();if(!sel.length)return;
            const allFav=sel.every(l=>st.favorites.has(String(l.id)));
            for(const x of sel){const key=String(x.id);if(allFav)st.favorites.delete(key);else st.favorites.add(key);}
            savePrefs();MW.toast(allFav?`已取消收藏 ${sel.length} 个`:`已收藏 ${sel.length} 个`,'ok',1600);countsUI();cards();return;
          }
          /* ---- 系统容器 ---- */
          case 'sysTemplate':{
            const panel=SP()?.get(arg);if(!panel)return;
            let made=st.systems.find(s=>s.panel?.id===panel.id);
            if(!made){made={id:SYS_ID+(++st.seq),type:SYS,panel,name:panel.name,p:SP().defaultsOf(panel),extra:'',line:0,raw:'',auto:false};st.systems.push(made);MW.toast(`已添加「${panel.name}」，调整后点「写入剧本」`,'ok',2200);}
            reset(made.id,true);countsUI();cards();
            openStudio(made);
            return;
          }
          case 'sysStudio':{
            const s=find(arg)||st.systems.find(x=>x.id===st.focus);if(s)openStudio(s);return;
          }
          case 'sysStudioClose':{
            if(st.sysStudio)st.sysStudio.close();return;
          }
          case 'sysBack':st.picking=null;cards();return;
          case 'sysPick':{
            const panel=SP()?.get(arg);if(!panel)return;
            const made={id:SYS_ID+(++st.seq),type:SYS,panel,name:panel.name,p:SP().defaultsOf(panel),extra:'',line:0,raw:'',auto:false};
            st.systems.push(made);reset(made.id,true);countsUI();cards();MW.toast(`已添加「${panel.name}」，调整后点「写入剧本」`,'ok',2200);return;
          }
          case 'sysReset':{
            const s=find(arg);
            if(s){
              s.p=SP().defaultsOf(s.panel,s.p);
              for(const p of s.panel.params){
                const field=$(`#crDetails [data-sys="${p.key}"]`);
                if(field&&s.p[p.key]!=null)field.value=String(s.p[p.key]);
              }
              updateSys(s);MW.toast('已恢复系统预设值','ok',1600);
            }
            return;
          }
          case 'sysWrite':return write(find(arg));
          case 'sysCopyLine':return copyLine(find(arg));
          case 'sysSpeaker':{
            const [id,seat]=String(arg).split(':');
            if(st.live&&isSys(l)&&String(l.id)===id&&+seat>=0){
              st.previewSpeaker=+seat;st.live.jump(st.previewSpeaker);
              for(const b of root.querySelectorAll('#crDetails [data-cm^="sysSpeaker:"]'))b.setAttribute('aria-pressed',String(+b.dataset.cm.split(':')[2]===st.previewSpeaker));
            }
            return;
          }
          case 'sysPerf':{const s=find(arg);if(s?.line)MW.Perf.editLine(s.line);return;}
          case 'sysSound':MW.SoundStudio.open();return;
        }
      }

    return { reset, copyLine, applySource, replaceWithFiles, reorderLayer, assetPickFromDrop, pickSrcForLayer, onAssetDragOver, clearDrop, onAssetDrop, focusSearch, clearFilters, navKey, keyAction, command };
  }

  MW.Features.Composer.createContainersCommands = createContainersCommands;
})();
