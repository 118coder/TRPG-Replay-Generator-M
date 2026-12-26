"""在隔离工程中使用真实浏览器、编译器和 HTTP MCP，不请求外部配音。"""
import tempfile
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, fresh, idle


def mcp(page, name, **args):
    response = page.request.post('/api/mcp', data={'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call',
        'params': {'name': 'moworkshop_' + name, 'arguments': args}})
    assert response.ok, response.status
    result = response.json()['result']
    assert not result.get('isError'), result['content'][0]['text'][:200]
    return result['structuredContent']


def sync_editor(page):
    fresh(page)
    state = mcp(page, 'state')
    assert '前台' in state['scope'], state['scope']
    page.evaluate('()=>{window.r87owner=MW.S.doc;window.r87source=MW.S.source;}')
    before = mcp(page, 'get_project')
    mcp(page, 'replace_line', line=8, text='[小白]:AI 写入第一句', ifRevision=before['revision'])
    page.wait_for_function("()=>MW.getLine(8).includes('AI 写入第一句')")
    idle(page)
    assert page.evaluate('()=>MW.S.doc===r87owner && MW.S.source===r87source && MW.S.undo.at(-1)?.label.includes("AI")')
    assert any('AI 写入第一句' in s for s in page.evaluate('()=>MW.S.tl.segments.map(s=>s.raw||s.dialogue?.text||" ")'))
    page.evaluate('()=>MW.undo()')
    idle(page, 350)
    undone = mcp(page, 'get_project')
    assert undone['doc']['rgl'] == before['doc']['rgl']
    # 版本由内容决定。上次已确认的内容撤销后，要允许 AI 再次写回同一内容。
    mcp(page, 'replace_line', line=8, text='[小白]:AI 写入第一句', ifRevision=undone['revision'])
    page.wait_for_function("()=>MW.getLine(8).includes('AI 写入第一句')")
    idle(page)
    page.evaluate("()=>MW.replaceLine(8,'[小白]:手动调整','人工')")
    idle(page)
    latest = mcp(page, 'get_project')
    assert '手动调整' in latest['doc']['rgl']
    latest['doc']['portraits']['测试角色'] = {'默认': 'bai-normal'}
    mcp(page, 'set_project', doc=latest['doc'], ifRevision=latest['revision'])
    page.wait_for_function("()=>MW.S.doc.portraits?.['测试角色']?.['默认']==='bai-normal'")
    idle(page)
    assert page.evaluate("async()=>{await MW.saveProject(false,'r87测试工程');return !MW.S.ui.saveError && !MW.S.ui.dirty && MW.getLine(8).includes('手动调整');}")
    stale = page.request.post('/api/mcp', data={'jsonrpc':'2.0','id':2,'method':'tools/call','params':{
        'name':'moworkshop_replace_line','arguments':{'line':8,'text':'# 旧版本','ifRevision':before['revision']}}}).json()
    assert stale.get('error') or stale['result']['isError'], 'overwrote a newer project'
    # 模拟多人同时修改。锁住前台接收，直到本地写完，明确选择保留手动版。
    page.evaluate("""()=>{window.realConfirm=MW.native.confirm;window.r87Conflict=false;
      MW.native.confirm=async(msg,title)=>{window.r87Conflict=title==='MCP 编辑冲突';return false;};
      document.body.dispatchEvent(new PointerEvent('pointerdown',{pointerId:92,bubbles:true,buttons:1}));}""")
    mcp(page, 'replace_line', line=8, text='[小白]:AI 并行编辑', ifRevision=mcp(page,'state')['revision'])
    page.evaluate("""async()=>{await MW.replaceLine(8,'[小白]:保留手动调整','人工');
      document.body.dispatchEvent(new PointerEvent('pointerup',{pointerId:92,bubbles:true}));}""")
    page.wait_for_function('()=>window.r87Conflict')
    idle(page)
    page.evaluate('()=>{MW.native.confirm=window.realConfirm;}')
    assert '保留手动调整' in mcp(page, 'get_project')['doc']['rgl']
    print('PASS 前台工程双向同步、撤销重写、立绘映射、原窗口保存、拒绝过期版本与并发冲突保留手动版')


