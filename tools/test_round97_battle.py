"""Map alignment, grid catalog and multilingual scripts on the real standalone workspace."""
import base64
from test_round92_layout import run, idle, snapshot


def exercise(page, url):
    el, ev, wait = page.locator, page.evaluate, page.wait_for_function
    def click(s): el(s).click()
    def action(key): click(f'[data-bt="{key}"]')
    def tool(key): click(f'[data-tool="{key}"]')
    def tab(key): click(f'#modeSwitch [data-mode="{key}"]')
    def check_layout():
        result=ev('''()=>{const root=document.querySelector('#battleEditor');const over=[...root.querySelectorAll('#btTool header,#btTool aside,#btToolbar,#btDrawer,#btForm,#btLibrary,.bt-items,#btFooter')].filter(el=>el.offsetWidth>0&&el.scrollWidth>el.clientWidth+2).map(el=>el.id||el.className||el.tagName);return [root.scrollWidth-root.clientWidth,over]}''')
        assert result==[0,[]],result
    page.goto(url+'?mode=battle&tauri=1',wait_until='domcontentloaded')
    page.locator('#btCreate').click()
    el('[data-bt="cards"]').wait_for();idle(page)
    raw=ev('()=>MW.S.doc.rgl');action('cards');assert not el('#btDrawer').is_visible()
    assert el('.bt-card').count()==3
    assert ev("()=>getComputedStyle(document.querySelector('.bt-items')).display==='grid'")
    action('item:1');assert el('#btName').input_value()=='小黑'
    el('#btHp').fill('145');el('#btHp').blur();assert '145' in el('[data-bt="item:1"]').inner_text()
    page.keyboard.press('Escape');assert not el('#btDrawer').is_visible()
    action('item:0');assert el('#btName').input_value()=='小白';action('closeCard')
    click('[data-bt-tab="skills"]');assert not el('#btDrawer').is_visible();action('item:0')
    assert el('#btName').input_value()=='弧光斩';check_layout();snapshot(page,'skill-drawer');action('closeCard')
    click('[data-bt-tab="cast"]');snapshot(page,'cards-grid');action('item:1');snapshot(page,'cards-drawer');action('home')
    print('PASS 卡片网格、点开右侧编辑、同步与关闭',flush=True)
    action('script');tool('map');el('#btCols').fill('0');assert el('[data-tool=apply]').is_disabled()
    el('#btCols').fill('9');el('#btRows').fill('6')
    # Original test artwork: a river, bridge, trails and trees. No private files.
    data=ev('''()=>{const c=document.createElement('canvas');c.width=900;c.height=600;const g=c.getContext('2d');
      g.fillStyle='#507763';g.fillRect(0,0,900,600);
      function curve(x,w,color){g.lineWidth=w;g.strokeStyle=color;g.beginPath();g.moveTo(x,-30);g.bezierCurveTo(x+185,220,x-184,345,x+24,670);g.stroke()}
      for(let i=0;i<380;i++){g.fillStyle=i%2?'#61816a':'#668970';g.fillRect((i*337)%900,(i*i*7)%600,7+i%24,2+i%7)}
      g.strokeStyle='#bcac7f';g.lineWidth=75;g.beginPath();g.moveTo(-10,415);g.bezierCurveTo(360,275,558,337,920,119);g.stroke();
      curve(452,184,'#c9bd90');curve(452,154,'#2a6b77');curve(452,125,'#418b9f');curve(462,7,'#83c7c4');
      for(let i=0;i<15;i++){g.fillStyle=i%2?'#815b3b':'#987247';g.fillRect(348+i*14,245,14,108)}
      for(const y of [244,345]){g.fillStyle='#e7b778';g.fillRect(340,y,224,8)}
      for(const [x,y] of [[50,50],[88,94],[144,43],[272,178],[756,390],[823,357],[726,463],[602,520],[221,480],[794,60],[830,544]]){
        for(const [dy,col] of [[13,'#203f38'],[0,'#285745'],[-12,'#367957']]){g.fillStyle=col;g.beginPath();g.arc(x,y+dy,38,0,2*Math.PI);g.fill()}}
      return c.toDataURL().split(',')[1]}''')
    el('#btMapFile').set_input_files({'name':'river.png','mimeType':'image/png','buffer':base64.b64decode(data)})
    wait("()=>document.querySelector('#btTerrain img')?.naturalWidth>0")
    tool('fit');assert el('[data-grid=width]').input_value()=='100'
    rect=el('#btTerrain').bounding_box();x,y=rect['x']+110,rect['y']+80
    page.mouse.move(x,y);page.mouse.down();page.mouse.move(x+rect['width']*.05,y-rect['height']*.04,steps=3);page.mouse.up()
    assert el('[data-grid=dx]').input_value()=='5' and el('[data-grid=dy]').input_value()=='-4'
    for key,n in [('width',115),('height',110),('lines',38)]:
        el(f'[data-grid={key}]').fill(str(n))
    tab('pro');tab('battle');assert el('#btCols').input_value()=='9';snapshot(page,'map-top');check_layout()
    tool('toggleView');idle(page,380);snapshot(page,'map-lens');check_layout();tool('apply')
    tool('cancel');action('lineup');assert el('[data-bt-cell]').count()==54 and not el('[data-unit]').count()
    assert el('.bt-grid img.bt-ground').count()==1;click('#btUndo');assert el('[data-bt-cell]').count()==35;click('#btRedo');assert el('[data-bt-cell]').count()==54
    click('[data-bt-cell=B4]');click('[data-bt-cell=F2]');snapshot(page,'map-deployed');action('start')
    print('PASS 自定义 9×6 地图、对齐、撤销重做、切模式保留',flush=True)
    action('script');code=el('#btCode')
    text='【小黑:移动=（1,5）】\n[小白:say="轮到我了！; いくよ！ 😃";seconds=1.2]\n【小白：攻撃＝小黑，弧光斩，25；カメラ=旋回】\n【小黑:互動=小白,鞠躬】'
    code.fill(text+'\n\n【小白:移动=(11,1)】');tool('apply');assert '第 6 行' in el('#btTool footer').inner_text();assert ev('()=>MW.S.doc.rgl')==raw
    assert ev('()=>getSelection().toString().includes("11,1")||document.querySelector("#btCode").selectionStart>0')
    code.fill(text);tab('normal');tab('battle');assert code.input_value()==text
    tool('check');assert '第 1 行' in el('#btTool footer').inner_text() and code.input_value()==text
    tool('apply');assert code.is_visible() and code.input_value()==text and not el('[data-bt-row]').count()
    tool('expand');assert '>' in code.input_value() and code.input_value().splitlines()[1:]==text.splitlines()[1:]
    tool('check');assert '4 条行动' in el('#btTool footer').inner_text();snapshot(page,'battle-code')
    for lang,keyword in [('en','move='),('ja','台詞='),('ko','상호작용='),('zh-Hant','攻擊='),('zh','互动=')]:
        el('#btLang').select_option(lang);assert keyword in code.input_value() and '轮到我了！; いくよ！ 😃' in code.input_value()
    # Korean input, switching languages, and errors must use the same action list.
    language=el('#btLang');language.select_option('ko');check_layout()
    assert language.locator('option:checked').inner_text()=='한국어'
    assert ev("()=>localStorage.getItem('mw.battle.lang')")== 'ko'
    valid=code.input_value();assert '카메라=선회' in valid and '상호작용=小白,인사' in valid
    assert '[小白:대사="내 차례야!"]' in el('.bt-snippets').inner_text()
    code.fill('// 주석\n\n[小白:이동=(1,1)]');tool('check');assert '3행:' in el('#btTool footer').inner_text()
    tool('expand');assert '>' in code.input_value() and code.input_value().startswith('// 주석\n\n[小白:이동=')
    code.fill('');click('[data-choose-cell]');el('.bt-neighbours button').first.click();assert code.input_value().startswith('[小白:이동=')
    el('.bt-snippets [data-tool=insert]').last.click();assert code.input_value().endswith('[지도:회전=90]')
    code.fill('// 주석\n'+valid+'\n[지도:회전=0]');idle(page,350)
    assert '미리 보기 유지' in el('#btTool footer').inner_text() and not el('#btRunCode').is_disabled()
    tool('apply');assert '6행:' in el('#btTool footer').inner_text() and not el('[data-bt-row]').count()
    assert code.evaluate('e=>e.value.slice(e.selectionStart,e.selectionEnd)')=='[지도:회전=0]'
    language.select_option('ja');assert language.input_value()=='ko' and '6행:' in el('#btTool footer').inner_text()
    code.fill(valid);tool('check');assert '행동 4개 검사 완료' in el('#btTool footer').inner_text();snapshot(page,'battle-ko')
    tool('apply');assert el('[data-bt-row]').count()==4 and el('[data-bt-cell=A5]').get_attribute('data-unit')=='2'
    assert 'HP 120' in el('[data-bt-row="3"]').inner_text()
    click('#btUndo');assert not el('[data-bt-row]').count();click('#btRedo');assert el('[data-bt-row]').count()==4
    action('row:3');el('#btDamage').fill('35');action('edit');action('script');assert language.input_value()=='ko' and '공격=小黑,弧光斩,35' in code.input_value();language.select_option('zh');tool('cancel')
    action('map');el('#btRows').fill('3');assert el('[data-tool=apply]').is_disabled();tool('cancel');click('dialog.cm-review-dialog[open] [data-review-ok]')
    assert el('[data-bt-cell]').count()==54 and el('[data-bt-row]').count()==4
    print('PASS 用户原句、混合五语、行号、错稿不写入、回译、一次撤销和无效缩图保护',flush=True)
    action('row:3');idle(page,220);snapshot(page,'map-hit')
    for width,height in [(1600,900),(1280,720),(1024,680)]:
        page.set_viewport_size(dict(width=width,height=height));idle(page);check_layout()
        assert el('#btForm').bounding_box()['height']>148
        action('script');check_layout();assert el('#btLang').bounding_box()['width']<=150;tool('cancel');action('map');check_layout();tool('cancel')
    snapshot(page,'map-small');click('#btPost');click('dialog.cm-review-dialog[open] [data-review-ok]');wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    saved=ev('''async()=>{const copy=structuredClone(MW.S.doc);copy.meta.name='MapRoundTrip';await MW.api.save('MapRoundTrip',copy);const r=await MW.api.load('MapRoundTrip');const d=MW.SceneEngine.decode(r.doc.rgl.split('\\n')[MW.S.selection.line-1]);const l=d.layers.find(l=>l.extra?.battleLog).extra.battleLog;const p=MW.BattleScene.compile(l,d.fps);return [l.version,l.map,l.moves.length,p.hp,p.tiles,l.moves[1].text,l.moves[2].shot]}''')
    assert saved[0]==3 and saved[1]['src'].startswith('@texture/') and [saved[1][k] for k in ['cols','rows','width','height','dx','dy','lines']]==[9,6,115,110,5,-4,38],saved
    assert saved[2:]==[4,[100,110],[[-2,1],[-3,2]],'轮到我了！; いくよ！ 😃','orbit'],saved
    print('PASS 地图、站位、HP、对白和镜头保存重读',saved,flush=True)
    tab('battle');click('#btContinue');action('map');el('#btCols').fill('20');el('#btRows').fill('20');tool('apply');assert el('[data-bt-cell]').count()==400;check_layout()
    action('script');code.fill('【小黑:移动=(20,5)】');tool('check');tool('expand');tool('apply');assert el('[data-bt-cell=T5]').get_attribute('data-unit')=='2'
    action('script');el('#btCode').fill('【小黑:移动=(20,5)】\n[小黑:move=(20,6)]');tool('apply');tool('expand');tool('apply');assert el('[data-bt-cell=T6]').get_attribute('data-unit')=='2'
    action('map');tool('clear');tool('apply');assert not el('.bt-grid img.bt-ground').count()
    action('script');el('#btCode').fill('');el('#btWriter').select_option('2');el('[data-tool=insert]').nth(1).click()
    assert '小黑:对白=' in el('#btCode').input_value();tool('apply');assert el('[data-bt-row]').count()==1
    print('PASS 20×20 大棋盘、边缘移动、移除底图、快捷插入',flush=True)


if __name__=='__main__':run(exercise)
