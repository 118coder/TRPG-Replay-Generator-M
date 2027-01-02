"""Real mouse and keyboard: sorting, dropping, filter safety and compact stage chrome."""
from test_round92_layout import run, snapshot, idle, open_mode, MEASURE


def gestures(page,url):
    ev,wait,el=page.evaluate,page.wait_for_function,page.locator
    press=page.keyboard.press
    page.goto(url+'?mode=pro',wait_until='domcontentloaded');wait('()=>!!window.MW?.S?.tl?.segments?.length')
    ev('()=>MW.Dialogs.close()');open_mode(page,'stage')
    raw=ev('()=>MW.S.doc.rgl');run_cmd=lambda command:ev('c=>MW.Composer.run(c)',command)
    ids=ev("""async()=>{
      const c=MW.Composer,ids=[];
      for (const name of ['同组甲','同组乙','隐藏','同组丙','同组丁']){
        await c.run('binContainer:文字');c.layer.name=name;ids.push(c.layer.id);
      }
      c.reflow();const input=document.querySelector('#cmFrame');input.value=18;input.dispatchEvent(new Event('change',{bubbles:true}));return ids;
    }""")
    a,b,other,c,d=ids
    name=lambda i:el(f'#cmTracks [data-layer-name="{i}"]')
    row=lambda i:el(f'#cmTracks .cm-layer-row[data-row="{i}"]')
    order=lambda:ev('()=>MW.Composer.doc.layers.map(l=>l.id)')
    def drag(src,dst,x,y,check):
        dst.scroll_into_view_if_needed();src.hover();box=dst.bounding_box();xx=box['x']+box['width']*x;yy=box['y']+box['height']*y
        page.mouse.down();page.mouse.move(xx-1,yy,steps=9);page.mouse.move(xx,yy)
        try:check()
        finally:page.mouse.up()
        idle(page,100)
    def drop_hint():
        pill=el('#cmTracks .cm-fx-drop-pill');pill.wait_for();text=pill.inner_text();assert '2 层' in text and '下方' in text,text
        assert row(a).evaluate("r=>r.classList.contains('cm-drop-below')")
    before=order();assert before[-5:]==ids,before
    el('#cmTlFilter').fill('同组');name(d).click();name(c).click(modifiers=['Shift'])
    assert el('#cmTracks .multi-sel').count()==2
    drag(name(c),row(a).locator('.cm-layer-label'),.6,.82,drop_hint)
    assert order()[-5:]==[c,d,other,a,b],order()
    assert ev('()=>MW.Composer.head')==18 and el('#cmTracks .multi-sel').count()==2
    press('Alt+ArrowUp');assert order()[-5:]==[a,c,other,d,b],order()
    name(a).click();assert not el('#cmTracks .multi-sel').count()
    press('Control+z');assert order()[-5:]==[c,d,other,a,b] and el('#cmTracks .multi-sel').count()==2
    press('Control+z');assert order()==before
    name(d).click();name(c).click(modifiers=['Shift'])
    ev('id=>{MW.Composer.doc.layers.find(x=>x.id===id).lock=true;MW.Composer.reflow()}',d)
    press('Alt+ArrowDown');assert order()==before
    ev('id=>{MW.Composer.doc.layers.find(x=>x.id===id).lock=false;MW.Composer.reflow()}',d)
    press('Control+y');assert order()[-5:]==[c,d,other,a,b],'拒绝锁定层后不能破坏重做'
    print('PASS 真实多层拖拽、落位提示、筛选保序、快捷键、锁定不消耗撤销、播放头不动',flush=True)
    el('#cmTlFilter').fill('');run_cmd('libTab:容器');run_cmd('select:'+str(b))
    def media_hint():
        text=el('#cmTracks .cm-fx-drop-pill').inner_text();assert '新增文字' in text and '帧' in text,text
        assert row(b).evaluate("r=>r.classList.contains('cm-drop-middle')")
    tile=el('#cmLibrary [data-bin-type="文字"]')
    drag(tile,row(b).locator('.cm-track').first,.52,.5,media_hint)
    start,total,id=ev('()=>[MW.Composer.layer.a,MW.Composer.doc.n,MW.Composer.layer.id]')
    assert abs(start-.52*(total-1))<=1 and order().index(id)==order().index(b)+1,(start,total,order())
    run_cmd('undo');assert id not in order()
    run_cmd('select:'+str(a));f=ev('()=>MW.Composer.head');drag(tile,el('#cmCanvas'),.67,.66,lambda:None)
    assert ev('()=>MW.Composer.layer.a')==f,'拖到预览不应借用时间轴横坐标'
    run_cmd('undo');el('#cmTlFilter').fill('搜索不到');head=ev('()=>MW.Composer.head');was=ev('()=>!document.querySelector("[data-cm=undo]").disabled');unchanged=order()
    el('#cmTracks [data-cm=clearTlFilter]').click();wait("()=>!document.querySelector('#cmTlFilter').value&&!!document.querySelector('#cmTracks .cm-layer-row')")
    assert row(a).is_visible(),[(x.get_attribute('data-row'),x.is_visible())for x in el('#cmTracks .cm-layer-row').all()]
    assert head==ev('()=>MW.Composer.head') and unchanged==order()
    assert was==ev('()=>!document.querySelector("[data-cm=undo]").disabled'),'筛选失焦不应新增撤销记录'
    el('#cmTlFilter').fill('搜索不到');tile.click();assert not el('#cmTlFilter').input_value() and row(ev('()=>MW.Composer.layer.id')).is_visible()
    print('PASS 素材箱拖放画布与时间轴分开计算，新增不被旧筛选吞掉',flush=True)
    for skin,theme in [('echo','light'),('studio','dark'),('macos','light')]:
        ev('async x=>{await MW.Skin.use(x[0]);MW.Skin.setTheme(x[1])}',[skin,theme])
        wait('skin=>document.documentElement.dataset.skin===skin',arg=skin)
        for w,h in [(1280,720),(1024,680)]:
            page.set_viewport_size(dict(width=w,height=h));idle(page,200)
            bars=[r for r in ev(MEASURE)['rows'] if r['id'] in ('cmHead','cmMenuBar','cmToolStrip','cm-line cm-player','cm-line cm-tools')]
            print(skin,w,[(x['id'],x['over'],x['masked'])for x in bars],flush=True)
            if w==1024:snapshot(page,'gestures-'+skin)
            assert len(bars)==5 and all(not b['masked'] and b['over']<=2 for b in bars),bars
    assert ev('()=>MW.S.doc.rgl')==raw
    print('PASS 三套皮肤、两种窗口、操作没有写入原稿',flush=True)


if __name__=='__main__':run(gestures)
