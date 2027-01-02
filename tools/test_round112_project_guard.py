# -*- coding: utf-8 -*-
"""第 112 轮回归：删除/覆盖本地工程前自动留恢复点、失败提醒可取消、多集逐集留存。"""
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright

from test_round62_stage_station_ae_entry import ROOT, start_server, idle

REPORT = ROOT / 'qa-report' / 'round112'
READY = "()=>!!(window.MW?.S?.ready && MW.S.doc && !MW.S.ui.compileBusy)"


def init_page(context, url):
    page = context.new_page()
    page.set_default_timeout(15000)
    page.add_init_script("localStorage.setItem('mw.autosave','off');localStorage.setItem('mw.tourDone','1')")
    page.goto(url + '?mode=normal&noReloc=1', wait_until='domcontentloaded')
    page.wait_for_function(READY, timeout=20000)
    idle(page)
    return page


def native_message(page):
    page.wait_for_selector('#nativeDialogRoot .nd-box')
    return page.locator('#nativeDialogRoot .nd-msg').inner_text()


def wait_native(page, expect=None):
    page.wait_for_selector('#nativeDialogRoot .nd-box')
    if expect:
        page.wait_for_function("t=>(document.querySelector('#nativeDialogRoot .nd-msg')?.innerText||'').includes(t)", arg=expect, timeout=8000)
    return page.locator('#nativeDialogRoot .nd-msg').inner_text()


def accept_native(page, expect=None, *, overwrite=False):
    msg = wait_native(page, expect)
    button = '[data-r=overwrite]' if overwrite else '.btn.primary'
    page.locator('#nativeDialogRoot .nd-box ' + button).click()
    page.wait_for_timeout(100)
    return msg


def cancel_native(page, expect=None):
    msg = wait_native(page, expect)
    page.locator('#nativeDialogRoot .nd-box [data-r="0"]').click()
    page.wait_for_timeout(100)
    return msg


def wait_toast(page, text, kind='ok'):
    sel = '#toastRoot .toast:not(.err):not(.warn)' if kind == 'ok' else f'#toastRoot .toast.{kind}'
    page.wait_for_function("([sel,text])=>Array.from(document.querySelectorAll(sel)).some(n=>n.innerText.includes(text))", arg=[sel, text], timeout=9000)


def full_rows(page, pred='true'):
    return page.evaluate("""async (pred) => {
      const slim = await MW.Recovery.list(null);
      const rows = await Promise.all(slim.map(r => MW.Recovery.get(r.id)));
      const fn = new Function('r', 'return (' + pred + ')(r)');
      return rows.filter(fn).map(r => ({id:r.id,key:r.key,title:r.title,episode:r.episode||'',kind:r.kind,originalKind:r.originalKind||'',rgl:r.doc.rgl}));
    }""", pred)


