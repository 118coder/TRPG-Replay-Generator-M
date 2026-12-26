"""在隔离工程真实点选和按键；步骤失败与页面异常均使回归失败。不合成语音。"""
import tempfile
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, fresh, idle


VOICE = '#tlLanes [data-lane="voice"] .clip[data-line="1"]'
SFX = '#tlLanes [data-lane="sfx"] .clip[data-line="1"][data-sfx="2"]'
BUBBLE = '#tlLanes [data-lane="layer:Bb"] .clip[data-line="1"]'
MAIN = '#tlLanes [data-lane="main"] .clip[data-line="1"]'
A = "[小白.default]:测试第一句{'@/voice.wav';*2}{提示;4}{提示;40}"
B = '[小白.default]:测试第二句'


def setup(page):
    fresh(page)
    page.evaluate("""async text=>{
      MW.S.doc.rgl=text;
      MW.S.doc.overrides.lines={'2':{duration:110}};
      await MW.compileNow();MW.S.ui.timelineMode='pro';MW.Timeline.setZoom(125);MW.Timeline.render();
      MW.seekFrame(21,{select:false});
    }""", A+'\n'+B)
    idle(page)
    page.wait_for_selector(VOICE)
    return page.evaluate('()=>MW.stmtOfLine(2).start')


def raw(page):
    return page.evaluate('()=>MW.S.doc.rgl')


def hit(page, key):
    page.keyboard.press(key)
    idle(page, 240)


def audio_delete(page):
    start = setup(page)
    page.locator(VOICE).click()
    assert page.locator('#tlSection').inner_text() == '小节 · 配音'
    assert page.locator('#tlLanes .clip.selected').count() == 1
    hit(page, 'Delete')
    hit(page, 'Delete')
    assert raw(page) == A.replace("{'@/voice.wav';*2}",'')+'\n'+B, raw(page)
    assert page.evaluate('()=>MW.stmtOfLine(2).start') == start
    assert page.evaluate('()=>MW.S.tl.audio.map(a=>[a.voice,a.delay])') == [[False,4],[False,40]]
    assert page.evaluate('()=>MW.Sound.tracks(MW.S.tl.segments[0]).noSpeech===true')
    assert page.locator(BUBBLE).count() and not page.locator(VOICE).count()
    hit(page, 'Control+z')
    assert raw(page) == A+'\n'+B and page.locator(VOICE).count() == 1
    page.locator(SFX).click()
    assert page.locator(SFX+'.selected').count() == 1
    assert page.evaluate('()=>MW.S.time') == 21
    hit(page,'Backspace')
    assert raw(page) == A.replace('{提示;40}','')+'\n'+B, raw(page)
    assert page.locator(VOICE).count() and page.locator(BUBBLE).count()
    assert page.evaluate('()=>MW.stmtOfLine(2).start') == start
    print('PASS 配音单删、连续 Delete 不删剧本、撤销及两个同名音效只删第二个')


def sound_edit(page):
    setup(page)
    page.locator(SFX).click()
    hit(page, 'Alt+ArrowRight')
    assert '{提示;41}' in raw(page) and '{提示;4}' in raw(page), raw(page)
    page.locator(SFX).dblclick()
    assert not page.locator('#tlClipPop #cpTrack').is_visible()
    page.locator('#cpShift').fill('-2')
    page.locator('#tlClipPop [data-cp-act="apply"]').click()
    idle(page)
    assert '{提示;39}' in raw(page), raw(page)
    page.locator(SFX).click(button='right')
    page.locator('#ctxRoot .ctx-item').filter(has_text='只删除这个小节').first.click()
    idle(page)
    assert raw(page) == A.replace('{提示;40}','')+'\n'+B, raw(page)
    page.locator(VOICE).click()
    origin = page.evaluate('()=>MW.S.tl.audio.find(e=>e.voice).frame')
    hit(page,'Alt+Shift+ArrowRight')
    assert page.evaluate('()=>MW.getOv(1).voiceClip?.start') == origin+5
    page.locator(VOICE).dblclick()
    page.locator('#tlClipPop [data-cp-act="restore"]').click()
    idle(page)
    assert not page.evaluate('()=>!!MW.getOv(1).voiceClip')
    print('PASS 按帧微调、双击编辑、右键只删音效、配音一键回原位')


def picture_delete(page):
    start = setup(page)
    audio = page.evaluate('()=>MW.S.tl.audio')
    page.locator(BUBBLE).dblclick()
    page.locator('#tlClipPop [data-cp-act="del"]').click()
    idle(page)
    assert raw(page) == A+'\n'+B and page.evaluate('()=>MW.S.tl.audio') == audio
    assert page.evaluate('()=>MW.stmtOfLine(2).start') == start
    assert not page.locator(BUBBLE).count()
    assert page.locator(BUBBLE.replace('line="1"','line="2"')).count()
    hit(page,'Control+z')
    assert page.locator(BUBBLE).count()
    page.locator(BUBBLE).click()
    hit(page,'Control+k')
    assert raw(page) == A+'\n'+B
    page.locator('#inspFoot [data-act="delete"]').click()
    idle(page)
    assert not page.locator(BUBBLE).count() and raw(page) == A+'\n'+B
    print('PASS 双击和检查器仅移除本句气泡，声音、时长和后句不变，子轨不误切整段')


def clipboard(page):
    start = setup(page)
    page.locator(SFX).click()
    hit(page, 'Control+x')
    assert raw(page) == A.replace('{提示;40}','')+'\n'+B
    page.evaluate('t=>MW.seekFrame(t,{select:false})',start+9)
    hit(page,'Control+v')
    assert raw(page) == A.replace('{提示;40}','')+'\n'+B+'{提示;9}', raw(page)
    page.locator(VOICE).click()
    hit(page,'Control+c')
    page.evaluate('t=>MW.seekFrame(t,{select:false})',start+12)
    hit(page,'Control+v')
    text = raw(page)
    assert text.count('voice.wav')==2 and text.count('测试第二句')==1, text
    assert page.evaluate('()=>MW.getOv(2).voiceClip?.start') == start+12
    hit(page,'Control+v')
    assert raw(page) == text
    print('PASS 剪切音效、跨句粘贴语音到播放头，保护已有配音')


def whole_section(page):
    setup(page)
    page.locator(MAIN).click()
    assert page.locator('#tlSection').inner_text() == '大节 · 整段'
    assert page.locator(VOICE+'.tl-linked').count() == 1
    hit(page,'Escape')
    hit(page,'Delete')
    assert raw(page) == A+'\n'+B
    page.locator(SFX).click(button='right')
    page.locator('#ctxRoot .ctx-item').filter(has_text='选中所在大节').first.click()
    hit(page,'Delete')
    assert raw(page) == B, raw(page)
    hit(page,'Control+z')
    assert raw(page) == A+'\n'+B
    print('PASS 大节关联提示、取消选择防误删、明确切到大节才整段删除及撤销')


def main():
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='round88-', dir=tmp) as projects:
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
                for test in (audio_delete, sound_edit, picture_delete, clipboard, whole_section):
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
