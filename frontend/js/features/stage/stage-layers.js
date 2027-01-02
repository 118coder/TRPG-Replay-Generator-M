/* Layer: feature (stage)
 * Responsibility: Video sync, chroma alpha morphology, video/image layer rendering, per-frame layout (`frameAt`), and matte compositing (`paintMattes`).
 * Depends on: injected ctx from stage.js controller.
 * Exposes: MW.Features.Stage.createStageLayers(ctx) -> { syncVideo, morphKeyAlpha, videoLayer, imageLayer, frameAt, paintMattes }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createStageLayers(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { H, getSound, StageDomain, W, clamp, keyedVideo, num, offline, cameraAt, liveCues, drawVideoSource, getImage, getVideo, keepFrame, loadVideoFrame, markFrameVideoUsed, markVideoUsed, portraitImg, trackVideo, videoFrameCfg, videoFramePos, videoFrameRec, videoURL, visibleBubbles } = ctx;

    function syncVideo(rec, cue, lt, playing) {
      markVideoUsed(rec);
      const el = rec.el;
      if (!rec.ready) return;
      const P = cue.params || {};
      const fps = (MW.S.tl && MW.S.tl.fps) || 30;
      const dur = el.duration || 0;
      const timing=StageDomain.mediaTiming(P,rec.timing ||= {});
      const {rate,from,loop,loopMode,volume,fadeIn,fadeOut}=timing;
      const end=Math.max(0,dur-.025);
      // 图像取帧中心，PCM 从该帧的样本边界衔接；只有画面需要停在最后一个可解码帧。
      const sourceTime=StageDomain.mediaOffset(from,(lt+.5)*rate/fps,dur,loopMode);
      const at=loop && sourceTime<dur ? sourceTime : Math.min(sourceTime,end);
      const playbackRate = clamp(rate * (MW.S.playing && !MW.Composer?.active ? MW.S.speed || 1 : 1), .125, 8);
      if (el.playbackRate !== playbackRate) el.playbackRate = playbackRate;
      const gain=StageDomain.mediaGain(volume,lt,cue.frames,fadeIn,fadeOut);
      const vol=MW.S.sound && sourceTime<dur ? MW.S.volume*gain : 0;
      if (vol > 0) { getSound().routeElement(el); el.muted = false; el.volume = clamp(vol, 0, 1); } else { el.muted = true; }
      const drift = Math.abs((el.currentTime || 0) - at);
      // 倒退循环的返程：浏览器视频不支持负速率，暂停并逐帧跳位，形成倒放效果
      const span=dur-from, back=loopMode==='pingpong' && span>0 && ((Math.max(0,(lt+.5)*rate/fps)%(span*2))>span);
      // 视频跳到某一帧要花点时间，跳完得重画一次（拖进度条时才不会停在上一帧）
      const seek = (time) => {
        if (!el.seeking) el.currentTime = time;
      };
      if(offline){
        rec.movieAudio=cue.id==='global.video'?{volume:0}:{url:el.src,src:rec.src,from,rate,loop:loopMode,volume,elapsed:lt*rate/fps};
        if(drift>.0005&&!el.seeking)seek(at);
        return;
      }
      if(rec.proof){if(drift>.0005)seek(at);return;}
      if (playing && at < end && back) {
        if (!el.paused) el.pause();
        if (drift > .001) seek(at);
      } else if (playing && at < end) {
        if (el.paused) { if (drift > .04) seek(at); el.play().catch(() => {}); }
        else if (drift > .2) seek(at);
      } else {
        if (!el.paused) el.pause();
        if (drift > .04) seek(at);
      }
    }
    /* ---------------- 超级键（Ultra Key v2）：色度抠像 + 溢色中和 + 边缘净化 ----------------
     * 参考成熟色键 / Premiere Pro Ultra Key 的处理管线，而不是只看 RGB 差值：
     * 1) HSV 色相/饱和度抠像：色相决定是否属于幕布色，饱和度防止把中性灰/白误抠；
     *    亮度不参与判断，所以幕布上的阴影和明暗不均不会漏抠。
     * 2) 容差控制可接受色相范围与最低饱和度；柔边控制边缘半透明过渡带宽。
     * 3) 溢色中和：沿键色色度方向做保亮度去溢色，绿边变自然而不是发黑。
     * 4) 边缘收缩（edge -100..100，正值收边去除绿边，负值扩边保留发丝）与边缘羽化（feather 0..100）。
     * 5) 6bit RGB 查找表（262144 项）缓存抠像结果，预览与离线出片共用同一路径，逐帧只查表不发虚。
     * 6) 自定义近灰键色（白/灰/黑背景）自动退回 RGB 距离模式；旧工程参数 key/keycolor/tolerance/softness/spill 完全兼容。
     * 只影响绘制结果，不改视频源文件。 */
    function morphKeyAlpha(src, w, h, shrink, strength) {
      const out = new Uint8Array(src.length);
      for (let y = 0; y < h; y++) {
        const y0 = y > 0 ? y - 1 : 0, y1 = y < h - 1 ? y + 1 : h - 1;
        for (let x = 0; x < w; x++) {
          const x0 = x > 0 ? x - 1 : 0, x1 = x < w - 1 ? x + 1 : w - 1;
          const i = y * w + x;
          const v = src[i];
          let target = v;
          for (let yy = y0; yy <= y1; yy++) {
            const row = yy * w;
            for (let xx = x0; xx <= x1; xx++) {
              const q = src[row + xx];
              if (shrink) { if (q < target) target = q; }
              else if (q > target) target = q;
            }
          }
          out[i] = Math.round(v + (target - v) * strength);
        }
      }
      return out;
    }
    function videoLayer(g, live, t, layer) {
      const playing = !!MW.S.playing;
      for (const cu of live) {
        if (cu.c.kind !== 'video' || !cu.c.params || !cu.c.params.src) continue;
        const P = cu.c.params;
        // 背景视频画在立绘后面；整屏播放和画中画画在立绘前面；自定义轨道上的视频按层级阶段画
        const customTrack = (MW.S.tl?.customTracks || []).some((t) => t.track === (cu.c.track || 0));
        const want = customTrack ? ('X' + (cu.c.track || 0)) : (P.mode === 'bg' || (P.mode === 'insert' && P.layer === 'back') ? 'back' : 'front');
        if (want !== layer) continue;
        // 出片帧缓存命中：直接画已解码的 JPEG 帧，不触碰 <video> 的 seek。
        const vfCfg = videoFrameCfg(P.src);
        if (vfCfg && vfCfg.count > 0) {
          const pos = videoFramePos(vfCfg, cu.c, cu.lt);
          const fr = pos.idx >= 0 && pos.idx < vfCfg.count ? loadVideoFrame(vfCfg, pos.idx) : null;
          if (fr && fr.ready) {
            const rec = videoFrameRec(P.src);
            rec.frameStamp = pos.idx + 0.5;
            markFrameVideoUsed(rec);
            const timing = pos.timing;
            const rate = (MW.S.tl && MW.S.tl.fps) || 30;
            rec.movieAudio = cu.c.id === 'global.video' ? { volume: 0 } : {
              url: MW.movieURL ? MW.movieURL(videoURL(P.src)) : videoURL(P.src),
              src: rec.src, from: timing.from, rate: timing.rate, loop: timing.loopMode,
              volume: timing.volume, elapsed: cu.lt * timing.rate / rate,
            };
            const img = fr.img, vw = img.naturalWidth || 16, vh = img.naturalHeight || 9;
            drawVideoSource(g, P, keyedVideo(rec, img, P), vw, vh);
            continue;
          }
        }
        const rec = getVideo(P.src, cu.c.line);
        syncVideo(rec, cu.c, cu.lt, playing);
        trackVideo(rec);
        const el = rec.el;
        if (rec.error) {
          g.save(); g.fillStyle = 'rgba(8,10,14,.72)'; g.fillRect(W / 2 - 260, H / 2 - 60, 520, 120);
          g.fillStyle = 'rgba(237,231,218,.75)'; g.font = '400 26px "PingFang SC",sans-serif'; g.textAlign = 'center';
          g.fillText('视频打不开：' + String(P.src).split('/').pop(), W / 2, H / 2 + 9); g.restore();
          continue;
        }
        if (!rec.ready) continue;
        // 正在跳位置时取不到新画面：先用存下来的上一帧，画面不会闪成空白
        const fresh = el.readyState >= 2;
        const img = fresh ? el : rec.frame;
        if (!img) continue;
        if (fresh && !playing) keepFrame(rec, el);
        const vw = fresh ? (el.videoWidth || 16) : (rec.frame.width || 16), vh = fresh ? (el.videoHeight || 9) : rec.frame.height;
        drawVideoSource(g, P, keyedVideo(rec, img, P), vw, vh);
      }
    }

    /** 自定义轨道上的图片：按 x/y/scale/alpha 画在对应层级阶段。 */
    function imageLayer(g, live, t, layerKey) {
      if (!String(layerKey || '').startsWith('X')) return;
      const trackN = Number(String(layerKey).slice(1));
      for (const cu of live) {
        const c = cu.c;
        if (c.kind !== 'image' || (c.track || 0) !== trackN) continue;
        const P = c.params || {};
        const rec = P.src ? getImage(P.src) : null;
        if (!rec || !rec.ready) continue;
        const img = rec.img, iw = img.naturalWidth || img.width, ih = img.naturalHeight || img.height;
        if (!iw || !ih) continue;
        const s = Math.max(0.01, num(P.scale, 1));
        const x = num(P.x, W / 2), y = num(P.y, H / 2);
        g.save();
        g.globalAlpha *= clamp(num(P.alpha, 100) / 100, 0, 1);
        g.drawImage(img, x - iw * s / 2, y - ih * s / 2, iw * s, ih * s);
        g.restore();
      }
    }


    function frameAt(seg,t,live=liveCues(seg,t),held=null){
      const scene=seg.scene,cam=cameraAt(scene,live,t),speakers=seg.dialogue?.speakers||[];
      const primary=speakers[0]?.name||scene.sprites?.find(s=>s.primary)?.name;
      const arranged=MW.FrameLayout.animate(scene,held,primary,live,t),mattes=MW.FrameLayout.mattes(scene);
      const rig=held?.view?held.view.rig:MW.Rig?.frame(seg,t,live,arranged);
      const t0=seg.stmtStart??seg.start,t1=seg.stmtEnd??seg.end;
      const age=clamp((t-t0)/Math.max(1,t1-t0),0,1),dir=scene.fxParams?.dir||'xy';
      const sceneAge=(scene.shake||0)*(1-age),camAmp=cam.shake||0;
      const bgOnlyShake=String(scene.fxParams?.target||'')==='background'&&sceneAge>0;
      const camSx=dir!=='y'?Math.sin(t*1.7)*camAmp:0,camSy=dir!=='x'?Math.cos(t*2.3)*camAmp*.7:0;
      const scSx=dir!=='y'?Math.sin(t*1.7)*sceneAge:0,scSy=dir!=='x'?Math.cos(t*2.3)*sceneAge*.7:0;
      const sx=camSx+(bgOnlyShake?0:scSx),sy=camSy+(bgOnlyShake?0:scSy);
      const bgShake=bgOnlyShake?{dx:scSx,dy:scSy}:null;
      const camera=new DOMMatrix().translateSelf(W/2+cam.panX+sx,H/2+cam.panY+sy)
        .rotateSelf(cam.rot||0).scaleSelf(cam.push).translateSelf(-W/2,-H/2);
      // 心跳是第二次合成时的全画面变换。界面气泡反向抵消，避免出屏。
      let beat=1;
      for(const {c,lt} of live)if(c.kind==='fx'&&c.params.preset==='heartbeat'){
        const period=Math.max(1,c.frames/Math.max(1,Math.round(num(c.params.count,3)))),ph=(lt%period)/period;
        beat=clamp(1+num(c.params.strength,.04)*Math.exp(-ph*6)*Math.sin(ph*Math.PI*3),.05,6);
      }
      const pulse=new DOMMatrix([beat,0,0,beat,W/2*(1-beat),H/2*(1-beat)]);
      const world=pulse.multiply(camera);
      if(rig)world.multiplySelf(new DOMMatrix([rig.z,0,0,rig.z,rig.tx,rig.ty]));
      for(const s of arranged){
        s.viewMatrix=world;s.screen=world.multiply(s.local);s.screenBox=MW.FrameLayout.project(s.box,s.screen);
        s.head=MW.FrameLayout.project({...s.box,h:s.box.h*.32},s.screen);
      }
      const overlays=[],plans=new Map(),engine=MW.SceneEngine;
      let covered=false,groups=arranged.length?[arranged]:[];
      for(const item of live)if(item.c.kind==='compose'&&engine){
        const doc=engine.cueDoc(item.c);if(!doc)continue;
        const plan=engine.framePlan(doc,engine.cueTime(doc,item.c,item.lt));
        // 换景盖住之前的画面，底层仍照常播放，但不再抢鼠标或挤走地点框。
        if(plan.covers){covered=true;overlays.length=0;groups=[];}
        if(doc.avoid!==false&&plan.visible.length)groups.push(plan.visible);
        overlays.push(...plan.visible);plans.set(item,plan);
      }
      if(groups.length>1)MW.FrameLayout.separateScreen(groups.flat());
      const exposed=covered?overlays:overlays.length?[...arranged,...overlays]:arranged;
      const replay=covered?[]:MW.FrameLayout.replay(scene,exposed);
      const bubbles=visibleBubbles(seg,exposed,covered,replay);
      return {seg,t,replay,primary,arranged,mattes,bubbles,rig,world,inverse:world.inverse(),camera,pulse,beat,plans,overlays,covered,exposed,bgShake};
    }

    // 常驻的全屏框饰不是角色。按 AmS 相对于人物的层序画一次，不随镜头、避让和跟拍缩放。
    function paintMattes(g,items,matrix,behind,prevScene=null,progress=1){
      if(!items.length)return;
      // behind 为 null 时按调用方给出的 zorder 顺序整组绘制；传 true/false 时保留旧的前后分层判断（供缩略图等）。
      if(behind!=null){
        const z=MW.EchoOrder?.list?.(MW.S.doc)||MW.S.doc?.config?.zorder||[],am=z.indexOf('Am1'),ams=z.indexOf('AmS');
        if(behind!==(ams>=0&&am>=0&&ams<am))return;
      }
      g.save();g.setTransform(matrix);
      for(const sp of items){
        const img=portraitImg(sp.portrait);if(!img)continue;
        const fade=prevScene&&progress<1&&!prevScene.sprites?.some(p=>p.persistent&&p.portrait===sp.portrait);
        g.globalAlpha=clamp(sp.alpha/100,0,1)*(fade?progress:1);
        g.drawImage(img,sp.x,sp.y,img.naturalWidth*(sp.scale||1),img.naturalHeight*(sp.scale||1));
      }
      g.restore();
    }


    return { syncVideo, morphKeyAlpha, videoLayer, imageLayer, frameAt, paintMattes };
  }

  MW.Features.Stage.createStageLayers = createStageLayers;
})();
