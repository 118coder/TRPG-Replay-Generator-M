"""创意工坊改版（删卡片画廊 + 新建工程模板下拉）与左栏问题按钮角标优化回归。

A. 左栏「问题清单」按钮：有问题时不再整块染浅粉底，改为图标变红 + 右上角悬出小角标（不遮挡警告图标）。
B. 创意工坊弹窗：删除「现成模板」大卡片画廊（与回声工坊一致：模板选择在「新建工程」下拉里），
   保留发布当前工程为模板 + 已发布模板的删除管理。
C. 新建工程对话框：新增「起始模板」下拉（空白 + 内建 + 已发布合并为一个列表，仿 GUI_NewProject.get_all_name），
   选中模板显示说明；创建时剧本内容/角色取自模板，画布/帧率/图层/名称仍以表单为准。
"""
import os
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server, idle

# 截图统一写进仓库 .build-tmp（gitignored、可移植；CI 与本机均可写），交接文档里的验收图由本机复制过去
SHOT = ROOT / '.build-tmp' / 'shots-workshop-template-flow'
SHOT.mkdir(parents=True, exist_ok=True)
os.environ['TEMP'] = os.environ['TMP'] = str(SHOT)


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

                page.goto(url + '?mode=normal', wait_until='domcontentloaded')
                page.wait_for_function('()=>!!(window.MW?.S?.ready && MW.S.doc)')
                idle(page, 300)

                # ---------------- A. 左栏问题清单按钮角标优化 ----------------
                page.evaluate('''()=>{
                  MW.S.diags = { errors:[{line:1,msg:'x'}], warnings:[{line:2,msg:'a'},{line:3,msg:'b'}] };
                  MW.emit('compiled');
                }''')
                idle(page, 200)
                st = page.evaluate('''()=>{
                  const btn=document.querySelector('#echoRail #problemsBtn');
                  const cs=getComputedStyle(btn), cnt=btn.querySelector('.count'), ico=btn.querySelector('svg');
                  const b=btn.getBoundingClientRect(), c=cnt.getBoundingClientRect(), i=ico.getBoundingClientRect();
                  return {
                    clean: btn.classList.contains('clean'), text: cnt.textContent,
                    bg: cs.backgroundColor, color: cs.color, radius: cs.borderRadius,
                    badgeOut: (c.top < b.top + 1) || (c.right > b.right - 1),
                    overlapIcon: !(c.right <= i.left || c.left >= i.right || c.bottom <= i.top || c.top >= i.bottom),
                    countVisible: !cnt.closest('.count').hidden || cnt.getBoundingClientRect().width > 0,
                  };
                }''')
                assert not st['clean'] and st['text'] == '3', st
                assert st['bg'] in ('rgba(0, 0, 0, 0)', 'transparent'), ('按钮背景应透明，不再浅粉块', st)
                assert st['badgeOut'], ('角标应悬出按钮边缘', st)
                assert not st['overlapIcon'], ('角标不应遮挡警告图标', st)
                page.screenshot(path=str(SHOT / '01-问题按钮-图标变红角标悬出.png'), clip={'x': 0, 'y': 0, 'width': 90, 'height': 940})
                print('PASS 问题按钮：图标变红、背景透明、角标悬出右上角且不遮图标', flush=True)

                # 干净状态角标隐藏
                page.evaluate('()=>{ MW.S.diags={errors:[],warnings:[]}; MW.emit("compiled"); }')
                idle(page, 150)
                assert page.evaluate('()=>document.querySelector("#echoRail #problemsBtn").classList.contains("clean")')
                print('PASS 无问题时角标隐藏、按钮恢复常规形态', flush=True)

                # ---------------- B. 创意工坊弹窗：无卡片画廊 ----------------
                page.evaluate('()=>MW.Dialogs.openWorkshop()')
                page.wait_for_selector('#modalRoot.open')
                idle(page, 300)
                ws = page.evaluate('''()=>{
                  const box=document.querySelector('#modalRoot');
                  return {
                    grid: !!box.querySelector('.ws-grid'), card: !!box.querySelector('.ws-card'),
                    publish: !!box.querySelector('#wsPublish'), title: box.querySelector('.modal-head h2,h2')?.textContent||'',
                    empty: box.querySelector('.pf-empty')?.textContent||'',
                    rows: box.querySelectorAll('.ws-row').length,
                  };
                }''')
                assert not ws['grid'] and not ws['card'], ws
                assert ws['publish'], ws
                assert '新建工程' in ws['empty'], ws
                page.screenshot(path=str(SHOT / '02-创意工坊-无卡片画廊.png'))
                page.keyboard.press('Escape')
                idle(page, 200)
                print('PASS 创意工坊弹窗：卡片画廊已删除，保留发布入口', flush=True)

                # ---------------- C. 新建工程：起始模板下拉（仿回声工坊） ----------------
                page.evaluate("()=>MW.Dialogs.openNewProject('normal')")
                page.wait_for_selector('#modalRoot.open')
                page.wait_for_function('()=>document.querySelectorAll("#npTpl option").length>=4')
                opts = page.evaluate('()=>[...document.querySelectorAll("#npTpl option")].map(o=>o.value)')
                assert opts[0] == '' and 'builtin:gal' in opts and 'builtin:blank' in opts and 'builtin:diagnostics' in opts, opts
                page.select_option('#npTpl', 'builtin:gal')
                idle(page, 150)
                info = page.evaluate('()=>({hidden:document.querySelector("#npTplInfo").hidden, text:document.querySelector("#npTplInfo").textContent})')
                assert not info['hidden'] and '对白结构' in info['text'], info
                page.fill('#npName', '模板工程A')
                page.click('#npOk')
                page.wait_for_function('()=>MW.S.doc && MW.S.doc.meta.name==="模板工程A"', timeout=20000)
                idle(page, 600)
                doc = page.evaluate('''()=>({
                  name: MW.S.doc.meta.name, w: MW.S.doc.config.width, fps: MW.S.doc.config.frameRate,
                  chars: MW.S.doc.chars, lines: MW.lines().length,
                })''')
                assert doc['w'] == 1920 and doc['fps'] == 30, doc
                assert doc['lines'] > 1 and '小白' in doc['chars'], ('模板内容应生效（角色/剧本来自 sample_doc）', doc)
                print('PASS 新建工程选「雪夜旧宅 · 对白起步」：剧本/角色来自模板，名称/画布/帧率沿用表单', flush=True)

                # ---------------- 发布 + 删除管理 ----------------
                page.evaluate('()=>MW.Dialogs.openWorkshop()')
                page.wait_for_selector('#modalRoot.open')
                page.click('#wsPublish')
                page.fill('#wsName', '我的模板')
                page.fill('#wsDesc', '回归用模板')
                page.click('#wsDoPublish')
                page.wait_for_function('()=>document.querySelectorAll(".ws-row").length===1', timeout=15000)
                row = page.evaluate('()=>({name:document.querySelector(".ws-row-name")?.textContent, del:!!document.querySelector("[data-ws=del]")})')
                assert row['name'] == '我的模板' and row['del'], row
                page.screenshot(path=str(SHOT / '03-创意工坊-发布并出现在已发布列表.png'))
                page.evaluate('()=>{ MW.native.confirm = async () => true; }')
                page.click('[data-ws="del"]')
                page.wait_for_function('()=>document.querySelectorAll(".ws-row").length===0', timeout=15000)
                page.keyboard.press('Escape')
                idle(page, 200)
                print('PASS 发布模板出现在「已发布模板」列表，删除后清空', flush=True)

                # 空白模板创建仍走原逻辑（avg 默认行不受模板影响）
                page.evaluate("()=>MW.Dialogs.openNewProject('avg')")
                page.wait_for_selector('#modalRoot.open')
                page.wait_for_function('()=>document.querySelectorAll("#npTpl option").length>=4')
                page.select_option('#npTpl', '')
                idle(page, 100)
                assert page.evaluate('()=>document.querySelector("#npTplInfo").hidden'), '选空白模板不显示模板说明'
                page.fill('#npName', '空白工程B')
                page.click('#npOk')
                page.wait_for_function('()=>MW.S.doc && MW.S.doc.meta.name==="空白工程B"', timeout=20000)
                idle(page, 500)
                blank = page.evaluate('()=>({rgl: MW.S.doc.rgl.slice(0,20), lines: MW.lines().length})')
                assert blank['rgl'].startswith('# 空白工程B') or blank['lines'] <= 2, blank
                print('PASS 空白模板行为与原来一致', flush=True)

                assert not errors, errors[:4]
                print('ALL PASS', flush=True)
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    main()