def independent_tracks(page):
    fresh(page)
    page.evaluate(r"""async()=>{
      MW.S.doc.rgl="[小白.default]:第一句{'@/voice.wav';*2}\n[小白.default]:第二句";
      MW.S.doc.overrides.lines={'1':{duration:100},'2':{duration:100}};
      await MW.compileNow();MW.S.ui.timelineMode='pro';MW.Timeline.setZoom(120);MW.Timeline.render();
    }""")
    idle(page)
    assert page.evaluate("""()=>{
      MW.S.ui.libTab='cast';MW.Panels.renderLibrary();
      const tile=document.querySelector('#libBody .cast-var[data-char="小白"][data-sub="开心"]');
      if(!tile)return false;
      const dt=new DataTransfer();
      for(const t of ['dragstart','dragend'])tile.dispatchEvent(new DragEvent(t,{bubbles:true,cancelable:true,dataTransfer:dt}));
      const pick=JSON.parse(dt.getData('application/x-mw-asset'));
      return tile.draggable&&pick.subtype===tile.dataset.sub&&pick.animation===MW.charInfo(tile.dataset.char,tile.dataset.sub).animation;
    }"""), '角色差分拖动未携带本人表情'
    fps = page.evaluate('()=>MW.S.tl.fps')
    ppf = page.evaluate('()=>MW.Timeline.zoom/MW.S.tl.fps')
    original = page.evaluate('()=>[MW.S.doc.rgl,MW.S.tl.stmts.map(s=>[s.start,s.frames]),MW.S.tl.audio]')

    def move(selector, frames):
        node = page.locator('#tlLanes ' + selector).first
        node.scroll_into_view_if_needed()
        node.hover()
        rect = node.bounding_box()
        x, y = rect['x'] + rect['width']/2, rect['y'] + rect['height']/2
        page.keyboard.down('Control')
        page.mouse.move(x, y)
        page.mouse.down()
        page.mouse.move(x + frames*ppf, y, steps=6)
        page.mouse.up()
        page.keyboard.up('Control')
        idle(page, 280)

    bubble = '[data-lane="layer:Bb"] .clip[data-line="1"]'
    voice = '[data-lane="voice"] .clip[data-voice="1"]'
    move(bubble + ' .trim-r', -15)
    after = page.evaluate('()=>[MW.S.doc.rgl,MW.S.tl.stmts.map(s=>[s.start,s.frames]),MW.S.tl.audio]')
    assert after == original and page.evaluate('()=>MW.getOv(1).visualTrims?.Bb?.to') == 85, after[1]
    assert page.evaluate('()=>MW.S.tl.segments.some(s=>s.start===85 && !s.scene.bubbles.some(b=>b.layer==="Bb"))')
    move(bubble + ' .trim-r', 15)
    assert page.evaluate('()=>!MW.getOv(1).visualTrims?.Bb')
    start = original[2][0]['frame']
    move(voice, 12)
    move(voice + ' .trim-l', 5)
    move(voice + ' .trim-r', -6)
    clip = page.evaluate('()=>MW.getOv(1).voiceClip')
    assert clip == {'start':start+17,'sourceIn':5,'frames':fps*2-11}, clip
    assert page.evaluate('()=>[MW.S.doc.rgl,MW.S.tl.stmts.map(s=>[s.start,s.frames])]') == original[:2]
    assert page.evaluate('()=>MW.S.tl.audio[0].clip') == clip
    page.evaluate("""()=>{
      MW.S.ui.libTab='cast';MW.Panels.renderLibrary();
      const tile=document.querySelector('#libBody .cast-var[data-char="小白"][data-sub="开心"]');
      const lane=document.querySelector('#tlLanes [data-group="persistent-sprite"]');
      const dt=new DataTransfer(), x=document.querySelector('#tlContent').getBoundingClientRect().left+4;
      const fire=(el,type)=>el.dispatchEvent(new DragEvent(type,{bubbles:true,cancelable:true,clientX:x,
        clientY:lane.getBoundingClientRect().top+4,dataTransfer:dt}));
      fire(tile,'dragstart');fire(lane,'dragover');fire(lane,'drop');fire(tile,'dragend');
    }""")
    page.wait_for_function("()=>MW.S.tl.segments.some(s=>s.scene.sprites.some(p=>p.persistent && p.portrait==='bai-happy'))")
    print('PASS 实际拖气泡裁剪和恢复、差分拖动、语音移动、左右裁边，保留逐句时长与原文')


