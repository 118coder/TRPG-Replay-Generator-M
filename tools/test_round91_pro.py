"""Exercise review playback, stage keyboard selection and rollback on a disposable project."""
import tempfile
import base64
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, fresh, idle
from test_round88_sections import MAIN, SFX, setup, raw
from test_round89_editing import reset


from pathlib import Path
from test_round89_editing import speech
from test_round88_sections import VOICE, BUBBLE, hit


def menu(page,selector,label):
    page.locator(selector).first.dispatch_event('contextmenu',{'clientX':550,'clientY':455,'bubbles':True})
    page.evaluate('text=>cmd91(text)',label)


def option(page,name):
    page.locator('#tlReview').click();page.evaluate('text=>cmd91(text)',name)


def drag(page,selector,frames,mod=None,preview=None):
    loc=page.locator(selector).first;loc.scroll_into_view_if_needed();r=loc.bounding_box();x=r['x']+r['width']/2;y=r['y']+r['height']/2
    if mod:page.keyboard.down(mod)
    try:
        page.mouse.move(x,y);page.mouse.down();page.mouse.move(x+frames*page.evaluate('()=>MW.Timeline.zoom/MW.S.tl.fps'),y,steps=4)
        if preview:assert page.locator(preview).count(),preview
    finally:
        page.mouse.up()
        if mod:page.keyboard.up(mod)
    idle(page,250)


def multi(page):
    reset(page);first=page.locator(MAIN);second=page.locator(MAIN.replace('"1"','"2"'))
    def spans():return page.evaluate('()=>MW.S.tl.stmts.filter(x=>x.frames).map(x=>[x.start,x.frames])')
    old=spans();assert old==[[0,60],[60,72],[132,40]],old
    drag(page,MAIN+' .trim-r',6,'Shift','.tl-trim-pair')
    a,b,c=spans();assert a[1]>60 and a[1]+b[1]==132 and c==old[-1],spans()
    assert not page.locator('.tl-trim-pair').count()
    hit(page,'Control+z');assert spans()==old
    first.click();second.click(modifiers=['Shift']);assert page.locator('.tl-batch').count()==2
    drag(page,MAIN,-4);assert old==spans()
    drag(page,MAIN,5);a,b,c=spans();assert a[0]>0 and b[0]-a[0]==60 and c==old[-1],spans()
    page.evaluate('()=>MW.Timeline.moveLineStart(1,3)');idle(page)
    assert spans()[0][0]==a[0]+3 and spans()[1:]==[b,c],spans()
    hit(page,'Control+z');assert spans()==[a,b,c]
    hit(page,'Control+z');assert spans()==old
    first.scroll_into_view_if_needed();first.evaluate("""el=>{const l=el.parentElement,r=el.getBoundingClientRect(),x=r.left+12,y=r.top;
      for(const [type,dx,dy] of [['pointerdown',0,-1],['pointermove',r.width+20,8],['pointerup',r.width+20,8]])l.dispatchEvent(new PointerEvent(type,{pointerId:83,clientX:x+dx,clientY:y+dy,bubbles:true,button:0,buttons:1}));}""")
    assert page.locator('.tl-batch').count()==2
    hit(page,'Escape');assert not page.locator('.tl-batch').count()
    page.evaluate('()=>{MW.ensureOv(2).editStart=66;return MW.compileNow()}');idle(page)
    first.evaluate("""el=>{const r=el.getBoundingClientRect();el.parentElement.dispatchEvent(new MouseEvent('dblclick',{bubbles:true,clientX:r.right+8,clientY:r.top+3}))}""")
    assert '6 帧' in page.locator('.tl-gap').inner_text()
    page.locator('.tl-gap').click();idle(page)
    assert spans()==[[0,60],[60,72],[126,40]],spans()
    hit(page,'Control+z');assert spans()[1][0]==66
    page.evaluate(r"""async()=>{const s=MW.S;s.doc.rgl=Array(202).fill('[小黑.default]:测试').join('\n');
      s.doc.overrides.lines=Object.fromEntries(Array.from({length:202},(_,i)=>[i+1,{duration:60,...(i?{editStart:i*60+12}:{})}]));
      await MW.compileNow();MW.seekFrame(0);MW.Timeline.setZoom(120);MW.Timeline.render();}""");idle(page)
    first.scroll_into_view_if_needed();r=first.bounding_box()
    assert page.locator('#tlLanes [data-lane="main"] .clip').count()<202
    page.mouse.dblclick(r['x']+r['width']+20,r['y']+r['height']/2)
    assert '12 帧' in page.locator('.tl-gap').inner_text()
    page.locator('.tl-gap').click();idle(page)
    assert spans()==[[i*60,60] for i in range(202)],spans()[-3:]
    hit(page,'Control+z');assert spans()[-1][0]==201*60+12
    print('PASS P32/34/35/36/47 框选、整体移动与越界、空隙、滚动剪辑和双帧预览')
    setup(page);old=raw(page)
    page.locator(VOICE).click();page.locator(SFX).click(modifiers=['Shift'])
    assert page.locator('.tl-batch').count()==2
    page.evaluate("()=>{window.confirm91=MW.native.confirm;MW.native.confirm=async msg=>{window.asked91=msg;return true}}")
    hit(page,'Delete');assert page.evaluate("()=>asked91.includes('音效')&&asked91.includes('配音')")
    assert 'voice.wav' not in raw(page) and '提示;4' in raw(page) and '提示;40' not in raw(page) and '测试第一句' in raw(page),raw(page)
    hit(page,'Control+z');assert raw(page)==old
    page.evaluate('()=>{MW.native.confirm=confirm91}')
    print('PASS P33 混选删除按轨确认、同名音效和独立语音一次撤销')


