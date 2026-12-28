"""Battle desk: three doors, both edit surfaces, live HUD and portable output."""
import base64
import json
import os
from shutil import copyfile
from zipfile import ZipFile

import test_round92_layout as layout


def exercise(page, url):
    q, ev, wait = page.locator, page.evaluate, page.wait_for_function
    def bt(cmd): q(f'[data-bt="{cmd}"]').click()
    def tool(cmd): q(f'[data-tool="{cmd}"]').click()
    def field(key): return q(f'[data-widget-field="{key}"]')
    def toggle(key): return q(f'[data-widget-on="{key}"]')
    def cell(key): q(f'[data-bt-cell="{key}"]').click()
    def shot(name): layout.snapshot(page, name)
    def confirm(): q('dialog.cm-review-dialog[open] [data-review-ok]').click()
    def hp(value):
        assert f'HP {value}' in q('[data-bt-row="2"]').inner_text(), q('#btLog').inner_text()
    def fit():
        bad=ev('''()=>[...document.querySelectorAll('#btWorkspace,#btToolbar,#btTool header,#btTool aside,#btTool section,#btLibrary,#btLookForm label,.bt-appearance nav,#btDrawer')].filter(el=>el.offsetWidth&&el.scrollWidth>el.clientWidth+2).map(el=>el.id||el.className||el.tagName)''')
        assert not bad,bad
    def view(w,h):
        page.set_viewport_size(dict(width=w,height=h));layout.idle(page,180);fit()
    def pixel(canvas,x,y):
        return ev('''([id,x,y])=>Array.from(document.getElementById(id).getContext('2d').getImageData(x,y,1,1).data).slice(0,3)''',[canvas,x,y])
    def region(canvas,x=0,y=0,w=1920,h=1080):
        return ev('''([id,x,y,w,h])=>{const c=document.createElement('canvas');c.width=240;c.height=90;c.getContext('2d').drawImage(document.getElementById(id),x,y,w,h,0,0,240,90);return c.toDataURL()}''',[canvas,x,y,w,h])
    page.goto(url+'?mode=battle&skin=echo&theme=light',wait_until='domcontentloaded')
    page.locator('#btCreate').click()
    q('.bt-start').wait_for();layout.idle(page);raw=ev('()=>MW.S.doc.rgl')
    for w,h in [(1024,680),(1280,720),(1600,900)]:
        view(w,h)
        assert q('#battleWorkspace .bt-door:visible').evaluate_all('(els)=>els.map(e=>e.getAttribute("aria-label"))')==['角色卡与技能编辑','战斗剧本与界面编辑','战斗演出开始']
    page.mouse.move(8,8);shot('01-home');bt('cards');bt('add');q('#btPortraitPicker [data-bt-picture]').first.click();q('#btName').fill('青鸟');q('#btName').blur()
    q('#btTeam').select_option('enemy');bt('closeCard');q('#btFind').fill('青')
    assert q('.bt-card:not(.bt-add):visible').count()==1;bt('item:2');assert q('#btTeam').input_value()=='enemy'
    bt('remove');assert not q('[data-bt="item:2"]').count()
    q('[data-bt-tab=skills]').click();bt('add');q('#btName').fill('临时技能');q('#btName').blur();bt('closeCard')
    q('#btFind').fill('临时');assert q('.bt-card:not(.bt-add):visible').count()==1;bt('item:3');bt('remove')
    q('[data-bt-tab=cast]').click();bt('item:1');q('#btTeam').select_option('ally');q('#btTeam').select_option('enemy');shot('02-library');bt('home')
    print('PASS 新建后三个主入口，角色/技能新建、改名、搜索、删除及阵营切换',flush=True)
    bt('script');assert '去布阵' in q('[data-tool=apply]').inner_text()
    tool('appearance');toggle('teams').check();tool('apply');tool('apply')
    assert q('[data-bt=start]').is_visible();bt('home');bt('lineup');cell('B4');cell('F2');bt('start');cell('B4');cell('C4');cell('F2');bt('attack');q('#btDamage').fill('25');bt('save')
    assert q('[data-bt-row]').count()==2;hp(75);bt('round');cell('F2');cell('C4');bt('interact');bt('save')
    assert q('[data-bt-row]').count()==3;bt('home');bt('script');code=q('#btCode');text=code.input_value()
    assert '(3,4)' in text and '弧光斩,25' in text and '互动' in text and '回合=2' in text,text
    edited=text.replace('弧光斩,25','弧光斩,36')+'\n【小黑:对白="下一个回合，换我来！";回合=2】'
    code.fill(edited);wait("()=>document.querySelector('#btCodeFrame').textContent.startsWith('4 / 4')")
    hp(75);assert ev('()=>MW.S.doc.rgl')==raw
    code.press('Control+Home');code.press('ArrowDown');assert 'HP 64' in q('#btCodeFrame').inner_text()
    prior=region('btCodeCanvas');code.fill(edited+'\n【小白:移动=(30,2)】')
    wait("()=>document.querySelector('#btTool footer').textContent.includes('第 5 行')")
    assert region('btCodeCanvas')==prior and ev('()=>document.activeElement.id')=='btCode';hp(75)
    tool('apply');assert '第 5 行' in q('#btTool footer').inner_text();hp(75)
    tool('map');tool('cancel');assert code.input_value().endswith('(30,2)】') and region('btCodeCanvas')==prior
    code.fill(edited);code.press('Control+Home');code.press('ArrowDown');wait("()=>document.querySelector('#btCodeFrame').textContent.includes('HP 64')")
    q('#btCodeSeek').fill('0');q('#btRunCode').click();wait("()=>+document.querySelector('#btCodeSeek').value>2");q('#btRunCode').click()
    code.press('Control+Home');code.press('ArrowDown');tool('appearance');fit()
    print('PASS 手操走位、伤害 25、结束回合和互动生成 3 条日志；编辑伤害 36 + 对白，预览 64，错行保留原帧、草稿和已确认 HP 75',flush=True)
    keys=['round','order','unit','teams','command']
    for key in keys:
        toggle(key).check();assert toggle(key).is_checked()
    assert q('#btWidgetList input:checked').count()==5
    q('[data-widget=round]').click();before=region('btLookCanvas',72,52,306,84)
    field('font').select_option('kai');field('size').fill('42');field('color').fill('#fff1bb')
    assert region('btLookCanvas',72,52,306,84)!=before
    field('background').select_option('bg_hall');assert field('background').input_value()=='bg_hall'
    data=ev('''()=>{const c=document.createElement('canvas');c.width=306;c.height=84;const g=c.getContext('2d');g.fillStyle='#62398d';g.fillRect(0,0,306,84);g.fillStyle='#f7bd70';g.fillRect(0,0,8,84);g.fillRect(298,0,8,84);return c.toDataURL().split(',')[1]}''')
    q('#btWidgetFile').set_input_files({'name':'round.png','mimeType':'image/png','buffer':base64.b64decode(data)})
    wait("()=>document.querySelector('[data-widget-field=background]').value.startsWith('战斗控件_')")
    wait("()=>document.querySelector('#btLookCanvas').getContext('2d').getImageData(94,68,1,1).data[0]===98")
    field('x').fill('120');field('y').fill('60');field('y').blur()
    assert pixel('btLookCanvas',142,78)==[98,57,141]
    c=q('#btLookCanvas').bounding_box();scale=min(c['width']/1920,c['height']/1080)
    x,y=c['x']+c['width']/2+(215-960)*scale,c['y']+c['height']/2+(92-540)*scale
    page.mouse.move(x,y);page.mouse.down();page.mouse.move(x+80*scale,y+20*scale,steps=4);page.mouse.up()
    x,y=int(field('x').input_value()),int(field('y').input_value());assert abs(x-200)<=2 and abs(y-80)<=2,(x,y)
    field('x').fill('200');field('y').fill('80');field('y').blur()
    assert pixel('btLookCanvas',220,98)==[98,57,141]
    shot('03-widgets');view(1280,720);view(1024,680);ev("()=>MW.Skin.setTheme('dark')");shot('04-dark');ev("()=>MW.Skin.setTheme('light')");view(1600,900)
    tool('apply');assert code.input_value()==edited;assert pixel('btCodeCanvas',220,98)==[98,57,141];hp(75)
    hit=int(q('#btCodeSeek').input_value());q('#btCodeSeek').fill(str(hit-1));assert 'HP 100' in q('#btCodeFrame').inner_text()
    q('#btCodeSeek').fill(str(hit));assert 'HP 64' in q('#btCodeFrame').inner_text()
    print('PASS 空白剧本配好控件直达上场名单；命中前一帧 HP 100，命中帧 HP 64',flush=True)
    shot('05-script');view(1024,680);shot('06-small');view(1600,900);tool('apply');hp(64)
    assert q('[data-bt-row]').count()==4 and '下一个回合' in q('#btLog').inner_text();bt('row:2');shot('07-manual')
    for n in (0,22,44,90,145):
        q('#btSeek').fill(str(n));assert pixel('btCanvas',220,98)==[98,57,141],n
    before=region('btCanvas',734,52,620,84);q('#btSeek').fill('6');assert region('btCanvas',734,52,620,84)!=before
    print('PASS 五控件组合、换媒体库图和本地图片、字体字号字色、坐标和拖放，跨页面保留文本，多帧固定位置与行动槽变化',flush=True)
    bt('appearance');toggle('round').uncheck();assert pixel('btLookCanvas',220,98)!=[98,57,141]
    toggle('round').check();q('[data-look-tab=dialogue]').click();q('[data-look=round]').uncheck()
    assert not toggle('round').is_checked() and toggle('teams').is_checked()
    q('[data-look=round]').check();assert toggle('round').is_checked()
    q('[data-look=roundBubble]').select_option('bubble_left');assert not toggle('round').is_checked()
    assert q('#btWidgetList input:checked').count()==4
    tool('cancel');confirm()
    assert pixel('btCanvas',220,98)==[98,57,141]
    q('#btDamage').fill('42');bt('edit');hp(58);q('#btUndo').click();hp(64);q('#btRedo').click();hp(58)
    bt('script');assert '弧光斩,42' in code.input_value() and '下一个回合' in code.input_value();tool('cancel')
    assert ev('()=>MW.S.doc.rgl')==raw;bt('home');bt('script');assert '弧光斩,42' in code.input_value();tool('apply');hp(58)
    bt('row:2');shot('08-synced');q('#btPost').click();confirm();wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(MW.S.selection.line).startsWith('<compose>')")
    result=ev(r'''async()=>{
      const copy=structuredClone(MW.S.doc),n=MW.S.selection.line;copy.meta.name='BattleStudio101';
      await MW.api.save('BattleStudio101',copy);const saved=(await MW.api.load('BattleStudio101')).doc;
      const rgl=saved.rgl.split('\n')[n-1],d=MW.SceneEngine.decode(rgl),log=d.layers.find(l=>l.extra?.battleLog).extra.battleLog;
      const media=saved.media.split('\n').filter(s=>s.startsWith(log.appearance.widgets.round.background+' =')).join('\n');
      const pack=await MW.api.projectPack({meta:{name:'BattleWidgets101'},media,rgl,config:saved.config});
      return {log,hp:MW.BattleScene.compile(log,d.fps).hp,media,pack,n:d.n};
    }''')
    log=result['log'];widgets=log['appearance']['widgets'];v=widgets['round'];pack=result['pack']
    assert all(widgets[k]['enabled'] for k in keys) and log['cast'][1]['team']=='enemy'
    assert [v[k] for k in ['x','y','font','size','color']]==[200,80,'kai',42,'#fff1bb'],v
    assert result['hp']==[100,58] and [m['kind'] for m in log['moves']]==['walk','attack','interact','say']
    assert '@texture/round-' in result['media'] and pack['rehearsal']['passed'] and not pack['skipped'],result
    with ZipFile(pack['path']) as z:
        folder,doc,index,names=layout.portable_zip(z,'BattleWidgets101')
        images=[p for p in names if p.startswith(folder+'/media/textures/round-')]
        assert len(images)==1 and z.read(images[0]).startswith(b'\x89PNG')
        round_name=images[0].split('/')[-1]
        assert '@texture/' not in doc['media'] and '@/media/textures/'+round_name in doc['media'],doc['media']
    if os.environ.get('MW_TEST_KEEP_BATTLE_SAMPLE')=='1':copyfile(pack['path'],layout.REPORT/'scene101.zip')
    print('PASS 演出改 42 → HP 58，撤销 64 / 重做 58，双入口再读 42；保存重读、四步顺序、五控件、图片入包与解压彩排',result['n'],pack['rehearsal'],flush=True)
    ev('async()=>await MW.Composer.editTimeline(MW.S.selection.line)');wait("()=>document.body.dataset.cmPage==='edit'&&!!MW.Composer.linkedLine")
    q('#cmControls [data-cm=openBattle]').click();hp(58);bt('script');assert '弧光斩,42' in code.input_value();tool('appearance')
    assert field('x').input_value()=='200' and field('font').input_value()=='kai'
    ev("()=>{MW.S.doc.media=MW.S.doc.media.replace('战斗控件_round =','已移除 =');MW.emit('asset-loaded')}")
    assert '缺少素材' in q('#btTool footer').inner_text() and '找不到' in field('background').inner_text()
    print('PASS 演出台回改保留数据，媒体改名缺图有提示和默认底板',flush=True)


if __name__=='__main__':layout.run(exercise)
