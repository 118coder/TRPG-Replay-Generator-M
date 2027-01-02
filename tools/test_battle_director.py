"""Real input in an isolated battle. Check what was *not* published as well as the rendered result."""
import test_round92_layout as layout


def battle_director(page, url):
    q, key, ev, wait = page.locator, page.keyboard.press, page.evaluate, page.wait_for_function
    page.add_init_script("localStorage.setItem('mw.autosave','off')")
    page.goto(url + '?mode=battle&skin=studio&theme=dark&tauri=1', wait_until='domcontentloaded')
    wait('()=>window.MW?.Rules?.ready && MW.S.doc && !MW.S.ui.compileBusy')
    raw = ev('()=>MW.S.doc.rgl')

    def cmd(name):
        q(f'[data-bt="{name}"]').click()

    def cell(name):
        return q(f'#btMap [data-bt-cell="{name}"]')

    def at(id, name):
        assert cell(name).get_attribute('data-unit') == str(id), (id, name, q('#btForm').inner_text())

    def count(n):
        assert q('[data-bt-row]').count() == n, q('#btLog').inner_text()
        assert ev('()=>MW.S.doc.rgl') == raw

    def hp(before, after):
        wait('text=>document.querySelector("#btForecast strong")?.textContent===text',
             arg=f'HP {before} → {after}')

    def move_to(name):
        rect = cell(name).bounding_box()
        page.mouse.move(rect['x'] + rect['width']/2, rect['y'] + rect['height']/2)

    def stroke(start, *points, cancel=False):
        move_to(start)
        page.mouse.down()
        try:
            for p in points:
                move_to(p)
            if cancel:
                key('Escape')
        finally:
            page.mouse.up()
        assert not q('[data-bt-drop],[data-bt-trace],.bt-drag-source').count()

    def snapshot(name):
        layout.snapshot(page, 'director-' + name)

    q('#btCreate').click()
    cmd('lineup')
    q('[data-bt="place:1"]').drag_to(cell('B4'))
    at(1, 'B4')
    q('[data-bt="place:2"]').drag_to(cell('B4'))
    at(1, 'B4')
    assert q('[data-bt=start]').is_disabled() and '已有角色' in q('#btStatus').inner_text()
    q('[data-bt="place:2"]').drag_to(cell('F2'))
    stroke('B4', 'F2')
    at(1, 'F2')
    at(2, 'B4')
    key('Control+z')
    at(1, 'B4')
    at(2, 'F2')
    key('Control+y')
    at(1, 'F2')
    key('Backspace')
    stroke('F2', 'B4', cancel=True)
    at(1, 'B4')
    at(2, 'F2')
    count(0)
    print('PASS 候场拖入、拒绝挤走已有棋子、原子换位、撤销重做与取消', flush=True)

    cmd('start')
    stroke('B4', 'C3')
    at(1, 'B4')
    assert '斜走' in q('#btStatus').inner_text()
    stroke('B4', 'B2', 'G2')
    at(1, 'B4')
    at(2, 'F2')
    assert not q('.bt-trail').count()
    stroke('B4', 'D4', 'D3', 'B3', 'B4', cancel=True)
    at(1, 'B4')
    assert not q('.bt-trail').count()
    stroke('B4', 'D4', 'D3', 'B3', 'B4', 'C4')
    at(1, 'C4')
    assert q('.bt-trail').inner_text() == 'B4 → C4 → D4 → D3 → C3 → B3 → B4 → C4'
    count(0)
    key('Backspace')
    at(1, 'B4')
    key('Control+y')
    at(1, 'C4')
    cmd('reset')
    grid = q('#btMap .bt-grid')
    grid.focus()
    for k in ['Control+Home','ArrowDown','ArrowDown','ArrowDown','ArrowRight','Enter',
              'ArrowRight','Space','ArrowUp','Enter']:
        key(k)
    at(1, 'C3')
    assert grid.evaluate('n=>n===document.activeElement')
    key('End')
    key('Enter')
    at(1, 'C3')
    assert '不可选' in q('#btStatus').inner_text()
    key('Home')
    assert q('.bt-cursor').get_attribute('data-bt-cell') == 'A3'
    snapshot('route')
    print('PASS 拒绝斜跳和穿人，手绘绕圈、折返、逐格撤销及键盘操作', flush=True)

    cell('F2').click()
    cmd('attack')
    q('#btDamage').fill('180')
    hp(100, 0)
    q('#btDamage').fill('24')
    q('#btShot').select_option('shoulder')
    hp(100, 76)
    q('#btSeconds').fill('1.2')
    before = q('#btSeek').get_attribute('max')
    cmd('audition')
    q('#btTrial').wait_for()
    snapshot('audition')
    count(0)
    assert q('#btSeek').get_attribute('max') == before and q('#btPost').is_disabled()
    key('Escape')
    q('#btTrial').wait_for(state='hidden')
    assert q('#btDamage').input_value() == '24' and q('#btShot').input_value() == 'shoulder'
    count(0)
    cmd('save')
    count(2)
    assert 'HP 76' in q('[data-bt-row="2"]').inner_text()
    r1 = int(q('#btSeek').get_attribute('max'))
    cmd('round')
    cell('C3').click()
    cell('F2').click()
    cmd('attack')
    q('#btDamage').fill('-99')
    hp(76, 100)
    q('#btSeconds').fill('0.6')
    cmd('audition')
    q('#btTrial').wait_for(state='hidden')
    count(2)
    assert int(q('#btSeek').get_attribute('max')) == r1
    cmd('save')
    count(3)
    assert 'HP 100' in q('[data-bt-row="3"]').inner_text()
    cmd('row:2')
    q('#btDamage').fill('30')
    hp(100, 70)
    cmd('audition')
    cmd('stopTrial')
    assert 'HP 76' in q('[data-bt-row="2"]').inner_text()
    cmd('reset')
    print('PASS 实际结算的伤害与治疗预判，组合行动、编辑旧行动和自动结束试演均不写入日志', flush=True)

    for w, h in [(1024,680),(1280,720),(1600,900)]:
        page.set_viewport_size({'width':w,'height':h})
        assert q('#btHistory .bt-play').evaluate('n=>n.scrollWidth<=n.clientWidth+1')
    q('#btRoundSelect').select_option('1')
    assert q('#btSeek').input_value() == '0'
    q('#btPlayRound').click()
    wait('()=>+document.querySelector("#btSeek").value>=2')
    q('#btPlay').click()
    assert q('#btPlay').inner_text() == '继续'
    q('#btPlay').click()
    wait('()=>document.querySelector("#btPlay").textContent==="播放全部"')
    assert int(q('#btSeek').input_value()) == r1
    assert q('#btRoundSelect').input_value() == '1'
    q('#btRoundSelect').select_option('2')
    assert int(q('#btSeek').input_value()) == r1 + 1
    snapshot('round')
    cmd('lineup')
    assert cell('B4').is_disabled() and cell('F2').is_disabled()
    cmd('start')
    count(3)
    print('PASS 按回合定位、单独回放、暂停继续不串回合、已录角色锁定', flush=True)

    # Use the public editor API to seed two real, assigned preset cards. No
    # override of the UI's selection or defaulting logic is involved.
    page.goto(url + '?mode=battle&skin=echo&theme=light&tauri=1',wait_until='domcontentloaded')
    q('#btCreate').wait_for()
    wait('()=>window.MW?.Rules?.ready && MW.S.doc && !MW.S.ui.compileBusy')
    raw=ev('()=>MW.S.doc.rgl')
    presets=ev('''()=>{
      const P=MW.BattlePresets, B=MW.Features.Composer.BattleDocument;
      let cards=B.projectCards();
      const first=P.get('moon'), second=P.get('lotus');
      if(!first||!second)throw Error('请使用含预设的同源 WASM');
      cards=P.prepare(cards,{id:first.id,edit:cards.skills[0].id}).copy;
      cards=P.prepare(cards,{id:second.id,edit:cards.skills[1].id}).copy;
      MW.EditWorkspace.saveBattleLibrary(cards);
      return [first,second].map(p=>[String(p.amount),String(p.ms/1000),p.shot])
    }''')
    def fields():
        return [q(name).input_value() for name in ['#btDamage','#btSeconds','#btShot']]
    q('#btCreate').click()
    cmd('lineup')
    cell('B4').click()
    cell('F2').click()
    cmd('start')
    cell('B4').click()
    cell('F2').click()
    cmd('attack')
    assert fields()==presets[0],(fields(),presets[0])
    q('#btSkill').select_option('2')
    assert fields()==presets[1],(fields(),presets[1])
    q('#btDamage').fill('17')
    q('#btSkill').select_option('1')
    assert fields()==['17',*presets[0][1:]],fields()
    q('#btSeconds').fill('1.7')
    q('#btShot').select_option('first')
    q('#btSkill').select_option('2')
    assert fields()==['17','1.7','first']
    hp(100,83)
    snapshot('preset')
    cmd('save')
    cmd('row:1')
    q('#btSkill').select_option('1')
    assert fields()==['17','1.7','first']
    count(1)
    print('PASS 新动作使用预设建议，逐个保留已手填的值，已有记录不被建议值覆盖',flush=True)