def test_guard(page, url):
    # 1. 两个独立本地工程：A 旧版有 GUARD-A-OLD；C 带 GUARD-C-NEW。
    page.evaluate("""async()=>{
      await MW.Recovery.clearAll();
      async function make(name, marker){
        await MW.replaceProject(()=>MW.api.sample());
        MW.S.doc.meta.name=name; MW.mark('建立测试工程');
        MW.applyScript(MW.S.doc.rgl+'\\n# '+marker); MW.emit('doc'); await MW.compileNow(); await MW.saveProject(true);
      }
      await make('守卫测试A','GUARD-A-OLD');
      await make('守卫测试C','GUARD-C-NEW');
      await MW.replaceProject(()=>MW.api.sample());
      MW.S.doc.meta.name='守卫测试D'; MW.mark('当前待覆盖稿'); MW.applyScript(MW.S.doc.rgl+'\\n# GUARD-D-CURRENT');
      MW.emit('doc'); await MW.compileNow();
    }""")
    idle(page)

    # 2. 把当前 D 稿以 A 的名字保存：覆盖已有 A 前必须先留 GUARD-A-OLD。
    page.evaluate("()=>MW.Dialogs.openProject()")
    page.wait_for_selector('#modalRoot.open #projName')
    page.locator('#projName').fill('守卫测试A')
    page.locator('#projSave').click()
    msg = accept_native(page, overwrite=True)
    assert '覆盖前会把旧版本先留成一个恢复点' in msg, msg
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open') && !MW.S.ui.saving", timeout=20000)
    idle(page)
    wait_toast(page, '旧版本已留作恢复点', 'ok')
    overwritten = page.evaluate("""async()=>{const disk=await MW.api.load('守卫测试A','',true);
      const rows=await MW.Recovery.list(null); const full=await Promise.all(rows.filter(r=>r.kind==='before-overwrite').map(r=>MW.Recovery.get(r.id)));
      return {diskMarker:disk.doc.rgl.includes('GUARD-D-CURRENT'),current:MW.S.doc.meta.name,currentMarker:MW.S.doc.rgl.includes('GUARD-D-CURRENT'),
        guards:full.map(r=>({title:r.title,key:r.key,old:r.doc.rgl.includes('GUARD-A-OLD'),ep:r.episode||''}))};}""")
    assert overwritten['diskMarker'] and overwritten['current'] == '守卫测试A' and overwritten['currentMarker'], overwritten
    assert len(overwritten['guards']) == 1 and overwritten['guards'][0]['title'] == '守卫测试A' and overwritten['guards'][0]['old'], overwritten
    assert overwritten['guards'][0]['key'].startswith('guarded:'), overwritten
    page.screenshot(path=str(REPORT / 'overwrite-guard-1280.png'), animations='disabled')

    # 3. 覆盖前恢复点失败：第二次提醒要说明原因，取消后目标 B 和目标外当前稿都不变。
    page.evaluate("""async()=>{
      await MW.replaceProject(()=>MW.api.sample());
      MW.S.doc.meta.name='守卫测试B'; MW.mark('建立B'); MW.applyScript(MW.S.doc.rgl+'\\n# GUARD-B-STAY'); MW.emit('doc'); await MW.compileNow(); await MW.saveProject(true);
      await MW.replaceProject(()=>MW.api.sample());
      MW.S.doc.meta.name='守卫测试D2'; MW.mark('待覆盖D2'); MW.applyScript(MW.S.doc.rgl+'\\n# GUARD-D2'); MW.emit('doc'); await MW.compileNow();
      window.__origBackup=MW.Recovery.backupStoredProject;
      MW.Recovery.backupStoredProject=async()=>({ok:false,count:0,failed:[{episode:'',error:'模拟恢复点失败'}],docs:[]});
    }""")
    idle(page)
    page.evaluate("()=>MW.Dialogs.openProject()")
    page.wait_for_selector('#modalRoot.open #projName')
    page.locator('#projName').fill('守卫测试B')
    page.locator('#projSave').click()
    accept_native(page, overwrite=True)
    msg = cancel_native(page, '覆盖前的恢复点没有完全保存成功')
    assert '覆盖前的恢复点没有完全保存成功' in msg and '模拟恢复点失败' in msg and '仍要继续覆盖吗' in msg, msg
    page.wait_for_function("()=>!document.querySelector('#nativeDialogRoot .nd-box')")
    kept = page.evaluate("async()=>{const b=await MW.api.load('守卫测试B','',true);return {b:b.doc.rgl.includes('GUARD-B-STAY'),current:MW.S.doc.meta.name,d2:MW.S.doc.rgl.includes('GUARD-D2'),modal:!!document.querySelector('#modalRoot.open')};}")
    assert kept['b'] and kept['current'] == '守卫测试D2' and kept['d2'] and kept['modal'], kept
    page.evaluate("()=>{MW.Recovery.backupStoredProject=window.__origBackup;}")
    page.locator('#modalBox [data-close]').first.click()
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open')")

    # 4. 删除 A：界面的删除按钮先留「删除前留存」，再真正删文件；旧内容仍能找回。
    page.evaluate("()=>MW.Dialogs.openProject()")
    page.wait_for_selector('#modalRoot.open .project-row[data-name="守卫测试A"]')
    page.locator('#modalRoot.open .project-row[data-name="守卫测试A"] [data-del]').click()
    msg = accept_native(page)
    assert '删除前会先在本机恢复点留一份旧工程' in msg and '可从首页「恢复点」找回' in msg, msg
    page.wait_for_function("()=>!!document.querySelector('#modalRoot.open .project-list') && !Array.from(document.querySelectorAll('#modalRoot.open .project-row')).some(n=>n.dataset.name==='守卫测试A')", timeout=20000)
    wait_toast(page, '已删除；旧工程已留作恢复点', 'ok')
    assert '守卫测试A' not in page.evaluate("async()=>(await MW.api.projects()).projects.map(p=>p.name)")
    guards = full_rows(page, "r=>r.title==='守卫测试A' && r.kind==='before-delete'")
    assert len(guards) == 1 and guards[0]['rgl'].find('GUARD-D-CURRENT') >= 0, guards
    page.locator('#modalBox [data-close]').first.click()
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open')")

    # 5. 删除前恢复点失败：取消后 B 不能被删。
    page.evaluate("()=>{window.__origBackup=MW.Recovery.backupStoredProject; MW.Recovery.backupStoredProject=async()=>({ok:false,count:0,failed:[{episode:'',error:'模拟恢复点失败'}],docs:[]}); MW.Dialogs.openProject();}")
    page.wait_for_selector('#modalRoot.open .project-row[data-name="守卫测试B"]')
    page.locator('#modalRoot.open .project-row[data-name="守卫测试B"] [data-del]').click()
    accept_native(page)
    msg = cancel_native(page, '删除前的恢复点没有完全保存成功')
    assert '删除前的恢复点没有完全保存成功' in msg and '模拟恢复点失败' in msg and '仍要继续删除吗' in msg, msg
    assert '守卫测试B' in page.evaluate("async()=>(await MW.api.projects()).projects.map(p=>p.name)")
    page.evaluate("()=>{MW.Recovery.backupStoredProject=window.__origBackup;}")
    page.locator('#modalBox [data-close]').first.click()
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open')")

    # 6. 多集工程：删除前要逐集读取并各留一份；不把第一集内容冒充第二集。
    bundle = page.evaluate("""async()=>{
      const sample=(await MW.api.sample()).doc;
      const mk=(name,marker)=>JSON.parse(JSON.stringify({...sample,meta:{...sample.meta,name},rgl:sample.rgl+'\\n# '+marker}));
      await MW.api.save('守卫合集',mk('守卫合集','GUARD-EP1'),'',{action:'addEpisode',newEpisode:'第二集',episode:'第一集',episodes:['第一集']});
      await MW.api.save('守卫合集',mk('守卫合集','GUARD-EP2'),'',{episode:'第二集',episodes:['第一集','第二集']});
      const r=await MW.Recovery.backupStoredProject('守卫合集','before-delete');
      await MW.api.deleteProject('守卫合集');
      const slim=await MW.Recovery.list(null); const full=await Promise.all(slim.filter(x=>x.title==='守卫合集').map(x=>MW.Recovery.get(x.id)));
      return {ok:r.ok,count:r.count,failed:r.failed,rows:full.map(x=>({ep:x.episode||'',kind:x.kind,m1:x.doc.rgl.includes('GUARD-EP1'),m2:x.doc.rgl.includes('GUARD-EP2')}))};
    }""")
    assert bundle['ok'] and bundle['count'] == 2 and not bundle['failed'], bundle
    assert {(x['ep'], x['m1'], x['m2']) for x in bundle['rows']} == {('第一集', True, False), ('第二集', False, True)}, bundle

    # 7. 首页恢复点把覆盖前旧稿作为副本找回，原 A 的当前文件不受影响。
    page.evaluate("async()=>{await MW.replaceProject(()=>MW.api.load('守卫测试B','',true)); await MW.Home.close();}")
    page.wait_for_function("()=>document.body.dataset.home==='1'")
    page.locator('#homeRecovery').click()
    page.wait_for_selector('#recAllPanel .rec-row')
    row = page.locator('#recAllPanel .rec-row').filter(has_text='守卫测试A').filter(has_text='覆盖前留存').first
    row.scroll_into_view_if_needed()
    page.screenshot(path=str(REPORT / 'guard-recovery-1280.png'), animations='disabled')
    assert row.count() == 1
    assert '作为副本打开' in row.inner_text()
    row.locator('[data-rec-action="restore"]').click()
    msg = accept_native(page)
    assert '作为一个新副本打开' in msg and '不会覆盖原工程' in msg, msg
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open') && !document.body.dataset.home && !!MW.S.doc", timeout=20000)
    page.wait_for_function(READY, timeout=20000)
    idle(page)
    recovered = page.evaluate("()=>({name:MW.S.doc.meta.name,old:MW.S.doc.rgl.includes('GUARD-A-OLD'),new:MW.S.doc.rgl.includes('GUARD-C-NEW'),dirty:MW.S.ui.dirty})")
    assert '恢复' in recovered['name'] and recovered['old'] and not recovered['new'] and recovered['dirty'], recovered
    print('PASS 工程守护：覆盖前留存 / 覆盖失败取消 / 删除前留存 / 删除失败取消 / 多集逐集留存 / 首页副本找回', flush=True)


def run():
    REPORT.mkdir(parents=True, exist_ok=True)
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='guard112-projects-', dir=tmp) as projects:
        proc, url = start_server(projects)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True, args=['--autoplay-policy=no-user-gesture-required'])
                context = browser.new_context(viewport={'width': 1280, 'height': 720})
                errors = []
                context.on('page', lambda p: p.on('pageerror', lambda e: errors.append(str(e)[:420])))
                page = init_page(context, url)
                try:
                    test_guard(page, url)
                    idle(page)
                    assert not errors, errors
                except Exception:
                    try: page.screenshot(path=str(REPORT / 'round112-error.png'), animations='disabled')
                    except Exception: pass
                    raise
                finally:
                    browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    run()
