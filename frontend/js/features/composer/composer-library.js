/* Layer: feature (composer)
 * Responsibility: Composer status sync, menu/toolbar rendering, slot tree, library/effect lists, and local/adjustment effect stack helpers.
 * Depends on: injected ctx from composer.js controller.
 * Exposes: MW.Features.Composer.createComposerLibrary(ctx) -> { sync, sourceVersion, fromTemplate, originLabel, renderMenuBar, toolbar, slotThumb, charOfSlot, slotTreeHTML, library, effectList, localEffects, isEmptyAdjustLayer, fxStackOf, adjustmentStack }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createComposerLibrary(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, AePanels, E, PT, aeGraph, btn, current, defs,
      desk, displayTime, fxExpanded, fxFolded, hasKey, ico, icon, isSolidLayer,
      layout, libClosed, mark, motion, now, onStage, opts, root,
      timePos, adapted, draftText, fmtTime, key, paintLink, propsTools, renderTabs,
      renderToolstrip,
      $,
      S, esc,
    } = ctx;

    function sync(){
      if(!st.active||st.page==='rack'||st.page==='templates'||!$('#cmClock'))return;
      mark();
      const clockEl=$('#cmClock');const clockHTML=`<b class="cm-clock-cur">${esc(fmtTime(st.head))}</b><span class="cm-clock-total">/ ${esc(fmtTime(st.doc.n))}</span>`;
      if(clockEl&&clockEl.innerHTML!==clockHTML)clockEl.innerHTML=clockHTML;
      const speedSel=$('#cmPlaySpeed');if(speedSel&&speedSel.value!==String(st.playSpeed))speedSel.value=String(st.playSpeed);
      const resSel=$('#cmPreviewRes');if(resSel&&resSel.value!==String(st.previewRes))resSel.value=String(st.previewRes);
      const tfBtn=$('#cmTimeFmtBtn');if(tfBtn)tfBtn.textContent=st.timeFmt==='tc'?'时间码':st.timeFmt==='frame'?'帧号':'秒';
      $('#cmFrame').value=now();$('#cmFrame').max=st.doc.n-1;if($('#cmPlay').dataset.play!==String(st.playing)){$('#cmPlay').dataset.play=st.playing;$('#cmPlay').innerHTML=icon(st.playing?'pause':'play');}$('#cmPlay').title=st.playing?'暂停':'播放 · 空格';
      $('#cmPlay').setAttribute('aria-label',st.playing?'暂停':'播放');
      const recBtn=$('#cmRecord');
      if(recBtn){const on=!!st.rec;if(recBtn.dataset.rec!==String(on))recBtn.dataset.rec=String(on);recBtn.setAttribute('aria-pressed',String(on));recBtn.setAttribute('aria-label',on?'停止录制关键帧':'开始录制关键帧');recBtn.title=on?`停止录制关键帧（已捕捉 ${st.rec.uniq.size} 点 · 播放结束或按 Esc 停止）`:'录制关键帧：从当前帧开始播放，直接在预览窗口拖动元件，自动写成关键帧并精简';}
      const needleLeft=`calc(var(--cm-label) + 10px + (100% - var(--cm-label) - 20px) * ${timePos(st.head)/100})`;
      const needleEl=$('#cmNeedle');if(needleEl)needleEl.style.left=needleLeft;
      const scrubGrip=$('#cmScrubGrip');if(scrubGrip)scrubGrip.style.left=needleLeft;
      const scrubTip=$('#cmScrubTip');if(scrubTip)scrubTip.textContent=`${displayTime(st.head)}s · 第 ${now()} 帧`;
      aeGraph?.syncNeedle($('#cmGraphPane'),st.doc,now());
      const l=current();if(l){
        const k=E.pose(l,st.head);
        for(const el of root.querySelectorAll('[data-pose]'))if(document.activeElement!==el)el.value=el.dataset.pose==='e'?k.e:Math.round(k[el.dataset.pose]*100)/100;
        for(const el of root.querySelectorAll('[data-param]'))if(k.v?.[el.dataset.param]!=null&&document.activeElement!==el)el.value=+k.v[el.dataset.param].toFixed(3);
        for(const el of root.querySelectorAll('[data-fx-param]')){
          if(document.activeElement===el)continue;
          const [fid,key]=String(el.dataset.fxParam).split(':');const f=st.doc.layers.find(x=>x.id===+fid);if(!f)continue;
          if(el.hasAttribute('data-scrub')){el.value=Math.round(AePanels.effectValue(f,key,st.head,E)*1000)/1000;const sl=el.closest('.cm-fx-numwrap')?.querySelector('input[data-fx-slider]');if(sl&&document.activeElement!==sl)sl.value=el.value;}
          else if(el.tagName==='SELECT')el.value=f.p?.[key]??'';
          else el.value=f.p?.[key]??'';
        }
        for(const el of root.querySelectorAll('[data-fx-anim]')){
          const [fid,key]=String(el.dataset.fxAnim).split(':');const f=st.doc.layers.find(x=>x.id===+fid);
          const on=!!(f&&AePanels.hasParamAnim(f,key,PT));el.classList.toggle('on',on);el.setAttribute('aria-pressed',String(on));
        }
        for(const el of root.querySelectorAll('[data-track-input]')){
          if(document.activeElement===el)continue;
          const owner=st.doc.layers.find(x=>x.id===+el.dataset.owner),tr=propsTools().parseToken(el.dataset.token);
          if(!owner||!tr)continue;
          const desc=tr.kind==='prop'?{kind:'prop',owner,prop:tr.prop}:{kind:'param',owner,paramKey:tr.paramKey};
          el.value=Math.round(propsTools().valueOf(desc,st.head)*100)/100;
          const row=el.closest('.cm-prop-row'),sw=row?.querySelector('.cm-stopwatch');
          const times=propsTools().keyTimes(desc),at=now();
          if(sw){const on=propsTools().isAnimated(desc);sw.classList.toggle('on',on);sw.classList.toggle('at',times.some(t=>t===at));sw.setAttribute('aria-pressed',String(on));}
          const prevBtn=row?.querySelector('.cm-prop-prev'),nextBtn=row?.querySelector('.cm-prop-next');
          if(prevBtn)prevBtn.disabled=!!owner.lock||![...times].some(t=>t<at);
          if(nextBtn)nextBtn.disabled=!!owner.lock||!times.some(t=>t>at);
          const keyBtn=row?.querySelector('.cm-prop-key');
          if(keyBtn){const hereKey=times.some(t=>t===at);keyBtn.classList.toggle('at',hereKey);keyBtn.setAttribute('aria-pressed',String(hereKey));keyBtn.title=hereKey?'移除当前帧关键帧（不动数值）':'在当前帧添加关键帧（不动数值也能打第 2 个点）';const useEl=keyBtn.querySelector('use');if(useEl)useEl.setAttribute('href',hereKey?'#i-keyframe':'#i-keyframe-hollow');}
        }
        const count=$('#cmKeyCount');if(count)count.textContent=l.keys.length+' 个';
        $('#cmKeyBtn')?.classList.toggle('on',hasKey(l));
        const flip=E.flipState(l,st.head);
        for(const [cmd,on] of [['flip',flip.x],['flipY',flip.y]]){const button=$(`[data-cm="${cmd}"]`);if(button){button.classList.toggle('on',on);button.setAttribute('aria-pressed',String(on));}}
        const removeFlip=$('[data-cm="delFlip"]');if(removeFlip)removeFlip.disabled=!l.flipKeys?.some(k=>k.t===now());
        root.querySelectorAll('[data-flip-key]').forEach(el=>el.classList.toggle('at',+el.dataset.flipKey===now()&&+el.dataset.id===st.selected));
        root.querySelectorAll('[data-key]').forEach(el=>el.classList.toggle('at',+el.dataset.key===now()&&+el.dataset.id===st.selected));
      }
      root.querySelectorAll('.sw-beat-label,.sw-beat').forEach(el=>el.classList.toggle('at',+el.dataset.beatFrame===now()));
    }
    function sourceVersion(line){
      return MW.Shared.fnv1a(line).toString(16).padStart(8,'0');
    }
    function fromTemplate(item){
      const d=adapted(item.line);d.extra.模板来源={编号:item.id,名称:item.name,版本:sourceVersion(item.line)};return d;
    }
    function originLabel(){
      const src=st.doc.extra?.模板来源;if(!src?.编号)return '';
      const current=st.templates.find(t=>t.id===src.编号),status=!current?'原模板不在本机':sourceVersion(current.line)===src.版本?'独立快照':'原模板已更新，当前实例保留原状';
      return `<p title="${esc(String(src.编号))}">来源 ${esc(String(src.名称))} · ${esc(String(src.版本))} · ${status}</p>`;
    }
    function renderMenuBar(){const mb=$('#cmMenuBar');if(!mb||!st.aeMenu)return;mb.innerHTML=st.aeMenu.html();st.aeMenu.bind(mb);}
    function toolbar(){
      layout.close();if(st.page!=='edit')layout.reset();
      const encoded=draftText(st.doc),clean=st.savedState===encoded;
      const tab=st.page==='hub'?'演出台首页':st.page==='templates'?'模板总览':st.page==='rack'?'编辑容器':'演出编辑';
      const nav= S.mode==='stage'
        ? [['演出台首页','page:hub'],['编辑容器','page:rack'],['模板总览','page:templates'],['演出编辑','tab:效果预设']].map(([label,act])=>btn(act,label,'',tab===label?'on':'')).join('')
        : btn('page:script','返回剧本','book-open-text')+btn('page:hub','演出台首页','sparkle',st.page==='hub'?'on':'')+btn('page:rack','编辑容器','boxes',st.page==='rack'?'on':'')+btn('page:edit','编辑演出','film',st.page==='edit'?'on':'');
      $('#cmHead').innerHTML=`<div class="cm-mode" role="group" aria-label="演出台页面">${nav}</div>
        <input id="cmTitle" maxlength="72" aria-label="模板名称" value="${esc(st.doc.name)}" title="修改模板名称"><span class="cm-state" data-state="${clean?(st.selectedTemplate?'saved':st.instance?'linked':'draft'):'dirty'}" title="${clean?(st.instance?'当前演出独立编辑，点击应用后才更新原剧本':'草稿已保存或未修改'):'当前草稿有未保存修改'}">${clean?(st.selectedTemplate?'已保存':st.instance?'剧本实例':'草稿'):'有修改'}</span>
        <button id="cmIssue" type="button" hidden></button><label class="cm-duration">${icon('clock')}<input id="cmDuration" type="number" step="0.1" min="0.1" max="600" value="${displayTime(st.doc.n)}" title="调整时长，可选择整体缩放、延长末尾或固定碰撞点">秒</label>
        <span class="grow"></span>${layout.group('cmCreateMore','新建与工具',btn('new','新建演出','plus')+btn('recipes','组合模板','sparkle')+btn('dialogue','多人互动','duet')+btn('battleLog',st.doc.layers.some(l=>l.extra?.battleLog)?'编辑战斗日志':'战斗剧本','film'))}${btn('save',st.selectedTemplate?'更新模板':'保存模板','save','','保存全部容器、候场素材和动作')}${st.selectedTemplate?btn('saveAs','另存为'):''}
        ${st.instance?btn('update',`应用修改到剧本`,'check','primary'):''}${btn('apply',st.instance?'插入副本':'应用到剧本','send',st.instance?'':'primary',`只插入上场内容，放在第 ${S.selection.line||1} 行之后。候场内容请另存模板`)} `;
      MW.$('#undoBtn').disabled=!st.undoStack.length;MW.$('#redoBtn').disabled=!st.redoStack.length;paintLink();
      if(encoded==null)desk.diagnose('校验未通过');else if(st.draftWarning)desk.check();
      renderMenuBar();renderTabs();renderToolstrip();
    }
    const typeHints={场景:'背景与布景',角色:'替换人物',常驻立绘:'独立图片',视频:'叠加短片',文字:'标题和字幕',效果:'预设库'};
    function slotThumb(l){
      if(isSolidLayer(l))return `<span class="cm-slot-thumb cm-slot-solid" style="background:${esc(l.src)}" title="纯色 ${esc(l.src)}"></span>`;
      const src=MW.S.summary?.mediaAssets?.[l.src]||l.src||'';
      const safe=src&&!/^(?:https?:|data:|blob:|\/\/)/i.test(src)&&!/^(?:bg:|black$|white$|void$)/.test(src);
      if(safe){const url=MW.assetURL(String(src).replace(/^char:/,''));if(url)return `<span class="cm-slot-thumb"><img src="${esc(url)}" alt="" loading="lazy" onerror="this.style.display='none'"></span>`;}
      return `<span class="cm-slot-thumb">${icon(ico[l.type]||'box')}</span>`;
    }
    function charOfSlot(l){
      const m=MW.S.summary||{},src=String(l.src||'').replace(/^char:/,'');
      for(const c of m.characters||[]){
        const paths=[c.portrait,c.portraits?.default,...Object.values(c.portraits||{}),m.mediaAssets?.[c.animation]].filter(Boolean).map(String);
        if(paths.some(p=>p===l.src||p===src||p.replace(/^char:/,'')===src))return c.name;
      }
      const named=(m.characters||[]).find(c=>l.name&&l.name.startsWith(c.name));
      if(named)return named.name;
      return (l.name||'角色').replace(/\s*容器.*$/,'')||'角色';
    }
    function slotTreeHTML(slots){
      const branches=[];
      const roleMap=new Map();
      for(const l of slots){
        if(['角色','常驻立绘'].includes(l.type)){
          const name=charOfSlot(l);
          if(!roleMap.has(name))roleMap.set(name,[]);
          roleMap.get(name).push(l);
        }
      }
      if(roleMap.size){
        const kids=[...roleMap.entries()].map(([name,items])=>{
          const key='char:'+name,open=!libClosed.has(key);
          const rows=items.map(l=>`<button type="button" class="cm-slot cm-slot-child ${l.id===st.selected?'on':''}" data-cm="slot:${l.id}" draggable="true" data-slot-drag="${l.id}" title="${esc(l.name)} · 可拖到画布或时间轴">${slotThumb(l)}<span>${esc(l.name)}<small>${esc(l.type==='常驻立绘'?'常驻立绘':'角色立绘')}${l.off?' · 候场':''}</small></span></button>`).join('');
          return `<div class="cm-tree-branch"><button type="button" class="cm-tree-head" data-cm="libBranch:${esc(key)}" aria-expanded="${open}"><span class="cm-tree-arrow">${open?'▾':'▸'}</span>${items[0]?slotThumb(items[0]):icon('user')}<b>${esc(name)}</b><small>${items.length}</small></button><div class="cm-tree-kids"${open?'':' hidden'}>${rows}</div></div>`;
        }).join('');
        const key='roles',open=!libClosed.has(key);
        branches.push(`<div class="cm-tree-group"><button type="button" class="cm-tree-head cm-tree-root" data-cm="libBranch:${key}" aria-expanded="${open}"><span class="cm-tree-arrow">${open?'▾':'▸'}</span><b>角色总立绘</b><small>${roleMap.size} 人</small></button><div class="cm-tree-kids"${open?'':' hidden'}>${kids}</div></div>`);
      }
      const others=slots.filter(l=>!['角色','常驻立绘'].includes(l.type));
      for(const type of ['场景','文字','视频','音效']){
        const items=others.filter(l=>l.type===type);if(!items.length)continue;
        const key='type:'+type,open=!libClosed.has(key);
        const rows=items.map(l=>`<button type="button" class="cm-slot cm-slot-child ${l.id===st.selected?'on':''}" data-cm="slot:${l.id}" draggable="true" data-slot-drag="${l.id}" title="${esc(l.name)} · 可拖到画布或时间轴">${slotThumb(l)}<span>${esc(l.name)}<small>${esc(l.type)}${l.off?' · 候场':''}</small></span></button>`).join('');
        branches.push(`<div class="cm-tree-group"><button type="button" class="cm-tree-head cm-tree-root" data-cm="libBranch:${esc(key)}" aria-expanded="${open}"><span class="cm-tree-arrow">${open?'▾':'▸'}</span><b>${esc(type)}</b><small>${items.length}</small></button><div class="cm-tree-kids"${open?'':' hidden'}>${rows}</div></div>`);
      }
      return branches.join('');
    }
    function library(){
      const left=$('#cmLibrary'), scroll=left.querySelector('.cm-list')?.scrollTop||0;
      const tabs=[['效果预设','效果和预设'],['素材','素材箱'],['容器','容器']];
      const activeTab=st.group==='图层'?'容器':st.group;
      const menu=`<div class="cm-tabs">${tabs.map(([k,label])=>btn('libTab:'+k,label,'',activeTab===k?'on':'')).join('')}</div>`;
      if(activeTab==='素材'){
        const binHTML=st.mediaBin?(st.mediaBin.assetsHTML?st.mediaBin.assetsHTML(st.binFilter,{doc:st.doc}):st.mediaBin.html(st.binFilter,{doc:st.doc})):'';
        left.innerHTML=menu+`<div class="cm-list cm-bin-only">${motion.coaching()}${binHTML}</div>`;
      }else if(activeTab==='容器'){
        const slots=onStage().filter(MW.Containers.isSlot);
        const ctrHTML=st.mediaBin?(st.mediaBin.containersHTML?st.mediaBin.containersHTML(st.binFilter):st.mediaBin.html(st.binFilter,{doc:st.doc})):'';
        left.innerHTML=menu+`<div class="cm-list">${ctrHTML}<div class="cm-intro"><b>${icon('boxes')}上场容器 · ${slots.length}</b>${S.mode==='stage'?'':btn('page:rack','管理','sliders-horizontal')}</div>
          <div class="cm-slot-tree">${slotTreeHTML(slots)||'<p>还没有上场的容器，可在上方新建或到容器设置挑选。</p>'}</div>
          ${S.mode==='stage'?'':btn('page:rack','添加或勾选容器','plus','cm-wide')}${slots.some(l=>l.type==='角色'||l.type==='常驻立绘')?btn('recast','换角与对齐','user','cm-wide'):''}
          ${st.instance?btn('detach','转为独立草稿','copy','cm-wide','停止与这行联动，后续调整不会改动剧本'):''}
          <h3>从示例开始</h3><button class="cm-battle" data-cm="battle"><span>战斗模板：对碰</span><small>双角色 · 两次碰撞 · 视频特效</small>${icon('chevron-right')}</button>
          <p class="cm-guide" title="拖动容器到时间轴上/中/下方；双击片段选素材">拖动到时间轴；双击片段改素材</p></div>`;
      }else if(st.aeFxPanel){
        left.innerHTML=menu+st.aeFxPanel.toolbarHTML(st.filter,st.section)+`<div class="cm-list cm-fxp-tree" id="cmEffects"></div>`;
        if(MW.Features.Composer.openParticlePicker)left.querySelector('.cm-fxp-headbar')?.insertAdjacentHTML('beforeend',btn('particlePicker','粒子预览','sparkle','cm-particle-open','先试播粒子天气，再添加为独立图层'));
        effectList();
      }else{
        left.innerHTML=menu+`<div class="cm-filter"><input id="cmSearch" placeholder="搜索名称或指令…" aria-label="搜索效果" value="${esc(st.filter)}"><select id="cmGroup" aria-label="分类">${opts(['全部',...cat.groups.filter(g=>!['video','flow'].includes(g.id)).map(g=>[g.id,g.name]),'变换预设','我的预设'],st.section)}</select></div>${btn('quick','单句效果与指令','wand','cm-wide')}<div class="cm-list" id="cmEffects"></div>`;effectList();
      }
      const listEl=$('.cm-list');if(listEl)listEl.scrollTop=scroll;
    }
    function effectList(){
      const host=$('#cmEffects');if(!host)return;
      if(st.aeFxPanel){
        host.innerHTML=st.aeFxPanel.html(st.filter,st.section);
        MW.Cine.swatches(host);
        return;
      }
      const groups=st.cat.groups.filter(g=>!['video','flow'].includes(g.id)&&(st.section==='全部'||st.section===g.id));
      const motionHTML=AePanels?`<h3>动作预设 <small>${AePanels.motionPresets.length}</small></h3><div class="cm-presets cm-motion-presets">${AePanels.motionPresets.map(p=>`<button type="button" data-cm="motionPreset:${p.id}" title="${esc(p.desc)} · 应用到当前选中图层"><svg aria-hidden="true"><use href="#i-${esc(p.icon)}"/></svg><span>${esc(p.name)}</span></button>`).join('')}</div>`:'';
      const flipWords='水平翻转 垂直翻转 翻转 镜像 flip flipx flipy'.toLowerCase();
      const flipHit=!st.filter.trim()||flipWords.includes(st.filter.trim().toLowerCase())||'水平翻转'.includes(st.filter.trim())||'垂直翻转'.includes(st.filter.trim());
      const flipHTML=(st.section==='全部'||st.section==='变换预设')&&flipHit?`<h3>变换预设 <small>2</small></h3><div class="cm-presets cm-flip-presets"><button type="button" data-cm="fx:transform.flipX" data-preset-drag="transform.flipX" draggable="true" title="新增独立特效图层：水平镜像下方全部画面，可单独启停/排序/裁剪区间">水平翻转</button><button type="button" data-cm="fx:transform.flipY" data-preset-drag="transform.flipY" draggable="true" title="新增独立特效图层：垂直镜像下方全部画面，可单独启停/排序/裁剪区间">垂直翻转</button></div>`:'';
      const hit=e=>`${e.name} ${e.id} ${e.doc} ${e.sample||''} ${e.tag==='cine'?'光影卷':''}`.toLowerCase().includes(st.filter.trim().toLowerCase());
      const list=groups.filter(g=>st.section==='全部'||st.section===g.id).map(g=>{
        const choices=st.cat.effects.filter(e=>e.group===g.id&&!['reset','clear','stop'].includes(e.kind)&&hit(e));
        if(g.id.startsWith('cine')&&choices.length)return `<h3>${g.name} <small>${choices.length}</small></h3><div class="cm-presets sw-cine">${choices.map(e=>`<button type="button" data-cm="fx:${e.id}" title="${esc(e.doc)}"><canvas width="256" height="144" data-cine="${e.id}" aria-hidden="true"></canvas><span>${esc(e.name)}</span></button>`).join('')}</div>`;
        return choices.length?`<h3>${esc(g.name)} <small>${choices.length}</small></h3><div class="cm-presets">${choices.map(e=>`<button type="button" data-cm="fx:${esc(e.id)}" data-preset-drag="${esc(e.id)}" draggable="true" title="${esc(MW.CommandZh.help(e.doc))}">${esc(e.name)}</button>`).join('')}</div>`:'';
      });
      if(['我的预设','全部'].includes(st.section)){
        const presetRows=st.cat.items.map((e,i)=>({e,i})).filter(({e})=>e.kind==='preset'&&hit(e)&&defs.has(e.effectId));
        const builtin=presetRows.filter(({e})=>e.builtIn).map(({e,i})=>btn('mine:'+i,esc(e.name))).join('');
        const mine=presetRows.filter(({e})=>!e.builtIn).map(({e,i})=>btn('mine:'+i,esc(e.name))).join('');
        const pheads=[builtin?`<h3>内置预设</h3><div class="cm-presets">${builtin}</div>`:'',mine?`<h3>我的预设</h3><div class="cm-presets">${mine}</div>`:''].join('');
        if(pheads)list.unshift(pheads);
      }
      const top=(st.section!=='我的预设'?flipHTML:'')+(st.section==='全部'&&!st.filter.trim()?motionHTML:'');
      $('#cmEffects').innerHTML=top+(list.join('')||(top?'':'<p>没有找到匹配的预设。</p>'));MW.Cine.swatches($('#cmEffects'));
    }
    // 列表直接引用图层。排序只交换同一目标的局部处理项，不动其他角色。
    function localEffects(target){
      return st.doc.layers.filter(f=>f.type==='效果' && f.target===target && !f.off && !f.fx.startsWith('act.') && !['camera.focus','fx.mask'].includes(f.fx));
    }
    const ADJ_NEUTRAL={hue:0,saturation:100,exposure:0,contrast:100,blur:0,glow:0};
    function isEmptyAdjustLayer(l){
      if(!l||l.type!=='效果'||l.fx!=='adjust.layer')return false;
      const p=l.p||{};
      for(const [k,def] of Object.entries(ADJ_NEUTRAL)){
        if(p[k]!=null&&p[k]!==''&&Math.abs((+p[k])-def)>0.001)return false;
      }
      for(const kf of (l.keys||[]))if(kf?.v&&Object.keys(kf.v).length)return false;
      if(PT&&PT.hasAny&&PT.hasAny(l))return false;
      return true;
    }
    function fxStackOf(l){
      const isAdj=l.type==='效果'&&l.fx==='adjust.layer';
      const owner=isAdj?l:(l.type==='效果'?(st.doc.layers.find(x=>x.id===l.target)||l):l);
      if(!owner||owner.type==='音效')return {isAdj,owner,stack:[]};
      const stack=localEffects(owner.id).filter(f=>f!==l);
      if(l.type==='效果'&&!isEmptyAdjustLayer(l))stack.unshift(l);
      return {isAdj,owner,stack};
    }
    function adjustmentStack(l){
      const {isAdj,owner,stack}=fxStackOf(l);
      if(!owner||owner.type==='音效')return `<p class="cm-fx-empty">音效图层无画面特效</p><div class="cm-fx-empty-cta">${btn('inspTab:props','前往「图层属性」调整音量/倍速','sliders-horizontal')}</div>`;
      const ebtn=(act,label,id='',cls='',tip='',dis=false)=>{const html=btn(act,label,id,cls,tip);return dis?html.replace('<button type="button"','<button type="button" disabled'):html;};
      const cards=stack.map(f=>{
        const primary=f===l;
        const open=primary?!fxFolded.has(f.id):fxExpanded.has(f.id);
        return AePanels?AePanels.effectCardHTML(f,{defs,E,PT,head:now(),open,primary,selected:primary,esc,icon,btn:ebtn}):'';
      }).join('');
      const quickMenu=Array.from(MW.Cine.adjustments.values(),d=>`<button type="button" role="menuitem" data-cm="adjust:${esc(d.id)}" title="${esc(d.doc)}">＋ ${esc(d.name)}</button>`).join('');
      const compName=st.doc.name||'主合成';
      return `<section class="cm-stack cm-fx-only">
        <div class="cm-fx-headbar">
          <span class="cm-fx-crumb" title="${esc(compName)} · ${esc(owner.name)}">${esc(compName)} · <b>${esc(owner.name)}</b></span>
          <button type="button" class="cm-fx-iconbtn" data-cm="addFxMenu" title="添加效果" aria-label="添加效果">${icon('plus')}</button>
          <details class="cm-fx-menu">
            <summary class="cm-fx-iconbtn" title="特效控件菜单（调整图层 / 预设 / 快捷调色 / 重置）" aria-label="特效控件菜单">≡</summary>
            <div class="cm-fx-menu-pop" role="menu">
              ${isAdj?'':`<button type="button" role="menuitem" data-cm="adjustLayer">◐ 添加调整图层</button>`}
              <button type="button" role="menuitem" data-cm="saveAnimPreset">${icon('save')}存为动画预设</button>
              ${stack.length?`<button type="button" role="menuitem" data-cm="resetAllFx:${owner.id}">重置全部特效</button>`:''}
              <hr>
              ${quickMenu}
              <button type="button" role="menuitem" data-cm="memoryStack">＋ 回忆色调（调整图层）</button>
            </div>
          </details>
        </div>
        <div class="cm-fx-cards" data-owner="${owner.id}">${cards||(isAdj?'<p class="cm-fx-empty">调整图层暂无效果 · 从右侧「效果和预设」添加或点&nbsp;+</p>':'<div class="cm-steps"><b>还没有添加特效</b><p>位置、缩放和透明度在时间轴的「变换」里。把模糊或发光预设拖到图层后，特效参数会出现在这里。</p></div>')}</div>
      </section>`;
    }

    return { sync, sourceVersion, fromTemplate, originLabel, renderMenuBar, toolbar, slotThumb, charOfSlot, slotTreeHTML, library, effectList, localEffects, isEmptyAdjustLayer, fxStackOf, adjustmentStack };
  }

  MW.Features.Composer.createComposerLibrary = createComposerLibrary;
})();
