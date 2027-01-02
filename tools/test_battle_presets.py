"""Real preset library, Rust pixel preview, save/reopen, scoped changes, and undo."""
import os
from pathlib import Path
import test_round92_layout as layout


def exercise(page, url):
    q, ev, wait = page.locator, page.evaluate, page.wait_for_function
    out = Path(os.environ.get('MW_BATTLE_PROOF', layout.REPORT / 'battle-presets'))
    out.mkdir(parents=True, exist_ok=True)

    def cmd(key):
        q(f'[data-bt="{key}"]').click()

    def library():
        return ev('()=>MW.EditWorkspace.battleLibrary')

    def choose(key):
        q(f'[data-preset="{key}"]').click()
        q('#bpHit').click()

    page.set_default_timeout(22000)
    page.goto(url + '?mode=battle&tauri=1', wait_until='domcontentloaded')
    q('#btCreate').wait_for()
    wait('()=>MW.Rules.ready&&!MW.S.ui.compileBusy')
    original = ev('()=>MW.S.doc.rgl')
    assert not library()
    cmd('presets')
    ids = ev('()=>MW.Rules.battlePresets().map(k=>k.id)')
    assert len(set(ids)) == 12 and q('#btPresets [data-preset]').count() == 12
    q('#btPresets [data-group=support]').click()
    assert q('#btPresets [data-preset]:visible').count() == 3
    q('#btPresets [data-group=all]').click()
    for key in ids:
        choose(key)
        assert q('.bp-phase').text_content() in ['命中', '素材加载中']
    wait('()=>!document.querySelector("#toastRoot")?.innerText.trim()')
    page.mouse.move(2, 2)
    for width, height in [(720, 690), (1024, 680), (1440, 900)]:
        page.set_viewport_size(dict(width=width, height=height))
        layout.idle(page, 180)
        bad = ev("""()=>[...document.querySelectorAll('.bt-presets-modal,.bp-rail,.bp-list,.bp-stage,.bp-offsets,.modal-foot')]
          .filter(n=>n.scrollWidth>n.clientWidth+2).map(n=>n.className)""")
        assert not bad, (width, bad)
        assert q('#bpApply').evaluate('''n=>{const r=n.getBoundingClientRect();
           return r.right<=innerWidth&&r.bottom<=innerHeight&&n.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))}''')
    choose('frost')
    q('.bt-presets-modal').screenshot(path=str(out / '01-picker.png'))
    page.keyboard.press('Escape')
    q('#modalRoot[aria-hidden=true]:not(.open)').wait_for(state='attached')
    assert not library() and not ev('()=>MW.hasUnsavedDocChanges()')
    print('PASS 12 presets, category filter, desktop & small screens, cancel leaves no draft', flush=True)

    cmd('presets')
    choose('moon')
    q('#bpPlay').click()
    wait("()=>document.querySelector('#bpSeek').valueAsNumber>3")
    q('#bpPlay').click()
    assert q('#bpPlay').inner_text() == '试播'
    q('#bpHit').click()
    bounds = q('.bp-screen canvas').bounding_box()
    x, y = bounds['x'] + 0.7 * bounds['width'], bounds['y'] + 0.43 * bounds['height']
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(x + 38, y - 26, steps=5)
    page.mouse.up()
    assert ev('()=>[...document.querySelectorAll("[data-fx]")].slice(1).some(n=>n.valueAsNumber!==0)')
    q('#bpReset').click()
    assert ev('()=>[...document.querySelectorAll("[data-fx]")].map(n=>n.valueAsNumber)') == [100, 0, 0]
    for key, value in [('fxScale', 122), ('fxX', 13), ('fxY', -7)]:
        q(f'[data-fx={key}]').evaluate("(n,v)=>{n.value=v;n.dispatchEvent(new Event('input',{bubbles:true}))}", value)
    q('[data-role="2"]').check()
    q('#bpApply').click()
    q('#modalRoot[aria-hidden=true]:not(.open)').wait_for(state='attached')
    first = library()
    skill = first['skills'][-1]
    assert [skill[k] for k in ('id','preset','fxScale','fxX','fxY')] == [4,'moon',122,13,-7]
    assert all(a['skillIds'] == [1,2,3,4] for a in first['cast'])
    assert ev('()=>MW.S.doc.rgl') == original
    q('#btUndo').click()
    assert len(library()['skills']) == 3 and all(a['skillIds'] == [1,2,3] for a in library()['cast'])
    q('#btRedo').click()
    assert library() == first
    cmd('item:3')
    q('#btName').fill('穿云')
    q('#btName').blur()
    cmd('presets:edit')
    choose('storm')
    q('#bpApply').click()
    changed = library()['skills'][-1]
    assert changed['id'] == 4 and changed['name'] == '穿云' and changed['preset'] == 'storm'
    assert changed['fxScale'] == 122 and changed['fxY'] == -7
    assert not ev('()=>MW.BattleWorkspace.started')
    page.keyboard.press('Control+s')
    wait('()=>MW.S.ui.lastSaved&&!MW.S.ui.saving&&!MW.S.ui.dirty')
    saved = library()
    title = ev('()=>MW.S.doc.meta.name')
    ev('async name=>{await MW.replaceProject(()=>MW.api.load(name))}', title)
    q('#btDatabase').wait_for()
    assert library() == saved
    print('PASS drag, reset, scale, owner assignment, single undo, rename, adjust, save & reopen', flush=True)

    check = ev("""()=>{
      const B=MW.Features.Composer.BattleDocument,P=MW.BattlePresets;
      const log=B.blank(structuredClone(MW.EditWorkspace.battleLibrary)),before=JSON.stringify(log);
      const added=P.prepare(log,{id:'lotus',owners:[1]});
      const next=P.prepare(added.copy,{id:'lotus',owners:[]});
      if(next.copy.skills.at(-1).name!=='青莲愈 2')throw Error('同名覆盖');
      if(JSON.stringify(log)!==before)throw Error('原稿变动');
      const withImages=structuredClone(log);
      Object.assign(withImages.skills[0],{style:'frames',frames:['@texture/original.png']});
      let refused=false;
      try{P.prepare(withImages,{id:'blaze',edit:1})}catch{refused=true}
      if(!refused||!withImages.skills[0].frames.length)throw Error('序列帧被覆盖');
      let full=log;
      while(full.skills.length<16)full=P.prepare(full,{id:'moon'}).copy;
      try{P.prepare(full,{id:'moon'});return '允许第 17 张卡'}catch{}
      const E=MW.SceneEngine;
      for(const k of MW.Rules.battlePresets()){
        const one=P.prepare(log,{id:k.id,owners:[1]}).copy;
        const skill=one.skills.at(-1);
        one.moves.push({id:1,round:1,kind:'attack',actor:1,target:2,skill:skill.id,amount:k.amount,ms:k.ms,shot:k.shot});
        const {doc,plan}=B.build(one,30),back=E.decode(E.encode(doc)).layers[0].extra.battleLog;
        const now=MW.BattleScene.sample(back,30,plan.items[0].hit);
        if(now.skill.preset!==k.id||now.stage!=='hit'||!MW.BattleFX.enabled(now.skill))return k.id;
      }
      return 'ok';
    }""")
    assert check == 'ok', check
    q('#btCreate').click()
    cmd('cards')
    cmd('item:1')
    cmd('presets:actor')
    choose('lotus')
    assert q('[data-role="2"]').is_checked() and not q('[data-role="1"]').is_checked()
    q('#bpApply').click()
    assert q('#btName').input_value() == '青莲愈'
    assert q('[data-bt-give="2"]').is_checked() and not q('[data-bt-give="1"]').is_checked()
    assert library() == saved and ev('()=>MW.S.doc.rgl') == original
    page.mouse.move(2, 2)
    page.screenshot(path=str(out / '02-skill-card.png'))
    print('PASS duplicate names, custom frame protection, limit, 12 scene round-trips, session isolation', flush=True)


if __name__ == '__main__':
    layout.run(exercise)
