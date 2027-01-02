"""Offline regression and portable gallery for the real Rust battle renderer.

Run with --wasm PATH to test an isolated build. With --out DIR the HTML,
contact sheet, screenshots and measurement JSON are kept there for review.
No project, server or network is used.
"""
from __future__ import annotations

import argparse
import base64
import gzip
import json
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FRONT = ROOT / 'frontend'
SOURCE = ['js/kernel-rules.js', *[
    f'js/features/stage/battle-{name}.js' for name in ('scenery', 'appearance', 'widgets', 'fx', 'scene')
]]
FILE = '战斗技能试映厅.html'


def encode(raw):
    return base64.b64encode(raw).decode('ascii')


def build_gallery(wasm, out):
    template = (ROOT / 'tools/fixtures/battle-fx-gallery.html').read_text('utf-8')
    scripts = '\n'.join((FRONT / src).read_text('utf-8') for src in SOURCE)
    assert '</script' not in scripts.lower()
    portraits = {name: encode((FRONT / f'assets/portraits/{name}.png').read_bytes())
                 for name in ('bai-normal', 'hei-normal')}
    html = (template.replace('<!-- INSERT_SOURCES -->', '<script>\n' + scripts + '\n</script>')
            .replace('__WASM_GZIP__', encode(gzip.compress(wasm.read_bytes(), mtime=0)))
            .replace('__PORTRAITS__', json.dumps(portraits, separators=(',', ':'))))
    out.mkdir(exist_ok=True, parents=True)
    path = (out / FILE).resolve()
    path.write_text(html, encoding='utf-8', newline='\n')
    return path


# Real RGBA pixels from the same WASM memory the editor and offline player use.
SAMPLE = r"""()=>{
  const test=(v,m)=>{if(!v)throw Error(m);};
  const rows=[],shapeHashes={cast:new Set(),flight:new Set(),hit:new Set()};
  const shape=(id,p,front,n)=>{
    // Compare Rust bytes at the WASM boundary. Browser getImageData can round
    // semi-transparent RGB by one unit when switching GPU/CPU readback.
    let art,data;
    const proto=CanvasRenderingContext2D.prototype,put=proto.putImageData;
    proto.putImageData=function(image,...args){
      data=image.data.slice();return put.call(this,image,...args);
    };
    try{art=MW.Rules.battleFx(id,p,front,n);}finally{proto.putImageData=put;}
    test(art&&art.canvas.width===n&&art.canvas.height===n,'尺寸错误 '+id);
    let coverage=0,hash=0;
    for(let i=3;i<data.length;i+=4){
      if(data[i]>30)coverage++;
      hash=(Math.imul(31,hash)+data[i])>>>0;
    }
    return {data,coverage,hash,stage:art.stage,t:art.t};
  };
  for(const card of cards){
    const {id}=card,stats={id},times=[];
    test(MW.BattleFX.has(id),'未识别 '+id);
    for(const [p,stage] of [[0.157,'cast'],[0.326,'flight'],[0.561,'hit']]){
      const a=shape(id,p,true,256);
      test(a.stage===stage&&a.coverage>75,'阶段错误或空白 '+id+stage);
      // Change scale and redraw an unrelated frame in between two identical seeks.
      shape('storm',0.62,false,384);
      const b=shape(id,p,true,256);
      test(a.data.every((v,i)=>v===b.data[i]),'跳帧不一致 '+id+stage);
      test(shape(id,p+0.031,true,256).hash!==a.hash,'静止画笔 '+id+stage);
      shapeHashes[stage].add(a.hash);stats[stage]=a.coverage;
    }
    const contact=shape(id,0.48,false,256);
    test(contact.stage==='hit'&&contact.t===0&&contact.coverage>150,'命中没有背层 '+id);
    test(!MW.Rules.battleFx(id,0,true,256)&&!MW.Rules.battleFx(id,1,true,256),'收尾帧不透明 '+id);
    for(const n of [256,384,512,768]){
      const mid=shape(id,0.58,true,n);
      test(mid.coverage>n*n/1000,'缩放后空白 '+id);
    }
    for(let j=0;j<12;j++){
      const t=performance.now();
      MW.Rules.battleFx(id,0.48+j*0.03,false,384);
      MW.Rules.battleFx(id,0.48+j*0.03,true,384);
      times.push(performance.now()-t);
    }
    times.sort((a,b)=>a-b);stats.ms384Both=+times[6].toFixed(2);rows.push(stats);
  }
  test(!MW.BattleFX.has('missing')&&!MW.Rules.battleFx('missing',0.48,true,512),'未知效果应回退');
  for(const [stage,items] of Object.entries(shapeHashes))test(items.size===12,'不同技能形状相同 '+stage);
  return rows;
}"""

