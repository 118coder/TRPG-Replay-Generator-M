"""AVG 卡片按 Tab 快捷选项菜单 + 左栏「?」使用手册覆盖层（不中断当前工作）回归。

A. AVG 卡片视图与专业模式同一套 Tab 快捷菜单：编辑台词 / 换角色立绘 / 上方插入 / 删除等；
   输入态不劫持 Tab；没有选中卡片时仍退回原来的插入菜单；右键菜单不受影响。
B. 左侧栏「?」帮助按钮：在工作区任意模式随时打开离线手册，背后界面不卸载、不丢状态；
   阅读期间工作区快捷键不穿透；点「返回摸工坊」/ Esc 回到刚才的界面、模式、选中行与滚动位置；
   首页「引导与文档」入口与返回行为保持不变。
"""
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

                # ---------------- A. AVG 卡片按 Tab 快捷选项菜单 ----------------
                page.goto(url + '?mode=avg', wait_until='domcontentloaded')
                page.wait_for_function('()=>!!(window.MW?.S?.ready && MW.S.doc && MW.S.tl?.segments?.length && MW.S.mode==="avg")')
                idle(page, 400)
                dlg = page.evaluate('''()=>{
                  for(let i=1;i<=MW.lines().length;i++){ if(MW.parseLine(MW.getLine(i)).type==='dialog') return i; }
                  return 0;
                }''')
                assert dlg > 0
                card = page.locator(f'#avgBlocks .avg-blk[data-line="{dlg}"]')
                card.scroll_into_view_if_needed()
                card.locator('.mw-card-head').first.click()
                idle(page, 250)
                st = page.evaluate('(l)=>{const el=document.querySelector(`#avgBlocks .avg-blk[data-line="${l}"]`);const sel=document.querySelector("#avgBlocks .avg-blk.selected");return {line:MW.S.selection.line, sel:sel&&sel.dataset.line, badge:el?getComputedStyle(el.querySelector(".mw-card-title"),"::after").content:""};}', dlg)
                assert st['line'] == dlg and str(st['sel']) == str(dlg), st
                assert 'Tab' in st['badge'], st
                page.keyboard.press('Tab')
                page.wait_for_selector('#ctxRoot .ctx-menu', timeout=4000)
                labels = [t.strip() for t in page.locator('#ctxRoot .ctx-item').all_text_contents()]
                joined = '|'.join(labels)
                assert all(x in joined for x in ('编辑台词', '换角色立绘', '录音与人声剪辑', '上方插入', '下方插入新台词', '删除这行')), labels
                print('PASS AVG 点选卡片按 Tab 弹出与专业模式一致的快捷选项菜单', flush=True)

                # 菜单内 Tab 切换 / Esc 关闭后卡片仍选中
                page.keyboard.press('Tab')
                focused_txt = page.evaluate('()=>document.activeElement?.textContent || ""')
                assert len(focused_txt) > 0
                page.keyboard.press('Escape')
                page.wait_for_selector('#ctxRoot .ctx-menu', state='detached')
                assert page.evaluate('(l)=>MW.AVG.state.selected.length===1', dlg)

                # Enter 直接进入「编辑台词」；行内编辑 textarea 中按 Tab 不弹菜单
                card = page.locator(f'#avgBlocks .avg-blk[data-line="{dlg}"]')
                card.locator('.mw-card-head').first.click()
                idle(page, 200)
                page.keyboard.press('Tab')
                page.wait_for_selector('#ctxRoot .ctx-menu')
                page.keyboard.press('Enter')
                page.wait_for_selector('#avgBlocks textarea.inline-edit', timeout=4000)
                ta = page.locator('#avgBlocks textarea.inline-edit')
                ta.focus()
                page.keyboard.press('Tab')
                page.wait_for_timeout(180)
                assert page.locator('#ctxRoot .ctx-menu').count() == 0, '输入框内按 Tab 不应弹卡片菜单'
                page.keyboard.press('Escape')
                page.wait_for_timeout(250)
                print('PASS AVG 卡片按 Tab 后回车可编辑台词；行内输入框按 Tab 不劫持', flush=True)

                # 换角色立绘子菜单真实替换说话人且正文不变
                orig_raw = page.evaluate('(l)=>MW.getLine(l)', dlg)
                card = page.locator(f'#avgBlocks .avg-blk[data-line="{dlg}"]')
                card.scroll_into_view_if_needed()
                card.locator('.mw-card-head').first.click()
                idle(page, 200)
                page.keyboard.press('Tab')
                page.wait_for_selector('#ctxRoot .ctx-menu')
                page.locator('#ctxRoot .ctx-item').filter(has_text='换角色立绘').first.hover()
                page.wait_for_selector('#ctxRoot .ctx-submenu', timeout=4000)
                speaker_now = page.evaluate('(l)=>MW.parseLine(MW.getLine(l)).speakers[0]?.name', dlg)
                all_names = page.evaluate('()=>MW.uniqueCharNames()')
                pick_name = next(n for n in all_names if n != speaker_now and speaker_now not in n)
                sub_items = page.locator('#ctxRoot .ctx-submenu').first.locator('button.ctx-item')
                sub_items.filter(has_text=pick_name).first.hover()
                page.wait_for_timeout(300)
                third = page.locator('#ctxRoot .ctx-submenu').nth(1).locator('button.ctx-item')
                assert third.count() > 0, '未展开第三级差分菜单'
                third.first.click()
                idle(page, 400)
                new_raw = page.evaluate('(l)=>MW.getLine(l)', dlg)
                assert new_raw != orig_raw and speaker_now not in new_raw.split(']')[0], (orig_raw, new_raw)
                assert new_raw.split(':', 1)[1] == orig_raw.split(':', 1)[1], (orig_raw, new_raw)
                assert page.evaluate('(l)=>MW.parseLine(MW.getLine(l)).type==="dialog"', dlg)
                print('PASS AVG Tab 菜单「换角色立绘」三级菜单真实替换说话人且正文不变', flush=True)

                # 上方插入 → 台词：在目标行上方插入一行新台词
                count_before = page.evaluate('()=>MW.lines().length')
                card = page.locator(f'#avgBlocks .avg-blk[data-line="{dlg}"]')
                card.scroll_into_view_if_needed()
                card.locator('.mw-card-head').first.click()
                idle(page, 200)
                page.keyboard.press('Tab')
                page.wait_for_selector('#ctxRoot .ctx-menu')
                page.locator('#ctxRoot .ctx-item').filter(has_text='上方插入').first.hover()
                page.wait_for_timeout(220)
                page.locator('#ctxRoot .ctx-submenu button.ctx-item:visible').filter(has_text='台词').first.click()
                idle(page, 400)
                assert page.evaluate('()=>MW.lines().length') == count_before + 1
                assert page.evaluate('(l)=>MW.parseLine(MW.getLine(l)).type==="dialog"', dlg)
                print('PASS AVG Tab 菜单「上方插入 → 台词」在目标行上方插入', flush=True)

                # 未选中卡片时 Tab 仍打开原来的插入菜单
                page.keyboard.press('Escape')
                page.wait_for_timeout(200)
                page.evaluate('()=>{MW.AVG.state.selected=[];MW.AVG.state.anchor="";MW.AVG.render();}')
                idle(page, 300)
                page.locator('#avgBlocks .avg-block-list').focus()
                page.keyboard.press('Tab')
                page.wait_for_selector('#avgInsertMenu', timeout=4000)
                page.keyboard.press('Escape')
                page.wait_for_timeout(200)
                print('PASS AVG 未选中卡片时按 Tab 仍打开卡片插入菜单', flush=True)

                # ---------------- B. 左栏「?」使用手册覆盖层 ----------------
                # 先回 AVG，选中一张卡片并记录状态
                page.evaluate('()=>{const el=document.querySelector("#avgBlocks .avg-blk");el&&el.querySelector(".mw-card-head").click();}')
                idle(page, 250)
                before = page.evaluate('''()=>({
                  mode: MW.S.mode, doc: MW.S.doc, raw: MW.S.doc.rgl, lines: MW.lines().length,
                  selected: MW.AVG.state.selected.slice(), line: MW.S.selection.line,
                  scroll: (document.querySelector('#avgBlocks .avg-block-list')||{}).scrollTop || 0,
                  playing: !!MW.S.playing
                })''')
                btn_box = page.evaluate('''()=>{const b=document.querySelector('#guideBtn'),r=b.getBoundingClientRect();return {x:r.x,y:r.y,w:r.width,h:r.height,title:b.title,svg:!!b.querySelector('svg')}}''')
                assert btn_box['svg'] and btn_box['w'] >= 38 and btn_box['h'] >= 38, btn_box
                page.locator('#guideBtn').click()
                page.wait_for_selector('#guideView:not([hidden])', timeout=8000)
                page.wait_for_function('()=>!!document.querySelector("#guideCatalog")', timeout=8000)
                page.wait_for_timeout(350)
                opened = page.evaluate('''()=>{const b=document.querySelector('#guideView').getBoundingClientRect();return {
                  guide: document.body.dataset.guide, inert: document.querySelector('#app').inert, btnActive: document.querySelector('#guideBtn').classList.contains('active'),
                  view: document.querySelector('#guideCatalog').dataset.view, cover: b.width === innerWidth && b.height === innerHeight, mode: MW.S.mode
                }}''')
                assert opened['guide'] == '1' and opened['inert'] and opened['cover'] and opened['mode'] == 'avg', opened
                assert page.locator('#guidePractice').is_disabled(), '工作区查手册时「自由练习」不应可点（避免切走当前工程）'
                # 阅读期间按工作区快捷键不能改动工程
                for key in ('Space', 'Delete', '2', 'ArrowDown'):
                    page.keyboard.press(key)
                page.wait_for_timeout(300)
                mid = page.evaluate('()=>{const b=document.querySelector("#avgBlocks .avg-blk.selected");return {mode:MW.S.mode, lines:MW.lines().length, line:MW.S.selection.line, playing:!!MW.S.playing, raw:MW.S.doc.rgl, sel:b&&b.dataset.line};}')
                assert mid['mode'] == 'avg' and mid['lines'] == before['lines'] and mid['line'] == before['line'] and not mid['playing'], mid
                assert mid['raw'] == before['raw']
                # 手册内还能正常翻文档（目录 -> 分卷 -> 文档）
                page.locator('#guideCatalog .mg-toc-col:first-child [data-guide-volume="intro"]').click()
                page.wait_for_selector('#guideScroll .mg-volume-list [data-guide-doc="intro/overview"]', timeout=6000)
                page.locator('#guideScroll .mg-volume-list [data-guide-doc="intro/overview"]').click()
                page.wait_for_selector('#guideScroll [data-guide-doc-id="intro/overview"]', timeout=6000)
                page.wait_for_timeout(200)
                print('PASS 工作区点「?」随时打开使用手册，阅读期间工作区快捷键不穿透', flush=True)
                # 点「返回摸工坊」：回到刚才的 AVG 界面，状态完全一致
                page.locator('#guideExit').click()
                page.wait_for_selector('#guideView', state='detached', timeout=8000)
                page.wait_for_timeout(300)
                after = page.evaluate('''()=>({
                  guide: document.body.dataset.guide || '', inert: document.querySelector('#app').inert,
                  mode: MW.S.mode, raw: MW.S.doc?.rgl, lines: MW.lines().length, selected: MW.AVG.state.selected.slice(),
                  line: MW.S.selection.line, scroll: (document.querySelector('#avgBlocks .avg-block-list')||{}).scrollTop || 0,
                  playing: !!MW.S.playing, active: document.activeElement?.id, btnActive: document.querySelector('#guideBtn').classList.contains('active')
                })''')
                assert after['guide'] == '' and not after['inert'] and not after['btnActive'], after
                assert after['mode'] == 'avg' and after['raw'] == before['raw'] and after['lines'] == before['lines'], after
                assert after['selected'] == before['selected'] and after['line'] == before['line'] and after['scroll'] == before['scroll'], (before, after)
                assert after['active'] == '' and page.evaluate('()=>document.activeElement===document.body'), after
                print('PASS 「返回摸工坊」回到原来的 AVG 界面：模式/选中卡片/滚动位置/工程内容原样保留', flush=True)

                # 回到专业模式再验证一次（选中行 + 剧本滚动 + 键盘恢复）
                page.keyboard.press('2')
                page.wait_for_function('()=>MW.S.mode==="pro"', timeout=5000)
                idle(page, 350)
                page.evaluate('()=>{MW.selectLine(8,{seek:true});document.querySelector("#scriptList").scrollTop=120;}')
                page.wait_for_timeout(250)
                before_pro = page.evaluate('()=>({mode:MW.S.mode,doc:MW.S.doc,raw:MW.S.doc.rgl,line:MW.S.selection.line,scroll:document.querySelector("#scriptList").scrollTop,playing:!!MW.S.playing})')
                page.locator('#guideBtn').click()
                page.wait_for_selector('#guideCatalog', timeout=8000)
                page.wait_for_timeout(250)
                assert page.evaluate('()=>document.querySelector("#app").inert===true')
                page.keyboard.press('Escape')
                page.wait_for_selector('#guideView', state='detached', timeout=8000)
                page.wait_for_timeout(250)
                after_pro = page.evaluate('()=>({mode:MW.S.mode,doc:MW.S.doc,raw:MW.S.doc.rgl,line:MW.S.selection.line,scroll:document.querySelector("#scriptList").scrollTop,playing:!!MW.S.playing,inert:document.querySelector("#app").inert,active:document.activeElement?.id})')
                assert after_pro['doc'] is not None and after_pro['raw'] == before_pro['raw'] and after_pro['mode'] == 'pro', after_pro
                assert after_pro['line'] == before_pro['line'] and after_pro['scroll'] == before_pro['scroll'] and not after_pro['inert'], (before_pro, after_pro)
                # Esc 同样回到专业界面，且工作区快捷键恢复响应
                page.keyboard.press('Space')
                page.wait_for_timeout(250)
                assert page.evaluate('()=>!!MW.S.playing') is True, '返回后 Space 播放快捷键应恢复'
                page.keyboard.press('Space')
                page.wait_for_timeout(150)
                print('PASS 专业模式同样保留选中行与剧本滚动，Esc 返回后快捷键立即恢复', flush=True)

                # 首页入口回归：引导与文档仍从首页打开并返回首页
                page.goto(url, wait_until='domcontentloaded')
                page.wait_for_selector('#homeDemo', timeout=8000)
                page.locator('#homeDemo').click()
                page.wait_for_function('()=>!!document.querySelector("#guideCatalog[data-view=\\"home\\"]")', timeout=8000)
                assert page.evaluate('()=>MW.Home.active && !MW.S.doc')
                assert page.locator('#guidePractice').is_enabled()
                assert page.evaluate('()=>document.querySelector("#projectHome").inert===true')
                page.locator('#guideExit').click()
                page.wait_for_selector('#guideView', state='detached', timeout=8000)
                page.wait_for_timeout(150)
                assert page.evaluate('()=>MW.Home.active && !document.querySelector("#projectHome").inert')
                assert page.evaluate('()=>document.activeElement?.id') == 'homeDemo'
                print('PASS 首页「引导与文档」打开与返回首页行为不变', flush=True)

                assert not errors, errors[:3]
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    main()
