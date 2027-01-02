"""Battle artwork, real media geometry, editor transactions and portable scene."""
import base64
import json
import os
from shutil import copyfile
from zipfile import ZipFile

import test_round92_layout as layout

SCRIPT = '''【小白:移动=(3,4)>(3,3)>(2,3)>(2,4)>(3,4);编号=1】
【小黑:移动=(5,2);回合=2;秒=1.1;镜头=环绕;编号=2】
【小黑:移动=(5,3);回合=2;编号=3】
【小黑:攻击=小白,弧光斩,17;回合=2;编号=4】
【小白:对白="轮到我了！";回合=2;编号=5】'''

# Original test textures, made inside a disposable project. The dialogue image
# and the two fonts live ONLY in the media library, not in the battle log.
ART = r'''async()=>{
 const c=document.createElement('canvas'),g=c.getContext('2d');
 const create=async name=>MW.Casting.store(new File([await new Promise(resolve=>c.toBlob(resolve))],name,{type:'image/png'}));
 c.width=1500;c.height=156;
 const panel=g.createLinearGradient(0,0,1480,0);panel.addColorStop(0,'#292342');panel.addColorStop(.9,'#3d3655');panel.addColorStop(1,'#251e39');
 g.beginPath();g.roundRect(3,3,1494,150,20);g.fillStyle=panel;g.fill();g.strokeStyle='#f2ca90';g.lineWidth=3;g.stroke();
 g.fillStyle='#f2ca90';g.fillRect(45,64,1410,2);
 for(const x of [45,1455]){g.save();g.translate(x,65);g.rotate(Math.PI/4);g.fillRect(-6,-6,12,12);g.restore()}
 const dialog=await create('night-panel.png');
 c.width=620;c.height=118;g.beginPath();g.roundRect(0,0,620,118,13);g.fillStyle='#241e37';g.fill();g.fillStyle='#ffc781';g.fillRect(0,12,7,94);
 const title=await create('title-panel.png');
 c.width=1200;c.height=740;const sky=g.createLinearGradient(0,0,0,740);
 for(const [v,col] of [[0,'#302955'],[.16,'#ae6487'],[.34,'#ffb77e'],[.51,'#f58b79'],[1,'#352547']])sky.addColorStop(v,col);
 g.fillStyle=sky;g.fillRect(0,0,1200,740);
 for(let i=0;i<118;i++){g.fillStyle=i%2?'#ffd8a8':'#ffffff80';g.fillRect(i*179%1200,i*i*13%138,1+i%2,1+i%2)}
 const sun=g.createRadialGradient(886,172,40,886,172,225);sun.addColorStop(0,'#ffe79caa');sun.addColorStop(1,'#fb9e7100');g.fillStyle=sun;g.fillRect(640,0,560,480);
 g.beginPath();g.arc(886,172,49,0,2*Math.PI);g.fillStyle='#fff0b0';g.fill();
 for(let i=0;i<22;i++){
   g.fillStyle='#ffcc9575';g.beginPath();g.ellipse(113*i%1200,102+(i*139)%137,23+i%6*17,1.8+i%4,0,0,Math.PI*2);g.fill();
 }
 for(let j=0;j<4;j++){
   g.fillStyle=['#bd6575','#854b6b','#563956','#332744'][j];g.beginPath();g.moveTo(0,740);
   for(let x=0;x<=1210;x+=11)g.lineTo(x,214+j*55+39*Math.sin(x/79+j*5)+26*Math.cos(x/43+j)+6*Math.cos(x/7));
   g.lineTo(1210,740);g.fill();
 }
 for(let i=0;i<21;i++){
   const x=i%2?i*8:1200-i*8,y=430+Math.sin(i*197)*49,h=75+(i*263)%127;
   g.fillStyle='#271f3c';g.fillRect(x-2,y-h,4,h+55);
   for(let j=0;j<9;j++){const a=y-h-20+j*h/10,w=6+j*4;g.beginPath();g.moveTo(x,a);g.lineTo(x+w,a+48);g.lineTo(x,a+42);g.lineTo(x-w,a+48);g.fill()}
 }
 const skyFile=c.toDataURL().split(',')[1];
 c.width=700;c.height=500;g.fillStyle='#3e3852';g.fillRect(0,0,700,500);
 for(let j=0;j<5;j++)for(let i=0;i<7;i++){g.fillStyle=(i+j)%2?'#484460':'#544562';g.fillRect(i*100,j*100,99,99)}
 const ground=c.toDataURL().split(',')[1];
 const media=`星野正文 = Text(fontsize=40,color=(255,249,224,255),line_limit=28)
星野标题 = Text(fontsize=30,color=(255,209,135,255),line_limit=30)
星野对白 = Bubble(filepath='${dialog}',Main_Text=星野正文,Header_Text=星野标题,pos=(210,850),mt_pos=(56,85),ht_pos=(56,15))
行动牌 = DynamicBubble(filepath='${title}',Main_Text=星野标题,Header_Text=星野标题,pos=(94,70),mt_pos=(32,61),mt_end=(380,104),ht_pos=(32,12),fit_axis='vertical')
双标题 = Balloon(filepath='${dialog}',Main_Text=星野正文,Header_Text=[星野标题,星野标题],pos=(210,850),mt_pos=(56,85),ht_pos=[(56,15),(420,15)],ht_target=['Name','HP'])
战报 = ChatWindow(filepath=None,sub_key=['行动'],sub_Bubble=[星野对白],pos=(100,50),sub_pos=(110,800))`;
 MW.S.doc.media+='\n'+media;await MW.compileNow();return {skyFile,ground,media,dialog,title};
}'''


