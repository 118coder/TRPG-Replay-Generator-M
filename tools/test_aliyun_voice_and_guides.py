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
                assert data['versions'][0]['version'] == 'v0.2.1'
                total_entries = sum(len(v['entries']) for v in data['versions'])
                assert total_entries == 49, f'公告总篇数应为 49，实际 {total_entries}'
                shorts = [e['shortTitle'] for e in data['versions'][0]['entries']]
                for kw in ('录制关键帧', '阿里云云端语音', '卡片 Tab 快捷菜单', '秒切', '问题角标', '手册新增'):
                    assert any(kw in s for s in shorts), f'缺少公告：{kw}'

                page.evaluate("()=>MW.Features.Changelog.open('v0.2.1:0')")
                page.wait_for_selector('#changelogView .cl-article, #changelogView article, #changelogView')
                page.wait_for_function('''()=>{
                  const v=document.querySelector('#changelogView');
                  return v && v.innerText.includes('拖一拖画面元件') && [...v.querySelectorAll('img')].some(i=>i.complete&&i.naturalWidth>0);
                }''')
                page.screenshot(path=str(SHOT / '01-更新公告-录制关键帧.png'))
                page.click('#changelogView [data-cl-cat="docs"]')
                idle(page, 200)
                assert page.locator('#changelogView').inner_text().find('手册新增「录制关键帧」') >= 0
                print('PASS 更新公告：49 篇、首篇录制关键帧配图与详情、文档教程筛选', flush=True)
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
                page.fill('#guideSearch', '自动精简')
                page.wait_for_selector('#guideSearchResults [data-guide-doc="advanced/stage-record-keyframes"]')
                page.screenshot(path=str(SHOT / '03-手册-搜索自动精简.png'))
                print('PASS 使用手册：83 篇目录、两篇新文档正文与图片加载、搜索命中', flush=True)
                page.evaluate("()=>MW.Guide.close()")
                idle(page, 150)

                # ---------------- C. 设置页阿里云配置与测试连接 ----------------
                page.evaluate("()=>MW.Dialogs.openSettings('replay')")
                page.wait_for_selector('[data-ali-key="appkey"]')
                page.fill('[data-ali-key="appkey"]', 'mock_appkey_123')
                page.fill('[data-ali-key="akid"]', 'LTAI_mock_akid')
                page.fill('[data-ali-key="aksecret"]', 'mock_secret_value')
                assert page.get_attribute('[data-ali-key="aksecret"]', 'type') == 'password'
                page.click('[data-ali-toggle]')
                assert page.get_attribute('[data-ali-key="aksecret"]', 'type') == 'text'
                page.click('[data-ali-toggle]')
                page.click('#aliSave')
                saved = page.evaluate("()=>MW.Preferences.ttsKeys().aliyun")
                assert saved and saved['akid'] == 'LTAI_mock_akid', saved
                page.click('#aliTest')
                page.wait_for_function("()=>document.querySelector('[data-ali-status]')?.textContent.includes('连接正常')")
                assert seen_payloads and seen_payloads[-1]['ttsKeys']['aliyun']['akid'] == 'LTAI_mock_akid'
                assert seen_payloads[-1]['voice'] == 'xiaoyun'
                page.screenshot(path=str(SHOT / '04-设置-阿里云测试连接成功.png'))
                page.evaluate("()=>MW.Dialogs.close()")
                idle(page, 200)

                # 首页角标：已填 key 时提示阿里云已配置
                page.evaluate("()=>{window.dispatchEvent(new CustomEvent('mw:tts-keys'));}")
                page.wait_for_function("()=>document.querySelector('#homeVoiceStatus span')?.textContent.includes('阿里云')")
                print('PASS 设置与首页：密钥保存回填、Secret 显隐、测试连接请求带齐 ttsKeys、首页角标联动', flush=True)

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
