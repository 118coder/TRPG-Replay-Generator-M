"""Prepare project cards before a battle exists. Uses temporary projects only."""
import base64
import json
from zipfile import ZipFile
import test_round92_layout as layout


def exercise(page, url):
    q, ev, wait = page.locator, page.evaluate, page.wait_for_function
    def cmd(action): q(f'[data-bt="{action}"]').click()
    def tab(name): q(f'[data-bt-tab="{name}"]').click()
    def save_field(key, value):
        q(key).fill(value); q(key).blur()
    def snapshot(name):
        page.mouse.move(10, 5); layout.snapshot(page, name)
    def fit(width, height):
        page.set_viewport_size(dict(width=width, height=height)); layout.idle(page, 150)
        bad=ev('''()=>[...document.querySelectorAll('#btDatabase,#btDatabase #btWorkspace,#btLibrary,#btForm,.bt-tabs,#btToolbar,.bt-db-actions')]
          .filter(e=>e.offsetWidth&&e.scrollWidth>e.clientWidth+2).map(e=>[e.id||e.className,e.scrollWidth,e.clientWidth])''')
        assert not bad,(width,bad)
    def image(name, color):
        data=ev("""color=>{const c=document.createElement('canvas');c.width=64;c.height=64;const g=c.getContext('2d');
          g.fillStyle=color;g.beginPath();g.arc(32,32,25,0,Math.PI*2);g.fill();return c.toDataURL().split(',')[1]}""",color)
        return dict(name=name,mimeType='image/png',buffer=base64.b64decode(data))
    def cards(): return ev('()=>MW.EditWorkspace.battleLibrary')
    page.add_init_script("localStorage.setItem('mw.autosave','off')")
    page.goto(url+'?mode=battle&theme=light&skin=echo',wait_until='domcontentloaded')
    q('#btDatabase').wait_for(); wait('()=>!MW.S.ui.compileBusy&&!!MW.S.tl')
    raw=ev('''()=>{const B=MW.Features.Composer.BattleDocument,build=B.build;window.buildCount=0;
      B.build=(...args)=>{window.buildCount++;return build(...args)};return MW.S.doc.rgl}''')
    assert not q('#battleEditor,#btHistory,#btCanvas,#btContinue').count()
    assert not cards() and not ev('()=>MW.BattleWorkspace.started||MW.BattleWorkspace.unsaved||MW.Composer.doc||MW.EditWorkspace.draft')
    wait("()=>!document.querySelector('#toastRoot')?.innerText.trim()")
    snapshot('00-database');tab('skills');cmd('item:1');fit(1024,680);snapshot('01-skills-small')
    tab('cast');cmd('item:0');fit(720,690);snapshot('02-role-small')
    assert q('#btDrawer').bounding_box()['x']>q('#btLibrary').bounding_box()['x']
    fit(1600,900)
    assert not cards() and not ev('()=>MW.hasUnsavedDocChanges()')
    snapshot('03-role');save_field('#btName','小雪');save_field('#btHp','148')
    q('#btPortrait').select_option('bai-happy');cmd('newSkill');save_field('#btName','碎冰')
    assert cards()['cast'][0]['skillIds']==[1,2,3,4]
    assert all('x' not in a and 'z' not in a for a in cards()['cast'])
    assert cards()['cast'][0]['hp']==148 and cards()['skills'][3]['name']=='碎冰'
    q('#btUndo').click();assert cards()['skills'][3]['name']!='碎冰'
    q('#btRedo').click();assert cards()['skills'][3]['name']=='碎冰'
    cmd('returnRole');q('[data-bt-held="2"]').uncheck();snapshot('04-role-skills')
    assert cards()['cast'][0]['skillIds']==[1,3,4]
    q('#modeSwitch [data-mode=normal]').click();page.keyboard.press('5');q('#btDatabase').wait_for()
    assert q('#btName').input_value()=='小雪' and q('#btHp').input_value()=='148'
    assert ev('()=>window.buildCount')==0 and ev('()=>MW.S.doc.rgl')==raw
    assert ev('()=>MW.hasUnsavedDocChanges()&&!MW.BattleWorkspace.unsaved&&!MW.BattleWorkspace.started')
    print('PASS 直接编辑角色、技能、绑定、撤销重做和切模式，0 次创建演出，主剧本不变',flush=True)
    q('#btFiles').set_input_files(image('actor104.png','navy'));wait("()=>MW.EditWorkspace.battleLibrary.cast[0].src.startsWith('@texture/')")
    tab('skills');cmd('item:3')
    for k,c in [('castFrames','orange'),('flightFrames','blue'),('frames','cyan')]:
        cmd('phase:'+k);q('#btFiles').set_input_files(image(k+'104.png',c))
        wait('k=>MW.EditWorkspace.battleLibrary.skills[3][k]?.length===1',arg=k)
    cmd('demo');q('#btDemo canvas').wait_for();snapshot('05-skill');cmd('demoClose')
    assert not ev('()=>MW.BattleWorkspace.started||MW.Composer.doc||MW.EditWorkspace.draft') and ev('()=>MW.S.doc.rgl')==raw
    assert ev('()=>window.buildCount')==1 # one isolated skill demo, not an editor session
    q('#btName').fill('碎冰术');page.keyboard.press('Control+s')
    wait('()=>MW.S.ui.lastSaved&&!MW.S.ui.saving&&!MW.S.ui.dirty');assert cards()['skills'][3]['name']=='碎冰术'
    saved=cards(); title=ev('()=>MW.S.doc.meta.name')
    assert set(saved.keys())=={'cast','skills'}
    assert not ev('()=>MW.hasUnsavedDocChanges()||MW.BattleWorkspace.unsaved')
    ev('''async()=>{await MW.replaceProject(()=>MW.api.sample())}''');q('#btDatabase').wait_for()
    assert not cards() and not ev('()=>MW.BattleWorkspace.canUndo')
    ev('async name=>{await MW.replaceProject(()=>MW.api.load(name))}',title);q('#btDatabase').wait_for()
    assert cards()==saved and not q('#btContinue,#battleEditor').count() and ev('()=>MW.S.doc.rgl')==raw
    # A live developer refresh outside battle must not lose the WeakMap-bound database.
    if ev("()=>!!document.querySelector('script[src*=\"dev-live.js\"]')"):
        q('#modeSwitch [data-mode=normal]').click()
        wait('()=>!MW.S.ui.compileBusy&&!MW.hasUnsavedDocChanges()')
        layout.idle(page,550)
        with page.expect_navigation(wait_until='domcontentloaded'):
            ev('''()=>{const original=window.fetch;window.fetch=async(...args)=>{
              const r=await original(...args);if(args[0]!=='/__live')return r;
              const info=await r.json();info.page++;return Response.json(info);
            }}''')
        wait("()=>MW.S.ready&&!MW.DevPosition&&MW.S.mode==='normal'&&!MW.S.ui.compileBusy")
        assert cards()==saved and ev('()=>MW.S.doc.rgl')==raw
        q('#modeSwitch [data-mode=battle]').click();q('#btDatabase').wait_for()
        print('PASS 本地开发页重载后卡库与剧本仍在',flush=True)
    assert '小雪' in q('#btLibrary').inner_text()
    print('PASS 未新建就能试播；输入框内 Ctrl+S 保存，换工程隔离，重开还原立绘、三段图和技能引用',flush=True)
    # Retain only library references so that a shot or existing script cannot accidentally supply a file.
    packed=ev("""async()=>{const d=MW.S.doc,copy={...d,media:'',portraits:{},rgl:'[小白]:测试卡库。',meta:{...d.meta,name:'CardsOnly104'}};
        MW.EditWorkspace.bindCopy(copy,d);return MW.api.projectPack(copy)}""")
    assert packed['rehearsal']['passed'] and not packed['skipped'],packed
    with ZipFile(packed['path']) as z:
        folder,doc,index,names=layout.portable_zip(z,'CardsOnly104')
        refs=[saved['cast'][0]['src']]+[saved['skills'][3][k][0] for k in ['castFrames','flightFrames','frames']]
        for ref in refs:
            assert z.read(folder+'/media/textures/'+ref.split('/')[-1]).startswith(b'\x89PNG')
        assert '<compose>' not in doc['rgl']
        lib=json.loads(doc['meta']['describe'].split('[mw-edit-workspace-v1]\n')[-1])['battleLibrary']
        norm=lambda o: json.loads(json.dumps(o,ensure_ascii=False).replace('@texture/','@/media/textures/'))
        assert norm(lib)==norm(saved),lib
    print('PASS 仅工程数据库使用的 1 张立绘和 3 张技能帧均进入工程包，解压彩排通过',flush=True)
    ev("async()=>{await MW.EditWorkspace.switchTo('timeline')}");assert cards()==saved
    ev("async()=>{await MW.EditWorkspace.switchTo('script')}");assert cards()==saved
    q('#btCreate').click();q('.bt-start').wait_for();assert q('.bt-door').count()==3
    assert '小雪' in q('#btRoster').inner_text() and '148 / 148' in q('#btRoster').inner_text() and '碎冰术' in q('#btRoster').inner_text()
    assert not q('[data-bt-row]').count() and not ev('()=>MW.BattleWorkspace.unsaved')
    snapshot('06-inherited');cmd('cards');cmd('item:0');save_field('#btName','仅本场');assert cards()==saved
    cmd('database');assert q('#btContinue').inner_text()=='返回当前排演'
    cmd('item:0');save_field('#btName','下一场');snapshot('07-resume')
    q('#btContinue').click();assert q('#btName').input_value()=='仅本场';cmd('home');cmd('database')
    q('#btCreate').click();q('dialog.cm-review-dialog[open] [value=no]').click();assert q('#btDatabase').is_visible()
    q('#btContinue').click();assert '仅本场' in q('#btRoster').inner_text();cmd('database')
    q('#btCreate').click();q('dialog.cm-review-dialog[open] [data-review-ok]').click();q('.bt-start').wait_for()
    assert '下一场' in q('#btRoster').inner_text() and '仅本场' not in q('#btRoster').inner_text()
    assert ev('()=>MW.S.doc.rgl')==raw
    cmd('lineup');q('[data-bt-cell=B4]').click();q('[data-bt-cell=F2]').click();cmd('start');q('#btMap [data-unit="1"]').click();q('#btMap [data-unit="2"]').click();cmd('attack')
    assert q('#btSkill option').all_inner_texts()==['弧光斩','回春','碎冰术']
    q('#btSkill').select_option('4');q('#btDamage').fill('32');cmd('save');assert 'HP 68' in q('[data-bt-row="1"]').inner_text()
    assert ev('()=>MW.S.doc.rgl')==raw
    print('PASS 剧本与独立编排共用卡库，首次带入、临时修改互不覆盖、取消另建可返回、再次新建带入最新值、技能可实战',flush=True)
    ev('''async()=>{await MW.replaceProject(()=>MW.api.sample());localStorage.setItem('mw.autosave','on')}''')
    q('#btDatabase').wait_for();cmd('item:1');save_field('#btName','自动保存角色');wait('()=>MW.S.ui.lastSaved&&!MW.S.ui.saving&&!MW.S.ui.dirty')
    assert ev('''async()=>{const result=await MW.api.load(MW.S.doc.meta.name);
      return MW.EditWorkspace.state(result.doc).battleLibrary.cast[1].name}''')=='自动保存角色'
    print('PASS 开启工程自动保存时，单改数据库也能保存',flush=True)
    # A damaged card list must not be silently replaced with sample cards.
    previous=cards()
    ev('''()=>{const state=MW.EditWorkspace.state();state.battleLibrary={...state.battleLibrary,skills:[]};MW.BattleWorkspace.enter()}''')
    assert '原数据已保留' in q('#battleWorkspace').inner_text() and not q('#btCreate,#battleEditor').count()
    assert cards()=={**previous,'skills':[]}
    assert ev('doc=>MW.EditWorkspace.pack(MW.S.doc).meta.describe.includes(JSON.stringify(doc))',cards())
    ev('data=>{MW.EditWorkspace.state().battleLibrary=data;MW.BattleWorkspace.enter()}',previous)
    assert q('#btDatabase').is_visible() and cards()==previous
    print('PASS 卡库异常不会回填示例覆盖原数据，恢复合法卡库后可重新进入',flush=True)

    # Exercise the real media importer, not a file dialog mock or a second battle.
    ev("async()=>{localStorage.setItem('mw.autosave','off');await MW.replaceProject(()=>MW.api.sample())}")
    q('#btDatabase').wait_for();fit(1600,900)
    wait("()=>!document.querySelector('#toastRoot')?.innerText.trim()")
    modal='#modalRoot.open #btPortraitPicker'
    def pick(name):
        q(modal+' input').fill(name)
        q(modal+' [data-bt-picture]').first.click()
        q(modal).wait_for(state='hidden')
    cmd('add');q(modal).wait_for();snapshot('08-picker')
    assert not cards() and not ev('()=>MW.BattleWorkspace.started||MW.hasUnsavedDocChanges()')
    page.keyboard.press('Escape');assert not q(modal).count() and not cards() and not ev('()=>MW.BattleWorkspace.canUndo')
    art=ev(r"""async()=>{
      const original=await (await fetch(MW.assetURL('bai-angry'))).blob();
      const f=await (await fetch('/api/media/upload?name=hero104.png',{method:'POST',headers:{'X-MW-Video':'1'},body:original})).json();
      const tex=await MW.Casting.store(new File([await (await fetch(MW.assetURL('hei-happy'))).blob()],'old104.png',{type:'image/png'}));
      const d=MW.S.doc;
      d.media+=`\n月影 = Animation(filepath='${f.path}')\n疾风 = Sprite(filepath='${tex}')\n月影序列 = Animation(filepath='${f.path.replace(/-[\da-f]+\.png$/, '-*.png')}')\n星夜 = Background(filepath='char:hei-think')\n缺失立绘 = Animation(filepath='@texture/lost104.png')\n`;
      d.portraits={'小雪':{'微笑':'bai-happy'}};
      await MW.compileNow();return {tex,media:d.media,script:d.rgl,path:f.path};
    }""")
    assert art['path'].endswith('.png')
    cmd('add');q(modal).wait_for();q(modal+' input').fill('不存在的图片');assert not q(modal+' [data-bt-picture]').count()
    q(modal+' input').fill('缺失立绘');wait("()=>document.querySelector('#btPortraitPicker [data-bt-picture]')?.disabled")
    assert not cards();q(modal+' input').fill('月影');fit(720,690);snapshot('09-picker-small')
    assert ev("()=>[...document.querySelectorAll('#modalBox,#btPortraitPicker,.bt-pick-tools,.bt-pick-list')].every(x=>x.scrollWidth<=x.clientWidth+2)")
    pick('月影');q('#btName').wait_for();first=cards()['cast'][2]
    assert first['name']=='月影' and first['src'].startswith('@texture/') and first['src']!=art['tex']
    assert not ev('()=>MW.BattleWorkspace.started||MW.Composer.doc') and q('#btPortrait').input_value()==first['src']
    q('#btUndo').click();assert len(cards()['cast'])==2;q('#btRedo').click();assert cards()['cast'][2]==first
    fit(1600,900);cmd('item:2');save_field('#btHp','271');q('[data-bt-held="2"]').check();cmd('pickPortrait');pick('疾风')
    assert cards()['cast'][2]=={**first,'hp':271,'skillIds':[2],'src':art['tex']}
    q('#btUndo').click();assert cards()['cast'][2]['src']==first['src'];q('#btRedo').click()
    cmd('pickPortrait');pick('小雪');assert cards()['cast'][2]['src']=='bai-happy'
    cmd('pickPortrait');q('[data-bt-group=other]').click();pick('星夜');assert cards()['cast'][2]['src']=='hei-think'
    cmd('pickPortrait');pick('月影序列');assert cards()['cast'][2]['src']==first['src']
    cmd('pickPortrait');page.keyboard.press('Escape');assert q('#btHp').input_value()=='271'
    cmd('add');pick('月影');assert cards()['cast'][3]['name']=='月影 2' and cards()['cast'][3]['src']==first['src']
    cmd('add');q('#btPickFile').set_input_files(image('新角色.png','gold'));q(modal).wait_for(state='hidden')
    assert cards()['cast'][4]['name']=='新角色' and cards()['cast'][4]['src'].startswith('@texture/')
    assert ev('()=>MW.S.doc.media')==art['media'] and ev('()=>MW.S.doc.rgl')==art['script']
    print('PASS 媒体库弹窗：取消无空卡、缺图禁选、搜索、小窗、普通图片复用、精灵原贴图、角色差分、背景、序列首帧、本地导入、重名和换图撤销',flush=True)
    saved=cards();page.keyboard.press('Control+s');wait('()=>MW.S.ui.lastSaved&&!MW.S.ui.saving&&!MW.S.ui.dirty')
    ev('async()=>{await MW.replaceProject(()=>MW.api.load(MW.S.doc.meta.name))}');q('#btDatabase').wait_for();assert cards()==saved
    q('#btCreate').click();cmd('cards');cmd('item:2');assert q('#btPortrait').input_value()==first['src']
    cmd('pickPortrait');page.keyboard.press('Escape');assert q('#btHp').is_visible()
    cmd('add');pick('疾风');assert q('#btPortrait').input_value()==art['tex'] and cards()==saved
    assert q('#btName').input_value()=='疾风';cmd('home');assert '疾风' in q('#btRoster').inner_text()
    assert ev('()=>MW.S.doc.rgl')==art['script']
    print('PASS 选图保存重开、新建带入，在本场通过媒体库另加角色不影响工程卡库，原媒体和剧本不变',flush=True)


if __name__=='__main__':layout.run(exercise)