def guide(page):
    reset(page)
    page.evaluate(r"""()=>{window.drag91=(kind,id,type='dragover',extra={})=>{
      const dt=new DataTransfer();dt.setData('application/x-mw-asset',JSON.stringify({kind,name:kind==='video'?'impact.webm':'提示',path:'@builtin/impact.webm'}));
      const row=document.querySelector(`#tlLanes [data-lane="${id}"]`),r=row.getBoundingClientRect();
      row.dispatchEvent(new DragEvent(type,{bubbles:true,cancelable:true,dataTransfer:dt,clientX:r.left+18,clientY:r.top+6,...extra}));
      return [document.querySelectorAll('.tl-drop-target').length,document.querySelector('.tl-drop-band')?.offsetWidth||0,document.querySelector('.tl-gesture-tip')?.textContent||''];};}""")
    count,w,msg=page.evaluate("()=>drag91('video','sfx')");assert count==0 and '不接收' in msg,(count,w,msg)
    count,w,msg=page.evaluate("()=>drag91('video','video')");assert count==1 and w>10,(count,w,msg)
    page.evaluate("()=>drag91('video','video','drop')");page.wait_for_function("()=>MW.S.tl.cues.some(c=>c.kind==='video')");idle(page)
    count,w,msg=page.evaluate("()=>drag91('video','video','dragover',{altKey:true})");assert '覆盖' in msg and page.locator('.tl-affected').count(),msg
    count,w,msg=page.evaluate("()=>drag91('video','video','dragover',{shiftKey:true})");assert '插入' in msg and page.locator('.tl-affected').count(),msg
    page.evaluate("()=>document.dispatchEvent(new Event('dragend'))");assert not page.locator('.tl-drop-band,.tl-affected').count()
    page.evaluate("()=>{window.askDrop=MW.native.confirm;MW.native.confirm=async()=>true;drag91('video','video','drop',{shiftKey:true})}")
    page.wait_for_function("()=>MW.S.tl.cues.filter(c=>c.kind==='video').length===2");idle(page)
    cuts=lambda:page.evaluate("()=>MW.S.tl.cues.filter(c=>c.kind==='video').map(c=>c.start).sort((a,b)=>a-b)")
    before=cuts();assert before[1]-before[0]==90,before
    page.evaluate("()=>drag91('video','video','drop',{altKey:true})");idle(page,450)
    assert cuts()==before and raw(page).count('[小白.default]')==3,raw(page)
    page.evaluate("()=>{MW.native.confirm=askDrop;MW.S.ui.timelineMode='normal';MW.Timeline.render()}")
    group=page.locator('#tlLanes [data-group="special"]')
    if group.get_attribute('aria-expanded')=='true':group.evaluate('el=>el.click()')
    group.scroll_into_view_if_needed()
    group.evaluate("""el=>{const dt=new DataTransfer();dt.setData('application/x-mw-asset',JSON.stringify({kind:'video',name:'impact.webm',path:'@builtin/impact.webm'}));
      const b=el.getBoundingClientRect();el.dispatchEvent(new DragEvent('dragover',{bubbles:true,cancelable:true,dataTransfer:dt,clientX:b.left+80,clientY:b.top+b.height/2}));}""")
    page.wait_for_function("()=>document.querySelector('#tlLanes [data-group=special]').getAttribute('aria-expanded')==='true'")
    idle(page,240);assert group.get_attribute('aria-expanded')=='true'
    page.evaluate("()=>document.dispatchEvent(new Event('dragend'))");assert group.get_attribute('aria-expanded')=='false'
    page.evaluate("()=>{MW.S.ui.timelineMode='pro';MW.Timeline.setZoom(640);MW.Timeline.render();const el=document.querySelector('#tlScroll');el.scrollLeft=0}")
    idle(page);page.evaluate("()=>{const el=document.querySelector('#tlScroll'),r=el.getBoundingClientRect();el.scrollLeft=0;drag91('video','video','dragover',{clientX:r.right-10,clientY:r.top+r.height/2})}")
    page.wait_for_function("()=>document.querySelector('#tlScroll').scrollLeft>10");page.evaluate("()=>document.dispatchEvent(new Event('dragend'))")
    print('PASS P26–30 落位限制、临时展开还原、边缘滚动、整段预览和实际插入覆盖')


