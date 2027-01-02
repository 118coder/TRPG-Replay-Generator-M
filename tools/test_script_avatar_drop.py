"""专业模式 / AVG 剧本头像开关、时间轴立绘头像、源码 Tab 快捷键、素材拖入替换立绘回归。"""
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
                page.set_default_timeout(15000)
                errors = []
                page.on('pageerror', lambda e: errors.append(e.stack or str(e)))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                page.goto(url + '?mode=pro', wait_until='domcontentloaded')
                page.wait_for_function('()=>!!(window.MW?.S?.ready && MW.S.doc && MW.S.tl?.segments?.length)')
                if page.locator('#modalRoot.open').count():
                    page.locator('#modalRoot .modal-close').click()

                # ---------- 1. 齿轮按钮与「开启头像显示」开关 ----------
                page.wait_for_selector('#scriptGearBtn')
                # 默认关闭时卡片内不应有头像节点
                page.evaluate("()=>{MW.ScriptCard.setAvatarSetting('cardAvatar', false); MW.Editor.render({restoreScroll:true, jump:1});}")
                assert page.locator('#scriptList .srow .mw-sc-avatar').count() == 0

                page.locator('#scriptGearBtn').click()
                page.wait_for_selector('#ctxRoot .ctx-item')
                items = page.locator('#ctxRoot .ctx-item').all_text_contents()
                assert any('开启头像显示' in t for t in items), items
                page.locator('#ctxRoot .ctx-item').filter(has_text='开启头像显示').click()
                idle(page, 250)
                av_count = page.locator('#scriptList .srow .mw-sc-avatar').count()
                assert av_count >= 5, f'开启头像显示后对白卡片应显示头像，实际 {av_count}'
                # 开关已持久化且写入本地偏好
                assert page.evaluate('()=>MW.ScriptCard.avatarSettings().cardAvatar') is True

                # ---------- 2. 时间轴片段只显示头像（不再铺立绘缩略底图） ----------
                page.evaluate("()=>{MW.ScriptCard.setAvatarSetting('timelineAvatar', true); MW.emit('avatar-pref-change', MW.ScriptCard.avatarSettings());}")
                page.wait_for_timeout(120)
                tl_av = page.locator('#tlLanes .clip.dialog .tl-cast-av').count()
                assert tl_av > 0, '对白时间轴片段应显示立绘头像角标'
                has_canvas_thumb = page.locator('#tlLanes canvas.mw-p-thumb').count()
                assert has_canvas_thumb == 0, '时间轴片段不应再绘制全身立绘缩略底图'
                obj_pos = page.locator('#tlLanes .clip.dialog .tl-cast-av img').first.evaluate('el=>getComputedStyle(el).objectPosition')
                assert obj_pos.startswith('50%'), obj_pos
                # 关闭时间轴头像开关后角标隐藏
                page.evaluate("()=>{MW.ScriptCard.setAvatarSetting('timelineAvatar', false);}")
                assert page.locator('#timelineWrap').evaluate("el=>el.classList.contains('tl-hide-avatars')") is True
                page.evaluate("()=>{MW.ScriptCard.setAvatarSetting('timelineAvatar', true);}")
                print('PASS 齿轮菜单、开启头像显示卡片头像与时间轴片段立绘头像')

                # ---------- 3. 源码 Tab 快捷键（#codeInput） ----------
                page.locator('#scriptDock [data-dock="code"]').click()
                page.wait_for_selector('#codeInput')
                page.locator('#codeInput').click()
                before_code = page.evaluate("()=>document.querySelector('#codeInput').value")
                # 单行 Tab 插入两个空格缩进、焦点不离开
                page.evaluate("""()=>{const t=document.querySelector('#codeInput'); t.focus(); t.setSelectionRange(5,5);}""")
                page.keyboard.press('Tab')
                assert page.evaluate("()=>document.activeElement.id") == 'codeInput'
                assert page.evaluate("()=>document.querySelector('#codeInput').value.slice(5,7)") == '  '
                # Shift+Tab 反缩进去掉行首空格
                page.keyboard.press('Shift+Tab')
                assert page.evaluate("()=>document.querySelector('#codeInput').value") == before_code
                # Ctrl+Tab 插入制表符缩进
                page.evaluate("""()=>{const t=document.querySelector('#codeInput'); t.focus(); t.setSelectionRange(0,0);}""")
                page.keyboard.press('Control+Tab')
                assert page.evaluate("()=>document.querySelector('#codeInput').value.charCodeAt(0)") == 9
                # 多选行批量 Shift+Tab 去缩进、Tab 加缩进
                page.evaluate("""()=>{const t=document.querySelector('#codeInput'); t.focus(); t.setSelectionRange(0, t.value.length);}""")
                page.keyboard.press('Shift+Tab')
                assert page.evaluate("()=>document.activeElement.id") == 'codeInput'
                # 切回段落视图并撤销对源码的临时改动
                page.locator('#scriptDock [data-dock="script"]').click()
                idle(page, 200)
                page.keyboard.press('Control+z')
                idle(page, 260)
                # 确认编译结果干净或恢复前状态
                page.evaluate("""async (orig)=>{ if(MW.S.doc.rgl!==orig){ MW.S.doc.rgl=orig; await MW.compileNow(); MW.Editor.render({restoreScroll:true,jump:1}); } }""", before_code)
                idle(page, 200)

                # ---------- 4. 拖素材箱立绘到台词框替换立绘（专业 + AVG） ----------
                # 先拿一个真实存在的角色与差分
                target = page.evaluate('''()=>{
                  const chars = MW.uniqueCharNames().filter(n => (MW.variantsOf(n)||[]).length);
                  const name = chars[0];
                  const subs = MW.variantsOf(name);
                  const sub = subs.find(s => s !== 'default') || 'default';
                  return {name, sub};
                }''')
                assert target and target['name'], target

                # 用真实 DataTransfer 派发 dragover + drop（素材箱 cast-var 同 MIME）
                def simulate_drop(container_sel, line_no, pick):
                    page.evaluate('''([sel, line, pick])=>{
                      const host = document.querySelector(sel);
                      const card = host.querySelector(`.srow[data-line="${line}"], .avg-blk[data-line="${line}"]`);
                      card.scrollIntoView({block:'center'});
                      const dt = new DataTransfer();
                      dt.setData('application/x-mw-asset', JSON.stringify(pick));
                      for (const type of ['dragover', 'drop']) {
                        const ev = new DragEvent(type, {bubbles:true, cancelable:true, dataTransfer:dt, clientX: card.getBoundingClientRect().x+80, clientY: card.getBoundingClientRect().y+20});
                        card.dispatchEvent(ev);
                      }
                    }''', [container_sel, line_no, pick])

                page.evaluate("async()=>{ await MW.setMode('pro'); MW.S.ui.dock='script'; MW.Editor.setMode('script'); }")
                idle(page, 200)
                # 找两条对白行（一条叙述者，一条其它角色）
                lines = page.evaluate('''()=>{
                  const out = [];
                  for (let i=1; i<=MW.lines().length && out.length<2; i++) {
                    const p = MW.parseLine(MW.getLine(i));
                    if (p.type === 'dialog') out.push({line:i, raw:MW.getLine(i)});
                  }
                  return out;
                }''')
                assert len(lines) >= 1
                target_line = lines[0]['line']
                orig_raw = lines[0]['raw']
                # 先通过「加台词」加一句全新的台词卡片（对应用户「用户增加台词后」场景）
                page.locator('#addLineBtn').click()
                idle(page, 240)
                new_line = page.evaluate('()=>MW.S.selection.line')
                before_new = page.evaluate('(l)=>MW.getLine(l)', new_line)

                simulate_drop('#scriptList', new_line, {'kind': 'cast', 'name': target['name'], 'subtype': target['sub']})
                idle(page, 320)
                after_new = page.evaluate('(l)=>MW.getLine(l)', new_line)
                expected_tok = f"{target['name']}.{target['sub']}" if target['sub'] != 'default' else target['name']
                assert after_new.startswith(f'[{expected_tok}]'), (after_new, expected_tok)
                # 正文不被破坏
                assert after_new.split(':', 1)[1] == before_new.split(':', 1)[1], (before_new, after_new)
                # 撤销恢复
                page.keyboard.press('Control+z')
                idle(page, 220)
                assert page.evaluate('(l)=>MW.getLine(l)', new_line) == before_new
                print('PASS 专业模式拖素材立绘替换新台词角色、正文保留、可撤销')

                # AVG 模式同理
                page.evaluate("async()=>{ await MW.setMode('avg'); }")
                idle(page, 400)
                page.wait_for_selector('#avgBlocks .avg-blk')
                # 在 AVG 选中片段里挑一条台词卡片
                av_line = page.evaluate('''()=>{
                  const cards = [...document.querySelectorAll('#avgBlocks .avg-blk[data-line]')];
                  for (const c of cards) {
                    const l = Number(c.dataset.line);
                    if (MW.parseLine(MW.getLine(l)).type === 'dialog') return l;
                  }
                  return 0;
                }''')
                assert av_line > 0, 'AVG 视图中应有台词卡片'
                av_before = page.evaluate('(l)=>MW.getLine(l)', av_line)
                simulate_drop('#avgBlocks', av_line, {'kind': 'cast', 'name': target['name'], 'subtype': target['sub']})
                idle(page, 320)
                av_after = page.evaluate('(l)=>MW.getLine(l)', av_line)
                assert av_after.startswith(f'[{expected_tok}]'), (av_after, expected_tok)
                page.keyboard.press('Control+z')
                idle(page, 220)
                assert page.evaluate('(l)=>MW.getLine(l)', av_line) == av_before
                print('PASS AVG 模式拖素材立绘替换台词立绘、可撤销')

                assert not errors, errors[:3]
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == '__main__':
    main()
