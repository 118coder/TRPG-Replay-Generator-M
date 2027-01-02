# -*- coding: utf-8 -*-
"""第 113 轮回归：服务端滚动备份列表、只读恢复副本与旧内核降级提示。

云端新服务端走真实备份/恢复链路；本机旧 runtime 没有新接口时验证明确降级提示，并用 API 模拟验证前端成功界面。
"""
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright

from test_round62_stage_station_ae_entry import ROOT, start_server, idle

REPORT = ROOT / 'qa-report' / 'round113'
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
    page.wait_for_selector('#modalRoot.open #recSourceTabs')


def show_disk_tab(page):
    page.locator('[data-rec-source="disk"]').click()
    page.wait_for_function("()=>!document.querySelector('#recDiskPanel').hidden")


def test_disk(page, url):
    page.evaluate("""async()=>{
      await MW.Recovery.clearAll();
      await MW.replaceProject(()=>MW.api.sample());
      MW.S.doc.meta.name='磁盘测试'; MW.mark('磁盘V1');
      MW.applyScript(MW.S.doc.rgl+'\\n# DISK-V1'); MW.emit('doc'); await MW.compileNow(); await MW.saveProject(true);
      MW.mark('磁盘V2'); MW.applyScript(MW.S.doc.rgl+'\\n# DISK-V2'); MW.emit('doc'); await MW.compileNow(); await MW.saveProject(true);
    }""")
    idle(page)
    status = page.evaluate("""async()=>{try{const r=await MW.api.projectBackups('磁盘测试');return {ok:true,count:(r.backups||[]).length,ids:(r.backups||[]).map(b=>b.id)};}catch(e){return {ok:false,status:Number(e.status)||0,message:String(e.message||e)};}}""")
    open_home_recovery(page)
    assert page.locator('#recSourceTabs [data-rec-source="local"]').count() == 1
    assert page.locator('#recSourceTabs [data-rec-source="disk"]').count() == 1
    show_disk_tab(page)

    if status.get('ok'):
        page.wait_for_selector('#recDiskPanel .disk-backup')
        assert status['count'] >= 1 and status['ids'][0].startswith('backup-'), status
        row = page.locator('#recDiskPanel .disk-backup').first
        text = row.inner_text()
        assert '服务端留存' in text and '打开为副本' in text and '磁盘备份' in text, text
        page.screenshot(path=str(REPORT / 'disk-backups-1280.png'), animations='disabled')
        page.set_viewport_size({'width': 1024, 'height': 680})
        page.wait_for_timeout(120)
        fit = page.evaluate("""()=>{const b=document.querySelector('#modalBox').getBoundingClientRect(),r=document.querySelector('#recDiskPanel .disk-backup').getBoundingClientRect();return {sw:document.documentElement.scrollWidth,iw:innerWidth,l:r.left,r:r.right,bl:b.left,br:b.right};}""")
        assert fit['sw'] <= fit['iw'] + 1 and fit['l'] >= fit['bl'] - 1 and fit['r'] <= fit['br'] + 1, fit
        page.set_viewport_size({'width': 1280, 'height': 720})
        row.locator('[data-disk-action="restore"]').click()
        page.wait_for_function("()=>!document.querySelector('#modalRoot.open') && !document.body.dataset.home && !!MW.S.doc", timeout=20000)
        page.wait_for_function(READY, timeout=20000)
        idle(page)
        opened = page.evaluate("""async()=>{const orig=await MW.api.load('磁盘测试','',true);return {name:MW.S.doc.meta.name,v1:MW.S.doc.rgl.includes('DISK-V1'),v2:MW.S.doc.rgl.includes('DISK-V2'),dirty:MW.S.ui.dirty,origV2:orig.doc.rgl.includes('DISK-V2'),projects:(await MW.api.projects()).projects.map(p=>p.name)};}""")
        assert '磁盘备份' in opened['name'] and opened['name'] != '磁盘测试', opened
        assert opened['v1'] and not opened['v2'] and opened['origV2'] and not opened['dirty'], opened
        assert '磁盘测试' in opened['projects'] and opened['name'] in opened['projects'], opened['projects']
        print('PASS 磁盘备份（真实服务端）：覆盖保存前自动留存 / 首页磁盘备份页 / 只读恢复为副本 / 原工程不变', flush=True)
        return

    # 旧 runtime 没有接口：必须明确提示，而不是静默空白或整窗报错；再用模拟 API 验证前端成功界面。
    assert status['status'] == 404, status
    page.wait_for_selector('#recDiskPanel .rec-empty')
    text = page.locator('#recDiskPanel').inner_text()
    assert '当前运行的内核还没有磁盘备份接口' in text and '本机恢复点不受影响' in text, text
    page.screenshot(path=str(REPORT / 'disk-unsupported-1280.png'), animations='disabled')
    page.locator('#modalBox [data-close]').first.click()
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open')")

    page.evaluate("""async()=>{
      const sample=(await MW.api.sample()).doc;
      const target=JSON.parse(JSON.stringify({...sample,meta:{...sample.meta,name:'模拟恢复目标'},rgl:sample.rgl+'\\n# MOCK-OLD'}));
      await MW.api.save('模拟恢复目标',target,'');
      window.__diskOrig={projects:MW.api.projects,list:MW.api.projectBackups,restore:MW.api.projectRestoreBackup};
      MW.api.projects=async()=>({ok:true,projects:[{name:'磁盘测试',title:'磁盘测试',format:'emprojects'}]});
      MW.api.projectBackups=async()=>({ok:true,name:'磁盘测试',backups:[{id:'backup-mock-1.emprojects',bytes:1234,created:Math.floor(Date.now()/1000)}]});
      MW.api.projectRestoreBackup=async()=>({ok:true,name:'模拟恢复目标',title:'模拟恢复目标',backup:'backup-mock-1.emprojects'});
      document.querySelector('#homeRecovery').click();
    }""")
    page.wait_for_selector('#modalRoot.open #recSourceTabs')
    show_disk_tab(page)
    page.wait_for_selector('#recDiskPanel .disk-backup')
    text = page.locator('#recDiskPanel .disk-backup').first.inner_text()
    assert '服务端留存' in text and '打开为副本' in text, text
    page.screenshot(path=str(REPORT / 'disk-backups-mock-1280.png'), animations='disabled')
    page.locator('#recDiskPanel [data-disk-action="restore"]').click()
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open') && !document.body.dataset.home && !!MW.S.doc", timeout=20000)
    page.wait_for_function(READY, timeout=20000)
    idle(page)
    opened = page.evaluate("()=>({name:MW.S.doc.meta.name,old:MW.S.doc.rgl.includes('MOCK-OLD'),dirty:MW.S.ui.dirty})")
    assert opened['name'] == '模拟恢复目标' and opened['old'] and not opened['dirty'], opened
    print('PASS 磁盘备份（旧内核降级）：无接口时明确提示 + 模拟 API 验证磁盘备份页与打开副本流程', flush=True)


def run():
    REPORT.mkdir(parents=True, exist_ok=True)
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='disk113-projects-', dir=tmp) as projects:
        proc, url = start_server(projects)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True, args=['--autoplay-policy=no-user-gesture-required'])
                context = browser.new_context(viewport={'width': 1280, 'height': 720})
                errors = []
                context.on('page', lambda p: p.on('pageerror', lambda e: errors.append(str(e)[:420])))
                page = init_page(context, url)
                try:
                    test_disk(page, url)
                    idle(page)
                    assert not errors, errors
                except Exception:
                    try: page.screenshot(path=str(REPORT / 'round113-error.png'), animations='disabled')
                    except Exception: pass
                    raise
                finally:
                    browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    run()
