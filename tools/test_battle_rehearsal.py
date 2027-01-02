"""Restore a detached battle without overwriting the active script or its other source."""
import os
from pathlib import Path

import test_round92_layout as layout


def exercise(page, url):
    q, ev, wait, press = page.locator, page.evaluate, page.wait_for_function, page.keyboard.press
    page.set_default_timeout(16000)
    page.add_init_script("localStorage.setItem('mw.autosave','off')")
    page.goto(url + '?mode=battle&tauri=1', wait_until='domcontentloaded')
    q('#btCreate').wait_for()
    wait('()=>MW.Rules.ready&&!MW.S.ui.compileBusy')
    original = ev('()=>MW.S.doc.rgl')

    def cmd(name):
        q(f'[data-bt="{name}"]').click()

    def cell(name):
        return q(f'#btMap [data-bt-cell="{name}"]')

    def checkpoint():
        return ev('()=>MW.EditWorkspace.rehearsal')

    def save_reopen():
        assert not ev('()=>MW.BattleWorkspace.unsaved')
        stamp = ev('()=>MW.S.ui.lastSaved')
        press('Control+s')
        wait('prior=>MW.S.ui.lastSaved&&MW.S.ui.lastSaved!==prior&&!MW.S.ui.saving&&!MW.S.ui.dirty',
             arg=stamp)
        name = ev('()=>MW.S.doc.meta.name')
        ev('async name=>{await MW.replaceProject(()=>MW.api.load(name))}', name)
        q('#btDatabase').wait_for()
        assert ev('()=>MW.S.doc.rgl') == original

    def restore():
        q('#btRehearsal').click()
        q('#btRehearsalDialog [value=restore]').click()
        q('#btStash').wait_for()
        assert not ev('()=>MW.BattleWorkspace.unsaved||MW.hasUnsavedDocChanges()')

    assert q('#btRehearsal').is_hidden()
    q('#btCreate').click()
    cmd('lineup')
    cell('B4').click()
    assert ev('()=>MW.BattleWorkspace.unsaved')
    q('#btStash').click()
    assert checkpoint()['setup']['pieces'] == [[1, [-2, 1]]]
    assert ev('()=>MW.hasUnsavedDocChanges()&&!MW.BattleWorkspace.unsaved')
    one = checkpoint()
    save_reopen()
    assert checkpoint() == one
    restore()
    assert cell('B4').get_attribute('data-unit') == '1'
    assert q('#btMap [data-unit]').count() == 1 and q('[data-bt=start]').is_disabled()
    print('PASS partial deployment survived save and reopen, no automatic placement', flush=True)

    cell('F2').click()
    cmd('start')
    for width in (720, 800, 1024, 1280, 1440):
        page.set_viewport_size(dict(width=width, height=810))
        layout.idle(page, 65)
        assert ev("""()=>{const bar=document.querySelector('#btToolbar'),b=bar.querySelector('#btStash');
          const r=b.getBoundingClientRect();return bar.scrollWidth<=bar.clientWidth+2&&
          b.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))}"""), width
    cell('B4').click()
    cell('C4').click()
    q('#btStash').click()
    assert '先确认或取消' in q('#btStatus').inner_text() and checkpoint() == one
    cell('F2').click()
    cmd('attack')
    q('#btDamage').fill('24')
    cmd('save')
    q('#btStash').click()
    q('dialog[open] button[value=no]').click()
    assert checkpoint() == one and ev('()=>MW.BattleWorkspace.unsaved')
    q('#btStash').click()
    q('dialog[open] [data-review-ok]').click()
    wait('()=>!MW.BattleWorkspace.unsaved')
    second = checkpoint()
    assert second['setup'] is None and second != one
    q('#btUndo').click()
    assert ev('()=>MW.BattleWorkspace.unsaved')
    q('#btRedo').click()
    assert not ev('()=>MW.BattleWorkspace.unsaved')
    save_reopen()
    assert checkpoint() == second
    q('#btRehearsal').click()
    q('#btRehearsalDialog button[value=forget]').click()
    q('dialog[open] button[value=no]').click()
    assert checkpoint() == second
    if os.environ.get('MW_REHEARSAL_PROOF'):
        q('#btRehearsal').click()
        q('#btRehearsalDialog').screenshot(path=str(layout.REPORT/'查看暂存.png'))
        press('Escape')
    restore()
    assert 'HP 76' in q('[data-bt-row="2"]').inner_text()
    assert q('#btPost').inner_text() == '转到专业模式'
    assert ev('()=>!MW.Composer.linkedLine&&MW.S.doc.rgl') == original
    print('PASS pending action, replace/cancel, undo/redo, two recorded steps restored as independent copy', flush=True)

    ev("()=>MW.EditWorkspace.switchTo('timeline')")
    q('#btDatabase').wait_for()
    assert not checkpoint() and q('#btRehearsal').is_hidden()
    q('#btCreate').click()
    cmd('lineup')
    cell('A1').click()
    q('#btStash').click()
    third = checkpoint()
    assert third['setup']['pieces'] == [[1, [-3, -2]]]
    save_reopen()
    assert checkpoint() == third
    ev("()=>MW.EditWorkspace.switchTo('script')")
    assert checkpoint() == second
    q('#btRehearsal').click()
    q('#btRehearsalDialog button[value=forget]').click()
    q('dialog[open] [data-review-ok]').click()
    wait('()=>!MW.EditWorkspace.rehearsal')
    assert ev('()=>MW.hasUnsavedDocChanges()')
    save_reopen()
    assert not checkpoint() and q('#btRehearsal').is_hidden()
    ev("()=>MW.EditWorkspace.switchTo('timeline')")
    assert checkpoint() == third
    print('PASS independent script/timeline slots and confirmed removal after two native saves', flush=True)

    checks = ev("""()=>{
      const W=MW.EditWorkspace,R=MW.Features.Composer.BattleRehearsal,row=W.rehearsal;
      const cases=[null,{...row,version:5},{...row,rgl:'bad'},
        {...row,setup:{locked:false,pieces:[[1,[0,0]],[2,[0,0]]]}},
        {...row,setup:{locked:false,pieces:[[1,[900,0]]]}},
        {...row,setup:{locked:false,pieces:[[1,[0,0]],[1,[1,0]]]}}];
      for(const c of cases){let bad=false;try{R.read(c,30)}catch{bad=true}if(!bad)return 'invalid accepted';}
      try{W.saveRehearsal({...row,rgl:'大'.repeat(4200000)});return 'size cap missed'}catch{}
      return W.rehearsal===row?'ok':'slot replaced';
    }""")
    assert checks == 'ok', checks
    assert ev('()=>MW.S.doc.rgl') == original
    print('PASS malformed, duplicate and oversized input leave last good slot intact', flush=True)


if __name__ == '__main__':
    if os.environ.get('MW_REHEARSAL_PROOF'):
        layout.ROOT = layout.REPORT = Path(os.environ['MW_REHEARSAL_PROOF'])
    layout.run(exercise)
