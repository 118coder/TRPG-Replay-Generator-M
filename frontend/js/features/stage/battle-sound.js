/* 技能只存工程音效名。Rust 负责逐次施放的帧区间；画布重绘、定位和缩略图不触发播放。 */
(function(MW){
  'use strict';
  const names=()=>MW.S.summary?.mediaByType?.Audio||[];
  function source(name){
    const table=MW.S.summary?.mediaAssets;
    if(!table||!Object.hasOwn(table,name)||!names().includes(name))return null;
    const key=String(table[name]||'').trim();
    if(!key||/^(?:https?:|data:|blob:|bgm:|[/\\]{2})/i.test(key))return null;
    const url=key.startsWith('tone:')?MW.Stage.videoURL(key):MW.Sound.assetURLFor(name);
    return url?{url,volume:MW.clamp(MW.mediaVolumeGain(name),0,1)}:null;
  }
  const at=(plan,t)=>plan.sounds?.find(sound=>t>=sound.start&&t<sound.end);
  // 独立排演、脚本和技能试播各自持有播放器，不停掉工程里的其他声音。
  function player(){
    let active=null,audio=null,lastFrame=null;
    function stop(){
      if(audio){audio.pause();audio.removeAttribute('src');audio.load();audio=null;}
      active=null;lastFrame=null;
    }
    function sync(plan,frame){
      const next=MW.S.sound?at(plan,frame)??null:null,previous=lastFrame;
      if(next===active){lastFrame=frame;return;}
      stop();lastFrame=frame;if(!next)return;
      active=next;
      const media=source(next.src);if(!media?.volume)return;
      MW.Sound.unlock();audio=new Audio(media.url);MW.Sound.routeElement(audio);
      audio.volume=media.volume;
      // 暂停再播或从中间起播，只续播未完的尾音；已结束的短音效不重响。
      const offset=previous!=null&&previous<next.start?0:(frame-next.start)/plan.fps;
      const el=audio;
      function resume(){
        if(el!==audio||offset>=el.duration)return;
        el.currentTime=offset;el.play().catch(()=>{});
      }
      if(!offset)el.play().catch(()=>{});
      else if(el.readyState)resume();
      else el.addEventListener('loadedmetadata',resume,{once:true});
    }
    return {sync,stop};
  }
  // 沿用演出台的媒体池、暂停回收与录制通道。短音效只在进入动作时启动，
  // 不用视频的逐帧纠偏：冷启动时反复 seek，可能连 0.2 秒的音效都跳过去。
  function syncScene(layer,t,fps,scope,missing){
    const plan=MW.BattleScene.compile(layer.extra.battleLog,fps);
    if(!plan.sounds?.length)return;
    const frame=MW.BattleScene.layerFrame(layer,plan,t);
    const sound=plan.sounds.find(s=>s.end>frame);
    if(!sound||sound.start-frame>fps)return; // 最多预读下一秒内的一个音效
    const media=source(sound.src);
    if(!media){missing.add('音效：'+sound.src);return;}
    if(!media.volume)return;
    const A=MW.Stage.compositeTools;
    const rec=A.getVideo(new URL(media.url,location.href).href,`战斗${scope}-${layer.id}-${sound.id}`);
    if(rec.error){missing.add('音效：'+sound.src);return;}
    if(rec.proof)return;
    if(frame<sound.start){rec.castTime=null;return;}
    A.markVideoUsed(rec);
    const el=rec.el,at=(frame-sound.start)/fps,previous=rec.castTime;
    rec.castTime=at;
    const speed=MW.clamp(MW.S.playing&&!MW.Composer?.active?MW.S.speed||1:1,.125,8);
    if(el.playbackRate!==speed)el.playbackRate=speed;
    el.volume=MW.clamp(MW.S.volume*media.volume,0,1);
    const jump=previous!=null&&(at<previous-.01||at-previous>.35*speed);
    if(previous!=null&&!jump&&(!el.paused||el.ended))return;
    // 正常跨过起点保留起音；从动作中间继续才按时间定位，播完的短音不重放。
    const offset=previous==null&&at<.2?0:at;
    if(offset>=el.duration){if(!el.paused)el.pause();return;}
    if(Math.abs(el.currentTime-offset)>.01)el.currentTime=offset;
    if(el.paused){MW.Sound.routeElement(el);el.muted=false;el.play().catch(()=>{});}
  }
  // 离线混音不能依赖逐帧绘制：纯音频导出不会绘制任何画面。按时间映射找每次
  // 施放的实际边界，保留整段时钟，截取选段时由原有混音器计算源文件偏移。
  function* clips(c){
    if(c.muted||c.kind!=='compose'||!c.params?.data?.includes('battleLog'))return;
    const E=MW.SceneEngine,doc=E.cueDoc(c);if(!doc)return;
    const cuts=[...new Set(doc.layers.flatMap(l=>[l.a,l.b]))].sort((a,b)=>a-b);
    const time=t=>E.cueTime(doc,c,t);
    function first(test){
      let lo=0,hi=c.frames;
      while(lo<hi){const mid=Math.floor((lo+hi)/2);if(test(time(mid)))hi=mid;else lo=mid+1;}
      return lo;
    }
    for(const layer of doc.layers){
      const log=layer.extra?.battleLog;if(!log||layer.hidden||!MW.Containers.enabled(layer,doc))continue;
      const plan=MW.BattleScene.compile(log,doc.fps);if(!plan.sounds?.length)continue;
      const frame=t=>MW.BattleScene.layerFrame(layer,plan,t);
      const spans=[];
      for(let i=1;i<cuts.length;i++){
        const a=cuts[i-1],b=cuts[i];if(a<layer.a||a>=layer.b||!E.activeLayers(doc,a).includes(layer))continue;
        if(spans.at(-1)?.b===a)spans.at(-1).b=b;else spans.push({a,b});
      }
      for(const sound of plan.sounds){
        const start=first(t=>t>=layer.a&&frame(t)>=sound.start),end=first(t=>t>=layer.b||frame(t)>=sound.end);
        const media=source(sound.src);if(media?.volume===0)continue;
        for(const {a,b} of spans){
          const left=Math.max(start,first(t=>t>=a)),right=Math.min(end,first(t=>t>=b));
          if(right>left)yield {src:sound.src,url:media?.url,volume:media?.volume??1,start:c.start+left,end:c.start+right,from:(left-start)/MW.S.tl.fps};
        }
      }
    }
  }
  MW.BattleSound={names,source,player,syncScene,clips};
})(window.MW);