def stage(page):
    fresh(page)
    page.evaluate("async()=>{await MW.setMode('stage');await MW.Composer.enter();await MW.Composer.run('page:edit');}")
    page.wait_for_selector('#cmTracks .cm-ruler')
    for action in ('binContainer:角色','binContainer:文字','adjustLayer','solidLayer','nullObject'):
        ok = page.evaluate("""async a=>{
          const c=MW.Composer,e=MW.SceneEngine,n=c.doc.layers.length;
          await c.run(a);
          return c.doc.layers.length===n+1 && e.decode(e.encode(c.doc)).layers.length===n+1 &&
            !!document.querySelector(`#cmTracks [data-row="${c.layer.id}"]`);
        }""", action)
        assert ok, action
    assert page.evaluate("""async()=>{const c=MW.Composer,id=c.layer.id;
        await c.run('remove');return !c.doc.layers.some(l=>l.id===id) && !document.querySelector(`#cmTracks [data-row="${id}"]`)}""")
    rows = page.locator('#cmTracks .cm-layer-row:visible')
    src = rows.nth(0).locator('[data-layer-drag]').first
    dst = rows.nth(1).locator('.cm-layer-label').first
    orig = page.evaluate('()=>MW.Composer.doc.layers.map(l=>l.id)')
    # 序号只作为拖动把手，接收端是整行（序号本身高度可能不足 15px）。
    src.hover()
    box = dst.bounding_box()
    x, y = box['x']+box['width']*.4, box['y']+box['height']*.8
    page.mouse.down()
    page.mouse.move(x, y, steps=10)
    page.mouse.move(x+1, y)
    page.mouse.up()
    assert orig != page.evaluate('()=>MW.Composer.doc.layers.map(l=>l.id)'), '图层排序未生效'
    page.evaluate("()=>{const el=document.querySelector('#cmFrame');el.value='12';el.dispatchEvent(new Event('change',{bubbles:true}))}")
    assert page.evaluate('()=>MW.Composer.head') == 12
    for selector in ('.cm-dot', '.cm-clip'):
        node = page.locator('#cmTracks .cm-layer-row:visible .cm-track ' + selector).first
        node.scroll_into_view_if_needed()
        head = page.evaluate('()=>MW.Composer.head')
        node.evaluate("""el=>{const r=el.getBoundingClientRect(),x=r.left+r.width/2,y=r.top+r.height/2;
          for(const [target,type,dx] of [[el,'pointerdown',0],[window,'pointermove',32],[window,'pointerup',32]])
            target.dispatchEvent(new PointerEvent(type,{pointerId:91,bubbles:true,clientX:x+dx,clientY:y,button:0,buttons:type==='pointerup'?0:1}));}""")
        assert page.evaluate('()=>MW.Composer.head') == head, selector
    page.evaluate("async()=>{await MW.setMode('pro')}")
    page.wait_for_function("()=>MW.S.mode==='pro'&&!MW.Composer.active")
    page.evaluate("""async()=>{await MW.setMode('stage');await MW.Composer.enter();
      await MW.Composer.run('page:edit');await MW.Composer.run('nullObject');
      const c=MW.Composer;c.doc.layers.push(structuredClone(c.layer));await MW.setMode('pro');}""")
    assert page.evaluate("()=>MW.S.mode==='pro'&&!MW.Composer.active")
    assert page.evaluate("()=>{try{MW.Composer.persistDraft();return false;}catch{return true;}}")
    assert page.evaluate("""async()=>{await MW.setMode('stage');await MW.Composer.enter();const c=MW.Composer;
      c.undo(); c.persistDraft();await MW.setMode('pro');return !c.active;}""")
    print('PASS 新建与立即显示、空对象删除、图层排序、时间轴拖动、损坏草稿可退出可撤销且不会写坏工程')


def main():
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='round87-', dir=tmp) as projects:
        proc, url = start_server(projects)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True)
                page = browser.new_page(base_url=url, viewport={'width': 1500, 'height': 940})
                page.set_default_timeout(16000)
                errors = []
                page.on('pageerror', lambda e: errors.append(e.stack or str(e)))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                page.goto(url + '?mode=pro', wait_until='domcontentloaded')
                page.wait_for_function('()=>!!(window.MW?.S.ready && MW.S.doc && MW.S.tl?.segments?.length)')
                if page.locator('#modalRoot.open').count():
                    page.locator('#modalRoot button').last.click()
                failures = []
                for test in (sync_editor, independent_tracks, stage):
                    try:
                        test(page)
                    except Exception as exc:
                        import traceback
                        traceback.print_exc()
                        failures.append((test.__name__,str(exc)[:380]))
                assert not failures and not errors, (failures, errors)
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    main()
