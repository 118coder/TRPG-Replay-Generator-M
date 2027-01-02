"""Guide links should explain their destination without changing the current page."""
import os
from pathlib import Path
from test_round92_layout import run

def guide_preview(page, url):
    page.goto(url, wait_until='domcontentloaded')
    find,ev=page.locator,page.evaluate
    find('#homeDemo').click()
    tip=find('#guideLinkPreview')
    tip.wait_for(state='attached')
    proof=os.environ.get('MW_PREVIEW_PROOF')
    if proof:
        Path(proof).mkdir(parents=True,exist_ok=True)
    def snap(name):
        if proof:
            page.screenshot(path=str(Path(proof)/(name+'.png')))
    def over(locator,match=''):
        locator.hover()
        tip.wait_for(state='visible',timeout=2200)
        assert locator.get_attribute('aria-describedby') and 'guideLinkPreview' in locator.get_attribute('aria-describedby')
        title=tip.locator('strong').inner_text()
        text=tip.locator('span').inner_text()
        assert title and text and match in (title+text),(match,title,text)
        assert len(text)<=88 and '<img' not in text
        assert tip.evaluate("""e=>{const r=e.getBoundingClientRect();
          return r.top>=0&&r.left>=0&&r.right<=innerWidth&&r.bottom<=innerHeight}""")
        return title,text

    first=find('#guideScroll [data-guide-volume="first"]')
    over(first,'第一次上手')
    first.click()
    doc=find('#guideScroll [data-guide-doc="first/getting-started"]').first
    over(doc,'第一次上手')
    doc.click()
    article=find('#guideScroll [data-guide-doc-id="first/getting-started"]')
    article.wait_for()
    # The exact link marked in the user's illustration.
    regex=article.locator('a.mg-xref[data-guide-doc="advanced/regex"]').first
    page.set_viewport_size(dict(width=1460,height=870))
    requested=[]
    page.on('request',lambda request:requested.append(request.url))
    page.wait_for_timeout(200)
    requested.clear()
    pos=ev("document.querySelector('#guideScroll').scrollTop")
    title,text=over(regex,'时间戳')
    assert '正则表达式' in title and '替换' in text
    assert regex.get_attribute('data-guide-anchor')=='regex-entry'
    assert not [x for x in requested if x.split('?')[0].endswith(('.json','.md'))],requested
    assert pos==ev("document.querySelector('#guideScroll').scrollTop")
    snap('01-正则表达式悬停')
    tip.hover()
    page.wait_for_timeout(210)
    assert tip.is_visible()
    page.keyboard.press('Escape')
    assert not tip.is_visible() and article.is_visible() and not regex.get_attribute('aria-describedby')
    # Fast pass over a link, nested SVG hit, same-page TOC and keyboard focus.
    regex.hover()
    page.mouse.move(944,18)
    page.wait_for_timeout(350)
    assert not tip.is_visible()
    page.keyboard.press('Tab')
    regex.focus()
    tip.wait_for(state='visible',timeout=2200)
    assert regex.evaluate("e=>e===document.activeElement")
    page.keyboard.press('Escape')
    assert article.is_visible() and not tip.is_visible()
    over(find('#guideHeadings .mg-heading-link').nth(1))
    snap('02-章节说明')
    page.mouse.wheel(0,270)
    page.mouse.move(944,18)
    tip.wait_for(state='hidden',timeout=1200)
    over(regex,'时间戳')
    regex.click()
    find('#guideScroll [data-guide-doc-id="advanced/regex"]').wait_for()
    assert not tip.is_visible()
    over(find('[data-guide-back]'),'第一次上手')
    find('[data-guide-back]').click()
    article.wait_for()
    over(find('#guideTree [data-guide-doc="advanced/regex"]').first,'时间戳')
    page.set_viewport_size(dict(width=900,height=560))
    page.wait_for_timeout(150)
    assert not tip.is_visible()
    over(regex,'时间戳')
    snap('03-小窗口')
    page.keyboard.press('Escape')
    page.keyboard.press('Escape')
    find('#guideView').wait_for(state='detached')
    print('PASS guide home, article, section, pointer transfer, keyboard, history, 900px and Esc',flush=True)

    page.set_viewport_size(dict(width=1440,height=840))
    ev("()=>MW.Guide.open('first/getting-started')")
    search=find('#guideSearch')
    search.fill('正则表达式')
    result=find('#guideSearchResults [data-guide-doc="advanced/regex"]').first
    over(result,'正则表达式')
    search.fill('')
    assert not tip.is_visible()
    # There must be no overlap with the existing interactive glossary cards.
    ev("()=>MW.Guide.open('reference/glossary')")
    gloss=find('#guideScroll .mg-gloss-title-btn').first
    over(gloss)
    gloss.click()
    find('#guideCatalog[data-view=term]').wait_for()
    over(find('#guideHeadings [data-guide-anchor]').first)
    ev("()=>MW.Guide.open('advanced/board-battle')")
    over(find('#guideTree [data-guide-doc="advanced/regex"]').first)
    term=find('#guideScroll .mg-term').first
    term.hover()
    find('#guideTermPop').wait_for()
    assert not tip.is_visible()
    page.keyboard.press('Escape')
    ev("()=>MW.Guide.open('first/getting-started')")
    over(regex)
    ev("()=>MW.Guide.close()")
    assert tip.count()==0
    print('PASS search results, glossary terms, no duplicate popups after closing and reopening',flush=True)

    # Resolve each real article and navigation entry through the same renderer.
    # It reads the in-memory corpus and never fetches target pages individually.
    stats=ev("""async()=>{
      const loader=MW.Features.GuideLinkPreview;
      let captured;
      MW.Features.GuideLinkPreview={...loader,bind(args){captured=args;return loader.bind(args)}};
      try{await MW.Guide.open('first/getting-started')}finally{MW.Features.GuideLinkPreview=loader}
      const {c,main,route,app}=captured, resolve=loader.resolver(c,route,main);
      let docs=0,links=0,anchors=0,commands=0;
      const errors=[];
      for(const d of c.catalog.docs){
        const tree=app.querySelector('#guideTree [data-guide-doc="'+d.id+'"]');
        if(!tree){errors.push('tree:'+d.id);continue}
        tree.click();docs++;
        if(route.doc!==d.id)errors.push('route:'+d.id);
        for(const link of app.querySelectorAll('#guideScroll [data-guide-doc],#guideScroll [data-guide-anchor],#guideScroll [data-guide-term-page],#guideHeadings [data-guide-anchor]')){
          const info=resolve(link);
          if(!info?.title||!info.text||info.text.includes('[object Object]'))errors.push(d.id+' '+link.outerHTML.slice(0,108));
          if(link.matches('.mg-cmd-ref'))commands++;
          if(link.dataset.guideAnchor)anchors++;
          links++;
        }
      }
      return {docs,links,anchors,commands,errors:errors.slice(0,10),total:c.catalog.docs.length};
    }""")
    print('VISITED',stats,flush=True)
    assert stats['docs']==stats['total'] and stats['links']>=150 and not stats['errors'],stats
    ev("()=>MW.Guide.close()")

if __name__=='__main__':
    run(guide_preview)
