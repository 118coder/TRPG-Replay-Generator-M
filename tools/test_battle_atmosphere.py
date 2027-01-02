"""Battle atmosphere choices, local preview, save and per-frame Rust surface parity in Edge."""
from __future__ import annotations

import argparse
import base64
import json
import os
from pathlib import Path

import test_round92_layout as layout

EFFECTS = ["snow_m", "firefly", "maple", "constellation", "aurora", "paper_crane", "sakura", "fireworks", "rain_m"]

CHECK_DRAFT = r"""()=>{
  const {BattleTools:T,BattleDocument:B}=MW.Features.Composer;
  function inspect(initial,change){
    const host=document.createElement('section'),log=B.blank();
    if(initial)log.appearance=initial;else delete log.appearance;
    const before=JSON.stringify(log);
    let result;
    const tool=T.appearance(host,log,draft=>result=draft,()=>{},30,{page:'background'});
    try{
      change(host,tool);
      host.querySelector('[data-tool=apply]').click();
      if(!result||JSON.stringify(log)!==before)throw Error('Original log mutated');
      return result.appearance;
    }finally{tool.dispose();}
  }
  const assign=(host,id)=>{
    const el=host.querySelector('[data-look=atmosphere]');el.value=id;
    el.dispatchEvent(new Event('change',{bubbles:true}));
  };
  const known={atmosphere:'sakura',atmospherePower:50,round:false};
  const future={atmosphere:'future',atmospherePower:80,custom:['preserve']};
  const legacy=inspect(null,(host,tool)=>{
    assign(host,'snow_m');assign(host,'');
    if(tool.dirty)throw Error('Selecting off should revert an empty draft');
  });
  const unsupported=inspect(future,host=>{
    const el=host.querySelector('[data-look=atmosphere]');
    if(el.value!=='future'||!host.querySelector('#btAtmospherePreview').hidden)throw Error('Unsupported effect');
    host.querySelector('[data-scenery=snow]').click();
  });
  const off=inspect(known,host=>assign(host,''));
  if(legacy!==undefined||JSON.stringify(off)!=='{"round":false}')throw Error('Clearing settings');
  if(JSON.stringify(unsupported)!==JSON.stringify({...future,scenery:'snow'}))throw Error('Future fields lost');
  return true;
}"""

CHECK_STRENGTH = r"""async()=>{
  const S=MW.BattleScenery,rust=MW.Rules.call('particle.kinds');
  const c=document.createElement('canvas');c.width=960;c.height=540;
  const g=c.getContext('2d',{willReadFrequently:true});
  g.scale(.5,.5);g.globalAlpha=.8;
  const attrs=()=>JSON.stringify([g.getTransform(),g.globalAlpha,g.globalCompositeOperation,g.filter,g.shadowColor]);
  const draw=(atmosphere,power,t=36)=>{
    g.clearRect(0,0,1920,1080);
    const before=attrs();
    S.atmosphere(g,{atmosphere,atmospherePower:power},t);
    if(before!==attrs())throw Error('Leaked parent transform/alpha on '+atmosphere);
    const pixels=g.getImageData(0,0,960,540).data;
    let coverage=0,sum=0;
    for(let i=3;i<pixels.length;i+=4){sum+=pixels[i];if(pixels[i])coverage++;}
    return [sum,coverage];
  };
  if(draw('',75)[0]||draw('unsupported',100)[0])throw Error('Unexpected fallback');
  const report={};
  for(const {id} of S.atmospheres){
    if(!rust.includes(id))throw Error('Missing from Rust catalog '+id);
    const values=[25,50,75,100].map(p=>draw(id,p));
    if(values[0][1]<20||values.some(([sum],i)=>i&&sum<=values[i-1][0]))throw Error('Opacity '+id+' '+JSON.stringify(values));
    if(draw(id,undefined)[0]!==values[2][0]||draw(id,-1)[0]!==values[2][0])throw Error('Default '+id);
    report[id]={alphaCounts:values.map(p=>p[0]),pixels:values[3][1]};
  }
  return report;
}"""

