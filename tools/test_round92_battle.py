"""Real controls and isolated project: record, revise, replay, save and post-produce."""
import base64
from test_round92_layout import run, snapshot, idle


def battle(page,url):
    ev,wait,el=page.evaluate,page.wait_for_function,page.locator
    click=lambda q:el(q).click()
    unit=lambda i:click(f'#btMap [data-unit="{i}"]')
    cell=lambda key:click(f'[data-bt-cell="{key}"]')
    cmd=lambda name:click(f'[data-bt="{name}"]')
    tab=lambda name:click(f'[data-bt-tab="{name}"]')
    def row(i):return el(f'[data-bt-row="{i}"]')
    def confirm():click('dialog.cm-review-dialog[open] [data-review-ok]')
    def add(amount,skill=1,shot='push',target=2):
        unit(1);unit(target);cmd('attack');el('#btSkill').select_option(str(skill));el('#btDamage').fill(str(amount));el('#btShot').select_option(shot);cmd('save')
    def mode(name):
        click(f'#modeSwitch [data-mode="{name}"]')
        wait('m=>MW.S.mode===m&&document.body.dataset.mode===m',arg=name)
        if name=='battle':window()
        else:assert not el('#battleWorkspace').is_visible()
    def window():
        el('#battleWorkspace :is(#battleEditor #btForm,#btCreate)').wait_for()
        assert ev("""()=>{
          const root=document.querySelector('#battleWorkspace'),r=root.getBoundingClientRect(),tabs=[...document.querySelectorAll('#modeSwitch button')];
          const hit=b=>{const t=b.getBoundingClientRect();return b.contains(document.elementFromPoint(t.x+t.width/2,t.y+t.height/2))};
          return MW.S.mode==='battle'&&!MW.Composer.active&&tabs.length===5&&tabs.every(hit)&&
            document.querySelector('#modeSwitch [aria-selected=true]')?.dataset.mode==='battle'&&
            !document.querySelector('#modalRoot.open,#battleWorkspace [role=dialog],#modalRoot #battleEditor,dialog[open]')&&
            !document.querySelector('#workspace').offsetWidth&&root.querySelectorAll('#battleEditor,#btDatabase').length===1&&
            Math.abs(r.top-document.querySelector('.topbar').getBoundingClientRect().bottom)<2&&
            Math.abs(r.bottom-document.querySelector('.statusbar').getBoundingClientRect().top)<2&&
            Math.abs(r.left-document.querySelector('#echoRail').getBoundingClientRect().right)<2&&Math.abs(innerWidth-r.right)<2;
        }""")
    def geometry():
        window()
        boxes=ev("""()=>['#btPost','#btApply','#btSeek','#btPlay','#btCanvas','#btLog','#btForm'].map(s=>{
          const b=document.querySelector(s),r=b.getBoundingClientRect();
          return [s,r.left,r.top,innerWidth-r.right,innerHeight-r.bottom,b.scrollWidth-b.clientWidth,b.clientHeight]})""")
        print('controls',boxes,flush=True)
        assert all(min(box[1:5])>=0 and box[5]<=2 and box[6]>20 for box in boxes),boxes
    def seek(n):
        return ev("""n=>{const s=document.querySelector('#btSeek');s.value=String(n);s.dispatchEvent(new Event('input'));
          const c=document.querySelector('#btCanvas'),tmp=document.createElement('canvas');tmp.width=96;tmp.height=54;tmp.getContext('2d').drawImage(c,0,0,96,54);return tmp.toDataURL();}""", n)
    def image(name,color):
        png=ev("""color=>{const c=document.createElement('canvas');c.width=c.height=32;const g=c.getContext('2d');g.fillStyle=color;g.fillRect(9,0,14,32);g.fillRect(0,9,32,14);return c.toDataURL().split(',')[1]}""", color)
        return {'name':name,'mimeType':'image/png','buffer':base64.b64decode(png)}
    page.goto(url+'?mode=pro',wait_until='domcontentloaded');wait('()=>!!window.MW?.S?.tl?.segments?.length')
    raw=ev('()=>{MW.Dialogs.close();return MW.S.doc.rgl}')
    # Entering a mode, pressing 5 and using the stage shortcut must not create a draft.
    ev('''()=>{const B=MW.Features.Composer.BattleDocument,build=B.build;window.battleBuilds=0;
      B.build=(...args)=>{window.battleBuilds++;return build(...args)}}''')
    mode('battle');assert not ev('()=>MW.Composer.doc||MW.BattleWorkspace.unsaved')
    assert el('#btCreate').is_visible() and not el('#battleEditor').count()
    mode('normal');page.keyboard.press('5');window()
    assert el('#btCreate').is_visible() and not ev('()=>MW.BattleWorkspace.started||MW.BattleWorkspace.canUndo')
    mode('stage');click('#cmRack [data-cm=battleNew]');window()
    assert el('#btCreate').is_visible() and ev('()=>window.battleBuilds')==0
    assert ev('()=>MW.S.doc.rgl')==raw
    click('#btCreate');assert ev('()=>window.battleBuilds')==1 and el('.bt-door').count()==3
    assert not el('#btMap').is_visible() and not ev('()=>MW.BattleWorkspace.unsaved')
    print('PASS 顶栏、快捷键和演出台只切换模式，未新建时构建 0 次，点新建后构建 1 次并显示三个入口',flush=True)
    cmd('cards');assert not el('#btDrawer').is_visible();cmd('item:0');el('#btName').fill('原稿角色');mode('normal');mode('battle')
    assert el('#btName').input_value()=='原稿角色'
    page.keyboard.press('Control+z');assert el('#btName').input_value()=='小白'
    click('#redoBtn');assert el('#btName').input_value()=='原稿角色'
    cmd('doneCards');cell('B4');cell('F2');cmd('start');unit(1);cell('C4');mode('avg');mode('battle')
    assert '走 1 格' in el('#btForm').inner_text();unit(2);cmd('attack');el('#btDamage').fill('57')
    mode('pro');page.keyboard.press('5');window();assert el('#btDamage').input_value()=='57'
    page.keyboard.press('Delete');page.keyboard.press('ArrowRight');assert ev('()=>MW.S.doc.rgl')==raw
    ev("""async()=>{window.lessonToken=await MW.Atelier.practiceStart(MW.GuideLessons.find(l=>l.id==='battle-log'))}""")
    window();click('#btCreate');cmd('cards');cmd('item:0');assert el('#btName').input_value()=='小白'
    assert ev('()=>MW.Atelier.endLesson(window.lessonToken)');window();assert el('#btDamage').input_value()=='57'
    cmd('save');assert el('[data-bt-row]').count()==2
    mode('stage');el('#cmRack [data-cm=battleNew]').wait_for();page.keyboard.press('5');window()
    assert el('#btPlay').inner_text()=='继续' and el('[data-bt-row]').count()==2
    click('#btNew');click('dialog.cm-review-dialog[open] [value=no]');assert el('[data-bt-row]').count()==2
    click('#btNew');confirm();el('[data-bt="lineup"]').wait_for();assert not ev('()=>MW.BattleWorkspace.unsaved')
    assert ev('()=>MW.S.doc.rgl')==raw
    print('PASS 顶栏第五模式、快捷键、四模式往返、撤销重做、路径和未确认输入、跟练隔离、新建取消和确认',flush=True)
    mode('stage')
    click('#cmRack [data-cm=battleNew]');window();assert el('#btPost').is_disabled()
    assert ev('()=>{const B=MW.Features.Composer.BattleDocument,b=B.build(B.blank(),30);return b.board.keys.length===1&&MW.SceneEngine.pose(b.board,0).s===100}')
    assert '图层缺少关键帧' not in el('#toastRoot').inner_text()
    snapshot(page,'battle-home');cmd('lineup');cell('B4');assert el('[data-bt="start"]').is_disabled()
    cell('F2');cmd('start');assert el('#btMap [data-bt-cell]').count()==35
    page.set_viewport_size(dict(width=1280,height=720))
    add(25);assert 'HP 75' in row(1).inner_text();cmd('round');add(-10,3,'orbit');assert 'HP 85' in row(2).inner_text()
    cmd('row:1');el('#btDamage').fill('36');click('#btHud');assert el('#btDamage').input_value()=='36'
    click('#btHud');click('#btApply');el('#btReset').wait_for();cmd('edit')
    assert 'HP 64' in row(1).inner_text() and 'HP 74' in row(2).inner_text()
    idle(page,350);cmd('row:1');snapshot(page,'battle-hit');geometry()
    fps=ev('()=>MW.Composer.doc.fps');hit=round((round(1.8*fps)-1)*0.48)
    a=seek(hit);assert a!=seek(0);assert a==seek(hit)
    click('#btUndo');assert 'HP 85' in row(2).inner_text();click('#btRedo');assert 'HP 74' in row(2).inner_text()
    page.set_viewport_size(dict(width=1024,height=680));cmd('row:2');snapshot(page,'battle1024');geometry()
    cmd('delete');assert row(2).count()==0;click('#btUndo');assert row(2).count()==1
    print('PASS 输入、跳回修改、自动重算、撤销重做、相同帧复现、两种窗口',flush=True)
    cmd('cards');tab('cast');assert not el('#btDrawer').is_visible();cmd('item:0');snapshot(page,'battle-card');el('#btHp').fill('145');el('#btHp').blur();assert el('#btHp').input_value()=='145'
    cmd('add');click('#btPortraitPicker [data-bt-picture=\"0\"]');el('#btName').fill('支援');el('#btName').blur();el('#btFiles').set_input_files(image('member.png','orange'))
    wait("()=>document.querySelector('#btPortrait').value.startsWith('@texture/')")
    tab('skills');cmd('add');el('#btFiles').set_input_files([image('spark10.png','red'),image('spark2.png','lime')]);wait("()=>document.querySelector('#btStyle').value==='frames'")
    cmd('frameNext');cmd('framePrev')
    for field,color in [('castFrames','yellow'),('flightFrames','cyan')]:
        cmd('phase:'+field);el('#btFiles').set_input_files(image(field+'.png',color));el('.bt-strip button').wait_for()
    cmd('demo');el('#btDemo canvas').wait_for()
    for pos,label in [(0.1,'释放'),(0.3,'途中'),(0.6,'命中')]:
        ev("p=>{let t=document.querySelector('#btDemo input');t.value=Math.round(t.max*p);t.dispatchEvent(new Event('input',{bubbles:true}))}",pos)
        assert label in el('#btDemo output').inner_text()
    cmd('demoClose');assert el('[data-bt-row]').count()==2
    el('[data-bt-give="1"]').check();snapshot(page,'battle-skill');cmd('doneCards');assert el('[data-unit="3"]').count()==0
    cmd('lineup');cell('A1');cmd('start');unit(3);unit(1);assert el('[data-bt="attack"]').is_disabled();cmd('reset')
    add(6,4,'wide',3);assert 'HP 94' in row(3).inner_text();cmd('row:3');cmd('up')
    assert ev("()=>Array.from(document.querySelectorAll('[data-bt-row]'),e=>+e.dataset.btRow)")==[1,3,2]
    click('#btApply');el('#battleWorkspace').wait_for(state='hidden');wait("()=>MW.S.mode==='stage'&&!!MW.Composer.layer?.extra?.battleLog&&document.body.dataset.cmPage==='edit'")
    assert el('#modalRoot').get_attribute('aria-hidden')=='true' and el('#cmControls [data-cm=openBattle]').is_visible()
    snapshot(page,'battle-stage1024');assert ev('()=>MW.S.doc.rgl')==raw
    # Re-enter through the main tab without inserting a duplicate or losing the selected layer.
    mode('battle');assert not el('#battleEditor').count() and el('#btContinue').is_visible()
    snapshot(page,'battle-continue');click('#btContinue');assert el('[data-bt-row]').count()==3
    click('#btApply');wait("()=>MW.S.mode==='stage'&&document.body.dataset.cmPage==='edit'")
    details=ev("""()=>{const d=MW.Composer.doc,l=MW.Composer.layer,b=l.extra.battleLog,E=MW.SceneEngine,B=MW.Features.Composer.BattleDocument;
      const source=E.decode(E.encode(d));const changed=structuredClone(b);changed.cast[0].hp++;
      const result=B.build(changed,d.fps,source,l.id);const keys=a=>a.keys.map(k=>k.kid);
      const sample=MW.BattleScene.sample(b,d.fps,d.markers[1].t);
      return [b.cast[0].hp,b.skills[3].frames,d.markers.length,l.keys.length,result.regenerate,JSON.stringify(keys(result.board))===JSON.stringify(keys(l)),sample.active,sample.skill.style,sample.figures.length];}""")
    print('board',details,flush=True);assert details[0]==145 and 'spark2-' in details[1][0] and 'spark10-' in details[1][1]
    assert details[2:]==[3,8,True,True,True,'frames',3]
    print('PASS 角色和数字排序序列帧导入、镜头关键帧 ID 不变、命中标记',flush=True)
    assert ev("""()=>{const log=MW.Composer.layer.extra.battleLog,scene=MW.BattleScene,fps=MW.Composer.doc.fps;
      const m=scene.compile(log,fps).items[1];const frames=[m.start,m.hit-1,m.hit].map(t=>scene.sample(log,fps,t));
      return frames.map(x=>x.stage).join('/')==='cast/flight/hit'&&frames[1].hp[2]===100&&frames[2].hp[2]===94&&frames[2].frame===0;}""")
    # A hand-authored camera position and a separate layer must survive log revisions.
    ev("""()=>{const d=MW.Composer.doc,l=MW.Composer.layer;l.keys[0].x=981;
      d.layers.push({...structuredClone(l),id:7,uid:MW.SceneEngine.newId('layer'),type:'文字',name:'备注',src:'切勿丢失',extra:{},keys:[MW.SceneEngine.numKey(0)]});
      d.markers.push({name:'保留手调',t:1});}""")
    click('#cmControls [data-cm=openBattle]');window();cmd('row:1');el('#btDamage').fill('42');cmd('edit');click('#btPost')
    click('dialog.cm-review-dialog[open] [value=no]');window();assert ev('()=>MW.S.doc.rgl')==raw
    # Select an existing voiced line, without replacing or duplicating that line.
    after=ev("()=>Number(document.querySelector('#btAnchor').options[1].value)");el('#btAnchor').select_option(str(after))
    click('#btPost');confirm();wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    line=ev('()=>MW.S.selection.line');assert line==after+1;assert ev('()=>MW.lines().length')==len(raw.split('\n'))+1
    ev('async n=>{await MW.Composer.editTimeline(n)}',line);wait("()=>document.body.dataset.cmPage==='edit'&&!!MW.Composer.linkedLine")
    click('[data-cm-more=cmCreateMore]');click('#cmCreateMore [data-cm=battleLog]');cmd('row:1');assert el('#btDamage').input_value()=='42'
    el('#btDamage').fill('30');cmd('edit');click('#btPost');confirm();wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy")
    assert ev('()=>MW.lines().length')==len(raw.split('\n'))+1
    assert ev('n=>MW.lines().filter((s,i)=>i!==n-1).join("\\n")',line)==raw
    restored=ev("""async n=>{const copy=structuredClone(MW.S.doc);copy.meta.name='BattleTest';await MW.api.save('BattleTest',copy);
      const back=await MW.api.load('BattleTest');const d=MW.SceneEngine.decode(back.doc.rgl.split('\\n')[n-1]),l=d.layers.find(x=>x.extra?.battleLog);
      return [l.keys[0].x,l.extra.battleLog.moves[0].amount,d.layers.some(x=>x.src==='切勿丢失'),d.markers.some(x=>x.name==='保留手调'),d.markers.length];}""",line)
    assert restored==[981,30,True,True,4],restored
    print('PASS 取消、新建、原位更新、原剧本完整、保存重读保留手调镜头、标记和叠加图层',flush=True)
    ev('async n=>{await MW.Composer.editTimeline(n)}',line);wait("()=>document.body.dataset.cmPage==='edit'&&!!MW.Composer.linkedLine")
    click('#cmControls [data-cm=openBattle]');cmd('lineup');assert el('[data-bt="place:2"]').is_disabled();cmd('start')
    unit(1);assert el('[data-bt-cell="D4"]').is_disabled();cell('C4');cell('D4');cmd('stepBack');cell('D4');unit(2)
    snapshot(page,'battle-path');cmd('attack');el('#btDamage').fill('8');cmd('save');assert row(4).count()==1 and row(5).count()==1
    mode('pro');mode('battle');click('#btUndo');assert row(4).count()==0 and row(5).count()==0;click('#btRedo');assert el('[data-bt-cell="D4"]').get_attribute('data-unit')=='1'
    cmd('row:4');cmd('before');el('#btText').fill('这一次，轮到我了！');el('#btSeconds').fill('1.2');cmd('save')
    assert ev("()=>Array.from(document.querySelectorAll('[data-bt-row]'),e=>+e.dataset.btRow)")==[1,3,2,6,4,5]
    cmd('row:6');snapshot(page,'battle-dialogue');cmd('reset');unit(1);unit(2);cmd('interact');el('#btGesture').select_option('bow');cmd('save')
    unit(2);cell('E2');cmd('walk');cmd('save');assert el('[data-bt-cell="E2"]').get_attribute('data-unit')=='2'
    box=el('#btCanvas').bounding_box();x,y=box['x']+120,box['y']+96
    page.mouse.move(x,y);page.mouse.down();page.mouse.move(x+70,y-16,steps=3);page.mouse.up();cmd('viewIn');cmd('row:7');geometry()
    click('#btPost');confirm();wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy")
    assert not ev('()=>MW.BattleWorkspace.unsaved')
    checked=ev("""async n=>{const cp=structuredClone(MW.S.doc);cp.meta.name='BoardTest';await MW.api.save('BoardTest',cp);
      const back=await MW.api.load('BoardTest'),d=MW.SceneEngine.decode(back.doc.rgl.split('\\n')[n-1]);
      const b=d.layers.find(l=>l.extra?.battleLog).extra.battleLog,p=MW.BattleScene.compile(b,d.fps),say=p.items[3],walk=p.items[4];
      const sample=t=>MW.BattleScene.sample(b,d.fps,t);
      return [d.markers.length,b.moves[3].text,say.end===walk.start,sample(say.end-1).move.kind,sample(walk.start).move.kind,
        b.moves[6].gesture,p.hp,p.tiles.slice(0,2),b.view.yaw!==0,b.view.zoom,b.skills[3].flightFrames.length,b.skills[3].castFrames.length];}""",line)
    assert checked==[9,'这一次，轮到我了！',True,'say','walk','bow',[145,72,94],[[0,1],[1,-1]],True,1.1,1,1],checked
    assert ev('n=>MW.lines().filter((s,i)=>i!==n-1).join("\\n")',line)==raw
    print('PASS 角色持有技能、候场、三段技能、手选原剧本对白、前插对白、两步走位攻击、独立移动、互动、运镜和保存重读',checked,flush=True)
    # A new edit elsewhere must not be silently overwritten by the detached session.
    mode('battle');click('#btContinue');cmd('row:1');el('#btDamage').fill('12');cmd('edit');mode('pro')
    ev("""async n=>{await MW.mutateScript(rows=>{rows[n-1]='[小白]:这句已经变了。';return rows},'测试外部编辑',{select:n});}""",line)
    mode('battle');click('#btPost');wait("()=>document.querySelector('#btStatus').innerText.includes('原行有变化')")
    assert ev("n=>MW.getLine(n)==='[小白]:这句已经变了。'&&MW.BattleWorkspace.unsaved",line)
    ev('async()=>{await MW.replaceProject(()=>MW.api.sample())}');window()
    assert el('#btCreate').is_visible() and not el('#btContinue,#battleEditor').count() and not ev('()=>MW.BattleWorkspace.unsaved')
    click('#btCreate');assert el('[data-bt="lineup"]').is_visible()
    # A cold commit must work even when the composer has never been entered in this project.
    assert not ev('()=>MW.Composer.doc');cmd('lineup');cell('B4');cell('F2');cmd('start');add(15)
    click('#btPost');confirm();wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    assert ev('()=>MW.lines().filter((s,i)=>i!==MW.S.selection.line-1).join("\\n")')==raw
    print('PASS 原行冲突保护、切换工程清空排演、首次直接写入',flush=True)
    # A selected battle is a possible source, not the default for a new script.
    previous=ev('()=>MW.S.doc.rgl')
    assert ev("""()=>{
      const layer=MW.Composer.layer,log=layer.extra.battleLog;
      try{
        layer.extra.battleLog={};
        if(MW.Composer.currentBattle())return false;
        layer.extra.battleLog=log;layer.lock=true;
        return !MW.Composer.currentBattle();
      }finally{layer.lock=false;layer.extra.battleLog=log;}
    }""")
    mode('battle');assert el('#btContinue').is_visible() and el('#btCreate').is_visible()
    click('#btCreate');assert el('.bt-door').count()==3 and not el('[data-bt-row]').count()
    assert el('#btPosition').inner_text()=='等待布阵' and not ev('()=>MW.BattleWorkspace.unsaved')
    cmd('lineup');cell('B4');cell('F2');cmd('start');add(27)
    assert ev('()=>MW.S.doc.rgl')==previous and ev('()=>MW.Composer.layer.extra.battleLog.moves[0].amount')==15
    assert 'HP 73' in row(1).inner_text() and el('#btPost').inner_text()=='转到专业模式'
    print('PASS 选中已有战斗后另建从零步开始，旧日志伤害 15 不变，新稿伤害 27，锁定或缺少行动的旧层不拦截新建',flush=True)


if __name__=='__main__':run(battle)
