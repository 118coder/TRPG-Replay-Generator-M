# -*- coding: utf-8 -*-
"""同名工程三选一、过期覆盖、整本副本；首页版本与本机语音检测。仅用临时库。"""
import tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import start_server


def check(p, url, root):
    errors = []
    p.on('pageerror', lambda error: errors.append(str(error)))
    p.set_default_timeout(18000)
    p.add_init_script("localStorage.setItem('mw.autosave','off');localStorage.setItem('mw.tourDone','1')")
    p.goto(url+'?desktop=1&tauri=1&noReloc=1', wait_until='domcontentloaded')
    p.wait_for_selector('#homeVoiceStatus:not([data-state=checking])')
    assert p.evaluate("()=>homeVersion.textContent==='v'+MW.PRODUCT_VERSION && MW.Home.active")
    for width, height in [(1280, 800), (420, 510)]:
        p.set_viewport_size({'width': width, 'height': height})
        left, right = [p.locator(selector).bounding_box() for selector in ('#homeUpdateStrip', '#homeVoiceStatus')]
        assert left['x']==0 and left['x']+left['width']<=right['x'] and right['x']+right['width']==width
        assert left['y']==right['y'] and right['y']+right['height']==height
    p.set_viewport_size({'width': 1280, 'height': 800})
    p.locator('#homeUpdateStrip').click()
    p.wait_for_selector('#changelogView')
    version = p.locator('#homeVersion').text_content()
    assert p.locator('#changelogView .cl-ver-chip').inner_text() == version
    assert p.locator('#clList .cl-now').count() == 1
    assert p.locator('#clList .cl-group-head:has(.cl-now) b').inner_text() == version
    assert p.locator('#clArticle h1').inner_text().startswith(version + ' ')
    assert p.locator('#clArticle .cl-sec li').count() > 0
    p.keyboard.press('Escape')
    p.wait_for_selector('#changelogView', state='detached')
    # 未配置完整云端密钥时，无论本机语音三态如何，角标均提示未连接云端语音（红底白字红框），点击重测不弹窗
    for state in ('offline', 'unavailable', 'online'):
        p.route('**/api/voice/status', lambda r: r.fulfill(json={'ok':True, 'state':state, 'count':3, 'reason':'测试'}))
        p.locator('#homeVoiceStatus').click()
        p.wait_for_selector('#homeVoiceStatus[data-state=cloud-offline]')
        warn = p.locator('#homeVoiceStatus[data-state=cloud-offline]')
        assert '本次尚未连接云端语音服务，请注意' in warn.inner_text()
        style = warn.evaluate('(el)=>{const c=getComputedStyle(el);return {color:c.color,bg:c.backgroundColor}}')
        assert style['color'] in ('rgb(255, 255, 255)', 'rgba(255, 255, 255, 1)'), style
        bg_rgb = [int(x) for x in style['bg'][4:-1].split(',')]
        assert bg_rgb[0] > 150 and bg_rgb[1] < 60 and bg_rgb[2] < 60, style
    p.unroute('**/api/voice/status')
    # 填齐阿里云三项密钥后角标切回已连接态（含「阿里云」），点击保持重测不弹窗
    p.evaluate("()=>{MW.Preferences.saveTtsKeys({aliyun:{appkey:'appkey_test',akid:'LTAI_test',aksecret:'secret_test'}});window.dispatchEvent(new CustomEvent('mw:tts-keys'));}")
    p.wait_for_selector('#homeVoiceStatus[data-state=online]')
    assert '阿里云' in p.locator('#homeVoiceStatus[data-state=online]').inner_text()
    p.locator('#homeVoiceStatus').click()
    assert p.locator('#modalRoot.open').count() == 0
    p.evaluate("()=>{MW.Preferences.saveTtsKeys({});window.dispatchEvent(new CustomEvent('mw:tts-keys'));}")
    p.wait_for_selector('#homeVoiceStatus[data-state=cloud-offline]')
    print('PASS version, changelog, wide/narrow footer, voice status + retry')
    file = root/'夏夜来信.emprojects'
    box = p.locator('#nativeDialogRoot .nd-project-conflict')
    def create():
        p.locator('#homeNew').click()
        p.locator('#npName').fill('夏夜来信')
        p.locator('#npOk').click()
    def saved(name):
        p.wait_for_function('n=>MW.S.localBundle?.name===n && !MW.S.ui.saving && !MW.S.ui.compileBusy && !MW.Home.active', arg=name)
        assert not p.locator('.home-status').is_visible()
    create(); saved('夏夜来信')
    original = file.read_bytes()
    p.evaluate('()=>MW.Home.close()')
    create(); box.wait_for()
    assert '夏夜来信-副本' in box.inner_text() and p.evaluate('document.activeElement.dataset.r')=='copy'
    p.keyboard.press('Escape'); box.wait_for(state='hidden')
    assert p.locator('#npName').input_value()=='夏夜来信' and p.evaluate('MW.Home.active')
    assert file.read_bytes()==original and len(list(root.glob('*.emprojects')))==1
    p.locator('#npOk').click(); box.wait_for(); p.keyboard.press('Enter'); saved('夏夜来信-副本')
    assert file.read_bytes()==original
    copy = root/'夏夜来信-副本.emprojects'
    p.evaluate("""async()=>{await MW.addEpisode('第二集');await MW.addEpisode('第三集');
      MW.mark('本次改动');MW.applyScript('[小白]:保留整个工程');await MW.saveProject(true);
      MW.S.doc.meta.name='夏夜来信';MW.S.ui.dirty=true;MW.emit('doc');}""")
    prior=copy.read_bytes()
    p.keyboard.press('Control+s'); box.wait_for()
    assert '夏夜来信-副本-2' in box.inner_text() and box.count()==1
    box.locator('[data-r="0"]').click()
    p.wait_for_function('()=>!MW.S.ui.saving && MW.S.ui.dirty && !MW.S.ui.saveError')
    assert copy.read_bytes()==prior and file.read_bytes()==original and not p.locator('.toast.err').count()
    p.keyboard.press('Control+s'); box.wait_for()
    box.locator('[data-r=copy]').click(); saved('夏夜来信-副本-2')
    assert copy.read_bytes()==prior and file.read_bytes()==original
    assert p.evaluate("async()=> (await MW.api.load('夏夜来信-副本-2','第三集',true)).episodes")==['剧本','第二集','第三集']
    assert p.evaluate("MW.S.doc.meta.name==='夏夜来信-副本-2' && MW.currentEpisode()==='第三集'")
    print('PASS cancel, Enter, Ctrl+S, numbered copy with 3 scripts, no duplicate toast')
    # 用另一个编辑者在确认期间写入新版本，过期确认不能覆盖对方的内容。
    p.evaluate("""async()=>{const name='夏夜来信',doc=MW.S.doc;
      try{await MW.api.save(name,doc,'',{action:'copy'})}catch(e){window.choice=e.payload.error;}
      const row=await MW.api.load(name,'',true);row.doc.rgl+='/second-writer';
      await MW.api.save(name,row.doc,'',{action:'save',projectName:name});}""")
    newer=file.read_bytes(); assert newer!=original
    assert p.evaluate("""async()=>{try{await MW.api.save('夏夜来信',MW.S.doc,'',{action:'copy',overwrite:true,overwriteRevision:choice.revision})}
      catch(e){return e.code==='E_CONFLICT' && !e.payload.error.reason && e.message.includes('确认期间')}}""")
    assert file.read_bytes()==newer
    p.evaluate("""()=>{MW.S.doc.meta.name='夏夜来信';MW.S.ui.dirty=true;localStorage.setItem('mw.autosave','on');MW.autosave();}""")
    box.wait_for();box.locator('[data-r=overwrite]').click();saved('夏夜来信')
    assert p.evaluate("async()=> (await MW.api.load('夏夜来信','第三集',true)).doc.rgl.includes('保留整个工程')")
    assert any(f.read_bytes()==newer for f in (root/'.moworkshop-backups').rglob('*.emprojects'))
    assert original!=file.read_bytes() and not errors, errors
    print('PASS stale overwrite refused, explicit overwrite on autosave, full pre-overwrite disk backup')


def run():
    with tempfile.TemporaryDirectory(prefix='mw-conflict-') as folder, sync_playwright() as pw:
        server,url=start_server(folder)
        try:
            browser=pw.chromium.launch(channel='msedge',headless=True)
            try: check(browser.new_page(),url,Path(folder))
            finally: browser.close()
        finally:
            server.terminate();server.wait(timeout=10)


if __name__=='__main__':
    run()
