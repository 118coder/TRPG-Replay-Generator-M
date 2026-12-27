"""Battle editor layout, real drags, manual path indicators and long playback in Edge."""
import test_round92_layout as layout


def exercise(page, url):
    q, ev, wait = page.locator, page.evaluate, page.wait_for_function
    def cmd(name): q(f'[data-bt="{name}"]').click()
    def square(key): q(f'[data-bt-cell="{key}"]').click()
    def shot(name):
        page.mouse.move(6, 5)
        layout.snapshot(page, name)
    def fit(w, h):
        page.set_viewport_size(dict(width=w, height=h))
        layout.idle(page, 150)
        bad = ev('''()=>[...document.querySelectorAll('#btDatabase,#battleEditor,#btWorkspace,#btShelf,#btToolbar,#btHistory,#btDrawer,#btForm,#btTool header,.bt-lens,.bt-play,#btFooter')]
          .filter(n=>n.offsetWidth&&n.scrollWidth>n.clientWidth+2).map(n=>[n.id||n.className,n.offsetWidth,n.scrollWidth])''')
        assert not bad, (w, bad)
    def hit(selector):
        assert q(selector).evaluate('''n=>{const r=n.getBoundingClientRect();return n.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))}'''), selector
    def inside(selector):
        return q(selector).evaluate('''n=>{const t=n.getBoundingClientRect(),p=n.closest('.bt-track').getBoundingClientRect();return t.left>=p.left-1&&t.right<=p.right+1}''')
    def colors():
        # Labels, fields and filled buttons must not inherit light-on-light colors from the shell.
        bad = ev(r'''()=>{
          const c=document.createElement('canvas').getContext('2d',{willReadFrequently:true});
          const lum=color=>{
            c.fillStyle=color;c.fillRect(0,0,1,1);
            return [...c.getImageData(0,0,1,1).data].slice(0,3).reduce((sum,v,i)=>{
              const x=v/255;return sum+[.2126,.7152,.0722][i]*(x<=.04045?x/12.92:((x+.055)/1.055)**2.4);
            },0);
          };
          return [...document.querySelectorAll('#battleEditor :is(.input,.select,.btn.primary):enabled')].filter(n=>{
            if(!n.offsetWidth)return false;const s=getComputedStyle(n),a=lum(s.color),b=lum(s.backgroundColor);
            return (Math.max(a,b)+.05)/(Math.min(a,b)+.05)<4.5;
          }).map(n=>n.id||n.textContent);
        }''')
        assert not bad, bad
    def shell():
        # The battle workspace must use the same live skin as the other workspaces.
        diff = ev("""()=>{
          const shell=getComputedStyle(document.documentElement),desk=getComputedStyle(document.querySelector('#battleEditor'));
          return ['--bg-app','--bg-surface','--bg-sunken','--bg-raised','--fg-1','--fg-2','--accent','--accent-ink','--line-1','--r-1','--font-ui']
            .filter(k=>!shell.getPropertyValue(k)||shell.getPropertyValue(k)!==desk.getPropertyValue(k));
        }""")
        assert not diff, diff
    def open_desk(skin, theme):
        page.goto(url+f'?mode=battle&skin={skin}&theme={theme}', wait_until='domcontentloaded')
        q('#btCreate').wait_for(); layout.idle(page);hit('#btCreate')
        assert q('#btDatabase').is_visible() and q('#btDatabase [data-bt-tab]:visible').count()==2
        assert q('#btDatabase .bt-card:not(.bt-add)').count()==2 and q('#btCreate').is_visible()
        assert not q('#battleEditor,#btCanvas,#btRoster,#btHistory,#btMap').count()
        assert not ev('()=>MW.BattleWorkspace.started||MW.BattleWorkspace.unsaved||MW.BattleWorkspace.canUndo||MW.BattleWorkspace.canRedo')
        if skin=='echo' and theme=='light':
            for w,h in [(720,690),(1024,680),(1600,900)]:
                fit(w,h);hit('#btCreate');shot('create-'+str(w))
        q('#btCreate').click(); q('.bt-door').first.wait_for(); layout.idle(page)
        assert ev('()=>MW.BattleWorkspace.started&&!MW.BattleWorkspace.unsaved')
        assert ev('()=>[document.documentElement.dataset.skin,document.documentElement.dataset.theme]')==[skin,theme]
        shell()
        assert q('#battleEditor .bt-door:visible').count()==3 and q('[data-bt=database]').is_visible()
        rows=q('#btRoster tbody tr')
        assert rows.count()==2 and '小白' in rows.first.inner_text() and '待放置' in rows.last.inner_text()
        assert '弧光斩' in rows.first.inner_text() and '等待布阵' in q('#btPosition').inner_text()
        assert ev("""async()=>{
          const images=[...document.querySelectorAll('#btRoster img')];await Promise.all(images.map(n=>n.decode()));
          return images.length===2&&images.every(n=>n.naturalWidth>0);
        }""")
        assert q('#btCanvas').evaluate("""n=>{
          const ctx=n.getContext('2d'),r=n.getBoundingClientRect();
          return r.width>240&&Math.abs(r.width/r.height-16/9)<.01&&ctx.getImageData(10,10,1,1).data[3]===255;
        }""")
    def order(): return q('[data-bt-row]').evaluate_all('(nodes)=>nodes.map(n=>+n.dataset.btRow)')
    def drag(a,b):
        src,dest = [q(f'[data-bt="row:{i}"]') for i in (a,b)]
        w=dest.bounding_box()['width']
        src.drag_to(dest,target_position={'x':w-14,'y':38})
    def script(text):
        cmd('script');q('#btCode').fill(text);q('[data-tool=apply]').click()
        q('#btMap').wait_for()
    for skin,theme in [('studio','light'),('macos','light'),('echo','dark')]:
        open_desk(skin,theme);fit(1024,680);cmd('cards');cmd('item:1');colors()
        cmd('doneCards');square('B4');square('F2');cmd('start');square('B4');square('F2');cmd('attack');colors();hit('#btDamage')
        if theme=='dark': shot('dark-1024')
        q('#btDamage').fill('37')
        for target in ['dark' if theme=='light' else 'light',theme]:
            ev('(v)=>MW.Skin.setTheme(v)',target); layout.idle(page,180)
            assert ev('()=>document.documentElement.dataset.theme')==target
            shell(); colors(); hit('#btDamage'); assert q('#btDamage').input_value()=='37'
            shot(skin+'-'+target+'-form')
        # No rehearsal is persisted in this isolated project.
        cmd('back');cmd('home')
    open_desk('echo','light');raw=ev('()=>MW.S.doc.rgl')
    for w,h in [(720,690),(800,700),(1024,680),(1280,720),(1600,900),(1920,1080)]:
        fit(w,h)
        for route in ['cards','script','lineup']: hit(f'.bt-door[data-bt={route}]')
        shot('title-'+str(w))
    fit(1600,900);shot('title')
    for tool in ['script','appearance','map']:
        cmd('script')
        if tool!='script': q(f'[data-tool={tool}]').click()
        for w,h in [(800,700),(1024,680),(1600,900)]:
            fit(w,h)
            assert not q('#btWorkspace').is_visible() and q('#btTool').is_visible()
            assert q('#btTool').bounding_box()['height']>=q('#battleEditor').bounding_box()['height']-1
        q('[data-tool=cancel]').click()
        if tool!='script': q('[data-tool=cancel]').click()
        assert q('.bt-start').is_visible()
    cmd('cards');cmd('item:1');colors();shot('inspector')
    cmd('doneCards');hit('[data-bt=start]')
    for w,h in [(1024,680),(1600,900)]:
        fit(w,h)
        assert q('.bt-role .bt-faction').evaluate_all('''els=>els.length===2&&els.every(n=>{
            const a=n.getBoundingClientRect(), b=n.closest('.bt-role').getBoundingClientRect();
            return n.scrollHeight<=n.clientHeight+1&&a.height>=16&&a.bottom<=b.bottom;
        })''')
    shot('lineup');square('B4');square('F2');hit('[data-bt=start]');shot('deployed');cmd('start')
    for w,h in [(1920,1080),(1280,720),(1024,680),(1600,900)]:
        fit(w,h)
        for key in ['#btCanvas','#btFocus','#btHud','[data-bt=script]','[data-bt=appearance]','[data-bt-cell=B4]','[data-bt-cell=F2]']:
            hit(key)
        c,side,rail=[q(key).bounding_box() for key in ('#btCanvas','#btDrawer','#btHistory')]
        assert abs(c['width']/c['height']-16/9)<.01 and c['width']>w*.55, (w,c)
        assert c['x']+c['width']<=side['x']+1 and c['y']+c['height']<=rail['y']+1
        print('viewport',w,h,'preview',round(c['width']),round(c['height']),flush=True)
    shot('standby');square('B4');square('C4');square('D4');square('D3');square('E3');square('E2')
    page.keyboard.press('Backspace');assert q('.bt-route path').count()==4
    assert q('.bt-trail').inner_text()=='B4 → C4 → D4 → D3 → E3'
    hit('[data-bt-cell=E2]');square('F2');layout.idle(page,650);shot('path')
    cmd('attack');q('#btDamage').fill('36');before=q('#btCanvas').bounding_box()
    q('#btFocus').click();assert not q('#btDrawer').is_visible() and not q('#btLog').is_visible()
    assert q('#btCanvas').bounding_box()['width']>before['width']+100
    shot('focus');page.keyboard.press('Escape');assert q('#btDamage').input_value()=='36';cmd('save')
    assert order()==[1,2] and 'HP 64' in q('[data-bt-row="2"]').inner_text()
    cmd('row:2');colors();shot('hit');assert q('#btDamage').input_value()=='36'
    cmd('home'); rows=q('#btRoster tbody tr'); assert '64 / 100' in rows.last.inner_text()
    assert 'E3' in rows.first.inner_text() and '2 步' in q('.bt-info').inner_text()
    assert '下一步站位' in q('#btPosition').inner_text();shot('home-updated')
    cmd('lineup');cmd('start'); assert order()==[1,2] and ev('()=>MW.S.doc.rgl')==raw
    print('PASS three live skins, workspace overview, direct board route, focus and Esc preserve an unrecorded attack',flush=True)
    script('【小白:对白="出发"】\n【小白:移动=(3,4)】\n【小白:移动=(4,4)】\n【小黑:对白="换我";回合=2】')
    assert order()==[1,2,3,4],order()
    drag(1,2);assert order()==[2,1,3,4],order()
    cmd('script');assert '移动=' in q('#btCode').input_value().splitlines()[0];q('[data-tool=cancel]').click()
    q('#btUndo').click();assert order()==[1,2,3,4];q('#btRedo').click();assert order()==[2,1,3,4]
    drag(1,4);assert order()==[2,1,3,4]
    drag(2,3);assert order()==[2,1,3,4] and q('#btStatus.bt-error').is_visible()
    cmd('row:1');q('#btText').fill('未提交');drag(1,3)
    assert order()==[2,1,3,4] and q('#btText').input_value()=='未提交' and q('#btReset').is_visible()
    cmd('reset');print('PASS drag reorder + undo/redo, reject cross-turn, invalid route and dirty form',flush=True)
    fit(1024,680)
    script('\n'.join(f'【小白:对白="动作 {i}";回合={1+i//4};秒=1】' for i in range(160)))
    assert len(order())==160
    layout.idle(page);assert inside('.bt-line.is-playing') and q('.bt-line.is-playing').get_attribute('data-bt-row')=='160'
    q('#btSeek').fill('0');assert inside('[data-bt-row="1"]');q('[data-bt="row:1"]').focus()
    page.keyboard.press('End');assert inside('[data-bt-row="160"]')
    page.keyboard.press('ArrowLeft');page.keyboard.press('Enter');assert q('#btText').input_value()=='动作 158'
    assert inside('.bt-line.editing') and q('.bt-line.editing').get_attribute('data-bt-row')=='159'
    q('.bt-track').hover();old=q('.bt-track').evaluate('n=>n.scrollLeft');page.mouse.wheel(0,-500)
    wait('v=>document.querySelector(".bt-track").scrollLeft<v',arg=old)
    cmd('replay:159');wait('()=>document.getElementById("btPlay").textContent==="播放全部"');shot('long-log')
    assert ev('()=>MW.S.doc.rgl')==raw
    fit(800,700);c=q('#btCanvas').bounding_box();assert abs(c['width']/c['height']-16/9)<.01,c
    print('PASS 160 clips, local wheel, keyboard, seek and replay; main script untouched',flush=True)


if __name__=='__main__': layout.run(exercise)
