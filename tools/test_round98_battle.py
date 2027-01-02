"""Manual turns at the board, script, save and frame-sampling boundaries."""
from test_round92_layout import run, snapshot, idle


def exercise(page, url):
    ev, wait, q, press = page.evaluate, page.wait_for_function, page.locator, page.keyboard.press
    def click(selector): q(selector).click()
    def cmd(key): click(f'[data-bt="{key}"]')
    def tool(key): click(f'[data-tool="{key}"]')
    def unit(i): click(f'#btMap [data-unit="{i}"]')
    def cell(name): click(f'[data-bt-cell="{name}"]')
    def at(i, name): assert q(f'#btMap [data-unit="{i}"]').get_attribute('data-bt-cell') == name
    def turn(n): assert f'第 {n} 回合' in q('.bt-turn').inner_text(), q('#btForm').inner_text()
    def count(n): assert q('[data-bt-row]').count() == n, q('#btLog').inner_text()
    def mode(m): click(f'#modeSwitch [data-mode="{m}"]'); wait('m=>MW.S.mode===m', arg=m)
    def fast(tiles, end=False):
        ev('''([tiles,end])=>{
          for(const name of tiles){const el=document.querySelector(`[data-bt-cell="${name}"]`);
            if(el.disabled||el.dataset.unit)throw Error(`Not a free neighbour: ${name}`);el.click()}
          if(end) document.querySelector('[data-bt=round]').click();
        }''',[tiles,end])
    page.emulate_media(reduced_motion='no-preference')
    page.goto(url+'?mode=battle&skin=studio&theme=dark&tauri=1',wait_until='domcontentloaded')
    page.locator('#btCreate').click()
    q('[data-bt=lineup]').wait_for();idle(page);raw=ev('()=>MW.S.doc.rgl')
    cmd('lineup');cell('B4');cell('F2');cmd('start');turn(1);assert q('[data-bt=round]').is_disabled()
    # Observe the real projector outputs, not just DOM text or the intended endpoint.
    ev('''()=>{const orig=MW.Rules;window.tilesSeen=[];window.untrace=()=>{MW.Rules=orig};
      const observe=(req,result)=>{
        if(req.kind==='walk'&&req.path?.length){
          const xy=result.figures.find(f=>f.index===req.actor).tile;
          if(xy.every(Number.isInteger)&&String(xy)!==String(tilesSeen.at(-1)))tilesSeen.push(xy);
        }return result;};
      MW.Rules={...orig,
        battleFrame:req=>observe(req,orig.battleFrame(req)),
        call(op,req){const result=orig.call(op,req);return op==='battle.frame'?observe(req,result):result;}};
    }''')
    unit(1);assert q('[data-bt-cell=D4]').is_disabled() and q('[data-bt-cell=C3]').is_disabled()
    loop=['C4','C3','B3','B4','C4'];fast(loop);at(1,'C4');count(0)
    path=[[-1,1],[-1,0],[-2,0],[-2,1],[-1,1]]
    assert q('.bt-trail').inner_text()==' → '.join(['B4']+loop)
    wait('()=>tilesSeen.length>=6');assert ev('()=>tilesSeen')==[[-2,1]]+path,ev('()=>tilesSeen')
    assert q('[data-bt-cell=B4]').is_enabled() and not q('[data-bt-cell=B4]').get_attribute('data-unit')
    snapshot(page,'manual-walk');mode('normal');mode('battle');at(1,'C4')
    press('Backspace');at(1,'B4');press('Control+z');at(1,'B3');press('Control+y');at(1,'B4')
    cmd('stepBack');at(1,'B3');click('#btRedo');at(1,'B4');click('#btRedo');at(1,'C4')
    q('#btFilter').fill('甲乙');press('Backspace');assert q('#btFilter').input_value()=='甲';at(1,'C4')
    q('#btFilter').fill('');q('#btFilter').blur();press('Shift+Backspace');at(1,'C4')
    ev('''()=>{for(const extra of [{repeat:true},{isComposing:true}])document.body.dispatchEvent(new KeyboardEvent('keydown',{key:'Backspace',bubbles:true,...extra}))}''');at(1,'C4')
    cmd('emptyPath');at(1,'B4');press('Control+y');at(1,'C4');cell('D4');assert q('#btRedo').is_disabled()
    cmd('reset');unit(1);ev('()=>{tilesSeen.length=0}');fast(loop,True);count(1);turn(2);at(1,'C4')
    assert q('[data-bt=round]').is_disabled() and not q('#btMap .actor').count()
    wait('()=>tilesSeen.length>=6');assert ev('()=>tilesSeen')==[[-2,1]]+path,ev('()=>tilesSeen');ev('()=>untrace()')
    click('#btUndo');count(0);turn(1);at(1,'B4');click('#btRedo');turn(2);count(1);at(1,'C4')
    cmd('row:1');cmd('delete');count(0);turn(1);click('#btUndo');count(1);turn(2)
    cmd('row:1');press('Backspace');at(1,'B4');cmd('reset');at(1,'C4');turn(2)
    print('PASS 连点绕圈、折返、重走起点、两次透视轨迹、输入与按键保护、逐格撤销重做、回合原子撤销和回改',flush=True)
    page.set_viewport_size({'width':1024,'height':680});unit(2);cell('E2');cmd('walk');q('#btSeconds').fill('1.1');q('#btShot').select_option('orbit')
    cell('E3');cmd('stepBack');assert q('#btSeconds').input_value()=='1.1' and q('#btShot').input_value()=='orbit'
    cmd('save');turn(2);count(2);unit(2);cell('E3');unit(1);snapshot(page,'before-attack-small');cmd('attack')
    assert q('#btActor').is_disabled() and not q('[data-bt=round]').count()
    q('#btDamage').fill('170');press('Backspace');assert q('#btDamage').input_value()=='17';at(2,'E3');cmd('save')
    turn(2);count(4);assert 'HP 83' in q('[data-bt-row="4"]').inner_text()
    click('#btUndo');count(2);at(2,'E2');click('#btRedo');count(4);at(2,'E3')
    unit(1);cmd('say');q('#btText').fill('轮到我了！');cmd('save');turn(2);count(5)
    duration=q('#btSeek').get_attribute('max');cmd('round');turn(3);count(5)
    assert q('#btSeek').get_attribute('max')==duration and not q('#btMap .actor').count()
    click('#btUndo');turn(2);count(5);click('#btRedo');turn(3);cmd('home');cmd('lineup');cmd('start');turn(3)
    assert ev('()=>MW.S.doc.rgl')==raw
    page.set_viewport_size({'width':1280,'height':720});snapshot(page,'next-turn')
    cmd('script');code=q('#btCode');assert '(3,4)>(3,3)>(2,3)>(2,4)>(3,4)' in code.input_value(),code.input_value()
    for lang in ['en','ja','ko','zh-Hant','zh']:
        q('#btLang').select_option(lang);assert '(3,4)>(3,3)>(2,3)>(2,4)>(3,4)' in code.input_value();tool('check');assert not q('footer [data-tool=expand]').count()
    snapshot(page,'script-path');tool('apply');turn(3);count(5);assert ev('()=>MW.S.doc.rgl')==raw
    click('#btPost');click('dialog.cm-review-dialog[open] [data-review-ok]');wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    restored=ev(r'''async()=>{const copy=structuredClone(MW.S.doc),n=MW.S.selection.line;copy.meta.name='TurnLoop98';
      await MW.api.save('TurnLoop98',copy);const r=await MW.api.load('TurnLoop98');
      const d=MW.SceneEngine.decode(r.doc.rgl.split('\n')[n-1]),log=d.layers.find(l=>l.extra?.battleLog).extra.battleLog;
      const plan=MW.BattleScene.compile(log,d.fps),m=plan.items[0];
      const samples=Array.from({length:6},(_,i)=>MW.BattleScene.sample(log,d.fps,(m.end-1)*i/5).figures.find(f=>f.index===0).tile.map(v=>+v.toFixed(9)));
      return [log.endedRound,log.moves.map(m=>m.round),log.moves[0].path,log.moves[1].ms,log.moves[1].shot,plan.hp,plan.tiles,samples,d.markers.length,plan.total];
    }''')
    assert restored==[2,[1,2,2,2,2],path,1100,'orbit',[83,100],[[-1,1],[1,0]],[[-2,1]]+path,5,int(duration)+1],restored
    ev('async()=>await MW.Composer.editTimeline(MW.S.selection.line)');wait("()=>document.body.dataset.cmPage==='edit'&&!!MW.Composer.linkedLine")
    click('#cmControls [data-cm=openBattle]');turn(3);count(5);at(2,'E3');at(1,'C4')
    print('PASS 同回合多次走位、技能、对白、五语逐格往返、工程重开与逐帧采样',restored,flush=True)
    # The old one-point shorthand must never commit or translate a guessed route.
    cmd('script');old='// 注释\n\n【小黑:移动=（1,5）】';code.fill(old);q('#btLang').select_option('en');assert code.input_value()==old and q('#btLang').input_value()=='zh'
    tool('apply');assert code.input_value()==old and '第 3 行' in q('#btTool footer').inner_text();snapshot(page,'check-old-route')
    tool('expand');assert code.input_value().startswith('// 注释\n\n') and '>' in code.input_value() and code.is_visible()
    code.fill('【小白:移动=(3,4)】');press('Control+End');click('[data-choose-cell]')
    assert q('.bt-neighbours button').all_inner_texts()==['B4','D4','C3','C5'];q('.bt-neighbours button').nth(2).click()
    assert code.input_value().endswith('【小白:移动=(3,3)】');tool('apply');turn(1);at(1,'C3');click('#btUndo');turn(3);count(5)
    unit(1);cell('C3');unit(2);cmd('round');turn(4);count(6);assert '移动' in q('#btLog [data-bt-row]').last.inner_text()
    print('PASS 省略路线不静默补格，按插入行站位选相邻格，更换脚本可撤销，选目标不自动出手',flush=True)
    click('#btNew');click('dialog.cm-review-dialog[open] [data-review-ok]');cmd('script');tool('map');q('#btCols').fill('20');q('#btRows').fill('20');tool('apply');tool('cancel');cmd('lineup');cell('B4');cell('F2');cmd('start')
    page.emulate_media(reduced_motion='reduce');unit(1);fast(['B'+str(i) for i in range(5,20)]+[chr(i)+'19' for i in range(67,84)]);at(1,'S19')
    q('[data-bt-cell=S19]').scroll_into_view_if_needed();get_scroll="()=>{const n=document.querySelector('.bt-map-scroll');return [n.scrollLeft,n.scrollTop]}"
    pos=ev(get_scroll);assert min(pos)>0;cell('T19');assert ev(get_scroll)==pos;press('Backspace');assert ev(get_scroll)==pos;at(1,'S19')
    assert ev("()=>document.querySelector('.bt-trail').scrollLeft>0");snapshot(page,'long-route')
    cmd('round');turn(2);count(1);at(1,'S19');assert ev(get_scroll)==pos
    print('PASS 20×20 长路线、滚动保持、减弱动态效果、撤回与落点',flush=True)


if __name__=='__main__':run(exercise)
