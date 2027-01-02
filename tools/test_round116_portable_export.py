# -*- coding: utf-8 -*-
"""第 116 轮回归：便携工程 ZIP 导出 → 解压 → 直接打开 .emprojects 自动定位同目录素材 → 继续保存。"""
import hashlib
import json
import shutil
import tempfile
import urllib.request
import zipfile
from pathlib import Path

from playwright.sync_api import sync_playwright

from test_round62_stage_station_ae_entry import ROOT, start_server, idle

REPORT = ROOT / 'qa-report' / 'round116'
READY = "()=>!!(window.MW?.S?.ready && MW.S.doc && !MW.S.ui.compileBusy)"


def init_page(context, url):
    page = context.new_page()
    page.set_default_timeout(20000)
    page.add_init_script("localStorage.setItem('mw.autosave','off');localStorage.setItem('mw.tourDone','1')")
    page.goto(url + '?mode=normal&noReloc=1', wait_until='domcontentloaded')
    page.wait_for_function(READY, timeout=20000)
    idle(page)
    return page


def test_portable(browser, url1, projects1, url2, projects2, work):
    poster = Path(projects1) / '海报.png'
    poster.write_bytes(b'PORTABLE-POSTER-116' + b'x' * 128)
    seq_dir = Path(projects1) / '序列'
    seq_dir.mkdir()
    (seq_dir / 'sp_1.png').write_bytes(b'FRAME-ONE-116')
    (seq_dir / 'sp_2.png').write_bytes(b'FRAME-TWO-116')

    ctx1 = browser.new_context(viewport={'width': 1280, 'height': 720})
    page1 = init_page(ctx1, url1)
    lines = "\n海报 = Animation(filepath='" + str(poster).replace('\\', '/') + "')\n序列 = Animation(filepath='" + str(seq_dir / 'sp_[0-9].png').replace('\\', '/') + "')\n"
    page1.evaluate("""async(line)=>{
      await MW.replaceProject(()=>MW.api.sample());
      MW.S.doc.meta.name='便携测试';
      MW.S.doc.media += line;
      MW.S.doc.rgl += '\\n# PORTABLE-116';
      MW.emit('doc'); await MW.compileNow(); await MW.saveProject(true);
      await MW.replaceProject(()=>MW.api.load('便携测试','',true));
    }""", lines)
    idle(page1)
    packed = page1.evaluate("async()=>await MW.api.projectPack(MW.S.doc)")
    assert packed.get('rehearsal', {}).get('passed') is True, packed
    assert packed['name'].endswith('-便携工程.zip'), packed['name']
    assert packed.get('files', 0) >= 2 and not packed.get('skipped'), packed
    zip_src = Path(packed['path'])
    assert zip_src.is_file() and zip_src.stat().st_size > 1000
    ctx1.close()

    extract_root = work / 'unzipped'
    with zipfile.ZipFile(zip_src) as z:
        names = z.namelist()
        z.extractall(extract_root)
    assert all(n.startswith('便携测试/') for n in names if not n.endswith('/')), names
    ems = list(extract_root.rglob('*.emprojects'))
    assert len(ems) == 1, ems
    em = ems[0]
    folder = em.parent
    assert em.name == '便携测试.emprojects' and folder.name == '便携测试', em
    assert (folder / 'media').is_dir() and (folder / 'README.txt').is_file() and (folder / '素材索引.json').is_file()
    copied = {p.name: p for p in (folder / 'media').rglob('*') if p.is_file()}
    poster_copy = [p for p in (folder / 'media').rglob('*') if p.is_file() and p.name.endswith('海报.png')]
    assert len(poster_copy) == 1 and poster_copy[0].read_bytes() == poster.read_bytes(), list(copied)
    assert copied['sp_1.png'].read_bytes() == b'FRAME-ONE-116' and copied['sp_2.png'].read_bytes() == b'FRAME-TWO-116', list(copied)
    index = json.loads((folder / '素材索引.json').read_text(encoding='utf-8'))
    assert index['projectFile'] == '便携测试.emprojects' and index['mediaCount'] >= 2, index
    assert 'media/序列/' in json.dumps(index, ensure_ascii=False)

    # 第二台电脑：全新 projects 目录，仅提供解压后的文件夹。
    ctx2 = browser.new_context(viewport={'width': 1280, 'height': 720})
    page2 = init_page(ctx2, url2)
    errors = []
    page2.on('pageerror', lambda e: errors.append(str(e)[:420]))
    em_path = str(em).replace('\\', '/')
    page2.evaluate("""async(path)=>{
      const r=await MW.replaceProject(()=>MW.api.rgpjOpen(path,null,false),{dirty:false});
      window.__portableOpen=r;
    }""", em_path)
    page2.wait_for_function("()=>!!window.__portableOpen && !MW.S.ui.compileBusy", timeout=20000)
    idle(page2)
    opened = page2.evaluate("""()=>({
      name:MW.S.doc.meta.name, marker:MW.S.doc.rgl.includes('PORTABLE-116'), media:MW.S.doc.media,
      bundle:MW.S.localBundle?.name||'', bundlePath:MW.S.localBundle?.path||'', errors:MW.S.diags?.errors?.length||0
    })""")
    assert opened['name'] == '便携测试' and opened['marker'], opened
    assert opened['bundle'] == '便携测试' and '便携测试.emprojects' in opened['bundlePath'].replace('\\', '/'), opened
    assert opened['errors'] == 0, opened
    # 同目录普通素材和通配符序列帧都应由服务端按当前素材根定位成功。
    seq1 = folder / 'media' / '序列' / '0001' / 'sp_1.png'
    assert seq1.is_file(), list((folder / 'media').rglob('*'))
    asset_checks = page2.evaluate("""async(seq)=>{
      const mid=MW.S.doc.media;
      const path=(mid.match(/海报\\s*=\\s*Animation\\(filepath='([^']+)'/)||[])[1]||'';
      const a=path?await fetch('/api/asset?path='+encodeURIComponent(path)).then(r=>r.status).catch(()=>0):0;
      const b=await fetch('/api/asset?path='+encodeURIComponent(seq)).then(r=>r.status).catch(()=>0);
      return {posterPath:path,posterStatus:a,seqStatus:b,mediaText:mid};
    }""", '@/media/序列/0001/sp_1.png')
    assert asset_checks['posterStatus'] == 200 and asset_checks['seqStatus'] == 200, asset_checks
    # 解压目录打开是原地读，不得先在 projects 目录生成重复副本。
    assert [p.name for p in Path(projects2).iterdir() if not p.name.startswith('.')] == [], list(Path(projects2).iterdir())
    page2.screenshot(path=str(REPORT / 'portable-opened-1280.png'), animations='disabled')

    # 继续编辑并保存：生成 projects/便携测试.emprojects，原解压工程不被改写。
    page2.evaluate("""async()=>{
      MW.mark('便携输出后续编辑');
      MW.applyScript(MW.S.doc.rgl+'\\n# PORTABLE-116-EDIT');
      MW.emit('doc'); await MW.compileNow(); await MW.saveProject(false);
    }""")
    idle(page2)
    # 前台仍持有旧的相对序列路径。连续保存不能把第一次重链的路径冲回相对路径。
    page2.evaluate("async()=>{await MW.saveProject(true);}")
    saved = page2.evaluate("async()=>{const disk=await MW.api.load('便携测试','',true);return {rgl:disk.doc.rgl,projects:(await MW.api.projects()).projects.map(p=>p.name)}}")
    assert 'PORTABLE-116-EDIT' in saved['rgl'] and '便携测试' in saved['projects'], saved
    reopened = page2.evaluate(r"""async()=>{
      await MW.replaceProject(()=>MW.api.load('便携测试'));
      const pattern=MW.S.doc.media.match(/序列\s*=\s*Animation\(filepath='([^']+)'/)[1];
      const frame=pattern.replace('[0-9]','2');
      return [pattern, await (await fetch('/api/asset?path='+encodeURIComponent(frame))).text()];
    }""")
    assert 'media/序列/' in reopened[0] and not reopened[0].startswith('@/') and reopened[1]=='FRAME-TWO-116', reopened
    # 解压出来的原 .emprojects 仍在原目录；继续编辑保存的是 projects 里的本机副本。
    assert em.is_file() and (Path(projects2) / '便携测试.emprojects').is_file()
    assert not errors, errors
    ctx2.close()
    print('PASS 便携工程：导出标准 .emprojects + media / 解压直接打开 / 同目录普通与通配符素材定位 / 原地读不复制 / 继续保存', flush=True)


def run():
    REPORT.mkdir(parents=True, exist_ok=True)
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='portable116-a-', dir=tmp) as projects1, \
         tempfile.TemporaryDirectory(prefix='portable116-b-', dir=tmp) as projects2, \
         tempfile.TemporaryDirectory(prefix='portable116-work-', dir=tmp) as work:
        proc1, url1 = start_server(projects1)
        proc2 = None
        try:
            proc2, url2 = start_server(projects2)
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True, args=['--autoplay-policy=no-user-gesture-required'])
                try:
                    test_portable(browser, url1, projects1, url2, projects2, Path(work))
                except Exception:
                    for i, ctx in enumerate(browser.contexts):
                        if ctx.pages:
                            try: ctx.pages[i].screenshot(path=str(REPORT / f'round116-error-{i}.png'), animations='disabled')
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