def board_edges(page,url):
    q, key, ev, wait = page.locator, page.keyboard.press, page.evaluate, page.wait_for_function
    page.emulate_media(reduced_motion='reduce')
    page.goto(url + '?mode=battle&skin=studio&theme=light&tauri=1',wait_until='domcontentloaded')
    q('#btCreate').wait_for()
    wait('()=>window.MW?.Rules?.ready && MW.S.doc && !MW.S.ui.compileBusy')
    raw = ev('()=>MW.S.doc.rgl')
    def cmd(name):
        q(f'[data-bt="{name}"]').click()
    def cell(name):
        return q(f'#btMap [data-bt-cell="{name}"]')
    def at(id,name):
        assert cell(name).get_attribute('data-unit')==str(id),(name,q('#btStatus').inner_text())
    def count(n):
        assert q('[data-bt-row]').count()==n
        assert ev('()=>MW.S.doc.rgl')==raw
    def move_to(name):
        rect=cell(name).bounding_box()
        page.mouse.move(rect['x']+rect['width']/2,rect['y']+rect['height']/2)
    def check_tabs(name):
        for width,height in [(720,690),(800,700),(1024,680),(1280,720),(1600,900)]:
            page.set_viewport_size({'width':width,'height':height})
            layout.idle(page,100)
            issues=ev('''()=>[...document.querySelectorAll("#btLibrary,.bt-tabs,#btToolbar,#btForm,.bt-tabs button,.bt-open-presets,.bt-db-actions,.bt-tabs .input")]
                         .filter(n=>n.offsetWidth && n.scrollWidth>n.clientWidth+2).map(n=>[n.id||n.className,n.scrollWidth,n.clientWidth])''')
            assert not issues,(name,width,issues)
            if name in ('db','cards'):
                button=q('[data-bt="presets"]')
                assert button.evaluate('''el=>{const r=el.getBoundingClientRect();
                    return r.width>0 && r.height>0 && el.contains(document.elementFromPoint(r.left+r.width/2,r.top+r.height/2))}''')
        if name in ('db','cards'):
            page.set_viewport_size({'width':720,'height':690})
            cmd('presets')
            q('#modalRoot.open #btPresets canvas').wait_for()
            assert q('#btPresets [data-preset]').count()>=12
            layout.snapshot(page,'director-picker-'+name)
            key('Escape')
            q('#modalRoot.open').wait_for(state='detached')
    check_tabs('db')
    cmd('item:0')
    check_tabs('db-drawer')
    q('#btCreate').click()
    cmd('cards')
    check_tabs('cards')
    cmd('item:0')
    check_tabs('cards-drawer')
    page.set_viewport_size({'width':1024,'height':680})
    cmd('doneCards')
    cmd('map')
    q('#btCols').fill('20')
    q('#btRows').fill('20')
    q('[data-tool=apply]').click()
    cell('A1').click()
    cell('B2').click()
    cmd('start')
    def drag_edge(start,axis,target):
        move_to(start)
        page.mouse.down()
        try:
            x,y=cell(start).evaluate('''(cell,axis)=>{
              const view=cell.closest('.bt-map-scroll'),area=view.getBoundingClientRect(),r=cell.getBoundingClientRect();
              return [axis==='x'?area.left+view.clientWidth-5:r.left+r.width/2,
                      axis==='y'?area.top+view.clientHeight-5:r.top+r.height/2];
            }''',axis)
            page.mouse.move(x,y)
            wait('''axis=>{const n=document.querySelector('.bt-map-scroll');
              return axis==='x'?n.scrollLeft+n.clientWidth>=n.scrollWidth-1:n.scrollTop+n.clientHeight>=n.scrollHeight-1}''',arg=axis)
            wait('''name=>document.querySelector('[data-bt-drop="ok"]')?.dataset.btCell===name''',arg=target)
        finally:
            page.mouse.up()
        at(1,target)
    drag_edge('A1','x','T1')
    drag_edge('T1','y','T20')
    assert q('.bt-trail').inner_text().count('→')==38
    ev('''()=>{for(const col of 'SRQPONMLKJ'){const n=document.querySelector('[data-bt-cell="'+col+'20"]');
         if(!n||n.disabled)throw Error('Unexpected blocked tile '+col);n.click()}}''')
    at(1,'J20')
    cell('J20').scroll_into_view_if_needed()
    cell('J20').drag_to(cell('K20'))
    at(1,'J20')
    assert '48' in q('#btStatus').inner_text()
    assert q('.bt-trail').inner_text().count('→')==48
    key('Backspace')
    at(1,'K20')
    key('Control+z')
    at(1,'L20')
    key('Control+y')
    key('Control+y')
    at(1,'J20')
    layout.snapshot(page,'director-long')
    cmd('round')
    count(1)
    for i in range(5):
        q('#btUndo').click()
    assert cell('G5').count() and not cell('T20').count() and not q('#btMap [data-unit]').count()
    for i in range(5):
        q('#btRedo').click()
    count(1)
    at(1,'J20')
    print('PASS 五种宽度下卡库与本场预设按钮可用，大地图手绘边缘滚动、48 格上限、五次撤销和重做',flush=True)


if __name__=='__main__':
    layout.run(battle_director)
    layout.run(board_edges)
