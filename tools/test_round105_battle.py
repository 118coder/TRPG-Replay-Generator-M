"""Battle deployment, persistence and editing. Always run on a disposable project."""
import test_round92_layout as layout


def exercise(page, url):
    q, ev, wait, key = page.locator, page.evaluate, page.wait_for_function, page.keyboard.press
    def cmd(k): q(f'[data-bt="{k}"]').click()
    def tool(k): q(f'[data-tool="{k}"]').click()
    def cell(k): q(f'#btMap [data-bt-cell="{k}"]').click()
    def at(actor): return q(f'#btMap [data-unit="{actor}"]').get_attribute('data-bt-cell')
    def units(): return q('#btMap [data-unit]').count()
    def shot(name):
        page.mouse.move(6, 6);layout.snapshot(page,name)
    def size(w,h):
        page.set_viewport_size(dict(width=w,height=h));layout.idle(page,140)
        assert ev('''()=>[...document.querySelectorAll('#btWorkspace,#btDrawer,#btForm,.bt-lineup,.bt-role,#btToolbar')]
          .every(el=>el.scrollWidth<=el.clientWidth+2)'''),w
        assert q('[data-bt=start]').evaluate('''el=>{const b=el.getBoundingClientRect();return el.contains(document.elementFromPoint(b.x+b.width/2,b.y+b.height/2))}'''),w
    def page_is(name):
        wait('(n)=>document.querySelector("#battleEditor")?.getAttribute("data-page")===n',arg=name,timeout=3000)
    def selected(i): assert q(f'[data-bt="place:{i}"]').get_attribute('aria-pressed')=='true'
    def new():
        q('#btNew').click();q('dialog.cm-review-dialog[open] [data-review-ok]').click();page_is('home')
    page.add_init_script("localStorage.setItem('mw.autosave','off')")
    page.goto(url+'?mode=battle&skin=echo&theme=light',wait_until='domcontentloaded')
    q('#btCreate').wait_for();wait('()=>!!MW.S.tl&&!MW.S.ui.compileBusy')
    raw=ev('''()=>{
      const {BattleDocument:B}=MW.Features.Composer,{cast,skills}=B.blank();cast[0].x=cast[1].x=99;
      MW.EditWorkspace.ensure().battleLibrary={cast,skills};MW.BattleWorkspace.enter();
      const rules=MW.Rules,observe=result=>{window.projected=result.figures.map(f=>[f.index,...f.tile]);return result};
      MW.Rules={...rules,
        battleFrame:req=>observe(rules.battleFrame(req)),
        call(op,req){const result=rules.call(op,req);return op==='battle.frame'?observe(result):result;}};
      return MW.S.doc.rgl;
    }''')
    cmd('item:0');assert not q('#btTile').count() and '起始格' not in q('#btForm').inner_text()
    assert ev('()=>MW.EditWorkspace.battleLibrary.cast[0].x===99&&!MW.hasUnsavedDocChanges()')
    cmd('add');q('#btPortraitPicker [data-bt-picture]').first.click();q('#btName').fill('后援');q('#btName').blur()
    cards=ev('()=>MW.EditWorkspace.battleLibrary');assert all('x' not in c and 'z' not in c for c in cards['cast'])
    q('#btCreate').click();page_is('home');assert '待放置' in q('#btRoster').inner_text() and ev('()=>window.projected')==[]
    cmd('cards');cmd('item:1');assert not q('#btTile').count();cmd('doneCards');page_is('lineup')
    start=q('[data-bt=start]');assert start.is_disabled() and units()==0 and not ev('()=>MW.BattleWorkspace.unsaved')
    assert not q('#btHistory').is_visible() and not q('[data-bt-on]').count()
    selected(1);shot('01-empty');cell('F2');assert units()==1 and at(1)=='F2' and start.is_disabled();selected(2)
    assert ev('()=>window.projected')==[[0,2,-1]]
    cmd('place:3');cell('F2');selected(1);assert units()==1  # occupied: reselect, never replace or stack
    cell('D3');assert at(1)=='D3';selected(2);key('Backspace');assert at(1)=='F2';key('Control+y');assert at(1)=='D3'
    key('Control+z');assert at(1)=='F2';cell('F2');cmd('recall');assert units()==0;key('Backspace');assert at(1)=='F2'
    assert ev('()=>MW.BattleWorkspace.unsaved');cmd('home');assert 'F2' in q('#btRoster').inner_text()
    cmd('database');q('#btContinue').click();cmd('lineup');selected(2);assert at(1)=='F2'
    q('#modeSwitch [data-mode=normal]').click();key('5');page_is('lineup');assert at(1)=='F2';selected(2)
    q('#btNew').click();q('dialog.cm-review-dialog[open] [value=no]').click();assert at(1)=='F2'
    cmd('manage');cmd('item:2');q('#btName').fill('候场角色');q('#btName').blur();cmd('doneCards');assert at(1)=='F2'
    cell('A1');assert units()==2 and at(2)=='A1' and start.is_enabled();selected(3)
    assert not q('[data-bt-row]').count() and ev('()=>MW.S.doc.rgl')==raw
    assert ev('()=>window.projected.sort()')==[[0,2,-1],[1,-3,-2]]
    for w,h in [(1600,900),(1024,680),(720,690),(1280,720)]:
        size(w,h);shot('02-ready-'+str(w))
    size(1600,900);cmd('start');page_is('play');assert units()==2 and at(1)=='F2' and at(2)=='A1'
    assert q('#btPost').is_disabled() and not q('[data-bt-row]').count()
    q('#btUndo').click();page_is('lineup');assert at(1)=='F2' and at(2)=='A1';q('#btRedo').click();page_is('play')
    assert ev('()=>MW.EditWorkspace.battleLibrary')==cards
    print('PASS 旧卡库兼容、空场、摆放/改位/收回、三种撤销与重做、卡库与切模式保留、四种窗口、候场不占格且不写日志',flush=True)
    cell('F2');cell('E2');cell('A1');cmd('attack');q('#btDamage').fill('27');cmd('save');assert q('[data-bt-row]').count()==2
    cmd('lineup');assert at(1)=='F2' and q('[data-bt="place:1"]').is_disabled() and q('[data-bt="place:2"]').is_disabled()
    selected(3);cell('E2');cmd('start');page_is('lineup');assert q('#btStatus.bt-error').is_visible() and at(3)=='E2'
    key('Backspace');cmd('start');page_is('play');assert at(1)=='E2' and at(2)=='A1' and units()==2
    assert q('[data-bt-row]').count()==2 and 'HP 73' in q('[data-bt-row="2"]').inner_text()
    q('#btPost').click();q('dialog.cm-review-dialog[open] [data-review-ok]').click()
    wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    restored=ev(r'''async()=>{
      const n=MW.S.selection.line,copy=structuredClone(MW.S.doc);copy.meta.name='Deployment105';
      await MW.api.save('Deployment105',copy);const project=await MW.api.load('Deployment105');
      const scene=MW.SceneEngine.decode(project.doc.rgl.split('\n')[n-1]);
      const log=scene.layers.find(l=>l.extra?.battleLog).extra.battleLog,plan=MW.BattleScene.compile(log,scene.fps);
      return [log.lineup,log.cast.map(a=>[a.x,a.z]),log.moves.map(m=>m.kind),plan.tiles,plan.hp,scene.markers.length];
    }''')
    assert restored[0]==[1,2] and restored[1][:2]==[[2,-1],[-3,-2]] and len(set(map(tuple,restored[1])))==3,restored
    assert restored[2]==['walk','attack'] and restored[3][:2]==[[1,-1],[-3,-2]] and restored[4:]==[[100,73,100],2],restored
    ev('async()=>await MW.Composer.editTimeline(MW.S.selection.line)');wait("()=>document.body.dataset.cmPage==='edit'&&!!MW.Composer.linkedLine")
    q('#cmControls [data-cm=openBattle]').click();page_is('play');assert at(1)=='E2' and units()==2 and q('[data-bt-row]').count()==2
    cmd('lineup');assert at(1)=='F2' and at(2)=='A1';cmd('start');assert at(1)=='E2' and not ev('()=>MW.BattleWorkspace.unsaved')
    print('PASS 候场占用旧路线时拒绝提交，保存重读和原层回改保留开场/终点、两项行动、HP、标记',restored,flush=True)
    q('#btNew').click();cmd('lineup');assert units()==0
    cmd('map');q('#btCols').fill('20');q('#btRows').fill('20');tool('apply');cell('T20');assert at(1)=='T20'
    pos='()=>{const e=document.querySelector(".bt-map-scroll");return [e.scrollLeft,e.scrollTop]}'
    old=ev(pos);assert min(old)>0;cell('S19');assert ev(pos)==old
    cmd('map');assert q('#btTerrain span').count()==2;q('#btCols').fill('5');q('#btRows').fill('5')
    assert '场下' in q('#btTool footer').inner_text() and not q('#btTerrain span').count();tool('apply')
    assert units()==0 and start.is_disabled();q('#btUndo').click();assert at(1)=='T20' and at(2)=='S19'
    q('#btRedo').click();cell('C2');cell('B5');cmd('start');assert at(1)=='C2' and at(2)=='B5'
    new();cmd('script');q('#btCode').fill('【小黑:攻击=小白,星环,40】');tool('apply');page_is('lineup')
    assert units()==0 and start.is_disabled();cmd('place:3');cell('D5');cmd('place:1');cell('B3');assert start.is_disabled()
    selected(2);cell('G2');cmd('start');assert at(1)=='B3' and at(2)=='G2' and 'HP 60' in q('[data-bt-row="1"]').inner_text()
    print('PASS 20×20 边缘摆棋、缩图回收越界角色与撤销、先写剧本再布阵、缺少引用角色时不能开打',flush=True)

    # The third actor's old placeholder A1 must not block a real script or its quick-insert menu.
    new();cmd('lineup');cell('A2');cell('B2');cmd('home');cmd('script')
    q('[data-choose-cell]').click();assert 'A1' in q('.bt-neighbours button').all_inner_texts()
    q('#btCode').fill('【小白:移动=(1,1)】');tool('appearance');tool('cancel');tool('apply');page_is('lineup')
    cell('A2');cell('C3');cmd('start');assert q('#btStatus.bt-error').is_visible()
    cmd('home');cmd('script');assert '(1,1)' in q('#btCode').input_value()
    q('#btCode').fill('【小白:移动=(4,3)】');tool('apply');cmd('start');page_is('play')
    assert at(1)=='D3' and at(2)=='B2' and units()==2 and q('[data-bt-row]').count()==1
    new();cmd('lineup');cmd('place:3');cell('D2');cmd('manage');cmd('item:2');cmd('remove');cmd('doneCards')
    assert units()==0;key('Control+z');assert at(3)=='D2';key('Control+y');assert units()==0
    cmd('manage');cmd('add');q('#btPortraitPicker [data-bt-picture]').first.click();cmd('doneCards');assert units()==0
    print('PASS 候场不阻塞手写路线，换位置后可按新站位修正走位，删除/撤销/同编号重建不串位',flush=True)


if __name__=='__main__':layout.run(exercise)
