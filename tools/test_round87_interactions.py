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
    assert mcp(page, 'get_project')['doc']['rgl'] == before['doc']['rgl']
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
    print('PASS 前台工程双向同步、撤销、修改立绘映射、原窗口保存、拒绝过期版本')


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
    dst = rows.nth(1).locator('[data-layer-drag]').first
    orig = page.evaluate('()=>MW.Composer.doc.layers.map(l=>l.id)')
    src.drag_to(dst, target_position={'x': 5, 'y': 15})
    assert orig != page.evaluate('()=>MW.Composer.doc.layers.map(l=>l.id)'), '图层排序未生效'
    page.evaluate("()=>{const el=document.querySelector('#cmFrame');el.value='12';el.dispatchEvent(new Event('change',{bubbles:true}))}")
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
    print('PASS 新建与立即显示、空对象删除、图层排序、时间轴拖动、退出演出台')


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
                page.on('pageerror', lambda e: errors.append(str(e)))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                page.goto(url + '?mode=pro', wait_until='domcontentloaded')
                page.wait_for_function('()=>!!(window.MW?.S.ready && MW.S.doc && MW.S.tl?.segments?.length)')
                if page.locator('#modalRoot.open').count():
                    page.locator('#modalRoot button').last.click()
                sync_editor(page)
                stage(page)
                assert not errors, errors
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    main()