PREPARE = r"""async()=>{
  const B=MW.Features.Composer.BattleDocument,E=MW.SceneEngine;
  const source=[],themes={snow_m:'snow',firefly:'bamboo',maple:'maple',constellation:'aether',aurora:'snow',
    paper_crane:'aether',sakura:'maple',fireworks:'bamboo',rain_m:'snow'};
  for(const [i,{id}] of MW.BattleScenery.atmospheres.entries()){
    const log=B.blank();log.hud=false;
    log.appearance={scenery:themes[id],atmosphere:id,atmospherePower:[100,75,50,25][i%4],round:false};
    log.moves.push({id:1,kind:'attack',actor:1,target:2,round:1,skill:1,amount:0,shot:'wide',ms:3000});
    source.push(E.encode(B.build(log,30).doc));
  }
  const doc=structuredClone(MW.S.doc);
  doc.rgl=source.join('\n');doc.meta.name='AtmosphereQA';
  await MW.api.save(doc.meta.name,doc);
  const saved=(await MW.api.load(doc.meta.name)).doc;
  return saved.rgl.split('\n').filter(s=>s.startsWith('<compose>')).map(line=>{
    const board=E.decode(line).layers.find(l=>l.extra?.battleLog);
    const restored=B.editable(board.extra.battleLog,board.src);
    const {atmosphere:id,atmospherePower:power}=restored.appearance;
    return {id,power,views:[24,30,60].map(fps=>({fps,board:B.build(restored,fps).board}))};
  });
}"""

COMPARE = r"""async samples=>{
  const S=MW.BattleScene,A=MW.BattleScenery,missing=new Set(),out=[];
  const canvas=document.createElement('canvas');canvas.width=960;canvas.height=540;
  const g=canvas.getContext('2d',{willReadFrequently:true});g.scale(.5,.5);
  const images=['bai-normal','hei-normal'].map(k=>MW.Stage.compositeTools.getImage(k));
  await Promise.all(images.map(im=>im.img.decode()));
  // Capture the actual Rust particle surface as used by this drawing context.
  // Comparing it separately keeps changing character poses out of the test.
  const draw=g.drawImage;
  for(const {id,power,views} of samples){
    const log=views[0].board.extra.battleLog,plan=S.compile(log,30);
    const guide={tiles:plan.tiles,active:plan.active,hp:plan.hp,actor:-1,target:-1,path:[]};
    let surface;
    const capture=async fn=>{
      g.clearRect(0,0,1920,1080);
      let pixels;
      g.drawImage=function(img,...args){
        if(!surface)surface=img;
        if(img===surface){
          if(Math.abs(this.globalAlpha-power/100)>.001)throw Error('Opacity '+id);
          pixels=img.getContext('2d').getImageData(0,0,img.width,img.height).data;
        }
        return draw.call(this,img,...args);
      };
      try{fn();}finally{delete g.drawImage;}
      if(!pixels||missing.size)throw Error('Missing atmosphere or assets '+id+' '+[...missing]);
      const digest=await crypto.subtle.digest('SHA-256',pixels);
      return [...new Uint8Array(digest)].map(v=>v.toString(16).padStart(2,'0')).join('');
    };
    const direct=frame=>capture(()=>A.atmosphere(g,log.appearance,frame));
    const overview=frame=>capture(()=>S.overview(g,log,guide,log.view,missing,undefined,frame));
    const first=await direct(36),sample=await direct(45);
    if(first===sample||first!==await overview()||sample!==await overview(45))throw Error('Sample time '+id);
    for(const {fps,board} of views){
      const actual=await capture(()=>S.draw(g,board,1.5*fps,fps,missing));
      if(actual!==sample)throw Error('Playback time '+id+' '+fps);
    }
    out.push({id,power,first,sample});
  }
  return out;
}"""

