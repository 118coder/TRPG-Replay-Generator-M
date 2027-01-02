/* Layer: feature (dialogs)
 * Responsibility: Export format/range modal dialog (`openExport`).
 * Depends on: injected ctx from dialogs.js controller.
 * Exposes: MW.Features.Dialogs.createExportDialog(ctx) -> { openExport }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Dialogs = MW.Features.Dialogs || {};

  function createExportDialog(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      exportIO, exportStampNow, recordWebm, saveExportFiles, state, copyText, exportDone, logTask,
      mountMovie, open,
    } = ctx;

    function openExport(initialFormat='video',range=null) {
      const formats = [
        { id: 'video', name: '视频', desc: '整集、选段、当前画面或 10 秒预览', ext: 'mp4 / png / webm', icon: 'film' },
        { id: 'xml', name: 'PR 工程 XML', desc: 'Premiere Pro / FCP7 多轨工程，可勾选只导出背景、立绘、气泡、音频等轨道', ext: '.xml', icon: 'film' },
        { id: 'rgpj', name: '回声工坊工程', desc: '导出全部剧本和共享素材表，不修改原文件', ext: '.rgpj', icon: 'save' },
        ...(MW.S.source?.path?[{id:'rgpj-write',name:'写回原回声工程',desc:'只更新当前集和共享表，先备份原件',ext:'.rgpj',icon:'save'}]:[]),
        { id: 'json', name: '摸工坊工程', desc: '当前剧本和时间轴快照；整本搬家请选便携工程', ext: '.mow.json', icon: 'save' },
        { id: 'pack', name: '便携工程 ZIP', desc: '标准 .emprojects + 全部素材；解压后直接打开工程', ext: '.zip', icon: 'folder' },
      ];
      open({
        title: '导出', eyebrow: 'Export', size: 'wide',
        sub: '选择交付格式。视频可以只出当前画面、一个镜头，或整集。',
        body: `${MW.Atelier.matrix()}<div class="exp-presets" role="group" aria-label="快捷导出场景">
          <span class="exp-presets-label">快捷场景</span>
          <button type="button" class="exp-preset active" data-exp-preset="bilibili"><b>发 B 站 / 常规成片</b><small>MP4 · H.264 + 音轨 + 字幕</small></button>
          <button type="button" class="exp-preset" data-exp-preset="pr"><b>进 PR 精剪</b><small>多轨 XML + 同名 SRT</small></button>
          <button type="button" class="exp-preset" data-exp-preset="share"><b>便携工程</b><small>工程 + 素材 ZIP，解压可直接打开</small></button>
        </div><div class="export-grid">${formats.map((f, i) => `<button class="export-card ${i === 0 ? 'active' : ''}" data-fmt="${f.id}">
          <div class="en"><svg><use href="#i-${f.icon}"/></svg>${f.name}</div><div class="ed">${f.desc}</div><div class="eb">${f.ext}</div></button>`).join('')}</div>
          <section id="moviePanel" hidden></section><section id="expXmlOpts" hidden style="margin-top:8px">
            <div class="exp-track-head"><b>导出轨道</b><span class="exp-track-acts"><button type="button" class="btn small ghost" data-exp-track-act="all">全选</button><button type="button" class="btn small ghost" data-exp-track-act="none">清空</button></span></div>
            <div class="exp-track-grid" role="group" aria-label="Premiere XML 导出轨道">
              <label><input type="checkbox" data-exp-track="bg" checked>背景轨 <code>BG</code></label>
              <label><input type="checkbox" data-exp-track="am" checked>动态立绘 <code>Am</code></label>
              <label><input type="checkbox" data-exp-track="ams" checked>常驻立绘 <code>AmS</code></label>
              <label><input type="checkbox" data-exp-track="bb" checked>气泡底图 <code>Bb</code></label>
              <label><input type="checkbox" data-exp-track="bb_tx" checked>气泡文字 <code>Bb_text</code></label>
              <label><input type="checkbox" data-exp-track="bgm" checked>BGM 音乐</label>
              <label><input type="checkbox" data-exp-track="se" checked>音效 <code>SE</code></label>
              <label><input type="checkbox" data-exp-track="voice" checked>配音 <code>Voice</code></label>
            </div>
            <div class="form-note">只导出勾选的轨道。重叠的配音、音效会自动分轨，不挪时间。</div>
            <label class="exp-track-force"><input type="checkbox" id="expForceSplit" ${MW.Preferences?.current?.forceSplitClip?'checked':''}> 强制在所有断句小节处切分 XML 图层 (force_split_clip)</label>
            <label class="exp-track-force"><input type="checkbox" id="expXmlSrt"> 同时导出字幕 SRT（同名字幕文件）</label>
            <label class="exp-track-force"><input type="checkbox" id="expPrCollect"> 收集素材到工程库「PR交接」 · 同名文件自动区分</label>
            <div id="expPrMissing"></div><button class="btn small ghost" type="button" id="expPrCheck">只检查素材</button> <span class="tiny">章节和时间轴标记随 XML 导出</span>
          </section><div id="expOptions" style="margin-top:12px">
            <div class="form-grid">
              <div class="field"><label>分辨率</label>
                <div class="val mono">${(MW.S.doc.config && MW.S.doc.config.width) || 1920} × ${(MW.S.doc.config && MW.S.doc.config.height) || 1080}（跟随工程）</div></div>
              <div class="field"><label>帧率</label>
                <div class="val mono">${(MW.S.tl ? MW.S.tl.fps : (MW.S.doc.config && MW.S.doc.config.frameRate) || 30)} fps（跟随工程）</div></div>
            </div>
            <div class="form-note">跟随工程设置，可在设置里改；导出内容由 Rust 内核按当前时间轴生成。</div>
          </div>
          <div class="export-note"><svg><use href="#i-help"/></svg><span id="expNote">离线出片使用本机 Edge / Chrome，程序已内置 FFmpeg 并默认用它编码 MP4。混入已绑定的素材，不会自动朗读。</span></div>
          <div class="progress-wrap" id="expProgress" hidden>
            <div class="progress-top"><span id="expStep">准备中</span><span class="pct" id="expPct">0%</span></div>
            <div class="progress-bar"><i id="expBar"></i></div>
            <div class="progress-log" id="expLog" role="status"></div><button hidden type="button" class="btn small" id="copyMovie">复制文件路径</button>
            <div style="margin-top:8px" id="expCancelWrap" hidden><button class="btn small ghost" id="expCancel">取消录制</button></div>
          </div>`,
        footer: `<span class="tiny" id="expSummary">${MW.S.summary ? MW.S.summary.stats.dialogueCount + ' 句 · ' + MW.fmtTime(MW.S.summary.stats.totalFrames, MW.S.tl ? MW.S.tl.fps : 30) : ''}</span>
          <div class="right"><button class="btn ghost" data-close="1">取消</button><button class="btn primary" id="expRun"><svg><use href="#i-export"/></svg>开始导出</button></div>`,
        mount(box) {
          MW.Atelier.bindMatrix(box);let fmt = 'video', mounting = true;
          const compat = false, movie=mountMovie(box,range);
          box.querySelectorAll('[data-fmt]').forEach((b) => b.onclick = () => {
            fmt = b.dataset.fmt;
            box.querySelector('#expXmlOpts').hidden=fmt!=='xml';
            box.querySelector('#expOptions').hidden=fmt==='video';
            box.querySelector('#moviePanel').hidden=fmt!=='video';
            box.querySelector('#expProgress').hidden=true;
            if(fmt==='video')movie.show(!mounting);else if(initialFormat==='video')box.querySelector('.modal-body').scrollTop=0;
            box.querySelectorAll('[data-fmt]').forEach((x) => x.classList.toggle('active', x === b));
            box.querySelector('#expNote').textContent = fmt==='xml'?'生成 Premiere Pro / FCP7 多轨 XML (xmeml v4)，含 BG/Am/Bb/Text/BGM/SE/Voice 轨与关键帧；可在上方勾选只导出需要的轨道，并选择是否同时导出字幕 SRT。':fmt === 'video'
              ? '离线出片使用本机 Edge / Chrome，程序已内置 FFmpeg 并默认用它编码 MP4。混入已绑定的素材，不会自动朗读；字幕可在下方勾选另存 SRT。'
              : '导出由 Rust 内核生成，和界面看到的时间轴完全同源。';
          });
          [...box.querySelectorAll('.export-card')].find(el=>el.dataset.fmt===initialFormat)?.click();
          mounting = false;
          const mb = box.querySelector('.modal-body'); if (mb) mb.scrollTop = 0;
          const presetBtns = [...box.querySelectorAll('[data-exp-preset]')];
          const syncPresetActive = (p) => presetBtns.forEach((el) => el.classList.toggle('active', el.dataset.expPreset === p));
          syncPresetActive(initialFormat === 'xml' ? 'pr' : initialFormat === 'pack' ? 'share' : initialFormat === 'video' ? 'bilibili' : '');
          presetBtns.forEach((btn) => btn.onclick = () => {
            const p = btn.dataset.expPreset;
            syncPresetActive(p);
            const pickCard = (id) => [...box.querySelectorAll('.export-card')].find((el) => el.dataset.fmt === id)?.click();
            if (p === 'bilibili') {
              pickCard('video');
              const fmtSel = box.querySelector('#movieFormat'); if (fmtSel) { fmtSel.value = 'mp4'; fmtSel.dispatchEvent(new Event('change')); }
              const srt = box.querySelector('#movieSrt'); if (srt) srt.checked = true;
              MW.toast('已切换为「发 B 站」预设：MP4 + 音轨 + SRT', 'ok', 1600);
            } else if (p === 'pr') {
              pickCard('xml');
              box.querySelector('#expPrCollect').checked=true;
              const srt = box.querySelector('#expXmlSrt'); if (srt) srt.checked = true;
              MW.toast('已切换为「进 PR 精剪」预设：多轨 XML + SRT', 'ok', 1600);
            } else if (p === 'share') {
              pickCard('pack');
              MW.toast('已切换为「便携工程」预设：解压后直接打开 .emprojects 自动找素材', 'ok', 2200);
            }
          });
          box.querySelectorAll('[data-fmt]').forEach((b) => b.addEventListener('click', () => {
            syncPresetActive(b.dataset.fmt === 'xml' ? 'pr' : b.dataset.fmt === 'pack' ? 'share' : b.dataset.fmt === 'video' ? 'bilibili' : '');
          }));
          box.querySelectorAll('[data-exp-track-act]').forEach((btn) => btn.onclick = () => {
            const on = btn.dataset.expTrackAct === 'all';
            box.querySelectorAll('[data-exp-track]').forEach((el) => { el.checked = on; });
          });
          const cancelWrap = box.querySelector('#expCancelWrap');
          const cancelBtn = box.querySelector('#expCancel');
          if (cancelBtn) cancelBtn.onclick = () => {
            if(state.exportingMovie){movie.stop();return;}
            state.recordCancelled = true;
            state.recording = false;
            try { if (state.activeRec && state.activeRec.state !== 'inactive') state.activeRec.stop(); } catch (e) {}
          };
          const checkPr = box.querySelector('#expPrCheck');
          checkPr.onclick = () => runExport(true);
          box.querySelector('#expRun').onclick = () => runExport(false);
          const runExport = async (onlyCheck) => {
            const btn = box.querySelector('#expRun');
            if (!btn || btn.disabled) return;   // 防连点：一次导出只跑一遍
            const selectedTracks = fmt === 'xml'
              ? [...box.querySelectorAll('[data-exp-track]')].filter((el) => el.checked).map((el) => el.dataset.expTrack)
              : [];
            if (fmt === 'xml' && !selectedTracks.length) return MW.toast('至少要勾选一条要导出的轨道', 'warn', 2200);
            btn.disabled = true;
            checkPr.disabled=true;
            const collect=fmt==='xml'&&box.querySelector('#expPrCollect').checked;
            box.querySelector('#copyMovie').hidden=true;
            const prog = box.querySelector('#expProgress');
            prog.hidden = false;
            const bar = box.querySelector('#expBar'), pct = box.querySelector('#expPct'), step = box.querySelector('#expStep'), log = box.querySelector('#expLog');
            const set = (p, s, line) => { if(line||p===100)logTask(line||s);bar.style.width = p + '%'; pct.textContent = Math.round(p) + '%'; if (s) step.textContent = s; if (line) log.textContent += line + '\n'; };
            try {
              MW.Log?.info?.('export',`开始导出：${fmt}`,{format:fmt,mode:fmt==='video'?movie.mode():''});
              if (fmt === 'video') {
                const mode=movie.mode();
                log.textContent='';
                cancelWrap.hidden=false;cancelBtn.disabled=false;
                cancelBtn.textContent=mode==='quick'?'取消录制':'停止出片';
                if(range&&mode==='quick')throw Error('快速录制从片头开始，请用 MP4 导出预览范围');
                if(mode==='quick')await recordWebm(10,set,box,movie.quickMP4());
                else await movie.run(set,log,cancelBtn);
                return;
              }
              if (fmt === 'rgpj-write') {
                if(MW.S.source?.path&&!await MW.native.confirm(`写回原工程的「${MW.S.source.episode}」和共用素材表？\n${MW.S.source.path}\n写入前会备份。分享整本请改选「回声工坊工程」。`)){prog.hidden=true;return;}
                set(30, '整理工程结构');
                try {
                  const r = await MW.api.rgpjSave(MW.S.doc, (MW.S.source && MW.S.source.episode) || '');
                  if(MW.S.source?.episode===r.episode)MW.S.source.draft=false;
                  if (MW.S.ui) MW.S.ui.dirty = false;
                  MW.emit('save-state');
                  set(100, '写回完成');
                  step.textContent = '已写回原 .rgpj';
                  log.textContent += '文件：' + r.path + '\n备份：' + r.backup + '\n';
                  exportDone();
                  const parts = String(r.backup).split(/[\\/]/);
                  MW.toast('已写回 .rgpj（备份：' + parts[parts.length - 1] + '）', 'ok', 3200);
                } catch (e) {
                  set(100,'写回失败',e.message);MW.toast(e.message,'err',4200);
                }
                return;
              }
              if (fmt === 'pack') {
                set(8, '整理便携工程', '正在整理标准工程与同目录素材…');
                try {
                  const r = await MW.api.projectPack(MW.S.doc);
                  set(88, '便携工程已生成', `${r.files} 个素材 · ${(r.bytes / 1024 / 1024).toFixed(1)} MB`);
                  if (r.downloadUrl && !location.search.includes('desktop=1')) {
                    const a = document.createElement('a');
                    a.href = r.downloadUrl; a.download = r.name;
                    document.body.appendChild(a); a.click(); a.remove();
                  }
                  set(100, '完成', '已保存：' + r.path + (r.skipped && r.skipped.length ? `（${r.skipped.length} 个素材缺失已跳过）` : ''));
                  const cp = box.querySelector('#copyMovie');
                  if (cp && r.path) {
                    cp.hidden = false;
                    cp.onclick = () => copyText(r.path).then(() => MW.toast('路径已复制')).catch(() => MW.toast('请在上方选中路径复制', 'warn'));
                  }
                  exportDone();
                  const report=r.rehearsal;
                  step.textContent=report?.passed?'便携工程已核验 · 解压后直接打开 .emprojects':'已打包 · 请先补齐缺失素材';
                  log.textContent+='\n'+(report?.passed?`解压后保留整个文件夹，直接打开里面的 .emprojects；软件会自动定位同目录 media（${report.references} 项依赖已核对）。`:[...(report?.missing||[]),...(report?.errors||[])].join('\n'));
                  MW.toast(step.textContent,report?.passed?'ok':'warn',4000);
                } catch (e) {
                  set(100, '打包失败', e.message);
                  MW.toast('打包失败：' + e.message, 'err');
                }
                return;
              }
              set(12, '编译工程', '正在核对时间轴…');
              try {
                const format = fmt;
                const forceSplit = !!(format === 'xml' && box.querySelector('#expForceSplit')?.checked);
                const xmlExtra = format === 'xml'
                  ? {
                      projectName: String(MW.S.doc?.meta?.name || '').trim(),
                      episodeName: String((MW.currentEpisode && MW.currentEpisode()) || MW.S.source?.episode || MW.S.localBundle?.episode || '').trim(),
                      stamp: exportStampNow(),
                    }
                  : undefined;
                const r = await MW.api.exportDoc(MW.S.doc, format, compat, forceSplit, format === 'xml' ? selectedTracks : undefined, xmlExtra);
                // 独立导出允许离线占位，由 PR 稍后重链。只有明确要求收集/检查才访问磁盘。
                if(format==='xml' && (onlyCheck||collect)){
                  const report=await MW.api.prHandoff({action:'check',xml:r.content});
                  const detail=[report.files+' 份素材 · '+report.textCount+' 张生成图 · '+report.markers+' 个标记',
                    '缺失或未授权 '+report.missing.length+' 项，重名 '+report.duplicates.length+' 项',
                    ...report.missing.map(x=>'找不到：'+x),...report.duplicates.map(x=>'重名：'+x)].join('\n');
                  set(onlyCheck?100:45,'素材检查',detail);
                  await MW.Timeline.prReport(box.querySelector('#expPrMissing'),report,line=>set(100,'素材复查',line));
                  if(onlyCheck)return;
                  if(report.missing.length && collect){set(100,'未收集 · 请先补齐缺失素材');return;}
                }
                const outputs = [r];
                if (fmt === 'xml' && box.querySelector('#expXmlSrt')?.checked) {
                  set(60, '生成字幕', '正在生成同名字幕 SRT…');
                  outputs.push(await MW.api.exportDoc(MW.S.doc, 'srt', compat, false));
                }
                set(70, '生成文件', outputs.map(x=>`${x.filename} · ${(x.bytes / 1024).toFixed(1)} KB`).join(String.fromCharCode(10)));
                if(collect){
                  set(80,'收集媒体和文字图片');
                  const bundle=await exportIO.collectPr(r,outputs[1]);
                  const copy=box.querySelector('#copyMovie');copy.hidden=false;
                  copy.onclick=()=>copyText(bundle.path).then(()=>MW.toast('路径已复制'));
                  set(100,'交接完成',bundle.path);exportDone();
                  MW.toast('已收集 '+bundle.files+' 份素材，XML 已指向副本','ok',3200);return;
                }
                const saved = await saveExportFiles(outputs, {
                  title: fmt === 'xml' ? '保存 Premiere Pro XML 工程' : '保存导出文件',
                  textAssets: fmt === 'xml' ? (r.textAssets || []) : undefined,
                });
                if (saved.cancelled) { set(0, '已取消保存'); return; }
                if (!saved.browser && saved.paths.length) {
                  log.textContent += '已保存：\n' + saved.paths.join('\n') + '\n';
                  if (saved.textPaths && saved.textPaths.length) log.textContent += `文字轨图片：${saved.textPaths.length} 张（${saved.textPaths[0].replace(/[\\/][^\\/]+$/, '')}）\n`;
                  const cp = box.querySelector('#copyMovie'); cp.hidden = false;
                  cp.onclick = () => copyText(saved.paths.join('\n')).then(() => MW.toast('路径已复制'));
                }
                set(100, '完成');
                exportDone();
                MW.toast(outputs.length > 1 ? `导出完成（XML + 字幕 SRT，共 ${outputs.length} 个文件）` : '导出完成', 'ok', 3000);
              } catch (e) { MW.Log?.error?.('export','导出失败',{format:fmt,error:e&&e.message?e.message:String(e)}); set(100, '失败'); log.textContent = e.message; MW.toast(e.message, 'err'); }
            } finally {
              if (cancelWrap) cancelWrap.hidden = true;
              checkPr.disabled=false;
              btn.disabled = false;
            }
          };
        },
      });


    }



    return { openExport };
  }

  MW.Features.Dialogs.createExportDialog = createExportDialog;
})();
