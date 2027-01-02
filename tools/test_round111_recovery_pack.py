# -*- coding: utf-8 -*-
"""第 111 轮回归：恢复包跨电脑导出/导入、校验、重复导入、导入副本与保存闭环。"""
import json
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright

from test_round62_stage_station_ae_entry import ROOT, start_server, idle

REPORT = ROOT / 'qa-report' / 'round111'
READY = "()=>!!(window.MW?.S?.ready && MW.S.doc && !MW.S.ui.compileBusy)"


def init_page(context, url):
    page = context.new_page()
    page.set_default_timeout(15000)
    page.add_init_script("localStorage.setItem('mw.autosave','off');localStorage.setItem('mw.tourDone','1')")
    page.goto(url + '?mode=normal&noReloc=1', wait_until='domcontentloaded')
    page.wait_for_function(READY, timeout=20000)
    idle(page)
    return page


def open_home_recovery(page):
    page.evaluate("async()=>{await MW.Home.close();}")
    page.wait_for_function("()=>document.body.dataset.home==='1'")
    page.locator('#homeRecovery').click()
    page.wait_for_selector('#modalRoot.open #recAllPanel')
    page.wait_for_selector('#recAllPanel .rec-row, #recAllPanel .rec-empty')


def confirm(page):
    page.wait_for_selector('#nativeDialogRoot .nd-box')
    msg = page.locator('#nativeDialogRoot .nd-msg').inner_text()
    page.locator('#nativeDialogRoot .nd-box .btn.primary').click()
    page.wait_for_selector('#nativeDialogRoot .nd-box', state='detached')
    return msg


def wait_toast(page, text, kind='ok'):
    sel = '#toastRoot .toast:not(.err):not(.warn)' if kind == 'ok' else (f'#toastRoot .toast.{kind}' if kind else '#toastRoot .toast')
    page.wait_for_function("([sel,text])=>Array.from(document.querySelectorAll(sel)).some(n=>n.innerText.includes(text))", arg=[sel, text], timeout=8000)


