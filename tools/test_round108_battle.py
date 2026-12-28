"""Skill sound is an Audio library reference. Listen for real browser playback, not just a call to play()."""
import test_round92_layout as layout


def exercise(page,url):
    q,ev,wait=page.locator,page.evaluate,page.wait_for_function
    def cmd(k):q(f'[data-bt="{k}"]').click()
    def seek(selector,n):q(selector).evaluate("(el,n)=>{el.value=n;el.dispatchEvent(new Event('input'))}",n)
    def skill():q('[data-bt-tab=skills]').click();cmd('item:0')
    def count():return ev('()=>heard.length')
    def heard(n):wait('n=>heard.length>=n',arg=n);assert count()==n
    def quiet():wait('()=>heard.every(el=>el.paused)')
    def cell(k):q(f'#btMap [data-bt-cell="{k}"]').click()
    page.add_init_script("localStorage.setItem('mw.autosave','off')")
    page.goto(url+'?mode=battle&theme=light&skin=echo',wait_until='domcontentloaded')
    q('#btCreate').wait_for();wait('()=>!MW.S.ui.compileBusy&&!!MW.S.tl&&MW.Rules.ready')
    names=ev('''()=>{
      MW.S.sound=true;window.heard=[];window.onsets=[];const original=HTMLMediaElement.prototype.play;
      const seen=new WeakSet();HTMLMediaElement.prototype.play=function(...args){
        if(!seen.has(this)){
          seen.add(this);
          if(!this.muted&&this.volume)onsets.push(this.currentTime);
          this.addEventListener('playing',()=>{if(!this.muted&&this.volume>0)heard.push(this)});
        }
        return original.apply(this,args);
      };
      return MW.S.summary.mediaByType.Audio;
    }''')
    skill();pick=q('#btSkillSound');sound='音效_雷'
    assert sound in names and pick.input_value()=='' and pick.locator('option').all_text_contents()==['无音效',*names],names
    pick.select_option(sound);assert ev('()=>MW.EditWorkspace.battleLibrary.skills[0].sound')==sound
    page.mouse.move(1,1);layout.snapshot(page,'01-sound')
    cmd('demo');heard(1);layout.snapshot(page,'02-play');seek('#btDemo input',2);quiet();cmd('demoClose')
    pick.select_option('');assert ev('()=>!("sound" in MW.EditWorkspace.battleLibrary.skills[0])')
    cmd('demo');wait('()=>+document.querySelector("#btDemo input").value>3');cmd('demoClose');assert count()==1
    q('#btUndo').click();assert pick.input_value()==sound
    q('#btRedo').click();assert pick.input_value()==''
    pick.select_option(sound);page.keyboard.press('Control+s')
    wait('()=>MW.S.ui.lastSaved&&!MW.S.ui.saving&&!MW.S.ui.dirty');title=ev('()=>MW.S.doc.meta.name')
    ev('async name=>{await MW.replaceProject(()=>MW.api.load(name))}',title);q('#btDatabase').wait_for()
    assert ev('()=>MW.EditWorkspace.battleLibrary.skills[0].sound')==sound
    print('PASS 只列媒体库音效、试播一次、拖动停声、清空、撤销重做和工程卡库保存重读',flush=True)
    q('#btCreate').click();cmd('cards');skill();assert pick.input_value()==sound
    pick.select_option('音效_翻页');cmd('doneCards');cell('B4');cell('F2');cmd('start')
    assert ev('()=>MW.EditWorkspace.battleLibrary.skills[0].sound')==sound
    cell('B4');cell('F2');cmd('attack');cmd('save');heard(2);seek('#btSeek',0);quiet()
    cmd('script');code=q('#btCode');q('#btLang').select_option('ko');line=code.input_value().strip()
    assert '공격' in line and '弧光斩' in line and '音效' not in line,line
    code.fill(line+'\n[小白:공격=小黑,弧光斩,25]');q('[data-tool=check]').click();seek('#btCodeSeek',0)
    assert count()==2
    q('#btRunCode').click();heard(3);q('#btRunCode').click();quiet();q('[data-tool=apply]').click()
    assert q('[data-bt-row]').count()==2
    seek('#btSeek',0);n=count();q('#btPlay').click();heard(n+2);quiet()
    assert ev('()=>heard.at(-1)!==heard.at(-2)') and count()==n+2
    seek('#btSeek',0);seek('#btSeek',7);seek('#btSeek',0);ev('()=>{MW.S.sound=false}')
    q('#btPlay').click();wait('()=>+document.querySelector("#btSeek").value>5');seek('#btSeek',0);assert count()==n+2
    ev('()=>{MW.S.sound=true}');print('PASS 实操发布、韩语脚本预览与暂停、连放两次、拖动静音、总开关和本场隔离',flush=True)
    q('#btPost').click();q('dialog.cm-review-dialog[open] [data-review-ok]').click()
    wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    rows=ev(r'''async()=>{
      const E=MW.SceneEngine,n=MW.S.selection.line,copy=structuredClone(MW.S.doc);copy.meta.name='Sound108';
      await MW.api.save('Sound108',copy);const project=await MW.api.load('Sound108');
      const scene=E.decode(project.doc.rgl.split('\n')[n-1]);
      const layer=scene.layers.find(l=>l.extra?.battleLog),log=layer.extra.battleLog;
      const cue=MW.S.tl.cues.find(c=>c.line===n&&c.kind==='compose'),clips=c=>[...MW.BattleSound.clips(c)];
      const rows=clips(cue).map(c=>[c.src,c.start-cue.start,c.end-cue.start]);
      if(clips({...cue,muted:true}).length)throw Error('muted cue');
      const doc=E.cueDoc(cue),l=doc.layers.find(x=>x.extra?.battleLog);l.hidden=true;
      try{if(clips(cue).length)throw Error('hidden board')}finally{l.hidden=false}
      const A=MW.Stage.compositeTools,g=document.createElement('canvas').getContext('2d');
      window.drawBattle=(t,play)=>{E.render(g,scene,t,play,'test108');A.releaseVideos()};
      return [log.skills[0].sound,scene.layers.length,rows,MW.BattleScene.compile(log,scene.fps).sounds];
    }''')
    assert rows[0]=='音效_翻页' and rows[1]==1 and len(rows[2])==len(rows[3])==2,rows
    assert rows[2]==[[s['src'],s['start'],s['end']] for s in rows[3]],rows
    n=count();ev('()=>drawBattle(0,false)');assert count()==n
    for s in rows[3]:
        # A slow preview can cross the attack boundary by four frames. Even this
        # 200 ms paper sound must start intact, not from the last few samples.
        t=s['start']+4
        # Stop presenting frame zero once the element has actually played. The
        # application's idle repaint can independently release a video between RAFs.
        wait('([t,n])=>{if(heard.length>n)return true;drawBattle(t,true);return false}',arg=[t,n]);n+=1
        assert ev('()=>onsets.at(-1)')==0
        ev('t=>drawBattle(t,false)',t);quiet();assert count()==n
        ev('t=>{drawBattle(t+15,true);drawBattle(t+15,false)}',t);assert count()==n
    print('PASS 专业模式存档重开，无附加层，演出台两次真实播放，静止/隐藏/静音不响',rows,flush=True)


if __name__=='__main__':layout.run(exercise)
