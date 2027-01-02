"""Offline Edge tests for the stage and its Rust RGBA bridge.

Optional --benchmark --previous DIR compares an older frontend checkout with
this one in the same browser. It never opens the user's project or a server.
"""
from __future__ import annotations

import argparse
import base64
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FRONT = ROOT / "frontend"

SETUP = r"""()=>{
  const tex=document.createElement('canvas');
  tex.width=80;tex.height=48;
  const ink=tex.getContext('2d');
  ink.fillStyle='#ee0c3c';ink.fillRect(0,8,80,32);
  ink.fillStyle='#11ec93';ink.fillRect(32,0,16,48);
  const options={MW,num:(v,d)=>Number.isFinite(parseFloat(v))?+v:d,
    getImage:key=>key==='badge'?{ready:true,img:tex}:null,mod:(x,d)=>(x%d+d)%d,
    seeded:(i,s=1)=>{const x=Math.sin(i*12.9898+s*78.233)*43758.5453;return x-Math.floor(x)}};
  const S=MW.Features.Stage, engine=S.createSceneEffects(options), bg=S.createBackgroundPainters(options);
  const canvas=document.createElement('canvas'), g=canvas.getContext('2d',{willReadFrequently:true});
  function resize(width){
    canvas.width=width;canvas.height=width*9/16;
  }
  resize(640);
  function draw(spec,t=35,layer='front'){
    const width=canvas.width, m=new DOMMatrix().scale(width/1920), world=m.translate(180,110);
    g.resetTransform();g.clearRect(0,0,width,canvas.height);
    if(spec.ambient){g.setTransform(m);bg.drawWeather(g,spec.ambient,t,{});g.resetTransform();}
    else {
      const params={amount:80,wind:-0.6,size:1.4,speed:1,...spec};
      engine.drawParticles(g,[{lt:t,c:{kind:'particle',line:8,params}}],t,layer,{},m,world);
    }
    if(g.globalAlpha!==1||!g.getTransform().isIdentity)throw Error('Stage state leaked after '+spec.preset);
  }
  function sample(spec,t,layer){
    draw(spec,t,layer);
    const data=g.getImageData(0,0,canvas.width,canvas.height).data;
    let count=0,sum=0,red=0,green=0,yFirst=canvas.height,yLast=-1,hash=2166136261;
    for(let i=3;i<data.length;i+=4){
      if(!data[i])continue;
      count++;sum+=data[i];
      if(data[i-3]>data[i-2]*2)red++;
      if(data[i-2]>data[i-3]*2)green++;
      const y=Math.floor(i/4/canvas.width);
      yFirst=Math.min(y,yFirst);yLast=y;
      // Edge can return straight RGB one unit apart when a canvas transitions
      // between CPU/GPU. Check every composited channel and alpha exactly.
      for(let k=i-3;k<i;k++)hash=Math.imul(hash^Math.round(data[k]*data[i]/255),16777619);
      hash=Math.imul(hash^data[i],16777619);
      hash=Math.imul(hash^i,16777619);
    }
    return {hash,count,sum,red,green,yFirst,yLast};
  }
  window.current={resize,draw,sample,g,tex};
}"""

