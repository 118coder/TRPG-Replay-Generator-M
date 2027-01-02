# -*- coding: utf-8 -*-
"""第 109 轮回归：跨重启本机恢复点、恢复前保护、损坏快照隔离、副本打开与自由编排打包。

全程使用隔离 projects 目录和一次性浏览器存储；不写用户工程，不改 exe / Rust / WASM。
"""
import json
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright

from test_round62_stage_station_ae_entry import ROOT, start_server, idle

REPORT = ROOT / 'qa-report' / 'round109'
READY = "()=>!!(window.MW?.S?.ready && MW.S.doc && !MW.S.ui.compileBusy)"


def confirm(page):
    page.wait_for_selector('#nativeDialogRoot .nd-box')
    msg = page.locator('#nativeDialogRoot .nd-msg').inner_text()
    page.locator('#nativeDialogRoot .nd-box .btn.primary').click()
    page.wait_for_selector('#nativeDialogRoot .nd-box', state='detached')
    return msg


def open_history_recovery(page):
    page.locator('#historyBtn').click()
    page.wait_for_selector('#modalRoot.open')
    page.locator('[data-hist-tab="recovery"]').click()
    page.wait_for_selector('#histRecovery .rec-row, #histRecovery .rec-empty')


def close_modal(page):
    if page.locator('#modalRoot.open').count():
        page.locator('#modalBox [data-close]').first.click()
        page.wait_for_function("()=>!document.querySelector('#modalRoot.open')")