def test_pack(page_a, context_b, url, work):
    # 电脑 A：做一份真实保存，导出恢复包。
    page_a.evaluate("""async()=>{
      await MW.Recovery.clearAll();
      const original = MW.S.doc.meta.name;
      MW.mark('恢复包版本'); MW.applyScript(MW.S.doc.rgl + '\\n# PACK111-ALPHA');
      MW.emit('doc'); await MW.compileNow(); await MW.saveProject(false);
      window.__packOriginal = original;
    }""")
    original = page_a.evaluate("()=>window.__packOriginal")
    snap = page_a.evaluate("""async()=>{const slim=await MW.Recovery.list(MW.Recovery.currentKey());
      const rows=await Promise.all(slim.map(r=>MW.Recovery.get(r.id)));
      return {n:rows.length,title:rows[0]?.title,marker:rows[0]?.doc.rgl.includes('PACK111-ALPHA')};}""")
    assert snap == {'n': 1, 'title': original, 'marker': True}, snap

    open_home_recovery(page_a)
    page_a.screenshot(path=str(REPORT / 'before-export-1280.png'), animations='disabled')
    with page_a.expect_download(timeout=10000) as di:
        page_a.locator('#recAllPanel .rec-row [data-rec-action="export"]').click()
    download = di.value
    assert download.suggested_filename.endswith('.mwrecovery'), download.suggested_filename
    exported_path = work / 'exported.mwrecovery'
    download.save_as(str(exported_path))
    pkg = json.loads(exported_path.read_text(encoding='utf-8'))
    assert pkg['format'] == 'moworkshop-recovery' and pkg['version'] == 1, pkg.get('format')
    assert pkg['snapshot']['title'] == original and 'PACK111-ALPHA' in pkg['snapshot']['doc']['rgl'], pkg['snapshot']['title']
    assert pkg.get('checksum'), '恢复包必须带校验'
    assert 'sourcePath' not in pkg['snapshot'] and 'key' not in pkg['snapshot'], '恢复包不应携带本机工程键或来源路径'

    tampered = json.loads(json.dumps(pkg, ensure_ascii=False))
    tampered['snapshot']['title'] = '被改过的标题'
    tampered_path = work / 'tampered.mwrecovery'
    tampered_path.write_text(json.dumps(tampered, ensure_ascii=False, indent=2), encoding='utf-8')
    invalid_path = work / 'not-pack.mwrecovery'
    invalid_path.write_text('{"hello":"world"}', encoding='utf-8')

    # 电脑 B：全新浏览器上下文，本机恢复点应为 0，靠文件导入。
    page_b = init_page(context_b, url)
    assert page_b.evaluate("async()=>(await MW.Recovery.list(null)).length") == 0
    open_home_recovery(page_b)
    assert page_b.locator('#recAllPanel .rec-row').count() == 0
    assert page_b.locator('#recImportBtn').is_visible() and page_b.locator('#recClearAll').is_disabled()

    page_b.locator('#recImportFile').set_input_files(str(tampered_path))
    wait_toast(page_b, '校验不一致', 'err')
    assert page_b.locator('#recAllPanel .rec-row').count() == 0
    page_b.locator('#recImportFile').set_input_files(str(invalid_path))
    wait_toast(page_b, '不是摸工坊恢复包', 'err')
    assert page_b.locator('#recAllPanel .rec-row').count() == 0
    page_b.wait_for_function("()=>!document.querySelector('#toastRoot .toast.err')", timeout=8000)

    page_b.locator('#recImportFile').set_input_files(str(exported_path))
    page_b.wait_for_selector('#recAllPanel .rec-row')
    wait_toast(page_b, '已导入恢复包', 'ok')
    assert page_b.locator('#recAllPanel .rec-row').count() == 1
    text = page_b.locator('#recAllPanel .rec-row').inner_text()
    assert original in text and '导入恢复包' in text and '作为副本打开' in text, text
    assert '原快照' in text, text
    page_b.wait_for_timeout(150)
    page_b.screenshot(path=str(REPORT / 'imported-1280.png'), animations='disabled')

    # 小窗不漏按钮、不横向溢出。
    page_b.set_viewport_size({'width': 1024, 'height': 680})
    page_b.wait_for_timeout(120)
    fit = page_b.evaluate("""()=>{const b=document.querySelector('#modalBox').getBoundingClientRect();
      const row=document.querySelector('#recAllPanel .rec-row').getBoundingClientRect();
      const buttons=['restore','export','delete'].map(a=>{const n=document.querySelector(`#recAllPanel [data-rec-action="${a}"]`).getBoundingClientRect();return [a,n.left>=b.left-1,n.right<=b.right+1,n.width>0];});
      return {sw:document.documentElement.scrollWidth,iw:innerWidth,rowL:row.left,rowR:row.right,boxL:b.left,boxR:b.right,buttons};}""")
    assert fit['sw'] <= fit['iw'] + 1 and fit['rowL'] >= fit['boxL'] - 1 and fit['rowR'] <= fit['boxR'] + 1, fit
    assert all(l and r and w for _, l, r, w in fit['buttons']), fit
    page_b.screenshot(path=str(REPORT / 'imported-1024.png'), animations='disabled')
    page_b.set_viewport_size({'width': 1280, 'height': 720})

    # 重复导入同一份：只更新时间，不增加行数。
    page_b.locator('#recImportFile').set_input_files(str(exported_path))
    wait_toast(page_b, '已经导入过', 'ok')
    page_b.wait_for_timeout(120)
    assert page_b.locator('#recAllPanel .rec-row').count() == 1

    # 导入后的恢复点仍可再次导出，内容仍是同一份完整工程。
    with page_b.expect_download(timeout=10000) as di:
        page_b.locator('#recAllPanel .rec-row [data-rec-action="export"]').click()
    again = di.value
    again_path = work / 're-exported.mwrecovery'
    again.save_as(str(again_path))
    again_pkg = json.loads(again_path.read_text(encoding='utf-8'))
    assert again_pkg['checksum'] == pkg['checksum'] and 'PACK111-ALPHA' in again_pkg['snapshot']['doc']['rgl']
    assert page_b.evaluate("t=>{const p=MW.RecoveryDomain.parsePackage(t);return p.snapshot.title+'|'+p.snapshot.lines}", again_path.read_text(encoding='utf-8')).startswith(original + '|')

    # 导入后只作为新副本打开；原工程文件不被覆盖，保存副本后两份工程都在。
    before_projects = page_b.evaluate("async()=>(await MW.api.projects()).projects.map(p=>p.name).sort()")
    page_b.locator('#recAllPanel .rec-row [data-rec-action="restore"]').click()
    msg = confirm(page_b)
    assert '作为一个新副本打开' in msg and '不会覆盖原工程' in msg, msg
    page_b.wait_for_function("()=>!document.querySelector('#modalRoot.open') && !document.body.dataset.home && !!MW.S.doc", timeout=20000)
    page_b.wait_for_function(READY, timeout=20000)
    idle(page_b)
    opened = page_b.evaluate("""async()=>({name:MW.S.doc.meta.name,source:MW.S.source,bundle:MW.S.localBundle,dirty:MW.S.ui.dirty,
      marker:MW.S.doc.rgl.includes('PACK111-ALPHA'),projects:(await MW.api.projects()).projects.map(p=>p.name).sort()})""")
    assert '恢复' in opened['name'] and opened['name'] != original, opened
    assert opened['source'] is None and opened['bundle'] is None and opened['dirty'] and opened['marker'], opened
    assert opened['projects'] == before_projects, ('只打开副本时不能新增或覆盖 projects', opened, before_projects)

    page_b.evaluate("async()=>{await MW.saveProject(false);}")
    after_projects = page_b.evaluate("async()=>(await MW.api.projects()).projects.map(p=>p.name).sort()")
    assert original in after_projects and len(after_projects) == len(before_projects) + 1 and any('恢复' in n and n != original for n in after_projects), after_projects
    print('PASS 恢复包：跨上下文导出/导入 / 防篡改 / 重复导入不增行 / 再次导出 / 只开副本 / 保存副本不覆盖', flush=True)