def exercise(page, url):
    q, ev, wait = page.locator, page.evaluate, page.wait_for_function
    def bt(cmd): q(f'[data-bt="{cmd}"]').click()
    def tool(cmd): q(f'[data-tool="{cmd}"]').click()
    def tab(key): q(f'[data-look-tab="{key}"]').click()
    def field(key): return q(f'[data-look="{key}"]')
    def shot(key): layout.snapshot(page, key)
    def file(selector, name, data):
        q(selector).set_input_files({'name':name+'.png','mimeType':'image/png','buffer':base64.b64decode(data)})
    def confirm(): q('dialog.cm-review-dialog[open] [data-review-ok]').click()
    def click_mode(mode):
        q(f'#modeSwitch [data-mode="{mode}"]').click(); wait('m=>MW.S.mode===m',arg=mode)
    def pix(canvas,x,y):
        # A confirmed edit can replace the tool after the click resolves. Wait for
        # the requested canvas, not an arbitrary delay or an old page snapshot.
        return q(canvas).evaluate("(el,[x,y])=>[...el.getContext('2d').getImageData(x,y,1,1).data].slice(0,3)",[x,y])
    def fit():
        bad=ev('''()=>[...document.querySelectorAll('#battleEditor,#btLeft,#btLookForm,#btTool header,#btDrawer,#btLookForm label,.bt-appearance nav')].filter(el=>el.offsetWidth&&el.scrollWidth>el.clientWidth+2).map(el=>el.id||el.className||el.tagName)''')
        assert not bad,bad
    page.goto(url+'?mode=battle&skin=echo&theme=light',wait_until='domcontentloaded')
    page.locator('#btCreate').click()
    q('[data-bt=script]').wait_for();layout.idle(page);raw=ev('()=>MW.S.doc.rgl')
    art=ev(ART);shot('home');fit()
    bt('script');base=pix('#btCodeCanvas',960,100)
    tool('appearance');tab('background');field('background').select_option('bg_hall');assert pix('#btLookCanvas',960,100)!=base
    tool('moon');assert pix('#btLookCanvas',960,100)==base
    q('#btBackgroundFile').set_input_files({'name':'not-a-picture.txt','mimeType':'text/plain','buffer':b'not a picture'})
    assert '16 MB' in q('#btTool footer').inner_text() and not field('zoom').count()
    file('#btBackgroundFile','sunset',art['skyFile']);field('zoom').wait_for();field('zoom').fill('110');field('y').fill('-30')
    click_mode('normal');click_mode('battle');assert field('zoom').input_value()=='110'
    tool('cancel');confirm();assert pix('#btCodeCanvas',960,100)==base and ev('()=>MW.S.doc.rgl')==raw
    tool('map');file('#btMapFile','tiles',art['ground']);wait("()=>document.querySelector('#btTerrain img')?.naturalWidth>0");tool('apply')
    tool('appearance');tab('background');file('#btBackgroundFile','sunset',art['skyFile']);field('zoom').wait_for();field('y').fill('-30');layout.idle(page)
    sky=pix('#btLookCanvas',960,100);assert sky!=base;shot('background');fit()
    tab('dialogue');field('bubble').select_option('bubble_left');assert pix('#btLookCanvas',320,900)[0]>195
    field('bubble').select_option('双标题');layout.idle(page)
    wait("()=>document.querySelector('#btLookCanvas').getContext('2d').getImageData(480,915,1,1).data[0]===242")
    assert pix('#btLookCanvas',500,900)[0]<100
    field('bubble').select_option('战报:行动');assert pix('#btLookCanvas',480,915)==[242,202,144]
    assert not q('#btTool footer').inner_text()
    field('bubble').select_option('星野对白');field('roundBubble').select_option('行动牌');layout.idle(page)
    wait("()=>document.querySelector('#btLookCanvas').getContext('2d').getImageData(100,103,1,1).data[0]===255")
    assert pix('#btLookCanvas',100,103)==[255,199,129]
    assert pix('#btLookCanvas',480,915)==[242,202,144]
    field('dialogue').uncheck();assert pix('#btLookCanvas',480,915)!=[242,202,144]
    field('dialogue').check();field('round').uncheck();assert pix('#btLookCanvas',100,103)!=[255,199,129]
    field('round').check();shot('dialogue');fit();tool('apply')
    assert pix('#btCodeCanvas',960,100)==sky and ev('()=>MW.S.doc.rgl')==raw
    tool('cancel');bt('lineup')
    q('#btUndo').click();assert pix('#btCanvas',960,100)==base
    q('#btRedo').click();assert pix('#btCanvas',960,100)==sky
    q('[data-bt-cell=B4]').click();q('[data-bt-cell=F2]').click();bt('start')
    print('PASS 远景与棋盘分离、换模式、取消与撤销重做、媒体库气泡/气球/聊天窗子气泡/动态气泡、独立开关',flush=True)
    bt('appearance');tab('bars');assert not q('#btLookOverlay').is_checked()
    field('type').select_option('segments');field('width').fill('272');field('height').fill('14');field('fill').fill('#69efc9')
    assert not field('auto').is_checked();tool('apply')
    bt('cards');bt('item:1');bt('bar:1');field('visible').uncheck()
    assert '已隐藏' in q('[data-owner="1"]').inner_text() and '跟随全场' in q('[data-owner="0"]').inner_text()
    field('visible').check();field('position').select_option('head');field('type').select_option('slim');field('fill').fill('#ffe379')
    tool('resetBar');assert field('position').input_value()=='feet' and field('type').input_value()=='segments'
    field('position').select_option('head');field('height').fill('12');field('fill').fill('#ffe379');shot('bars');fit();tool('apply')
    assert '独立' in q('[data-bt="bar:1"]').inner_text();bt('home');bt('lineup');bt('start')
    q('[data-bt-cell=B4]').click();q('[data-bt-cell=C4]').click();bt('appearance');tab('bars');field('name').uncheck();tool('apply')
    assert q('[data-bt-cell=C4]').get_attribute('data-unit')=='1';bt('reset');q('#btUndo').click()
    bt('script');q('#btCode').fill(SCRIPT);tool('apply');assert q('[data-bt-row]').count()==5
    for frame in (12,94,141,212):
        q('#btSeek').fill(str(frame));assert pix('#btCanvas',100,103)==[255,199,129],(frame,pix('#btCanvas',100,103))
    assert pix('#btCanvas',480,915)==[242,202,144]
    shot('battle');fit()
    assert q('#btHud').is_checked() and q('#btRoundHud').is_checked()
    q('#btHud').uncheck();assert q('#btRoundHud').is_checked();q('#btHud').check();q('#btRoundHud').uncheck();assert q('#btHud').is_checked();q('#btRoundHud').check()
    bt('appearance');tab('dialogue');assert '最近' in q('#btTool').inner_text();shot('take')
    for w,h in [(1280,720),(1024,680)]:
        page.set_viewport_size({'width':w,'height':h});layout.idle(page);fit();tab('bars');fit();tab('background');fit();tab('dialogue');fit()
    shot('small');tool('cancel');assert not q('dialog.cm-review-dialog[open]').count()
    page.set_viewport_size({'width':1600,'height':900});assert ev('()=>MW.S.doc.rgl')==raw
    print('PASS 全场/独立血槽、恢复跟随、保留未确认路线、运镜中的气泡位置与三档布局',flush=True)
    q('#btPost').click();confirm();wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    result=ev(r'''async media=>{
      const copy=structuredClone(MW.S.doc),n=MW.S.selection.line;copy.meta.name='BattleLook99';
      await MW.api.save('BattleLook99',copy);const saved=(await MW.api.load('BattleLook99')).doc;
      const rgl=saved.rgl.split('\n')[n-1],d=MW.SceneEngine.decode(rgl),l=d.layers.find(l=>l.extra?.battleLog),log=l.extra.battleLog;
      const scene={meta:{name:'BattleScene99'},media,rgl,config:saved.config};
      const pack=await MW.api.projectPack(scene);
      return {src:l.src,log,plan:MW.BattleScene.compile(log,d.fps).hp,pack};
    }''',art['media'])
    log,src,pack=result['log'],result['src'],result['pack']
    assert src.startswith('@texture/sunset-') and 'backdrop' not in log and log['map']['src'].startswith('@texture/tiles-'),result
    assert log['appearance']['bubble']=='星野对白' and log['appearance']['roundBubble']=='行动牌' and log['appearance']['y']==-30
    assert result['plan']==[83,100] and len(log['moves'])==5 and 'bar' not in log['cast'][0]
    assert log['appearance']['bar']['fill']=='#69efc9' and log['cast'][1]['bar']['fill']=='#ffe379'
    assert pack['rehearsal']['passed'] and not pack['skipped'],pack
    with ZipFile(pack['path']) as z:
        folder,doc,index,names=layout.portable_zip(z,'BattleScene99')
        text=doc['media']+'\n'+doc['rgl']
        for path in (src,log['map']['src'],art['dialog'],art['title']):
            name=path.split('/')[-1]
            assert z.read(folder+'/media/textures/'+name).startswith(b'\x89PNG')
            assert '@texture/'+name in text,text[:200]
    # An opt-in portable test input for the standalone CLI film comparison.
    if os.environ.get('MW_TEST_KEEP_BATTLE_SAMPLE')=='1':
        copyfile(pack['path'],layout.REPORT/'scene99.zip')
    print('PASS 5 步写回、保存重读，HP、独立外观、远景、地图、对白框、行动牌打包与解压彩排',pack['rehearsal'],flush=True)
    ev('async()=>await MW.Composer.editTimeline(MW.S.selection.line)');wait("()=>document.body.dataset.cmPage==='edit'&&!!MW.Composer.linkedLine")
    q('#cmControls [data-cm=openBattle]').click();q('#btSeek').fill('212');layout.idle(page);shot('reopened')
    assert not q('#btMissing').inner_text();bt('appearance');tab('background');assert field('y').input_value()=='-30';tool('moon');tool('apply')
    bt('appearance');tab('background');assert not field('y').count();tool('cancel');q('#btUndo').click();bt('appearance');tab('background');assert field('y').input_value()=='-30'
    tab('dialogue');assert field('bubble').input_value()=='星野对白'
    ev("()=>{MW.S.doc.media=MW.S.doc.media.replace('星野对白 =','改名气泡 =');MW.emit('asset-loaded')}")
    assert '星野对白' in q('#btTool footer').inner_text();assert '找不到' in field('bubble').inner_text()
    print('PASS 演出台重开、恢复月夜再撤销、缺气泡提示和默认框回退',flush=True)


if __name__=='__main__':layout.run(exercise)