BATTLE = r"""()=>{
  const test=(v,m)=>{if(!v)throw Error(m);};
  const c=document.createElement('canvas');c.width=640;c.height=360;
  const ctx=c.getContext('2d',{willReadFrequently:true});
  const snapshot=()=>ctx.getImageData(0,0,640,360).data;
  const seen=new Set();let views=0,roundedChannels=0;
  for(const card of cards){
    for(const shot of ['wide','push','orbit','first','shoulder','third']){
      const {board:b,plan:s}=makeBoard(card,shot);
      const n=s.offset+s.hit;
      const pre=paint(c,b,n-1),contact=paint(c,b,n);
      test(pre.stage==='flight'&&contact.phase===0&&contact.stage==='hit','命中时序错误 '+card.id);
      test(pre.hp[1]-contact.hp[1]===card.amount,'命中帧血量变化错误 '+card.id);
      const p=MW.BattleFX.anchor(contact);
      test([p.x,p.y,p.height].every(Number.isFinite),'投影坐标错误 '+shot);
      const base=snapshot();
      paint(c,b,s.offset+Math.floor(0.15*s.total));const seek=paint(c,b,n),back=snapshot();
      test(JSON.stringify(seek)===JSON.stringify(contact),'倒回后的镜头或动作不同');
      // The browser composites antialiased standee edges after Rust. Permit
      // at most 32 of the 691,200 RGB channels to round by one 8-bit level.
      let rounded=0;
      for(let i=0;i<base.length;i++)if(base[i]!==back[i]){
        test((i&3)!==3&&Math.abs(base[i]-back[i])===1&&++rounded<=32,'倒回后出现可见差异 '+card.id+'/'+shot);
      }
      roundedChannels+=rounded;
      views++;
    }
    const plain=makeBoard(card,'wide');
    const shifted=makeBoard(card,'wide',{fxScale:140,fxX:57,fxY:-31});
    const pos=sample=>MW.BattleFX.anchor(paint(c,sample.board,sample.plan.offset+sample.plan.hit));
    const p=pos(plain),a=snapshot(),q=pos(shifted),b=snapshot();
    test(Math.abs(q.x-p.x-p.height*0.57)<0.001&&Math.abs(q.y-p.y+p.height*0.31)<0.001&&p.height===q.height,'偏移换算错误');
    test(a.some((v,i)=>v!==b[i]),'偏移未生效');
    const self=makeBoard(card,'first',{},card.amount,1);
    const own=paint(c,self.board,self.plan.offset+self.plan.hit);
    test(own.figures.find(f=>f.index===0).hidden&&Number.isFinite(MW.BattleFX.anchor(own).x),'第一人称自身施法错误');
    seen.add(card.id);
  }
  // User-provided strips override the default artwork, without modifying the log.
  const custom=makeBoard(cards[0],'wide',{castFrames:['@texture/cast.png'],flightFrames:['@texture/flight.png']});
  const flags=[];
  for(const phase of [0.12,0.27]){
    const missing=new Set();
    const scene=MW.BattleScene.draw(ctx,custom.board,Math.floor(phase*custom.plan.total),fps,missing);
    const raw=JSON.stringify(custom.board);
    const single=document.createElement('canvas');single.width=640;single.height=360;
    const g=single.getContext('2d');g.scale(1/3,1/3);
    MW.BattleFX.draw(g,scene,true);
    test(!g.getImageData(0,0,640,360).data.some(Boolean)&&missing.size===1,'自选序列应优先 '+scene.stage);
    test(raw===JSON.stringify(custom.board),'试播写入了战斗日志');flags.push(scene.stage);
  }
  test(flags.join()=='cast,flight','未验证释放和飞行阶段');
  for(const style of ['slash','heal','pulse']){
    const old=makeBoard({...cards[0],style,id:undefined},'wide');
    const log=old.board.extra.battleLog;delete log.skills[0].preset;
    const hit=paint(c,old.board,old.plan.hit);
    test(!MW.BattleFX.enabled(hit.skill)&&hit.stage==='hit','旧卡回归错误 '+style);
  }
  return {views,cards:seen.size,overrides:flags,legacy:3,roundedChannels};
}"""

