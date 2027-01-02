/* Layer: feature (composer)
 * Responsibility: Container rack quick/full/system details inspector, live stage preview canvas, and keyframe quick inputs.
 * Depends on: injected ctx from containers.js controller.
 * Exposes: MW.Features.Composer.createContainersDetails(ctx) -> { sourcePalette, quickDetails, details, previewFrame, sysField, sysMeta, sysDetails, updateSys, write, syncBinding, picker, previewDoc, paintStagePreview, schedulePreview, ensureKey, findKey, updateQuickInputs, markDirtyUI, bindPreview, renderDetails, countsUI }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  function createContainersDetails(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      st, E, SP, btn, byId, change, decorate, doc,
      icon, opts, root, select, slots, sources, addMissing,
      cards, chromeUI, forgetThumbIo, isMissing, label, refCount, stats, syncCard,
      templateRefCount,
      $, SYS, SYS_ID, isSys,
      esc, clamp,
    } = ctx;

      function sourcePalette(l){
        if(isSys(l)||['文字','音效'].includes(l.type))return '';
        const choices=sources(l.type);
        if(!choices.length)return '';
        const cur=l.src;
        return `<div class="cr-source-palette" aria-label="素材库快捷替换，可拖到其他容器卡片上">
          <div class="cr-source-head"><span>快捷素材</span><small>点击替换 · 可拖到卡片</small></div>
          <div class="cr-source-chips">${choices.slice(0,24).map(([src,name])=>`<button type="button" class="cr-src-chip ${src===cur?'on':''}" draggable="true" data-cr-src="${esc(src)}" data-cr-type="${esc(l.type)}" title="${esc(name||src)} · 拖动到其他容器卡片可替换">${esc(String(name||src).split(' · ')[0].slice(0,18))}</button>`).join('')}</div>
          ${choices.length>24?`<p class="cr-source-more">还有 ${choices.length-24} 个素材，可在上面的载体下拉框里选择。</p>`:''}
        </div>`;
      }
      function quickDetails(l,frame){
        const p=E.pose(l,frame),vid=l.type==='视频',audio=l.type==='音效';
        const lock=l.lock?'disabled':'';
        return `<section class="cr-props cr-quick">
          <div class="cr-sec-head"><h4>快捷属性 <small>第 ${frame} 帧</small></h4><small>改动会记录为关键帧</small></div>
          <div class="cr-quick-grid">
            <label class="cr-quick-field"><span>位置 X <small>px</small></span><input type="number" data-cr-quick="x" value="${Math.round(p.x)}" min="-9999" max="9999" step="1" ${lock}></label>
            <label class="cr-quick-field"><span>位置 Y <small>px</small></span><input type="number" data-cr-quick="y" value="${Math.round(p.y)}" min="-9999" max="9999" step="1" ${lock}></label>
            <label class="cr-quick-field"><span>缩放 <small>%</small></span><input type="number" data-cr-quick="s" value="${Math.round(p.s)}" min="5" max="500" step="1" ${lock}></label>
            <label class="cr-quick-field"><span>旋转 <small>°</small></span><input type="number" data-cr-quick="r" value="${Math.round(p.r*10)/10}" min="-3600" max="3600" step="1" ${lock}></label>
            <label class="cr-quick-field"><span>不透明度 <small>%</small></span><input type="number" data-cr-quick="o" value="${Math.round(p.o)}" min="0" max="100" step="1" ${lock}></label>
            ${vid?`<label class="cr-quick-field"><span>音量 <small>%</small></span><input type="number" data-cr-quick="param:volume" value="${esc(l.p?.volume??0)}" min="0" max="100" step="1" ${lock}></label>
              <label class="cr-quick-field"><span>倍速</span><input type="number" data-cr-quick="param:rate" value="${esc(l.p?.rate??1)}" min="0.25" max="4" step="0.05" ${lock}></label>
              <label class="cr-quick-field"><span>循环</span><select data-cr-quick="param:loop" ${lock}>${opts([['0','不循环'],['1','循环']],l.p?.loop??'0')}</select></label>`:''}
            ${audio?`<label class="cr-quick-field"><span>音量 <small>%</small></span><input type="number" data-cr-quick="param:volume" value="${esc(l.p?.volume??75)}" min="0" max="100" step="1" ${lock}></label>
              <label class="cr-quick-field"><span>倍速</span><input type="number" data-cr-quick="param:rate" value="${esc(l.p?.rate??1)}" min="0.25" max="4" step="0.05" ${lock}></label>
              <label class="cr-quick-field"><span>循环</span><select data-cr-quick="param:loop" ${lock}>${opts([['0','不循环'],['1','循环']],l.p?.loop??'0')}</select></label>`:''}
          </div>
          <div class="cr-layer-ops">
            <button type="button" data-cm="rackLayerUp" title="上移一层" ${lock}>${icon('arrow-up')}上移一层</button>
            <button type="button" data-cm="rackLayerDown" title="下移一层" ${lock}>${icon('arrow-down')}下移一层</button>
            <button type="button" data-cm="rackLocateFrame" title="把播放头移到容器起点">${icon('crosshair')}定位帧</button>
          </div>
        </section>`;
      }
      function details(l){
        if(!l)return `<div class="ui-state ui-empty cr-detail-empty" role="status"><span class="ui-state-icon">${icon('mouse-pointer')}</span><b class="ui-state-title">还没有选中容器</b><p class="ui-state-text">从左边添加，或点选中间任意素材卡查看属性。</p></div>`;
        if(isSys(l))return sysDetails(l);
        const choices=sources(l.type);if(!choices.some(a=>a[0]===l.src))choices.unshift([l.src,label(l)]);
        const frame=previewFrame(l),type=l.type,ref=refCount(l),miss=isMissing(l);
        return `<div class="cr-prophead"><b>容器属性</b><span class="cr-card-state" data-cr-detail-state>${l.off?'候场':'上场'} · ${type}</span><span class="grow"></span>${btn('rackDuplicate','','copy','','复制这个容器')}${btn('rackDelete','','trash','','移除容器')}</div>
          ${miss?`<div class="cr-missing-alert" role="alert">${icon('warning')}<span>素材缺失：舞台和导出里不会显示这个容器。请从电脑选择文件重新定位。</span><button type="button" class="mini" data-cm="rackRelink:${l.id}">${icon('folder-search')}重新定位</button></div>`:''}
          <div class="cr-stage-preview">
            <div class="cr-preview-head"><span>舞台即时预览</span><span class="cr-preview-meta" data-cr-preview-meta>第 ${frame} 帧${l.off?' · 候场临时显示':''}</span></div>
            <div class="cr-preview-wrap"><canvas id="crPreviewCanvas" width="1920" height="1080" aria-label="当前容器在舞台上的预览，拖动调整位置，滚轮缩放"></canvas><span class="cr-preview-hint">${l.lock?'容器已锁定，先在时间轴解锁':'拖动移动 · 滚轮缩放'}</span></div>
            <div class="cr-preview-bar"><span>${l.lock?'已锁定':'拖动调整位置 · 90% 安全区'}</span><span class="grow"></span><button type="button" class="mini" data-cm="rackLocateFrame" title="把播放头移到容器当前帧">${icon('crosshair')}同步帧</button></div>
          </div>
          <label>容器名称<input id="crName" value="${esc(l.name)}" maxlength="54" ${l.lock?'disabled':''} autocomplete="off"></label>
          <label>${type==='文字'?'文字内容':'素材载体'}${type==='文字'?`<input id="crSource" value="${esc(l.src)}" ${l.lock?'disabled':''}>`:`<select id="crSource" ${l.lock?'disabled':''}>${opts(choices,l.src)}</select>`}</label>
          ${['文字','音效'].includes(type)?'':btn('rackUpload',type==='视频'?'从电脑选择视频':'从电脑选择图片','upload','cr-load')}
          ${sourcePalette(l)}
          ${['文字','音效'].includes(type)?'':`<p class="cr-refcount" data-cr-ref>${ref?`当前素材还被另外 <b>${ref}</b> 个容器引用；替换时可选择只换当前或全部一起换`:'仅当前容器使用此素材；替换时可选择是否同步其他引用'}</p>`}
          <label class="cr-check"><input type="checkbox" data-use="${l.id}" ${l.off?'':'checked'}>加入演出</label>
          ${quickDetails(l,frame)}
          <p class="cr-keynote">${l.lock?'容器已锁定，可在时间轴解锁。':`已保留 ${l.keys?.length||0} 个关键帧；取消勾选只候场，不删除动作。`}${templateRefCount(l)?` · 被 ${templateRefCount(l)} 个模板引用`:''}</p>
          <div class="cr-detail-actions">${btn('rackNewFrom:'+l.id,'以此新建演出','plus','primary')}${l.off?'':btn('rackEdit','到演出台精调','sliders-horizontal')}</div>`;
      }
      function previewFrame(l){
        if(!l||isSys(l))return 0;
        const d=doc(),h=clamp(Math.round(Number(MW.Composer?.head)||0),0,Math.max(0,d.n-1));
        return (h>=l.a&&h<l.b)?h:clamp(l.a,0,Math.max(0,d.n-1));
      }
      /* ---------- 系统容器详情 ---------- */
      const charOptions=()=>(MW.S.summary?.characters||[]).map(c=>[c.name,c.name]).filter((o,i,a)=>a.findIndex(x=>x[0]===o[0])===i);
      function sysField(l,p){
        const v=l.p[p.key],title=` title="${esc(p.doc||'')}"`;
        let input='';
        if(p.type==='enum')input=`<select data-sys="${p.key}">${opts(p.options,v)}</select>`;
        else if(p.type==='characters')input=`<select data-sys="${p.key}">${opts([['','（自动：第一个开口的角色）'],...charOptions()],v)}</select>`;
        else if(p.type==='color')input=`<input type="color" data-sys="${p.key}" value="${esc(v)}">`;
        else if(p.type==='text')input=`<input data-sys="${p.key}" value="${esc(v)}">`;
        else input=`<input type="text" inputmode="decimal" data-scrub data-sys="${p.key}" data-step="${p.step??1}" data-precision="${String(p.step??1).includes('.')?String(p.step).split('.')[1].length:0}" min="${p.min??''}" max="${p.max??''}" step="${p.step??1}" value="${esc(v)}">`;
        const wide=p.type==='characters'||(p.doc||'').length>16?' wide':'';
        return `<label class="cr-sys-field${wide}"${title}><span>${esc(p.name)}${p.unit?` <small>${esc(p.unit)}</small>`:''}</span>${input}</label>`;
      }
      function sysMeta(l){
        const sp=SP(),changed=sp?.changedKeys?.(l.panel,l.p)||[],ex=String(l.extra||'').trim();
        const bits=[`<span class="cr-chip ${changed.length||ex?'warn':''}">${changed.length?`已调整 ${changed.length} 项`:'系统默认值'}${ex?'＋附加参数':''}</span>`];
        bits.push(`<span class="cr-chip ${l.line?'ok':'muted'}">${l.line?`绑定第 ${l.line} 行`:'尚未写入剧本'}</span>`);
        bits.push(`<span class="cr-chip">不占时间轴</span>`);
        return `<div class="cr-sys-meta">${bits.join('')}</div>`;
      }
      function sysDetails(l){
        const spec=l.panel.preview,seats=spec?(spec.host?2:spec.seats):0;
        return `<div class="cr-prophead"><b>系统容器属性</b><span class="grow"></span>${btn('rackCopy','','copy','','复制这个容器')}${btn('rackDelete','','trash','','移除容器')}</div>
          ${sysMeta(l)}
          <div class="cr-detail-actions">${btn('sysStudio:'+l.id,'独立编辑与实时预览','external','primary','在独立界面调整参数，并实时查看预览效果')}</div>
          ${spec?`<div class="cr-sys-preview"><canvas width="640" height="360" data-sys-canvas aria-label="互动座位示意预览"></canvas>
            <div class="cr-sys-speaker" role="group" aria-label="预览里让谁说话">${Array.from({length:seats},(_,i)=>`<button type="button" data-cm="sysSpeaker:${l.id}:${i}" aria-pressed="${i===st.previewSpeaker}" title="看${spec.host?(i===0?'主角':'来客'):'座位 '+(i+1)}说话时的样子">${i+1}</button>`).join('')}</div></div>`:''}
          <section class="cr-sys-section cr-sys-basic">
            <div class="cr-sys-section-head"><h4>基本信息</h4><small>${esc(l.panel.name||'')}</small><span class="cr-tpl-help" role="img" aria-label="${esc(l.panel.doc||'')}" title="${esc(l.panel.doc||'')}">?</span></div>
            <label class="cr-sys-name"><span>名称</span><input id="crName" value="${esc(l.name)}" maxlength="54"></label>
          </section>
          <section class="cr-sys-section">
            <div class="cr-sys-section-head"><h4>参数</h4><small>${l.panel.params.length} 项</small></div>
            <fieldset class="cr-sys-params">${l.panel.params.map(p=>sysField(l,p)).join('')}</fieldset>
          </section>
          ${l.panel.extra?`<section class="cr-sys-section cr-sys-extra">
            <div class="cr-sys-section-head"><h4>自定义附加指令</h4><small>可选</small></div>
            <label class="wide"><span>附加参数</span><input data-sys-extra value="${esc(l.extra||'')}" placeholder="例如 key=值，多个用逗号分隔" title="原样跟在系统指令后面；和系统自带参数同名时以系统参数为准"></label>
            <p class="cr-sys-hint">系统参数优先，同名的附加项会被忽略；「还原默认」不会清掉这里。</p>
          </section>`:''}
          <section class="cr-sys-section cr-sys-output">
            <div class="cr-sys-section-head"><h4>将写入的指令</h4><span class="cr-sys-state" data-sys-state></span><button type="button" class="mini" data-cm="sysCopyLine:${l.id}" title="复制将写入的指令">${icon('copy')}复制</button></div>
            <code class="cr-sys-line" data-sys-line></code>
            <p class="cr-sys-note">${l.line?`绑定第 ${l.line} 行，写入会原地替换这一行。`:'写入位置：剧本当前选中行之后。'}系统容器不占时间轴，也不随模板保存。</p>
          </section>
          <div class="cr-sys-ops">
            <button type="button" class="cr-sys-reset" data-cm="sysReset:${l.id}" title="把全部参数恢复成系统预设值">${icon('refresh')}还原默认</button>
            ${btn('sysWrite:'+l.id,l.line?`写回第 ${l.line} 行`:'写入剧本','send','primary',l.line?'原地替换剧本里的这一行':'在剧本当前选中行之后写入这一行系统指令')}
          </div>
          ${l.panel.effectId?`<p class="cr-sys-more">${btn('sysPerf:'+l.id,'到演出面板里对着舞台细调','','wand','','这一条效果在演出面板里有试看和更多参数')}</p>`:''}
          ${l.panel.group==='sound'?`<p class="cr-sys-more">${btn('sysSound:'+l.id,'打开音效魔术面板','','audio-lines','','按角色、按单句设置变声与节奏音')}</p>`:''}`;
      }
      // 参数改动后原地刷新状态、指令预览、还原按钮和示意预览，不重建整块面板（输入框不丢焦点）。
      function updateSys(l){
        if(!SP()||!l)return;
        const changed=SP().changedKeys(l.panel,l.p),ex=String(l.extra||'').trim(),box=$('#crDetails'),badge=box?.querySelector('[data-sys-state]');
        if(!badge)return;
        badge.textContent=(changed.length?`已调整 ${changed.length} 项：${changed.map(k=>l.panel.params.find(p=>p.key===k)?.name||k).join('、')}`:'系统默认值')+(ex?'（另含自定义附加）':'');
        badge.classList.toggle('adjusted',changed.length>0||!!ex);
        box.querySelector('.cr-sys-reset')?.toggleAttribute('disabled',!changed.length);
        const card=$(`[data-container="${l.id}"]`);
        if(card)syncCard(card,l);
        countsUI();
        const gen=++st.lineGen,code=box.querySelector('[data-sys-line]');
        Promise.resolve().then(()=>l.panel.lineOf(l.p,l.extra||'')).then(line=>{if(gen===st.lineGen&&code?.isConnected)code.textContent=MW.CommandZh.show(line);}).catch(()=>{});
        st.live?.set(l.p);
      }
      async function write(l){
        if(!l)return;
        const line=await l.panel.lineOf(l.p,l.extra||''),lines=MW.lines?MW.lines():MW.S.doc.rgl.split('\n');
        if(l.line&&MW.getLine(l.line)===l.raw){
          await MW.mutateScript(a=>{a[l.line-1]=line;return a;},`更新系统设置：${l.name}`,{select:l.line});
          l.raw=line;MW.toast(`已更新第 ${l.line} 行`,'ok');
        }else{
          let at=clamp(MW.S.selection.line||lines.length,0,lines.length);
          while(at>0&&/^(?:#e\b|<at>)/.test(lines[at-1].trim()))at--;
          await MW.mutateScript(a=>{a.splice(at,0,line);return a;},`写入系统设置：${l.name}`,{select:at+1,edits:[{op:'insert',at,lines:line.split('\n')}]});
          for(const s of st.systems)if(s!==l&&s.line>at)s.line++;
          Object.assign(l,{line:at+1,raw:line,auto:false});
          MW.toast(`已写入第 ${at+1} 行：${l.name}`,'ok');
        }
        cards();
      }
      // 选中的剧本行本身是系统指令时，自动带进面板，可以就地调整后写回。
      async function syncBinding(){
        const gen=++st.bindGen,line=MW.S?.selection?.line||0;
        const before=st.systems.length;
        st.systems=st.systems.filter(s=>!s.auto||s.line===line);
        const raw=line&&MW.getLine?String(MW.getLine(line)||''):'';
        if(/^\s*<[^\s<#]/.test(raw)&&SP()){
          const hit=await SP().match(raw).catch(()=>null);
          if(gen!==st.bindGen)return;
          if(hit&&!st.systems.some(s=>s.panel.id===hit.panel.id&&s.line===line)){
            const made={id:SYS_ID+(++st.seq),type:SYS,panel:hit.panel,name:hit.panel.name,p:hit.values,extra:hit.extra||'',line,raw:hit.raw,auto:true};
            st.systems.push(made);st.focus=made.id;st.selected.add(made.id);
          }
        }
        if(gen===st.bindGen&&before!==st.systems.length&&$('#crGrid')){countsUI();cards();}
      }
      function picker(){
        const box=$('#crGrid');if(!box||!SP())return;
        forgetThumbIo();st.gridItems=[];st.cardEls.clear();box.dataset.mode='picker';
        const panels=SP().list(),groups=[...new Set(panels.map(p=>p.group))];
        box.innerHTML=`<div class="cr-picker"><h3><b>添加系统容器</b><small>选一个系统设置面板 · 不占时间轴</small>${btn('sysBack','返回','chevron-left')}</h3>
          ${groups.map(g=>{const meta=SP().groupOf(g);return `<section><b>${icon(meta.icon)}${esc(meta.name)}</b>${meta.doc?`<p>${esc(meta.doc)}</p>`:''}
            <div class="cr-picker-list">${panels.filter(p=>p.group===g).map(p=>btn('sysPick:'+p.id,esc(p.name),'plus','cr-add',p.doc)).join('')}</div></section>`;}).join('')}</div>`;
        $('#crDetails').innerHTML=details(null);
        decorate?.();chromeUI();
      }
      /* ---------- 舞台预览与直接拖拽 ---------- */
      function previewDoc(l,frame){
        const d=doc(),copy=structuredClone(d);
        const ids=new Set();
        let cur=copy.layers.find(x=>x.id===l.id);
        for(let i=0;i<=7&&cur;i++){
          ids.add(cur.id);cur.off=false;cur.hidden=false;
          const pid=cur.parent||cur.target;cur=pid?copy.layers.find(x=>x.id===pid):null;
        }
        return copy;
      }
      function paintStagePreview(){
        st.previewRaf=0;
        const cv=$('#crPreviewCanvas');if(!cv||!cv.isConnected)return;
        if(document.body.dataset.cmPage!=='rack')return;
        const l=byId(st.focus);if(!l||isSys(l))return;
        const frame=previewFrame(l),ctx=cv.getContext('2d');
        ctx.setTransform(1,0,0,1,0,0);ctx.clearRect(0,0,cv.width,cv.height);
        try{
          const res=E.render(ctx,previewDoc(l,frame),frame,false,'容器预览');
          ctx.setTransform(1,0,0,1,0,0);
          const accent=getComputedStyle(document.documentElement).getPropertyValue('--accent').trim()||'#3b82f6';
          // 90% 安全区
          ctx.save();ctx.globalAlpha=.38;ctx.strokeStyle=accent;ctx.lineWidth=3;ctx.setLineDash([16,14]);ctx.strokeRect(192,108,1536,864);ctx.restore();
          const box=res.boxes.find(b=>b.id===l.id);
          if(box){
            ctx.save();ctx.translate(box.x,box.y);if(box.rot)ctx.rotate(box.rot);
            ctx.globalAlpha=.14;ctx.fillStyle=accent;ctx.fillRect(-box.w/2,-box.h/2,box.w,box.h);
            ctx.globalAlpha=1;ctx.strokeStyle=accent;ctx.lineWidth=6;ctx.setLineDash([]);ctx.strokeRect(-box.w/2,-box.h/2,box.w,box.h);
            const hs=16;ctx.fillStyle=accent;for(const [hx,hy] of [[-box.w/2,-box.h/2],[box.w/2,-box.h/2],[box.w/2,box.h/2],[-box.w/2,box.h/2]]){ctx.fillRect(hx-hs/2,hy-hs/2,hs,hs);}
            ctx.restore();
          }
          cv.dataset.rendered='1';cv.dataset.error='';
        }catch(err){
          cv.dataset.error=String(err?.message||err||'预览失败');
        }
      }
      function schedulePreview(){
        if(st.previewRaf)return;
        st.previewRaf=requestAnimationFrame(paintStagePreview);
      }
      function ensureKey(l,frame){
        const at=clamp(Math.round(frame),0,Math.max(0,doc().n-1));
        let k=l.keys?.find(k=>k.t===at);
        if(!k){k=E.pose(l,at);k.t=at;if((l.keys?.length||0)>=4096)throw Error('最多 4096 个关键帧');E.setKey(l,k);}
        return l.keys.find(k=>k.t===at)||k;
      }
      function findKey(l,frame){return l.keys?.find(k=>k.t===clamp(Math.round(frame),0,doc().n-1));}
      function updateQuickInputs(l,frame){
        if(!l)return;
        const p=E.pose(l,frame);
        for(const el of root.querySelectorAll('#crDetails [data-cr-quick]')){
          const key=el.dataset.crQuick;if(document.activeElement===el)continue;
          if(key==='x')el.value=Math.round(p.x);else if(key==='y')el.value=Math.round(p.y);else if(key==='s')el.value=Math.round(p.s);else if(key==='r')el.value=Math.round(p.r*10)/10;else if(key==='o')el.value=Math.round(p.o);
        }
        const meta=$('#crDetails [data-cr-preview-meta]');if(meta)meta.textContent=`第 ${previewFrame(l)} 帧${l.off?' · 候场临时显示':''}`;
      }
      function markDirtyUI(){
        const st=$('.cm-state');if(st)st.textContent='有修改';
        const u=MW.$?.('#undoBtn');if(u)u.disabled=false;
      }
      function bindPreview(l){
        const cv=$('#crPreviewCanvas');if(!cv||!l||isSys(l))return;
        st.pdrag=null;
        cv.addEventListener('pointerdown',e=>{
          if(e.button!==0||l.lock)return;
          const lyr=byId(st.focus);if(!lyr||isSys(lyr)||lyr.lock)return;
          e.preventDefault();document.activeElement?.blur?.();
          const frame=previewFrame(lyr),pose=E.pose(lyr,frame),rect=cv.getBoundingClientRect();
          st.pdrag={cv,id:e.pointerId,layerId:lyr.id,frame,startX:e.clientX,startY:e.clientY,x0:pose.x,y0:pose.y,moved:false,rect};
          try{cv.setPointerCapture(e.pointerId);}catch{}
          cv.classList.add('dragging');
        });
        cv.addEventListener('pointermove',e=>{
          const d=st.pdrag;if(!d||d.id!==e.pointerId||!d.cv.isConnected)return;
          const lyr=byId(d.layerId);if(!lyr||lyr.lock)return;
          const dx=e.clientX-d.startX,dy=e.clientY-d.startY;
          if(!d.moved&&Math.abs(dx)+Math.abs(dy)<2)return;
          const sx=1920/Math.max(1,d.rect.width),sy=1080/Math.max(1,d.rect.height);
          const nx=clamp(Math.round(d.x0+dx*sx),-9999,9999),ny=clamp(Math.round(d.y0+dy*sy),-9999,9999);
          if(!d.moved){
            d.moved=true;
            try{change(()=>{const k=ensureKey(lyr,d.frame);k.x=nx;k.y=ny;});}catch(err){MW.toast(err.message,'warn');return;}
          }else{
            const k=ensureKey(lyr,d.frame);k.x=nx;k.y=ny;markDirtyUI();
          }
          updateQuickInputs(lyr,d.frame);schedulePreview();
        });
        const end=e=>{
          const d=st.pdrag;if(!d||(e&&e.pointerId!=null&&d.id!==e.pointerId))return;
          st.pdrag=null;try{d.cv.releasePointerCapture(d.id);}catch{}d.cv.classList.remove('dragging');
          if(d.moved){cards();MW.toast('已更新位置，可撤销','ok',1600);}
        };
        cv.addEventListener('pointerup',end);cv.addEventListener('pointercancel',end);
        cv.addEventListener('wheel',e=>{
          const lyr=byId(st.focus);if(!lyr||isSys(lyr)||lyr.lock)return;
          e.preventDefault();const dir=e.deltaY<0?1:-1,frame=previewFrame(lyr);
          try{change(()=>{const k=ensureKey(lyr,frame);k.s=clamp(Math.round((+k.s||100)+dir*5),5,500);});}catch(err){MW.toast(err.message,'warn');return;}
          updateQuickInputs(lyr,frame);schedulePreview();MW.toast(`缩放 ${Math.round(E.pose(lyr,frame).s)}%`,'ok',900);
        },{passive:false});
        cv.addEventListener('dblclick',()=>{const lyr=byId(st.focus);if(lyr&&!lyr.lock){const frame=previewFrame(lyr);change(()=>{const k=ensureKey(lyr,frame);k.x=960;k.y=540;});updateQuickInputs(lyr,frame);schedulePreview();cards();}});
      }
      function renderDetails(l){
        const det=$('#crDetails');if(!det)return;
        const seq=++st.detailsSeq,detTop=det.scrollTop||0;
        st.live?.stop();st.live=null;st.pdrag=null;
        det.innerHTML=details(l);
        det.dataset.id=l?String(l.id):'';
        for(const el of det.querySelectorAll('#crSource,[data-cm="rackUpload"]'))if(el)el.disabled=!!l?.lock;
        if(l&&isSys(l)){
          st.previewSpeaker=0;updateSys(l);
          const cv=det.querySelector('[data-sys-canvas]');
          if(cv&&l.panel.preview&&MW.InteractivePreview){st.live=MW.InteractivePreview.create(cv,l.panel.preview);st.live.set(l.p);st.live.start();}
        }else if(l){
          bindPreview(l);schedulePreview();
          const img=det.querySelector('.cr-art img');
          if(img)img.addEventListener('error',()=>{addMissing(l.id);syncCard($(`[data-container="${l.id}"]`),l);const alert=det.querySelector('.cr-missing-alert');if(alert)alert.hidden=false;});
        }
        if(seq!==st.detailsSeq)return;
        if(Math.abs(det.scrollTop-detTop)>0.5)det.scrollTop=detTop;
      }
      /* ---------- 主区域统计/批量条 ---------- */
      function countsUI(){
        const panel=$('#cmRack');if(!panel)return;
        const s=stats(),sp=SP();
        const main=panel.querySelector('[data-cr-total-main]');
        if(main)main.innerHTML=`<b>${s.active}</b> 已上场 <span> / ${s.slots} 个舞台容器</span>`;
        const sys=panel.querySelector('[data-cr-total-sys]');
        if(sys){
          sys.hidden=!sp;
          sys.innerHTML=`<b>${s.systems}</b> 系统容器 <span> / 已调整 ${s.adjusted} · 绑定 ${s.bound} 行 · 不占时间轴</span>`;
        }
        for(const el of panel.querySelectorAll('[data-cr-gcount]')){
          const k=el.dataset.crGcount;
          el.textContent=k===SYS?s.systems:k==='全部'?s.slots+s.systems:slots().filter(l=>l.type===k).length;
        }
        const go=panel.querySelector('#crGoCount');if(go){go.textContent=s.active;const goBtn=go.closest('button');if(goBtn){const lbl=`编辑时间轴 · ${s.active}`;goBtn.title=lbl;goBtn.setAttribute('aria-label',lbl);}}
      }

    return { sourcePalette, quickDetails, details, previewFrame, sysField, sysMeta, sysDetails, updateSys, write, syncBinding, picker, previewDoc, paintStagePreview, schedulePreview, ensureKey, findKey, updateQuickInputs, markDirtyUI, bindPreview, renderDetails, countsUI };
  }

  MW.Features.Composer.createContainersDetails = createContainersDetails;
})();
