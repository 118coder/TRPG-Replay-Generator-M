"""Battle cameras: compare actual projected frames, UI operations, save and reopen."""
import json
import test_round92_layout as layout


PROFILES = r'''()=>{
  const B=MW.Features.Composer.BattleDocument,S=MW.BattleScene;
  const base=B.blank(),out=[],at=(log,p)=>{const n=S.compile(log,30).total;return S.sample(log,30,Math.round(p*(n-1)))};
  const check=(v,msg)=>{if(!v)throw Error(msg)};
  const path=Array.from({length:32},(_,i)=>[[-1,1],[-1,0],[-2,0],[-2,1]][i%4]);
  for(const n of [1,2,3,4,5,6,7,8,9,10,11,12,13,16,32]){
    const move={id:1,kind:'walk',actor:1,target:1,round:1,path:path.slice(0,n),ms:Math.max(600,Math.min(8000,420*n)),shot:'push'};
    const log={...base,moves:[move]},plan=S.compile(log,30),start=at(log,0),mid=at(log,.5),end=at(log,1),camera=mid.camera;
    check(camera.walkTier===Math.min(n,12)&&plan.camera.every(k=>k[1]===960&&k[2]===540&&k[3]===100),'tier/key '+n);
    check(String(plan.tiles[0])===String(path[n-1])&&String(start.grid)===String(end.grid),'endpoint '+n);
    if(n>12)check(camera.distance===out[11].distance&&camera.pitch===out[11].pitch,'cap '+n);
    else if(n>1)check(camera.distance<out[n-2].distance,'monotonic '+n);
    let maxDrift=0,peakFrame=0,last=start.grid;
    for(let i=0;i<plan.total;i++){
      const sample=S.sample(log,30,i),grid=sample.grid;
      for(let y=0;y<grid.length;y++)for(let x=0;x<grid[y].length;x++){
        const d=([u,v])=>Math.hypot(grid[y][x][0]-u,grid[y][x][1]-v);
        maxDrift=Math.max(maxDrift,d(start.grid[y][x]));peakFrame=Math.max(peakFrame,d(last[y][x]));
      }
      last=grid;
    }
    if(n===1){
      check(maxDrift===0,'one-step drift');
      const old=B.build(log,30);old.board.keys=plan.legacyCamera.map(k=>MW.SceneEngine.numKey(...k));
      const updated=B.build(log,30,old.doc,old.board.id);check(updated.regenerate&&updated.board.keys.length===2,'automatic keys');
      old.board.keys[1].s=117;const custom=B.build(log,30,old.doc,old.board.id);
      check(!custom.regenerate&&custom.board.keys[1].s===117,'edited keys');
    }
    const orbit=at({...log,moves:[{...move,shot:'orbit'}]},.5).camera;
    if(n>12)check(orbit.yaw===out[11].arc,'orbit cap');
    out.push({n,tier:camera.walkTier,distance:camera.distance,pitch:camera.pitch,arc:orbit.yaw,maxDrift,peakFrame,total:plan.total});
  }
  const board={...base,version:3,map:{cols:7,rows:5,rotation:0},cast:base.cast.map((a,i)=>({...a,faceCamera:i===0}))};
  const rotation={id:1,kind:'rotate',actor:0,target:0,round:1,ms:1500,shot:'wide',degrees:180};
  const spin={...board,moves:[rotation]},a=at(spin,0),b=at(spin,.5),c=at(spin,1),fig=(f,i)=>f.figures.find(m=>m.index===i);
  check(a.grid[0][0][0]<a.grid[0][1][0]&&b.grid[0][1][1]>b.grid[0][0][1]&&c.grid[0][0][0]>c.grid[0][1][0],'orientation');
  check(fig(a,0).widthScale===1&&fig(b,0).widthScale===1&&fig(c,0).widthScale===1&&Math.abs(fig(b,1).widthScale)<.1&&fig(c,1).widthScale===-1,'facing');
  check(JSON.stringify(b)===JSON.stringify(at(spin,.5)),'scrub');
  return out;
}'''


