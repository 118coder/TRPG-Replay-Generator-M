/* 从本工程选择一张图。弹窗只读媒体库，点选成功后才回调卡片编辑器。 */
(function(MW){
  'use strict';
  const {esc}=MW,{portrait}=MW.Features.Composer.BattlePanels;
  const builtins=new Map(portrait),copies=new WeakMap();
  const kinds={Animation:'立绘',Sprite:'精灵立绘',Background:'背景',Bubble:'气泡',DynamicBubble:'动态气泡',Balloon:'气球',ChatWindow:'聊天窗'};
  function images(doc){
    const rows=new Map();
    function add(src,title,kind,role='',other=false){
      if(typeof src!=='string')return;
      src=src.trim().replace(/^char:/,'').replace(/^(bai|hei)$/,'$1-normal');
      if(!builtins.has(src)&&(!/\.(png|jpe?g|webp|gif|bmp)$/i.test(src)||/^(?:[a-z]{2,}:|[\\/]{2})/i.test(src)))return;
      const existing=rows.get(src);
      if(existing){
        existing.search+=' '+title;
        if(role&&!existing.role){existing.role=role;existing.kind=builtins.has(src)?'内置立绘':existing.title;existing.title=title;}
        if(!other)existing.group='media';
        return;
      }
      rows.set(src,{src,title,kind,role,group:other?'other':'media',search:title+' '+src.split(/[\\/]/).pop()});
    }
    for(const {name,type,args} of MW.MediaCodec.parseMediaText(doc.media)){
      if(Object.hasOwn(kinds,type))add(args.filepath,name,kinds[type],'',!['Animation','Sprite'].includes(type));
    }
    for(const [name,variants] of Object.entries(doc.portraits||{})){
      for(const [variant,src] of Object.entries(variants||{}))add(src,`${name} · ${variant==='default'?'默认':variant}`,'角色差分',name);
    }
    const list=[...rows.values()];
    for(const [src,title] of portrait)if(!rows.has(src))list.push({src,title,kind:'内置立绘',role:title.split(' · ')[0],search:title,group:'builtin'});
    return list;
  }
  // 内置图、工程贴图直接复用。普通媒体只把点中的那张交给已有的贴图转换器，
  // 不改媒体定义，不把绝对路径写进战斗日志。相同工程里相同内容只转换一次。
  async function texture(doc,blob,name,signal){
    if(MW.Atelier.practicing)throw Error('跟练中请使用内置立绘。');
    const cache=copies.get(doc)||new Map();copies.set(doc,cache);
    const key=crypto.subtle&&new Uint8Array(await crypto.subtle.digest('SHA-256',await blob.arrayBuffer())).join(',');
    signal.throwIfAborted();
    if(key&&cache.has(key))return cache.get(key);
    const src=await MW.Casting.store(new File([blob],name,{type:blob.type}));
    if(key)cache.set(key,src);
    return src;
  }
  async function resolve(doc,item,img,signal){
    const {src}=item;
    await img.decode().catch(()=>{throw Error('无法读取这张图片，请在媒体库检查文件。');});
    signal.throwIfAborted();
    if(builtins.has(src)||src.startsWith('@texture/')&&!MW.hasWildcard(src))return src;
    const url=img.getAttribute('src');
    if(!url?.startsWith('/api/asset?path='))throw Error('请选择当前工程里的本地图片。');
    const response=await fetch(url,{signal});
    if(!response.ok)throw Error('图片读取失败，请检查媒体库中的原图。');
    return texture(doc,await response.blob(),item.title+'.png',signal);
  }
  function open({adding,current,apply}){
    const doc=MW.S.doc,items=images(doc),controller=new AbortController(),{signal}=controller;
    const groups=[['media','媒体库'],['other','其他图片'],['builtin','内置立绘']].filter(([key])=>items.some(item=>item.group===key));
    let group=groups[0][0],pending=false;
    const tip=adding?'点一张图片即可添加角色卡':'点一张图片替换立绘，其他属性不变';
    MW.Dialogs.open({title:adding?'新增角色卡 · 选择立绘':'更换角色立绘',size:'wide bt-portrait-modal',noPad:true,
      body:`<section id="btPortraitPicker"><div class="bt-pick-tools">${groups.map(([key,title])=>`<button type="button" data-bt-group="${key}">${title}</button>`).join('')}
        <input type="search" class="input" aria-label="搜索图片或角色" placeholder="搜索图片或角色"></div>
        <div class="bt-pick-list" aria-label="可选立绘"></div></section>`,
      footer:`<span role="status" class="tiny">${tip}</span><div class="right"><button type="button" id="btPickLocal" class="btn" ${MW.Atelier.practicing?'disabled':''}>从本地导入</button><input hidden id="btPickFile" type="file" accept="image/png,image/jpeg,image/webp"><button type="button" class="btn ghost" data-close="1">取消</button></div>`,
      onClose:()=>controller.abort(),
      mount(box){
        const root=box.querySelector('#btPortraitPicker'),list=root.querySelector('.bt-pick-list'),find=root.querySelector('input');
        const status=box.querySelector('[role=status]'),local=box.querySelector('#btPickLocal'),file=box.querySelector('#btPickFile');
        function render(){
          const term=find.value.trim().toLocaleLowerCase();
          for(const b of root.querySelectorAll('[data-bt-group]'))b.setAttribute('aria-pressed',String(b.dataset.btGroup===group));
          const buttons=[];
          items.forEach(({title,kind,src,group:key,search},i)=>{
            if(group!==key||!search.toLocaleLowerCase().includes(term))return;
            const caption=MW.hasWildcard(src)?'序列图 · 首帧':kind;
            buttons.push(`<button type="button" data-bt-picture="${i}" title="${esc(title)}" aria-pressed="${current===src}">
              ${MW.imgAttrs(src,'','loading="lazy" decoding="async" draggable="false"')}<b>${esc(title)}</b><small>${esc(caption)}</small></button>`);
          });
          list.innerHTML=buttons.join('')||'<p>没有匹配的图片，请换个名称或从本地导入。</p>';
          list.scrollTop=0;status.textContent=tip;
          for(const img of list.querySelectorAll('img[data-wildcard-src]')){
            MW.firstFrameURL(img.dataset.wildcardSrc).then(url=>{
              if(!img.isConnected)return;
              if(url)img.src=url;else missing(img);
            });
          }
        }
        function missing(img){
          const b=img.closest('[data-bt-picture]');if(!b)return;
          b.disabled=true;img.hidden=true;b.querySelector('small').textContent='找不到图片';
        }
        async function choose(load,name){
          if(pending||signal.aborted)return;
          pending=true;root.inert=true;local.disabled=true;status.textContent='正在读取图片…';
          try{
            const src=await load();if(signal.aborted||doc!==MW.S.doc)return;
            MW.Dialogs.close();apply(src,name);
          }catch(err){if(!signal.aborted)status.textContent=err.message||'无法读取图片，请重新选择。';}
          finally{if(!signal.aborted){pending=false;root.inert=false;local.disabled=MW.Atelier.practicing;file.value='';}}
        }
        // 软件的通用弹窗会延迟聚焦；这里把第一次 Esc 留给选图窗，不连带收起下面的属性栏。
        find.focus({preventScroll:true});
        box.addEventListener('keydown',e=>{
          if(e.key!=='Escape')return;
          e.stopPropagation();if(!e.isComposing){e.preventDefault();MW.Dialogs.close();}
        },{signal});
        signal.addEventListener('abort',()=>{if(box.contains(root))box.replaceChildren();},{once:true});
        find.oninput=render;
        list.addEventListener('error',e=>missing(e.target),true);
        root.onclick=e=>{
          const b=e.target.closest('button');if(!b||b.disabled||pending)return;
          if(b.dataset.btGroup){group=b.dataset.btGroup;find.value='';render();return;}
          const item=items[+b.dataset.btPicture];
          choose(()=>resolve(doc,item,b.querySelector('img'),signal),item.role||item.title);
        };
        local.onclick=()=>file.click();
        file.onchange=()=>{
          const f=file.files[0];if(!f)return;
          if(!/^image\/(png|jpeg|webp)$/.test(f.type)||f.size>16*1024*1024){status.textContent='请选择 16 MB 以内的 PNG、JPEG 或 WebP 图片。';file.value='';return;}
          choose(()=>texture(doc,f,f.name,signal),f.name.replace(/\.[^.]+$/,''));
        };
        render();
      }
    });
    return ()=>{if(!signal.aborted)MW.Dialogs.close();};
  }
  MW.Features.Composer.BattlePortraitPicker={open};
})(window.MW);
