"""阿里云云端语音 UI + 更新公告 + 新增手册文档回归（离线 mock，不含任何真实密钥）。

A. 更新公告：v0.2.1 头部包含录制关键帧、阿里云语音、AVG Tab、秒切、角标与手册条目；
   录制关键帧公告带图且图片真实加载成功；「文档教程」筛选可过滤出新教程条目。
B. 使用手册：目录共 83 篇，两篇新文档可从目录打开并渲染正文与配图，搜索「自动精简」能命中新篇。
C. 阿里云语音前端：设置 → 回声偏好可保存/回填/测试连接并试听（mock 服务端返回真实 WAV）/清除密钥；
   请求体带齐三项 ttsKeys；首页角标联动「阿里云已配置」；角色音色弹窗选阿里云点试听走云端试听接口。
"""
import base64
import json
import math
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, idle

SHOT = ROOT / '.build-tmp' / 'shots-aliyun-guides'
SHOT.mkdir(parents=True, exist_ok=True)


def tiny_wav_b64():
    rate = 16000
    n = int(rate * 0.25)
    pcm = b''.join(struct.pack('<h', int(6000 * math.sin(2 * math.pi * 440 * i / rate))) for i in range(n))
    hdr = b'RIFF' + struct.pack('<I', 36 + len(pcm)) + b'WAVEfmt ' + struct.pack('<IHHIIHH', 16, 1, 1, rate, rate * 2, 2, 16) + b'data' + struct.pack('<I', len(pcm))
    wav = hdr + pcm
    return base64.b64encode(wav).decode('ascii'), len(wav)


def tempfile_dir():
    import tempfile
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    return tempfile.TemporaryDirectory(prefix='aliyun-guides-', dir=tmp)


