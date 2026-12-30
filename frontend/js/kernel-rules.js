/* Browser adapter for the exact Rust rules used by the native service. */
(function(MW){
  'use strict';
  let wasm,pending,batchSamples=false,mismatch=null,loadedRevision='';const easingIndex=new Map();
  const formulas=new Map(),alphaModes=new Map(),cuts=new Map();
  const encoder=new TextEncoder(),decoder=new TextDecoder();
  const types=[],curves={},blends={};
  let fxCatalog=null;const fxSurface={};
  const fxIndex=new Map(),fxStages=['cast','flight','hit'];
  let lastGrid=null,gridRevision=-1;
  // The stage treats mesh vertices as read-only. Its borrowed WASM slice is
  // copied immediately so snapshots remain valid across seeks and memory growth.
  function battleFrame(args){
    if(!wasm?.rules_grid_data)return call('battle.frame',args);
    const frame=call('battle.paint',args),[revision,cols,rows]=frame.grid;
    if(revision!==gridRevision){
      const ptr=wasm.rules_grid_data()>>>0,xy=new Int32Array(wasm.memory.buffer,ptr,2*cols*rows);
      const grid=new Array(rows);let i=0;
      for(let y=0;y<rows;y++){
        const row=grid[y]=new Array(cols);
        for(let x=0;x<cols;x++)row[x]=[xy[i++],xy[i++]];
      }
      lastGrid=grid;gridRevision=revision;
    }
    frame.grid=lastGrid;
    return frame;
  }
  function battlePresets(){
    if(!wasm?.rules_fx_render)return [];
    if(!fxCatalog){
      fxCatalog=Object.freeze(call('battle.presets').map((card,index)=>{
        fxIndex.set(card.id,index);return Object.freeze(card);
      }));
    }
    return fxCatalog;
  }
  // Pixels belong to Rust and can move when WASM memory grows. Every caller
  // consumes the returned canvas before another draw on the same surface.
  function surface(target,ptr,width,height,regions){
    if(!target.canvas){
      target.canvas=document.createElement('canvas');
      target.ctx=target.canvas.getContext('2d',target.cpu?{willReadFrequently:true}:undefined);
    }
    if(target.canvas.width!==width||target.canvas.height!==height){
      target.canvas.width=width;target.canvas.height=height;target.image=null;
    }
    const bytes=wasm.memory.buffer;
    if(!target.image||target.image.data.buffer!==bytes||target.image.data.byteOffset!==ptr){
      target.image=new ImageData(new Uint8ClampedArray(bytes,ptr,4*width*height),width,height);
    }
    if(regions){
      for(let i=0;i<regions.length;i+=4){
        target.ctx.putImageData(target.image,0,0,regions[i],regions[i+1],regions[i+2],regions[i+3]);
      }
    }else target.ctx.putImageData(target.image,0,0);
    return target.canvas;
  }
  function battleFx(id,progress,front,size){
    if(!fxCatalog)battlePresets();
    const index=fxIndex.get(id);
    if(index===undefined||!Number.isFinite(progress))return null;
    const ptr=wasm.rules_fx_render(index,progress,front?1:0,size)>>>0;
    if(!ptr)return null;
    return {canvas:surface(fxSurface,ptr,size,size),stage:fxStages[wasm.rules_fx_stage()],t:wasm.rules_fx_phase()};
  }

  // A light curtain between two full-size layers must not resize the latter's
  // canvas twice per frame. The pool is bounded even with many active cues.
  const largeParticles={cpu:true},midParticles={cpu:true},softParticles={},softReadback={cpu:true},textures=new WeakMap();
  let particleIndex,textureKey=0;
  // Images are decoded by the browser once. Only a bounded RGBA thumbnail
  // crosses the bridge. All positioning, sampling and blending happen in Rust.
  function uploadTexture(img){
    if(!img)return 0;
    const src=img.currentSrc||img.src||'',width=img.naturalWidth||img.width,height=img.naturalHeight||img.height;
    if(!width||!height)return 0;
    let last=textures.get(img);
    if(!last||last.src!==src||last.width!==width||last.height!==height){
      textureKey=(textureKey+1)>>>0||1;
      last={src,width,height,key:textureKey};
      textures.set(img,last);
    }
    if(!last.key||wasm.rules_particles_has_texture(last.key))return last.key;
    const scale=Math.min(1,256/Math.max(width,height)),canvas=document.createElement('canvas');
    canvas.width=Math.max(1,Math.round(width*scale));canvas.height=Math.max(1,Math.round(height*scale));
    const ctx=canvas.getContext('2d',{willReadFrequently:true});
    let data;
    try{
      ctx.drawImage(img,0,0,canvas.width,canvas.height);
      data=ctx.getImageData(0,0,canvas.width,canvas.height).data;
    }catch(error){
      // A cross-origin image may be drawable but deny pixel access.
      last.key=0;console.warn('无法读取粒子贴图，已使用内置图案',error);return 0;
    }
    const ptr=wasm.rules_particles_texture(last.key,canvas.width,canvas.height)>>>0;
    if(!ptr)return 0;
    new Uint8Array(wasm.memory.buffer,ptr,data.length).set(data);
    return last.key;
  }
  // Rust computes non-overlapping dirty strips, independent of particle count.
  // Resampling, filters or a shifted pixel grid require the continuous image.
  function particleSurface(ptr,g,w,h){
    if(!ptr)return;
    const width=wasm.rules_particles_width(),height=width*9/16;
    let regions=null;
    if(width>960&&w*height===h*width&&g.globalCompositeOperation==='source-over'&&g.filter==='none'&&g.shadowColor==='rgba(0, 0, 0, 0)'){
      const m=g.getTransform();
      if(m.a*w===width&&m.d*h===height&&!m.b&&!m.c&&Number.isInteger(m.e)&&Number.isInteger(m.f)){
        const packed=wasm.rules_particles_regions?.();
        if(packed)regions=new Uint16Array(wasm.memory.buffer,Number(packed&0xffffffffn),Number(packed>>32n));
      }
    }
    // A GPU-only source would force a readback canvas to switch backends.
    const target=width>640?largeParticles:width>320?midParticles:g.getContextAttributes?.().willReadFrequently?softReadback:softParticles;
    const image=surface(target,ptr,width,height,regions);
    if(!regions){g.drawImage(image,0,0,w,h);return;}
    const scale=w/width;
    for(let i=0;i<regions.length;i+=4){
      const x=regions[i],y=regions[i+1],sw=regions[i+2],sh=regions[i+3];
      g.drawImage(image,x,y,sw,sh,x*scale,y*scale,sw*scale,sh*scale);
    }
  }
  function particleFrame(g,w,h,kind,amount,size,wind,time,base,area,img){
    if(kind==='stop'||!(amount>0)||!(size>0))return null;
    if(!particleIndex){
      particleIndex=new Map(call('particle.kinds').map((name,i)=>[name,i]));
      particleIndex.set('rain',particleIndex.get('rain_m'));
      particleIndex.set('snow',particleIndex.get('snow_m'));
    }
    const index=particleIndex.get(kind)??particleIndex.get('dust');
    const zone=area==='top'?1:area==='bottom'?2:area==='center'?3:0;
    const texture=uploadTexture(img);
    const ptr=wasm.rules_particles_render(index,Math.min(800,Math.round(amount)),size,wind,time,base,zone,texture,g.canvas.width)>>>0;
    particleSurface(ptr,g,w,h);
  }
  function weatherFrame(g,w,h,time,rain,snow,dust){
    particleSurface(wasm.rules_weather_render(time,rain||0,snow||0,dust||0,g.canvas.width)>>>0,g,w,h);
  }
  function call(op,args={}){
    if(!wasm)throw Error('Rust 规则内核尚未就绪，请重新打开程序');
    const bytes=encoder.encode(JSON.stringify({...args,op}));
    if(bytes.length>8000000)throw Error('规则请求过大');
    const ptr=wasm.rules_alloc(bytes.length);let out=0,len=0;
    try{
      new Uint8Array(wasm.memory.buffer,ptr,bytes.length).set(bytes);
      const packed=wasm.rules_call(ptr,bytes.length);out=Number(packed&0xffffffffn);len=Number(packed>>32n);
      const result=JSON.parse(decoder.decode(new Uint8Array(wasm.memory.buffer,out,len)));
      if(!result.ok)throw Error(result.error||'内核规则执行失败');
      return result.value;
    }finally{if(out)wasm.rules_free(out,len);wasm.rules_free(ptr,bytes.length);}
  }
  function init(bytes,options={}){
    if(wasm)return Promise.resolve();if(pending)return pending;
    pending=(async()=>{
      let result;
      const earlyRules = (!bytes && !options.revision && !options.headers) ? window.__mwEarlyRules : null;
      if (earlyRules) window.__mwEarlyRules = null;
      const nativePromise = (!bytes && !options.revision)
        ? (earlyRules ? earlyRules.then((r) => r && r.ok ? r : fetch('/api/rules',{method:'POST',headers:{'Content-Type':'application/json',...options.headers},body:JSON.stringify({op:'catalog'})}))
          : fetch('/api/rules',{method:'POST',headers:{'Content-Type':'application/json',...options.headers},body:JSON.stringify({op:'catalog'})}))
        : null;
      if(bytes){
        result=await WebAssembly.instantiate(bytes,{});
      }else{
        const earlyWasm = window.__mwEarlyWasm;
        if (earlyWasm) window.__mwEarlyWasm = null;
        const resp = (earlyWasm && await earlyWasm) || await fetch('assets/moworkshop-rules.wasm',{cache:'no-cache'});
        if(!resp.ok)throw Error('无法加载 Rust 规则内核');
        const ct=resp.headers.get('content-type')||'';
        if(typeof WebAssembly.instantiateStreaming==='function'&&ct.includes('application/wasm')){
          try{result=await WebAssembly.instantiateStreaming(resp.clone(),{});}
          catch(_){result=await WebAssembly.instantiate(await resp.arrayBuffer(),{});}
        }else{
          result=await WebAssembly.instantiate(await resp.arrayBuffer(),{});
        }
      }
      wasm=result.instance.exports;
      const catalog=call('catalog');if(catalog.abi!==1||!Array.isArray(catalog.easings)||!['rules_ease','rules_echo_ease','rules_echo_sample','rules_echo_alpha'].every(k=>typeof wasm[k]==='function')){wasm=null;throw Error('Rust 规则内核版本不匹配');}
      loadedRevision=String(catalog.revision||'');
      mismatch=null;
      if(options.revision&&options.revision!==catalog.revision){
        if(!options.allowMismatch)throw Error('离线出片规则包与本地服务不一致');
        mismatch={expected:String(options.revision),actual:loadedRevision,message:`离线出片规则包 (${loadedRevision}) 与本地服务 (${options.revision}) 不一致`};
      }
      if(nativePromise){
        const response=await nativePromise;
        const native=await response.json();
        if(!response.ok||native.value?.revision!==catalog.revision){
          const expected=String(native.value?.revision||'unknown');
          if(!options.allowMismatch)throw Error('本地服务与浏览器规则包不一致，请使用同一交付版本');
          mismatch={expected,actual:loadedRevision,message:`浏览器规则包 (${loadedRevision}) 与本地服务 (${expected}) 版本不一致，请运行 py -3 -B tools/build_rules.py 重建`};
        }
      }
      batchSamples=catalog.batchSamples===true;
      for(const [names,index] of [[catalog.easings,easingIndex],[catalog.echoFormulas,formulas],[catalog.alphaModes,alphaModes],[catalog.cuts,cuts]]){
        index.clear();names.forEach((name,i)=>index.set(name,i));
      }
      types.splice(0,types.length,...catalog.types);Object.assign(curves,catalog.curves);Object.assign(blends,catalog.blends);
    })().catch(e=>{pending=null;wasm=null;throw e;});return pending;
  }
  // Preserve layer identity so selections and editor references survive a transaction.
  function apply(doc,value){const old=new Map((doc.layers||[]).map(l=>[l.id,l]));value.layers=value.layers.map(l=>{const target=old.get(l.id);return target?Object.assign(target,l):l;});return Object.assign(doc,value);}
  // 新时间轴已有模式与切入方向；仅旧时间轴需要拆 method。
  function echoAlpha(tr,frame,total){
    if(!tr?.frames)return 1;
    const mode=tr.alphaMode||String(tr.method||'').toLowerCase().split('_').find(k=>alphaModes.has(k));
    return wasm.rules_echo_alpha(alphaModes.get(mode)??0,cuts.get(tr.cut)??0,formulas.get(tr.formula)??0,
      Math.max(1,total),Math.max(0,tr.frames),Math.max(0,frame));
  }
  function echoSample(name,begin,end,dur,frame){
    return wasm.rules_echo_sample(formulas.get(name)??0,begin,end,Math.max(0,dur),Math.max(0,frame));
  }
  function echoEase(name,p){return wasm.rules_echo_ease(formulas.get(name)??0,p);}
  MW.Rules=Object.freeze({init,call,apply,types,curves,blends,battlePresets,battleFx,battleFrame,particleFrame,weatherFrame,echoAlpha,echoSample,echoEase,ease:(name,p)=>{if(!wasm)throw Error("规则内核尚未就绪");return wasm.rules_ease(easingIndex.get(name)??3,p);},get batchSamples(){return batchSamples;},get ready(){return !!wasm;},get revision(){return loadedRevision;},get mismatch(){return mismatch;}});
})(window.MW);
