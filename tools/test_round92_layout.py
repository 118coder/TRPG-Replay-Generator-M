"""Exercise the five workspaces at laptop sizes using a disposable sample."""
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
 const rows=[...document.querySelectorAll('header,.tl-head,.tl-map,.cm-tools,.cm-head,.cm-player,#cmMenuBar,#cmToolStrip,.cm-transport,.avg-head,.avg-top,.stage-topbar,.transport,.dock-head,.echo-toolbar,.cm-ribbon,.en-toolbar,[role=toolbar]')].filter(visible);
 const results=rows.map(row=>{const btns=ctrls.filter(el=>row.contains(el));return {id:row.id||row.className,rect:box(row),over:row.scrollWidth-row.clientWidth,n:btns.length,masked:btns.filter(b=>{const [x,y,,,w,h]=box(b),top=document.elementFromPoint(x+w/2,y+h/2);return !b.contains(top)&&!b.disabled}).map(label)};});
 return {mode:MW.S.mode,docWidth:document.documentElement.scrollWidth,viewport:[innerWidth,innerHeight],count:ctrls.length,rows:results,menu:ctrls.filter(el=>el.closest('#modeSwitch,.top-actions')).map(el=>[label(el),...box(el)])};
}"""



def portable_zip(z, folder=None):
    """Check a 第 116 轮 portable project ZIP: <工程>/<工程>.emprojects + media/... + README.txt + 素材索引.json."""
    import gzip, struct, zlib
    names=z.namelist()
    tops={n.split('/',1)[0] for n in names if n}
    assert len(tops)==1,sorted(tops)[:6]
    folder=folder or next(iter(tops))
    assert folder in tops,(folder,sorted(tops)[:6])
    em_name=f'{folder}/{folder}.emprojects'
    assert em_name in names and f'{folder}/README.txt' in names and f'{folder}/素材索引.json' in names,names[:8]
    assert all(n.startswith(folder+'/') for n in names if n),names[:8]
    raw=z.read(em_name)
    assert raw.startswith(b'EMPROJ3\n'),raw[:8]
    flags,hlen,hcrc,pcrc,rlen=struct.unpack('<IIIIQ',raw[8:32])
    header=raw[32:32+hlen];body=raw[32+hlen:]
    assert (zlib.crc32(header)&0xffffffff)==hcrc and (zlib.crc32(body)&0xffffffff)==pcrc
    data=gzip.decompress(body) if (flags&1) else body
    assert len(data)==rlen
    env=json.loads(data.decode('utf8'))
    assert env.get('format')=='emprojects' and env.get('version')==3,env.get('format')
    doc={**env['project'],**env['doc']}
    index=json.loads(z.read(f'{folder}/素材索引.json'))
    assert index.get('projectFile')==f'{folder}.emprojects',index.get('projectFile')
    return folder,doc,index,names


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
    for mode in ('normal','pro','avg','battle','stage'):
        open_mode(page,mode)
        for w,h in [(1600,900),(1280,720),(1024,680)]:
            page.set_viewport_size({'width':w,'height':h});name=mode+str(w)
            result[name]=snapshot(page,name)
            assert result[name]['mode']==mode
            if mode=='battle':
                assert page.locator('#btDatabase #btCreate').is_visible()
                assert page.locator('#btDatabase [data-bt-tab]').count()==2
                assert not page.locator('#battleEditor, #btCanvas').count()
                assert not page.evaluate('()=>MW.BattleWorkspace.started||MW.BattleWorkspace.unsaved')
                assert not page.locator('#modalRoot.open, #workspace:visible').count()
                assert not next(r for r in result[name]['rows'] if r['id']=='topbar')['masked']
    wait=page.wait_for_function;loc=page.locator
    wait("()=>document.body.dataset.cmPage==='edit'")
    for w in [1024,1280,1600]:
        data=result['stage'+str(w)]
        bars=[x for x in data['rows'] if x['id'] in ('cmHead','cmMenuBar','cmToolStrip','cm-line cm-player','cm-line cm-tools')]
        print('bars',w,bars,flush=True)
        assert len(bars)==5 and all(not b['masked'] and b['over']<=2 for b in bars),bars
    original_stage=page.evaluate('()=>MW.SceneEngine.encode(MW.Composer.doc)')
    loc('[data-cm-more=cmCreateMore]').click();loc('#cmCreateMore [data-cm=dialogue]').wait_for()
    page.keyboard.press('Delete');page.keyboard.press('Escape');loc('#cmCreateMore').wait_for(state='hidden')
    assert page.evaluate('()=>MW.SceneEngine.encode(MW.Composer.doc)')==original_stage
    loc('[data-cm-more=cmPlaybackMore]').click();loc('#cmPreviewRes').select_option('0.5');page.keyboard.press('Escape')
    loc('#cmPlaybackMore').wait_for(state='hidden')
    loc('[data-cm-more=cmLayerMore]').click();loc('#cmLayerMore [data-cm=up]').wait_for();page.keyboard.press('Escape')
    loc('[data-cm=goPresets]').click();wait("()=>!!document.querySelector('#cmLibrary').offsetWidth && document.activeElement.id==='cmSearch'")
    loc('#swDrawer').click();loc('#cmLibrary').wait_for(state='hidden')
    loc('[data-cm=goProps]').click();wait("()=>document.activeElement.dataset.token==='p:x' && document.querySelector('#cmTracks [data-token=\"p:o\"]')")
    size=loc('#cmCanvas').bounding_box();assert size['height']>=225,size
    loc('#cmFocusPreview').click();wait("()=>!document.querySelector('#cmTracks').offsetWidth")
    assert loc('#cmCanvas').bounding_box()['height']>size['height']+80
    snapshot(page,'focus');page.keyboard.press('Escape');loc('#cmTracks').wait_for()
    loc('#cmResize').focus();page.keyboard.press('ArrowDown');assert loc('#cmCanvas').bounding_box()['height']>size['height']
    page.keyboard.press('Home');assert abs(size['height']-loc('#cmCanvas').bounding_box()['height'])<2
    loc('#cmHead [data-cm="page:hub"]').click();snapshot(page,'hub1024')
    loc('#cmHead [data-cm="page:templates"]').click();snapshot(page,'templates1024')
    loc('#cmHead [data-cm="page:rack"]').click();snapshot(page,'rack1024')
    grid=loc('#crGrid').bounding_box();card=loc('#crGrid .cr-card').first.bounding_box();preview=loc('#crPreviewCanvas').bounding_box()
    assert grid['height']>=285 and card['y']+card['height']<=grid['y']+grid['height']+1,(grid,card)
    assert preview['x']>=grid['x']+grid['width']-1 and preview['y']+preview['height']<680,(grid,preview)
    loc('#cmHead [data-cm="tab:效果预设"]').click();loc('#cmTlFilter').fill('没有这个图层')
    loc('#cmHead [data-cm="page:hub"]').click();loc('[data-cm="hubQuick:duet"]').click()
    wait("()=>!document.querySelector('#cmTlFilter').value && document.querySelectorAll('#cmTracks [data-row]').length>=2")
    snapshot(page,'duet1024')
    page.evaluate("async()=>{await MW.setMode('pro');const call=MW.api.perfCatalog;let release;const blocked=new Promise(resolve=>release=resolve);MW.api.perfCatalog=async()=>{await blocked;return call()};try{const p=MW.setMode('stage');await MW.setMode('normal');release();await p;}finally{MW.api.perfCatalog=call;}}")
    wait("()=>MW.S.mode==='normal'&&!MW.Composer.active&&!document.body.dataset.composer")
    assert original==page.evaluate('()=>MW.S.doc.rgl')
    (REPORT / 'geometry.json').write_text(json.dumps(result,ensure_ascii=False,indent=1),encoding='utf-8')
    print('PASS five real workspaces at 1600, 1280 and 1024 px')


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
