"""Exercise review playback, stage keyboard selection and rollback on a disposable project."""
import tempfile
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, fresh, idle
from test_round88_sections import MAIN, SFX, setup, raw
from test_round89_editing import reset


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
    run=lambda cmd:page.evaluate('cmd=>MW.Composer.run(cmd)',cmd)
    def frame(t):page.evaluate("t=>{const e=document.querySelector('#cmFrame');e.value=t;e.dispatchEvent(new Event('change',{bubbles:true}));document.activeElement.blur()}",t)
    page.evaluate("""async()=>{
      const c=MW.Composer,l=c.layer,P=MW.Features.Scene.PropTracks;
      l.a=0;l.b=c.doc.n;l.keys=[MW.SceneEngine.numKey(0)];
      for(const [t,v] of [[10,800],[16,850],[30,1000]])P.setKey(l,'x',null,t,v,'匀速',MW.SceneEngine.newId);
      for(const t of [12,18])P.setKey(l,'y',null,t,410+t,'平滑',MW.SceneEngine.newId);
      if(!document.querySelector(`[data-row="${l.id}"].expanded`))await c.run('expand:'+l.id);
      c.reflow();document.activeElement.blur();
      window.oldMenu=MW.showContext;MW.showContext=(_x,_y,items)=>{window.options=items};
      window.cmd91=async text=>{function go(items){for(const it of items){if(it.label?.includes(text)&&!it.disabled)return it;if(it.children){const x=go(it.children);if(x)return x;}}}
        const x=go(window.options);if(!x)throw Error('未找到菜单 '+text+JSON.stringify(options));await x.action();};
    }""")
    def dot(t):return page.locator(f'.cm-prop-dot[data-owner="{c}"][data-token="p:x"][data-prop-key="{t}"]')
    def menu(el,name):
        el.dispatch_event('contextmenu',{'bubbles':True,'clientX':600,'clientY':500});page.evaluate('x=>cmd91(x)',name)
    keys=lambda:page.evaluate("()=>MW.Features.Scene.PropTracks.entryOf(MW.Composer.layer,'x',null).keys")
    times=lambda:[k['t'] for k in keys()]
    # Duplicate property times must point at the actual property, not just its owner.
    page.evaluate("()=>{const c=MW.Composer,k=MW.Features.Scene.PropTracks.entryOf(c.layer,'x',null).keys;k[1].t=k[0].t;c.reflow()}")
    page.locator('#cmIssue').click()
    assert selected()==c and head()==10 and page.evaluate("()=>document.activeElement.dataset.token==='p:x'")
    page.evaluate("()=>{const c=MW.Composer;MW.Features.Scene.PropTracks.entryOf(c.layer,'x',null).keys[1].t=16;c.reflow();document.activeElement.blur()}")
    dot(10).scroll_into_view_if_needed()
    dot(10).evaluate("""el=>{const r=el.getBoundingClientRect(),s=el.parentElement.querySelector('[data-prop-key="16"]').getBoundingClientRect();
      for(const [obj,type,x,y] of [[el.parentElement,'pointerdown',r.left-4,r.top],[window,'pointermove',s.right+2,s.bottom],[window,'pointerup',s.right+2,s.bottom]])
        obj.dispatchEvent(new PointerEvent(type,{pointerId:65,clientX:x,clientY:y,bubbles:true,buttons:1}));}""")
    assert page.locator('.cm-prop-dot.picked').count()==2
    def move(t,delta,alt):
        return dot(t).evaluate("""(el,[delta,alt])=>{const r=el.getBoundingClientRect(),x=r.left+r.width/2,dx=delta*el.parentElement.getBoundingClientRect().width/(MW.Composer.doc.n-1);
          const p=(obj,type,d)=>obj.dispatchEvent(new PointerEvent(type,{pointerId:66,clientX:x+d,clientY:r.top+3,bubbles:true,buttons:1,altKey:alt}));
          p(el,'pointerdown',0);p(window,'pointermove',dx);const text=document.querySelector('.cm-drag-readout')?.textContent;p(window,'pointerup',dx);return text;}""",[delta,alt])
    assert '移动' in move(10,3,False) and times()==[13,19,30],times()
    assert '复制' in move(13,3,True) and times()==[13,16,19,22,30],times()
    before=state();move(16,3,True);assert state()==before
    press('Control+c');frame(50);press('Control+v');assert times()[-2:]==[50,56] and keys()[-1]['e']=='匀速',keys()
    dot(13).click();dot(30).click(modifiers=['Shift']);menu(dot(30),'均分所有点');assert times()[:5]==[13,17,22,26,30],times()
    page.evaluate("()=>{window.oldPrompt=MW.native.prompt;MW.native.prompt=async()=> '150'}")
    menu(dot(13),'固定首点');assert times()[0]==13 and times()[4]==39,times()
    menu(dot(13),'只复制数值');menu(dot(50),'粘贴数值');assert keys()[-2]['v']==keys()[0]['v']
    menu(dot(50),'只看选中属性曲线');page.locator('[data-g-mode="value"]').click()
    assert page.locator('[data-g-filter]').get_attribute('aria-pressed')=='true'
    def arm(alt):
        return page.locator('[data-g-arm="slopeOut"][data-arm-time="50"]').evaluate("""(el,alt)=>{const r=el.getBoundingClientRect();let text;
          for(const [node,type,y] of [[el,'pointerdown',0],[window,'pointermove',-8],[window,'pointerup',-8]]){
            node.dispatchEvent(new PointerEvent(type,{clientX:r.left,clientY:r.top+y,pointerId:77,bubbles:true,altKey:alt}));
            if(type==='pointermove')text=document.querySelector('.cm-drag-readout')?.textContent;}
          return text;}""",alt)
    assert 'Δt' in arm(True) and 'slopeIn' not in keys()[-2] and 'slopeOut' in keys()[-2],keys()
    assert '联动' in arm(False) and keys()[-2]['slopeOut']==keys()[-2]['slopeIn']
    run('graphClose');assert page.locator('.cm-prop-dot.picked').count()==1
    rail=page.locator(f'[data-prop-track="{c}:p:x"]')
    menu(rail,'独看这条');assert page.locator('.cm-prop-row[hidden]').count()>0
    menu(rail,'恢复全部');assert not page.locator('.cm-prop-row[hidden]').count()
    frame(50);menu(rail,'仅还原');assert keys()[-2]['v']==960
    print('PASS A26–37 框选、拖动碰撞、复制、剪贴、伸缩、曲线手柄与独看')
    run('inspTab:fx');run('goProps');assert page.locator('#cmAlignRef').count()
    run('goPresets');before=state()
    el=page.locator('[data-fxp-drag^="mw-motion:"]').first
    el.dispatch_event('pointerover',{'buttons':0});page.wait_for_function("()=>!document.querySelector('#cmViewState').hidden")
    el.dispatch_event('pointerout');page.wait_for_function("()=>document.querySelector('#cmViewState').hidden");assert state()==before
    page.evaluate("""id=>{const dt=new DataTransfer();dt.setData('text/plain','mw-preset:act.shake');
      document.querySelector(`#cmTracks [data-row="${id}"]`).dispatchEvent(new DragEvent('drop',{dataTransfer:dt,bubbles:true,cancelable:true}))}""",c)
    assert state()==before
    page.evaluate("""ids=>{const d=MW.Composer.doc;ids.forEach((id,n)=>{const l=d.layers.find(l=>l.id===id);l.a=0;l.b=d.n;l.keys=[MW.SceneEngine.numKey(0,600+n*200,420)];l.src='测试';});MW.Composer.reflow()}""",[a,b])
    run('select:'+str(a));frame(2)
    page.locator(f'#cmTracks .cm-layer-name[data-layer-name="{b}"]').click(modifiers=['Control'])
    page.wait_for_function("()=>!document.querySelector('#cmMultiBound').hidden")
    def canvas_gesture(ctrl=False):
        return page.evaluate("""ctrl=>{
          const canvas=document.querySelector('#cmCanvas'),box=canvas.getBoundingClientRect(),l=MW.Composer.layer,k=MW.SceneEngine.pose(l,MW.Composer.head);
          const fire=(target,type,dx)=>target.dispatchEvent(new PointerEvent(type,{pointerId:95,buttons:1,bubbles:true,cancelable:true,ctrlKey:ctrl,clientX:box.left+box.width*k.x/1920+dx,clientY:box.top+box.height*k.y/1080}));
          fire(canvas,'pointerdown',0);if(!ctrl)fire(window,'pointermove',18);fire(window,'pointerup',ctrl?0:18);
          return ctrl?options.map(x=>x.label):null;
        }""",ctrl)
    canvas_gesture();idle(page)
    moved=page.evaluate('ids=>ids.map(id=>MW.SceneEngine.pose(MW.Composer.doc.layers.find(x=>x.id===id),MW.Composer.head).x)',[a,b]);assert moved[0]>600 and moved[1]-moved[0]==200,moved
    page.select_option('#cmAlignRef','main');run('align:cx')
    pos=page.evaluate('ids=>ids.map(id=>MW.SceneEngine.pose(MW.Composer.doc.layers.find(x=>x.id===id),MW.Composer.head).x)',[a,b]);assert pos[0]==pos[1],pos
    idle(page);labels=canvas_gesture(True);assert all(any(name in text for text in labels)for name in ['匹配甲','匹配乙']),labels
    page.evaluate("()=>{let n=0;MW.native.prompt=async()=>++n===1?'匹配甲':'匹配甲 2'}")
    run('renameLayer:'+str(b));assert page.evaluate('()=>MW.Composer.layer.name')=='匹配甲 2'
    page.evaluate('()=>{MW.Composer.run("wrap")}');page.locator('.cm-review-dialog [data-review-ok]').click()
    group=selected();assert group not in [a,b,c];before=state();run('soloGroup:'+str(group));run('soloExit');assert before==state()
    run('in');zoom=page.locator('#cmZoom').inner_text();run('openPrecomp:'+str(group));run('scopeUp');assert selected()==group and zoom==page.locator('#cmZoom').inner_text()
    run('compareAreas');page.evaluate("()=>cmd91('记录 A')");run('clearWork');run('compareAreas');page.evaluate("()=>cmd91('切到 A')")
    assert selected()==group and page.evaluate('()=>MW.Composer.doc.extra.workArea.out')==29
    before=state();text=raw(page);page.locator('#composer [data-cm="apply"]').click();page.locator('.cm-review-dialog [value="no"]').click();assert before==state() and text==raw(page)
    page.evaluate('()=>{const c=MW.Composer;c.doc.layers.at(-1).id=c.doc.layers[0].id;c.reflow()}')
    page.wait_for_function("()=>document.querySelector('#cmIssue').textContent.includes('编号')")
    page.evaluate("()=>{MW.native.prompt=oldPrompt;MW.showContext=oldMenu;MW.Composer.exit()}")
    assert not page.evaluate('()=>MW.Composer.active')
    print('PASS A38–50 悬停与拒绝错误目标、多层对齐、分组、返回、命名、工作区、取消应用和错误定位')


def main():
    tmp=ROOT/'.build-tmp';tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='r91-stage-',dir=tmp) as path:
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
                    reset(page);stage(page);idle(page);assert not errors,errors
                except Exception:
                    print('ERRORS',errors,'STATE',page.evaluate('()=>[MW.S.mode,MW.S.time,MW.Composer.active&&MW.Composer.head,document.activeElement.id,document.body.innerText.slice(-650)]'))
                    raise
                finally:browser.close()
        finally:proc.terminate();proc.wait(timeout=10)


if __name__=='__main__':main()