CHECK = r"""()=>{
  const {sample,resize,tex}=current, kinds=MW.Rules.call('particle.kinds');
  const check=(x,msg)=>{if(!x)throw Error(msg)};
  check(kinds.length>=45&&kinds.length===new Set(kinds).size&&!kinds.includes('stop'),'catalog');
  // The three strengths of rain/snow intentionally share a motion law.
  // Compare them with their catalog counts and sizes, not identical overrides.
  const strengths={rain_s:[90,.7],rain_m:[180,1],rain_l:[360,1.3],snow_s:[50,.8],snow_m:[110,1.1],snow_l:[220,1.6]};
  const results={},set=new Set();
  for(const preset of kinds){
    const [amount,size]=strengths[preset]||[80,1.4],spec={preset,amount,size};
    const a=sample(spec), b=sample(spec,188.5);
    const c=sample(spec);
    check(a.count>0&&b.count>0&&a.hash!==b.hash&&a.hash===c.hash,'motion/replay '+preset);
    set.add(a.hash);results[preset]=a.count;
  }
  check(set.size===kinds.length,'unintended fallback to same effect '+set.size);
  for(const [short,full] of [['rain','rain_m'],['snow','snow_m'],['obsolete','dust']]){
    check(sample({preset:short}).hash===sample({preset:full}).hash,'legacy '+short);
  }
  const base={preset:'sakura',size:1,wind:0.5,amount:80};
  check(!sample({...base,amount:0}).count&&!sample({...base,preset:'stop'}).count,'empty/stop');
  check(sample({...base,amount:800}).count>sample({...base,amount:600}).count,'800 particles');
  const normal=sample(base),half=sample({...base,fade:70});
  check(!sample({...base,fade:70},0).count&&Math.abs(half.sum/normal.sum-.5)<.02,'fade');
  const back={...base,layer:'back'};
  check(!sample(back).count&&sample(back,35,'back').hash!==sample({...back,follow:'0'},35,'back').hash,'layer/world');
  check(sample({...base,follow:'1'}).hash!==normal.hash,'follow');
  check(sample({...base,area:'top'}).yLast<210&&sample({...base,area:'bottom'}).yFirst>150,'zones');
  const custom={...base,tex:'badge',size:2};
  const first=sample(custom);
  check(first.red>0&&first.green>0&&first.hash!==normal.hash,'custom sprite');
  for(let k=0;k<12;k++){
    const other=document.createElement('canvas');other.width=4;other.height=5;
    MW.Rules.particleFrame(current.g,1920,1080,'snow',50,2,1,55,k,'full',other);
  }
  check(first.hash===sample(custom).hash,'texture cache eviction');
  check(sample({...base,tex:'missing'}).hash===normal.hash,'pending texture');
  const rain={ambient:{rain:.8}},snow={ambient:{snow:.9}},dust={ambient:{dust:1}};
  for(const spec of [rain,snow,dust,{ambient:{rain:.5,snow:.5,dust:.5,fog:.3}}]){
    const x=sample(spec),y=sample(spec,72);
    check(x.count>0&&x.hash!==y.hash&&x.hash===sample(spec).hash,'weather '+JSON.stringify(spec));
  }
  check(!sample({ambient:{rain:.02}}).count,'weather threshold');
  resize(1920);check(sample(base).count>normal.count,'large');resize(640);
  check(first.hash===sample(custom).hash&&normal.hash===sample(base).hash,'resize / memory growth');
  return {results,distinct:set.size,customPixels:[first.red,first.green]};
}"""

BENCH = r"""({iterations,width})=>{
  const rows={};
  const specs={rain:{preset:'rain_l',amount:360,size:1.3},snow:{preset:'snow_m',amount:110,size:1},
    leaves:{preset:'maple',amount:80,size:1},smoke:{preset:'smoke',amount:14,size:3},
    light:{preset:'light',amount:30,size:1.4},lantern:{preset:'lantern',amount:32,size:1.2},
    sprite:{preset:'sakura',amount:80,size:1,tex:'badge'},weather:{ambient:{rain:.5,snow:.4,dust:.3}}};
  for(const [name,spec] of Object.entries(specs)){
    rows[name]={};
    for(const [key,renderer] of [['old',window.previous],['rust',current]]){
      if(!renderer)continue;
      renderer.resize(width);
      const elapsed=[];
      for(let i=-6;i<iterations;i++){
        const start=performance.now();
        renderer.draw(spec,18+i);
        renderer.g.getImageData(0,0,1,1);
        if(i>=0)elapsed.push(performance.now()-start);
      }
      elapsed.sort((a,b)=>a-b);
      rows[name][key]=[.5,.95].map(p=>+elapsed[Math.floor(elapsed.length*p)].toFixed(2));
    }
  }
  return rows;
}"""


def load_stage(page, front):
    for name in ("scene-effects", "background-painters"):
        page.add_script_tag(path=str(front / "js" / "features" / "stage" / (name + ".js")))
    page.evaluate(SETUP)


def main():
    from playwright.sync_api import sync_playwright
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--wasm", type=Path, default=FRONT / "assets" / "moworkshop-rules.wasm")
    ap.add_argument("--previous", type=Path, help="path to a previous frontend containing js/")
    ap.add_argument("--benchmark", action="store_true")
    ap.add_argument("--iterations", type=int, default=32)
    ap.add_argument("--json", type=Path)
    args = ap.parse_args()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(channel="msedge", headless=True)
        page = browser.new_page()
        page.route("**/*", lambda route: route.abort())
        page.evaluate("window.MW={S:{summary:{}}}")
        page.add_script_tag(path=str(FRONT / "js" / "kernel-rules.js"))
        page.evaluate("s=>MW.Rules.init(Uint8Array.from(atob(s),v=>v.charCodeAt(0)))",
                      base64.b64encode(args.wasm.read_bytes()).decode("ascii"))
        if args.previous:
            load_stage(page, args.previous)
            page.evaluate("window.previous=window.current;void 0")
        load_stage(page, FRONT)
        result = page.evaluate(CHECK)
        print("PASS", result["distinct"], "distinct Rust effects, seek, texture/eviction, zones, transforms, weather", flush=True)
        if args.benchmark:
            for width in (960, 1920):
                rows = page.evaluate(BENCH, {"iterations": max(10, args.iterations), "width": width})
                result[str(width)] = rows
                print(width, "median/p95 ms", rows, flush=True)
        if args.json:
            args.json.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
        browser.close()


if __name__ == "__main__":
    main()
