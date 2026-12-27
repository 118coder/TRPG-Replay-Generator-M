"""Real controls and isolated project: record, revise, replay, save and post-produce."""
import base64
from test_round92_layout import run, snapshot, idle


def battle(page,url):
    ev,wait,el=page.evaluate,page.wait_for_function,page.locator
    click=lambda q:el(q).click()
    pick=lambda stage,i:click(f'[data-bt-pick={stage}][data-id="{i}"]')
    cmd=lambda name:click(f'[data-bt="{name}"]')
    tab=lambda name:click(f'[data-bt-tab="{name}"]')
    def row(i):return el(f'[data-bt-row="{i}"]')
    def confirm():click('dialog.cm-review-dialog[open] [data-review-ok]')
    def add(amount,skill=1,shot='push',target=2):
        pick('actor',1);pick('skill',skill);el('#btDamage').fill(str(amount));el('#btShot').select_option(shot);pick('target',target)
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
    tab('cast');el('#btHp').fill('145');el('#btHp').blur();assert el('#btHp').input_value()=='145'
    cmd('add');el('#btName').fill('支援');el('#btName').blur();el('#btFiles').set_input_files(image('member.png','orange'))
    wait("()=>document.querySelector('#btPortrait').value.startsWith('@texture/')")
    tab('skills');cmd('add');el('#btFiles').set_input_files([image('spark10.png','red'),image('spark2.png','lime')]);wait("()=>document.querySelector('#btStyle').value==='frames'")
    tab('act');add(6,4,'wide',3);assert 'HP 94' in row(3).inner_text();cmd('row:3');cmd('up')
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
    # A hand-authored camera position and a separate layer must survive log revisions.
    ev("""()=>{const d=MW.Composer.doc,l=MW.Composer.layer;l.keys[0].x=981;
      d.layers.push({...structuredClone(l),id:7,uid:MW.SceneEngine.newId('layer'),type:'文字',name:'备注',src:'切勿丢失',extra:{},keys:[MW.SceneEngine.numKey(0)]});
      d.markers.push({name:'保留手调',t:1});}""")
    click('#cmControls [data-cm=openBattle]');cmd('row:1');el('#btDamage').fill('42');cmd('edit');click('#btPost')
    click('dialog.cm-review-dialog[open] [value=no]');assert ev('()=>MW.S.doc.rgl')==raw
    click('#btPost');confirm();wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    line=ev('()=>MW.S.selection.line');assert ev('()=>MW.lines().length')==len(raw.split('\n'))+1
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


if __name__=='__main__':run(battle)
