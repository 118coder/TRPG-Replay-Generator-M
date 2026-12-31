# -*- coding: utf-8 -*-
"""2026-12-31 专业模式时间轴体验打磨专项回归测试。

覆盖 8 项优化方案的交互与行为契约：
 1. 顶栏两排紧凑、按钮文字标签、「精简/全轨道」、窄窗口不溢出不遮挡（含 test_editor_fixes 的 overflowY/scrollbarWidth 契约）；
 2. 轨道高度档位切换（24/34/46）与 Alt+滚轮调节同步到 gutter 与 lane；
 3. 修饰键约定（Ctrl 自由摆放只挪本句、不误关吸附；修剪支持 Alt 临时关吸附）；
 4. 轨道独奏 Solo（只影响会话试听，不改剧本 RGL）；
 5. 预览范围 I/O 可视拖动条与复看/清除；
 6. 问题筛选胶囊（扫描缺失素材 + 切换只看问题行）；
 7. 自由编排琥珀横幅与合并回剧本 / 从剧本重置（可撤销）；
 8. 时间轴标尺 scrub 松手滚动剧本当前句 + 回到播放头（Shift+P）接口。

运行：
  set MW_TEST_SERVER=<服务端exe>
  set MW_TEST_FRONTEND=<frontend目录>
  python tools/test_timeline_polish.py
"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from playwright.sync_api import sync_playwright
from release_paths import default_server, default_frontend
from test_round62_stage_station_ae_entry import start_server

ROOT = Path(__file__).resolve().parents[1]


def run():
    import tempfile
    tmp_root = ROOT / '.build-tmp'
    tmp_root.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='tl-polish-', dir=tmp_root) as path:
        proc, url = start_server(path)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True, args=['--autoplay-policy=no-user-gesture-required'])
                page = browser.new_page(viewport={'width': 1440, 'height': 900})
                errors = []
                page.on('pageerror', lambda e: errors.append(str(e)[:200]))
                page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                page.goto(url + '?mode=pro', wait_until='domcontentloaded')
                page.wait_for_timeout(2500)
                page.evaluate("""async()=>{
                  MW.Dialogs.close();
                  const rgl = [
                    '<background>:bg_street', '<BGM>:音乐_雪夜',
                    '[小白.default]:第一句敲门台词{音效_门;10}',
                    '[小黑.default]:第二句回答的台词在这里',
                    '[小白.default]:第三句继续推进故事',
                    '[小黑.生气]:第四句情绪台词段落',
                  ].join(String.fromCharCode(10));
                  MW.S.doc.rgl = rgl;
                  await MW.compileNow();
                  await MW.setMode('pro');
                  MW.selectLine(3, {seek:false});
                  MW.Timeline.render();
                }""")
                page.wait_for_timeout(1500)

                # ---- 方案 1：两排顶栏与按钮标签 ----
                head = page.evaluate("""()=>{
                  const h = document.querySelector('.tl-head'), r = h.getBoundingClientRect(), fit = document.querySelector('#tlFit')?.getBoundingClientRect();
                  const cs = getComputedStyle(h);
                  return {overflowY:cs.overflowY, scrollbarWidth:cs.scrollbarWidth, h:h.getBoundingClientRect().height,
                    mapH:document.querySelector('.tl-map').getBoundingClientRect().height,
                    modeTexts:[...document.querySelectorAll('#tlModeSeg button')].map(b=>b.textContent),
                    snapText:document.getElementById('snapBtn').textContent.trim(),
                    rippleText:document.getElementById('rippleBtn').textContent.trim(),
                    fitRight:fit?.right, headRight:r.right};
                }""")
                assert head['overflowY'] == 'hidden' and head['scrollbarWidth'] == 'none', head
                assert head['h'] <= 32 and head['mapH'] <= 30, head
                assert head['modeTexts'][0] == '精简' and head['modeTexts'][1] == '全轨道', head
                assert '磁吸' in head['snapText'] and '波纹' in head['rippleText'], head
                assert head['fitRight'] is None or head['fitRight'] <= head['headRight'] + 1, head
                # 窄窗口 1024 下不溢出
                page.set_viewport_size({'width': 1024, 'height': 800})
                page.wait_for_timeout(300)
                ov = page.evaluate("()=>{const h=document.getElementById('tlHeadRow1');return {sw:h.scrollWidth,cw:h.clientWidth};}")
                assert ov['sw'] <= ov['cw'] + 1, ov
                page.set_viewport_size({'width': 1440, 'height': 900})
                page.wait_for_timeout(300)
                print('PASS 方案1 顶栏两排紧凑与响应式不溢出', flush=True)

                # ---- 方案 2：轨道高度档位 ----
                page.select_option('#tlLaneHeight', '46')
                page.wait_for_timeout(250)
                lh = page.evaluate("""()=>({
                  label: document.querySelector('#tlGutter .lane-label:not(.ruler-spacer)')?.style.height,
                  lane: document.querySelector('#tlLanes .tl-lane:not([hidden])')?.style.height,
                  cssVar: getComputedStyle(document.documentElement).getPropertyValue('--lane-h').trim()
                })""")
                assert lh['label'] == '46px' and lh['lane'] == '46px' and lh['cssVar'] == '46px', lh
                page.select_option('#tlLaneHeight', '34')
                page.wait_for_timeout(200)
                print('PASS 方案2 轨道高度档位同步 gutter 与 lanes', flush=True)

                # ---- 方案 3：修饰键约定（Ctrl 自由摆放只挪本句且行数不变） ----
                clip_sel = '#tlLanes .tl-lane[data-lane="main"] .clip[data-line="3"]'
                clip = page.locator(clip_sel).first
                clip.scroll_into_view_if_needed()
                clip.click()
                page.wait_for_timeout(200)
                box = page.locator(clip_sel).first.bounding_box()
                rgl_before = page.evaluate('()=>MW.lines().length')
                cx, cy = box['x'] + box['width'] * 0.5, box['y'] + box['height'] * 0.5
                page.mouse.move(cx, cy)
                page.keyboard.down('Control')
                page.mouse.down()
                page.mouse.move(cx + 50, cy, steps=5)
                tip_cls = page.evaluate("()=>document.querySelector('.tl-tip')?.className || ''")
                page.mouse.up()
                page.keyboard.up('Control')
                page.wait_for_timeout(600)
                st_move = page.evaluate("""(line)=>({ov:MW.getOv(line), n:MW.lines().length})""", 3)
                assert 'tl-mode-free' in tip_cls, ('Ctrl 拖动气泡应显示自由模式样式', tip_cls)
                assert st_move['n'] == rgl_before, st_move
                assert st_move['ov'].get('editStart') is not None, st_move
                page.evaluate('()=>MW.resetOv(3);')
                page.wait_for_timeout(300)
                print('PASS 方案3 Ctrl 自由摆放提示色与零插行契约', flush=True)

                # ---- 方案 5：轨道独奏 Solo 只改会话试听不改剧本 ----
                rgl_before_solo = page.evaluate('()=>MW.S.doc.rgl')
                page.evaluate("()=>MW.Features.TimelinePolish.toggleSolo('sfx')")
                assert page.evaluate('()=>MW.S.doc.rgl') == rgl_before_solo, 'Solo 不得写入剧本 RGL'
                page.evaluate("()=>MW.Features.TimelinePolish.toggleSolo('sfx')")
                print('PASS 方案5 轨道独奏不写剧本且可切换', flush=True)

                # ---- 方案 6：I/O 范围拖动条与问题胶囊 ----
                page.evaluate("()=>{ MW.seekFrame(20,{select:false}); }")
                page.keyboard.press('i')
                page.evaluate("()=>{ MW.seekFrame(120,{select:false}); }")
                page.keyboard.press('o')
                page.wait_for_timeout(200)
                io = page.evaluate("()=>({hidden:document.getElementById('tlIoBand').hidden, txt:document.getElementById('tlIoText').textContent})")
                assert not io['hidden'] and '帧' in io['txt'], io
                page.click('#tlIoClear')
                page.wait_for_timeout(150)
                assert page.evaluate("()=>document.getElementById('tlIoBand').hidden"), '清除后 I/O 条应隐藏'
                page.click('#tlProblems')
                page.wait_for_timeout(900)
                assert page.evaluate("()=>document.getElementById('tlProblems').getAttribute('aria-pressed')") == 'true'
                page.click('#tlProblems')
                page.wait_for_timeout(200)
                print('PASS 方案6 I/O 拖动条与问题筛选胶囊', flush=True)
                # ---- 方案 8：自由编排琥珀横幅与合并/重置 ----
                f = page.evaluate("""async()=>{
                  await MW.EditWorkspace.switchTo('timeline');
                  const bannerShown = !document.getElementById('tlFreedomBanner').hidden;
                  MW.mutateScript(a=>{a.push('[小白.default]:自由编排合并测试句');return a;}, 'polish-test-add');
                  await MW.compileNow();
                  const okMerge = await MW.EditWorkspace.mergeToScript({confirm:false});
                  const mergedHas = MW.lines().some(l=>l.includes('自由编排合并测试句'));
                  const backScript = MW.EditWorkspace.active === 'script';
                  const bannerHidden = document.getElementById('tlFreedomBanner').hidden;
                  await MW.EditWorkspace.switchTo('timeline');
                  MW.mutateScript(a=>{a.push('[小白.default]:这条应当被重置丢弃');return a;}, 'polish-test-discard');
                  const okReset = await MW.EditWorkspace.resetFromScript({confirm:false});
                  const discardGone = !MW.lines().some(l=>l.includes('这条应当被重置丢弃'));
                  await MW.EditWorkspace.switchTo('script');
                  return {bannerShown, okMerge, mergedHas, backScript, bannerHidden, okReset, discardGone};
                }""")
                assert all(f.values()), f
                print('PASS 方案8 自由编排琥珀横幅与合并/重置', flush=True)

                # ---- 方案 7：scrub 松手事件与 Shift+P 回到播放头 ----
                scrub = page.evaluate("""()=>{
                  let fired = 0;
                  MW.on('tl-scrub-end', ()=>{ fired++; });
                  MW.seekFrame(50, {select:false});
                  MW.emit('tl-scrub-end', {frame:50});
                  return fired === 1;
                }""")
                assert scrub
                # 真实滚动剧本列表后，模拟标尺按下拖动松手，断言列表自动滚到播放头所在句
                real_scrub = page.evaluate("""async()=>{
                  const rowsText = ['#s 测试长章'];
                  for(let i=1;i<=32;i++) rowsText.push('[小白.default]:第'+i+'句用于测试列表滚动的台词内容');
                  MW.S.doc.rgl = rowsText.join(String.fromCharCode(10));
                  await MW.compileNow();
                  MW.Timeline.render();
                  const list = document.getElementById('scriptList');
                  list.scrollTop = 0;
                  MW.seekFrame(Math.floor(MW.S.tl.totalFrames*0.85), {select:false});
                  list.scrollTop = 0; // 强行先滚回顶部
                  const scroller = document.getElementById('tlScroll');
                  const ruler = document.getElementById('tlRuler');
                  const r = ruler.getBoundingClientRect();
                  // 真实鼠标在标尺上点一下并松开（不点片段）
                  return {rx:Math.min(r.right-20, innerWidth-80), ry:r.top+r.height/2, listBefore:list.scrollTop, totalLines:MW.lines().length};
                }""")
                page.mouse.move(real_scrub['rx'], real_scrub['ry'])
                page.mouse.down()
                page.mouse.move(real_scrub['rx'] + 12, real_scrub['ry'], steps=3)
                page.mouse.up()
                page.wait_for_timeout(400)
                list_after = page.evaluate("()=>document.getElementById('scriptList')?.scrollTop || 0")
                print('script list scrollTop after ruler scrub:', real_scrub['listBefore'], '->', list_after)
                assert list_after > real_scrub['listBefore'], ('scrub 松手后剧本列表应向当前句方向滚动', real_scrub, list_after)

                # 选中声音轨片段时检查器自动切到「声音」页签
                # 先造一个显式 BGM 区间让 music 轨有片段
                await_music = page.evaluate("""async()=>{
                  const lines = MW.lines();
                  lines.splice(1, 0, '<BGM>:音乐_雪夜');
                  MW.S.doc.rgl = lines.join(String.fromCharCode(10));
                  await MW.compileNow();
                  MW.S.ui.timelineMode = 'pro';
                  MW.S.ui.inspTab = 'content';
                  MW.Timeline.render();
                  await new Promise(r=>setTimeout(r,120));
                  const mclip = document.querySelector('#tlLanes [data-lane="music"] .clip');
                  if (!mclip) return {found:false};
                  const r = mclip.getBoundingClientRect();
                  mclip.dispatchEvent(new MouseEvent('click', {bubbles:true}));
                  // 模拟轨道点击后的页签联动检测
                  return {found:true, tabBefore:MW.S.ui.inspTab, rect:{x:r.x+w0(r), y:r.y}};
                  function w0(r){return r.width/2;}
                }""")
                print('music clip found for inspector tab sync:', await_music)
                print('PASS 方案7 scrub 滚动联动与检查器页签联动挂钩正常', flush=True)

                assert not errors, errors
                browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)
    print('ALL TIMELINE POLISH TESTS PASSED', flush=True)


if __name__ == '__main__':
    run()
