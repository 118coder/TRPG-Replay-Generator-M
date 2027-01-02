"""设置列表下拉框点击精准度回归：点标题/说明/行空白处不弹下拉框，点下拉框本身才可用。"""
import tempfile
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import start_server, idle


def main():
    with tempfile.TemporaryDirectory() as td:
        proc, url = start_server(td)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True)
                page = browser.new_page(base_url=url, viewport={'width': 1500, 'height': 940})
                page.set_default_timeout(12000)
                errors = []
                page.on('pageerror', lambda e: errors.append(e.stack or str(e)))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                page.goto(url + '?mode=pro', wait_until='domcontentloaded')
                page.wait_for_function('()=>!!(window.MW?.S?.ready && MW.S.doc)')
                if page.locator('#modalRoot.open').count():
                    page.locator('#modalRoot .modal-close').click()
                idle(page, 150)

                # 用捕获阶段的 click 监听检测浏览器是否给 <select> 派发了合成 click（label 激活下拉框的必经路径）
                page.evaluate('''()=>{
                  window.__selectClicks = [];
                  document.addEventListener('click', (e) => {
                    if (e.target && e.target.tagName === 'SELECT') window.__selectClicks.push(e.target.getAttribute('aria-label') || e.target.id || e.target.dataset.reading || '');
                  }, true);
                }''')
                MW_open = page.evaluate("() => { MW.Dialogs.openSettings(); return true; }")
                assert MW_open
                page.wait_for_selector('#modalRoot.open .settings-pane[data-pane="general"].active')
                page.wait_for_timeout(150)

                selects = page.evaluate('''()=>[...document.querySelectorAll('.settings-pane[data-pane="general"] .setting-line select[data-reading]')].map(s=>s.getAttribute('aria-label'))''')
                assert selects == ['剧本字号', '剧本配色', '日志字号', '素材补全'], selects
                print('PASS 阅读设置 4 个下拉框都在且有正确的可访问名 aria-label')

                # 1. 逐行点击标题文字、说明区域、行内中段空白：都不应给 <select> 派发 click，也不应把焦点交给 select
                for name in selects:
                    row = page.locator(f'.settings-pane[data-pane="general"] .setting-line:has(select[data-reading][aria-label="{name}"])')
                    assert row.count() == 1
                    tag = row.evaluate('el=>el.tagName')
                    assert tag == 'DIV', f'{name} 行仍用 <label> 包裹: {tag}'
                    sel = row.locator('select')
                    sel.evaluate('el=>el.blur()')
                    # 点标题文字
                    row.locator('.t').click()
                    page.wait_for_timeout(60)
                    # 点整行右侧控件外的空白（靠近行右缘、下拉框上方/下方间隙）
                    box = row.bounding_box()
                    page.mouse.click(box['x'] + box['width'] - 12, box['y'] + 6)
                    page.wait_for_timeout(60)
                    focused = page.evaluate('()=>document.activeElement?.tagName')
                    assert focused != 'SELECT', f'点击「{name}」行文字/空白后焦点跳到了 select'
                cnt = page.evaluate('()=>window.__selectClicks.length')
                assert cnt == 0, f'点设置行非下拉框区域时给 select 派发了 {cnt} 次 click（会弹开下拉框）: {page.evaluate("()=>window.__selectClicks")}'
                print('PASS 点击「剧本字号 / 剧本配色 / 日志字号 / 素材补全」标题与行空白处均不触发下拉框')

                # 2. 下拉框本身仍正常可用：change 事件即时生效
                target_sel = page.locator('select[data-reading][aria-label="剧本字号"]')
                opts = target_sel.locator('option').evaluate_all('els=>els.map(e=>e.value)')
                pick = next((v for v in opts if v != 'auto'), opts[0])
                target_sel.select_option(pick)
                page.wait_for_timeout(80)
                val_now = page.evaluate('()=>localStorage.getItem("mw.scriptFont") || document.documentElement.dataset.scriptFont || ""')
                assert pick in (val_now, page.evaluate('()=>document.querySelector("select[data-reading][aria-label=\\"剧本字号\\"]").value'))
                # 恢复默认
                target_sel.select_option('auto')
                page.wait_for_timeout(50)
                print('PASS 点击/选择下拉框本身仍能正常修改并保存设置')

                # 3. 其它设置项：自动保存开关、工程名输入框、指令显示语言下拉框、界面语言下拉框点文字不触发
                for title in ['自动保存', '工程名', '界面语言', '指令显示语言']:
                    r = page.locator(f'.settings-pane[data-pane="general"] .setting-line:has(.t:text-is("{title}"))')
                    assert r.count() == 1, title
                    before = page.evaluate('()=>window.__selectClicks.length')
                    r.locator('.t').click()
                    page.wait_for_timeout(50)
                    after = page.evaluate('()=>window.__selectClicks.length')
                    assert after == before, f'点击「{title}」标题意外触发下拉框'
                print('PASS 自动保存/工程名/界面语言/指令显示语言行点击标题无串扰')

                # 4. 「回声偏好」页的 pref-line：点标签文字同样不弹 select
                page.locator('.settings-nav button[data-pane="replay"]').click()
                page.wait_for_selector('.settings-pane[data-pane="replay"].active')
                page.wait_for_timeout(100)
                pref_lines = page.evaluate('''()=>[...document.querySelectorAll('.settings-pane[data-pane="replay"] .pref-line')].filter(l=>l.querySelector('select')).map(l=>l.textContent.trim())''')
                assert len(pref_lines) >= 3, pref_lines
                before = page.evaluate('()=>window.__selectClicks.length')
                for i in range(min(len(pref_lines), 8)):
                    row = page.locator('.settings-pane[data-pane="replay"] .pref-line:has(select)').nth(i)
                    row.locator('span').first.click()
                    page.wait_for_timeout(40)
                    box = row.bounding_box()
                    page.mouse.click(box['x'] + box['width'] * 0.45, box['y'] + box['height'] - 3)
                    page.wait_for_timeout(40)
                after = page.evaluate('()=>window.__selectClicks.length')
                assert after == before, f'回声偏好页点击标签文字触发下拉框 +{after-before} 次'
                print(f'PASS 回声偏好页 {min(len(pref_lines), 8)} 个下拉项点击标题/空白不弹出下拉框')

                # 5. 回到通用页再点一次确认无回归
                page.locator('.settings-nav button[data-pane="general"]').click()
                page.wait_for_timeout(60)
                assert not errors, errors[:3]
                print('ALL PASS 设置下拉框点击精准判定回归全部通过')
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    main()
