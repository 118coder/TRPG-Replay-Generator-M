/* Layer: feature (dialogs)
 * Responsibility: Task console (`openConsole`), settings dialog (`openSettings`), save conflict resolver, and open project dialog.
 * Depends on: injected ctx from dialogs.js controller.
 * Exposes: MW.Features.Dialogs.createSettingsDialogs(ctx) -> { logTask, ansi, openConsole, openSettings, resolveSaveConflict, openProject }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Dialogs = MW.Features.Dialogs || {};

  function createSettingsDialogs(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const {
      download, esc, openEpisodes, openNewProject, settings, state, close, copyText,
      open, openRgpj,
    } = ctx;

    /* ---------------- 问题 ---------------- */
    const taskLog=[];
    function logTask(message){
      const raw=String(message).slice(0,4000);
      taskLog.push(raw);if(taskLog.length>300)taskLog.shift();
      try{ const plain=raw.replace(/\x1b\[[\d;]*m/g,''); MW.Log?.info?.('task',plain); }catch(e){}
      const el=document.querySelector('#taskOutput');if(el){el.append(ansi(raw),document.createTextNode('\n'));el.scrollTop=el.scrollHeight;}
    }
    function ansi(line){
      const frag=document.createDocumentFragment();let color='',bold=false;
      const map={31:'danger',32:'ok',33:'warn',34:'accent-ink',35:'kind-narration',36:'info',37:'fg-1'};
      for(const part of String(line).split(/(\x1b\[[\d;]*m)/)){
        if(part.startsWith('\x1b[')){for(const n of part.slice(2,-1).split(';').map(Number)){
          if(n===0||n===39)color='';if(n===0||n===22)bold=false;if(n===1)bold=true;
          if(map[n])color=map[n];}continue;}
        const span=document.createElement('span');span.textContent=part;if(color)span.style.color=`var(--${color})`;if(bold)span.style.fontWeight='700';frag.append(span);
      }return frag;
    }
    MW.on('project',()=>{taskLog.length=0;});
    MW.on('compiled',()=>{
      const d=MW.S.diags||{};logTask(`编译 · ${MW.S.tl?.totalFrames||0} 帧 · ${d.errors?.length||0} 错误 / ${d.warnings?.length||0} 提醒`);
      for(const issue of [...(d.errors||[]),...(d.warnings||[])])logTask(`\x1b[${issue.code?.startsWith('E')?31:33}m${issue.code} · ${issue.line||'-'} 行\x1b[0m ${issue.message}`);
    });
    function openConsole(){
      let closed=false, refreshTimer=0, refreshing=false, serverText='', showServer=true, boxRef=null;
      const plainLocal=()=>MW.Log?MW.Log.snapshotText():taskLog.map(x=>String(x).replace(/\x1b\[[\d;]*m/g,'')).join('\n');
      const buildCombined=()=>{
        const parts=[];
        const local=plainLocal();
        if(local)parts.push(local);
        if(showServer&&serverText)parts.push('===== 本地服务日志 =====\n'+serverText);
        return parts.join('\n\n');
      };
      const render=()=>{if(!boxRef)return;const pre=boxRef.querySelector('#taskOutput');if(!pre)return;pre.textContent=buildCombined();pre.scrollTop=pre.scrollHeight;};
      const refresh=async(manual=false)=>{
        if(!MW.Log||refreshing)return;refreshing=true;
        try{
          const r=await MW.Log.readServer(1200);
          if(closed)return;
          if(r&&r.ok){
            serverText=r.text||'';showServer=true;
            const fileHint=boxRef?.querySelector('#logFile');if(fileHint)fileHint.textContent='本地日志文件：'+(r.file||'');
          }else if(manual){MW.toast?.('读取本地服务日志失败：'+(r?.error||''),'warn');}
        }finally{refreshing=false;if(!closed)render();}
      };
      open({
        title:'运行日志',size:'wide',
        sub:'实时记录界面操作、预览播放、编译、导出、接口和异常；「导出日志」会把前端与服务端日志打包保存，方便排查 BUG。',
        body:`<div class="row gap-6" style="flex-wrap:wrap;margin-bottom:8px">
          <button class="btn small primary" type="button" id="logExport">导出日志</button>
          <button class="btn small ghost" type="button" id="logCopy" title="复制当前运行日志窗口里的全部内容">复制日志</button>
          <button class="btn small ghost" type="button" id="logRefresh">刷新</button>
          <button class="btn small ghost" type="button" id="logClear">清空本窗口</button>
          <button class="btn small ghost" type="button" id="logStop">停止播放或录制</button>
          <span class="tiny" id="logHint" style="margin-left:auto"></span>
        </div><pre class="mcp-res" id="taskOutput"></pre>`,
        footer:'<span class="tiny" id="logFile">日志文件保存在 projects/.moworkshop/logs/；导出日志会同时下载一份文本</span><div class="right"><button class="btn primary" data-close="1">关闭</button></div>',
        onClose(){closed=true;if(refreshTimer)clearInterval(refreshTimer);refreshTimer=0;},
        mount(box){
          boxRef=box;render();
          const hint=box.querySelector('#logHint');
          const exportBtn=box.querySelector('#logExport');
          exportBtn.onclick=async()=>{
            if(exportBtn.disabled)return;exportBtn.disabled=true;
            try{
              const r=await MW.Log?.exportLogs?.();
              if(closed)return;
              if(r&&r.path){hint.textContent='已保存：'+r.path;MW.toast?.('日志已导出：'+r.path,'ok',3600);}
              else {hint.textContent='已下载本窗口日志'+(r&&r.filename?'：'+r.filename:'');MW.toast?.(r&&r.ok?'日志已导出':'已下载本窗口日志',r&&r.ok?'ok':'warn',3200);}
              await refresh(true);
            }catch(e){MW.toast?.('导出日志失败：'+(e&&e.message?e.message:e),'err');}
            finally{exportBtn.disabled=false;}
          };
          const copyBtn=box.querySelector('#logCopy');
          copyBtn.onclick=async()=>{
            if(copyBtn.disabled)return;copyBtn.disabled=true;
            try{
              await refresh(false);
              const text=buildCombined()||'（暂无日志）';
              const ok=await copyText(text);
              if(ok){
                if(hint)hint.textContent='已复制当前窗口日志';
                MW.toast?.('日志已复制','ok',1800);
              }else{
                const pre=box.querySelector('#taskOutput');
                if(pre){try{const range=document.createRange();range.selectNodeContents(pre);const sel=getSelection();sel.removeAllRanges();sel.addRange(range);}catch{}}
                MW.toast?.('复制失败，已选中日志，请按 Ctrl+C','warn',3200);
              }
            }finally{copyBtn.disabled=false;}
          };
          box.querySelector('#logRefresh').onclick=()=>{showServer=true;refresh(true);};
          box.querySelector('#logClear').onclick=()=>{
            MW.Log?.clearLocal?.();taskLog.length=0;serverText='';showServer=false;
            if(hint)hint.textContent='本窗口记录已清空（服务端日志文件保留）';
            render();
          };
          const stop=box.querySelector('#logStop');stop.disabled=!state.recording&&!MW.S.playing;
          stop.onclick=()=>{
            if(state.recording){state.recordCancelled=true;state.recording=false;if(state.activeRec?.state==='recording')state.activeRec.stop();}
            MW.pause();logTask('已手动停止播放/录制');stop.disabled=true;render();
          };
          refresh(false);
          refreshTimer=setInterval(()=>{if(!closed&&!refreshing)refresh(false);},1800);
        },
      });
    }


    /* ---------------- 设置 ---------------- */
    function openSettings(focusPane) {
      const themePref = window.MW.Skin ? MW.Skin.preference() : 'auto';
      const aiCfg = window.MWAIRemote ? MWAIRemote.get() : { baseUrl: 'https://api.openai.com/v1', apiFormat: 'chat', model: 'gpt-4o-mini', apiKey: '', enabled: true, models: [] };
      const aiFormats = (window.MWAIRemote && MWAIRemote.formats) || [{ id: 'chat', label: 'Chat Completions (/chat/completions)' }];
      const fmtAiCtx = (n) => n >= 1000000 ? (Math.round(n / 100000) / 10) + 'M' : n >= 1000 ? Math.round(n / 1000) + 'K' : String(n);
      const aiModelOpts = (aiCfg.models || []).map((m) => `<option value="${esc(m.id)}">${esc(m.id)}${m.name ? ' · ' + esc(m.name) : ''}${m.context ? ' · ' + fmtAiCtx(m.context) : ''}${m.vision ? ' · 视觉' : ''}</option>`).join('');
      let cleanupSettings = null;
      open({
        title: '设置', eyebrow: 'Preferences', size: 'wide settings-modal', noPad: true,
        onClose() { MW.Preferences?.stopPreview?.(); if (cleanupSettings) { const done = cleanupSettings; cleanupSettings = null; done(); } },
        body: `<div class="settings-layout">
          <div class="settings-nav" role="tablist" aria-orientation="vertical" aria-label="设置分类">
            <div class="settings-group" aria-hidden="true">常用</div>
            <button class="active" role="tab" aria-selected="true" data-pane="general"><svg><use href="#i-settings"/></svg>通用</button>
            <button role="tab" aria-selected="false" data-pane="appearance"><svg><use href="#i-eye"/></svg>外观</button>
            <button role="tab" aria-selected="false" data-pane="play"><svg><use href="#i-play"/></svg>播放</button>
            <div class="settings-group" aria-hidden="true">进阶</div>
            <button role="tab" aria-selected="false" data-pane="replay"><svg><use href="#i-sparkle"/></svg>回声偏好</button>
            <button role="tab" aria-selected="false" data-pane="ai"><svg><use href="#i-sparkle"/></svg>AI 接口</button>
            <button role="tab" aria-selected="false" data-pane="voice"><svg><use href="#i-volume"/></svg>语音接口</button>
            <button role="tab" aria-selected="false" data-pane="engine"><svg><use href="#i-terminal"/></svg>内核</button>
            <button role="tab" aria-selected="false" data-pane="about"><svg><use href="#i-help"/></svg>关于</button>
          </div>
          <div class="settings-panes">
            <div class="settings-pane active" data-pane="general">
              <div class="setting-line"><div class="sl"><div class="t">自动保存</div><div class="d">改动后 1.6 秒写入 projects 目录</div></div><div class="sc"><div class="toggle ${localStorage.getItem('mw.autosave') !== 'off' ? 'on' : ''}" data-set="autosave"></div></div></div>
              <div class="setting-line"><div class="sl"><div class="t">工程保存位置</div><div class="d">默认在程序同目录的 <span class="mono">projects</span>（单文件版与便携版都一样）；当前：<span class="mono" id="setProjDirPath">读取中…</span></div></div><div class="sc"><button class="btn small ghost" id="setProjDirReset" type="button" hidden>恢复默认</button><button class="btn small ghost" id="setProjDirOpen" type="button">打开目录</button><button class="btn small ghost" id="setProjDirChange" type="button">更改目录…</button></div></div>
              <div class="setting-line"><div class="sl"><div class="t">工程名</div><div class="d">${MW.S.doc ? '同时用于导出文件名' : '打开工程后可修改'}</div></div><div class="sc"><input class="input" id="setName" value="${esc(MW.S.doc?.meta?.name || '')}" ${MW.S.doc ? '' : 'disabled placeholder="未打开工程"'}></div></div>
              ${Object.entries(settings.readingOptions).map(([key,[label,options]])=>`<div class="setting-line"><div class="sl"><div class="t">${label}</div></div><div class="sc"><select class="select" data-reading="${key}" aria-label="${label}">${Object.entries(options).sort(([a],[b])=>Number(b==='auto')-Number(a==='auto')).map(([v,t])=>`<option value="${v}" ${document.documentElement.dataset[key]===v?'selected':''}>${t}</option>`).join('')}</select></div></div>`).join('')}
              <div class="setting-actions"><button class="btn small ghost" id="readingReset" type="button">恢复阅读设置</button></div>
              <div class="setting-line"><div class="sl"><div class="t">界面语言</div><div class="d">当前只有简体中文</div></div><div class="sc"><select class="select"><option>简体中文</option></select></div></div>
              <div class="setting-line"><div class="sl"><div class="t">指令显示语言</div><div class="d">剧本编辑器、卡片和提示中的指令映射；工程与导出始终保存内核原生语法</div></div><div class="sc"><select class="select" id="setCommandLang">${(MW.CommandZh?.languages?.() || []).map((x) => `<option value="${esc(x.id)}" ${x.selected ? 'selected' : ''}>${esc(x.name)}</option>`).join('')}</select></div></div>
            </div>
            ${MW.Preferences.pane()}
            <div class="settings-pane" data-pane="appearance">
              <div class="setting-line"><div class="sl"><div class="t">明暗</div><div class="d">「跟随系统」会随 Windows 的浅色 / 深色模式自动切换</div></div>
                <div class="sc"><div class="seg" id="setTheme">
                  <button data-v="light"${themePref === 'light' ? ' class="active"' : ''}>亮色</button>
                  <button data-v="dark"${themePref === 'dark' ? ' class="active"' : ''}>暗色</button>
                  <button data-v="auto"${themePref === 'auto' ? ' class="active"' : ''}>跟随系统</button>
                </div></div></div>
              <div class="skin-grid">${settings.skinCardsHTML()}</div>
              <div class="setting-actions"><button class="btn small" type="button" data-open-preview="1">打开 UI 样式预览与导出</button></div>
              <div class="form-note">换皮肤只改界面外观，不动工程和剧本，选择会自动记住。想做一套自己的皮肤，见 tools/ui_skin/换肤手册.md。</div>
            </div>
            <div class="settings-pane" data-pane="play">
              <div class="setting-line"><div class="sl"><div class="t">默认音量</div><div class="d">BGM、语音与音效的总音量</div></div><div class="sc"><input type="range" id="setVol" min="0" max="1" step="0.05" value="${MW.S.volume}"></div></div>
              <div class="setting-line"><div class="sl"><div class="t">对白语音朗读（TTS）</div><div class="d">${MW.Sound.scriptSkipsSpeech() ? '本集不自动朗读，音乐、音效和已有配音照常播放。此开关只影响其他未限制的剧集。' : '有配音就播放原声，无配音时可使用系统语音。若某集只看文字，可在剧本第一行写 # [本集不自动朗读]。'}</div></div><div class="sc"><div class="toggle ${MW.S.tts ? 'on' : ''}" data-set="tts"></div></div></div>
              <div class="setting-line"><div class="sl"><div class="t">循环播放</div><div class="d">到片尾后从头再来</div></div><div class="sc"><div class="toggle ${MW.S.loop ? 'on' : ''}" data-set="loop"></div></div></div>
              <div class="setting-line"><div class="sl"><div class="t">字幕烧录</div><div class="d">默认把台词烧进画面底部</div></div><div class="sc"><div class="toggle ${MW.S.view.subtitles ? 'on' : ''}" data-set="subtitles"></div></div></div>
              <div class="setting-line"><div class="sl"><div class="t">时间轴吸附</div><div class="d">剪辑时对齐片头、片尾与其他片段</div></div><div class="sc"><div class="toggle ${MW.S.ui.snap ? 'on' : ''}" data-set="snap"></div></div></div>
            </div>
            <div class="settings-pane" data-pane="ai">
              <div class="ai-cfg-card">
                <div class="ai-cfg-head">
                  <span class="ai-cfg-cube"><svg><use href="#i-box"/></svg></span>
                  <div class="ai-cfg-title"><b>自定义接口</b><span id="aiCfgSub">${esc((window.MWAIRemote ? MWAIRemote.formatLabel(aiCfg.apiFormat) : 'Chat Completions (/chat/completions)') + (aiCfg.enabled ? ' · 已启用' : ' · 已停用'))}</span></div>
                  <div class="toggle ${aiCfg.enabled ? 'on' : ''}" id="aiEnabled" role="switch" tabindex="0" aria-checked="${aiCfg.enabled}" aria-label="启用在线 AI"></div>
                </div>
                <div class="ai-cfg-field">
                  <label for="aiBase">Base URL</label>
                  <input class="input" id="aiBase" spellcheck="false" autocomplete="off" placeholder="https://api.openai.com/v1" value="${esc(aiCfg.baseUrl)}">
                </div>
                <div class="ai-cfg-field">
                  <label for="aiFormat">API 格式</label>
                  <select class="select" id="aiFormat">${aiFormats.map((f) => `<option value="${esc(f.id)}" ${f.id === aiCfg.apiFormat ? 'selected' : ''}>${esc(f.label)}</option>`).join('')}</select>
                </div>
                <div class="ai-cfg-field">
                  <label for="aiKey">API Key</label>
                  <div class="ai-key-wrap">
                    <input class="input" id="aiKey" type="password" spellcheck="false" autocomplete="off" placeholder="sk-..." value="${esc(aiCfg.apiKey)}">
                    <button type="button" class="ai-key-eye" id="aiKeyEye" aria-label="显示 API Key" title="显示 / 隐藏 API Key"><svg><use href="#i-eye"/></svg></button>
                  </div>
                </div>
                <div class="ai-cfg-field">
                  <label for="aiModel">模型</label>
                  <div class="ai-cfg-row">
                    <input class="input" id="aiModel" list="aiModelList" spellcheck="false" autocomplete="off" placeholder="例如 deepseek-v4.1-flash-1214" value="${esc(aiCfg.model)}">
                    <button class="btn small" id="aiDetect" type="button">识别模型</button>
                  </div>
                  <datalist id="aiModelList">${aiModelOpts}</datalist>
                  <div class="ai-cfg-models" id="aiModelsBox" ${(aiCfg.models && aiCfg.models.length) ? '' : 'hidden'}>
                    <select class="select" id="aiModelPick"><option value="">从已识别的 ${(aiCfg.models || []).length} 个模型中选择…</option>${aiModelOpts}</select>
                    <span class="form-note" id="aiModelsOut">已记住上次识别的模型</span>
                  </div>
                </div>
                <div class="ai-cfg-foot">
                  <button class="btn small primary" id="aiTest" type="button">测试连接</button>
                  <button class="btn small ghost" id="aiPresetBailian" type="button" title="填入阿里云百炼兼容地址与 deepseek-v4.1-flash-1214，需自行粘贴 API Key">填入阿里云百炼</button>
                  <span class="form-note" id="aiTestOut" role="status"></span>
                </div>
                <div class="form-note">配置只保存在本机浏览器存储；API Key 只随请求经本机服务发送到你填写的接口，不经过回声工坊：M 服务器，也不写入工程或日志。AI 支持直接插入、替换润色与删除行，应用前会展示改动 Diff 且随时可 Ctrl+Z 撤销；未配置、停用或调用失败时自动使用离线规则。</div>
              </div>
            </div>
            <div class="settings-pane" data-pane="voice">${MW.Preferences.voicePaneHTML()}</div>
            <div class="settings-pane" data-pane="engine">
              <div class="kv-table"><table>
                <tr><td>内核</td><td>Rust ${MW.S.server ? 'v' + MW.S.server.version : ''} · 本地 HTTP</td></tr>
                <tr><td>接口</td><td class="mono">${location.origin || 'http://127.0.0.1:8787'} /api</td></tr>
                <tr><td>工程目录</td><td class="mono">${esc((MW.S.server && MW.S.server.projectsDir) || 'projects')}</td></tr>
                <tr><td>当前来源</td><td>${MW.S.source ? '回声工坊 .rgpj · ' + esc(MW.S.source.episode) : '内置示例'}</td></tr>
                <tr><td>编译器</td><td class="mono">moworkshop ${MW.S.server ? MW.S.server.version : esc(MW.PRODUCT_VERSION)}</td></tr>
              </table></div>
              <div class="section-label">MCP 接入<span class="line"></span></div>
              <div class="preview-box"><pre>{
    "mcpServers": {
      "moworkshop": {
        "command": "moworkshop",
        "args": ["mcp", "--url", "${location.origin || 'http://127.0.0.1:8787'}"]
      }
    }
  }</pre></div>
              <div class="form-note">外部工具编辑的是工程快照，不会自动改动当前窗口。保留修改请保存为副本，再打开核对。</div>
            </div>
            <div class="settings-pane" data-pane="about">
              <div class="welcome-hero" style="padding:6px 0 0"><div class="mark"><img class="brand-icon" src="assets/moworkshop-echo-m.png" alt="回声工坊：M" draggable="false"></div>
                <h2>回声工坊：M</h2><p>跑团 Replay 工作台 · ${esc(MW.PRODUCT_VERSION)}<br>Rust 内核 · 五种工作模式 · 兼容回声工坊 .rgl / .rgpj</p></div>
              <div class="setting-actions" style="justify-content:center;margin-top:12px"><button class="btn small" type="button" data-open-preview="1">UI 样式预览与导出模式</button>
                <button class="btn small" type="button" id="aboutLogs">运行日志与导出日志</button>
                <button class="btn small primary" type="button" id="aboutCheckUpdate">检查更新</button></div>
              <div class="form-note" id="aboutUpdateState" style="text-align:center;margin-top:8px">当前版本 ${esc(MW.PRODUCT_VERSION)}</div>
              <div class="form-note" style="text-align:center;margin-top:14px">剧本是唯一事实来源；界面只做覆盖层。<br>仅确认写回 .rgpj 时更新原文件，并先备份。</div>
            </div>
          </div>
        </div>`,
        footer: `<span class="tiny">改动即时生效</span><div class="right"><button class="btn primary" data-close="1">完成</button></div>`,
        mount(box) {
          MW.Preferences.mount(box,settings.applyReading,download);
          MW.Preferences.mountVoicePane(box);
          const cmdLang = box.querySelector('#setCommandLang');
          if (cmdLang) cmdLang.onchange = () => { MW.CommandZh?.setLanguage?.(cmdLang.value); };
          cleanupSettings = settings.bindSettings(box, focusPane, fmtAiCtx);
        },
      });
    }




    /** @param {{name:string,copyName:string,revision:string|null}} existing */
    async function resolveSaveConflict(existing) {
      const warning=existing.revision
        ? '覆盖前会把旧版本先留成一个恢复点，随后替换同名工程的全部剧本。'
        : '旧版文件夹或无法读取的工程不支持覆盖，请保存为副本。';
      const choice=await MW.native.projectConflict(
        `「${existing.name}」已存在。\n保存为「${existing.copyName}」可保留原工程。\n${warning}`, !!existing.revision);
      if(choice==='copy')return {request:{fork:true}};
      if(choice!=='overwrite'||!existing.revision)return null;
      let backup;
      try{backup=await MW.Recovery?.backupStoredProject?.(existing.name,'before-overwrite');}catch(e){backup={ok:false,error:e?.message||String(e)};}
      if(!backup?.ok){
        const why=backup?.error||backup?.failed?.map(x=>x.error).filter(Boolean)[0]||'本机恢复点暂不可用';
        if(!await MW.native.confirm('覆盖前的恢复点没有完全保存成功：'+why+'\n\n旧版本可能无法从恢复点找回。仍要继续覆盖吗？','覆盖前提醒'))return null;
      }
      return {request:{overwrite:true,overwriteRevision:existing.revision},guarded:!!backup?.ok};
    }

    async function openProject() {
      if(MW.Atelier.practicing)return MW.Atelier.finish();
      let projects = [],books=[];
      try { const r = await MW.api.projects(); projects = r.projects || []; books=r.rgpj||[]; } catch (e) { MW.toast(e.message,'warn'); }
      open({
        title: MW.Home.active?'打开项目':'工程', eyebrow: 'Project', size: 'wide',
        sub: '保存为本地 projects 目录下的 .emprojects 单文件；打开不会写回 .rgpj；删除或覆盖本地工程前会自动留本机恢复点。',
        body: `<div class="form-grid">
          <div class="field"><label>工程名</label><input class="input" id="projName" value="${esc(MW.S.doc?.meta.name||'')}"></div>
          <div class="field"><label>操作</label><div class="row gap-6"><button class="btn small ghost" id="projSave">保存</button><button class="btn small ghost" id="projSaveAs">另存为</button><button class="btn small ghost" id="projNew">新建工程</button><button class="btn small ghost" id="projSample">练习稿</button></div></div>
        </div>
        ${books.length?`<div class="section-label">多集工程 · ${books.length}<span class="line"></span></div>
        <div class="project-list smart-books">${books.map(p=>`<button class="btn ghost" data-book="${esc(p.path)}"><span>${esc(p.file)}</span>选择剧集</button>`).join('')}</div>`:''}
        <div class="section-label">本地工程<span class="line"></span></div>
        <div class="project-list">${projects.map((p) => `<div class="project-row" data-name="${esc(p.name)}">
          <div class="pr-cover"></div><div><div class="pr-name">${esc(p.title)}</div><div class="pr-meta">${esc(p.file || p.name)}${p.format === 'legacy' ? ' · 旧版文件夹' : ''} · ${p.updated ? new Date(p.updated * 1000).toLocaleDateString() : ''}</div></div>
          <button class="btn small ghost pr-open">打开</button><button class="icon-btn" data-del="${esc(p.name)}"><svg><use href="#i-trash"/></svg></button></div>`).join('') || '<div class="empty">还没有保存过工程</div>'}</div>`,
        footer: `<button class="btn small ghost" id="projOpenRgpj"><svg><use href="#i-folder"/></svg>打开工程文件</button>${((MW.currentEpisode && MW.currentEpisode()) || MW.S.source?.episode)?'<button class="btn small" id="projEpisodes">切换剧集 · '+esc((MW.currentEpisode && MW.currentEpisode()) || MW.S.source.episode)+'</button>':''}<div class="right"><button class="btn ghost" data-close="1">关闭</button></div>`,
        mount(box) {
          if(MW.Home.active)box.querySelector('#projName').closest('.form-grid').remove();
          box.querySelectorAll('[data-book]').forEach(b=>b.onclick=()=>openRgpj(b.dataset.book));
          const saveAs=async(value,copy=false)=>{
            const name=value?.trim();if(!name)return;
            const old=MW.S.doc.meta.name;
            try{
              const action=copy?'copy':name!==old?'rename':undefined;
              if(!await MW.saveProject(false,action?name:'',{action}))return;
              close();
            }catch{ /* 保存错误由统一入口显示，失败前不改当前稿。 */ }
          };
          if(!MW.Home.active){
          box.querySelector('#projSave').onclick=()=>saveAs(box.querySelector('#projName').value);
          box.querySelector('#projSaveAs').onclick=async()=>saveAs(await MW.native.prompt('另存为工程名',MW.S.doc.meta.name+' 副本','另存为工程'),true);
          box.querySelector('#projNew').onclick = () => { close(); openNewProject(); };
          box.querySelector('#projSample').onclick = async () => {
            return MW.Atelier.practiceStart();
          };
          }
          box.querySelectorAll('[data-name]').forEach((row) => row.onclick = async () => {
            close(); await MW.loadProject(row.dataset.name);
          });
          box.querySelectorAll('[data-del]').forEach((btn) => btn.onclick = async (e) => {
            e.stopPropagation();
            const target=btn.dataset.del;
            if(!await MW.native.confirm('确认删除本机工程「'+target+'」？删除前会先在本机恢复点留一份旧工程，稍后可从首页「恢复点」找回；原 .rgpj 不会删除。','删除本机工程'))return;
            let backup=null;
            try{backup=await MW.Recovery?.backupStoredProject?.(target,'before-delete');}catch(err){backup={ok:false,error:err?.message||String(err)};}
            if(!backup?.ok){
              const why=backup?.error||backup?.failed?.map(x=>x.error).filter(Boolean)[0]||'本机恢复点暂不可用';
              if(!await MW.native.confirm('删除前的恢复点没有完全保存成功：'+why+'\n\n旧工程删除后将无法从恢复点找回。仍要继续删除吗？','删除前提醒'))return;
            }
            try{
              await MW.api.deleteProject(target);close();openProject();
              MW.toast(backup?.ok?'已删除；旧工程已留作恢复点，可在首页「恢复点」找回':'已删除','ok',5200);
            }catch(err){MW.toast('未能删除：'+err.message,'err');}
          });
          box.querySelector('#projEpisodes')?.addEventListener('click',()=>{close();openEpisodes();});
          box.querySelector('#projOpenRgpj').onclick = () => { close(); openRgpj(); };
        },
      });
    }


    return { logTask, ansi, openConsole, openSettings, resolveSaveConflict, openProject };
  }

  MW.Features.Dialogs.createSettingsDialogs = createSettingsDialogs;
})();