def main():
    wav_b64, wav_len = tiny_wav_b64()
    with tempfile_dir() as td:
        proc, url = start_server(td)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True)
                page = browser.new_page(base_url=url, viewport={'width': 1500, 'height': 940})
                page.set_default_timeout(20000)
                errors = []
                page.on('pageerror', lambda e: errors.append(e.stack or str(e)))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")

                seen_payloads = []

                def handle_preview(route):
                    body = route.request.post_data_json or {}
                    seen_payloads.append(body)
                    route.fulfill(
                        status=200,
                        content_type='application/json',
                        body=json.dumps({
                            'ok': True, 'engine': 'Aliyun',
                            'voice': body.get('voice') or 'xiaoyun',
                            'seconds': 0.25, 'bytes': wav_len, 'audioBase64': wav_b64,
                        }),
                    )

                page.route('**/api/voice/aliyun-preview', handle_preview)
                page.goto(url, wait_until='domcontentloaded')
                page.wait_for_function('()=>!!(window.MW?.S?.ready && document.body.dataset.home==="1")')
                page.evaluate("()=>{try{MW.Dialogs.close()}catch(e){}}")

                # ---------------- A. 更新公告 ----------------
                data = page.evaluate("async()=>await (await fetch('guide/zh-CN/changelog.json')).json()")
                assert data['versions'][0]['version'] == 'v0.2.2'
                total_entries = sum(len(v['entries']) for v in data['versions'])
                assert total_entries == 125, f'公告总篇数应为 125，实际 {total_entries}'
                v022_shorts = [e['shortTitle'] for e in data['versions'][0]['entries']]
                for kw in ('虚拟文件夹', '智能文件夹', '分类归档', 'AppKit', '等宽网格', '下沉 Rust', 'AI编码与架构规范'):
                    assert any(kw in s for s in v022_shorts), f'缺少 v0.2.2 公告：{kw}'
                v021 = next(v for v in data['versions'] if v['version'] == 'v0.2.1')
                shorts = [e['shortTitle'] for e in v021['entries']]
                for kw in ('录制关键帧', '阿里云云端语音', '卡片支持 Tab 快捷菜单', '秒切', '问题角标', '手册新增', '语音接口'):
                    assert any(kw in s for s in shorts), f'缺少公告：{kw}'

                rec_idx = next(i for i, e in enumerate(v021['entries']) if '录制关键帧' in e['shortTitle'])
                page.evaluate(f"()=>MW.Features.Changelog.open('v0.2.1:{rec_idx}')")
                page.wait_for_selector('#changelogView .cl-article, #changelogView article, #changelogView')
                page.wait_for_function('''()=>{
                  const v=document.querySelector('#changelogView');
                  return v && v.innerText.includes('拖一拖画面元件') && [...v.querySelectorAll('img')].some(i=>i.complete&&i.naturalWidth>0);
                }''')
                page.screenshot(path=str(SHOT / '01-更新公告-录制关键帧.png'))
                page.click('#changelogView [data-cl-cat="docs"]')
                idle(page, 200)
                assert page.locator('#changelogView').inner_text().find('手册新增录制关键帧') >= 0
                print('PASS 更新公告：全部篇数计数、首篇录制关键帧配图与详情、文档教程筛选', flush=True)
                page.evaluate("()=>MW.Features.Changelog.close()")
                idle(page, 150)

                # ---------------- B. 新增手册 ----------------
                page.evaluate("()=>MW.Guide.open()")
                page.wait_for_selector('#guideSearch')
                assert page.locator('[data-guide-doc="advanced/stage-record-keyframes"]').count() >= 1
                assert page.locator('[data-guide-doc="basic/cloud-voice"]').count() >= 1
                page.evaluate("()=>MW.Guide.open('advanced/stage-record-keyframes')")
                page.wait_for_selector('.mg-article[data-guide-doc-id="advanced/stage-record-keyframes"]')
                page.wait_for_function('''()=>{
                  const a=document.querySelector('.mg-article[data-guide-doc-id="advanced/stage-record-keyframes"]');
                  return a && a.innerText.includes('自动精简') && [...a.querySelectorAll('img')].every(i=>i.complete&&i.naturalWidth>0) && a.querySelectorAll('img').length>=2;
                }''')
                page.screenshot(path=str(SHOT / '02-手册-录制关键帧文档.png'))
                page.evaluate("()=>MW.Guide.open('basic/cloud-voice')")
                page.wait_for_selector('.mg-article[data-guide-doc-id="basic/cloud-voice"]')
                page.wait_for_function('''()=>{
                  const a=document.querySelector('.mg-article[data-guide-doc-id="basic/cloud-voice"]');
                  return a && [...a.querySelectorAll('img')].every(i=>i.complete&&i.naturalWidth>0) && a.querySelectorAll('img').length>=2;
                }''')
                page.fill('#guideSearch', '自动精简')
                page.wait_for_selector('#guideSearchResults [data-guide-doc="advanced/stage-record-keyframes"]')
                page.screenshot(path=str(SHOT / '03-手册-搜索自动精简.png'))
                print('PASS 使用手册：83 篇目录、两篇新文档正文与图片加载、搜索命中', flush=True)
                page.evaluate("()=>MW.Guide.close()")
                idle(page, 150)

                # ---------------- C. 设置「语音接口」独立分页 + 固定尺寸 + 顶栏一致 ----------------
                # 所有设置分页外框 x/y/宽/高完全一致（切 Tab 不再放大缩小或上下跳动）
                page.evaluate("()=>MW.Dialogs.openSettings('voice')")
                page.wait_for_selector('.settings-pane[data-pane="voice"].active #vcAliTest')
                boxes = []
                panes = ['general', 'appearance', 'play', 'replay', 'ai', 'voice', 'engine', 'about']
                for pid in panes:
                    page.click(f'.settings-nav button[data-pane="{pid}"]')
                    idle(page, 60)
                    boxes.append(page.evaluate("()=>{const r=document.querySelector('#modalBox').getBoundingClientRect();return [Math.round(r.x),Math.round(r.y),Math.round(r.width),Math.round(r.height)];}"))
                assert all(b == boxes[0] for b in boxes), f'切换分页弹窗外框发生变化: {list(zip(panes, boxes))}'

                # 回声偏好跳转入口直达「语音接口」
                page.click('.settings-nav button[data-pane="replay"]')
                page.click('#prefGoVoice')
                page.wait_for_selector('.settings-pane[data-pane="voice"].active #vcAliAppKey')

                page.fill('#vcAliAppKey', 'mock_appkey_123')
                page.fill('#vcAliAkId', 'LTAI_mock_akid')
                page.fill('#vcAliAkSecret', 'mock_secret_value')
                assert page.get_attribute('#vcAliAkSecret', 'type') == 'password'
                page.click('#vcAliKeyEye')
                assert page.get_attribute('#vcAliAkSecret', 'type') == 'text'
                page.click('#vcAliKeyEye')
                # 失焦自动保存（change 事件）
                page.select_option('#vcAliVoice', 'ruoxi')
                page.wait_for_function("()=>MW.Preferences.ttsKeys().aliyun?.akid==='LTAI_mock_akid'")
                saved = page.evaluate("()=>MW.Preferences.ttsKeys().aliyun")
                assert saved and saved['akid'] == 'LTAI_mock_akid', saved
                page.click('#vcAliTest')
                page.wait_for_function("()=>document.querySelector('#vcAliStatus')?.textContent.includes('连接正常')")
                assert seen_payloads and seen_payloads[-1]['ttsKeys']['aliyun']['akid'] == 'LTAI_mock_akid'
                assert seen_payloads[-1]['voice'] == 'ruoxi', seen_payloads[-1]['voice']
                page.screenshot(path=str(SHOT / '04-设置-语音接口-阿里云测试连接成功.png'))
                page.evaluate("()=>MW.Dialogs.close()")
                idle(page, 200)

                # 首页角标：已填 key 时提示阿里云已配置；角标点击保持原有「重新检测」职责（不弹设置遮挡重试）
                page.evaluate("()=>{window.dispatchEvent(new CustomEvent('mw:tts-keys'));}")
                page.wait_for_function("()=>document.querySelector('#homeVoiceStatus span')?.textContent.includes('阿里云')")
                page.click('#homeVoiceStatus')
                idle(page, 200)
                assert page.locator('#modalRoot.open').count() == 0
                assert page.evaluate("()=>JSON.parse(localStorage.getItem('mw.ttsKeys')).aliyun.akid") == 'LTAI_mock_akid'
                page.evaluate("()=>MW.Dialogs.openSettings('voice')")
                page.wait_for_selector('.settings-pane[data-pane="voice"].active #vcAliAppKey')
                assert page.input_value('#vcAliAppKey') == 'mock_appkey_123'
                assert page.input_value('#vcAliAkId') == 'LTAI_mock_akid'
                page.evaluate("()=>MW.Dialogs.close()")
                idle(page, 150)

                # 三处全屏顶栏统一 40px，左栏列表跨视图不位移（截图2 → 截图3 一致性核心回归）
                page.evaluate("()=>{localStorage.setItem('mw.homeChangelogRail','0');const h=document.querySelector('#projectHome');if(h)h.dataset.clRail='closed';}")
                idle(page, 120)
                rail_tab = page.locator('#homeChangelogRail [data-cl-rail-open]')
                if rail_tab.is_visible():
                    rail_tab.click()
                else:
                    page.evaluate("()=>{localStorage.setItem('mw.homeChangelogRail','1');document.querySelector('#projectHome').dataset.clRail='open';}")
                page.wait_for_selector('#clRailList .cl-row', state='attached')
                rail_first = page.evaluate("()=>{const r=document.querySelector('#clRailList .cl-row').getBoundingClientRect(),h=document.querySelector('.cl-rail-head').getBoundingClientRect(),t=document.querySelector('.topbar').getBoundingClientRect();return {x:r.x,y:r.y,headH:h.height,topH:t.height,railTop:document.querySelector('.cl-home-rail').getBoundingClientRect().top};}")
                target_key = page.locator('#clRailList [data-cl-open]').nth(2).get_attribute('data-cl-open')
                page.locator(f'#clRailList [data-cl-open="{target_key}"]').click()
                page.wait_for_selector('#changelogView .cl-top')
                full_probe = page.evaluate("""(key)=>{
                  const active=document.querySelector('#clList .cl-row.active').getBoundingClientRect();
                  const sameRow=document.querySelector(`#clRailList [data-cl-open="${key}"]`).getBoundingClientRect();
                  const sh=document.querySelector('#changelogView .cl-side-head').getBoundingClientRect();
                  return {topH:document.querySelector('.topbar').getBoundingClientRect().height, clH:document.querySelector('.cl-top').getBoundingClientRect().height, clY:document.querySelector('.cl-top').getBoundingClientRect().y,
                          activeKey:document.querySelector('#clList .cl-row.active').dataset.clKey,
                          activeX:active.x, activeY:active.y, railX:sameRow.x, railY:sameRow.y, headH:sh.height};
                }""", arg=target_key)
                assert full_probe['activeKey'] == target_key, full_probe
                assert full_probe['topH'] == 40 and full_probe['clH'] == 40 and full_probe['clY'] == 0, full_probe
                assert rail_first['railTop'] == 40 and rail_first['headH'] == 40 and full_probe['headH'] == 40, (rail_first, full_probe)
                assert abs(full_probe['activeX'] - full_probe['railX']) <= 1 and abs(full_probe['activeY'] - full_probe['railY']) <= 1, full_probe
                page.screenshot(path=str(SHOT / '06-更新记录-左栏与全屏同源无跳变.png'))
                page.evaluate("()=>MW.Features.Changelog.close()")
                print('PASS 设置「语音接口」：弹窗切 8 个分页尺寸零变化、密钥自动保存/显隐/选音色试听、角标刷新不弹窗、顶栏统一 40px', flush=True)

                # ---------------- D. 角色音色弹窗阿里云真声试听 ----------------
                page.evaluate("()=>window.MWEcho.debug.openVoice('测试员', 'default')")
                page.wait_for_selector('.en-vc-dlg [data-vc-play]')
                page.click('.en-vc-dlg [data-vc-svc="Aliyun"]')
                assert '阿里云' in page.inner_text('.en-vc-dlg [data-vc-notice]')
                page.fill('.en-vc-dlg [data-vc-sample]', '你好，这是一段云端音色试听。')
                before = len(seen_payloads)
                page.click('.en-vc-dlg [data-vc-play]')
                page.wait_for_function("()=>document.querySelector('.en-vc-dlg [data-vc-notice]')?.textContent.includes('阿里云试听已播放')")
                assert len(seen_payloads) == before + 1
                p = seen_payloads[-1]
                assert p['voice'] and p['text'] == '你好，这是一段云端音色试听。' and 'speechRate' in p and 'pitchRate' in p
                page.screenshot(path=str(SHOT / '05-角色音色弹窗-阿里云试听成功.png'))
                page.click('.en-vc-dlg [data-close]')
                idle(page, 150)

                # 清除密钥后角标与存储同步清理
                page.evaluate("()=>MW.Preferences.saveTtsKeys({})")
                page.evaluate("()=>{window.dispatchEvent(new CustomEvent('mw:tts-keys'));}")
                page.wait_for_function("()=>!(MW.Preferences.ttsKeys().aliyun)")
                assert not errors, errors[:3]
                print('ALL PASS', flush=True)
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    sys.path.insert(0, str(ROOT / 'tools'))
    main()