def audio(page,path):
    reset(page);source=Path(path,'pulse.wav');source.write_bytes(speech())
    # Import the test take through the recording API, not an unregistered disk path.
    page.evaluate(r"""async data=>{
      const payload={fps:30,sources:[{data}],parts:[{index:0,fromMs:0,toMs:1500}]};
      const preview=await MW.api.voiceEdit({...payload,action:'preview'});
      const path=(await MW.api.voiceEdit({...payload,action:'apply',receipt:preview.receipt})).montage.output;
      MW.S.doc.rgl=`[小白.default]:测试{'${path}';*1.5}{提示;3}{提示;4}\n[小白.default]:结束`;
      MW.S.doc.overrides.lines={1:{duration:70,voiceClip:{start:2,frames:24,sourceIn:0}},2:{duration:40}};
      await MW.compileNow();MW.Timeline.render();window.prompt91=MW.native.prompt;MW.native.prompt=async()=> '3';
    }""",base64.b64encode(source.read_bytes()).decode());idle(page)
    menu(page,VOICE,'自动分轨');assert page.locator('#tlLanes .sfx[data-subtrack="2"]').count()
    menu(page,VOICE,'滑移素材');assert page.evaluate('()=>MW.getOv(1).voiceClip.sourceIn')==3
    menu(page,VOICE,'切换字幕');menu(page,VOICE,'切换字幕');assert page.evaluate('()=>MW.S.time')>0
    page.evaluate("()=>{MW.native.prompt=async()=> '20'}");menu(page,VOICE,'淡入（毫秒）');idle(page)
    page.wait_for_function('()=>MW.getOv(1).voiceMontage?.handles?.fadeInMs===20')
    assert page.evaluate('()=>MW.stmtOfLine(2).start===70&&MW.getOv(1).voiceClip.frames===24')
    page.locator(VOICE+' [data-audio-fade=fadeInMs]').dblclick(force=True);page.wait_for_function('()=>MW.getOv(1).voiceMontage?.handles?.fadeInMs===0');idle(page)
    menu(page,VOICE,'Alt 拖边');drag(page,VOICE+' .trim-r',-4,'Alt');page.wait_for_function('()=>MW.getOv(1).voiceClip.frames<24')
    assert page.evaluate('()=>MW.getOv(1).voiceMontage.handles.followPitch')
    page.keyboard.down('Control');page.locator(VOICE).hover();page.wait_for_selector('.tl-wave-lens');page.keyboard.up('Control');assert not page.locator('.tl-wave-lens').count()
    page.evaluate("()=>{MW.toast('提示不能盖住剪辑','ok');MW.toast('仍然可以关闭','warn')}")
    assert page.evaluate("()=>[...document.querySelectorAll('.toast-root .toast')].every(el=>getComputedStyle(el).pointerEvents==='none')&&getComputedStyle(document.querySelector('.toast-x')).pointerEvents==='auto'")
    old=raw(page);menu(page,VOICE,'只听这条');assert page.locator('#tlStopSolo').count();page.locator('#tlStopSolo').click();assert raw(page)==old
    assert not page.locator('#tlStopSolo').count()
    page.evaluate('()=>{MW.native.prompt=prompt91}');print('PASS P31/37–42 分轨、滑移、变速、毫秒淡入、复位、波形、独听和起音对齐')


