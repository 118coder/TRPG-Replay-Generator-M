/* 离线手册里的跳转预览。资料来自已经打开的中文手册，不发网络请求。 */
(function(MW){
  'use strict';
  const links=[
    '[data-guide-doc]', '[data-guide-anchor]', '[data-guide-volume]',
    '[data-guide-term-page]', '[data-guide-home]', '[data-guide-back]',
    '[data-guide-forward]', 'a.mg-ext'
  ].join(',');

  function brief(text){
    const clean=String(text||'').replace(/\s+/g,' ').trim();
    const first=clean.match(/^.{14,82}?[。！？]/u)?.[0];
    return first|| (clean.length>84?clean.slice(0,82).trimEnd()+'…':clean);
  }
  // Parse only the requested document and keep text, never its DOM or images.
  function sectionIndex(doc){
    const sections=new Map(),template=document.createElement('template');
    template.innerHTML=doc.md.html;
    for(const node of template.content.querySelectorAll('h1[id],h2[id],h3[id],h4[id]')){
      const title=doc.md.headings.find(h=>h.id===node.id)?.text;
      let text='';
      for(let next=node.nextElementSibling;next&&!/^H[1-4]$/.test(next.tagName);next=next.nextElementSibling){
        const part=next.matches('p,blockquote')?next:next.querySelector('p,li');
        if(!part)continue;
        text=brief(part.textContent.replace(/\s*\?\s*(?=[，。、；])/g,''));
        if(text)break;
      }
      sections.set(node.id,{title,text});
    }
    return sections;
  }

  function resolver(c,route,main){
    const sections=new Map();
    const commands=new Map(c.index.filter(x=>x.type==='command'&&x.anchor?.startsWith('cmd-')).map(x=>[x.anchor,x]));
    const card=(title,text)=>title&&text?{title,text:brief(text)}:null;
    const term=id=>{
      const t=c.terms.find(x=>x.id===id);
      return t&&card(t.title,t.brief||t.detail);
    };
    function page({doc,volume,anchor,term:tid}){
      if(tid)return term(tid);
      if(volume){
        const v=c.catalog.volumes.find(x=>x.id===volume);
        const level=c.catalog.levels.find(x=>'vol-'+x.id===anchor);
        return v&&card(level?.title||v.title,level?.summary||level?.desc||v.summary);
      }
      if(!doc)return card(c.catalog.title,c.ui.tocLead||c.catalog.tagline);
      const d=c.docs[doc];
      if(!d)return null;
      if(!anchor)return card(d.title,d.summary);
      if(doc===c.catalog.glossaryDoc&&anchor.startsWith('term-'))return term(anchor.slice(5))||card(d.title,d.summary);
      const cmd=doc==='reference/commands'&&commands.get(anchor);
      if(cmd)return card(cmd.title,cmd.summary||cmd.syntax);
      if(!sections.has(doc))sections.set(doc,sectionIndex(d));
      const info=sections.get(doc).get(anchor);
      const entry=d.md.headings[0]?.id===anchor;
      return card(entry?d.title:info?.title||d.title,entry?d.summary:info?.text||d.summary);
    }
    return el=>{
      const data=el.dataset;
      if(el.matches('a.mg-ext')){
        const domain=el.hostname;
        return domain?card(el.textContent.replace('↗','').trim(),'在浏览器中打开 '+domain+' 的外部页面。'):null;
      }
      if('guideHome' in data)return page({});
      if('guideBack' in data||'guideForward' in data){
        const target=route.history[route.index+('guideBack' in data?-1:1)];
        return target?page(target):null;
      }
      if(data.guideTermPage)return term(data.guideTermPage);
      if(data.guideVolume)return page({volume:data.guideVolume});
      const anchor=data.guideAnchor;
      if(data.guideDoc)return page({doc:data.guideDoc,anchor});
      if(!anchor)return null;
      if(route.term){
        const section=main.querySelector('#'+CSS.escape(anchor));
        const text=section?.querySelector('p,li,pre')?.textContent;
        return card(el.textContent.trim(),text)||term(route.term);
      }
      return page({...route,anchor});
    };
  }

  function bind({app,main,c,route,pop,signal}){
    const resolve=resolver(c,route,main),opts={signal},capture={signal,capture:true};
    const tip=document.createElement('div');
    tip.id='guideLinkPreview';
    tip.className='mg-link-preview';
    tip.setAttribute('role','tooltip');
    tip.hidden=true;
    const title=document.createElement('strong'),summary=document.createElement('span');
    tip.append(title,summary);
    app.append(tip);
    let trigger=null,opening=0,closing=0,fromKeys=false,oldTitle=null;
    function hide(){
      clearTimeout(opening);clearTimeout(closing);
      if(trigger){
        if(oldTitle!==null)trigger.setAttribute('title',oldTitle);
        const ids=(trigger.getAttribute('aria-describedby')||'').split(/\s+/).filter(x=>x&&x!==tip.id);
        if(ids.length)trigger.setAttribute('aria-describedby',ids.join(' '));
        else trigger.removeAttribute('aria-describedby');
      }
      trigger=null;oldTitle=null;tip.hidden=true;
    }
    function place(x,y){
      const rects=Array.from(trigger.getClientRects());
      const rect=rects.find(r=>x>=r.left&&x<=r.right&&y>=r.top&&y<=r.bottom)||rects[0];
      if(!rect||rect.bottom<0||rect.top>innerHeight)return hide();
      const w=tip.offsetWidth,h=tip.offsetHeight,pad=10;
      const left=Math.min(innerWidth-w-pad,Math.max(pad,rect.left+(rect.width-w)/2));
      const below=rect.bottom+8;
      const top=below+h>innerHeight-pad&&rect.top>h+pad?rect.top-h-8:below;
      tip.style.left=Math.max(pad,left)+'px';
      tip.style.top=Math.max(pad,Math.min(top,innerHeight-h-pad))+'px';
    }
    function request(el,keyboard,x,y){
      if(!el||el.disabled||pop.contains(el)||el.matches('.mg-term'))return;
      clearTimeout(closing);
      if(el===trigger)return;
      hide();
      trigger=el;
      opening=setTimeout(()=>{
        if(!el.isConnected||!el.getClientRects().length||!pop.hidden||!app.isConnected)return hide();
        if(keyboard?document.activeElement!==el:!el.matches(':hover'))return hide();
        const info=resolve(el);
        if(!info)return hide();
        title.textContent=info.title;summary.textContent=info.text;
        oldTitle=el.getAttribute('title');el.removeAttribute('title');
        const ids=(el.getAttribute('aria-describedby')||'').split(/\s+/).filter(Boolean);
        el.setAttribute('aria-describedby',[...new Set([...ids,tip.id])].join(' '));
        tip.hidden=false;
        place(x,y);
      },keyboard&&pop.hidden?65:260);
    }
    function leave(e){
      if(!trigger||!trigger.contains(e.target)||trigger.contains(e.relatedTarget)||tip.contains(e.relatedTarget))return;
      if(tip.hidden)return hide();
      clearTimeout(closing);closing=setTimeout(hide,140);
    }
    app.addEventListener('pointerover',e=>{
      if(e.pointerType==='touch'||e.buttons)return;
      if(e.target.closest('.mg-term'))return hide();
      const link=e.target.closest(links);
      if(link&&!link.contains(e.relatedTarget))request(link,false,e.clientX,e.clientY);
    },opts);
    app.addEventListener('pointerout',leave,opts);
    tip.addEventListener('pointerenter',()=>clearTimeout(closing),opts);
    tip.addEventListener('pointerleave',e=>{if(!trigger?.contains(e.relatedTarget))hide();},opts);
    app.addEventListener('focusin',e=>{
      if(e.target.closest('.mg-term'))return hide();
      if(fromKeys||e.target.matches(':focus-visible'))request(e.target.closest(links),true);
    },opts);
    app.addEventListener('focusout',leave,opts);
    // Scrolling an off-screen link into view may itself dispatch scroll after
    // focus or pointerover. Validate its final position when the timer fires.
    app.addEventListener('scroll',e=>{
      if(!tip.hidden&&e.target.contains(trigger))hide();
    },capture);
    app.addEventListener('input',hide,capture);
    document.addEventListener('pointerdown',e=>{fromKeys=false;if(!tip.contains(e.target))hide();},capture);
    app.addEventListener('click',hide,capture);
    document.addEventListener('keydown',e=>{
      fromKeys=true;
      if(e.key==='Escape'&&!tip.hidden){
        e.preventDefault();e.stopPropagation();
      }
      hide();
    },capture);
    window.addEventListener('blur',hide,opts);
    window.addEventListener('resize',hide,opts);
    signal.addEventListener('abort',hide,{once:true});
    return hide;
  }
  MW.Features.GuideLinkPreview=Object.freeze({bind,resolver});
})(window.MW);
