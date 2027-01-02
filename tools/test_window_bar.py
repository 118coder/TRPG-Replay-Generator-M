"""Exercise the frameless window title bars with real Edge pointer events.

Only Tauri's native window object is simulated. The application, menus,
documentation, five editors and rules come from the disposable test server.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import tempfile

from playwright.sync_api import sync_playwright
import test_round92_layout as layout


WINDOW = r"""(()=>{
  localStorage.setItem('mw.tourDone','1');
  const calls=[];let maximized=false;
  const api={
    isMaximized:async()=>maximized,
    startDragging:async()=>{calls.push('drag')},
    startResizeDragging:async dir=>{calls.push('size:'+dir)},
    toggleMaximize:async()=>{maximized=!maximized;calls.push(maximized?'maximize':'restore')},
    minimize:async()=>{calls.push('minimize')},close:async()=>{calls.push('close')},
    onResized:async fn=>{window.windowBarResize=fn;return ()=>{};}
  };
  window.__TAURI__={window:{getCurrentWindow:()=>api}};
  window.winActions=()=>calls.splice(0);
})();"""

# Locate a real unobscured gap at runtime. The three skins do not share control
# widths. Check the actual hit at each button's centre, including its SVG/text.
PROBE = r"""selector=>{
  const bar=document.querySelector(selector),r=bar.getBoundingClientRect();
  const controls='a,button,select,input,textarea,label,summary,[role=button],[role=tab],'+
    '[role=search],[role=slider],[contenteditable=true],[draggable=true],.compile-state.error,.cl-searchbox';
  const left=Math.max(7,Math.ceil(r.left)),right=Math.min(innerWidth-7,Math.floor(r.right)-1);
  const blocked=[],tested=[],obscured=[];
  const pool=Array.from(bar.querySelectorAll(controls));
  // 无边框整窗覆盖时 #winControls 挂在 body 顶层，仍归属顶栏视觉与交互契约；平时在主顶栏内不重复加入。
  const wc=document.getElementById('winControls');
  if(selector==='.topbar'&&wc&&!bar.contains(wc))pool.push(...wc.querySelectorAll('button'));
  for(const el of pool){
    const b=el.getBoundingClientRect();
    if(!b.width||!b.height||getComputedStyle(el).visibility==='hidden')continue;
    const x=Math.floor(b.left+b.width/2),y=Math.floor(b.top+b.height/2),hit=document.elementFromPoint(x,y);
    const label=el.id||el.dataset.mode||el.getAttribute('aria-label')||el.textContent.trim().slice(0,24)||el.tagName;
    if(!el.contains(hit)){
      if(!el.disabled)obscured.push(label);
      continue;
    }
    for(const type of ['mousedown','mouseup'])hit.dispatchEvent(new MouseEvent(type,
      {bubbles:true,cancelable:true,button:0,detail:1,clientX:x,clientY:y,view:window}));
    const events=winActions();
    if(events.length)blocked.push([label,events]);
    tested.push(label);
  }
  let best=null;
  for(const y of [Math.round(r.top+r.height/2),Math.ceil(r.top)+7,Math.floor(r.bottom)-4]){
    let start=null;
    for(let x=left;x<=right+1;x++){
      const e=document.elementFromPoint(x,y);
      const eligible=x<=right&&bar.contains(e)&&!e.closest(controls)&&!e.closest('img,svg')&&
        !Array.from(e.childNodes).some(n=>n.nodeType===Node.TEXT_NODE&&n.textContent.trim());
      if(eligible&&start===null)start=x;
      if(!eligible&&start!==null){
        const width=x-start;
        if(!best||width>best.width)best={x:Math.floor((x+start-1)/2),y,width};
        start=null;
      }
    }
    if(best?.width>=24)break;
  }
  return {best,blocked,obscured,tested,skin:document.documentElement.dataset.skin,viewport:[innerWidth,innerHeight]};
}"""

SIZES = [(900, 560), (1024, 680), (1600, 900)]
SKINS = [('echo', 'light'), ('studio', 'dark'), ('macos', 'light')]


class Checks:
    def __init__(self, page, out):
        self.p = page
        self.out = out
        self.rows = []
        self.special = []
        self.errors = []
        page.add_init_script(WINDOW)
        page.on('pageerror', lambda exc: self.errors.append(str(exc)))
        page.set_default_timeout(15000)

    def events(self, *expected):
        actual = self.p.evaluate('()=>winActions()')
        assert actual == list(expected), (self.p.url, expected, actual)

    def goto(self, url, skin, theme, query=''):
        self.p.goto(f'{url}?tauri=1&skin={skin}&theme={theme}&{query}', wait_until='domcontentloaded')
        self.p.wait_for_function("""skin=>document.body.dataset.maximized==='0'
            &&document.body.dataset.frameless==='1'&&document.documentElement.dataset.skin===skin""", arg=skin)
        self.p.evaluate('()=>document.fonts.ready')
        self.events()

    def click(self, selector, *expected):
        self.p.locator(selector).first.click()
        self.events(*expected)

    def drag(self, x, y, *expected):
        mouse = self.p.mouse
        mouse.move(x, y)
        mouse.down()
        mouse.move(x+7, y+4, steps=2)
        mouse.up()
        self.events(*expected)

    def bar(self, name, selector='.topbar', sizes=SIZES):
        page = self.p
        for w, h in sizes:
            page.set_viewport_size(dict(width=w, height=h))
            page.locator(selector).first.wait_for()
            page.evaluate('()=>new Promise(ok=>requestAnimationFrame(()=>requestAnimationFrame(ok)))')
            self.events()
            result = page.evaluate(PROBE, selector)
            context = [name, selector, w, result['skin']]
            assert result['best'] and not result['blocked'], (context, result)
            assert not result['obscured'], (context, '被遮住的顶栏控件', result['obscured'])
            if selector=='.topbar':
                assert all(key in result['tested'] for key in ['winMinBtn','winMaxBtn','winCloseBtn']), context
            point=result['best']
            if name == '手册左右目录折起':
                assert point['width'] >= 40 and point['y'] > 10, (context, point)
                if self.out and result['skin']=='echo' and w==900:
                    page.screenshot(path=self.out/'手册窄窗双目录折起.png')
            self.drag(point['x'], point['y'], 'drag')
            self.rows.append(dict(view=name, bar=selector, **result))
        if selector!='.topbar':
            self.double_click(point)
        return point

    def double_click(self, point, check_edge=False):
        p = self.p
        x, y = point['x'], point['y']
        for action, state, label in [('maximize','1','向下还原'), ('restore','0','最大化')]:
            p.mouse.dblclick(x, y)
            p.wait_for_function('v=>document.body.dataset.maximized===v', arg=state)
            self.events('drag', action)
            assert p.locator('#winMaxBtn').get_attribute('aria-label')==label
            if check_edge and state=='1':
                self.drag(x, 2, 'drag')

    def window_actions(self, point):
        p = self.p
        x, y = point['x'], point['y']
        self.drag(x, 2, 'size:North')
        self.drag(1, 1, 'size:NorthWest')
        self.double_click(point, check_edge=True)
        self.click('#winMinBtn', 'minimize')
        self.click('#winMaxBtn', 'maximize')
        p.wait_for_function("()=>document.body.dataset.maximized==='1'")
        self.click('#winMaxBtn', 'restore')
        p.wait_for_function("()=>document.body.dataset.maximized==='0'")
        self.click('#winCloseBtn', 'close')
        for button in ('middle','right'):
            p.mouse.click(x,y,button=button)
            p.keyboard.press('Escape')
            self.events()
        self.special.extend(['顶边缩放','顶角缩放','双击最大化和还原','最大化后顶边拖动','窗口按钮','中键和右键'])

    def docs(self):
        p = self.p
        self.click('#homeDemo')
        p.locator('#guideCatalog[data-view=home]').wait_for()
        self.bar('手册首页','.mg-top')
        self.click('#guideSearch')
        p.keyboard.type('AVG')
        p.locator('#guideSearchResults:not([hidden])').wait_for()
        assert p.locator('#guideSearch').input_value()=='AVG'
        p.locator('#guideSearch').dblclick()
        self.events()
        self.click('#guideSearchClear')
        self.click('#guideCatalog [data-guide-volume=first]')
        self.click('#guideScroll [data-guide-doc="first/getting-started"]')
        p.locator('#guideScroll .mg-article').wait_for()
        self.bar('手册正文','.mg-top')
        # 全屏手册覆盖层上方，窗口最小化/最大化/还原按钮必须仍可点击
        self.click('#winMinBtn','minimize')
        self.click('#winMaxBtn','maximize')
        self.click('#winMaxBtn','restore')
        for selector in ['#guideSideHide','#guideTocHide']:
            if p.locator(selector).is_visible():
                self.click(selector)
        p.locator('#guideSideOpen').wait_for()
        p.locator('#guideTocOpen').wait_for()
        self.bar('手册左右目录折起','.mg-top')
        self.click('#guideSideOpen')
        self.click('#guideTocOpen')
        self.click('[data-guide-zoom]')
        self.bar('手册大图','.mg-lb-bar')
        self.click('#guideLbZoom')
        assert p.locator('#guideLightbox.is-actual').count()
        self.click('#guideLbClose')
        link = p.locator('a.mg-xref[data-guide-doc="advanced/regex"]').first
        link.focus()
        p.keyboard.press('Enter')
        p.locator('.mg-article[data-guide-doc-id="advanced/regex"]').wait_for()
        self.events()
        self.click('.mg-top [data-guide-home] b')
        p.locator('#guideCatalog[data-view=home]').wait_for()
        self.click('#guideExit')
        self.click('#homeUpdatesBtn')
        self.bar('更新公告','.cl-top')
        # 全屏公告覆盖层上方，窗口控制按钮同样可用
        self.click('#winMinBtn','minimize')
        self.click('#winMaxBtn','maximize')
        self.click('#winMaxBtn','restore')
        self.click('#clSearch')
        p.locator('#clSearch').fill('媒体')
        assert p.locator('#clSearch').input_value()=='媒体'
        p.locator('#clSearch').fill('')
        for entry in p.locator('#clList [data-cl-key]').all():
            if p.locator('[data-cl-zoom]').count():
                break
            entry.click()
            self.events()
        self.click('[data-cl-zoom]')
        self.bar('公告大图','.cl-lb-bar')
        self.click('#clLbClose')
        self.click('#clCloseBtn span')
        p.locator('#homeDemo').wait_for()
        self.special.extend(['手册搜索','大图缩放','正文链接回车','公告搜索','返回按钮文字'])

    def diagnostics(self):
        p = self.p
        # Feed each of the two real error states to updateChrome. Do not write
        # invalid script text or touch project files just to open the dialog.
        p.evaluate("""()=>{window.prevDiag=[MW.S.ui.compileError,MW.S.diags.errors]}""")
        try:
            for kind in ['compiler','diagnostics']:
                p.evaluate("""kind=>{
                  MW.S.ui.compileError=kind==='compiler'?'测试编译错误':'';
                  MW.S.diags.errors=kind==='diagnostics'?[{line:2,message:'测试语法错误'}]:[];
                  MW.emit('save-state');
                }""", kind)
                p.locator('#compileState.error.clickable').wait_for(state='attached')
                # Studio intentionally puts diagnostics in the left rail.
                control = '#compileState .txt' if p.locator('#compileState').is_visible() else '#problemsBtn'
                self.click(control)
                p.locator('#modalRoot.open').wait_for()
                assert '问题清单' in p.locator('#modalRoot').inner_text()
                p.keyboard.press('Escape')
                p.locator('#modalRoot.open').wait_for(state='hidden')
                self.special.append(kind + ' ' + control)
        finally:
            p.evaluate("""()=>{
              [MW.S.ui.compileError,MW.S.diags.errors]=window.prevDiag;delete window.prevDiag;
              MW.emit('save-state');
            }""")

    def popup(self):
        # The separate monitor is a real browser popup with its own system
        # frame. Its content must never send a drag to the parent Tauri window.
        with self.p.expect_popup() as opening:
            self.click('#popoutBtn')
        child = opening.value
        try:
            child.locator('.fp-top').wait_for()
            x,y = child.evaluate("""()=>{
              const r=document.querySelector('.fp-top').getBoundingClientRect();
              const gap=document.querySelector('.fp-top .grow').getBoundingClientRect();
              return [gap.left+gap.width/2,r.top+r.height/2];
            }""")
            child.mouse.click(x,y)
            self.events()
            child.locator('.fp-top [data-fp=close]').click()
            self.events()
            self.special.append('独立副屏')
        finally:
            if not child.is_closed():
                child.close()

    def editors(self):
        p = self.p
        p.wait_for_function('()=>!!MW.S.tl?.segments?.length')
        original = p.evaluate('()=>MW.S.doc.rgl')
        self.click('#modeSwitch [data-mode=normal]')
        p.wait_for_function("()=>MW.S.mode==='normal'")
        for mode in ('normal','pro','avg','battle','stage'):
            layout.open_mode(p, mode)
            self.bar(mode)
            if mode=='pro':
                self.diagnostics()
                self.click('#projectName')
                p.locator('#modalRoot.open').wait_for()
                p.keyboard.press('Escape')
                p.locator('#modalRoot.open').wait_for(state='hidden')
                self.special.append('工程名称文字')
                if p.evaluate('document.documentElement.dataset.skin')=='echo':
                    self.popup()
                p.evaluate("()=>MW.applyFocus('stage')")
                p.locator('#leavePreview').wait_for()
                p.locator('.topbar').wait_for(state='hidden')
                self.drag(800, 20)
                self.click('#leavePreview')
                p.locator('.topbar').wait_for()
                self.special.append('纯舞台画面')
            if mode=='avg':
                p.evaluate('()=>MW.AVG.setPerf(true)')
                p.wait_for_function("()=>document.body.dataset.avgView==='perf'")
                self.bar('AVG 演出全屏')
                p.evaluate('()=>MW.AVG.setPerf(false)')
            if mode=='stage':
                self.click('#cmFocusPreview')
                p.locator('#cmTracks').wait_for(state='hidden')
                self.bar('演出台聚焦预览')
                p.keyboard.press('Escape')
                p.locator('#cmTracks').wait_for()
        assert p.evaluate('()=>MW.S.doc.rgl')==original

    def crowded(self):
        """Names, episode controls and a shot list can all coexist in an edit."""
        p=self.p
        layout.open_mode(p,'avg')
        # This is deliberately a visual fixture. Project switching and exact
        # content are exercised separately in test_round156_project_bundle.
        for w in [900,1001,1024,1121,1141,1181,1231,1280,1331,1361,1440,1481,1581,1680,1681,1801,1920]:
            p.set_viewport_size(dict(width=w,height=720))
            p.evaluate('()=>new Promise(ok=>requestAnimationFrame(()=>requestAnimationFrame(ok)))')
            for extra in (False,True):
                left,right,space=p.evaluate("""extra=>{
                  const get=id=>document.getElementById(id);
                  get('projectName').textContent='永夜列车和第一场雪的约定 · 特别放映版';
                  get('swEpisodes').hidden=false;
                  get('swEpisodes').querySelector('span').textContent='第二集 · 再会于午夜的候车室';
                  get('backToScript').hidden=get('swReel').hidden=!extra;
                  get('swReel').querySelector('span').textContent='125';
                  const a=get('projectChip').getBoundingClientRect();
                  const b=get('winCloseBtn').getBoundingClientRect();
                  return [a.left,b.right,document.querySelector('.top-spacer').getBoundingClientRect().width];
                }""",extra)
                skin=p.evaluate('document.documentElement.dataset.skin')
                # The outer five pixels belong to native resize dragging.
                assert left>=5 and right<=w-5 and space>=40,(skin,w,extra,left,right,space)
                result=p.evaluate(PROBE,'.topbar')
                assert not result['obscured'] and not result['blocked'],(skin,w,extra,result)
        self.special.append('长名、多集、自由编排与镜头本的 17 个宽度')

    def run(self, url):
        p = self.p
        for skin, theme in SKINS:
            self.goto(url, skin, theme)
            p.locator('#homeDemo').wait_for()
            point = self.bar('首页')
            self.window_actions(point)
            self.docs()
            self.goto(url, skin, theme, 'mode=pro')
            self.editors()
            self.crowded()
            self.goto(url, skin, theme, 'gallery=1')
            self.bar('样式指南','.g-head')
            assert not self.errors, self.errors
            print('PASS', skin, '首页、手册、公告、大图、五模式、聚焦预览、样式指南', flush=True)
        return dict(rows=self.rows, checks=self.special, errors=self.errors)


def browser_only(browser, url):
    page = browser.new_page(viewport=dict(width=1024, height=680))
    try:
        page.goto(url, wait_until='domcontentloaded')
        page.locator('#homeDemo').wait_for()
        assert not page.evaluate("()=>document.body.hasAttribute('data-frameless')")
        assert not page.locator('#winControls').is_visible()
        page.evaluate("""()=>{
          window.addEventListener('mousedown',e=>window.downPrevented=e.defaultPrevented,{once:true});
        }""")
        page.locator('.top-spacer').click()
        assert page.evaluate('()=>window.downPrevented===false')
    finally:
        page.close()


def test(out=None):
    with tempfile.TemporaryDirectory(prefix='window-bar-') as tmp:
        proc, url = layout.start_server(tmp)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True)
                try:
                    page = browser.new_page(base_url=url, viewport=dict(width=1600, height=900))
                    checks = Checks(page, out)
                    try:
                        report = checks.run(url)
                        browser_only(browser, url)
                        report['checks'].append('普通浏览器不启用桌面拖窗')
                    except Exception:
                        print('当前页面', page.url, '页面报错', checks.errors, flush=True)
                        if out:
                            page.screenshot(path=out/'窗口顶栏异常.png')
                        raise
                    report.update(browser=browser.version, revision=page.evaluate('()=>MW.Rules.revision'))
                    print('PASS 真实空白拖动', len(report['rows']), '组，控件按下检查',
                          sum(len(r['tested']) for r in report['rows']), '次')
                    if out:
                        (out/'窗口顶栏验收.json').write_text(
                            json.dumps(report, ensure_ascii=False, indent=2), encoding='utf-8')
                finally:
                    browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__=='__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--out', type=Path, help='Keep a JSON report or the failure screenshot')
    args = cli.parse_args()
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)
    test(args.out)
