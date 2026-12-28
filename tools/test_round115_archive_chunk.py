# -*- coding: utf-8 -*-
"""第 115 轮回归：完整归档 4 MB 分块上传、顺序校验、取消清理、约 9 MB 三块导入副本。"""
import hashlib
import json
import tempfile
import urllib.request
import zipfile
from pathlib import Path

from playwright.sync_api import sync_playwright

from test_round62_stage_station_ae_entry import ROOT, start_server, idle

REPORT = ROOT / 'qa-report' / 'round115'
READY = "()=>!!(window.MW?.S?.ready && MW.S.doc && !MW.S.ui.compileBusy)"


def make_archive(path, doc, media_bytes):
    with zipfile.ZipFile(path, 'w', compression=zipfile.ZIP_STORED) as z:
        z.writestr('project/project.json', json.dumps(doc, ensure_ascii=False, separators=(',', ':')))
        z.writestr('project/media/图片/0001-big.png', media_bytes)
        z.writestr('project/README.txt', '块上传测试归档')


def init_page(context, url):
    page = context.new_page()
    page.set_default_timeout(20000)
    page.add_init_script("localStorage.setItem('mw.autosave','off');localStorage.setItem('mw.tourDone','1')")
    page.goto(url + '?mode=normal&noReloc=1', wait_until='domcontentloaded')
    page.wait_for_function(READY, timeout=20000)
    idle(page)
    return page


def test_chunk_upload(browser, url, projects, work):
    sample = json.load(urllib.request.urlopen(url + 'api/sample', timeout=10))['doc']
    sample['meta']['name'] = '大归档测试'
    sample['media'] = sample.get('media', '') + "\n大图 = Animation(filepath='@/media/图片/0001-big.png')\n"
    sample['rgl'] = sample.get('rgl', '') + '\n# BIG-ARCHIVE-115'
    media_bytes = b'\x89PNG\r\n\x1a\n' + (b'BIGMEDIA115-' * 700000)  # ~8.4 MB
    archive = work / '大归档测试.zip'
    make_archive(archive, sample, media_bytes)
    assert archive.stat().st_size > 8 * 1024 * 1024, archive.stat().st_size

    ctx = browser.new_context(viewport={'width': 1280, 'height': 720})
    page = init_page(ctx, url)
    chunks = []
    page.on('request', lambda r: chunks.append(r.url) if '/api/archive/upload/chunk' in r.url else None)
    page.evaluate("async()=>{await MW.Home.close();}")
    page.wait_for_function("()=>document.body.dataset.home==='1'")

    # 服务端顺序校验与 2 GB 上限：不依赖界面直接打 API。
    api_errors = page.evaluate("""async()=>{
      const out={};
      const b=await MW.api.archiveUploadBegin('x.zip', 10);
      out.order=(await MW.api.archiveUploadChunk(b.id, 5, btoa('abcd')).catch(e=>e.message));
      out.cancel=(await MW.api.archiveUploadCancel(b.id)).ok;
      out.tooBig=(await MW.api.archiveUploadBegin('huge.zip', 2*1024*1024*1024+1).catch(e=>e.message));
      return out;
    }""")
    assert '分块顺序不正确' in api_errors['order'] and api_errors['cancel'] is True and '2 GB 上限' in api_errors['tooBig'], api_errors

    upload_dir = Path(projects) / '.moworkshop-archive-uploads'
    # 第一次上传到识别确认后取消：临时分块必须清理，不生成工程。
    page.locator('#homeRecovery').click()
    page.wait_for_selector('#modalRoot.open #recArchiveFile', state='attached')
    page.locator('#recArchiveFile').set_input_files(str(archive))
    page.wait_for_selector('#nativeDialogRoot .nd-box', timeout=30000)
    msg = page.locator('#nativeDialogRoot .nd-msg').inner_text()
    assert '完整归档' in msg and '大归档测试' in msg and '要现在打开吗' in msg, msg
    parts = list(upload_dir.glob('*.part')) if upload_dir.is_dir() else []
    assert len(parts) == 1 and parts[0].stat().st_size == archive.stat().st_size, (parts, archive.stat().st_size)
    assert len(chunks) >= 3, ('9MB 归档应至少分 3 块上传', len(chunks))
    page.locator('#nativeDialogRoot .nd-box [data-r="0"]').click()
    page.wait_for_selector('#nativeDialogRoot .nd-box', state='detached')
    page.wait_for_function("()=>Array.from(document.querySelectorAll('#toastRoot .toast')).some(n=>n.innerText.includes('已取消完整归档导入'))", timeout=8000)
    page.wait_for_function("()=>!document.querySelector('#recArchiveFile')", timeout=5000)
    assert not list(upload_dir.glob('*.part')), '取消上传后不应残留 .part 分块'
    assert [p.name for p in Path(projects).iterdir() if not p.name.startswith('.')] == []

    # 第二次上传并确认：生成新副本，媒体文件完整落入副本目录。
    before_chunks = len(chunks)
    page.locator('#homeRecovery').click()
    page.wait_for_selector('#modalRoot.open #recArchiveFile', state='attached')
    page.locator('#recArchiveFile').set_input_files(str(archive))
    page.wait_for_selector('#nativeDialogRoot .nd-box', timeout=30000)
    page.locator('#nativeDialogRoot .nd-box .btn.primary').click()
    page.wait_for_function("()=>!document.querySelector('#nativeDialogRoot .nd-box') && !document.body.dataset.home && !!MW.S.doc && MW.S.doc.meta.name==='大归档测试-完整归档' && !MW.S.ui.compileBusy", timeout=40000)
    idle(page)
    assert len(chunks) - before_chunks >= 3, (len(chunks), before_chunks)
    opened = page.evaluate("""async()=>({name:MW.S.doc.meta.name,marker:MW.S.doc.rgl.includes('BIG-ARCHIVE-115'),media:MW.S.doc.media,
      projects:(await MW.api.projects()).projects.map(p=>p.name)})""")
    assert opened['name'] == '大归档测试-完整归档' and opened['marker'], opened
    assert 'media/图片/0001-big.png' in opened['media'], opened['media']
    target = Path(projects) / '大归档测试-完整归档' / 'media' / '图片' / '0001-big.png'
    assert target.is_file() and target.stat().st_size == len(media_bytes) and hashlib.sha256(target.read_bytes()).digest() == hashlib.sha256(media_bytes).digest()
    assert not list(upload_dir.glob('*.part')), '完成导入后不应残留 .part 分块'
    page.screenshot(path=str(REPORT / 'archive-chunk-imported-1280.png'), animations='disabled')
    ctx.close()
    print('PASS 完整归档分块上传：顺序校验 / 2 GB 拒绝 / 取消清理 / 9MB 多块上传 / 副本媒体字节一致', flush=True)


def run():
    REPORT.mkdir(parents=True, exist_ok=True)
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='chunk115-projects-', dir=tmp) as projects, \
         tempfile.TemporaryDirectory(prefix='chunk115-work-', dir=tmp) as work:
        proc, url = start_server(projects)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True, args=['--autoplay-policy=no-user-gesture-required'])
                try:
                    test_chunk_upload(browser, url, projects, Path(work))
                except Exception:
                    for i, ctx in enumerate(browser.contexts):
                        if ctx.pages:
                            try: ctx.pages[0].screenshot(path=str(REPORT / f'round115-error-{i}.png'), animations='disabled')
                            except Exception: pass
                    raise
                finally:
                    browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    run()