def exercise(page,url):
    q,ev,wait=page.locator,page.evaluate,page.wait_for_function
    def cmd(k):q(f'[data-bt="{k}"]').click()
    def tool(k):q(f'[data-tool="{k}"]').click()
    def cell(k):q(f'#btMap [data-bt-cell="{k}"]').click()
    def shot(name):
        page.mouse.move(3,3);layout.snapshot(page,name)
    def seek(n):q('#btSeek').evaluate("(e,n)=>{e.value=n;e.dispatchEvent(new Event('input'))}",n)
    def photo():return ev('''()=>{
        const c=document.querySelector('#btCanvas'),g=c.getContext('2d');
        window.beforeShot=g.getImageData(0,0,c.width,c.height).data;
        return c.toDataURL().length;
    }''')
    page.add_init_script("localStorage.setItem('mw.autosave','off')")
    page.goto(url+'?mode=battle&skin=echo&theme=light',wait_until='domcontentloaded')
    q('#btCreate').wait_for();wait('()=>!!MW.S.tl&&!MW.S.ui.compileBusy')
    profiles=ev(PROFILES)
    (layout.REPORT/'profiles.json').write_text(json.dumps(profiles,indent=2),encoding='utf8')
    print('PASS 逐帧检查 1–12、13、16、32 步，走一格棋盘 0px 漂移、路线完整、旧自动镜头升级和手调保留，正/反面独立',flush=True)
    ev('''()=>{const orig=MW.Rules,observe=(req,res)=>{window.projected={...res,shot:req.shot};return res};
      MW.Rules={...orig,
        battleFrame:req=>observe(req,orig.battleFrame(req)),
        call(op,req){const res=orig.call(op,req);return op==='battle.frame'?observe(req,res):res;}}}''')
    cmd('item:1');assert q('#btFaceCamera').is_checked();q('#btFaceCamera').uncheck();shot('01-card')
    assert ev('()=>MW.EditWorkspace.battleLibrary.cast[1].faceCamera===false')
    q('#btCreate').click();cmd('cards');cmd('item:1');assert not q('#btFaceCamera').is_checked();q('#btFaceCamera').check()
    cmd('doneCards');cell('B4');cell('F2');cmd('map');q('#btMapDegrees').fill('365');assert q('[data-tool=apply]').is_disabled()
    q('#btMapDegrees').fill('30');assert q('#btMapLens').is_visible() and ev('()=>projected.camera.rotation')==30
    shot('02-map');tool('apply');cmd('start');cmd('rotate');q('#btDegrees').fill('-90');q('#btSeconds').fill('1.2')
    assert ev('()=>projected.camera.rotation')==-60;shot('03-rotate');cmd('save');seek(0)
    assert ev('()=>projected.camera.rotation')==30 and q('[data-bt-row]').count()==1
    seek(35);assert ev('()=>projected.camera.rotation')==-60
    cmd('row:1');q('#btDegrees').fill('60');cmd('edit');seek(35);assert ev('()=>projected.camera.rotation')==90
    q('#btUndo').click();assert ev('()=>projected.camera.rotation')==-60
    q('#btRedo').click();assert ev('()=>projected.camera.rotation')==90
    cmd('row:1');cmd('delete');assert not q('[data-bt-row]').count();q('#btUndo').click()
    cell('B4');cell('C4');q('#btShot').select_option('third');cmd('round');wait("()=>projected.shot==='third'")
    cell('C4');cell('F2');cmd('attack');q('#btDamage').fill('18');q('#btShot').select_option('shoulder');cmd('save')
    assert q('[data-bt-row]').count()==3 and 'HP 82' in q('[data-bt-row="3"]').inner_text()
    cmd('row:3');assert q('#btShot option').count()==6
    photos=set()
    for mode in ['wide','push','orbit','shoulder','first','third']:
        q('#btShot').select_option(mode);cmd('edit');seek(57);layout.idle(page)
        assert ev('()=>projected.shot')==mode
        assert ev('()=>projected.figures.find(a=>a.index===0).hidden')==(mode=='first')
        assert not ev('()=>projected.figures.find(a=>a.index===1).hidden')
        shot('04-'+mode);preview=photo();photos.add(preview);state=ev('()=>projected');seek(68);seek(57)
        assert state==ev('()=>projected')
        # Chromium may round a few antialiased edges by a single channel value
        # after switching rendering backends on readback. Compare decoded pixels.
        delta=ev('''()=>{
            const c=document.querySelector('#btCanvas'),g=c.getContext('2d');
            const b=g.getImageData(0,0,c.width,c.height).data;
            let peak=0,total=0;for(let i=0;i<b.length;i++){
                const d=Math.abs(b[i]-beforeShot[i]);peak=Math.max(peak,d);total+=d;
            }return [peak,total/b.length];
        }''')
        assert delta[0]<=2 and delta[1]<0.001,(mode,delta)
        print(mode,'seek pixel delta',delta,flush=True)
    assert len(photos)==6
    print('PASS 卡库与本场开关隔离、地图初值、旋转预览/修改/撤销/删除、结束回合、六机位投影可重复，跳帧像素误差在容差内',flush=True)
    cmd('script');code=q('#btCode');text=code.input_value();assert '地图:旋转=60' in text and text.count('镜头=第三人称')==2,text
    for lang,rotation,third in [('en','map:rotate=60','shot=third'),('ko','지도:회전=60','카메라=3인칭'),('ja','マップ:回転=60','カメラ=三人称'),('zh-Hant','地圖:旋轉=60','鏡頭=第三人稱'),('zh','地图:旋转=60','镜头=第三人称')]:
        q('#btLang').select_option(lang);assert rotation in code.input_value() and third in code.input_value();tool('check')
    code.fill(text.replace('60;','-30;').replace('第三人称','第一人称',1));tool('check');shot('05-code');tool('apply')
    assert '逆时针' in q('[data-bt-row="1"]').inner_text();seek(44);assert ev('()=>[projected.shot,projected.camera.rotation]')==['first',0]
    q('#btPost').click();q('dialog.cm-review-dialog[open] [data-review-ok]').click()
    wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    saved=ev(r'''async()=>{
      const n=MW.S.selection.line,copy=structuredClone(MW.S.doc);copy.meta.name='Camera106';
      await MW.api.save('Camera106',copy);const project=await MW.api.load('Camera106');
      const line=project.doc.rgl.split('\n')[n-1],scene=MW.SceneEngine.decode(line),log=scene.layers.find(l=>l.extra?.battleLog).extra.battleLog;
      const plan=MW.BattleScene.compile(log,scene.fps);
      const pack=await MW.api.projectPack({meta:{name:'CameraPack106'},media:'',rgl:line,config:copy.config});
      return {log,hp:plan.hp,turn:plan.turn,tiles:plan.tiles,markers:scene.markers.length,pack:pack.rehearsal.passed};
    }''')
    log=saved['log'];assert [m['shot'] for m in log['moves']]==['wide','first','third'] and log['cast'][1]['faceCamera']
    assert saved['hp']==[100,82] and saved['tiles']==[[-1,1],[2,-1]] and saved['pack'] and saved['markers']==3
    assert saved['turn']==-30 and log['map']['rotation']==30
    (layout.REPORT/'saved.json').write_text(json.dumps(saved,ensure_ascii=False,indent=2),encoding='utf8')
    ev('async()=>await MW.Composer.editTimeline(MW.S.selection.line)');wait("()=>document.body.dataset.cmPage==='edit'&&!!MW.Composer.linkedLine")
    q('#cmControls [data-cm=openBattle]').click();cmd('row:2');assert q('#btShot').input_value()=='first'
    cmd('row:1');assert q('#btDegrees').input_value()=='-30';assert not ev('()=>MW.BattleWorkspace.unsaved')
    print('PASS 五语脚本、双向回改、保存重开、工程打包校验、演出台回改',flush=True)
    cmd('reset');cell('C4');cell('D4');q('#btShot').select_option('third');cell('F2');cmd('attack')
    q('#btShot').select_option('first');cmd('save');assert q('[data-bt-row]').count()==5
    cmd('row:4');assert q('#btShot').input_value()=='third'
    cmd('row:5');assert q('#btShot').input_value()=='first'
    print('PASS 连续走位接攻击保留独立机位',flush=True)


if __name__=='__main__':layout.run(exercise)
