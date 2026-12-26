"""Exercise review playback, stage keyboard selection and rollback on a disposable project."""
import tempfile
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, fresh, idle
from test_round88_sections import MAIN, SFX, setup, raw
from test_round89_editing import reset


def review(page):
    reset(page)
    press=page.keyboard.press
    script=raw(page)
    time=lambda:page.evaluate('()=>MW.S.time')
    btn=page.locator('#tlReview')
    band=page.locator('#tlRuler .tl-review-band')
    page.locator(MAIN).click()
    press('x')
    assert btn.inner_text()=='60 帧',btn.get_attribute('title')
    press('Shift+i');assert time()==0,time()
    press('Shift+o');assert time()==59,time()
    width=band.evaluate('e=>parseFloat(e.style.width)')
    page.evaluate('()=>MW.Timeline.setZoom(180)')
    assert band.evaluate('e=>getComputedStyle(e).pointerEvents')=='none'
    assert band.evaluate('e=>parseFloat(e.style.width)')>width
    press('Alt+x');assert not band.count()
    page.evaluate('()=>MW.seekFrame(7,{select:false})');press('o')
    page.evaluate('()=>MW.seekFrame(12,{select:false})');press('i')
    assert btn.inner_text()=='1 帧',btn.get_attribute('title')
    page.evaluate('()=>{MW.S.loop=true; MW.seekFrame(22,{select:false});document.activeElement.blur()}')
    press('o');press('Shift+Space')
    page.wait_for_function('()=>!MW.S.playing && MW.S.time===22')
    assert page.evaluate('()=>MW.S.loop') and btn.inner_text()=='11 帧'
    # A manual seek must disarm the one-shot end stop even when playback resumes.
    press('Alt+x');page.locator(MAIN).click();press('Shift+Space')
    page.wait_for_function('()=>MW.S.playing')
    page.evaluate('()=>MW.seekFrame(58,{select:false})')
    assert not page.evaluate('()=>MW.S.playing') and not band.count()
    page.evaluate('()=>MW.play()');page.wait_for_function('()=>MW.S.time>61');page.evaluate('()=>{MW.pause();MW.S.loop=false;MW.seekFrame(12)}')
    press('Control+ArrowRight');assert time()==60,time()
    press('Control+ArrowLeft');assert time()==5,time()
    press('Control+ArrowLeft');press('Control+ArrowLeft');assert time()==0,time()
    box=page.locator('#tlJump')
    press('/');assert box.evaluate('e=>e===document.activeElement')
    box.fill('+12f');press('Enter');assert time()==12,time()
    box.fill('-1s');press('Enter');assert time()==0,time()
    press('Escape');assert box.input_value()=='' and box.evaluate('e=>e===document.activeElement')
    press('Escape');assert box.evaluate('e=>e!==document.activeElement')
    page.evaluate("""()=>{
      const modal=document.createElement('dialog');modal.id='r90-test';document.body.append(modal);modal.showModal();
      for(const key of ['Delete','i','m','k'])document.body.dispatchEvent(new KeyboardEvent('keydown',{key,ctrlKey:key==='k',bubbles:true,cancelable:true}));
      modal.close();modal.remove();
      for(const opts of [{key:'i',isComposing:true},{key:'m',repeat:true},{key:'k',ctrlKey:true,repeat:true}])
        document.body.dispatchEvent(new KeyboardEvent('keydown',{...opts,bubbles:true,cancelable:true}));
    }""")
    assert raw(page)==script and not band.count() and page.evaluate('()=>MW.Timeline.markers().length')==1
    page.evaluate("""()=>{MW.S.doc.overrides.markers=['甲','乙'].map((name,i)=>({id:String(i+1),name:'同一刻'+name,frame:16}));}""")
    press('/');box.fill('同一刻')
    for key,who in [('Enter','甲'),('Enter','乙'),('Shift+Enter','甲')]:
        press(key);assert time()==16 and '同一刻'+who in page.locator('#toastRoot .toast').last.inner_text()
    press('Escape');press('Escape')
    press('F1');table=page.locator('#modalRoot.open .kv-table').inner_text()
    assert '复看范围或选段一次' in table and '微调所选属性点' in table and 'Ctrl+←' in table
    page.locator('#modalRoot .modal-close').click()
    print('PASS 同帧搜索正反向导航、两种模式的快捷键帮助')
    print('PASS 大节预览、反向设点、缩放、含末帧单次复看、手动定位解锁、音效切口、相对定位及浮层保护')
    setup(page);script=raw(page)
    node=page.locator(SFX);node.click()
    start,length=node.evaluate('e=>[+e.dataset.start,+e.dataset.frames]')
    press('x');press('Shift+i');assert time()==start,(time(),start)
    press('Shift+o');assert time()==start+length-1,(time(),start,length)
    assert raw(page)==script
    node.hover();box=node.bounding_box();page.mouse.down()
    page.mouse.move(box['x']+box['width']/2+44,box['y']+box['height']/2,steps=5)
    assert node.evaluate('e=>!!e.style.transform'),'音效未进入拖动预览'
    page.evaluate("()=>window.dispatchEvent(new Event('blur'))");page.mouse.up()
    assert raw(page)==script and not node.evaluate('e=>!!e.style.transform')
    node.dblclick();page.wait_for_selector('#tlClipPop:not([hidden])')
    page.locator('#tlClipPop [data-cp-act="apply"]').focus();press('Delete');press('Control+k')
    assert raw(page)==script and page.locator('#tlClipPop').is_visible()
    press('Escape');assert not page.locator('#tlClipPop').is_visible()
    print('PASS 音效拖动预览失焦即撤销、片段浮窗不穿透删除和切片')
    fresh(page);assert not band.count()
    print('PASS 同名音效精确取小节、换工程清范围、剧本不变')