SHEET = r"""samples=>{
  const S=MW.BattleScene,A=MW.BattleScenery;
  const out=document.createElement('canvas');out.width=1840;out.height=1294;
  const g=out.getContext('2d'),c=document.createElement('canvas');c.width=1920;c.height=1080;
  const x=c.getContext('2d',{willReadFrequently:true});
  g.fillStyle='#111924';g.fillRect(0,0,out.width,out.height);
  g.fillStyle='#f2f7fa';g.font='600 34px "Microsoft YaHei"';g.fillText('摸工坊    /    战场氛围',32,58);
  g.textAlign='right';g.font='22px "Microsoft YaHei"';g.fillStyle='#b3c5d1';
  g.fillText('界面与外观    /    远景背景    ·    100% 强度',1808,57);g.textAlign='left';
  for(const [i,{id,views}] of samples.entries()){
    const {board}=views.find(v=>v.fps===30),log=structuredClone(board.extra.battleLog);
    log.appearance.atmospherePower=100;
    const plan=S.compile(log,30),guide={tiles:plan.tiles,active:plan.active,hp:plan.hp,actor:-1,target:-1,path:[]};
    const theme=A.resolve(log.appearance),effect=A.atmospheres.find(v=>v.id===id);
    const X=32+i%3*600,Y=94+Math.floor(i/3)*401;
    x.clearRect(0,0,1920,1080);S.overview(x,log,guide,log.view,new Set(),undefined,36);
    g.save();g.beginPath();g.roundRect(X,Y,576,324,12);g.clip();g.drawImage(c,X,Y,576,324);g.restore();
    g.fillStyle='#ecf3f6';g.font='600 23px "Microsoft YaHei"';g.fillText(effect.name,X+3,Y+361);
    g.textAlign='right';g.fillStyle=theme.rim;g.font='20px "Microsoft YaHei"';
    g.fillText(theme.name,X+573,Y+361);g.textAlign='left';
  }
  return out.toDataURL().split(',')[1];
}"""


