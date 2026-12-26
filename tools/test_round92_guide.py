"""Exercise the same controls a user follows; no direct stage/script mutations to pass a step."""
from test_round92_layout import run, snapshot, idle


def guide(page,url):
    ev,find,wait=page.evaluate,page.locator,page.wait_for_function
    def click(sel):find(sel).click()
    def step(n):
        try:find(f'#guideCoach[data-step="{n}"]').wait_for(timeout=5800)
        except Exception:
            print('STUCK',ev("""()=>[document.querySelector('#guideCoach')?.dataset.step,document.activeElement.id,
               document.querySelector('#guideTip')?.innerText,document.querySelector('#guideRing')?.getBoundingClientRect(),
               MW.S.doc?.rgl?.slice(0,100),MW.S.ui.compileError,MW.S.tl?.audio?.slice(0,2),MW.Composer.head]"""),flush=True)
            raise
    def catalog():
        find('#guideSearch').wait_for()
        assert ev('()=>MW.Home.active&&!MW.S.doc&&!MW.S.source&&!MW.S.localBundle&&!MW.S.tl&&!MW.Atelier.practicing&&!MW.Guide.active')
        assert page.url.rstrip('/')==url.rstrip('/'),page.url
    def begin(key):
        click(f'[data-guide-topic="{key}"]');click('#guideStart');step(1)
        assert ev('()=>!MW.Home.active&&MW.Atelier.practicing&&MW.Guide.active')
    def back():click('[data-guide-action=back]');catalog()
    def fill():click('[data-guide-action=fill]')
    def start_page():
        page.goto(url,wait_until='domcontentloaded');find('#homeDemo').wait_for()
        assert find('#homeDemo strong').inner_text()=='引导模式'
        click('#homeDemo');catalog()
    page.add_init_script("if(!location.search)localStorage.removeItem('mw.tourDone')")
    start_page();original=ev('async()=>JSON.stringify(await MW.api.projects())')
    search=find('#guideSearch');search.fill('不存在的课题');find('[data-guide-clear]').click()
    search.fill('战斗 回合');assert '更新并回放' in find('#guideDetail').inner_text()
    search.fill('同框');assert find('[data-guide-topic=pair]').is_visible();search.fill('')
    page.set_viewport_size(dict(width=1280,height=720));snapshot(page,'guide-catalog')
    begin('move');snapshot(page,'guide-hub');click('#cmRack [data-cm="hubQuick:duet"]');step(2)
    click('#cmControls [data-cm=goProps]');step(3)
    find('#cmFrame').fill('17');page.keyboard.press('Enter');idle(page);step(3)
    find('#cmFrame').fill('24');page.keyboard.press('Enter');step(4);snapshot(page,'guide-transform')
    fill();step(5);assert ev('()=>MW.Composer.layer.keys.some(k=>k.t===24&&k.x===960)')
    click('#composer [data-cm=seekFirst]');step(6);click('#cmPlay');step('done');snapshot(page,'guide-result')
    click('[data-guide-action=again]');step(1);assert ev('()=>!MW.Composer.doc.layers.some(l=>l.type==="角色")')
    page.set_viewport_size(dict(width=1024,height=680));click('#cmRack [data-cm="hubQuick:duet"]');step(2)
    click('#cmControls [data-cm=goProps]');step(3);fill();step(4);snapshot(page,'guide-replay1024');fill();step(5)
    click('[data-guide-action=again]');step(1)
    page.set_viewport_size(dict(width=1280,height=720))
    page.keyboard.press('Escape');catalog();assert '已完成' in find('[data-guide-topic=move]').inner_text()
    print('PASS 搜索、关键帧、错误数值不通过、重练、退出',flush=True)
    begin('pair');click('.dock-tab[data-dock=code]');step(2);snapshot(page,'guide-pair');fill();step(3)
    assert ev("()=>MW.S.tl.segments.find(s=>s.line===1).scene.sprites.map(p=>p.name).sort().join(',')")== ','.join(sorted(['小白','小黑']))
    click('.dock-tab[data-dock=script]');step('done');back()
    print('PASS 一句两个实际角色、实际编译',flush=True)
    zoom=ev('()=>MW.Timeline.zoom')
    begin('audio');click('#tlModeSeg [data-tl=pro]');step(2)
    voice='#tlLanes [data-lane=voice] .clip[data-line="1"]';click(voice);step(3);snapshot(page,'guide-voice')
    page.keyboard.press('Delete');step(4);assert ev('()=>!MW.S.tl.audio.some(a=>a.voice)&&MW.S.tl.audio.length===1')
    click('#undoBtn');step('done');assert find(voice).count()==1;back()
    assert ev('()=>MW.Timeline.zoom')==zoom
    print('PASS 只删配音、音效保留、一次撤销',flush=True)
    ev("()=>{localStorage.setItem('mw.avgView','json');localStorage.setItem('mw.avgLayout','basic')}")
    begin('position');find('#avgInspector .pos-sec').wait_for();snapshot(page,'guide-avg')
    click('#avgInspector .pos-cell[data-pos-dist=near][data-pos-key=cright]');step(2)
    click('#avgInspector [data-pos-reset]');step('done');back()
    assert ev("()=>[localStorage.getItem('mw.avgView'),localStorage.getItem('mw.avgLayout')]")==['json','basic']
    assert len(find('#guideTopics button').filter(has_text='已完成').all())==4
    click('#guidePractice');wait('()=>MW.Atelier.practicing&&!!MW.Composer.doc&&!MW.S.ui.compileBusy');idle(page)
    click('#swExercise');click('#swDiscard');wait('()=>MW.Home.active&&!MW.Atelier.practicing')
    assert ev('async()=>JSON.stringify(await MW.api.projects())')==original
    print('PASS AVG 恢复基准与完整范例丢弃，不新增工程',flush=True)
    # Standalone onboarding can also be invoked with an unsaved project. Keep its identity and independent workspace.
    page.goto(url+'?mode=pro',wait_until='domcontentloaded');wait('()=>MW.S.tl?.segments?.length>0');idle(page)
    ev("""async()=>{
      MW.Dialogs.close();MW.selectLine(8,{seek:true});await MW.setMode('stage');await MW.Composer.run('hubQuick:duet');
      MW.S.ui.dirty=true;window.beforeGuide={doc:MW.S.doc,raw:MW.S.doc.rgl,history:MW.S.undo,draft:MW.SceneEngine.encode(MW.Composer.doc),ws:MW.EditWorkspace.ensure()};
      await MW.Atelier.practiceStart();
    }""")
    click('#swExercise');click('#swDiscard');wait("()=>!MW.Atelier.practicing&&MW.Composer.active&&document.body.dataset.cmPage==='edit'");idle(page)
    assert ev("""()=>{const b=window.beforeGuide;return b.doc===MW.S.doc&&b.raw===MW.S.doc.rgl&&b.history===MW.S.undo&&MW.S.ui.dirty&&b.ws===MW.EditWorkspace.state()&&b.draft===MW.SceneEngine.encode(MW.Composer.doc)}""")
    assert ev("()=>MW.ModeMemory.get('pro')?.line===8")
    print('PASS 原稿、撤销、独立编排、演出草稿恢复',flush=True)


if __name__=='__main__':run(guide)
