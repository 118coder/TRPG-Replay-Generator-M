"""Real battle scenery picker, project persistence, projection and movie parity."""
from __future__ import annotations

import base64
import json
import os
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright
import test_round92_layout as layout

THEMES = ["bamboo", "snow", "aether", "maple"]

# Exercise the same source layer as a normal save, without altering the active
# editor document or adding one-click deployment to the user's own battles.
PREPARE = r"""async()=>{
  const B=MW.Features.Composer.BattleDocument,E=MW.SceneEngine;
  const themes=MW.BattleScenery.catalog,shots=['wide','push','orbit','first','shoulder','third'];
  const source=[];
  for(const [i,theme] of themes.entries()){
    const log=B.blank(),preset=['lotus','frost','aegis','blaze'][i];
    log.appearance={scenery:theme.id,round:false};log.hud=false;
    log.skills[0].preset=preset;
    log.moves.push({id:1,kind:'attack',actor:1,target:2,round:1,skill:1,amount:0,shot:'wide',ms:2000});
    source.push(E.encode(B.build(log,30).doc));
  }
  const doc=structuredClone(MW.S.doc);
  doc.rgl=source.join('\n');doc.meta.name='BattleSceneryQA';
  await MW.api.save(doc.meta.name,doc);
  const saved=(await MW.api.load(doc.meta.name)).doc;
  return saved.rgl.split('\n').filter(v=>v.startsWith('<compose>')).map(line=>{
    const board=E.decode(line).layers.find(l=>l.extra?.battleLog);
    const log=B.editable(board.extra.battleLog,board.src);
    return {id:log.appearance.scenery,views:shots.map(shot=>{
      const test=structuredClone(log);test.moves[0].shot=shot;
      const {board,plan}=B.build(test,30);
      return {board,frame:plan.items[0].hit+4,shot};
    })};
  });
}"""

COMPARE = r"""async samples=>{
  const b=MW.BattleScene,c=document.createElement('canvas');c.width=960;c.height=540;
  const g=c.getContext('2d',{willReadFrequently:true}),missing=new Set(),out=[];
  // Use the movie encoder's canvas setting on both sides. The editor has
  // already cropped, zoomed and presented the portraits at several sizes.
  g.imageSmoothingQuality='high';
  const images=['bai-normal','hei-normal'].map(key=>MW.Stage.compositeTools.getImage(key));
  await Promise.all(images.map(im=>im.img.decode()));
  const hash=async bytes=>[...new Uint8Array(await crypto.subtle.digest('SHA-256',bytes))].map(v=>v.toString(16).padStart(2,'0')).join('');
  const draw=g.drawImage;
  for(const {id,views} of samples)for(const {board,frame,shot} of views){
    const render=()=>{
      g.setTransform(.5,0,0,.5,0,0);g.clearRect(0,0,1920,1080);
      const scene=b.draw(g,board,frame,30,missing);
      if(missing.size||scene.stage!=='hit')throw Error('Incomplete '+id+' '+shot+' '+[...missing]);
      return g.getImageData(0,0,c.width,c.height).data;
    };
    // Check the first presentation independently of browser bitmap decoding.
    // The theme, final projected floor and Rust effects are all canvases.
    g.drawImage=function(pic,...args){if(!(pic instanceof HTMLImageElement))return draw.call(this,pic,...args);};
    const art=await hash(render());
    g.drawImage=draw;
    // Run the same pose again after the portrait decoder has warmed up.
    render();
    out.push([id,shot,art,await hash(render())]);
  }
  return out;
}"""

