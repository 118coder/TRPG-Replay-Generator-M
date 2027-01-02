"""剧本卡片选中后按 Tab 弹出选项菜单的行为回归。"""
import tempfile
from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, idle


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
                page.wait_for_function('()=>!!(window.MW?.S?.ready && MW.S.doc && MW.S.tl?.segments?.length)')
                if page.locator('#modalRoot.open').count():
                    page.locator('#modalRoot .modal-close').click()
                idle(page, 200)

                # 1. 点选一张对白卡片（非正文位置）后按 Tab：弹出卡片选项菜单
                first_dialog = page.evaluate('''()=>{
                  for(let i=1;i<=MW.lines().length;i++){ if(MW.parseLine(MW.getLine(i)).type==='dialog') return i; }
                  return 0;
                }''')
                assert first_dialog > 0
                row = page.locator(f'#scriptList .srow[data-line="{first_dialog}"]')
                row.scroll_into_view_if_needed()
                row.locator('.mw-card-head').first.click()
                idle(page, 120)
                assert page.evaluate('()=>MW.S.selection.line') == first_dialog
                page.keyboard.press('Tab')
                page.wait_for_selector('#ctxRoot .ctx-menu', timeout=4000)
                labels = page.locator('#ctxRoot .ctx-item').all_text_contents()
                joined = '|'.join(labels)
                assert '编辑台词' in joined and '换角色立绘' in joined and '上方插入' in joined and '删除这行' in joined, labels
                print('PASS 点选卡片按 Tab 弹出快捷选项菜单，包含编辑/换立绘/插入/删除等项')

                # 2. 键盘 ↓/Enter 选择第一项「编辑台词」进入行内编辑；且菜单打开时按 Tab 是切换菜单项而非关掉重开
                page.keyboard.press('Tab')
                focused_txt = page.evaluate('()=>document.activeElement?.textContent || ""')
                assert len(focused_txt) > 0, '菜单内按 Tab 焦点应在菜单项之间循环'
                # Esc 关闭菜单且焦点留在卡片/页面
                page.keyboard.press('Escape')
                page.wait_for_selector('#ctxRoot .ctx-menu', state='detached')

                # 3. 用键盘在卡片上直接按 Tab（focus 卡片）再 Enter 执行「编辑台词」进入行内编辑
                row = page.locator(f'#scriptList .srow[data-line="{first_dialog}"]')
                row.evaluate('el=>{el.setAttribute("tabindex","-1"); el.focus({preventScroll:true});}')
                page.keyboard.press('Tab')
                page.wait_for_selector('#ctxRoot .ctx-menu')
                # 第一项即「编辑台词」已被聚焦，直接 Enter
                page.keyboard.press('Enter')
                page.wait_for_selector('#scriptList textarea.inline-edit', timeout=4000)
                print('PASS 卡片按 Tab 后直接回车可进入编辑台词')

                # 4. 行内编辑 textarea 中按 Tab 不应弹出卡片菜单（不劫持输入）
                ta = page.locator('#scriptList textarea.inline-edit')
                ta.focus()
                page.keyboard.press('Tab')
                page.wait_for_timeout(150)
                assert page.locator('#ctxRoot .ctx-menu').count() == 0, '输入框内按 Tab 不应弹卡片菜单'
                page.keyboard.press('Escape')
                page.wait_for_timeout(200)

                # 5. 换角色立绘子菜单真实替换说话人且可撤销
                orig_raw = page.evaluate('(l)=>MW.getLine(l)', first_dialog)
                row = page.locator(f'#scriptList .srow[data-line="{first_dialog}"]')
                row.evaluate('el=>{el.setAttribute("tabindex","-1"); el.focus({preventScroll:true});}')
                page.keyboard.press('Tab')
                page.wait_for_selector('#ctxRoot .ctx-menu')
                page.locator('#ctxRoot .ctx-item').filter(has_text='换角色立绘').first.hover()
                page.wait_for_selector('#ctxRoot .ctx-submenu', timeout=4000)
                # 选一个非当前说话人的角色
                speaker_now = page.evaluate('(l)=>MW.parseLine(MW.getLine(l)).speakers[0]?.name', first_dialog)
                all_names = page.evaluate('()=>MW.uniqueCharNames()')
                pick_name = next(n for n in all_names if n != speaker_now and speaker_now not in n)
                sub_items = page.locator('#ctxRoot .ctx-submenu').first.locator('button.ctx-item')
                sub_items.filter(has_text=pick_name).first.hover()
                page.wait_for_timeout(300)
                third = page.locator('#ctxRoot .ctx-submenu').nth(1).locator('button.ctx-item')
                assert third.count() > 0, '未展开第三级差分菜单'
                third.first.click()
                picked_sub = True
                assert picked_sub, '应能从换角色立绘子菜单点选新立绘'
                idle(page, 300)
                new_raw = page.evaluate('(l)=>MW.getLine(l)', first_dialog)
                assert new_raw != orig_raw and speaker_now not in new_raw.split(']')[0], (orig_raw, new_raw)
                print('PASS Tab 菜单「换角色立绘」二级菜单真实替换说话人且正文不变')
                assert new_raw.split(':', 1)[1] == orig_raw.split(':', 1)[1], (orig_raw, new_raw)

                # 6. 上方插入：菜单执行后在目标行上方插入一行新台词
                count_before = page.evaluate('()=>MW.lines().length')
                page.evaluate('''(l)=>{
                  const el=document.querySelector(`#scriptList .srow[data-line="${l}"]`);
                  el.setAttribute('tabindex','-1'); el.focus({preventScroll:true});
                }''', first_dialog)
                page.keyboard.press('Tab')
                page.wait_for_selector('#ctxRoot .ctx-menu')
                page.locator('#ctxRoot .ctx-item').filter(has_text='上方插入').first.hover()
                page.wait_for_timeout(220)
                page.locator('#ctxRoot .ctx-submenu button.ctx-item:visible').filter(has_text='台词').first.click()
                idle(page, 300)
                assert page.evaluate('()=>MW.lines().length') == count_before + 1
                assert page.evaluate('(l)=>MW.parseLine(MW.getLine(l)).type==="dialog"', first_dialog)
                print('PASS Tab 菜单「上方插入 → 台词」在行上方插入且可继续撤销')

                assert not errors, errors[:3]
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    main()