def stage(page):
    press=page.keyboard.press
    page.evaluate("async()=>{await MW.setMode('stage');await MW.Composer.enter();await MW.Composer.run('page:edit');}")
    page.wait_for_selector('#cmTracks .cm-ruler')
    a,b,c=page.evaluate("""async()=>{
      const c=MW.Composer,ids=[];
      for(const name of ['匹配甲','匹配乙','其他丙']){
        await c.run('binContainer:文字'); c.layer.name=name; ids.push(c.layer.id);
      }
      c.doc.extra??={};c.doc.extra.workArea={in:4,out:29};c.reflow();
      const input=document.querySelector('#cmFrame');input.value=8;input.dispatchEvent(new Event('change',{bubbles:true}));
      document.activeElement.blur();return ids;
    }""")
    head=lambda:page.evaluate('()=>MW.Composer.head')
    selected=lambda:page.evaluate('()=>MW.Composer.layer.id')
    state=lambda:page.evaluate('()=>JSON.stringify(MW.Composer.doc)')
    assert head()==8
    press('/');q=page.locator('#cmTlFilter');assert q.evaluate('e=>e===document.activeElement')
    q.fill('不存在的图层');assert page.locator('#cmTlCount').inner_text()=='无匹配'
    q.fill('匹配');assert page.locator('#cmTlCount').inner_text()=='2 层'
    q.blur();before=state();press('Delete');assert before==state(),'误删被筛掉的图层'
    press('/');press('Enter');first=selected();assert first in [a,b]
    press('Enter');assert selected()!=first and selected() in [a,b]
    press('Shift+Enter');assert selected()==first and head()==8
    q.blur();press('Control+a')
    assert page.locator('#cmTracks .cm-layer-row.multi-sel').count()==2
    def label(i):return page.locator(f'#cmTracks .cm-layer-name[data-layer-name="{i}"]')
    label(first).click(modifiers=['Control']);assert selected()!=first
    label(first).click(modifiers=['Shift']);assert page.locator('#cmTracks .cm-layer-row.multi-sel').count()==2
    press('/');press('Escape');assert not q.input_value() and q.evaluate('e=>e===document.activeElement')
    press('Escape');assert q.evaluate('e=>e!==document.activeElement')
    press('Shift+Home');assert head()==4,head()
    press('Shift+End');assert head()==28,head()
    page.evaluate("""ids=>{
      const c=MW.Composer;
      ids.forEach((id,i)=>{const layer=c.doc.layers.find(l=>l.id===id);MW.SceneEngine.setFlipKey(layer,i?6:3,true,false);});
      c.reflow();
    }""",[a,b])
    press('Home');press('k');assert head()==3,head()
    press('k');assert head()==6,head()
    press('j');assert head()==3,head()
    print('PASS 搜索循环、保持时间、可见行 Ctrl+A / Shift 连选、移除主选择、隐藏层防误删和工作区')
    label(c).click()
    page.evaluate("""async()=>{
      const c=MW.Composer,l=c.layer,pt=MW.Features.Scene.PropTracks;
      l.a=0;l.b=Math.min(c.doc.n-1,55);l.keys=l.keys.filter(k=>k.t===0);
      MW.SceneEngine.setFlipKey(l,7,true,false);
      for(const [prop,t] of [['x',10],['x',22],['y',14]])pt.setKey(l,prop,null,t,100+t,undefined,MW.SceneEngine.newId);
      if(!document.querySelector(`[data-row="${l.id}"].expanded`))await c.run('expand:'+l.id);
      c.reflow();document.activeElement.blur();
    }""")
    press('Home');press('k');assert head()==7,head()
    press('k');assert head()==10,head()
    press('j');assert head()==7,head()
    press('Control+ArrowRight');assert head()==page.evaluate('()=>MW.Composer.layer.b')
    press('Control+ArrowLeft');assert head()==0
    def dot(prop,t):return page.locator(f'.cm-prop-dot[data-owner="{c}"][data-token="p:{prop}"][data-prop-key="{t}"]')
    times=lambda:page.evaluate("()=>['x','y'].map(p=>MW.Features.Scene.PropTracks.entryOf(MW.Composer.layer,p,null)?.keys.map(k=>k.t)||[])")
    old=[[10,22],[14]]
    dot('x',10).click();dot('y',14).click(modifiers=['Shift'])
    assert page.locator('.cm-prop-dot.picked').count()==2
    press('Alt+ArrowRight');assert times()==[[11,22],[15]],times()
    press('Alt+Shift+ArrowRight');assert times()==[[21,22],[25]],times()
    press('Alt+ArrowRight');assert times()==[[21,22],[25]],times()
    press('Control+z');assert times()==[[11,22],[15]] and not page.locator('.cm-prop-dot.picked').count()
    press('Control+z');assert times()==old and page.evaluate('()=>MW.Composer.canRedo')
    dot('x',10).click();press('Escape');assert not page.locator('.cm-prop-dot.picked').count()
    print('PASS 翻转/属性关键帧与图层切口导航、跨属性批移、碰撞整组拒绝、一次撤销和 Esc 清选点')
    for event in ['escape','blur','pointercancel']:
        node=dot('x',10);node.scroll_into_view_if_needed();before=state()
        node.evaluate("""el=>{const r=el.getBoundingClientRect(),x=r.left+r.width/2,y=r.top+r.height/2;
          for(const [obj,type,dx] of [[el,'pointerdown',0],[window,'pointermove',67]])
            obj.dispatchEvent(new PointerEvent(type,{pointerId:90,clientX:x+dx,clientY:y,bubbles:true,button:0,buttons:1}));}""")
        assert state()!=before,('未触发拖动',event,times())
        if event=='escape':press('Escape')
        elif event=='blur':page.evaluate("()=>window.dispatchEvent(new Event('blur'))")
        else:page.evaluate("()=>window.dispatchEvent(new PointerEvent('pointercancel',{pointerId:90}))")
        assert state()==before and page.evaluate('()=>MW.Composer.canRedo'),(event,times())
    press('Control+y');assert times()==[[11,22],[15]]
    press('Control+z');assert times()==old
    dot('x',10).click();page.evaluate('()=>{MW.Composer.layer.lock=true;MW.Composer.reflow()}')
    press('Delete');press('Alt+ArrowRight');assert times()==old
    page.evaluate('()=>{MW.Composer.layer.lock=false;MW.Composer.reflow()}')
    press('Delete');assert times()==[[22],[14]],times()
    before=state();page.evaluate("()=>document.body.dispatchEvent(new KeyboardEvent('keydown',{key:'Delete',repeat:true,bubbles:true}))")
    assert state()==before
    print('PASS 拖动后 Esc、失焦、指针取消均还原且可重做，锁定拒绝与长按防误删')


def main():
    tmp=ROOT/'.build-tmp';tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='r90-',dir=tmp) as path:
        proc,url=start_server(path)
        try:
            with sync_playwright() as pw:
                browser=pw.chromium.launch(channel='msedge',headless=True,args=['--autoplay-policy=no-user-gesture-required'])
                page=browser.new_page(base_url=url,viewport={'width':1580,'height':960})
                page.set_default_timeout(12000)
                errors=[];page.on('pageerror',lambda e:errors.append(e.stack or str(e)))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                page.goto(url+'?mode=pro',wait_until='domcontentloaded')
                page.wait_for_function('()=>!!window.MW?.S?.tl?.segments?.length')
                if page.locator('#modalRoot.open').count():page.locator('#modalRoot .modal-close').click()
                try:
                    review(page);stage(page);idle(page);assert not errors,errors
                except Exception:
                    print('ERRORS',errors,'STATE',page.evaluate('()=>[MW.S.mode,MW.S.time,MW.Composer.active&&MW.Composer.head,document.activeElement.id,document.body.innerText.slice(-650)]'))
                    raise
                finally:browser.close()
        finally:proc.terminate();proc.wait(timeout=10)


if __name__=='__main__':main()
