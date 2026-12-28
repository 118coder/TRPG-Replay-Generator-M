# -*- coding: utf-8 -*-
"""第 114 轮回归：含素材完整归档 ZIP 一键导入成新副本（不覆盖原工程、媒体入新目录）。"""
import base64
import shutil
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright

from test_round62_stage_station_ae_entry import ROOT, start_server, idle

REPORT = ROOT / 'qa-report' / 'round114'
READY = "()=>!!(window.MW?.S?.ready && MW.S.doc && !MW.S.ui.compileBusy)"


def init_page(context, url):
    page = context.new_page()
    page.set_default_timeout(15000)
    page.add_init_script("localStorage.setItem('mw.autosave','off');localStorage.setItem('mw.tourDone','1')")
    page.goto(url + '?mode=normal&noReloc=1', wait_until='domcontentloaded')
    page.wait_for_function(READY, timeout=20000)
    idle(page)
    return page


def test_archive(browser, url1, projects1, url2, projects2, work):
    media_bytes = b'FAKE-PNG-ARCHIVE-PAYLOAD-114'
    media_src = Path(projects1) / '海报.png'
    media_src.write_bytes(media_bytes)

    ctx1 = browser.new_context(viewport={'width': 1280, 'height': 720})
    page1 = init_page(ctx1, url1)
    media_line = "\n海报 = Animation(filepath='" + str(media_src).replace('\\', '/') + "')\n"
    page1.evaluate("""async(line)=>{
      await MW.replaceProject(()=>MW.api.sample());
      MW.S.doc.meta.name='归档测试';
      MW.S.doc.media += line;
      MW.S.doc.rgl += '\\n# FULL-ARCHIVE-114';
      MW.emit('doc'); await MW.compileNow(); await MW.saveProject(true);
      await MW.replaceProject(()=>MW.api.load('归档测试','',true));
    }""", media_line)
    idle(page1)
    packed = page1.evaluate("async()=>await MW.api.projectPack(MW.S.doc)")
    assert packed.get('files', 0) >= 1 and packed.get('rehearsal', {}).get('passed') is True, packed
    zip_src = Path(packed['path'])
    assert zip_src.is_file() and zip_src.stat().st_size > 1000, packed
    zip_work = work / '归档测试-打包.zip'
    shutil.copy2(zip_src, zip_work)
    page1.screenshot(path=str(REPORT / 'archive-packed-before-import-1280.png'), animations='disabled')
    ctx1.close()

    # 第二台“电脑”：全新 projects 目录，原素材文件根本没有。
    ctx2 = browser.new_context(viewport={'width': 1280, 'height': 720})
    errors = []
    ctx2.on('page', lambda p: p.on('pageerror', lambda e: errors.append(str(e)[:420])))
    page2 = init_page(ctx2, url2)
    page2.evaluate("async()=>{await MW.Home.close();}")
    page2.wait_for_function("()=>document.body.dataset.home==='1'")
    assert page2.evaluate("()=>MW.DropOpen?.isProjectName('完整归档.zip') === true")
    page2.locator('#homeRecovery').click()
    page2.wait_for_selector('#modalRoot.open #recArchiveBtn')
    assert page2.locator('#recArchiveBtn').is_visible()

    # 非摸工坊 ZIP：明确报错，不留下工程或半截文件夹。
    bad = work / '不是工程包.zip'
    bad.write_bytes(b'not a zip at all')
    page2.locator('#recArchiveFile').set_input_files(str(bad))
    page2.wait_for_function("()=>Array.from(document.querySelectorAll('#toastRoot .toast.err')).some(n=>n.innerText.includes('无法打开工程'))", timeout=8000)
    assert [p.name for p in Path(projects2).iterdir() if not p.name.startswith('.')] == [], '坏归档不应写任何工程目录'

    # 合法完整归档：首页按钮选择 ZIP → 识别确认 → 生成新副本并打开。
    page2.locator('#homeRecovery').click()
    page2.wait_for_selector('#modalRoot.open #recArchiveFile', state='attached')
    page2.locator('#recArchiveFile').set_input_files(str(zip_work))
    page2.wait_for_selector('#nativeDialogRoot .nd-box', timeout=12000)
    msg = page2.locator('#nativeDialogRoot .nd-msg').inner_text()
    assert '摸工坊完整归档' in msg and '归档测试' in msg and '要现在打开吗' in msg, msg
    page2.locator('#nativeDialogRoot .nd-box .btn.primary').click()
    page2.wait_for_function("()=>!document.querySelector('#nativeDialogRoot .nd-box') && !document.body.dataset.home && !!MW.S.doc && MW.S.doc.meta.name.includes('完整归档') && !MW.S.ui.compileBusy", timeout=25000)
    idle(page2)
    opened = page2.evaluate("""async()=>({name:MW.S.doc.meta.name,marker:MW.S.doc.rgl.includes('FULL-ARCHIVE-114'),
      media:MW.S.doc.media,bundle:MW.S.localBundle?.name||'',projects:(await MW.api.projects()).projects.map(p=>({name:p.name,title:p.title,format:p.format}))})""")
    assert opened['name'] == '归档测试-完整归档' and opened['marker'], opened
    assert 'media/图片/0001-海报.png' in opened['media'], opened['media']
    assert opened['bundle'] == '归档测试-完整归档', opened
    assert any(p['name'] == '归档测试-完整归档' and p['title'] == '归档测试-完整归档' for p in opened['projects']), opened['projects']
    target = Path(projects2) / '归档测试-完整归档'
    media_dst = target / 'media' / '图片' / '0001-海报.png'
    assert target.is_dir() and media_dst.is_file() and media_dst.read_bytes() == media_bytes, (target, list(Path(projects2).rglob('*')))
    assert not (target / 'projects').exists(), '共享素材内部目录不应残留在副本工程内'
    page2.screenshot(path=str(REPORT / 'archive-imported-1280.png'), animations='disabled')
    idle(page2)
    assert not errors, errors
    ctx2.close()
    print('PASS 完整归档：损坏 ZIP 拒绝 / 含素材 ZIP 一键导入 / 自动生成未占用副本名 / 媒体进副本目录 / 原目录无工程也成功', flush=True)


def run():
    REPORT.mkdir(parents=True, exist_ok=True)
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='archive114-a-', dir=tmp) as projects1, \
         tempfile.TemporaryDirectory(prefix='archive114-b-', dir=tmp) as projects2, \
         tempfile.TemporaryDirectory(prefix='archive114-work-', dir=tmp) as work:
        proc1, url1 = start_server(projects1)
        proc2 = None
        try:
            proc2, url2 = start_server(projects2)
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True, args=['--autoplay-policy=no-user-gesture-required'])
                try:
                    test_archive(browser, url1, projects1, url2, projects2, Path(work))
                except Exception:
                    for i, ctx in enumerate(browser.contexts):
                        if ctx.pages:
                            try: ctx.pages[0].screenshot(path=str(REPORT / f'round114-error-{i}.png'), animations='disabled')
                            except Exception: pass
                    raise
                finally:
                    browser.close()
        finally:
            for p in (proc1, proc2):
                if p is not None:
                    p.terminate()
                    try: p.wait(timeout=10)
                    except Exception: p.kill()


if __name__ == '__main__':
    run()