def test_recovery(page, url):
    page.goto(url + '?mode=normal&noReloc=1', wait_until='domcontentloaded')
    page.wait_for_function(READY, timeout=20000)
    idle(page)

    # 从干净隔离库开始，连续做两个真实保存版本。
    saved = page.evaluate("""async () => {
      await MW.Recovery.clearAll();
      const title = MW.S.doc.meta.name;
      MW.mark('第一版');
      MW.applyScript(MW.S.doc.rgl + '\\n# R109-A');
      MW.emit('doc'); await MW.compileNow(); await MW.saveProject(false);
      MW.mark('第二版');
      MW.applyScript(MW.S.doc.rgl + '\\n# R109-B');
      MW.emit('doc'); await MW.compileNow(); await MW.saveProject(false);
      const slim = await MW.Recovery.list(MW.Recovery.currentKey());
      const rows = await Promise.all(slim.map(r => MW.Recovery.get(r.id)));
      return {title, key: MW.Recovery.currentKey(), slimHasDoc:slim.some(r => 'doc' in r), rows: rows.map(r => ({
        id:r.id, kind:r.kind, size:r.size, lines:r.lines,
        a:r.doc.rgl.includes('R109-A'), b:r.doc.rgl.includes('R109-B')
      }))};
    }""")
    assert len(saved['rows']) == 2 and saved['slimHasDoc'] is False, saved
    assert saved['rows'][0]['a'] and saved['rows'][0]['b'], saved['rows']
    assert saved['rows'][1]['a'] and not saved['rows'][1]['b'], saved['rows']
    v1_id = saved['rows'][1]['id']
    name = saved['title']

    # 模拟本机恢复库损坏一条记录：列表必须跳过并清理，不能整窗报错。
    page.evaluate("""async () => {
      await new Promise((resolve, reject) => {
        const req = indexedDB.open('mw-recovery', 1);
        req.onerror = () => reject(req.error);
        req.onsuccess = () => {
          const db = req.result, tx = db.transaction('snapshots', 'readwrite');
          tx.objectStore('snapshots').put({id:'r109-broken', key:MW.Recovery.currentKey(), at:Date.now(), doc:{}});
          tx.oncomplete = () => { db.close(); resolve(); };
          tx.onerror = () => reject(tx.error);
        };
      });
    }""")

    REPORT.mkdir(parents=True, exist_ok=True)
    page.set_viewport_size({'width': 1280, 'height': 720})
    open_history_recovery(page)
    assert page.locator('#histRecovery .rec-row').count() == 2
    assert page.locator('[data-hist-tab="recovery"]').inner_text().startswith('自动恢复点')
    page.wait_for_timeout(120)
    assert page.evaluate("""async () => await new Promise((resolve, reject) => {
      const req = indexedDB.open('mw-recovery', 1);
      req.onerror = () => reject(req.error);
      req.onsuccess = () => { const db=req.result, tx=db.transaction('snapshots','readonly');
        const rq=tx.objectStore('snapshots').get('r109-broken'); rq.onsuccess=()=>{db.close();resolve(!!rq.result)};
        rq.onerror=()=>reject(rq.error); };
    })""") is False, '损坏恢复点应被跳过并清理'
    page.screenshot(path=str(REPORT / 'history-recovery-1280.png'), animations='disabled')

    page.set_viewport_size({'width': 1024, 'height': 680})
    page.wait_for_timeout(120)
    fit = page.evaluate("""() => { const b=document.querySelector('#modalBox').getBoundingClientRect();
      return {sw:document.documentElement.scrollWidth, iw:innerWidth, left:b.left, right:b.right, vw:innerWidth}; }""")
    assert fit['sw'] <= fit['iw'] + 1 and fit['left'] >= -1 and fit['right'] <= fit['vw'] + 1, fit
    page.screenshot(path=str(REPORT / 'history-recovery-1024.png'), animations='disabled')
    page.set_viewport_size({'width': 1280, 'height': 720})

    # 通过真实界面恢复旧版本：先确认，再等弹窗关闭与重编译。
    row = page.locator(f'#histRecovery .rec-row[data-rec-id="{v1_id}"]')
    assert row.count() == 1, v1_id
    assert '恢复到这个版本' in row.locator('[data-rec-action="restore"]').inner_text()
    row.locator('[data-rec-action="restore"]').click()
    msg = confirm(page)
    assert '当前版本会先自动留成' in msg and '不会写入磁盘' in msg, msg
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open')", timeout=20000)
    page.wait_for_function(READY, timeout=20000)
    idle(page)

    after = page.evaluate("""async () => {
      const disk = await MW.api.load(MW.S.doc.meta.name);
      const slim = await MW.Recovery.list(MW.Recovery.currentKey());
      const rows = await Promise.all(slim.map(r => MW.Recovery.get(r.id)));
      return {
        a:MW.S.doc.rgl.includes('R109-A'), b:MW.S.doc.rgl.includes('R109-B'), dirty:MW.S.ui.dirty,
        diskB:disk.doc.rgl.includes('R109-B'), diskA:disk.doc.rgl.includes('R109-A'),
        kinds:rows.map(r=>r.kind), protect:rows.some(r=>r.kind==='before-restore' && r.doc.rgl.includes('R109-B'))
      };
    }""")
    assert after['a'] and not after['b'] and after['dirty'], after
    assert after['diskA'] and after['diskB'], ('恢复后尚未保存，磁盘应仍是恢复前版本', after)
    assert after['protect'], ('恢复前当前稿必须自动留存', after)

    # 恢复后确认保存，磁盘才切换；随后再做一个未保存草稿并测试界面删除。
    page.evaluate("async()=>{await MW.saveProject(false);}")
    disk_now = page.evaluate("async()=>{const d=await MW.api.load(MW.S.doc.meta.name);return {a:d.doc.rgl.includes('R109-A'),b:d.doc.rgl.includes('R109-B')}}")
    assert disk_now['a'] and not disk_now['b'], disk_now
    page.evaluate("""async()=>{
      MW.mark('草稿'); MW.applyScript(MW.S.doc.rgl + '\\n# R109-DRAFT');
      MW.emit('doc'); await MW.compileNow(); MW.Recovery.scheduleDraft(1500);
    }""")
    page.wait_for_timeout(2600)
    draft = page.evaluate("""async()=>{const slim=await MW.Recovery.list(MW.Recovery.currentKey());
      const rows=await Promise.all(slim.map(r=>MW.Recovery.get(r.id)));
      const disk=await MW.api.load(MW.S.doc.meta.name);
      return {rows:rows.map(r=>({id:r.id,kind:r.kind,draft:r.doc.rgl.includes('R109-DRAFT')})),diskDraft:disk.doc.rgl.includes('R109-DRAFT')};}""")
    assert any(r['kind'] == 'draft' and r['draft'] for r in draft['rows']), draft
    assert draft['diskDraft'] is False, '定时草稿只进本机恢复点，不自动写盘'

    open_history_recovery(page)
    before_del = page.locator('#histRecovery .rec-row').count()
    draft_id = next(r['id'] for r in draft['rows'] if r['kind'] == 'draft')
    drow = page.locator(f'#histRecovery .rec-row[data-rec-id="{draft_id}"]')
    drow.locator('[data-rec-action="delete"]').click()
    msg = confirm(page)
    assert '删除这个恢复点' in msg or '工程本身不会被删除' in msg
    page.wait_for_function("()=>!document.querySelector('#histRecovery .rec-row .rec-kind')?.textContent.includes('定时草稿')")
    assert page.locator('#histRecovery .rec-row').count() == before_del - 1
    close_modal(page)

    # 真刷新浏览器：还原磁盘已保存版本；恢复点应该跨重启保留。
    page.reload(wait_until='domcontentloaded')
    page.wait_for_function(READY, timeout=20000)
    reloaded = page.evaluate("""async()=>({a:MW.S.doc.rgl.includes('R109-A'),b:MW.S.doc.rgl.includes('R109-B'),
      rows:(await MW.Recovery.list(MW.Recovery.currentKey())).length})""")
    assert reloaded['a'] and not reloaded['b'] and reloaded['rows'] >= 2, reloaded

    # 首页恢复入口：跨工程只能生成带时间的新副本，不覆盖原工程。
    page.evaluate("async()=>{await MW.Home.close();}")
    page.wait_for_function("()=>document.body.dataset.home==='1'")
    assert page.locator('#homeRecovery').is_visible()
    page.locator('#homeRecovery').click()
    page.wait_for_selector('#recAllPanel .rec-row')
    assert page.locator('#recAllPanel .rec-group').count() >= 1
    page.screenshot(path=str(REPORT / 'home-recovery-1280.png'), animations='disabled')
    page.locator('#recAllPanel .rec-row').first.locator('[data-rec-action="restore"]').click()
    msg = confirm(page)
    assert '作为一个新副本打开' in msg and '不会覆盖原工程' in msg, msg
    page.wait_for_function("()=>!document.querySelector('#modalRoot.open') && !document.body.dataset.home && !!MW.S.doc", timeout=20000)
    page.wait_for_function(READY, timeout=20000)
    idle(page)
    copy = page.evaluate("""async()=>{const d=await MW.api.load(%s); return {name:MW.S.doc.meta.name,source:MW.S.source,bundle:MW.S.localBundle,dirty:MW.S.ui.dirty,origA:d.doc.rgl.includes('R109-A'),origB:d.doc.rgl.includes('R109-B')};}""" % json.dumps(name, ensure_ascii=False))
    assert '恢复' in copy['name'] and copy['name'] != name, copy
    assert copy['source'] is None and copy['bundle'] is None and copy['dirty'], copy
    assert copy['origA'] and not copy['origB'], ('副本打开不能覆盖原工程', copy)

    # 关键回归：自由编排时间轴独立于 rgl；恢复点必须把两边一起留住。
    page.evaluate("async()=>{await MW.replaceProject(()=>MW.api.sample()); await MW.Recovery.clearAll();}")
    page.wait_for_function(READY, timeout=20000)
    page.evaluate("""async()=>{
      await MW.EditWorkspace.switchTo('timeline');
      MW.mark('时间轴版本'); MW.applyScript(MW.S.doc.rgl + '\\n# R109-TIMELINE');
      MW.emit('doc'); await MW.compileNow(); await MW.saveProject(false);
      await MW.EditWorkspace.switchTo('script');
    }""")
    page.wait_for_function(READY, timeout=20000)
    tl_before = page.evaluate("""async()=>{const slim=await MW.Recovery.list(MW.Recovery.currentKey());
      const rows=await Promise.all(slim.map(r=>MW.Recovery.get(r.id)));
      return {n:rows.length,packed:(rows[0]?.doc?.meta?.describe||'').includes('mw-edit-workspace-v1'),
        tl:MW.EditWorkspace.state().sources.timeline.rgl.includes('R109-TIMELINE'),
        outer:MW.S.doc.rgl.includes('R109-TIMELINE')};}""")
    assert tl_before['n'] == 1 and tl_before['packed'] and tl_before['tl'] and not tl_before['outer'], tl_before
    page.evaluate("async()=>{const rows=await MW.Recovery.list(MW.Recovery.currentKey()); await MW.Recovery.restore(rows[0],{copy:false});}")
    page.wait_for_function(READY, timeout=20000)
    tl_after = page.evaluate("""()=>({active:MW.EditWorkspace.active,
      outer:MW.S.doc.rgl.includes('R109-TIMELINE'),
      tl:MW.EditWorkspace.state().sources.timeline.rgl.includes('R109-TIMELINE'),
      script:MW.EditWorkspace.state().sources.script.rgl.includes('R109-TIMELINE')})""")
    assert tl_after['active'] == 'timeline' and tl_after['outer'] and tl_after['tl'] and not tl_after['script'], tl_after

    cleared = page.evaluate("async()=>{const r=await MW.Recovery.clearAll();const rows=await MW.Recovery.list(null);return {removed:r.removed,left:rows.length};}")
    assert cleared['left'] == 0 and cleared['removed'] >= 1, cleared

    # 首页恢复弹窗里的“清空全部”同样走真实确认框，清空后显示空状态并禁用按钮。
    page.evaluate("""async()=>{
      await MW.Recovery.captureCurrent({kind:'manual',force:true});
      await MW.replaceProject(()=>MW.api.sample());
      await MW.Home.close();
    }""")
    page.wait_for_function("()=>document.body.dataset.home==='1'")
    page.locator('#homeRecovery').click()
    page.wait_for_selector('#recAllPanel .rec-row')
    assert page.locator('#recClearAll').is_enabled()
    page.locator('#recClearAll').click()
    msg = confirm(page)
    assert '清空' in msg
    page.wait_for_selector('#recAllPanel .rec-empty')
    assert page.locator('#recAllPanel .rec-row').count() == 0 and page.locator('#recClearAll').is_disabled()
    close_modal(page)
    print('PASS 恢复点：保存前留存 / 跨重启 / 损坏隔离 / 恢复前保护 / 副本不覆盖 / 独立编排打包 / 清理', flush=True)


