"""Exercise the real four workspaces at laptop sizes using a disposable sample."""
import json
import tempfile
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, idle

REPORT = ROOT / 'qa-report' / 'layout'
MEASURE = """() => {
 const visible=n=>n.getClientRects().length&&getComputedStyle(n).visibility!=='hidden'&&n.offsetWidth&&n.offsetHeight;
 const box=n=>{const {left,top,right,bottom,width,height}=n.getBoundingClientRect();return [left,top,right,bottom,width,height].map(Math.round)};
 const label=n=>n.id||n.getAttribute('aria-label')||n.dataset.cm||n.innerText.trim().slice(0,15)||n.className;
 const ctrls=[...document.querySelectorAll('button,input,select,[role=tab]')].filter(visible);
 const rows=[...document.querySelectorAll('header,.tl-head,.tl-map,.cm-tools,.cm-head,.cm-transport,.avg-head,.avg-top,.stage-topbar,.transport,.dock-head,.echo-toolbar,.cm-ribbon,.en-toolbar,[role=toolbar]')].filter(visible);
 const results=rows.map(row=>{const btns=ctrls.filter(el=>row.contains(el));return {id:row.id||row.className,rect:box(row),over:row.scrollWidth-row.clientWidth,n:btns.length,masked:btns.filter(b=>{const [x,y,,,w,h]=box(b),top=document.elementFromPoint(x+w/2,y+h/2);return !b.contains(top)&&!b.disabled}).map(label)};});
 return {mode:MW.S.mode,docWidth:document.documentElement.scrollWidth,viewport:[innerWidth,innerHeight],count:ctrls.length,rows:results,menu:ctrls.filter(el=>el.closest('#modeSwitch,.top-actions')).map(el=>[label(el),...box(el)])};
}"""


def snapshot(page, name):
    idle(page, 250)
    page.screenshot(path=str(REPORT / (name+'.png')),animations='disabled')
    return page.evaluate(MEASURE)


def open_mode(page, mode):
    page.evaluate('async m=>{await MW.setMode(m)}',mode)
    page.wait_for_function('m=>MW.S.mode===m&&document.body.dataset.mode===m',arg=mode)
    if mode=='stage':
        page.evaluate("async()=>{await MW.Composer.enter();await MW.Composer.run('page:edit')}")
        page.wait_for_selector('#cmTracks .cm-ruler')
    if mode=='avg':page.wait_for_selector('#avgBlocks [data-blk]')
    idle(page)


def exercise(page,url):
    page.goto(url+'?mode=pro',wait_until='domcontentloaded')
    page.wait_for_function('()=>!!window.MW?.S?.tl?.segments?.length')
    if page.locator('#modalRoot.open').count():page.locator('#modalRoot .modal-close').first.click()
    page.evaluate('()=>{delete document.body.dataset.home}')
    result={};original=page.evaluate('()=>MW.S.doc.rgl')
    for mode in ('normal','pro','avg','stage'):
        open_mode(page,mode)
        for w,h in [(1600,900),(1280,720),(1024,680)]:
            page.set_viewport_size({'width':w,'height':h});name=mode+str(w)
            result[name]=snapshot(page,name)
            assert result[name]['mode']==mode
    assert original==page.evaluate('()=>MW.S.doc.rgl')
    (REPORT / 'geometry.json').write_text(json.dumps(result,ensure_ascii=False,indent=1),encoding='utf-8')
    print('PASS four real workspaces at 1600, 1280 and 1024 px')


def run(test=exercise):
    REPORT.mkdir(exist_ok=True,parents=True)
    tmp=ROOT/'.build-tmp';tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='layout92-',dir=tmp)as path:
        proc,url=start_server(path)
        try:
            with sync_playwright() as pw:
                browser=pw.chromium.launch(channel='msedge',headless=True,args=['--autoplay-policy=no-user-gesture-required'])
                page=browser.new_page(base_url=url,viewport={'width':1600,'height':900})
                page.set_default_timeout(12000);errors=[]
                page.on('pageerror',lambda err:errors.append(str(err)[:410]))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                try:
                    test(page,url);idle(page);assert not errors,errors
                except Exception:
                    print('ERRORS',errors,'UI',page.evaluate('()=>[document.body.dataset.mode,document.activeElement.id,document.body.innerText.slice(-370)]'))
                    page.screenshot(path=str(REPORT/(test.__name__+'-error.png')));raise
                finally:browser.close()
        finally:proc.terminate();proc.wait(timeout=10)


if __name__=='__main__':run()
