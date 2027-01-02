"""Render real Rust skill and particle movies from a disposable editor project.

Uses the editor API, Rust job service, production movie.html, FFmpeg and ffprobe.
No recording, player shim, custom assets, downloads or external Python imaging
libraries. Set MW_TEST_SERVER, MW_TEST_FRONTEND and, for dev builds, MW_LIVE_DIR.
The default run removes its temporary files. --out DIR keeps the demo and proof.
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import time
from fractions import Fraction
from pathlib import Path

from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import ROOT, start_server


def binary(name):
    value = os.environ.get(f"MW_{name.upper()}")
    if value:
        return str(Path(value).resolve())
    candidate = ROOT / f"{name}.exe"
    return str(candidate) if candidate.is_file() else shutil.which(name) or name


def run(name, *args):
    return subprocess.run([binary(name), "-v", "error", *args], timeout=180,
                          stdout=subprocess.PIPE, check=True).stdout


def inspect(path, width, fps, count, alpha=False):
    """Decode the whole stream to catch truncated tails, not just container metadata."""
    info = json.loads(run("ffprobe", "-count_frames", "-show_entries",
                          "stream=codec_type,codec_name,width,height,pix_fmt,avg_frame_rate,nb_read_frames",
                          "-of", "json", path))
    stream, = info["streams"]
    assert stream["codec_type"] == "video" and stream["codec_name"] == ("prores" if alpha else "h264"), info
    assert (stream["width"], stream["height"]) == (width, width * 9 // 16), info
    assert Fraction(stream["avg_frame_rate"]) == fps and int(stream["nb_read_frames"]) == count, info
    if alpha:
        assert "yuva444" in stream["pix_fmt"], stream
    with path.open("rb") as source:
        digest = hashlib.sha256()
        for part in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(part)
    stream["sha256"] = digest.hexdigest()
    stream["bytes"] = path.stat().st_size
    return stream


def sample_frames(source, out, frames, *, alpha=False):
    out.mkdir()
    frames = sorted(set(frames))
    filt = "select=" + "+".join(f"eq(n\\,{n})" for n in frames)
    if alpha:
        filt += ",alphaextract,format=gray"
    run("ffmpeg", "-xerror", "-i", source, "-vf", filt, "-fps_mode", "passthrough",
        "-threads", "2", out / "%05d.png")
    paths = sorted(out.glob("*.png"))
    assert len(paths) == len(frames), (frames, paths)
    return dict(zip(frames, paths))


def encode(path):
    return base64.b64encode(path.read_bytes()).decode("ascii")


def export(page, tmp, name, width, end, fmt="mp4", start=0, **extra):
    options = dict(format=fmt, width=width, start=start, end=end, audio=False,
                   crf=11, projectName="摸工坊", episodeName=name, outDir=str(tmp), **extra)
    job = page.evaluate("o=>MW.api.movieDoc('start',MW.S.doc,o,'')", options)
    deadline = time.monotonic() + 360
    while not job["terminal"]:
        if time.monotonic() >= deadline:
            page.evaluate("id=>MW.api.movie('cancel',id)", job["id"])
            raise TimeoutError(job)
        page.wait_for_timeout(300)
        job = page.evaluate("id=>MW.api.movie('status',id)", job["id"])
    assert job["ok"] and job["ready"] and job["generated"] and not job["warnings"], job
    assert job["frames"] == end - start and job["done"] == end - start, job
    path = Path(job["path"])
    assert path.is_file() and path.resolve().is_relative_to(tmp.resolve()), path
    print(f"PASS {name} {width}x{job['height']} {job['fps']} fps, {job['frames']} frames, "
          f"{path.stat().st_size:,} bytes", flush=True)
    return path


# A single, isolated project in browser memory. Job requests carry this exact
# document. No edits, save or auto-save can refer to an existing project.
SETUP = r"""async({group,fps,theme})=>{
  const {S,Stage}=MW;
  const config={...S.doc.config,width:1920,height:1080,frameRate:fps};
  const doc={...S.doc,config,overrides:{lines:{}},rgl:''};
  const skills=[];
  let total;
  if(group==='battle'){
    const B=MW.Features.Composer.BattleDocument,P=MW.BattlePresets,E=MW.SceneEngine;
    const order=['moon','thorn','lotus','frost','storm','aegis','blaze','void','meteor','tide','blade','butterfly'];
    const themes=theme==='all'?['bamboo','snow','maple','aether']:[theme];
    const parts=[];
    total=0;
    for(const [part,scenery] of themes.entries()){
      const ids=themes.length===1?order:order.slice(part*3,part*3+3);
      const bg=MW.BattleScenery?.catalog.find(c=>c.id===scenery);
      if(scenery&&!bg)throw Error('Unknown battle scenery '+scenery);
      let log=B.blank();
      log.cast[0].x=-1;log.cast[1].z=0;
      for(const role of log.cast)role.hp=themes.length===1?200:100;
      if(bg)log.appearance={scenery};
      for(const [i,id] of ids.entries()){
        const card=P.get(id),actor=i%2+1;
        log=P.prepare(log,{id,owners:[actor],fxScale:106}).copy;
        const skill=log.skills.at(-1);
        log.moves.push({id:i+1,round:Math.floor(i/2)+1,kind:'attack',actor,target:3-actor,
          skill:skill.id,amount:card.amount,ms:card.ms,shot:card.shot});
      }
      const built=B.build(log,fps);
      built.doc.name=bg?.name||'战斗演出';
      const line=E.encode(built.doc),roundTrip=E.decode(line).layers[0].extra.battleLog;
      parts.push(line);
      for(const [i,item] of built.plan.items.entries()){
        const before=MW.BattleScene.sample(roundTrip,fps,item.hit-1);
        const impact=MW.BattleScene.sample(roundTrip,fps,item.hit);
        const id=ids[i],skill=impact.skill;
        if(skill.preset!==id||!MW.BattleFX.enabled(skill)||impact.stage!=='hit'||before.stage==='hit'||
           before.hp[item.target]!==item.before[item.target]||impact.hp[item.target]!==item.after[item.target])
          throw Error('Timing, hit or HP mismatch for '+id);
        skills.push({id,name:skill.name,theme:bg?.name||'月夜',hit:total+item.hit,start:total+item.start,
          end:total+item.end,before:item.before[item.target],after:item.after[item.target]});
      }
      total+=built.plan.total;
    }
    doc.rgl=parts.join('\n');
  }else{
    total=45;
    doc.rgl=['<background>:bg_street','<animation>:(bai,hei)',
      '<fx:particle.lantern>:time=(0,45),amount=(20,20),size=1.3,wind=0.5,layer=back,area=top',
      '<fx:particle.snow_m>:time=(0,45),amount=(108,108),size=1.2,wind=-0.8,layer=front,area=full',
      '<wait>:45'].join('\n');
  }
  S.doc=doc;S.view.quality='full';
  await MW.compileNow();
  if(S.tl.totalFrames!==total||S.tl.fps!==fps)throw Error('Unexpected duration');
  if((S.tl.audio||[]).length)throw Error('Fixture must be silent');
  if(group==='particles'&&S.tl.cues.map(c=>c.params.layer).join(',')!=='back,front')throw Error('Layer order');
  if(group==='battle'&&(S.tl.cues.length!==(theme==='all'?4:1)||S.tl.cues.some(c=>c.kind!=='compose')))throw Error('Missing battle');
  const canvas=(w=1920)=>{const cv=document.createElement('canvas');cv.width=w;cv.height=w*9/16;return cv};
  const pixels=cv=>cv.getContext('2d').getImageData(0,0,cv.width,cv.height).data;
  function preview(t,w=1920,opts={}){
    const cv=canvas(w);cv.getContext('2d').imageSmoothingQuality='high';
    if(!Stage.renderFrame(cv,t,opts))throw Error('No preview');
    return cv;
  }
  async function decoded(b64,w){
    const img=new Image();img.src='data:image/png;base64,'+b64;await img.decode();
    if(img.naturalWidth!==w||img.naturalHeight!==w*9/16)throw Error('Bad movie dimensions');
    const cv=canvas(w);cv.getContext('2d').drawImage(img,0,0);return cv;
  }
  function diff(a,b,alpha=false){
    let sum=0,peak=0,n=0,changed=0;
    for(let i=0;i<a.length;i+=4){
      if(alpha){
        const d=Math.abs(a[i+3]-b[i]);sum+=d;n++;peak=Math.max(peak,d);changed+=d>1;
      }else{
        const d0=Math.abs(a[i]-b[i]),d1=Math.abs(a[i+1]-b[i+1]),d2=Math.abs(a[i+2]-b[i+2]);
        sum+=d0+d1+d2;n+=3;peak=Math.max(peak,d0,d1,d2);changed+=Math.max(d0,d1,d2)>8;
      }
    }
    return {mae:+(sum/n).toFixed(5),peak,changed};
  }
  const transparent={transparent:true,layers:{bg:false,am:false,ams:false,bb:false,bbs:false,subtitle:false,fx:true}};
  window.proofTools={canvas,pixels,preview,decoded,diff,transparent};
  preview(0);await document.fonts.ready;
  await Promise.all([...document.images].filter(im=>im.complete).map(im=>im.decode().catch(()=>{})));
  await new Promise(r=>setTimeout(r,350));
  preview(0);await new Promise(requestAnimationFrame);
  return {total,skills,revision:MW.Rules.revision};
}"""


# Compare the same target with a fresh target after every format switch.
# Explicitly opaque destinations must refuse transparency, not flatten to black.
ALPHA_SWITCH = r"""()=>{
  const {canvas,pixels,diff,transparent}=proofTools;
  const {Stage,S}=MW;
  const check=(v,msg)=>{if(!v)throw Error(msg)};
  const counts=data=>{
    let clear=0,solid=0,soft=0;
    for(let i=3;i<data.length;i+=4){
      if(!data[i])clear++;else if(data[i]===255)solid++;else soft++;
    }
    return {clear,solid,soft};
  };
  const out={};
  for(const method of ['proof','renderFrame']){
    const draw=(cv,t,opts)=>{
      if(method==='proof')Stage.proof(cv,S.doc,S.tl,t,false,opts);
      else check(Stage.renderFrame(cv,t,opts),'missing preview');
    };
    const shared=canvas(),rows=[];
    for(const [t,alpha] of [[2,false],[28,true],[28,false],[2,true]]){
      const fresh=canvas(),opts=alpha?transparent:{};
      draw(shared,t,opts);draw(fresh,t,opts);
      const a=pixels(shared),b=pixels(fresh),row=counts(a);
      let differentAlpha=0;
      for(let i=3;i<a.length;i+=4)differentAlpha+=a[i]!==b[i];
      const delta=diff(a,b);
      check(!differentAlpha&&delta.mae<.05,method+' old pixels after switch '+JSON.stringify({row,delta,differentAlpha}));
      if(alpha)check(row.clear>1000000&&row.soft>1000&&row.solid>100,method+' invalid transparency '+JSON.stringify(row));
      else check(row.clear+row.soft===0&&row.solid===1920*1080,method+' lost background');
      rows.push({t,alpha,...row,differentAlpha,rgbError:delta.mae});
    }
    const opaque=canvas();opaque.getContext('2d',{alpha:false});
    draw(opaque,28,{});
    const before=pixels(opaque);
    let refused=false;
    try{draw(opaque,28,transparent)}catch(error){refused=/透明/.test(error.message)}
    check(refused&&diff(before,pixels(opaque)).peak===0,method+' overwrote opaque target');
    out[method]=rows;
  }
  return out;
}"""


SAMPLE = r"""async({width,frame,encoded,prior,alpha,contact})=>{
  const {preview,pixels,decoded,diff,transparent}=proofTools;
  const actual=await decoded(encoded,width),a=pixels(actual);
  const reference=pixels(preview(frame,width,alpha?transparent:{}));
  const error=diff(reference,a,alpha);
  const motion=prior?diff(a,pixels(await decoded(prior,width))):null;
  const result={frame,error,motion};
  // A whole-image RGB mean can hide a one-frame delay if the background is
  // static. Test the pixels that actually move near each integer HP contact.
  if(contact)result.alignment=[-1,1].map(offset=>{
    const other=pixels(preview(frame+offset,width));
    const delta=(x,y,i)=>Math.abs(x[i]-y[i])+Math.abs(x[i+1]-y[i+1])+Math.abs(x[i+2]-y[i+2]);
    let changed=0,closer=0;
    for(let i=0;i<a.length;i+=4){
      if(delta(reference,other,i)<72)continue;
      changed++;if(delta(reference,a,i)<delta(other,a,i))closer++;
    }
    return {offset,changed,closer};
  });
  return result;
}"""

# Classify actor pixels from the live stage; the exported frame should show
# snow over them and hide glowing lanterns behind them. Layer removal uses
# exactly the same cue mute flag as the timeline, restored even on error.
OCCLUSION = r"""async({frame,encoded})=>{
  const {preview,pixels,decoded,diff}=proofTools;
  const cues=MW.S.tl.cues,states=cues.map(c=>c.muted);
  const take=(front,back,actors)=>{
    cues.forEach(c=>{c.muted=c.params.layer==='front'?!front:!back});
    return pixels(preview(frame,1920,{layers:{am:actors,ams:actors}}));
  };
  try{
    const movie=pixels(await decoded(encoded,1920));
    const bg=take(false,false,false),plain=take(false,false,true);
    const sky=take(false,true,false),rear=take(false,true,true),full=take(true,true,true);
    const delta=(a,b,i)=>Math.max(Math.abs(a[i]-b[i]),Math.abs(a[i+1]-b[i+1]),Math.abs(a[i+2]-b[i+2]));
    let hidden=0,visible=0,behindMatch=0,frontMatch=0;
    for(let i=0;i<full.length;i+=4){
      if(delta(plain,bg,i)<48)continue;
      if(delta(sky,bg,i)>40&&delta(rear,plain,i)<2&&delta(full,rear,i)<2){
        hidden++;if(delta(movie,plain,i)<25)behindMatch++;
      }
      if(delta(full,rear,i)>32){
        visible++;if(delta(movie,full,i)<delta(movie,rear,i))frontMatch++;
      }
    }
    return {hidden,visible,behindMatch,frontMatch};
  }finally{cues.forEach((c,i)=>{if(states[i]===undefined)delete c.muted;else c.muted=states[i]})}
}"""


def compare(page, image, frame, width, prior=None, alpha=False, contact=False):
    return page.evaluate(SAMPLE, dict(width=width, frame=frame, encoded=encode(image),
                                      prior=encode(prior) if prior else None,
                                      alpha=alpha, contact=contact))


def particles(page, tmp, out):
    fixture = page.evaluate(SETUP, dict(group="particles", fps=30, theme=None))
    switches = page.evaluate(ALPHA_SWITCH)
    print("PASS repeated opaque/transparent proof and renderFrame, fresh and shared 1080p canvas", flush=True)
    movie = export(page, tmp, "雪夜天灯", 1920, fixture["total"])
    stream = inspect(movie, 1920, 30, fixture["total"])
    frames = (0, 2, 14, 28, 44)
    video = sample_frames(movie, tmp / "particles", frames)
    visible = page.evaluate(OCCLUSION, dict(frame=28, encoded=encode(video[28])))
    print("Occlusion", visible, flush=True)
    assert visible["hidden"] > 1000 and visible["visible"] > 100, visible
    assert visible["behindMatch"] > visible["hidden"] * .9, visible
    assert visible["frontMatch"] > visible["visible"] * .75, visible
    results = []
    for t in frames:
        row = compare(page, video[t], t, 1920, video[0] if t > 0 else None)
        results.append(row)
        assert row["error"]["mae"] < 4, row
    assert results[-1]["motion"]["changed"] > 10000, results[-1]
    png = export(page, tmp, "雪夜天灯校样", 1920, 29, "png", 28)
    direct = compare(page, png, 28, 1920)
    print("Lossless cold start vs preview", direct, flush=True)
    assert direct["error"]["mae"] < .25, direct
    layers = dict(bg=False, am=False, ams=False, bb=False, bbs=False, subtitle=False, fx=True)
    mov = export(page, tmp, "透明粒子", 1920, 29, "mov", 24, layers=layers)
    transparent = inspect(mov, 1920, 30, 5, alpha=True)
    alpha_files = sample_frames(mov, tmp / "alpha", range(5), alpha=True)
    alpha_rows = [compare(page, alpha_files[i], 24+i, 1920, alpha=True) for i in range(5)]
    print("ProRes alpha vs live stage", [row["error"] for row in alpha_rows], flush=True)
    assert all(row["error"]["mae"] < .5 for row in alpha_rows), alpha_rows
    if out:
        shutil.copyfile(movie, out / "雪夜天灯.mp4")
        shutil.copyfile(video[28], out / "雪夜天灯-解码帧.png")
        shutil.copyfile(alpha_files[4], out / "雪夜天灯-透明通道.png")
    return dict(revision=fixture["revision"], stream=stream, samples=results,
                occlusion=visible, png=direct, switches=switches, prores=transparent, alpha=alpha_rows)


# The contact sheet uses exported, decoded frames only. No UI mock or redrawn
# art is substituted if a clip failed. The tiny header stays outside the frames.
SHEET = r"""async rows=>{
  const cv=document.createElement('canvas');cv.width=1440;cv.height=1310;
  const g=cv.getContext('2d'),font='"Microsoft YaHei","Source Han Sans CN",sans-serif';
  g.fillStyle='#0e1722';g.fillRect(0,0,cv.width,cv.height);
  const write=(s,x,y,w,size,color)=>{
    g.fillStyle=color;g.font=w+' '+size+'px '+font;g.fillText(s,x,y);
  };
  write('摸工坊    /    战斗技能实录',32,52,600,28,'#f6f7f9');
  write('成片解码抽帧     ·     24 fps     ·     12 种技能',1022,49,500,19,'#b7c7d9');
  g.imageSmoothingQuality='high';
  for(const [i,row] of rows.entries()){
    const x=32+(i%3)*464,y=84+Math.floor(i/3)*304;
    const image=await proofTools.decoded(row.data,row.width);
    g.drawImage(image,x,y,448,252);
    write(String(i+1).padStart(2,'0')+'   '+row.name,x,y+280,600,18,'#f4f7fb');
    write(row.theme+'   ·   F '+String(row.frame).padStart(3,'0'),x+276,y+280,400,16,'#97b2c7');
  }
  return cv.toDataURL('image/png').split(',')[1];
}"""


def battle(page, tmp, out, theme, width):
    setup = page.evaluate(SETUP, dict(group="battle", fps=24, theme=theme))
    skills = setup["skills"]
    assert len(set(s["id"] for s in skills)) == 12
    movie = export(page, tmp, "战棋技能实录", width, setup["total"])
    stream = inspect(movie, width, 24, setup["total"])
    # Sample before, at and just after the exact HP contact frame of each skill.
    indices = [s["hit"] + offset for s in skills for offset in (-1, 0, 3)]
    cuts = [s["start"] for i, s in enumerate(skills) if i and s["theme"] != skills[i-1]["theme"]]
    indices.extend(t for cut in cuts for t in (cut-1, cut))
    frames = sample_frames(movie, tmp / "skills", indices)
    boundaries = []
    for cut in cuts:
        end = compare(page, frames[cut-1], cut-1, width)
        begin = compare(page, frames[cut], cut, width, frames[cut-1])
        assert max(end["error"]["mae"], begin["error"]["mae"]) < 6, (end, begin)
        assert begin["motion"]["changed"] > width * width * .2, begin
        boundaries.append([end, begin])
    gallery = []
    for record in skills:
        hit = record["hit"]
        records = []
        for at in (hit-1, hit, hit+3):
            result = compare(page, frames[at], at, width, frames[hit-1] if at > hit-1 else None,
                             contact=at == hit)
            assert result["error"]["mae"] < 6, (record, result)
            for neighbor in result.get("alignment", []):
                assert neighbor["changed"] > 60 and neighbor["closer"] > .7 * neighbor["changed"], (record, result)
            records.append(result)
        change = records[-1]["motion"]["changed"]
        assert change > width * width * .002, (record, records)
        record["samples"] = records
        if out:
            gallery.append(dict(data=encode(frames[hit+3]), frame=hit+3, width=width,
                                name=record["name"], theme=record["theme"]))
        print("PASS", record["name"], "hit", hit, "RGB MAE",
              [s["error"]["mae"] for s in records], "changed pixels", change, flush=True)
    if out:
        sheet = page.evaluate(SHEET, gallery)
        (out / "战棋技能-成片抽帧.png").write_bytes(base64.b64decode(sheet))
        shutil.copyfile(movie, out / "战棋技能实录.mp4")
    return dict(revision=setup["revision"], stream=stream, skills=skills, boundaries=boundaries)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", type=Path, help="keep MP4s, decoded stills and measurements")
    ap.add_argument("--group", choices=("all", "particles", "battle"), default="all")
    ap.add_argument("--theme", choices=("all", "bamboo", "snow", "maple", "aether"), default="all")
    ap.add_argument("--width", type=int, default=960, choices=(640, 960, 1280, 1920),
                    help="battle movie width; particle and transparency checks always use 1920")
    args = ap.parse_args()
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)
    results = {}
    with tempfile.TemporaryDirectory(prefix="mw-movie-rust-") as folder:
        tmp = Path(folder)
        server, url = start_server(folder)
        try:
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel="msedge", headless=True)
                page = browser.new_page()
                errors = []
                page.on("pageerror", lambda exc: errors.append(str(exc)))
                page.goto(url+"?mode=battle&tauri=1", wait_until="domcontentloaded")
                page.wait_for_function("()=>window.MW?.Rules.ready&&MW.S?.doc&&!MW.S.ui.compileBusy")
                if args.group in ("all", "particles"):
                    results["particles"] = particles(page, tmp, args.out)
                if args.group in ("all", "battle"):
                    results["battle"] = battle(page, tmp, args.out, args.theme, args.width)
                assert not errors, errors
                browser.close()
        finally:
            server.terminate()
            server.wait(timeout=15)
    if args.out:
        (args.out / "出片验收.json").write_text(json.dumps(results, ensure_ascii=False, indent=2), "utf-8")
    print("PASS real Rust movie diagnostics", ", ".join(results), flush=True)


if __name__ == "__main__":
    main()