def review(page,path):
    reset(page);page.locator(MAIN).click();hit(page,'x');option(page,'导出这个范围')
    assert '60 帧' in page.locator('#movieLength').inner_text();page.locator('#modalRoot .modal-close').click()
    menu(page,MAIN,'反查全部引用');assert page.locator('[data-ref]').count()==3;page.locator('[data-ref="2"]').click()
    assert page.evaluate('()=>MW.S.selection.line')==2
    option(page,'字幕与对白');page.locator('#tlReview').click();assert page.evaluate("()=>options.find(o=>o.label==='自动吸附到').children.find(x=>x.label.includes('字幕')).label.indexOf('✓')<0")
    page.evaluate("()=>MW.setOv(1,{duration:54},{label:'对照用裁切'})");idle(page);page.locator(MAIN).click();hit(page,'x')
    snap=lambda:page.evaluate('()=>[MW.S.doc.rgl,MW.S.undo.length,MW.S.redo.length,MW.S.time,MW.S.tl.totalFrames]')
    old=snap();option(page,'对比上次');page.wait_for_selector('.tl-proof canvas');page.locator('.tl-proof [data-side="1"]').click();page.locator('.tl-proof [data-close]').click();assert snap()==old
    print('PASS P45/46/48/50 角色反查、吸附类别、范围直达导出、对比不动历史')
    setup(page);option(page,'只看缺件');assert page.locator('.tl-screened').count();option(page,'定位下一处');option(page,'恢复全部');assert not page.locator('.tl-screened').count()
    page.evaluate("""async path=>{
      MW.native.prompt=async()=>path;MW.native.confirm=async()=>true;
      MW.Dialogs.openExport('xml');
      document.querySelector('#expXmlOpts [data-exp-track-act="none"]').click();
      document.querySelector('[data-exp-track="voice"]').click();
      document.querySelector('#expPrCheck').click();
    }""",Path(path,'pulse.wav').as_posix())
    page.wait_for_selector('[data-go]');assert 'voice.wav' in page.locator('#expPrMissing').inner_text()
    page.locator('[data-repair]').click();page.wait_for_function("()=>document.querySelector('#expPrMissing').textContent.includes('仅复查 1')")
    assert 'pulse.wav' in raw(page);page.locator('#modalRoot .modal-close').click()
    print('PASS P44/49 筛选与定位缺件，单个素材替换并增量复查')


def exercise(page,path):
    page.evaluate("""()=>{MW.showContext=(_x,_y,items)=>{window.options=items};
      window.cmd91=async text=>{function go(items){for(const it of items){if(it.label?.includes(text)&&!it.disabled&&it.action)return it;if(it.children){const x=go(it.children);if(x)return x;}}}
        const x=go(window.options);if(!x)throw Error('未找到菜单 '+text+JSON.stringify(options));await x.action();};}""")
    failures=[]
    for f,args in [(multi,()),(guide,()),(audio,(path,)),(review,(path,))]:
        try:f(page,*args)
        except Exception as e:
            import traceback
            failures.append(f.__name__);traceback.print_exc()
            print('CASE',f.__name__,str(e)[:280],page.evaluate('()=>[MW.S.mode,MW.S.time,document.body.innerText.slice(-360)]'))
            page.keyboard.press('Escape')
    assert not failures,failures


def main():
    tmp=ROOT/'.build-tmp';tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='r91-pro-',dir=tmp) as path:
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
                    exercise(page,path);idle(page);assert not errors,errors
                except Exception:
                    print('ERRORS',errors,'STATE',page.evaluate('()=>[MW.S.mode,MW.S.time,MW.Composer.active&&MW.Composer.head,document.activeElement.id,document.body.innerText.slice(-650)]'))
                    raise
                finally:browser.close()
        finally:proc.terminate();proc.wait(timeout=10)


if __name__=='__main__':main()
