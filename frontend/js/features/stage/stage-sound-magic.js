/* Layer: feature (stage)
 * Responsibility: Sound-magic track preparation, decoded audio cache and Web Audio chunk scheduling/audition jobs.
 * Depends on: injected ctx { MW, assetURLFor, cleanName, originalTracks, ensure, getAc, getMaster, playingRate, cancelSpeak, unlock, mediaGainFor }.
 * Exposes: MW.Features.Stage.createSoundMagic(ctx) -> { tracks, trackURL, stopMagic, stopAudition, startMagic, auditionVoice }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createSoundMagic(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const assetURLFor = ctx.assetURLFor;
    const cleanName = ctx.cleanName;
    const originalTracks = ctx.originalTracks;
    const ensure = ctx.ensure;
    const getAc = ctx.getAc;
    const getMaster = ctx.getMaster;
    const playingRate = ctx.playingRate;
    const cancelSpeak = ctx.cancelSpeak;
    const unlock = ctx.unlock;
    const mediaGainFor = ctx.mediaGainFor;

    const magic=MW.SoundMagic, decoded=new Map();
    const tracks=seg=>{
      const list=magic.arrange(seg,originalTracks(seg));
      const edit=MW.S.doc?.overrides?.lines?.[seg.line]?.voiceClip;
      const voice=edit&&list.find(c=>c.voice);
      if(voice&&Number.isSafeInteger(edit.start)&&edit.start>=0&&edit.frames>0&&edit.start+edit.frames<=2160000){
        voice.clip=edit;
      }
      return list;
    };
    const jobs=new Set();
    let audition=null,decoder;
    function trackURL(c){
      if(!c.magic?.beat)return assetURLFor(c.name);
      if(magic.generated(c.magic))return '';
      // 节奏指令只引用工程内登记的音效。未绑定的名称不能当作文件路径。
      const s=MW.S.summary,map=s?.mediaAssets||{};
      return s?.mediaByType?.Audio?.includes(c.name)&&Object.hasOwn(map,c.name)&&map[c.name]?MW.assetURL(cleanName(map[c.name])):'';
    }
    async function readVoice(c){
      if(magic.generated(c.magic))return null;
      const url=trackURL(c);
      if(!url)throw Error('请先绑定声音素材 · '+c.name);
      if(decoded.has(url))return decoded.get(url);
      const request=(async()=>{
        const res=await fetch(url);if(!res.ok)throw Error('无法读取声音 · '+c.name);
        if(Number(res.headers.get('Content-Length'))>256*1024*1024){await res.body.cancel();throw Error('单条声音超过 256 MB，请先拆分');}
        decoder??=new OfflineAudioContext(2,1,magic.rate);
        return decoder.decodeAudioData(await res.arrayBuffer());
      })();
      decoded.set(url,request);
      try{
        const buf=await request;
        if(decoded.get(url)===request){
          decoded.set(url,buf);let size=0;
          for(const [key,b] of [...decoded].reverse()){
            if(!b.length)continue;
            size+=b.length*b.numberOfChannels*4;if(size>64*1024*1024)decoded.delete(key);
          }
        }
        return buf;
      }catch(e){if(decoded.get(url)===request)decoded.delete(url);throw e;}
    }
    function stopJob(job){
      if(!job)return;
      for(const t of job.timers||[])clearTimeout(t);jobs.delete(job);
      for(const node of job.nodes){node.onended=null;node.stop?.();node.disconnect();}
      job.nodes.clear();
    }
    function stopMagic(){for(const job of jobs)if(job!==audition&&!job.detached)stopJob(job);}
    // 独立配音以作品时钟排程。换句不打断；跳播/暂停/换工程/改倍速时才重建。
    let planFor=null, plan=[], cursor=0;
    function resetDetached(){
      for(const job of jobs)if(job.detached)stopJob(job);
      planFor=null;cursor=0;plan=[];
    }
    function syncDetached(frame,fps,reset){
      const tl=MW.S.tl;
      if(reset||planFor!==tl){
        resetDetached();planFor=tl;
        for(const [line,ov] of Object.entries(MW.S.doc?.overrides?.lines||{})){
          if(!ov.voiceClip)continue;
          const st=tl.stmts?.[Number(line)-1],seg=tl.segments?.[st?.slice];
          if(!seg||seg.line!==+line||!seg.frames)continue;
          const c=tracks(seg).find(t=>t.clip);
          if(c)plan.push(c);
        }
        plan.sort((a,b)=>a.clip.start-b.clip.start);
      }
      while(cursor<plan.length&&plan[cursor].clip.start<=frame){
        const c=plan[cursor++],{start,frames}=c.clip;
        if(frame<start+frames)startMagic(c,start,start+frames,fps);
      }
    }
    function stopAudition(){stopJob(audition);audition=null;}
    // 短窗口提前排程，正在等待解码的旧请求不允许穿过暂停、跳播或换工程。
    function queueAudio(job,c,buf,age,seconds,speed){
      const ac=getAc(), master=getMaster();
      const rate=magic.rate,end=Math.round(seconds*rate),at=ac.currentTime;
      const first=Math.max(0,Math.round(age*rate));let cursor=first;
      function pump(){
        if(!jobs.has(job))return;
        const now=ac.currentTime;
        while(cursor<end && at+(cursor-first)/rate/speed<now+.27){
          const count=Math.min(end-cursor,rate/2);
          const node=ac.createBufferSource();
          node.buffer=magic.render(ac,c.magic||{},buf,cursor,count);
          node.playbackRate.value=speed;
          const mediaGain=mediaGainFor(c);
          const gain=Math.abs(mediaGain-1)>1e-4?ac.createGain():null;
          if(gain){gain.gain.value=mediaGain;node.connect(gain).connect(master);job.nodes.add(gain);}
          else node.connect(master);
          job.nodes.add(node);
          node.onended=()=>{job.nodes.delete(node);if(gain){gain.disconnect();job.nodes.delete(gain);}if(!job.nodes.size&&cursor>=end)jobs.delete(job);};
          node.start(at+(cursor-first)/rate/speed);cursor+=count;
        }
        if(cursor<end){
          const timer=setTimeout(()=>{job.timers.delete(timer);pump();},70);
          (job.timers??=new Set()).add(timer);
        }
        else if(!job.nodes.size)jobs.delete(job);
      }
      pump();
    }
    async function startMagic(c,start,end,fps){
      if(!ensure())return;
      const job={nodes:new Set(),detached:!!c.clip};jobs.add(job);
      try{
        const buf=await readVoice(c);
        if(!jobs.has(job))return;
        const age=((MW.S.comparisonFrame??MW.S.time)-start)/fps;
        if((!MW.S.playing&&MW.S.comparisonFrame==null)||!MW.S.sound||age<0||(MW.S.comparisonFrame??MW.S.time)>=end)return stopJob(job);
        const sourceIn=(c.clip?.sourceIn||0)/fps;
        queueAudio(job,c,buf,age+sourceIn,(end-start)/fps+sourceIn,playingRate());
      }catch(e){if(jobs.has(job)){stopJob(job);MW.toast(e.message,'warn');}}
    }
    async function auditionVoice(c,seconds,opts={}){
      cancelSpeak();stopAudition();unlock();
      const ac=getAc();
      if(!ac||!MW.S.volume)throw Error('请先调高预览音量');
      const job=audition={nodes:new Set()};jobs.add(job);
      try{
        const clips=Array.isArray(c)?c:[c],buffers=await Promise.all(clips.map(readVoice));
        if(audition!==job)return;
        for(const [i,clip] of clips.entries()){
          const from=opts.clip?(clip.clip?.sourceIn||0)/MW.S.tl.fps:0;
          queueAudio(job,clip,buffers[i],from,from+(opts.clip?seconds:Math.min(seconds,12)),1);
        }
      }catch(e){if(audition===job){stopAudition();throw e;}}
    }
    MW.on('project',()=>{decoded.clear();stopAudition();});
    MW.on('asset-loaded',url=>decoded.delete(url));

    return { tracks, trackURL, stopMagic, stopAudition, startMagic, auditionVoice, syncDetached, resetDetached };
  }

  MW.Features.Stage.createSoundMagic = createSoundMagic;
})();
