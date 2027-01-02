"""Exercise the offline docs center and real guided lessons. No direct state shortcuts pass steps."""
from test_round92_layout import run, snapshot, idle


def guide(page, url):
    ev, find, wait = page.evaluate, page.locator, page.wait_for_function
    press = page.keyboard.press
    def click(sel): find(sel).click()
    def step(n):
        try:
            find(f'#guideCoach[data-step="{n}"]').wait_for(timeout=8000)
        except Exception:
            print('STUCK', ev("""()=>[document.querySelector('#guideCoach')?.dataset.step,document.querySelector('#guideTip')?.innerText,
               document.querySelector('#guideRing')?.getBoundingClientRect(),MW.S.mode,MW.S.doc?.rgl?.slice(0,160),
               MW.S.ui.compileError,MW.Composer.head,MW.Atelier.practicing]"""), flush=True)
            raise
    def home():
        wait("()=>!!document.querySelector('#guideCatalog[data-view=\"home\"]')&&document.querySelectorAll('#guideCatalog .mg-toc-col').length===2")
    def volume(vid):
        wait("id=>document.querySelector('#guideCatalog[data-view=\"volume\"] .mg-volume')?.dataset.guideVolumeId===id",arg=vid)
    def doc(did):
        wait("id=>{const a=document.querySelector('#guideScroll .mg-article');return a?.dataset.guideDocId===id&&!document.querySelector('#guideSearchResults:not([hidden])')}",arg=did)
    def begin(key):
        if not find(f'#guideCatalog [data-guide-start="{key}"]').count():
            click('#guideCatalog [data-guide-volume="courses"]'); volume('courses')
        click(f'#guideCatalog [data-guide-start="{key}"]'); step(1)
        assert ev('()=>!MW.Home.active&&MW.Atelier.practicing&&MW.Guide.active')
    def fill(): click('[data-guide-action=fill]')
    def back():
        click('[data-guide-action=back]')
        wait('()=>MW.Home.active&&!MW.Atelier.practicing&&!MW.Guide.active&&!!document.querySelector("#guideCatalog[data-view=home]")')
    def search_for(q):
        find('#guideSearch').fill(q)
        wait('()=>!document.querySelector("#guideSearchResults").hidden')
    # Open the docs-center home from the real home card.
    page.goto(url, wait_until='domcontentloaded'); find('#homeDemo').wait_for()
    assert find('#homeDemo strong').inner_text() == '引导与文档'
    original = ev('async()=>JSON.stringify(await MW.api.projects())')
    click('#homeDemo'); home()
    assert ev('()=>MW.Home.active&&!MW.Atelier.practicing&&!MW.S.doc')
    info = ev("""()=>({title:document.querySelector('#guideCatalog .mg-hero h1')?.textContent,
      eyebrow:document.querySelector('#guideCatalog .mg-hero .mg-eyebrow')?.textContent,
      cols:[...document.querySelectorAll('#guideCatalog .mg-toc-col')].map(x=>[x.querySelector('h2')?.textContent,[...x.querySelectorAll('.mg-toc-col-item')].map(y=>y.querySelector('span:last-child')?.textContent)]),
      groups:[...document.querySelectorAll('#guideTree .mg-tree-group summary span')].map(x=>x.textContent),
      sideHidden:document.querySelector('.mg-side').hidden,sideWidth:document.querySelector('.mg-side').getBoundingClientRect().width})""")
    assert info['title']=='目录' and '摸工坊使用手册' in info['eyebrow'] and info['sideHidden'] and info['sideWidth']==0, info
    assert [x[0] for x in info['cols']]==['教程','其他'], info
    assert info['cols'][0][1]==['简介','第一次上手','基础教程','进阶教程','实战训练','细节'], info
    assert info['cols'][1][1]==['常见问题Q&A','词条百科'], info
    assert info['groups']==['简介','第一次上手','基础教程','进阶教程','实战训练','细节','常见问题Q&A'], info
    click('#guideCatalog .mg-toc-col:first-child [data-guide-volume="intro"]'); volume('intro')
    click('#guideScroll .mg-volume-list [data-guide-doc="intro/overview"]'); doc('intro/overview')
    assert '简介' in find('#guideScroll .mg-article-head h1').inner_text()
    click('#guideCatalog .mg-brand'); home()
    print('PASS 目录和侧栏「简介」置顶，可进入正文并返回；教程/其他、首页不并列完整目录树', flush=True)
    # 官方卷导读页：从基础到进阶，再查细节；右侧标题目录列出本卷条目。
    click('#guideCatalog [data-guide-volume="basic"]'); volume('basic')
    vol = ev("""()=>({title:document.querySelector('.mg-volume>h1')?.textContent,
      order:document.querySelector('.mg-volume-order')?.textContent,
      rows:[...document.querySelectorAll('.mg-volume-list .mg-volume-title')].map(x=>x.textContent),
      nums:[...document.querySelectorAll('.mg-volume-num')].map(x=>x.textContent),
      toc:[...document.querySelectorAll('#guideHeadings .mg-heading-text')].map(x=>x.textContent),
      shown:!document.querySelector('#guideAside').hidden})""")
    assert vol['title']=='基础教程' and '逻辑上存在先后顺序' in vol['order'], vol
    assert len(vol['rows'])==12 and vol['rows'][0]=='主界面介绍' and vol['shown'], vol
    assert vol['toc']==vol['rows'] and all(x.strip() for x in vol['nums']), vol
    click('#guideHeadings .mg-heading-link:last-child'); idle(page,150)
    assert ev('()=>!!document.querySelector("#guideHeadings .mg-heading-link.active")')
    click('#guideCatalog .mg-brand'); home()
    click('#guideCatalog [data-guide-volume="advanced"]'); volume('advanced')
    assert '逻辑上无先后顺序' in ev('()=>document.querySelector(".mg-volume-order")?.textContent')
    click('#guideCatalog .mg-brand'); home()
    click('#guideCatalog [data-guide-volume="detail"]'); volume('detail')
    assert ev('()=>document.querySelectorAll(".mg-volume-list .mg-volume-row").length')==19
    click('#guideCatalog .mg-brand'); home()
    click('#guideCatalog [data-guide-volume="courses"]'); volume('courses')
    lv = ev('()=>[...document.querySelectorAll(".mg-level")].map(x=>[x.dataset.guideLevel,x.querySelectorAll(".mg-course-card").length])')
    assert lv == [['quick',7],['function',6],['advanced',6]] and ev('()=>document.querySelectorAll(".mg-course-card").length')==19, lv
    click('#guideCatalog .mg-brand'); home()
    print('PASS 官方卷导读页：基础/进阶/细节分层、顺序条目与右侧标题目录', flush=True)
    # Full text search: doc result, command hit with row anchor, no-result/clear.
    search_for('只删配音')
    assert find('#guideSearchResults .mg-result').count() >= 2
    assert find('#guideSearchResults .mg-result[data-guide-doc="advanced/pro-sections"]').count() >= 1
    find('#guideSearchResults .mg-result[data-guide-doc="advanced/pro-sections"]').first.click(); doc('advanced/pro-sections')
    assert '大节、小节与关键帧' in find('#guideScroll .mg-article-head h1').inner_text()
    # Cross-doc relative link inside Markdown.
    link=find('#guideScroll .mg-xref[data-guide-doc="advanced/pro-timeline"][data-guide-anchor="tracks-overview"]').first
    link.click(); doc('advanced/pro-timeline')
    assert '声音与特效怎么改' not in find('#guideScroll .mg-article-head h1').inner_text()
    # Directory tree to a doc with image and term; image must load from offline assets.
    click('#guideTree [data-guide-doc="basic/main-ui"]'); doc('basic/main-ui')
    wait('()=>{const i=document.querySelector(\'#guideScroll .mg-img\');return i&&i.complete&&i.naturalWidth>0}')
    assert find('#guideScroll .mg-figure figcaption').first.inner_text().startswith('UI 案例：')
    click('#guideTree [data-guide-doc="basic/voice-synthesis"]'); doc('basic/voice-synthesis')
    # Hover and click a term, then follow its link to the glossary card.
    term = find('#guideScroll .mg-term[data-guide-term="voice"]').first
    term.scroll_into_view_if_needed(); term.hover()
    wait('()=>!document.querySelector("#guideTermPop").hidden')
    assert '配音' in find('#guideTermPop').inner_text() and find('#guideTermPop .mg-term-all').is_visible()
    term.click(); wait('()=>document.querySelector("#guideTermPop .mg-term-all")&&document.querySelector("#guideScroll .mg-term[aria-expanded=true]").dataset.guideTerm==="voice"')
    snapshot(page, 'guidecenter-term')
    find('#guideTermPop .mg-term-all').click(); doc('reference/glossary')
    assert find('#guideScroll #term-voice').is_visible() and '配音' in find('#guideScroll #term-voice').inner_text()
    # Command search opens the syntax table and scrolls to the anchored row.
    search_for('BGM')
    hit = find('#guideSearchResults .mg-result[data-guide-doc="reference/commands"][data-guide-anchor="bgm"]')
    assert hit.count() >= 1
    hit.first.click(); doc('reference/commands'); idle(page, 200)
    rowtext=find('#guideScroll #bgm').evaluate("e=>e.closest('tr').innerText");assert find('#guideScroll #bgm').is_visible() and '<BGM>:曲目名/stop' in rowtext and '<背景音乐>:音乐_雪夜' in rowtext,rowtext
    wait('()=>{const s=document.querySelector("#guideScroll").getBoundingClientRect(),r=document.querySelector("#bgm").getBoundingClientRect();return r.top>=s.top&&r.top<s.bottom}')
    snapshot(page, 'guidecenter-commands')
    # Cross-document link at the bottom of the command page and in-document TOC anchor.
    find('#guideScroll .mg-xref[data-guide-doc="reference/troubleshooting"]').first.click(); doc('reference/troubleshooting')
    click('#guideTree [data-guide-doc="advanced/pro-sections"]'); doc('advanced/pro-sections')
    find('#guideScroll .mg-toc-chip[data-guide-anchor="delete-one-voice"]').click(); idle(page, 150)
    wait('()=>{const s=document.querySelector("#guideScroll").getBoundingClientRect(),r=document.querySelector("#delete-one-voice").getBoundingClientRect();return r.top>=s.top-2&&r.top<s.bottom}')
    assert ev('()=>document.querySelector("#guideScroll").scrollTop>0')
    # Search miss + clear; tabs return to home via brand/back button.
    search_for('绝不可能命中的词xyz'); assert find('#guideSearchResults .mg-search-empty').is_visible()
    click('#guideSearchClear'); wait('()=>document.querySelector("#guideSearchResults").hidden')
    click('#guideCatalog .mg-brand'); home()
    print('PASS 搜索文档/词条/指令定位、跨文档链接、页内锚点和读音词条弹层', flush=True)
    # 1024 window layout: keep both directory tree and course cards within bounds.
    page.set_viewport_size(dict(width=1024,height=680)); idle(page,200)
    home(); snapshot(page, 'guidecenter-home1024')
    geom = ev("""()=>{const d=document.querySelector('#guideView').getBoundingClientRect(),a=document.querySelector('.mg-app'),top=document.querySelector('.mg-top'),side=document.querySelector('.mg-side').getBoundingClientRect(),main=document.querySelector('#guideScroll').getBoundingClientRect();return {vw:innerWidth,vh:innerHeight,dl:d.left,dt:d.top,dr:d.right,db:d.bottom,over:a.scrollWidth-a.clientWidth,topOver:top.scrollWidth-top.clientWidth,side:side.width,main:main.width,cols:document.querySelectorAll('.mg-toc-col').length,sideHidden:document.querySelector('.mg-side').hidden,modal:!!document.querySelector('#modalRoot.open')}}""")
    assert geom['dl']==0 and geom['dt']==0 and geom['dr']==1024 and geom['db']==680 and not geom['modal'], geom
    assert geom['over']<=1 and geom['topOver']<=1 and geom['side']==0 and geom['sideHidden'] and geom['main']>=700 and geom['cols']==2, geom
    page.set_viewport_size(dict(width=1280,height=720)); idle(page,200)
    print('PASS 整窗独立界面：1024 小窗无浮窗留白、两栏目录不溢出且无重复目录', flush=True)
    # 右侧标题目录（回声工坊官方手册式层级编号 + 滚动高亮）；首页不显示左侧完整目录，需先进入卷页
    click('#guideCatalog [data-guide-volume="advanced"]'); volume('advanced')
    click('#guideTree [data-guide-doc="advanced/pro-sections"]'); doc('advanced/pro-sections')
    toc = ev("""()=>({shown:!document.querySelector('#guideAside').hidden,
      links:[...document.querySelectorAll('#guideHeadings .mg-heading-link')].map(x=>[x.dataset.guideAnchor,x.querySelector('.mg-heading-num')?.textContent,x.classList.contains('active')]),
      nums:[...document.querySelectorAll('#guideScroll .mg-content h2 .mg-hnum')].map(x=>x.textContent.trim())})""")
    assert toc['shown'] and len(toc['links'])>=3 and toc['nums'], toc
    assert any(x[2] for x in toc['links']), toc
    assert toc['nums'][0].startswith('1.'), toc
    click('#guideHeadings .mg-heading-link:last-child'); idle(page,150)
    assert ev('()=>!!document.querySelector("#guideHeadings .mg-heading-link.active")')
    click('#guideCatalog .mg-brand'); home()
    print('PASS 右侧标题目录：层级编号、点击跳转与高亮', flush=True)
    # 左右栏折叠：沉浸式阅读时两栏可收起，正文/卷页自适应放大；需要时从顶栏按钮再打开，状态记在本机。
    click('#guideCatalog [data-guide-volume="advanced"]'); volume('advanced')
    click('#guideTree [data-guide-doc="advanced/pro-sections"]'); doc('advanced/pro-sections')
    art = "document.querySelector('#guideScroll .mg-article').getBoundingClientRect().width"
    base = ev('()=>' + art)
    click('#guideSideHide'); idle(page, 120)
    fold = ev("()=>({side:document.querySelector('.mg-side').hidden,sideW:document.querySelector('.mg-side').getBoundingClientRect().width,"
              "open:!document.querySelector('#guideSideOpen').hidden,closed:document.querySelector('#guideCatalog').dataset.side,artW:" + art + "})")
    assert fold['side'] and fold['sideW'] == 0 and fold['open'] and fold['closed'] == 'closed', fold
    assert fold['artW'] > base + 180, (base, fold)
    click('#guideTocHide'); idle(page, 120)
    fold = ev("()=>({toc:document.querySelector('#guideAside').hidden,open:!document.querySelector('#guideTocOpen').hidden,"
              "closed:document.querySelector('#guideCatalog').dataset.toc,artW:" + art + "})")
    assert fold['toc'] and fold['open'] and fold['closed'] == 'closed', fold
    assert fold['artW'] > 1000 and fold['artW'] > base + 380, (base, fold)
    click('#guideSideOpen'); click('#guideTocOpen'); idle(page, 120)
    fold = ev("()=>({side:document.querySelector('.mg-side').hidden,toc:document.querySelector('#guideAside').hidden,"
              "still:!document.querySelector('#guideSideOpen').hidden||!document.querySelector('#guideTocOpen').hidden,artW:" + art + "})")
    assert not fold['side'] and not fold['toc'] and not fold['still'] and abs(fold['artW'] - base) < 3, (base, fold)
    # 折叠状态记在本机：回到首页再进卷页仍保持收起，顶栏按钮可再打开。
    click('#guideSideHide'); idle(page, 80); click('#guideCatalog .mg-brand'); home()
    click('#guideCatalog [data-guide-volume="advanced"]'); volume('advanced')
    assert ev("()=>document.querySelector('.mg-side').hidden && !document.querySelector('#guideSideOpen').hidden")
    click('#guideSideOpen'); idle(page, 80)
    assert ev("()=>!document.querySelector('.mg-side').hidden && document.querySelector('#guideSideOpen').hidden")
    click('#guideCatalog .mg-brand'); home()
    print('PASS 左右栏折叠：目录与标题目录可收起/再打开，正文自适应放大，沉浸式阅读', flush=True)
    # 窄窗自适应：标题目录自动收起，顶栏按钮以抽屉方式打开且不挤压正文；更窄时左侧目录也收为抽屉。
    page.set_viewport_size(dict(width=1024,height=720)); idle(page,200)
    click('#guideCatalog [data-guide-volume="advanced"]'); volume('advanced')
    click('#guideTree [data-guide-doc="advanced/pro-sections"]'); doc('advanced/pro-sections')
    nar = ev("()=>({tocHid:document.querySelector('#guideAside').hidden,tocBtn:!document.querySelector('#guideTocOpen').hidden,"
             "sideHid:document.querySelector('.mg-side').hidden,w:document.querySelector('#guideScroll .mg-article').getBoundingClientRect().width,"
             "over:document.querySelector('#guideCatalog').scrollWidth-document.querySelector('#guideCatalog').clientWidth})")
    assert nar['tocHid'] and nar['tocBtn'] and not nar['sideHid'] and nar['w']>700 and nar['over']<=0, nar
    w0 = nar['w']
    click('#guideTocOpen'); idle(page,150)
    nar = ev("()=>({disp:getComputedStyle(document.querySelector('#guideAside')).display,pos:getComputedStyle(document.querySelector('#guideAside')).position,"
             "w:document.querySelector('#guideScroll .mg-article').getBoundingClientRect().width})")
    assert nar['disp']=='flex' and nar['pos']=='absolute' and abs(nar['w']-w0)<2, (w0, nar)
    find('#guideScroll').dispatch_event('pointerdown'); idle(page,150)
    assert ev("()=>document.querySelector('#guideAside').hidden&&!document.querySelector('#guideTocOpen').hidden")
    page.set_viewport_size(dict(width=820,height=720)); idle(page,200)
    nar = ev("()=>({sideHid:document.querySelector('.mg-side').hidden,sideBtn:!document.querySelector('#guideSideOpen').hidden,"
             "tocBtn:!document.querySelector('#guideTocOpen').hidden,w:document.querySelector('#guideScroll .mg-article').getBoundingClientRect().width,"
             "over:document.querySelector('#guideCatalog').scrollWidth-document.querySelector('#guideCatalog').clientWidth})")
    assert nar['sideHid'] and nar['sideBtn'] and nar['tocBtn'] and nar['w']>740 and nar['over']<=0, nar
    w0 = nar['w']
    click('#guideSideOpen'); idle(page,150)
    nar = ev("()=>({disp:getComputedStyle(document.querySelector('.mg-side')).display,pos:getComputedStyle(document.querySelector('.mg-side')).position,"
             "w:document.querySelector('#guideScroll .mg-article').getBoundingClientRect().width})")
    assert nar['disp']=='flex' and nar['pos']=='absolute' and abs(nar['w']-w0)<2, (w0, nar)
    click('#guideTree [data-guide-doc="advanced/regex"]'); doc('advanced/regex')
    assert ev("()=>document.querySelector('.mg-side').hidden&&!document.querySelector('#guideSideOpen').hidden")
    page.set_viewport_size(dict(width=1280,height=720)); idle(page,200)
    click('#guideCatalog .mg-brand'); home()
    print('PASS 窄窗自适应：侧栏自动收起为不挤压正文的抽屉，顶栏按钮可开可关', flush=True)
    # Each hands-on lesson uses only real DOM controls. Keep the original four deep checks.
    begin('move'); snapshot(page, 'guidecenter-move'); click('#cmRack [data-cm="hubQuick:duet"]'); step(2)
    click('#cmControls [data-cm=goProps]'); step(3)
    find('#cmFrame').fill('17'); press('Enter'); idle(page); step(3)
    find('#cmFrame').fill('24'); press('Enter'); step(4); snapshot(page, 'guidecenter-transform')
    fill(); step(5); assert ev('()=>MW.Composer.layer.keys.some(k=>k.t===24&&k.x===960)')
    click('#composer [data-cm=seekFirst]'); step(6); click('#cmPlay'); step('done'); snapshot(page, 'guidecenter-result')
    click('[data-guide-action=again]'); step(1); assert ev('()=>!MW.Composer.doc.layers.some(l=>l.type==="角色")')
    page.set_viewport_size(dict(width=1024,height=680)); click('#cmRack [data-cm="hubQuick:duet"]'); step(2)
    click('#cmControls [data-cm=goProps]'); step(3); fill(); step(4); snapshot(page, 'guidecenter-move1024'); fill(); step(5)
    click('[data-guide-action=again]'); step(1); press('Escape'); home()
    page.set_viewport_size(dict(width=1280,height=720))
    assert ev('()=>JSON.parse(localStorage.getItem("mw.guide.completed.v1")).includes("move")')
    click('#guideCatalog [data-guide-volume="courses"]'); volume('courses')
    assert find('[data-guide-course="move"]').evaluate('e=>e.classList.contains("is-done")')
    click('#guideCatalog .mg-brand'); home()
    print('PASS 关键帧课、错误数值不通过、重练、完成标记', flush=True)
    begin('n-audio'); click('#echoNormal [data-open="media-Audio"]'); step(2)
    find('#enFilter').select_option('BGM'); step(3); assert ev('()=>MWEcho.state.filter==="BGM"')
    find('#enFilter').select_option('Audio'); step('done'); back()
    print('PASS 普通模式音频类型筛选课', flush=True)
    begin('pair'); click('.dock-tab[data-dock=code]'); step(2); fill(); step(3)
    assert ev("()=>MW.S.tl.segments.find(s=>s.line===1).scene.sprites.map(p=>p.name).sort().join(',')") == ','.join(sorted(['小白','小黑']))
    click('.dock-tab[data-dock=script]'); step('done'); back()
    print('PASS 同框课实际编译', flush=True)
    ev("()=>{localStorage.setItem('mw.avgView','json');localStorage.setItem('mw.avgLayout','basic')}")
    begin('position'); find('#avgInspector .pos-sec').wait_for(); snapshot(page, 'guidecenter-avg')
    click('#avgInspector .pos-cell[data-pos-dist=near][data-pos-key=cright]'); step(2)
    click('#avgInspector [data-pos-reset]'); step('done'); back()
    assert ev("()=>[localStorage.getItem('mw.avgView'),localStorage.getItem('mw.avgLayout')]") == ['json','basic']
    print('PASS AVG 站位与基准、练习结束恢复布局', flush=True)
    begin('n-audio-use'); click('#echoNormal [data-open="media-Audio"]'); step(2)
    click('#echoNormal .en-card[title="音效_门"]'); step(3)
    find('#enProps [data-audio-magic="mode"]').select_option('beat'); step('done'); back()
    print('PASS 普通模式音效用途课', flush=True)
    zoom=ev('()=>MW.Timeline.zoom')
    begin('audio'); click('#tlModeSeg [data-tl=pro]'); step(2)
    voice='#tlLanes [data-lane=voice] .clip[data-line="1"]'; click(voice); step(3); snapshot(page, 'guidecenter-voice')
    press('Delete'); step(4); assert ev('()=>!MW.S.tl.audio.some(a=>a.voice)&&MW.S.tl.audio.length===1')
    click('#undoBtn'); step('done'); assert find(voice).count()==1; back()
    assert ev('()=>MW.Timeline.zoom')==zoom
    print('PASS 只删配音、音效保留、一次撤销', flush=True)
    begin('layer-filter'); fill(); step(2); snapshot(page, 'guidecenter-filter')
    click('#cmTracks [data-cm="clearTlFilter"]'); step('done')
    assert ev('()=>!document.querySelector("#cmTlFilter").value&&document.querySelectorAll("#cmTracks .cm-layer-row").length>=3'); back()
    print('PASS 图层筛选与一键清除课', flush=True)
    begin('export-preset'); click('#exportBtn'); step(2); click('#modalRoot.open [data-exp-preset="pr"]'); step(3)
    click('#modalRoot.open [data-exp-preset="bilibili"]'); step(4)
    click('#modalRoot.open [data-exp-preset="share"]'); assert ev('()=>!!document.querySelector("#modalRoot.open .export-card[data-fmt=\\"pack\\"].active")'); step('done'); back()
    print('PASS 导出场景预设课（含便携工程）', flush=True)
    begin('move-two-keys'); click('#cmRack [data-cm="hubQuick:duet"]'); step(2); click('#cmControls [data-cm=goProps]'); step(3)
    find('#cmFrame').fill('24'); press('Enter'); step(4); fill(); step(5)
    find('#cmFrame').fill('48'); press('Enter'); step(6); fill(); step('done')
    assert ev('()=>{const l=MW.Composer.layer;return l.keys.some(k=>k.t===24&&k.x===960)&&l.keys.some(k=>k.t===48&&k.x===1200)&&MW.SceneEngine.pose(l,24).x===960&&MW.SceneEngine.pose(l,48).x===1200}')
    back()
    print('PASS 两段位置关键帧进阶课', flush=True)
    begin('battle-log')
    assert find('#btDatabase #btCreate').is_visible() and not ev('()=>MW.BattleWorkspace.started')
    assert ev("()=>MW.S.mode==='battle'&&!MW.Composer.active&&!document.querySelector('#modalRoot.open')")
    click('#btCreate'); step(2)
    click('[data-bt="lineup"]'); step(3)
    click('#btMap [data-bt-cell=B4]'); step(4); click('#btMap [data-bt-cell=F2]'); step(5)
    click('[data-bt="start"]'); step(6)
    click('#btMap [data-unit="1"]'); step(7); click('#btMap [data-unit="2"]'); step(8); click('[data-bt="attack"]'); step(9)
    find('#btDamage').fill('25'); step(10); click('[data-bt="save"]'); step(11)
    assert 'HP 75' in find('[data-bt-row="1"]').inner_text()
    click('[data-bt="row:1"]'); step(12); find('#btDamage').fill('36'); step(13); click('[data-bt="edit"]'); step('done')
    assert find('[data-bt-row]').count()==1 and 'HP 64' in find('[data-bt-row="1"]').inner_text(); back()
    print('PASS 新建战斗剧本、B4/F2 手动布阵、日志录入、回改与 HP 重算课', flush=True)
    begin('review-range'); click('#tlLanes [data-lane="main"] .clip[data-line="1"]'); step(2); press('x'); step('done')
    assert ev('()=>document.querySelector("#tlReview").hasAttribute("data-range")&&!!document.querySelector("#tlRuler .tl-review-band")'); back()
    print('PASS X 键复看范围课', flush=True)
    begin('avg-source'); click('#avgBlocks [data-view="text"]'); step(2)
    find('#avgBlocks [data-avg-raw="3"]').fill('<background>:bg_hall'); press('Enter'); step(3)
    click('#avgBlocks [data-view="card"]'); step('done')
    assert ev('()=>MW.getLine(3).trim()==="<background>:bg_hall"&&!!document.querySelector("#avgBlocks .avg-blk")'); back()
    print('PASS AVG 源码写回与卡片确认课', flush=True)
    assert ev('()=>JSON.parse(localStorage.getItem("mw.guide.completed.v1")).length') == 12
    click('#guideCatalog [data-guide-volume="courses"]'); volume('courses')
    assert len(find('.mg-course-card.is-done').all()) == 12
    snapshot(page, 'guidecenter-all-done')
    click('#guideCatalog .mg-brand'); home()
    # Free practice still works from docs center and adds no project.
    click('#guidePractice'); wait('()=>MW.Atelier.practicing&&!!MW.Composer.doc&&!MW.S.ui.compileBusy'); idle(page)
    click('#swExercise'); click('#swDiscard'); wait('()=>MW.Home.active&&!MW.Atelier.practicing')
    assert ev('async()=>JSON.stringify(await MW.api.projects())') == original
    print('PASS 自由练习副本退出，不新增工程', flush=True)
    # Standalone onboarding invoked with an unsaved project keeps its identity and independent workspace.
    ev("()=>localStorage.setItem('mw.autosave','off')")
    page.goto(url+'?mode=pro', wait_until='domcontentloaded'); wait('()=>MW.S.tl?.segments?.length>0&&!MW.S.ui.saving&&!MW.S.ui.compileBusy'); idle(page)
    ev("""async()=>{
      MW.Dialogs.close();MW.selectLine(8,{seek:true});await MW.setMode('stage');await MW.Composer.run('hubQuick:duet');
      if(MW.Perf.pending)await MW.Perf.pending;
      if(MW.Composer.pending)await MW.Composer.pending;
      MW.S.ui.dirty=true;window.beforeGuide={doc:MW.S.doc,raw:MW.S.doc.rgl,history:MW.S.undo,draft:MW.SceneEngine.encode(MW.Composer.doc),ws:MW.EditWorkspace.ensure()};
      await MW.Atelier.practiceStart();
    }""")
    click('#swExercise'); click('#swDiscard'); wait("()=>!MW.Atelier.practicing&&MW.Composer.active&&document.body.dataset.cmPage==='edit'"); idle(page)
    assert ev("""()=>{const b=window.beforeGuide;return b.doc===MW.S.doc&&b.raw===MW.S.doc.rgl&&b.history===MW.S.undo&&MW.S.ui.dirty&&b.ws===MW.EditWorkspace.state()&&b.draft===MW.SceneEngine.encode(MW.Composer.doc)}""")
    assert ev("()=>MW.ModeMemory.get('pro')?.line===8")
    print('PASS 原稿、撤销、独立编排、演出草稿恢复', flush=True)


if __name__ == '__main__': run(guide)