def exercise(page, url):
    q, ev, wait = page.locator, page.evaluate, page.wait_for_function
    page.set_default_timeout(24000)
    proof = layout.REPORT
    page.goto(url + "?mode=battle&skin=echo&theme=light", wait_until="domcontentloaded")
    q("#btCreate").click()
    q("[data-bt=script]").click()
    original = ev("()=>MW.S.doc.rgl")
    effect, player = q("[data-look=atmosphere]"), q("#btAtmospherePreview")
    play, seek = q("#btAtmospherePlay"), q("#btAtmosphereSeek")

    def tool(key):
        q(f"[data-tool={key}]").click()

    def look():
        q("#battleEditor[data-tool=script]").wait_for()
        tool("appearance")
        q("[data-look-tab=background]").click()

    def strength(value):
        btn = q(f'[data-atmosphere-power="{value}"]')
        btn.click()
        assert btn.get_attribute("aria-pressed") == "true"
        assert q("[data-atmosphere-power][aria-pressed=true]").count() == 1

    def paused():
        assert play.get_attribute("aria-pressed") == "false"
        current = seek.input_value()
        layout.idle(page, 140)
        assert seek.input_value() == current

    def check_enabled(key, power):
        assert effect.input_value() == key
        assert player.is_visible() and q(".bt-atmosphere-power").is_visible()
        assert q("[data-atmosphere-power][aria-pressed=true]").inner_text() == f"{power}%"

    look()
    assert not effect.input_value() and player.is_hidden() and q(".bt-atmosphere-power").is_hidden()
    assert set(q("[data-look=atmosphere] option").evaluate_all("els=>els.map(o=>o.value)")) == {"", *EFFECTS}
    for key in EFFECTS:
        effect.select_option(key)
        check_enabled(key, 75)
        assert seek.input_value() == "36" and play.get_attribute("aria-pressed") == "false"
    effect.select_option("fireworks")
    for power in (25, 50, 75, 100):
        strength(power)
    play.click()
    wait("()=>document.querySelector('#btAtmosphereSeek').valueAsNumber>41")
    play.click()
    paused()
    seek.fill("299")
    play.click()
    wait("()=>document.querySelector('#btAtmosphereSeek').valueAsNumber<100")
    seek.fill("80")
    paused()
    assert seek.input_value() == "80" and q("#btAtmosphereClock").inner_text() == "2.67 秒"
    ev("()=>MW.BattleWorkspace.play()")
    wait("()=>document.querySelector('#btAtmosphereSeek').valueAsNumber>82")
    q("[data-look-tab=dialogue]").click()
    assert player.is_hidden()
    q("[data-look-tab=background]").click()
    paused()
    play.click()
    ev("async()=>{await MW.setMode('normal');await MW.setMode('battle');}")
    paused()
    check_enabled("fireworks", 100)
    print("PASS 9 choices, 4 strengths, play, pause, loop, seek, tab and mode changes", flush=True)

    q("[data-look=background]").select_option("bg_hall")
    for theme in ("snow", "bamboo", "maple", "aether"):
        q(f"[data-scenery={theme}]").click()
        check_enabled("fireworks", 100)
    tool("restoreScene")
    assert q("[data-look=background]").input_value() == "bg_hall"
    check_enabled("fireworks", 100)
    tool("moon")
    check_enabled("fireworks", 100)
    q("[data-scenery=bamboo]").click()
    q("#btLookOverlay").uncheck()
    seek.fill("36")
    page.mouse.move(2, 2)
    for width, height, skin in ((1600, 900, "light"), (1024, 680, "dark"), (720, 600, "dark")):
        page.set_viewport_size(dict(width=width, height=height))
        ev("v=>MW.Skin.setTheme(v)", skin)
        layout.idle(page, 160)
        bad = ev("""()=>[...document.querySelectorAll('#btLookForm,.bt-atmosphere,.bt-atmosphere-power,#btAtmospherePreview,#btLookForm button')]
          .filter(n=>n.offsetWidth&&n.scrollWidth>n.clientWidth+2).map(n=>n.id||n.className||n.tagName)""")
        assert not bad, (width, bad)
        assert play.bounding_box()["y"] + play.bounding_box()["height"] < height
        if width != 1024:
            page.screenshot(path=str(proof / ("氛围试播.png" if width == 1600 else "窄屏预览.png")))
    page.set_viewport_size(dict(width=1600, height=900))
    ev("()=>MW.Skin.setTheme('light')")
    play.click()
    effect.select_option("")
    assert player.is_hidden() and q(".bt-atmosphere-power").is_hidden()
    effect.select_option("firefly")
    check_enabled("firefly", 75)
    paused()
    tool("cancel")
    q("dialog.cm-review-dialog[open] [data-review-ok]").click()
    q("dialog.cm-review-dialog[open]").wait_for(state="hidden")
    q("#battleEditor[data-tool=script]").wait_for()
    assert ev("()=>MW.S.doc.rgl") == original
    print("PASS custom, default and built-in scenery, wide/narrow layout, disable and discard", flush=True)

    look()
    assert not effect.input_value()
    effect.select_option("maple")
    strength(50)
    seek.fill("155")
    tool("apply")
    tool("cancel")
    q("[data-bt=lineup]").click()
    q("#btUndo").click()
    q("[data-bt=home]").click()
    q("[data-bt=script]").click()
    look()
    assert not effect.input_value() and player.is_hidden()
    tool("cancel")
    tool("cancel")
    q("[data-bt=lineup]").click()
    q("#btRedo").click()
    q("[data-bt=home]").click()
    q("[data-bt=script]").click()
    look()
    check_enabled("maple", 50)
    assert seek.input_value() == "36"
    play.click()
    tool("cancel")
    assert q("dialog.cm-review-dialog[open]").count() == 0
    assert ev("()=>MW.S.doc.rgl") == original
    print("PASS apply, undo, redo, preview-only playback and unchanged source log", flush=True)

    assert ev(CHECK_DRAFT)
    coverage = ev(CHECK_STRENGTH)
    assert set(coverage) == set(EFFECTS)
    samples = ev(PREPARE)
    assert sorted(s["id"] for s in samples) == sorted(EFFECTS)
    assert [s["power"] for s in samples] == [100, 75, 50, 25] * 2 + [100]
    print("PASS legacy and unknown fields, native save/reload and 36 power combinations", flush=True)
    expected = ev(COMPARE, samples)
    assert len({s["sample"] for s in expected}) == len(EFFECTS)
    movie = page.context.browser.new_page()
    errors = []
    movie.on("pageerror", lambda error: errors.append(str(error)))
    try:
        movie.goto(url + "movie.html")
        assert movie.evaluate("()=>document.body.id") == "mwMovie"
        movie.evaluate("()=>MW.Rules.init()")
        revision = ev("()=>MW.Rules.revision")
        assert movie.evaluate("()=>MW.Rules.revision") == revision
        actual = movie.evaluate(COMPARE, samples)
        assert actual == expected and not errors, errors
        (proof / "九种氛围.png").write_bytes(base64.b64decode(movie.evaluate(SHEET, samples)))
        (proof / "氛围验收.json").write_text(json.dumps(dict(
            revision=revision, widths=[1600, 1024, 720], fps=[24, 30, 60], strengths=[25, 50, 75, 100],
            firstSeconds=1.2, sampleSeconds=1.5, movieEqualsEditor=True, coverage=coverage,
            particleSurfaceSha256=expected), ensure_ascii=False, indent=2), encoding="utf-8")
    finally:
        movie.close()
    print("PASS exact particle pixels in appearance preview and 24/30/60 fps playback in editor and movie.html", flush=True)