def test_drop_import(context_c, url, package_path):
    """把 .mwrecovery 直接拖进窗口：导入后自动打开恢复点列表，不要求先手动点导入按钮。"""
    page = init_page(context_c, url)
    page.evaluate("async()=>{await MW.Recovery.clearAll(); await MW.Home.close();}")
    page.wait_for_function("()=>document.body.dataset.home==='1'")
    assert page.evaluate("()=>MW.DropOpen?.isPackName?.('x.mwrecovery') && !MW.DropOpen?.isProjectName?.('x.mwrecovery')")
    text = package_path.read_text(encoding='utf-8')
    page.evaluate("""([text,name])=>{const dt=new DataTransfer(); dt.items.add(new File([text],name,{type:'application/json'}));
      window.dispatchEvent(new DragEvent('drop',{bubbles:true,cancelable:true,dataTransfer:dt}));}""", [text, package_path.name])
    page.wait_for_selector('#modalRoot.open #recAllPanel .rec-row', timeout=12000)
    wait_toast(page, '已导入恢复包', 'ok')
    row = page.locator('#recAllPanel .rec-row').first.inner_text()
    assert '导入恢复包' in row and '作为副本打开' in row, row
    page.locator('#modalBox [data-close]').first.click()
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open')")
    page.close()
    print('PASS 恢复包拖入：.mwrecovery 直接导入并打开恢复点列表', flush=True)


def run():
    REPORT.mkdir(parents=True, exist_ok=True)
    root = ROOT / '.build-tmp'
    root.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='pack111-projects-', dir=root) as projects, \
         tempfile.TemporaryDirectory(prefix='pack111-files-', dir=root) as work:
        work = Path(work)
        proc, url = start_server(projects)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True, args=['--autoplay-policy=no-user-gesture-required'])
                ctx_a = browser.new_context(viewport={'width': 1280, 'height': 720}, accept_downloads=True)
                ctx_b = browser.new_context(viewport={'width': 1280, 'height': 720}, accept_downloads=True)
                ctx_c = browser.new_context(viewport={'width': 1280, 'height': 720}, accept_downloads=True)
                errors = []
                ctx_a.on('page', lambda p: p.on('pageerror', lambda e: errors.append('A:' + str(e)[:400])))
                ctx_b.on('page', lambda p: p.on('pageerror', lambda e: errors.append('B:' + str(e)[:400])))
                ctx_c.on('page', lambda p: p.on('pageerror', lambda e: errors.append('C:' + str(e)[:400])))
                page_a = init_page(ctx_a, url)
                try:
                    test_pack(page_a, ctx_b, url, work)
                    test_drop_import(ctx_c, url, work / 'exported.mwrecovery')
                    idle(page_a)
                    assert not errors, errors
                except Exception:
                    for name, ctx in [('a', ctx_a), ('b', ctx_b)]:
                        pages = ctx.pages
                        if pages:
                            try: pages[0].screenshot(path=str(REPORT / f'round111-error-{name}.png'), animations='disabled')
                            except Exception: pass
                    raise
                finally:
                    browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    run()
