/* Layer: feature (dialogs)
 * Responsibility: Offline video export panel mount and render queue orchestration (`mountMovie`).
 * Depends on: injected ctx from dialogs.js controller.
 * Exposes: MW.Features.Dialogs.createMovieExport(ctx) -> { mountMovie }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Dialogs = MW.Features.Dialogs || {};

  function createMovieExport(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { esc, state, ansi, copyText, exportDone, logTask } = ctx;

    function mountMovie(box,range){
      const $=s=>box.querySelector(s),panel=$('#moviePanel'),prefs=MW.Preferences.current;
      const total=MW.S.tl?.totalFrames||0,fps=MW.S.tl?.fps||30,head=Math.max(0,Math.min(total-1,Math.floor(MW.S.time||0)));
      panel.innerHTML=`<div class="movie-line"><strong>出片设置</strong>
        <select class="select" id="movieFormat" aria-label="出片方式"><option value="mp4">MP4 · H.264 成片</option><option value="matte">MP4 · 原视频 + 黑白蒙版（按图层合成）</option><option value="audio">音频 · 独立混音轨 (MP3/WAV)</option><option value="png">PNG · 单帧</option><option value="quickMP4">MP4 · 快速录制 10 秒</option><option value="quickWebm">WebM · 快速录制 10 秒</option></select>
        <output id="movieLength"></output></div>
        <fieldset id="movieControls">
          <div class="movie-line" id="movieEpisodesRow">
            <strong>导出剧本（可多选）</strong>
            <span class="tiny" id="movieEpSummary"></span>
            <button type="button" class="btn tiny ghost" id="movieEpAll">全选</button>
            <button type="button" class="btn tiny ghost" id="movieEpNone">清空</button>
          </div>
          <div class="movie-layer-box" id="movieEpisodesBox">
            <div class="movie-slot-list" id="movieEpList"></div>
            <span class="movie-layer-note" id="movieEpNote">每个勾选的剧本单独建一个子文件夹；文件夹和导出文件名为「项目名-剧本名-时间」。</span>
          </div>
          <div class="movie-line" id="movieAudioFmtRow" hidden>
            <label id="movieAudioFmtWrap">音频格式<select class="select" id="movieAudioFmt"><option value="mp3">MP3 (256kbps)</option><option value="wav">WAV (PCM 16-bit)</option></select></label>
          </div>
          <output id="movieTimes"></output>
          <output id="movieEstimate" class="movie-estimate"></output>
          <div class="movie-outrow movie-line" id="movieOutRow">
            <label for="movieOutDir">导出路径</label>
            <input class="input mono" id="movieOutDir" type="text" spellcheck="false" autocomplete="off" placeholder="默认：工程项目本目录">
            <button class="btn small" type="button" id="movieOutBrowse">浏览…</button>
            <button class="btn small ghost" type="button" id="movieOutReset">恢复默认</button>
          </div>
          <div class="movie-outnote" id="movieOutNote"></div>
          <div class="movie-line" id="movieRendererRow">
            <label>导出档位<select class="select" id="movieRenderer" aria-label="导出档位"><option value="echo">极速 H.264（推荐 · 自动 GPU）</option><option value="voukoder">高级编码（H.265 / 无损管道）</option></select></label>
            <label data-film data-video class="movie-crf-inline">质量（越低越清晰）<input class="input" type="number" id="movieCrf" min="0" max="51" value="${prefs.movieCrf}" aria-label="质量（越低越清晰）"></label>
            <label data-vk hidden>编码<select class="select" id="movieVkCodec"><option value="h264">H.264（高速直封装）</option><option value="hevc">H.265 / HEVC（省体积）</option></select></label>
            <label data-vk hidden>预设<select class="select" id="movieVkPreset"></select></label>
          </div>
          <div class="movie-line" id="movieGpuRow">
            <label><input type="checkbox" id="movieHw" ${prefs.hwaccels?'checked':''}> GPU 高速渲染（自动匹配新老显卡硬件加速）</label>
            <label data-mp4only><input type="checkbox" id="movieAlphaExp" ${prefs.alphaexp?'checked':''}> 同时导出 Alpha 蒙版 (.alpha.mp4)</label>
            <label data-film data-video><input type="checkbox" id="movieSrt" ${prefs.movieSrt?'checked':''}> 同时导出字幕 SRT</label>
          </div>
          <div class="movie-outnote" id="movieGpuStatus" hidden></div>
          <div data-transparent class="movie-layer-box" hidden>
            <b>蒙版 / 透明导出图层（MP4 黑白蒙版）</b>
            <label><input type="checkbox" data-movie-layer="bg"> 背景</label>
            <label><input type="checkbox" data-movie-layer="am" checked> 动态立绘 (Am1–Am10)</label>
            <label><input type="checkbox" data-movie-layer="ams" checked> 常驻立绘 (AmS1–AmS8)</label>
            <label><input type="checkbox" data-movie-layer="bb" checked> 对话气泡 (Bb)</label>
            <label><input type="checkbox" data-movie-layer="bbs" checked> 常驻气泡 (BbS1–BbS8)</label>
            <label><input type="checkbox" data-movie-layer="subtitle" checked> 字幕</label>
            <label><input type="checkbox" data-movie-layer="fx" checked> 演出/特效</label>
            <details class="movie-slot-details" id="movieSlotDetails" hidden>
              <summary>逐槽位选择（可选）</summary>
              <div class="movie-slot-list" id="movieSlotList"></div>
            </details>
            <span class="movie-layer-note">导出两个视频：原视频（完整画面）＋ 黑白蒙版（选中图层白色剪影、其余黑色；H.264 小体积）。勾选 GPU 高速渲染后，原视频与黑白蒙版都会优先走显卡硬件编码。背景默认不勾选，避免整块蒙版遮住画面。</span>
          </div>
        </fieldset>`;
      const epList=$('#movieEpList');
      const curEp=String((MW.currentEpisode&&MW.currentEpisode())||'');
      const allEps=[...new Set((MW.S.episodes||[]).map(x=>String(x||'').trim()).filter(Boolean))];
      const epChoices=allEps.length?allEps:[curEp||'当前剧本'];
      const defaultEp=allEps.length?(allEps.includes(curEp)?curEp:allEps[0]):epChoices[0];
      function selectedEpisodes(){
        if(!epList)return [curEp||'当前剧本'];
        return [...epList.querySelectorAll('[data-movie-episode]')].filter(x=>x.checked).map(x=>x.dataset.movieEpisode);
      }
      let movieReady=false;
      if(epList){
        epList.innerHTML=epChoices.map(ep=>{
          const on=ep===defaultEp;
          const isCur=ep===curEp||(allEps.length<=1&&!curEp);
          return `<label class="movie-slot-item"><input type="checkbox" data-movie-episode="${esc(ep)}" value="${esc(ep)}" ${on?'checked':''}> ${esc(ep)}${isCur?' <span class="tiny">(当前)</span>':''}</label>`;
        }).join('');
        const refreshEpSummary=()=>{
          const all=[...epList.querySelectorAll('[data-movie-episode]')];
          const sel=all.filter(x=>x.checked).length;
          const sum=$('#movieEpSummary');if(sum)sum.textContent=`已选 ${sel} / ${all.length} 个剧本`;
          const allBtn=$('#movieEpAll'),noneBtn=$('#movieEpNone');
          if(allBtn)allBtn.disabled=sel===all.length;
          if(noneBtn)noneBtn.disabled=sel===0;
          if(movieReady)update();
        };
        epList.addEventListener('change',refreshEpSummary);
        $('#movieEpAll').onclick=()=>{epList.querySelectorAll('[data-movie-episode]').forEach(x=>x.checked=true);refreshEpSummary();};
        $('#movieEpNone').onclick=()=>{epList.querySelectorAll('[data-movie-episode]').forEach(x=>x.checked=false);refreshEpSummary();};
        refreshEpSummary();
      }
      const exportStamp=()=>{
        const d=new Date(),p=n=>String(n).padStart(2,'0');
        return `${d.getFullYear()}${p(d.getMonth()+1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`;
      };
      const select=$('#movieFormat'),crf=$('#movieCrf');
      const rendererSel=$('#movieRenderer'),vkCodecSel=$('#movieVkCodec'),vkPresetSel=$('#movieVkPreset');
      const gpuStatus=$('#movieGpuStatus');
      let gpuInfo=null,gpuProbeStarted=false;
      function refreshGpuStatus(){
        if(!gpuStatus)return;
        const m=mode(),still=m==='png',au=m==='audio',on=!!$('#movieHw')?.checked;
        if(still||au||!on){gpuStatus.hidden=true;return;}
        gpuStatus.hidden=false;
        if(!gpuInfo){
          gpuStatus.textContent='正在检测本机 GPU 硬件编码器（NVENC → QSV → AMF → MediaFoundation）…';
          if(!gpuProbeStarted){
            gpuProbeStarted=true;
            MW.api.ffmpeg?.(true).then(r=>{
              if(!gpuStatus.isConnected)return;
              gpuInfo=r?.gpu||{};
              refreshGpuStatus();
            }).catch(()=>{
              if(!gpuStatus.isConnected)return;
              gpuInfo={error:true};
              refreshGpuStatus();
            });
          }
          return;
        }
        if(gpuInfo.error){gpuStatus.textContent='无法预检硬件编码器，导出时将自动探测并回退软编码。';return;}
        const h264=gpuInfo.h264||'',hevc=gpuInfo.hevc||'';
        const dual=gpuInfo.dualH264?'双路蒙版 GPU':'单路 GPU（受限回退多线程 x264）';
        const leg=gpuInfo.h264Legacy?'（兼容模式）':'';
        const vkMode=rendererSel?.value==='voukoder';
        const vkC=vkCodecSel?.value||'h264';
        const vkP=vkPresetSel?.value||'general';
        const pipeNote=vkMode&&vkC==='h264'&&vkP==='high'
          ?'当前为无损 PNG 管道（慢）'
          :vkMode&&vkC==='hevc'
            ?'已用高质 JPEG q=0.96 喂 GPU，跳过慢速 PNG'
            :'已启用 WebCodecs H.264 直封装（跳过慢速 PNG）';
        if(h264||hevc){
          const parts=[];
          if(h264)parts.push(`H.264→${h264}${leg}`);
          if(hevc)parts.push(`HEVC→${hevc}`);
          gpuStatus.textContent=`✓ 已就绪：${parts.join(' · ')}（${dual}）· ${pipeNote}${!hevc?' · HEVC 将回退 CPU libx265（较慢）':''}`;
        }else{
          const note=gpuInfo.h264Note||gpuInfo.hevcNote||'未检测到可用硬件编码器';
          gpuStatus.textContent=`未检测到专用 GPU 编码器，将使用多线程 CPU / WebCodecs 高速编码（HEVC 软编较慢）：${note}`;
        }
      }
      const VK_PRESETS={
        h264:[['general','通用 · 高速（推荐）'],['fast','快速 · 高速'],['high','高压缩 · 无损 PNG（慢）']],
        hevc:[['general8','通用 8bit（推荐 · GPU）'],['general10','通用 10bit（体积更小）'],['anime10','动漫 10bit'],['high8','电影级高压缩 8bit（慢）'],['high10','电影级高压缩 10bit（慢）'],['fast','快速']],
      };
      function syncVkPresets(force){
        const codec=vkCodecSel?.value||'h264';
        if(!vkPresetSel||(!force&&vkPresetSel.dataset.codec===codec))return;
        const prev=vkPresetSel.value,list=VK_PRESETS[codec]||VK_PRESETS.h264;
        vkPresetSel.innerHTML=list.map(([v,l])=>`<option value="${v}">${l}</option>`).join('');
        vkPresetSel.dataset.codec=codec;
        if(list.some(([v])=>v===prev))vkPresetSel.value=prev;
      }
      if(vkCodecSel)vkCodecSel.addEventListener('change',()=>{syncVkPresets(true);update();});
      if(vkPresetSel)vkPresetSel.addEventListener('change',update);
      if(rendererSel)rendererSel.addEventListener('change',update);
      const outDirInput=$('#movieOutDir');
      const projectDir=()=>{
        const src=String(MW.S.source?.path||'').trim();
        if(src){const i=Math.max(src.lastIndexOf('\\'),src.lastIndexOf('/'));if(i>0)return src.slice(0,i);}
        const bundle=String(MW.S.localBundle?.path||'').trim();
        if(bundle){
          const clean=bundle.replace(/[\\/]+$/,'');
          // .emprojects / 旧 project.json 是单文件工程，导出默认目录取其所在文件夹。
          if(/\.(?:emprojects|rgpj|json)$/i.test(clean)){const i=Math.max(clean.lastIndexOf('\\'),clean.lastIndexOf('/'));if(i>0)return clean.slice(0,i);}
          return clean;
        }
        return String(MW.S.server?.projectsDir||'').replace(/[\\/]+$/,'');
      };
      const refreshOutNote=()=>{
        const def=projectDir();
        const note=$('#movieOutNote');
        if(outDirInput)outDirInput.placeholder=def?`默认：${def}`:'默认：工程项目本目录';
        if(note)note.textContent=outDirInput&&outDirInput.value.trim()
          ? `导出到：${outDirInput.value.trim()}（每个剧本各自新建「项目名-剧本名-时间」子文件夹）`
          : (def?`留空则导出到工程项目本目录：${def}（每个剧本各自新建「项目名-剧本名-时间」子文件夹）`:'留空则导出到工程项目本目录（每个剧本各自新建「项目名-剧本名-时间」子文件夹）');
      };
      const pickOutDir=async()=>{
        const initialDir=String(outDirInput.value.trim()||projectDir()||'').trim();
        try{
          // 导出面板本身是模态弹窗，不能再叠内置资源管理器（会替换掉当前弹窗），这里走系统文件夹选择框。
          const picked=await MW.native.pickDirectory({title:'选择导出文件夹',initialDir});
          const dir=Array.isArray(picked)?picked[0]:(typeof picked==='string'?picked:'');
          if(dir){outDirInput.value=dir;refreshOutNote();}
        }catch(e){MW.toast((e&&e.message)||'无法选择导出文件夹','warn');}
      };
      if(outDirInput){
        outDirInput.addEventListener('input',refreshOutNote);
        $('#movieOutBrowse').onclick=pickOutDir;
        $('#movieOutReset').onclick=()=>{outDirInput.value='';refreshOutNote();outDirInput.focus();};
        refreshOutNote();
      }
      function buildSlotLayers(){
        const list=$('#movieSlotList'),details=$('#movieSlotDetails');
        if(!list||!details)return;
        const used=new Set();
        for(const seg of (MW.S.tl?.segments||[])){
          for(const sp of (seg.scene?.sprites||[])){
            if((sp.alpha??100)<=0)continue;
            let k=MW.EchoOrder?.spriteLayer?.(sp)||String(sp.layer||'').trim();
            if(k==='AmS')k='AmS1';
            if(/^Am(?:[1-9]|10|S[1-8])$/.test(k))used.add(k);
          }
          for(const b of (seg.scene?.bubbles||[])){
            let k=MW.EchoOrder?.bubbleLayer?.(b)||String(b.layer||'').trim();
            if(k==='BbS')k='BbS1';
            if(/^BbS[1-8]$/.test(k))used.add(k);
          }
        }
        if(!used.size){details.hidden=true;return;}
        const order=MW.EchoOrder?.effective?.(MW.S.doc)||[];
        const rank=k=>{const i=order.indexOf(k);return i<0?999:i;};
        const slots=[...used].sort((a,b)=>rank(a)-rank(b)||a.localeCompare(b));
        list.innerHTML=slots.map(k=>{
          const g=k.startsWith('AmS')?'ams':k.startsWith('BbS')?'bbs':'am';
          return `<label class="movie-slot-item"><input type="checkbox" data-movie-layer="${esc(k.toLowerCase())}" data-movie-slot="${g}" checked> ${esc(k)}</label>`;
        }).join('');
        details.hidden=false;
      }
      buildSlotLayers();
      let id='',stopping=false;
      const mode=()=>select.value.startsWith('quick')?'quick':select.value;
      movieReady=true;
      function update(){
        const m=mode(),still=m==='png',quick=m==='quick',au=m==='audio',mp4=m==='mp4',matte=m==='matte';
        const multiEp=!still&&!quick&&selectedEpisodes().length>1;
        $('#movieControls').hidden=quick;
        panel.querySelectorAll('[data-film]').forEach(el=>el.hidden=still);
        panel.querySelectorAll('[data-video]').forEach(el=>el.hidden=au);
        panel.querySelectorAll('[data-mp4only]').forEach(el=>el.hidden=!mp4);
        $('#movieAudioFmtRow').hidden=!au;
        $('#movieAudioFmtWrap').hidden=!au;
        const transparent=matte||(m==='mp4'&&$('#movieAlphaExp')?.checked);
        panel.querySelectorAll('[data-transparent]').forEach(el=>el.hidden=!transparent);
        const gpuRow=$('#movieGpuRow');
        if(gpuRow)gpuRow.hidden=still||au;
        const rendererRow=$('#movieRendererRow');
        if(rendererRow){
          rendererRow.hidden=still||au;
          const vk=!still&&!au&&rendererSel&&rendererSel.value==='voukoder';
          panel.querySelectorAll('[data-vk]').forEach(el=>el.hidden=!vk);
          if(vk)syncVkPresets();
        }
        refreshGpuStatus();
        panel.querySelectorAll('[data-movie-slot]').forEach(el=>{
          const parent=panel.querySelector(`[data-movie-layer="${el.dataset.movieSlot}"]`);
          el.disabled=!!(parent&&!parent.checked);
        });
        const projW=MW.S.doc?.config?.width||MW.S.tl?.width||'';
        const projH=MW.S.doc?.config?.height||MW.S.tl?.height||'';
        const sizeNote=projW&&projH?` · ${projW}×${projH}`:'';
        $('#movieTimes').textContent=multiEp
          ? `默认导出全部勾选剧本的完整成片${sizeNote} · 自动混入配音/音效/音乐`
          : still
            ? `当前播放头画面　${MW.fmtTime(head,fps)}${sizeNote}`
            : au
              ? `完整音频轨　${MW.fmtTime(0,fps)}  →  ${MW.fmtTime(total,fps)}`
              : `完整成片　${MW.fmtTime(0,fps)}  →  ${MW.fmtTime(total,fps)}${sizeNote} · 自动混入配音/音效/音乐`;
        if(range&&!still&&!quick&&!multiEp)$('#movieTimes').textContent=`仅导出范围 · 第 ${range.start}–${range.end-1} 帧 · ${range.end-range.start} 帧`;
        const estEl=$('#movieEstimate');
        if(estEl){
          const fmtSize = (bytes) => MW.Shared.fmtSize(bytes) || '—';
          const count=range&&!multiEp&&!quick?range.end-range.start:total;
          const durSec=Math.max(0,count/Math.max(1,fps));
          const durStr=MW.fmtTime(count,fps);
          const epCount=selectedEpisodes().length;
          if(still){
            estEl.textContent=`预计输出：单帧 PNG${sizeNote} · 约 0.8–3.5 MB（随画面细节浮动）`;
          }else if(total<=0){
            estEl.textContent='预计时长：00:00.00 · 预计大小：—';
          }else if(au){
            const fmt=$('#movieAudioFmt')?.value||'mp3';
            const bytes=fmt==='wav'?durSec*48000*4:durSec*256000/8;
            estEl.textContent=multiEp
              ? `当前集预计时长：${durStr} · 单集约 ${fmtSize(bytes)}（已选 ${epCount} 个剧本，总大小按各集时长叠加）`
              : `预计时长：${durStr} · 预计大小：约 ${fmtSize(bytes)}（${fmt==='wav'?'WAV 无损 48kHz':'MP3 256kbps'}）`;
          }else{
            const refSec=quick?Math.min(10,durSec):durSec;
            const refDur=quick?MW.fmtTime(Math.round(refSec*fps),fps):durStr;
            const w=Number(projW)||1920,h=Number(projH)||1080;
            const pxScale=Math.max(0.25,(w*h)/(1920*1080));
            const fpsScale=Math.pow(Math.max(15,fps)/30,0.7);
            const crfVal=Number.isFinite(crf?.valueAsNumber)?crf.valueAsNumber:24;
            const crfScale=Math.min(8,Math.max(0.18,Math.pow(2,(23-crfVal)/6)));
            const vkMode=!quick&&rendererSel?.value==='voukoder';
            const vkC=vkCodecSel?.value||'h264',vkP=vkPresetSel?.value||'general';
            let codecMul=1;
            if(m==='quickWebm')codecMul=0.85;
            else if(vkMode&&vkC==='hevc')codecMul=(vkP==='high8'||vkP==='high10')?0.52:0.62;
            else if(vkMode&&vkC==='h264'&&vkP==='high')codecMul=0.85;
            const extraMatte=(matte||(mp4&&$('#movieAlphaExp')?.checked));
            // 基于常见跑团/视觉小说视频码率区间（1080p30 CRF23 约 1.0–2.6 Mbps，静帧多则偏低、动效多则偏高）
            const audioMbps=0.192;
            const baseLowMbps=1.0*pxScale*fpsScale*crfScale;
            const baseHighMbps=2.6*pxScale*fpsScale*crfScale;
            const lowMbps=baseLowMbps*codecMul+(extraMatte?baseLowMbps*0.25:0)+audioMbps;
            const highMbps=baseHighMbps*codecMul+(extraMatte?baseHighMbps*0.50:0)+audioMbps;
            const lowBytes=refSec*lowMbps*125000,highBytes=refSec*highMbps*125000;
            const extraNote=extraMatte?'（含蒙版视频）':'';
            estEl.textContent=multiEp
              ? `当前集预计时长：${refDur} · 单集参考大小：约 ${fmtSize(lowBytes)}–${fmtSize(highBytes)}${extraNote}（已选 ${epCount} 个剧本，总大小按各集时长叠加）`
              : `预计时长：${refDur} · 预计大小：约 ${fmtSize(lowBytes)}–${fmtSize(highBytes)}${extraNote}（随画面动静浮动，仅供参考）`;
          }
        }
        $('#movieLength').textContent=quick?'从片头实时录制':still?'单张图片':multiEp?`批量导出 ${selectedEpisodes().length} 个剧本`:au?'仅混录音频轨':matte?'原视频 + MP4 黑白蒙版 · 按图层合成':total>0?`${total} 帧 · ${(total/fps).toFixed(2)} 秒 · ${fps} fps`:'当前工程为空';
        if(range&&!quick&&!still&&!multiEp)$('#movieLength').textContent=`选段 · ${range.end-range.start} 帧`;
      }
      panel.oninput=update;
      const alphaExpEl=$('#movieAlphaExp'); if(alphaExpEl) alphaExpEl.addEventListener('change',update);
      select.onchange=()=>update();
      function stop(){stopping=true;$('#expCancel').disabled=true;$('#expStep').textContent='正在停止…';}
      async function run(set,log,cancel){
        const controls=[...box.querySelectorAll('.export-card,[data-take],#moviePanel input,#moviePanel button,#moviePanel select')];
        try{
          const m=mode(),png=m==='png',au=m==='audio';
          const episodes=selectedEpisodes();
          if(!episodes.length)throw Error('请至少勾选一个要导出的剧本');
          const multiEp=!png&&episodes.length>1;
          if(!png&&!au&&(!crf.value||!crf.checkValidity())){crf.focus();throw Error('请检查'+crf.parentNode.textContent+'的范围和整数格式');}
          const opts={format:m,start:png?head:0};
          const outDirRaw=String(outDirInput?.value||'').trim();
          if(outDirRaw){
            if(!/^(?:[A-Za-z]:[\\/]|\\\\|\/)/.test(outDirRaw)){outDirInput.focus();throw Error('导出路径要填完整绝对路径，例如 D:\\导出；留空则导出到项目目录');}
            opts.outDir=outDirRaw;
          }
          if(au)Object.assign(opts,{...(multiEp?{}:{end:total}),audio:true,audioFormat:$('#movieAudioFmt').value});
          else if(!png)Object.assign(opts,{
            ...(multiEp?{}:{end:total}),crf:crf.valueAsNumber,audio:true,srt:!!$('#movieSrt')?.checked,
            hwaccels:$('#movieHw').checked,alphaexp:m==='mp4'&&$('#movieAlphaExp').checked,
          });
          if(!png&&!au){
            if(rendererSel&&rendererSel.value==='voukoder'){
              opts.renderer='voukoder';
              opts.vkCodec=vkCodecSel?.value||'h264';
              opts.vkPreset=vkPresetSel?.value||'';
            }
            const transparent=m==='matte'||(m==='mp4'&&$('#movieAlphaExp').checked);
            if(transparent){
              opts.layers={};
              panel.querySelectorAll('[data-movie-layer]').forEach(el=>{opts.layers[el.dataset.movieLayer]=el.checked;});
            }
          }
          if(range&&!png){
            if(multiEp||episodes[0]!==defaultEp)throw Error('预览范围仅用于当前剧本，请只勾选当前集');
            if(!Number.isSafeInteger(range.start)||!Number.isSafeInteger(range.end)||range.start<0||range.start>=range.end||range.end>total||range.timeline!==MW.S.tl)throw Error('预览范围已变，请重新从范围菜单导出');
            opts.start=range.start;opts.end=range.end;
          }
          state.exportingMovie=true;stopping=false;controls.forEach(el=>el.disabled=true);
          set(0,'正在准备…');cancel.scrollIntoView({block:'nearest'});
          const projectName=String(MW.S.doc?.meta?.name||'未命名工程').trim()||'未命名工程';
          const epCount=episodes.length;
          try{MW.Log?.info?.('export',`开始导出视频（${epCount} 个剧本）`,{format:m,project:projectName,outDir:String(opts.outDir||''),srt:!!opts.srt,matte:m==='matte',alphaexp:!!opts.alphaexp,layers:opts.layers||null});}catch(e){}
          const resultPaths=[],failures=[];
          let succeeded=0,sawWarnings=0,lastJob=null,cancelled=false;
          const loadDoc=async(ep)=>{
            const current=String((MW.currentEpisode&&MW.currentEpisode())||'');
            const isSingle=!MW.S.episodes?.length;
            if(isSingle||ep===current)return {doc:MW.S.doc,label:ep};
            const lb=MW.S.localBundle;
            if(lb?.name&&(!lb.episodes?.length||lb.episodes.includes(ep))){
              const r=await MW.api.loadEpisode(lb,ep,true);
              return {doc:r.doc,label:r.episode};
            }
            if(MW.S.source?.path){
              const r=await MW.api.rgpjOpen(MW.S.source.path,ep,false,true);
              return {doc:r.doc,label:r.episode||ep};
            }
            throw Error('当前工程无法读取剧本「'+ep+'」');
          };
          const showCopy=()=>{
            const copy=$('#copyMovie');copy.hidden=false;
            copy.onclick=()=>copyText(resultPaths.join('\n')).then(()=>MW.toast('路径已复制')).catch(()=>MW.toast('请在上方选中路径复制','warn'));
          };
          for(let i=0;i<epCount;i++){
            const ep=episodes[i];
            if(stopping){cancelled=true;break;}
            const prefix=epCount>1?`[${i+1}/${epCount}] ${ep} · `:'';
            try{
              set(Math.min(99,Math.round((i/epCount)*100)),prefix+'读取剧本…');
              const {doc,label}=await loadDoc(ep);
              if(stopping){cancelled=true;break;}
              const stamp=exportStamp();
              const currentEp=String((MW.currentEpisode&&MW.currentEpisode())||'');
              const jobOpts={...opts,projectName,episodeName:label,stamp};
              // 单集导出若选的不是当前集（或 PNG 超出目标集总帧数），按目标集整集/首帧兜底。
              if(!multiEp&&label!==currentEp&&label!=='当前剧本'){
                if(png)jobOpts.start=0;
                else{jobOpts.start=0;delete jobOpts.end;}
              }
              try{MW.Log?.info?.('export',`出片开始：${label}`,{format:m,project:projectName,episode:label,stamp});}catch(e){}
              let job=await MW.api.movieDoc('start',doc,jobOpts);
              id=job.id;
              let failuresCount=0,seenLogs=0;
              const flushLogs=(j)=>{
                const list=Array.isArray(j.logs)?j.logs:[];
                while(seenLogs<list.length){const line=list[seenLogs++];logTask(line);log.append(ansi(line),document.createTextNode('\n'));}
              };
              flushLogs(job);
              while(!job.terminal){
                const frac=job.done/Math.max(1,job.frames);
                set(Math.min(99,Math.round(((i+frac)/epCount)*100)),prefix+(stopping?'正在停止…':`${job.phase} · ${job.done} / ${job.frames} 帧`));
                await new Promise(r=>setTimeout(r,450));
                try{job=await MW.api.movie(stopping?'cancel':'status',id);failuresCount=0;flushLogs(job);}
                catch(e){if(++failuresCount>=3)throw Error(`查询中断，任务可能仍在继续。请检查 ${job.directory}。${e.message}`);}
              }
              flushLogs(job);
              if(job.phase==='已取消'||stopping){cancelled=true;break;}
              if(!job.generated)throw Error(job.message||'未生成文件');
              const paths=[job.colorPath,job.alphaPath,job.path,job.subtitle].filter(Boolean);
              resultPaths.push(...paths);
              if(Array.isArray(job.warnings)&&job.warnings.length)sawWarnings++;
              succeeded++;lastJob=job;
              if(i+1<epCount)set(Math.round(((i+1)/epCount)*100),`${prefix}完成 · ${job.width} × ${job.height} · ${job.frames} 帧`);
              else set(99,`${prefix}完成 · ${job.width} × ${job.height} · ${job.frames} 帧`);
              try{MW.Log?.info?.('export',`出片完成：${label}`,{paths,warnings:Array.isArray(job.warnings)?job.warnings.length:0});}catch(e){}
              logTask(`[${label}] 完成：${paths.join(' · ')}`);
            }catch(e){
              failures.push(`${ep}：${e&&e.message?e.message:e}`);
              try{MW.Log?.error?.('export',`出片失败：${ep}`,{error:e&&e.message?e.message:String(e)});}catch(_){}
              logTask(`[${ep}] 失败：${e&&e.message?e.message:e}`);
            }finally{id='';}
          }
          if(cancelled){
            try{MW.Log?.info?.('export','已停止导出',{completed:succeeded,total:epCount});}catch(e){}
            if(resultPaths.length){set(100,`已停止 · 已完成 ${succeeded} 个剧本`,resultPaths.join('\n'));showCopy();}
            else set(0,'已停止','未生成文件');
            return;
          }
          if(!resultPaths.length)throw Error(failures.join('\n')||'未生成文件');
          showCopy();
          if(failures.length){
            set(100,`部分完成 · 成功 ${succeeded} / ${epCount} 个剧本`,resultPaths.join('\n')+'\n\n失败：\n'+failures.join('\n'));
            exportDone();
            MW.toast(`批量导出完成，但有 ${failures.length} 个剧本失败`,'warn',4200);
          }else if(epCount>1){
            set(100,`完成 · ${epCount} 个剧本 · 共 ${resultPaths.length} 个文件`,resultPaths.join('\n'));
            exportDone();
            MW.toast(sawWarnings?`已批量导出 ${epCount} 个剧本，请检查声音提醒`:`已批量导出 ${epCount} 个剧本，共 ${resultPaths.length} 个文件`,'ok',3600);
          }else{
            const step=lastJob?`完成 · ${lastJob.width} × ${lastJob.height} · ${lastJob.frames} 帧`:'完成';
            set(100,step,resultPaths.join('\n'));
            exportDone();
            MW.toast(sawWarnings?'已出片，请检查声音提醒':(lastJob&&lastJob.colorPath?'已导出原视频和黑白蒙版':'已保存到导出子文件夹'),sawWarnings?'warn':'ok');
          }
        }catch(e){
          try{MW.Log?.error?.('export','导出无法完成',{error:e&&e.message?e.message:String(e)});}catch(_){}
          set(0,'无法完成出片',e.message);log.scrollIntoView({block:'nearest'});
        }
        finally{id='';state.exportingMovie=false;controls.forEach(el=>el.disabled=false);}
      }
      return {mode,run,stop,selected:selectedEpisodes,quickMP4:()=>select.value==='quickMP4',show(scroll=true){update();if(scroll)panel.scrollIntoView({block:'nearest'});}};
    }


    return { mountMovie };
  }

  MW.Features.Dialogs.createMovieExport = createMovieExport;
})();