CHECK_TERRAIN = r"""async()=>{
  const B=MW.Features.Composer.BattleDocument,b=MW.BattleScene,log=B.blank();
  const c=document.createElement('canvas');c.width=1920;c.height=1080;
  const g=c.getContext('2d',{willReadFrequently:true}),miss=new Set();
  const tex=document.createElement('canvas');tex.width=65;tex.height=45;
  const brush=tex.getContext('2d');brush.fillStyle='#6a2643';brush.fillRect(0,0,65,45);
  brush.fillStyle='#5cefa7';brush.fillRect(0,0,27,45);
  const asset=await MW.Casting.store(new File([await new Promise(ok=>tex.toBlob(ok))],'scenery-map.png',{type:'image/png'}));
  const entry=MW.Stage.compositeTools.getImage(asset);await entry.img.decode();
  const draw=l=>{
    const plan=b.compile(l,30);
    const guide={tiles:plan.tiles,active:plan.active,hp:plan.hp,actor:-1,target:-1,path:[]};
    g.clearRect(0,0,1920,1080);b.overview(g,l,guide,l.view,miss);
    const hash=(x,y,w,h)=>{
      const d=g.getImageData(x,y,w,h).data;
      let v=2166136261;for(const b of d)v=Math.imul(v^b,16777619);return v;
    };
    return [hash(800,68,300,183),hash(846,544,270,150)];
  };
  log.hud=false;
  const base=draw(log),future=draw({...log,appearance:{scenery:'future-theme'}});
  if(String(base)!==String(future))throw Error('Unknown themes must use legacy appearance');
  const map={src:asset,cols:7,rows:5,width:111,height:123,dx:7,dy:-4,lines:33};
  const original=draw({...log,version:3,map});
  const capture=()=>g.getImageData(846,544,270,150).data,reference=capture();
  for(const {id} of MW.BattleScenery.catalog){
    const appearance={scenery:id},active=draw({...log,version:3,map,appearance});
    // The old terrain uses anti-aliased triangle clips. Their subpixel
    // coverage can differ by a few levels near seams under software Skia when
    // the sky changes, while the vast majority (>99.5%) stays within 1 level.
    const now=capture();
    let maxDiff=0,over1=0;
    for(let i=0;i<now.length;i++){
      const d=Math.abs(now[i]-reference[i]);
      if(d>maxDiff)maxDiff=d;
      if(d>1)over1++;
    }
    if(active[0]===original[0]||maxDiff>8||over1>now.length*0.005)
      throw Error('Custom terrain was replaced by '+id+' (maxDiff='+maxDiff+', over1='+over1+')');
    const clear={...map,src:''},thin=draw({...log,version:3,map:{...clear,lines:0},appearance});
    const solid=draw({...log,version:3,map:{...clear,lines:100},appearance});
    if(thin[1]===solid[1]||thin[1]===original[1])throw Error('Grid opacity ignored '+id);
    const wide={...clear,cols:20,rows:20};
    draw({...log,version:3,map:wide,appearance});
    if(String(active)!==String(draw({...log,version:3,map,appearance})))throw Error('Stale cache '+id);
  }
  if(miss.size)throw Error('Missing asset '+[...miss]);
  return true;
}"""

SHEET = r"""samples=>{
  const out=document.createElement('canvas');out.width=1800;out.height=1190;
  const g=out.getContext('2d'),c=document.createElement('canvas');
  c.width=1920;c.height=1080;
  const x=c.getContext('2d',{willReadFrequently:true});
  g.fillStyle='#0f171f';g.fillRect(0,0,1800,1190);
  g.font='600 34px "Microsoft YaHei"';g.fillStyle='#f0f5f7';g.fillText('摸工坊    /    战场风景',34,58);
  g.textAlign='right';g.font='22px "Microsoft YaHei"';g.fillStyle='#a1b4be';g.fillText('战斗剧本    ·    界面与外观    /    远景背景',1766,57);g.textAlign='left';
  for(const [i,{id,views}] of samples.entries()){
    const {board,frame}=views[0],p=board.extra.battleLog;
    const theme=MW.BattleScenery.resolve(p.appearance);
    const X=34+i%2*880,Y=94+Math.floor(i/2)*547;
    const scene=MW.BattleScene.draw(x,board,frame,30,new Set());
    g.save();g.beginPath();g.roundRect(X,Y,852,479,12);g.clip();g.drawImage(c,X,Y,852,479);g.restore();
    g.fillStyle=theme.rim;g.font='600 23px "Microsoft YaHei"';g.fillText(theme.name,X+3,Y+516);
    g.textAlign='right';g.fillStyle='#afc4cd';g.font='20px "Microsoft YaHei"';
    g.fillText(MW.Rules.battlePresets().find(v=>v.id===scene.skill.preset).name,X+849,Y+516);g.textAlign='left';
  }
  return out.toDataURL().split(',')[1];
}"""


