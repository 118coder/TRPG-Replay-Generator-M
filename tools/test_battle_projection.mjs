// Compare the paint-only mesh buffer to the public JSON camera at identical times.
// Set MW_BENCH=1 for timings. Correctness never depends on wall-clock speed.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { performance } from 'node:perf_hooks';
import vm from 'node:vm';

const MW={};
vm.runInNewContext(readFileSync(new URL('../frontend/js/kernel-rules.js',import.meta.url),'utf8'),{
  window:{MW},TextDecoder,TextEncoder,WebAssembly
});
const bytes=readFileSync(process.argv[2]||new URL('../frontend/assets/moworkshop-rules.wasm',import.meta.url));
await MW.Rules.init(bytes);
const regular=request=>MW.Rules.call('battle.frame',request);
const paint=request=>MW.Rules.battleFrame(request);
const sample=(cols,rows,shot,progress=0)=>({
  map:{cols,rows},tiles:[[-2,1],[2,-1]],actor:0,target:1,shot,progress,
  frames:24,cast:12,flight:18,staged:true,active_ids:[0,1],facing:[true,false]
});
let samples=0;
function compare(args){
  const result=paint(args);
  assert.equal(JSON.stringify(result),JSON.stringify(regular(args)),JSON.stringify(args));
  samples++;
  return result;
}
for(const [cols,rows] of [[7,5],[20,20],[11,17],[20,5]]) {
  for(const shot of ['wide','push','shoulder','third','first','orbit']) {
    for(const t of [0,0.2,0.24,0.48,0.57,0.9,1,0.48,0.33]){
      const args=sample(cols,rows,shot,t);
      compare(args);
      compare({...args,kind:'rotate',degrees:270,turn:-90,turntable:true});
      compare({...args,kind:'walk',path:[[-1,1],[0,1],[0,0],[1,0],[1,-1]]});
    }
  }
}
const old={...sample(7,5,'wide'),map:undefined,staged:false};
assert.equal(compare(old).grid.length,8);
const full=sample(20,20,'wide',0.15),still=compare(full).grid,initial=JSON.stringify(still);
assert.equal(compare({...full,progress:0.6}).grid,still);
assert.notEqual(compare({...full,view:{yaw:0.2,pitch:0,zoom:1}}).grid,still);
assert.equal(JSON.stringify(still),initial);
assert.equal(JSON.stringify(compare(full).grid),initial);
assert.throws(()=>paint({...full,map:{cols:21,rows:5}}));
assert.throws(()=>paint({...full,progress:2}));
assert.equal(JSON.stringify(compare(full).grid),initial);
console.log('PASS',samples,'mesh comparisons, static reuse, old-frame stability, validation and seek recovery');
if(process.env.MW_BENCH==='1'){
  const median=a=>[...a].sort((x,y)=>x-y)[Math.floor(a.length/2)];
  const report=[];
  for(const [cols,rows,shot] of [[7,5,'wide'],[20,20,'wide'],[20,20,'orbit']]){
    const requests=Array.from({length:120},(_,i)=>sample(cols,rows,shot,i/119));
    const measure=fn=>{
      let checksum=0;
      const start=performance.now();
      for(const q of requests)checksum+=fn(q).grid[1][1][0];
      assert.ok(Number.isFinite(checksum));
      return (performance.now()-start)*1000/requests.length;
    };
    measure(paint);measure(regular);
    const a=[],b=[];
    for(let i=0;i<9;i++){
      if(i%2){b.push(measure(paint));a.push(measure(regular));}
      else{a.push(measure(regular));b.push(measure(paint));}
    }
    const previous=median(a),current=median(b);
    report.push({cols,rows,shot,framesPerRun:requests.length,repeats:a.length,
      jsonUs:+previous.toFixed(2),packedUs:+current.toFixed(2),ratio:+(previous/current).toFixed(2)});
  }
  console.log(JSON.stringify({revision:MW.Rules.revision,report}));
}