SHEET = r"""()=>{
  const sheet=document.createElement('canvas');sheet.width=1712;sheet.height=1580;
  const ctx=sheet.getContext('2d');
  ctx.fillStyle='#101419';ctx.fillRect(0,0,sheet.width,sheet.height);
  ctx.font='600 32px "Microsoft YaHei"';ctx.fillStyle='#e5f8f4';ctx.fillText('摸工坊   /   战斗技能试映厅',36,58);
  ctx.font='18px "Microsoft YaHei"';ctx.fillStyle='#a9bfcb';ctx.textAlign='right';
  ctx.fillText('12 套预设    ·    命中画面',1672,58);ctx.textAlign='left';
  for(const [i,card] of cards.entries()){
    const {board:b,plan:s}=makeBoard(card,'wide',{},0,2,-2);
    b.extra.battleLog.hud=false;
    const n=s.offset+s.hit+Math.round(s.total*0.10);
    const scene=MW.BattleScene.sample(b.extra.battleLog,fps,n);
    const a=MW.BattleFX.anchor(scene),x=36+i%3*552,y=88+Math.floor(i/3)*368;
    ctx.save();ctx.beginPath();ctx.roundRect(x,y,536,350,12);ctx.clip();
    ctx.fillStyle='#1d252d';ctx.fillRect(x,y,536,350);
    ctx.save();ctx.beginPath();ctx.rect(x,y,536,300);ctx.clip();
    ctx.translate(x+268,y+178);ctx.scale(0.62,0.62);ctx.translate(-a.x,-a.y);
    MW.BattleScene.draw(ctx,b,n,fps,new Set());ctx.restore();
    ctx.fillStyle='#90e6d0';ctx.font='600 16px "Microsoft YaHei"';
    ctx.fillText(String(i+1).padStart(2,'0'),x+18,y+332);
    ctx.fillStyle='#eaf4f5';ctx.font='600 19px "Microsoft YaHei"';ctx.fillText(card.name,x+54,y+333);
    ctx.font='16px "Microsoft YaHei"';ctx.fillStyle='#97a7b8';ctx.textAlign='right';
    ctx.fillText((card.amount<0?'治疗':card.amount===0?'防护':'攻击')+'  ·  '+(card.ms/1000).toFixed(1)+' 秒',x+518,y+332);
    ctx.restore();
  }
  document.body.replaceChildren(sheet);sheet.style.display='block';document.body.style.width='1712px';
}"""


# Compare every rendered Rust layer and its final drawImage transform with
# the project's actual offline player entry point, loaded without its encoder.
COMPARE_MOVIE = r"""async samples=>{
  const out=[],c=document.createElement('canvas');c.width=640;c.height=360;
  const g=c.getContext('2d'),proto=CanvasRenderingContext2D.prototype;
  const put=proto.putImageData,draw=g.drawImage;
  for(const {board,plan} of samples){
    for(const n of [Math.floor(plan.total*0.14),Math.floor(plan.total*0.34),plan.hit+3]){
      g.setTransform(1/3,0,0,1/3,0,0);g.clearRect(0,0,1920,1080);
      let image,rgba;
      const layers=[],missing=new Set();
      proto.putImageData=function(data,...args){
        image=this.canvas;rgba=data.data.slice();return put.call(this,data,...args);
      };
      g.drawImage=function(pic,...args){
        if(pic===image){
          const m=this.getTransform();
          layers.push({args,m:[m.a,m.b,m.c,m.d,m.e,m.f],rgba});
        }
        return draw.call(this,pic,...args);
      };
      try{
        const scene=MW.BattleScene.draw(g,board,plan.offset+n,30,missing);
        if(missing.size||layers.length!==(scene.stage==='hit'?2:1))throw Error('图层或素材不完整 '+scene.skill.name);
      }finally{proto.putImageData=put;g.drawImage=draw;}
      for(const layer of layers){
        const hash=await crypto.subtle.digest('SHA-256',layer.rgba);
        out.push([layer.args,layer.m,...new Uint8Array(hash)]);
      }
    }
  }
  return out;
}"""


def compare_movie(page, wasm):
    samples = page.evaluate("""()=>cards.map((card,i)=>makeBoard(card,
        ['wide','push','orbit','first','shoulder','third'][i%6]))""")
    expected = page.evaluate(COMPARE_MOVIE, samples)
    movie = page.context.new_page()
    errors = []
    movie.on('pageerror', lambda error: errors.append(str(error)))
    try:
        movie.goto((FRONT / 'movie.html').as_uri())
        movie.evaluate("""async data=>{
          await MW.Rules.init(Uint8Array.from(atob(data),b=>b.charCodeAt(0)));
          const images=['bai-normal','hei-normal'].map(key=>MW.Stage.compositeTools.getImage(key));
          await Promise.all(images.map(r=>r.img.decode()));
        }""", encode(wasm.read_bytes()))
        actual = movie.evaluate(COMPARE_MOVIE, samples)
        assert len(actual) == 48 and actual == expected, '离线出片与试映厅特效有差异'
        assert not errors, errors
        return len(actual)
    finally:
        movie.close()