def exercise(page, url):
    q, ev = page.locator, page.evaluate
    page.set_default_timeout(24000)
    proof = Path(os.environ.get("MW_SCENERY_PROOF", layout.REPORT / "battle-scenery"))
    proof.mkdir(parents=True, exist_ok=True)
    page.goto(url + "?mode=battle&skin=echo&theme=light", wait_until="domcontentloaded")
    q("#btCreate").click()
    q("[data-bt=script]").click()
    original = ev("()=>MW.S.doc.rgl")

    def pixel(canvas):
        return q("#" + canvas).evaluate("c=>[...c.getContext('2d').getImageData(998,118,1,1).data]")

    def tool(key):
        q(f"[data-tool={key}]").click()

    def look():
        tool("appearance")
        q("[data-look-tab=background]").click()

    def select(key):
        q(f"[data-scenery={key}]").click()
        assert q(f"[data-scenery={key}]").get_attribute("aria-pressed") == "true"
        assert q("[data-scenery][aria-pressed=true]").count() == 1
        return pixel("btLookCanvas")

    default = pixel("btCodeCanvas")
    look()
    assert q("[data-scenery]").count() == len(THEMES)
    colors = {key: select(key) for key in THEMES}
    assert len({tuple(v) for v in [*colors.values(), default]}) == 5, colors
    tool("moon")
    assert pixel("btLookCanvas") == default
    q("[data-look=background]").select_option("bg_hall")
    original_bg = pixel("btLookCanvas")
    assert original_bg != default and select("bamboo") == colors["bamboo"]
    tool("restoreScene")
    assert pixel("btLookCanvas") == original_bg
    q("[data-look=background]").select_option("")
    png = ev("""()=>{const c=document.createElement('canvas');c.width=144;c.height=256;
      const g=c.getContext('2d');g.fillStyle='#bf8132';g.fillRect(0,0,c.width,c.height);
      return c.toDataURL().split(',')[1]}""")
    q("#btBackgroundFile").set_input_files({"name": "personal.png", "mimeType": "image/png", "buffer": base64.b64decode(png)})
    q("[data-look=zoom]").fill("142")
    q("[data-look=y]").fill("-31")
    select("snow")
    tool("restoreScene")
    assert q("[data-look=zoom]").input_value() == "142" and q("[data-look=y]").input_value() == "-31"
    assert pixel("btLookCanvas") == [191,129,50,255]
    tool("cancel")
    q("dialog.cm-review-dialog[open] [data-review-ok]").click()
    assert pixel("btCodeCanvas") == default and ev("()=>MW.S.doc.rgl") == original
    print("PASS 4 scenic thumbnails, default, media and imported crop restoration, cancellation", flush=True)

    look()
    select("bamboo")
    page.mouse.move(2, 2)
    layout.idle(page, 140)
    page.screenshot(path=str(proof / "场景选择.png"))
    for width,height in ((1280,720),(1024,680),(800,700),(720,680)):
        page.set_viewport_size(dict(width=width,height=height))
        layout.idle(page, 90)
        bad = ev("""()=>[...document.querySelectorAll('#btLookForm,#btLookForm label,#btLookForm .bt-scenery,.bt-appearance nav,#btLookForm button')]
          .filter(n=>n.offsetWidth&&n.scrollWidth>n.clientWidth+2).map(n=>n.id||n.className||n.tagName)""")
        assert not bad, (width,bad)
        assert q(".bt-appearance nav").bounding_box()["height"] >= 32
    ev("()=>MW.Skin.setTheme('dark')")
    select("snow")
    page.screenshot(path=str(proof / "窄屏外观.png"))
    ev("()=>MW.Skin.setTheme('light')")
    page.set_viewport_size(dict(width=1600,height=900))
    tool("apply")
    assert pixel("btCodeCanvas") == colors["snow"]
    tool("cancel")
    q("[data-bt=lineup]").click()
    q("#btUndo").click()
    assert pixel("btCanvas") == default
    q("#btRedo").click()
    assert pixel("btCanvas") == colors["snow"]
    assert ev("()=>MW.S.doc.rgl") == original
    print("PASS 5 viewport widths, light/dark, live script preview, undo and redo", flush=True)

    samples = ev(PREPARE)
    assert [s["id"] for s in samples] == THEMES
    assert ev(CHECK_TERRAIN)
    print("PASS native save/reload, custom map priority, grid opacity, 20x20 and unknown theme fallback", flush=True)