FILM = r"""async()=>{
  const {S,BattleScenery:A,SceneEngine:E}=MW,B=MW.Features.Composer.BattleDocument;
  const parts=[],scenes=[];
  let total=0;
  for(const [scenery,atmosphere] of [['bamboo','fireworks'],['aether','paper_crane'],['maple','maple'],['snow','aurora']]){
    const log=B.blank();log.hud=false;
    log.appearance={scenery,atmosphere,atmospherePower:100,round:false,dialogue:false};
    const name=A.resolve(log.appearance).name+' · '+A.atmospheres.find(x=>x.id===atmosphere).name;
    log.moves.push({id:1,round:1,kind:'say',actor:1,target:1,text:name,ms:3000,shot:'wide'});
    const {doc,plan}=B.build(log,30);
    doc.name=name;parts.push(E.encode(doc));
    scenes.push({name,atmosphere,start:total});total+=plan.total;
  }
  S.doc={...S.doc,config:{...S.doc.config,width:1920,height:1080,frameRate:30},overrides:{lines:{}},rgl:parts.join('\n')};
  S.view.quality='full';await MW.compileNow();
  if(S.tl.totalFrames!==total||total!==360||S.tl.cues.length!==4||S.tl.audio?.length)throw Error('Unexpected timeline');
  return {scenes,total,revision:MW.Rules.revision};
}"""

DECODE = r"""async({frame,other,encoded})=>{
  const image=new Image();image.src='data:image/png;base64,'+encoded;await image.decode();
  const c=document.createElement('canvas');c.width=1280;c.height=720;
  const g=c.getContext('2d',{willReadFrequently:true});g.imageSmoothingQuality='high';
  const pixels=()=>g.getImageData(0,0,c.width,c.height).data;
  g.drawImage(image,0,0);
  const a=pixels();
  if(!MW.Stage.renderFrame(c,frame))throw Error('No preview '+frame);
  const b=pixels();
  if(!MW.Stage.renderFrame(c,other))throw Error('No motion reference '+other);
  const z=pixels(),delta=(p,q,i)=>Math.abs(p[i]-q[i])+Math.abs(p[i+1]-q[i+1])+Math.abs(p[i+2]-q[i+2]);
  // Sparse effects can disappear without making the overall error very large.
  // Count only visibly moving pixels and compare them to another instant in this shot.
  let total=0,moved=0,matched=0;
  for(let i=0;i<a.length;i+=4){
    const error=delta(a,b,i);total+=error;
    if(delta(b,z,i)<72)continue;
    moved++;
    if(error<delta(a,z,i))matched++;
  }
  return {mae:+(total/(c.width*c.height*3)).toFixed(4),moved,matched};
}"""


def film(page, url):
    import shutil
    import tempfile
    import test_rust_fx_movie as movie

    page.goto(url + "?mode=battle&tauri=1", wait_until="domcontentloaded")
    page.wait_for_function("()=>window.MW?.Rules.ready&&MW.S?.doc&&!MW.S.ui.compileBusy")
    report = page.evaluate(FILM)
    with tempfile.TemporaryDirectory(prefix="mw-atmosphere-") as folder:
        tmp = Path(folder)
        path = movie.export(page, tmp, "四景氛围", 1280, report["total"])
        report["stream"] = movie.inspect(path, 1280, 30, report["total"])
        indices = [s["start"] + n for s in report["scenes"] for n in (0, 36, 74, 89)]
        frames = movie.sample_frames(path, tmp / "frames", indices)
        errors = {}
        for frame, png in frames.items():
            other = frame - frame % 90 if frame % 90 else frame + 36
            check = page.evaluate(DECODE, dict(frame=frame, other=other, encoded=movie.encode(png)))
            assert check["mae"] < 6 and check["moved"] > 200, (frame, check)
            assert check["matched"] > .8 * check["moved"], (frame, check)
            errors[frame] = check
        report["frameChecks"] = errors
        shutil.copyfile(path, layout.REPORT / "四景氛围.mp4")
        (layout.REPORT / "氛围出片.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), "utf-8")
    print("PASS 16 decoded H.264 frames, worst RGB mean absolute error", max(c["mae"] for c in errors.values()), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--movie", action="store_true", help="also encode and check four scenes using the real movie service")
    args = parser.parse_args()
    layout.REPORT = Path(os.environ.get("MW_ATMOSPHERE_PROOF", layout.REPORT / "battle-atmosphere"))
    layout.run(exercise)
    if args.movie:
        layout.run(film)