def test_error_boundary(context, url):
    """启动数据出错时不能误报成断网；要有诊断、恢复入口，未处理异常要有可恢复提示。"""
    p1 = context.new_page()
    p1.add_init_script("""localStorage.setItem('mw.tourDone','1'); {
      const orig = window.fetch.bind(window);
      window.fetch = (input, init) => {
        const u = typeof input === 'string' ? input : (input && input.url) || '';
        if (u.includes('/api/bootstrap')) return Promise.resolve(new Response(
          JSON.stringify({ok:false, error:{message:'模拟启动数据异常'}}),
          {status:400, headers:{'Content-Type':'application/json'}}));
        return orig(input, init);
      };
    }""")
    p1.goto(url + '?mode=normal&noReloc=1', wait_until='domcontentloaded')
    p1.wait_for_selector('.error-banner', timeout=12000)
    text = p1.locator('.error-banner').inner_text()
    assert '启动时遇到问题' in text and '导出诊断日志' in text and '打开恢复点' in text, text
    assert '先启动：' not in text, ('HTTP 400 不能误报成内核断网', text)
    p1.locator('[data-fatal-recovery]').click()
    p1.wait_for_selector('#modalRoot.open #recAllPanel')
    p1.locator('#modalBox [data-close]').first.click()
    p1.wait_for_function("()=>!document.querySelector('#modalRoot.open')")
    p1.close()

    p2 = context.new_page()
    p2.add_init_script("localStorage.setItem('mw.autosave','off');localStorage.setItem('mw.tourDone','1')")
    p2.goto(url + '?mode=normal&noReloc=1', wait_until='domcontentloaded')
    p2.wait_for_function(READY, timeout=20000)
    p2.evaluate("()=>setTimeout(()=>Promise.reject(new Error('R109 未处理异常测试')),0)")
    p2.wait_for_function("()=>Array.from(document.querySelectorAll('#toastRoot .toast.err')).some(n=>n.innerText.includes('操作遇到问题') && n.innerText.includes('运行日志'))", timeout=6000)
    p2.close()
    print('PASS 错误边界：启动数据异常不误报断网 + 恢复/日志入口 + 未处理异常用户可见', flush=True)


def run():
    REPORT.mkdir(parents=True, exist_ok=True)
    tmp = ROOT / '.build-tmp'
    tmp.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='recovery109-', dir=tmp) as projects:
        proc, url = start_server(projects)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True, args=['--autoplay-policy=no-user-gesture-required'])
                context = browser.new_context(viewport={'width': 1280, 'height': 720})
                page = context.new_page()
                page.set_default_timeout(15000)
                errors = []
                page.on('pageerror', lambda err: errors.append(str(err)[:420]))
                page.add_init_script("localStorage.setItem('mw.autosave','off');localStorage.setItem('mw.tourDone','1')")
                try:
                    test_recovery(page, url)
                    idle(page)
                    assert not errors, errors
                    test_error_boundary(context, url)
                except Exception:
                    page.screenshot(path=str(REPORT / 'round109-error.png'), animations='disabled')
                    print('ERRORS', errors, 'STATE', page.evaluate("()=>({home:document.body.dataset.home||'',modal:!!document.querySelector('#modalRoot.open'),text:document.body.innerText.slice(-700)})"), flush=True)
                    raise
                finally:
                    browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    run()
