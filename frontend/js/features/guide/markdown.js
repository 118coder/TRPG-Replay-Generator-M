/* 引导模式 Markdown 渲染器：只输出安全 HTML；支持标题锚点、表格、图注、词条和跨文档链接。 */
(function (MW) {
  'use strict';
  const MAP = {'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'};
  const esc = s => String(s == null ? '' : s).replace(/[&<>"']/g, c => MAP[c]);
  function unesc(s){return String(s).replace(/&amp;|&quot;|&#39;|&lt;|&gt;/g,m=>({'&amp;':'&','&quot;':'"','&#39;':"'",'&lt;':'<','&gt;':'>'}[m]));}
  function stripMd(s){return String(s||'').replace(/!\[([^\]]*)\]\([^)]*\)/g,'').replace(/\[([^\]]+)\]\([^)]*\)/g,'$1').replace(/`([^`]+)`/g,'$1').replace(/\*\*([^*]+)\*\*/g,'$1').replace(/\*([^*]+)\*/g,'$1').replace(/~~([^~]+)~~/g,'$1').replace(/\\([\\`*_[\]{}()#+\-.!>|])/g,'$1');}
  function slug(s){let x=stripMd(s).normalize('NFKC').toLowerCase().replace(/[^\p{Letter}\p{Number}_-]+/gu,'-').replace(/^-+|-+$/g,'');return /^[a-z0-9_-]+$/.test(x)?x:'section-'+(++slug.n);}
  slug.n=0;
  function normPath(baseDir, rel){
    const parts=String(baseDir||'').split('/').filter(Boolean);
    for(const bit of String(rel||'').split('/')){
      if(!bit||bit==='.')continue;
      if(bit==='..'){if(!parts.length)return null;parts.pop();}
      else parts.push(bit);
    }
    return parts.join('/');
  }
  function resolveAsset(src, opt){
    const s=String(src||'').trim();
    if(/^https?:\/\//i.test(s))return s;
    if(s.startsWith('data:image/'))return s;
    const dir=String(opt.file||'').split('/').slice(0,-1).join('/');
    const p=normPath(dir,s);
    if(!p||p.split('/').some(x=>x==='..'))return '';
    return String(opt.assetBase||'')+p;
  }
  function image(src, alt, title, opt){
    const url=resolveAsset(src,opt); if(!url)return esc(alt||'');
    return `<img class="mg-img" src="${esc(url)}" alt="${esc(alt||'')}" loading="lazy" decoding="async"${title?` title="${esc(title)}"`:''}>`;
  }
  function labelHtml(label){return esc(label).replace(/\*\*([^*]+)\*\*/g,'<strong>$1</strong>').replace(/`([^`]+)`/g,'<code>$1</code>');}
  function linkTag(label, href, title, opt){
    const h=String(href||'').trim(), text=labelHtml(label), ti=title?` title="${esc(title)}"`:'';
    if(/^term:([a-z0-9_-]+)$/i.test(h)){
      const id=h.slice(5).toLowerCase();
      return `<button type="button" class="mg-term" data-guide-term="${esc(id)}" aria-haspopup="dialog" aria-expanded="false" title="查看词条「${esc(label)}」">${text}<span class="mg-term-mark" aria-hidden="true">?</span></button>`;
    }
    if(/^doc:/i.test(h)){
      const raw=h.slice(4), hash=raw.indexOf('#'), id=raw.slice(0,hash<0?raw.length:hash), anchor=hash<0?'':raw.slice(hash+1);
      return `<a class="mg-xref" href="#guide/${esc(id)}${anchor?'#'+esc(anchor):''}" data-guide-doc="${esc(id)}" data-guide-anchor="${esc(anchor)}"${ti}>${text}</a>`;
    }
    if(/^cmd:/i.test(h)){
      const id=h.slice(4).replace(/[^a-z0-9_-]/gi,'');
      return `<a class="mg-xref mg-cmd-ref" href="#guide/reference/commands#cmd-${esc(id)}" data-guide-doc="reference/commands" data-guide-anchor="cmd-${esc(id)}"${ti}>${text}</a>`;
    }
    if(h.startsWith('#')){
      const anchor=h.slice(1).replace(/^#/,'');
      return `<a class="mg-anchor-link" href="#${esc(anchor)}" data-guide-anchor="${esc(anchor)}"${ti}>${text}</a>`;
    }
    if(/^[a-z][a-z0-9+.-]*:/i.test(h)){
      return /^(https?:|mailto:)/i.test(h)?`<a class="mg-ext" href="${esc(h)}" target="_blank" rel="noopener"${ti}>${text} ↗</a>`:text;
    }
    const cut=h.indexOf('#'), path=cut<0?h:h.slice(0,cut), anchor=cut<0?'':h.slice(cut+1);
    if(/\.md$/i.test(path)){
      const dir=String(opt.file||'').split('/').slice(0,-1).join('/');
      let id=normPath(dir,path); if(!id)return text;
      id=id.replace(/^docs\//,'').replace(/\.md$/i,'');
      return `<a class="mg-xref" href="#guide/${esc(id)}${anchor?'#'+esc(anchor):''}" data-guide-doc="${esc(id)}" data-guide-anchor="${esc(anchor)}"${ti}>${text}</a>`;
    }
    return `<a href="${esc(h)}"${ti}>${text}</a>`;
  }
  function inline(raw, opt){
    let s=String(raw==null?'':raw), keep=[];
    const hold = html => '\u0000'+(keep.push(html)-1)+'\u0000';
    s=s.replace(/`([^`\n]+)`/g,(_,c)=>hold(`<code>${esc(c)}</code>`));
    s=s.replace(/!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)/g,(_,a,src,title)=>hold(image(src,a,title,opt)));
    s=s.replace(/\[([^\]]+)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)/g,(_,label,href,title)=>hold(linkTag(label,href,title,opt)));
    s=esc(s).replace(/\*\*([^*]+)\*\*/g,'<strong>$1</strong>').replace(/~~([^~]+)~~/g,'<del>$1</del>').replace(/(^|[^*])\*([^*\n]+)\*/g,'$1<em>$2</em>');
    return s.replace(/\u0000(\d+)\u0000/g,(_,i)=>keep[+i]);
  }
  function tableRow(line){
    let s=line.trim(); if(s.startsWith('|'))s=s.slice(1); if(s.endsWith('|'))s=s.slice(0,-1);
    const cells=[], re=/(\\.|[^|])+/g; let m; while((m=re.exec(s))){cells.push(m[0].trim().replace(/\\\|/g,'|')); if(re.lastIndex>=s.length)break;}
    if(!cells.length)cells.push('');
    return cells;
  }
  function isSep(line){const c=tableRow(line);return c.length>0&&c.every(x=>/^:?-{3,}:?$/.test(x));}
  function blocks(md, opt, memo){
    const lines=String(md||'').replace(/\r\n?/g,'\n').split('\n'), out=[], used=memo.ids;
    const start=re=>re;
    function nextId(text, explicit){
      let id=explicit||slug(text); if(!id)id='section-'+(++slug.n);
      const base=id; let n=2; while(used.has(id))id=base+'-'+(n++); used.add(id); return id;
    }
    let i=0;
    while(i<lines.length){
      const line=lines[i];
      if(!line.trim()){i++;continue;}
      const fence=line.match(/^```([\w+-]*)\s*$/);
      if(fence){let j=i+1,code=[];while(j<lines.length&&!/^```\s*$/.test(lines[j]))code.push(lines[j++]);i=Math.min(lines.length,j+1);out.push(`<pre class="mg-code" data-lang="${esc(fence[1]||'text')}"><code>${esc(code.join('\n'))}</code></pre>`);continue;}
      const im=line.match(/^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)\s*$/);
      if(im){let j=i,figs=[];const re=/^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)\s*$/;while(j<lines.length&&re.test(lines[j])){const m=lines[j].match(re);const img=image(m[2],m[1],m[3],opt);const cap=m[3]||m[1]||'';figs.push(`<figure class="mg-figure">${img}${cap?`<figcaption>${inline(cap,opt)}</figcaption>`:''}</figure>`);j++;}out.push(figs.join(''));i=j;continue;}
      const hm=line.match(/^(#{1,4})\s+(.+?)\s*$/);
      if(hm){const raw=hm[2], am=raw.match(/\s*\{#([a-zA-Z0-9_-]+)\}\s*$/), text=am?raw.slice(0,am.index):raw, id=nextId(text,am?am[1]:null), level=hm[1].length;memo.headings.push({id,text:stripMd(text),level});out.push(`<h${level} id="${esc(id)}" tabindex="-1">${inline(text,opt)}<a class="mg-anchor" href="#${esc(id)}" data-guide-anchor="${esc(id)}" aria-label="跳到本段《${esc(stripMd(text))}》">#</a></h${level}>`);i++;continue;}
      if(/^-{3,}\s*$/.test(line)||/^\*{3,}\s*$/.test(line)){out.push('<hr>');i++;continue;}
      if(/^\s*\|?[^\n]*\|[^\n]*$/.test(line)&&i+1<lines.length&&isSep(lines[i+1])){
        const head=tableRow(line), aligns=tableRow(lines[i+1]).map(x=>x.startsWith(':')&&x.endsWith(':')?'center':x.endsWith(':')?'right':'left');
        let j=i+2, rows=[]; while(j<lines.length&&lines[j].trim()&&lines[j].includes('|'))rows.push(tableRow(lines[j++]));
        const cell = (c,k,tag) => {const m=c.match(/^(.*?)\s*\{#([a-zA-Z0-9_-]+)\}\s*$/);const txt=m?m[1]:c;return `<${tag}${tag==='td'&&m?` id="${esc(m[2])}"`:''} style="text-align:${aligns[k]||'left'}">${inline(txt,opt)}</${tag}>`;};out.push(`<div class="mg-table-wrap" tabindex="0" role="region" aria-label="表格，可横向滚动"><table class="mg-table"><thead><tr>${head.map((c,k)=>cell(c,k,'th')).join('')}</tr></thead><tbody>${rows.map(r=>`<tr>${r.map((c,k)=>cell(c,k,'td')).join('')}</tr>`).join('')}</tbody></table></div>`);i=j;continue;
      }
      if(/^>\s?/.test(line)){let j=i,inner=[];while(j<lines.length&&(/^>\s?/.test(lines[j])||lines[j].trim()==='')){if(lines[j].trim()===''&&j+1<lines.length&&!/^>\s?/.test(lines[j+1]))break;inner.push(lines[j].replace(/^>\s?/,''));j++;}out.push(`<blockquote>${blocks(inner.join('\n'),opt,memo)}</blockquote>`);i=j;continue;}
      const ul=line.match(/^\s*[-*+]\s+(.*)$/), ol=line.match(/^\s*(\d+)[.)]\s+(.*)$/);
      if(ul||ol){
        const ordered=!!ol, tag=ordered?'ol':'ul', items=[]; let j=i, first=ordered?+ol[1]:1;
        while(j<lines.length){const m=ordered?lines[j].match(/^\s*\d+[.)]\s+(.*)$/):lines[j].match(/^\s*[-*+]\s+(.*)$/);if(!m)break;items.push(`<li>${inline(m[1],opt)}</li>`);j++;}
        out.push(`<${tag}${ordered&&first!==1?` start="${first}"`:''}>${items.join('')}</${tag}>`);i=j;continue;
      }
      if(/^\s*\{\{glossary\}\}\s*$/.test(line)){out.push('<div class="mg-glossary-auto" data-guide-glossary></div>');i++;continue;}
      let j=i, para=[]; while(j<lines.length&&lines[j].trim()&&!/^(```|#{1,4}\s|>\s?|\s*[-*+]\s+|\s*\d+[.)]\s+)/.test(lines[j])&&!/^\s*\|[^\n]*\|/.test(lines[j])&&!/^-{3,}\s*$/.test(lines[j])&&!/^!\[[^\]]*\]\([^)]*\)\s*$/.test(lines[j])){para.push(lines[j++].trim());}
      if(j===i){out.push(`<p>${inline(lines[i].trim(),opt)}</p>`);i++;}else{out.push(`<p>${para.map(x=>inline(x,opt)).join('<br>')}</p>`);i=j;}
    }
    return out.join('\n');
  }
  function render(md, opt){
    opt=Object.assign({file:'',assetBase:''},opt||{});
    const memo={ids:new Set(),headings:[]};
    const html=blocks(md,opt,memo);
    return {html,headings:memo.headings,plain:plainText(md)};
  }
  function plainText(md){
    return String(md||'').replace(/^```[\s\S]*?^```\s*$/gm,' ').replace(/^#{1,6}\s+/gm,'').replace(/^>\s?/gm,'').replace(/!\[([^\]]*)\]\([^)]*\)/g,'$1').replace(/\[([^\]]+)\]\([^)]*\)/g,'$1').replace(/[`*_~|]/g,'').replace(/\s+/g,' ').trim();
  }
  MW.Features=MW.Features||{};
  MW.Features.GuideMarkdown={render,inline,plainText,slug,stripMd,esc:MW.esc||esc,tableRow};
})(window.MW);