def verify_movie_parity():
    proof = Path(os.environ.get("MW_SCENERY_PROOF", layout.REPORT / "battle-scenery"))
    proof.mkdir(parents=True, exist_ok=True)
    tmp = layout.ROOT / ".build-tmp"
    tmp.mkdir(exist_ok=True)
    # Hold the CPU rasterizer constant (same approach as test_battle_draw.py)
    # so editor and movie.html never mix different Skia backing surfaces on CI.
    with tempfile.TemporaryDirectory(prefix="scenery-parity-", dir=tmp) as path:
        proc, url = layout.start_server(path)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(
                    channel="msedge", headless=True,
                    args=["--disable-gpu", "--disable-accelerated-2d-canvas"],
                )
                errors = []
                try:
                    ctx = browser.new_context()
                    page = ctx.new_page()
                    page.set_default_timeout(24000)
                    page.set_viewport_size({"width": 1600, "height": 900})
                    page.on("pageerror", lambda error: errors.append(str(error)))
                    page.add_init_script("localStorage.setItem('mw.tourDone','1')")
                    page.goto(url + "?mode=battle&skin=echo&theme=light", wait_until="domcontentloaded")
                    page.locator("#btCreate").click()
                    page.locator("[data-bt=script]").click()
                    samples = page.evaluate(PREPARE)
                    assert [s["id"] for s in samples] == THEMES
                    expected = page.evaluate(COMPARE, samples)
                    assert len(expected) == 24 and len({row[2] for row in expected}) == 24
                    movie = ctx.new_page()
                    movie.on("pageerror", lambda error: errors.append(str(error)))
                    movie.goto(url + "movie.html")
                    assert movie.evaluate("()=>document.body.id") == "mwMovie"
                    movie.evaluate("()=>MW.Rules.init()")
                    assert movie.evaluate("()=>MW.Rules.revision") == page.evaluate("()=>MW.Rules.revision")
                    actual = movie.evaluate(COMPARE, samples)
                    repeated = []
                    for i, (left, right) in enumerate(zip(expected, actual)):
                        if left == right:
                            continue
                        key, shot = left[:2]
                        repeated.append([key, shot])
                        item = next(s for s in samples if s["id"] == key)
                        chosen = [{"id": key, "views": [v for v in item["views"] if v["shot"] == shot]}]
                        expected[i], = page.evaluate(COMPARE, chosen)
                        actual[i], = movie.evaluate(COMPARE, chosen)
                    assert not errors, errors
                    assert expected == actual, [(a[:2], b[:2]) for a, b in zip(expected, actual) if a != b]
                    (proof / "四景实拍.png").write_bytes(base64.b64decode(movie.evaluate(SHEET, samples)))
                    (proof / "场景验收.json").write_text(json.dumps(dict(
                        revision=page.evaluate("()=>MW.Rules.revision"), themes=THEMES,
                        widths=[1600, 1280, 1024, 800, 720], frameSize=[960, 540],
                        shot="命中后第 4 帧", movieEqualsEditor=True, repeated=repeated,
                        fields=["主题", "镜头", "首帧风景与技能，不含立绘", "立绘预热后的整帧"],
                        sha256=expected), ensure_ascii=False, indent=2), encoding="utf-8")
                finally:
                    browser.close()
        finally:
            proc.terminate()
            proc.wait(timeout=10)
    print("PASS 24 scenery and 24 warmed full-frame hashes across 4 scenes and 6 cameras in movie.html", flush=True)


if __name__ == "__main__":
    layout.run(exercise)
    verify_movie_parity()
