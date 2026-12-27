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
    def geometry():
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
    raw=ev("""async()=>{MW.Dialogs.close();await MW.setMode('stage');return MW.S.doc.rgl}""")
    click('#cmRack [data-cm=battleNew]');el('#btForm').wait_for();assert el('#btPost').is_disabled()
    assert ev('()=>{const B=MW.Features.Composer.BattleDocument,b=B.build(B.blank(),30);return b.board.keys.length===1&&MW.SceneEngine.pose(b.board,0).s===100}')
    assert '图层缺少关键帧' not in el('#toastRoot').inner_text()
    snapshot(page,'battle-home');cmd('lineup');el('[data-bt-on="2"]').uncheck();assert el('[data-bt="start"]').is_disabled()
    el('[data-bt-on="2"]').check();cmd('start');assert el('#btMap [data-bt-cell]').count()==35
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
    cmd('cards');tab('cast');snapshot(page,'battle-card');el('#btHp').fill('145');el('#btHp').blur();assert el('#btHp').input_value()=='145'
    cmd('add');el('#btName').fill('支援');el('#btName').blur();el('#btFiles').set_input_files(image('member.png','orange'))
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
    cmd('lineup');el('[data-bt-on="3"]').check();cmd('start');unit(3);unit(1);assert el('[data-bt="attack"]').is_disabled();cmd('reset')
    add(6,4,'wide',3);assert 'HP 94' in row(3).inner_text();cmd('row:3');cmd('up')
    assert ev("()=>Array.from(document.querySelectorAll('[data-bt-row]'),e=>+e.dataset.btRow)")==[1,3,2]
    click('#btApply');el('#modalRoot.open').wait_for(state='hidden');wait("()=>!!MW.Composer.layer?.extra?.battleLog&&document.body.dataset.cmPage==='edit'")
    assert el('#modalRoot').get_attribute('aria-hidden')=='true' and el('#cmControls [data-cm=openBattle]').is_visible()
    snapshot(page,'battle-stage1024');assert ev('()=>MW.S.doc.rgl')==raw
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
    click('#cmControls [data-cm=openBattle]');cmd('row:1');el('#btDamage').fill('42');cmd('edit');click('#btPost')
    click('dialog.cm-review-dialog[open] [value=no]');assert ev('()=>MW.S.doc.rgl')==raw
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
    click('#cmControls [data-cm=openBattle]');cmd('lineup');assert el('[data-bt-on="2"]').is_disabled();cmd('start')
    unit(1);assert el('[data-bt-cell="D4"]').is_disabled();cell('C4');cell('D4');cmd('stepBack');cell('D4');unit(2)
    snapshot(page,'battle-path');cmd('attack');el('#btDamage').fill('8');cmd('save');assert row(4).count()==1 and row(5).count()==1
    click('#btUndo');assert row(4).count()==0 and row(5).count()==0;click('#btRedo');assert el('[data-bt-cell="D4"]').get_attribute('data-unit')=='1'
    cmd('row:4');cmd('before');el('#btText').fill('这一次，轮到我了！');el('#btSeconds').fill('1.2');cmd('save')
    assert ev("()=>Array.from(document.querySelectorAll('[data-bt-row]'),e=>+e.dataset.btRow)")==[1,3,2,6,4,5]
    cmd('row:6');snapshot(page,'battle-dialogue');cmd('reset');unit(1);unit(2);cmd('interact');el('#btGesture').select_option('bow');cmd('save')
    unit(2);cell('E2');cmd('walk');cmd('save');assert el('[data-bt-cell="E2"]').get_attribute('data-unit')=='2'
    box=el('#btCanvas').bounding_box();x,y=box['x']+120,box['y']+96
    page.mouse.move(x,y);page.mouse.down();page.mouse.move(x+70,y-16,steps=3);page.mouse.up();cmd('viewIn');cmd('row:7');geometry()
    click('#btPost');confirm();wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy")
    checked=ev("""async n=>{const cp=structuredClone(MW.S.doc);cp.meta.name='BoardTest';await MW.api.save('BoardTest',cp);
      const back=await MW.api.load('BoardTest'),d=MW.SceneEngine.decode(back.doc.rgl.split('\\n')[n-1]);
      const b=d.layers.find(l=>l.extra?.battleLog).extra.battleLog,p=MW.BattleScene.compile(b,d.fps),say=p.items[3],walk=p.items[4];
      const sample=t=>MW.BattleScene.sample(b,d.fps,t);
      return [d.markers.length,b.moves[3].text,say.end===walk.start,sample(say.end-1).move.kind,sample(walk.start).move.kind,
        b.moves[6].gesture,p.hp,p.tiles.slice(0,2),b.view.yaw!==0,b.view.zoom,b.skills[3].flightFrames.length,b.skills[3].castFrames.length];}""",line)
    assert checked==[9,'这一次，轮到我了！',True,'say','walk','bow',[145,72,94],[[0,1],[1,-1]],True,1.1,1,1],checked
    assert ev('n=>MW.lines().filter((s,i)=>i!==n-1).join("\\n")',line)==raw
    print('PASS 角色持有技能、候场、三段技能、手选原剧本对白、前插对白、两步走位攻击、独立移动、互动、运镜和保存重读',checked,flush=True)


if __name__=='__main__':run(battle)