def run(path, out, wasm):
    from playwright.sync_api import sync_playwright
    errors = []
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel='msedge', headless=True)
        try:
            context = browser.new_context(viewport={'width': 1440, 'height': 900}, offline=True)
            page = context.new_page()
            page.on('pageerror', lambda error: errors.append(str(error)))
            page.goto(path.as_uri())
            page.wait_for_function("()=>document.documentElement.dataset.ready==='true' || !!document.querySelector('#loading')?.textContent.includes('未能加载')")
            assert page.evaluate("()=>document.documentElement.dataset.ready==='true'"), (errors, page.locator('#loading').text_content())
            page.screenshot(path=out / '技能试映厅.png', full_page=True)
            print('PASS 单个 HTML 文件离线启动', flush=True)
            rows = page.evaluate(SAMPLE)
            print('PASS 12 套独立形状、4 种尺寸、三阶段、命中背层及逐像素往返', flush=True)
            battle = page.evaluate(BATTLE)
            print('PASS 72 组镜头与技能组合、命中血量、位置、自身施法、导入序列和旧卡', flush=True)
            battle['movieLayers'] = compare_movie(page, wasm)
            print('PASS 在 movie.html 复核 48 层 Rust RGBA、贴图及变换矩阵', flush=True)
            for width in [320, 390, 768, 1024, 1280, 1440]:
                page.set_viewport_size({'width': width, 'height': 900})
                assert page.evaluate('()=>document.documentElement.scrollWidth<=innerWidth'), width
                assert page.locator('#cards button').count() == 12
            page.locator('#cards button').last.click()
            page.wait_for_function('()=>playing&&frame>1')
            page.locator('#play').click()
            assert page.evaluate('()=>!playing&&current===11')
            assert page.locator('#world option').count() == 5
            assert page.locator('#weather option').count() == 10
            page.locator('#world').select_option('snow')
            page.locator('#weather').select_option('aurora')
            assert page.evaluate("()=>board.extra.battleLog.appearance.scenery==='snow'&&board.extra.battleLog.appearance.atmosphere==='aurora'")
            page.locator('#camera').select_option('orbit')
            page.locator('#scale').evaluate("el=>{el.value=128;el.dispatchEvent(new Event('input'))}")
            page.locator('#seek').evaluate("el=>{el.value=plan.hit;el.dispatchEvent(new Event('input'))}")
            target = page.evaluate("""()=>{
              const s=MW.BattleScene.sample(board.extra.battleLog,fps,plan.offset+frame);
              const p=MW.BattleFX.anchor(s),r=screenCanvas.getBoundingClientRect();
              return [r.left+p.x*r.width/1920,r.top+p.y*r.height/1080];
            }""")
            page.mouse.move(*target)
            page.mouse.down()
            page.mouse.move(target[0] + 46, target[1] - 11, steps=4)
            page.mouse.up()
            assert page.evaluate("""()=>{const skill=board.extra.battleLog.skills[0];
              return !playing&&skill.fxScale===128&&skill.fxX>0&&skill.fxY<0;}""")
            page.locator('#reset').click()
            assert page.evaluate('()=>board.extra.battleLog.skills[0].fxX===0&&board.extra.battleLog.skills[0].fxScale===100')
            page.locator('#hud').uncheck()
            assert not page.evaluate('()=>board.extra.battleLog.hud')
            page.locator('#loop').uncheck()
            page.locator('#play').click()
            page.wait_for_function('()=>!playing&&frame===plan.total-1')
            assert not errors, errors
            print('PASS 六种宽度、选卡、镜头、暂停、拖动、重置、血条、播放至末尾', flush=True)
            page.set_viewport_size({'width': 1712, 'height': 1580})
            page.evaluate(SHEET)
            page.screenshot(path=out / '战斗技能图集.png')
            result = dict(cards=rows, battle=battle, browser=browser.version, errors=errors)
            (out / '战斗技能验收.json').write_text(json.dumps(result, ensure_ascii=False, indent=2), 'utf-8')
        finally:
            browser.close()


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--wasm', type=Path, default=FRONT / 'assets/moworkshop-rules.wasm')
    cli.add_argument('--out', type=Path, help='Retain gallery and test evidence in this directory')
    args = cli.parse_args()
    for page in ['index.html', 'movie.html']:
        html = (FRONT / page).read_text('utf-8')
        assert html.index('battle-fx.js') < html.index('battle-scene.js'), page
    with tempfile.TemporaryDirectory(prefix='mw-fx-') as tmp:
        out = args.out or Path(tmp)
        path = build_gallery(args.wasm, out)
        run(path, out, args.wasm)
        if args.out:
            print(path)


if __name__ == '__main__':
    main()
