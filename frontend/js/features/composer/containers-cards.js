/* Layer: feature (composer)
 * Responsibility: Container rack card grid rendering, thumbnail observer, chip badges, incremental syncCard, and empty state.
 * Depends on: injected ctx from containers.js controller.
 * Exposes: MW.Features.Composer.createContainersCards(ctx) -> { previewHTML, thumbObserver, paintThumb, observeArt, forgetThumbIo, cardChips, artKey, cardInnerHTML, syncCard, emptyBlock, cards }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createContainersCards(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, RackHall, SP, active, all, btn, decorate, doc,
      ico, icon, root, solidColor, chromeUI, isMissing, label,
      matching, picker, renderDetails, schedulePreview, templateRefCount,
      $, isSys,
      esc,
    } = ctx;

      function previewHTML(l,eager=false){
        if(isSys(l))return icon(SP()?.groupOf(l.panel.group)?.icon||'sliders-horizontal');
        const src=MW.S.summary?.mediaAssets?.[l.src]||l.src;
        if(l.type==='文字')return `<strong>${esc(String(l.src||'').slice(0,40)||'空文字')}</strong>`;
        if(l.type==='音效')return `${icon('audio-lines')}<small>${esc(label(l))}</small>`;
        if(l.type==='视频')return `${icon('film')}<small>${((l.b-l.a)/doc().fps).toFixed(2)} 秒</small>`;
        if(solidColor(l))return `<i class="cr-solid-swatch" style="background:${esc(l.src)}"></i>`;
        if(l.type==='场景'&&(/^(bg:|black$|white$|void$)/.test(String(src||''))))return `<canvas data-backdrop="${esc(src)}" width="384" height="216"></canvas>`;
        const safe=src&&!/^(?:https?:|data:|blob:|\/\/)/i.test(src);
        if(!safe)return icon(ico[l.type]);
        const url=MW.assetURL(String(src).replace(/^char:/,''));
        if(eager)return `<img alt="${esc(label(l))}" src="${esc(url)}" data-thumb-missing>`;
        return `<img alt="${esc(label(l))}" data-src="${esc(url)}" data-thumb-missing>`;
      }
      /* ---------- 懒加载缩略图 ---------- */
      function thumbObserver(box){
        if(!('IntersectionObserver' in window))return null;
        if(!st.thumbIo||st.gridBox!==box){
          st.thumbIo?.disconnect();st.gridBox=box;
          st.thumbIo=new IntersectionObserver(entries=>{
            for(const en of entries)if(en.isIntersecting){paintThumb(en.target);st.thumbIo?.unobserve(en.target);}
          },{root:box,rootMargin:'180px 0px'});
        }
        return st.thumbIo;
      }
      function paintThumb(el){
        if(!el||el.dataset.thumbPainted)return;
        el.dataset.thumbPainted='1';
        const canvas=el.querySelector?.('canvas[data-backdrop]')||null;
        if(canvas){
          try{
            const ctx=canvas.getContext('2d');ctx.clearRect(0,0,canvas.width,canvas.height);
            const A=MW.Stage.compositeTools;ctx.save();ctx.scale(canvas.width/1920,canvas.height/1080);
            A.paintBg(ctx,canvas.dataset.backdrop,0,A.look?.(),null);ctx.restore();
          }catch{}
        }
        const img=el.querySelector?.('img[data-src]')||(el.matches?.('img[data-src]')?el:null);
        if(img&&img.dataset.src&&!img.getAttribute('src')){img.src=img.dataset.src;delete img.dataset.src;}
      }
      function observeArt(art){
        if(!art)return;
        const io=thumbObserver(art.closest('#crGrid'));
        if(io)io.observe(art);else paintThumb(art);
      }
      function forgetThumbIo(){st.thumbIo?.disconnect();st.thumbIo=null;st.gridBox=null;}
      /* ---------- 卡片增量渲染 ---------- */
      function cardChips(l){
        const chips=[],sp=SP();
        if(isSys(l)){
          const changed=sp?.changedKeys?.(l.panel,l.p)?.length||0,ex=String(l.extra||'').trim();
          chips.push(`<span class="cr-chip ${l.auto?'info':'sys'}">${l.auto?'来自剧本':'系统'}</span>`);
          if(changed||ex)chips.push(`<span class="cr-chip warn">${changed?`已调 ${changed} 项`:'含附加'}</span>`);
          if(l.line)chips.push(`<span class="cr-chip ok">第 ${l.line} 行</span>`);
          return chips.join('');
        }
        // 上场/候场主徽标已在左上角显示；底部芯片保持轻量化排版，保留关键状态与关键帧计数。
        chips.push(`<span class="cr-chip cr-chip-state ${l.off?'muted':'ok'}">${l.off?'候场':'上场'}</span>`);
        if(l.lock)chips.push('<span class="cr-chip warn">已锁定</span>');
        if(l.hidden)chips.push('<span class="cr-chip muted">已隐藏</span>');
        if(isMissing(l))chips.push('<span class="cr-chip danger">素材缺失</span>');
        const kc=l.keys?.length||0;
        if(kc>0)chips.push(`<span class="cr-chip cr-chip-quiet">关键帧 ${kc}</span>`);
        const fx=doc().layers.filter(x=>x.type==='效果'&&x.target===l.id&&!x.hidden).length;
        if(fx)chips.push(`<span class="cr-chip">效果 ${fx}</span>`);
        if(l.parent){const p=doc().layers.find(x=>x.id===l.parent);if(p)chips.push(`<span class="cr-chip">组：${esc(p.name)}</span>`);}
        const tref=templateRefCount(l);
        if(tref>0)chips.push(`<span class="cr-chip ref" title="被 ${tref} 个模板引用，修改或删除前请留意">被 ${tref} 个模板引用</span>`);
        if(st.favorites.has(String(l.id)))chips.push('<span class="cr-chip fav">已收藏</span>');
        return chips.join('');
      }
      function artKey(l){return isSys(l)?`sys|${l.panel?.id||''}|${l.auto?'auto':'user'}`:`${l.type}|${l.src||''}|${label(l)}|${l.a}|${l.b}`;}
      function cardInnerHTML(l){
        const sys=isSys(l),id=l.id,n=esc(l.name);
        const art=`<div class="cr-art" data-kind="${sys?'系统':esc(l.type)}" data-builtin="${l.src==='@builtin/impact.webm'}" data-art-key="${esc(artKey(l))}">${previewHTML(l,false)}<span class="cr-kind">${sys?(l.auto?'来自剧本':'系统'):esc(l.type)}</span></div>`;
        const fav=st.favorites.has(String(l.id));
        const status=sys?'已启用':(l.off?'候场':'已上场');
        return `<button type="button" class="cr-card-main" data-cm="rackPick:${id}" aria-pressed="false" title="${n}">
            ${art}
            <span class="cr-status ${sys||!l.off?'on':'off'}" data-cr-status title="${sys?'系统容器持续生效':(l.off?'候场：勾选后加入演出':'已上场')}"><i></i>${status}</span>
            <strong class="cr-name">${n}</strong>
            <small class="cr-sub">${esc(label(l))}</small>
            <span class="cr-chips">${cardChips(l)}</span>
          </button>
          <div class="cr-tools">
            <button type="button" class="cr-fav" data-cm="rackFav:${id}" aria-pressed="${fav}" aria-label="${fav?'取消收藏':'收藏'} ${n}" title="收藏/置顶">${icon(fav?'star-remove':'star-add')}</button>
            ${sys?'':`<span class="cr-drag" draggable="true" data-cr-drag="${id}" role="button" tabindex="-1" aria-label="拖动 ${n} 调整顺序" title="拖动调整图层顺序">${icon('drag')}</span>`}
          </div>
          ${sys?'':`<label class="cr-flag" title="${l.off?'勾选加入演出':'取消勾选只候场，保留关键帧'}"><input type="checkbox" data-use="${id}" aria-label="${n} 上场" ${l.off?'':'checked'}></label>`}
          <button type="button" class="cr-relink" data-cm="rackRelink:${id}" title="重新定位这个容器的素材" aria-label="重新定位 ${n} 的缺失素材">${icon('folder-search')}重定位</button>`;
      }
      function syncCard(card,l){
        if(!card||!l)return;
        const sys=isSys(l),id=l.id,on=!l.off,miss=isMissing(l),fav=st.favorites.has(String(id));
        card.className=`cr-card${st.focus===id?' selected':''}${st.selected.has(id)?' multi':''}${sys?' is-sys':''}${(!sys&&l.off)?' off':''}${l.lock?' locked':''}${l.hidden?' hidden':''}${miss?' missing':''}${fav?' fav':''}`;
        card.dataset.kind=sys?'sys':l.type;
        if(!sys)card.dataset.on=on?'1':'0';else delete card.dataset.on;
        if(miss)card.dataset.missing='1';else delete card.dataset.missing;
        const main=card.querySelector('.cr-card-main');
        if(main){
          main.setAttribute('aria-pressed',String(st.focus===id||st.selected.has(id)));
          main.tabIndex=st.focus===id?0:-1;
          main.title=l.name;
          const chosen=st.focus===id||st.selected.size>1&&st.selected.has(id);
          main.setAttribute('aria-label',`${l.name}，${sys?'系统容器':l.type}，${sys?(label(l)):(on?'已上场':'候场')}${st.selected.has(id)?'，已选择':''}`);
          if(chosen&&st.focus!==id)main.setAttribute('aria-pressed','true');
        }
        const name=card.querySelector('.cr-name');if(name)name.textContent=l.name;
        const sub=card.querySelector('.cr-sub');if(sub)sub.textContent=label(l);
        const stat=card.querySelector('[data-cr-status]');
        if(stat){const on=sys||!l.off;stat.className=`cr-status ${on?'on':'off'}`;stat.innerHTML=`<i></i>${sys?'已启用':(on?'已上场':'候场')}`;}
        const chips=card.querySelector('.cr-chips');if(chips)chips.innerHTML=cardChips(l);
        const cb=card.querySelector('input[data-use]');
        if(cb){cb.checked=on;cb.setAttribute('aria-label',l.name+' 上场');}
        const fb=card.querySelector('.cr-fav');
        if(fb){fb.setAttribute('aria-pressed',String(fav));fb.setAttribute('aria-label',(fav?'取消收藏':'收藏')+' '+l.name);fb.title=fav?'取消收藏':'收藏/置顶';fb.innerHTML=icon(fav?'star-remove':'star-add');}
        const rel=card.querySelector('.cr-relink');if(rel)rel.hidden=!miss;
        const art=card.querySelector('.cr-art');
        if(art){
          const key=artKey(l);
          if(art.dataset.artKey!==key){
            art.dataset.artKey=key;art.dataset.thumbWatched='';art.dataset.thumbPainted='';
            art.innerHTML=previewHTML(l,false)+`<span class="cr-kind">${sys?(l.auto?'来自剧本':'系统'):esc(l.type)}</span>`;
            observeArt(art);
          }
        }
      }
      function emptyBlock(){
        const total=all().length,hasFilter=st.q||st.group!=='全部'||st.state!=='全部'||st.extra!=='全部';
        if(total||hasFilter){
          return `<div class="ui-state ui-empty cr-empty" role="status">
            <span class="ui-state-icon">${icon('search')}</span>
            <b class="ui-state-title">没有符合条件的容器</b>
            <p class="ui-state-text">当前筛选下没有结果。可以清空搜索和筛选，回到全部容器。</p>
            <div class="ui-state-actions">${btn('rackClear','清除全部筛选','refresh','primary')}</div>
          </div>`;
        }
        return `<div class="ui-state ui-empty cr-empty" role="status">
          <span class="ui-state-icon">${icon('boxes')}</span>
          <b class="ui-state-title">三步开始搭第一段演出</b>
          <p class="ui-state-text">① 选类型 → ② 选素材 → ③ 勾选「加入演出」。系统容器用于互动、声音、画面滤镜这类持续生效的设置，不占时间轴，也不随模板保存。</p>
          <ol class="cr-steps"><li>选一种容器类型，或在左侧点「添加」</li><li>指定图片/视频/文字，或挑选模板自动建好</li><li>勾选上场；到演出台精调位置和动作</li></ol>
          <div class="ui-state-actions">
            ${btn('rackAdd:角色','添加角色容器','plus','primary')}
            ${btn('rackTpl:dialog','对白场景模板','sparkle')}
            ${btn('rackTpl:fromScript','从当前剧本生成','wand')}
            ${btn('rackTpl:standing','常驻立绘模板','pin')}
            ${btn('rackTpl:battle','战斗模板','film')}
          </div>
          <p class="ui-state-hint">模板会直接创建容器并保留可撤销记录。</p>
        </div>`;
      }
      function cards(){
        const box=$('#crGrid');if(!box)return;
        if(st.picking){picker();return;}
        const list=matching();st.gridItems=list;
        let cur=list.find(l=>l.id===st.focus)||list[0];
        if(cur&&st.focus!==cur.id)st.focus=cur.id;
        if(!cur)st.focus=undefined;
        // 清理已经被删除的选中项
        const alive=new Set(all().map(l=>String(l.id)));
        for(const id of [...st.selected])if(!alive.has(String(id)))st.selected.delete(id);
        if(!st.selected.size&&cur)st.selected.add(cur.id);
        const activeEl=document.activeElement;
        const activeNode=activeEl&&activeEl.nodeType===1&&box.contains(activeEl)?activeEl:null;
        const activeCard=activeNode?activeNode.closest('[data-container]')?.dataset.container:null;
        const activeRole=activeNode?(activeNode.classList.contains('cr-card-main')?'rackPick':activeNode.dataset?.cm?activeNode.dataset.cm.split(':')[0]:''):'';
        const ids=new Set(list.map(l=>String(l.id)));
        for(const [id,el] of [...st.cardEls])if(!ids.has(id)){el.remove();st.cardEls.delete(id);}
        // 编辑容器保持纯净，只管理当前项目的容器（系统规则模板与内置示例统一放在「模板总览」）。
        const showTpl=false;
        const builtinHTML='';
        const hasTemplates=false;
        const forceTemplates=false;
        if(!list.length&&!forceTemplates){
          forgetThumbIo();box.dataset.mode='empty';
          if(!box.querySelector('.ui-empty'))box.innerHTML=emptyBlock();
          else if(box.dataset.emptyKey!==`${all().length}|${st.group}|${st.state}|${st.extra}|${st.q}`){box.innerHTML=emptyBlock();}
          box.dataset.emptyKey=`${all().length}|${st.group}|${st.state}|${st.extra}|${st.q}`;
          st.cardEls.clear();
        }else{
          delete box.dataset.emptyKey;
          if(box.dataset.mode==='empty'||box.querySelector('.ui-empty,.cr-empty')||!box.querySelector('.cr-cards')){st.tplRenderKey='';box.innerHTML=`<section class="cr-sec cr-sec-entity" data-sec="entity"><header class="cr-sec-head"><b>实体容器</b><small data-sec-note="entity"></small></header><div class="cr-cards" data-cards="entity" role="list"></div></section><section class="cr-sec cr-sec-sys" data-sec="sys"><header class="cr-sec-head"><b>系统容器</b><small data-sec-note="sys"></small></header><div class="cr-cards" data-cards="sys" role="list"></div><div class="cr-builtin" data-sec="builtin"></div></section><section class="cr-sec cr-sec-tpl" data-sec="tpl"><header class="cr-sec-head"><b>系统交互模板</b><small>悬停预览 · 点击添加或定位系统容器</small></header><div class="cr-tpl-grid" data-cards="tpl"></div></section>`;}
          box.dataset.mode='grid';
          const entBox=box.querySelector('[data-cards="entity"]'),sysBox=box.querySelector('[data-cards="sys"]');
          const entList=list.filter(l=>!isSys(l)),sysList=list.filter(isSys);
          const secEnt=box.querySelector('[data-sec="entity"]'),secSys=box.querySelector('[data-sec="sys"]'),secBuiltin=box.querySelector('[data-sec="builtin"]'),secTpl=box.querySelector('[data-sec="tpl"]');
          if(secEnt){secEnt.hidden=!entList.length;const note=secEnt.querySelector('[data-sec-note]');if(note)note.textContent=`${entList.length} 个 · 勾选上场，双击进入独立时间轴`;}
          if(secSys){
            const showSys=!!sysList.length||!!builtinHTML;
            secSys.hidden=!showSys;
            const note=secSys.querySelector('[data-sec-note]');
            if(note)note.textContent=sysList.length?`${sysList.length} 个 · 不占时间轴，写入剧本指令`:'0 个 · 系统自带演出模板在下方，不占时间轴';
          }
          const place=(l,parent)=>{const key=String(l.id);let el=st.cardEls.get(key);if(!el){el=document.createElement('article');el.dataset.container=key;el.setAttribute('role','listitem');el.innerHTML=cardInnerHTML(l);st.cardEls.set(key,el);const art=el.querySelector('.cr-art');observeArt(art);}el.querySelector('.sw-variants')?.remove();syncCard(el,l);if(parent)parent.appendChild(el);};
          for(const l of entList)place(l,entBox);
          for(const l of sysList)place(l,sysBox);
          if(secBuiltin){
            secBuiltin.hidden=!builtinHTML;
            if(builtinHTML){if(!secBuiltin.querySelector('.cr-template-card'))secBuiltin.innerHTML=builtinHTML;}
            else if(secBuiltin.innerHTML)secBuiltin.innerHTML='';
          }
          if(secTpl){
            secTpl.hidden=!showTpl;
            const tplBox=secTpl.querySelector('[data-cards="tpl"]');
            if(!showTpl){st.tplRenderKey='';if(tplBox&&tplBox.innerHTML)tplBox.innerHTML='';}
            else if(SP()&&RackHall){
              const panels=SP().list(),activeIds=new Set(st.systems.map(s=>s.panel?.id).filter(Boolean));
              const key=panels.map(p=>p.id).join('|')+'#'+[...activeIds].sort().join(',');
              if(tplBox&&st.tplRenderKey!==key){st.tplRenderKey=key;tplBox.innerHTML=panels.map(p=>RackHall.templateCardHTML(p,{esc,active:activeIds.has(p.id)})).join('');}
            }
          }
        }
        // 恢复卡片焦点（保持节点引用，不重建卡片）
        if(activeCard&&st.cardEls.has(String(activeCard))){
          const target=st.cardEls.get(String(activeCard));
          if(activeRole==='rackPick'||!activeRole)target.querySelector('.cr-card-main')?.focus({preventScroll:true});
          else target.querySelector('.cr-card-main')?.focus({preventScroll:true});
        }
        renderDetails(cur);
        decorate?.();
        chromeUI();
        // 在所有会改变卡片高度的装饰（差分条等）完成后再恢复滚动位置，避免滚动锚定跳动。
        if(st.gridScroll!=null&&Math.abs(box.scrollTop-st.gridScroll)>0.5){box.scrollTop=st.gridScroll;}
        if(st.gridScroll!=null)requestAnimationFrame(()=>{if(box.isConnected&&Math.abs(box.scrollTop-st.gridScroll)>0.5)box.scrollTop=st.gridScroll;});
        schedulePreview();
      }
      /* ---------- 右侧属性面板 ---------- */

    return { previewHTML, thumbObserver, paintThumb, observeArt, forgetThumbIo, cardChips, artKey, cardInnerHTML, syncCard, emptyBlock, cards };
  }

  MW.Features.Composer.createContainersCards = createContainersCards;
})();
