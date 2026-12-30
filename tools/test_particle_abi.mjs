// Browser-free checks on the exact pixel memory borrowed from the release WASM.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';

const bytes=readFileSync(process.argv[2]||new URL('../frontend/assets/moworkshop-rules.wasm',import.meta.url));
const module=await WebAssembly.instantiate(bytes,{});
const wasm=module.instance.exports,MW={};
vm.runInNewContext(readFileSync(new URL('../frontend/js/kernel-rules.js',import.meta.url),'utf8'),{
  window:{MW},TextDecoder,TextEncoder,WebAssembly:{instantiate:async()=>module}
});
await MW.Rules.init(bytes);
const kinds=MW.Rules.call('particle.kinds');
assert.ok(kinds.length>=45&&!kinds.includes('stop'));
for(const name of ['constellation','paper_crane','koi','ripples','aurora','fireworks']){
  assert.ok(kinds.indexOf(name)>=39,name+' must follow the original palette');
}
let stripFrames=0;
function sample(name,{amount=82,frame=27,base=97,wind=-.5,size=1,zone=0,width=640,key=0}={}){
  const index=kinds.indexOf(name);
  assert.ok(index>=0,name);
  const ptr=wasm.rules_particles_render(index,amount,size,wind,frame,base,zone,key,width)>>>0;
  if(!ptr)return null;
  const w=wasm.rules_particles_width(),h=w*9/16;
  assert.ok(w<=1920&&Number.isInteger(h));
  const regions=wasm.rules_particles_regions();
  // Preparing the region list is allowed to grow WebAssembly memory.
  const pixels=new Uint8Array(wasm.memory.buffer,ptr,w*h*4).slice();
  if(regions){
    stripFrames++;
    const rects=new Uint16Array(wasm.memory.buffer,Number(regions&0xffffffffn),Number(regions>>32n));
    assert.ok(rects.length%4===0&&rects.length<=240*4);
    const mask=new Uint8Array(w*h);
    for(let i=0;i<rects.length;i+=4){
      const [x,y,rw,rh]=rects.subarray(i,i+4);
      assert.ok(x+rw<=w&&y+rh<=h&&rw&&rh);
      for(let row=y;row<y+rh;row++)for(let p=row*w+x;p<row*w+x+rw;p++)assert.equal(mask[p]++,0);
    }
    for(let i=0;i<mask.length;i++)if(pixels[i*4+3])assert.equal(mask[i],1);
  }
  return pixels;
}

for(const name of kinds){
  const before=sample(name);
  assert.ok(before?.some(v=>v!==0),name);
  const after=sample(name,{frame:6307.25,base:97+5000,zone:3,wind:2});
  assert.ok(!after||!Buffer.from(before).equals(Buffer.from(after)),name);
  assert.ok(Buffer.from(before).equals(Buffer.from(sample(name))),'seek '+name);
}
for(const name of ['dust','snow_m','sakura']){
  const first=sample(name,{amount:14,width:1920});
  assert.equal(first.length,1920*1080*4);
  sample('lantern',{amount:40,frame:90,width:1920});
  assert.ok(Buffer.from(first).equals(Buffer.from(sample(name,{amount:14,width:1920}))),name+' clear');
}
assert.ok(stripFrames>=6);
for(const [key,w,h] of [[0,1,1],[1,0,1],[1,1,257],[1,65535,65535]]){
  assert.equal(wasm.rules_particles_texture(key,w,h),0);
}
const key=315;
const upload=wasm.rules_particles_texture(key,1,256);
assert.ok(upload);
new Uint8Array(wasm.memory.buffer,upload,1024).fill(255);
assert.ok(wasm.rules_particles_has_texture(key));
assert.ok(sample('rain_l',{amount:800,size:6,width:1920,key}));
assert.ok(wasm.rules_particles_width()<=128);
assert.ok(sample('lantern',{amount:800,size:6,width:1920}));
assert.ok(wasm.rules_particles_width()<=128);
assert.equal(sample('dust',{amount:0}),null);
assert.equal(sample('dust',{wind:Infinity}),null);
assert.equal(sample('smoke',{frame:NaN}),null);
assert.equal(wasm.rules_particles_render(kinds.length,10,1,0,0,0,0,0,1920),0);
assert.equal(wasm.rules_weather_render(0,0,0,0,1920),0);
const memory=wasm.memory.buffer.byteLength;
for(let i=0;i<100;i++)wasm.rules_particles_render(kinds.indexOf('snow_m'),100,1,1,i,97,0,0,1920);
const steady=wasm.memory.buffer.byteLength;
for(let i=0;i<160;i++)wasm.rules_particles_render(kinds.indexOf('snow_m'),100,1,1,i,97,0,0,1920);
assert.equal(wasm.memory.buffer.byteLength,steady,'steady-state growth');
console.log('PASS',kinds.length,'exact particle rewinds,',stripFrames,'sparse frames, bounded texture and size, stable memory',memory,steady);
