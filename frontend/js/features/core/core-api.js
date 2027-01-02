/* Layer: feature (core)
 * Responsibility: HTTP/API transport, preview compilation request, document export (`exportDoc`), and asset URL/wildcard helpers.
 * Depends on: injected ctx from core.js controller.
 * Exposes: MW.Features.Core.createCoreApi(ctx) -> { baseURL, timingInput, projectContext, compileForPreview, exportDoc, API }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Core = MW.Features.Core || {};

  function createCoreApi(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, S, esc, editorStamp, lines, parseLine } = ctx;

    function baseURL() {
      if (location.protocol === 'file:') return localStorage.getItem('mw.api') || 'http://127.0.0.1:8787';
      return '';
    }
    // 演出台的「示例画面」只是临时换上来看的：这时候绝不能把示例当成用户的工程存盘或导出
    const WRITE_API = /^\/api\/(voice\/edit|pr\/handoff|project\/(save|pack|delete|backups|episodes)|rgpj\/save|export|import|rename|remap|fix|video-to-mp4|movie|encode|frame-manifest|perf\/rename-video|perf\/detach-video|perf\/video-key|media\/file-rename)\b/;
    const http = MW.Infra.createHttp({
      baseURL,
      guard(path) {
        if (MW.Atelier?.practicing && /^\/api\/(?:rgpj\/(?:save|open|episodes)|episodes|project\/(?:delete|load|episodes)|workshop\/(?:publish|apply|delete)|perf\/(?:save|delete))/.test(path)) throw Error('当前是练习副本，先结束练习并另存后再执行');
        if (S.ui.previewDoc && WRITE_API.test(path)) {
          const err = new Error('正在看示例画面，不能保存或导出。先切回「我的画面」');
          err.status = 409;
          throw err;
        }
      },
    });
    const request = (path, body, timeout) => {
      const started = performance.now();
      body=MW.EditWorkspace?.transport(path,body)||body;
      return http.request(path, body, timeout).then(r=>{if(r?.doc)MW.EditWorkspace?.restore(r.doc);return r;}).then(
        (r) => {
          const ms = performance.now() - started;
          if (ms > 5000 && !/^\/api\/(?:logs|movie|encode)\b/.test(String(path || ''))) {
            MW.Log?.warn('api', `接口响应较慢：${String(path || '').split('?')[0]} ${Math.round(ms)}ms`);
          }
          return r;
        },
        (e) => {
          if (e?.payload?.error?.reason !== 'nameOccupied' && !/^\/api\/logs\//.test(String(path || ''))) {
            MW.Log?.error('api', `请求失败：${String(path || '').split('?')[0]}`, {
              status: e?.status || 0,
              message: e?.message || String(e),
            });
          }
          throw e;
        }
      );
    };
    // 回声角色表的 SpeechRate 是合成语音的相对调节量，不是每分钟字数。
    // 普通摸工坊工程仍沿用绝对字速；回声手工定时、配音时长、行覆盖优先。
    MW.echoCast = (doc = S.doc) => doc?.overrides?.global?.echoTiming ?? (doc?.meta?.author === '回声工坊工程' || (doc === S.doc && S.source?.kind === 'rgpj'));
    function timingInput(doc) {
      // 标准导入由内核统一校时，避免打开大工程重复编译。仅保留手改作者后的来源兜底。
      if (doc?.meta?.author === '回声工坊工程' || !MW.echoCast(doc) || !doc.chars) return doc;
      const lines=doc.chars.split('\n'), cols=lines[0].split('\t').map(k=>k.trim());
      const rate=cols.indexOf('SpeechRate'), name=cols.indexOf('Name');
      if(rate<0||name<0)return doc;
      const changed=new Set();
      for(let i=1;i<lines.length;i++){
        const row=lines[i].split('\t');if(!(Number(row[rate])>0))continue;
        changed.add(row[name]);row[rate]='0';lines[i]=row.join('\t');
      }
      if(!changed.size)return doc;
      const affected=doc.rgl.split('\n').some((raw,i)=>{
        if(!/^\s*\[/.test(raw)||/;\s*\*\s*\d/.test(raw))return false;
        const ov=doc.overrides?.lines?.[i+1];if(ov?.duration||ov?.textSpeed)return false;
        const p=parseLine(raw);return changed.has(p.speakers?.at(-1)?.name);
      });
      return affected?{...doc,chars:lines.join('\n')}:doc;
    }
    const movieOptions=(doc, data={})=>({
      ...data,
      doc:MW.SoundMagic.compatible(timingInput(doc),true),
      ...MW.Preferences.rules(),
      biaSize:MW.Preferences.current.biaSize,
      heartGap:MW.Preferences.current.heartGap,
      biaFont:MW.Preferences.current.biaFont,
      heartPic:MW.Preferences.current.heartPic,
      heartShape:MW.Preferences.current.heartShape,
    });
    // 来源由打开接口签发。仅传工作稿和目录，不在浏览器组装第二套工程。
    /** @returns {{episode:string,episodes:string[],projectName?:string,portablePath?:string,originPath?:string}} */
    function projectContext(){
      const extra={episode:MW.currentEpisode(),episodes:S.episodes||[]};
      const b=S.localBundle;
      if(b?.portable)extra.portablePath=b.path;
      else if(b?.name)extra.projectName=b.name;
      else if(S.source?.kind==='rgpj'&&S.source.path)extra.originPath=S.source.path;
      return extra;
    }
    const exportRaw=(doc,format,compat,forceSplitClip,tracks,extra)=>request('/api/export',{doc,format,compat:!!compat,forceSplitClip:!!forceSplitClip,source:S.source?.path||S.mediaSource||'',...(format==='rgpj'&&doc===S.doc?projectContext():{}),...(Array.isArray(tracks)?{tracks}:{}),...(extra&&typeof extra==='object'?extra:{}),...MW.Preferences.rules()},30000);
    async function compileForPreview(doc,previewOptions){
      // 新服务解析原稿。旧服务仅在编译副本中拆出声音头，刷新时还原。
      const adjusted=S.ui.previewDoc?doc:timingInput(doc);
      const editor=editorStamp(doc,previewOptions);
      const [r,preview]=await Promise.all([request('/api/compile',{doc:MW.SoundMagic.compatible(doc,true),...MW.Preferences.rules(),editor,preview:adjusted===doc&&!S.ui.previewDoc?previewOptions:undefined},30000),adjusted!==doc&&exportRaw(MW.SoundMagic.compatible(adjusted),'json')]);
      if(editor?.key&&editor.key===st.live?.key){
        st.live.claim=false;
        // 确认只属于这次回写。撤销后 AI 可以再次写入完全相同的内容（版本指纹也相同）。
        if(st.live.ack===editor.ack)st.live.ack=null;
      }
      if(preview){r.timeline=JSON.parse(preview.content).timeline;r.summary.stats=r.timeline.stats;}
      return r;
    }
    async function exportDoc(doc,format,compat,forceSplitClip,tracks){
      const extra=arguments[5]&&typeof arguments[5]==='object'?arguments[5]:null;
      const adjusted=/^(srt|csv|manifest|xml|premiere|json)$/.test(format)?MW.SoundMagic.compatible(timingInput(doc)):doc;
      if(adjusted===doc||format!=='json')return exportRaw(adjusted,format,compat,forceSplitClip,tracks,extra);
      const [source,proof]=await Promise.all([exportRaw(doc,format,compat,forceSplitClip,tracks,extra),exportRaw(adjusted,format,compat,forceSplitClip,tracks,extra)]);
      const obj=JSON.parse(source.content);obj.timeline=JSON.parse(proof.content).timeline;
      source.content=JSON.stringify(obj,null,2);source.bytes=new TextEncoder().encode(source.content).length;source.stats=obj.timeline.stats;
      return source;
    }
    const API = (MW.api = {
      health: () => request('/api/health', undefined, 5000),
      voiceStatus: () => request('/api/voice/status', undefined, 5000),
      voiceAliyunPreview: (payload) => request('/api/voice/aliyun-preview', payload, 60000),
      bootstrap: async () => {
        const early=window.__mwEarlyBoot;delete window.__mwEarlyBoot;
        const data=await early;
        const r=data?.ok && data.doc?data:await request('/api/bootstrap');
        MW.EditWorkspace?.restore(r.doc);
        const doc=MW.SoundMagic.restore(r.doc);MW.EditWorkspace?.bindCopy(doc,r.doc);
        return {...r,doc};
      },
      compile: compileForPreview,
      inspectName: name => request('/api/project/save',{name,action:'inspect'}),
      save: (name, doc, mediaSource, extra = {}) => request('/api/project/save', { name, doc, mediaSource, ...extra }, 30000),
      load: (name, episode, readOnly = false) => request('/api/project/load?name=' + encodeURIComponent(name) + (episode ? '&episode=' + encodeURIComponent(episode) : '') + (readOnly ? '&readOnly=1' : ''), undefined, 15000),
      loadEpisode: (b,ep,readOnly=false) => b.portable ? API.rgpjOpen(b.path,ep,false,readOnly) : API.load(b.name,ep,readOnly),
      projectEpisodes: (action, data = {}) => request('/api/project/episodes', { action, name: S.localBundle?.name || '', ...data }, 60000),
      projects: () => request('/api/projects'),
      deleteProject: name=>request('/api/project/delete',{name}),
      exportDoc,
      voiceEdit: payload => request('/api/voice/edit',payload,120000),
      prHandoff: payload => request('/api/pr/handoff',payload,600000),
      exportSave: (payload) => request('/api/export/save', payload, 60000),
      rename: (doc, kind, old, newName, opts) => request('/api/rename', {
        doc, kind, old, new: newName,
        mediaType: (opts && opts.mediaType) || '', charName: (opts && opts.charName) || '',
      }, 20000),
      snippets: (before, after) => request('/api/snippets', { before, after }, 8000),
      importEcho: (payload) => request('/api/import', { kind: 'echo', ...payload }, 20000),
      importLog: (text, format) => request('/api/import', { kind: 'log', text, format: format || 'auto' }, 20000),
      importXlsx: (b64) => request('/api/import', { kind: 'xlsx', data: b64 }, 30000),
      workshopList: (workshopPath) => request('/api/workshop/list', { workshopPath: workshopPath ?? (MW.Preferences?.current?.workshopPath || '') }, 15000),
      workshopPublish: (name, doc, meta) => request('/api/workshop/publish', { name, doc, meta }, 20000),
      workshopApply: (id, workshopPath) => request('/api/workshop/apply', { id, workshopPath: workshopPath ?? (MW.Preferences?.current?.workshopPath || '') }, 15000),
      workshopDelete: (id) => request('/api/workshop/delete', { id }, 15000),
      remap: (oldRgl, newRgl, overrides) => request('/api/remap', { oldRgl, newRgl, overrides }, 15000),
      assistant: (message, doc, line) => request('/api/assistant', { message, doc, line }, 20000),
      mcp: (payload, timeout = 20000) => request('/api/mcp', payload, timeout),
      rgpjOpen: (path, episode, inspectOnly=false, readOnly=false) => request('/api/rgpj/open', { path, episode, inspectOnly, readOnly:!!readOnly }, 60000),
      logClient: (entries) => request('/api/logs/client', { entries }, 8000),
      logRead: (tail=1000) => request('/api/logs/read', { tail }, 15000),
      logExport: (uiText, meta) => request('/api/logs/export', { uiText, meta }, 30000),
      projectOpenBytes: (filename, data, episode, inspectOnly=false) => request('/api/project/open-bytes', { filename, data, episode, inspectOnly }, 60000),
      rgpjSave: (doc, episode) => request('/api/rgpj/save', { doc, episode, path:S.source?.path||'',createOnly:!!S.source?.draft }, 60000),
      rgpjEpisodes: (action, data={}) => request('/api/rgpj/episodes', { action, path:S.source?.path||'', ...data }, 60000),
      episodes: () => request('/api/episodes', undefined, 10000),
      movie: (action, data) => request('/api/movie', typeof data==='string' ? {action,id:data} : {
        action, source:S.source?.path, options:movieOptions(S.doc, data)
      }, 60000).then(r=>r.job),
      movieDoc: (action, doc, data={}, source=S.source?.path) => request('/api/movie',
        action==='status' || action==='cancel' ? {action,id:data}
          : {action, source:source||undefined, options:movieOptions(doc, data)}, 60000).then(r=>r.job),
      audioEnvelope: (path, fps = 30, tick = 1) => request('/api/audio/envelope', { path, fps, tick }, 20000),
      audioProbe: (path) => request('/api/audio/probe', { path }, 15000),
      audioConvert: (path, format = 'wav') => request('/api/audio/convert', { path, format }, 60000),
      assetFrames: (path) => request('/api/asset/frames', { path }, 15000),
      dialogPick: (opts) => request('/api/dialog/pick', opts || {}, 120000),
      fsList: (dir, kind = 'any', showHidden = false) => request('/api/fs/list', { dir: dir || '', kind, showHidden: !!showHidden }, 15000),
      fsPreview: (path) => request('/api/fs/preview', { path }, 30000),
      ffmpeg: (probe = false) => request(probe ? '/api/ffmpeg?probe=1' : '/api/ffmpeg', undefined, 15000),
      media: () => request('/api/media', undefined, 15000),
      relink: (doc,options,onlyPaths) => request('/api/media/relink', {doc,source:S.source?.path||S.mediaSource,options,onlyPaths}, 90000),
      mediaCheck: () => request('/api/media/check', undefined, 15000),
      mediaScan: (dir, names) => request('/api/media/scan?dir=' + encodeURIComponent(dir) + '&names=' + encodeURIComponent((names || []).join('|')), undefined, 30000),
      projectPack: (doc) => request('/api/project/pack', { doc, ...(doc===S.doc?projectContext():{}) }, 240000),
      projectBackups: (name) => request('/api/project/backups', { name, action: 'list' }, 20000),
      projectRestoreBackup: (name, id, asName = '') => request('/api/project/backups', { name, id, asName, action: 'restore' }, 60000),
      convertMP4: (webmB64) => request('/api/video-to-mp4', { webm: webmB64 }, 120000),
      // 演出台：效果目录、剧本行生成 / 解析、预设与指令的存取、视频时长探测——规则都在内核
      perfCatalog: (() => {
        let inflight = null;
        return (force = false) => {
          if (!force && S.perfCatalog?.effects?.length) return Promise.resolve(S.perfCatalog);
          if (!force && inflight) return inflight;
          const early = !force ? window.__mwEarlyCatalog : null;
          if (early) window.__mwEarlyCatalog = null;
          const p = (early
            ? early.then((res) => (res && res.ok ? res.json() : request('/api/perf/catalog', undefined, 15000)))
                .catch(() => request('/api/perf/catalog', undefined, 15000))
            : request('/api/perf/catalog', undefined, 15000)
          ).then((r) => {
            if (r?.effects?.length) S.perfCatalog = r;
            return r;
          }).finally(() => { if (inflight === p) inflight = null; });
          inflight = p;
          return p;
        };
      })(),
      perfRender: (id, params) => request('/api/perf/render', { id, params }, 8000),
      perfParse: (lines) => request('/api/perf/parse', { lines }, 8000),
      perfSave: (item) => request('/api/perf/save', { item }, 8000).then((r) => { S.perfCatalog = null; return r; }),
      perfDelete: (id) => request('/api/perf/delete', { id }, 8000).then((r) => { S.perfCatalog = null; return r; }),
      perfProbe: (path, fps) => request('/api/perf/probe', { path, fps }, 20000),
      perfVideos: () => request('/api/perf/videos', undefined, 15000),
      videoRename: (path, newName) => request('/api/perf/rename-video', { path, newName }, 15000),
      videoDetach: (path, rgl) => request('/api/perf/detach-video', { path, rgl }, 15000),
      videoKeySet: (path, superkey) => request('/api/perf/video-key', { path, superkey }, 15000),
      // 专业素材库只有明确改名才动文件；移除素材只改定义。
      assetFileRename: (path, newName) => request('/api/media/file-rename', { path, newName }, 15000),
      sample: () => request('/api/sample', undefined, 15000),
    });

    /** 回声内置逻辑关键字（非磁盘文件）；含通配符序列判断与首帧异步解析。 */
    MW.BUILTIN_MEDIA = new Set(['black', 'white', 'greenscreen', 'notetext', 'empty', 'none', 'na']);
    MW.isBuiltinMedia = (key) => {
      const raw = String(key == null ? '' : key).trim();
      if (!raw) return true;
      if (/^prop:/i.test(raw)) return true;
      return MW.BUILTIN_MEDIA.has(raw.toLowerCase());
    };
    MW.hasWildcard = (key) => {
      const k = String(key || '').trim();
      if (!k) return false;
      const fname = k.split(/[\\/]/).pop() || k;
      return fname.includes('*') || fname.includes('?') || (fname.includes('[') && fname.includes(']'));
    };

    const wcFirstFrameCache = new Map();
    MW.firstFrameURL = async (key) => {
      const raw = String(key || '').trim();
      if (!raw || MW.isBuiltinMedia(raw)) return '';
      if (!MW.hasWildcard(raw)) return MW.assetURL(raw);
      const cacheKey = `${S.source?.path || ''}::${raw}`;
      if (wcFirstFrameCache.has(cacheKey)) return wcFirstFrameCache.get(cacheKey);
      const p = (async () => {
        try {
          const r = await API.assetFrames(raw);
          const first = Array.isArray(r?.frames) && r.frames.length ? r.frames[0] : '';
          return first ? MW.assetURL(first) : '';
        } catch {
          return '';
        }
      })();
      wcFirstFrameCache.set(cacheKey, p);
      return p;
    };
    MW.hydrateWildcardImgs = (root) => {
      if (!root || !root.querySelectorAll) return;
      root.querySelectorAll('img[data-wildcard-src]').forEach((img) => {
        const raw = img.dataset.wildcardSrc;
        if (!raw) return;
        MW.firstFrameURL(raw).then((url) => {
          if (url && img.isConnected && img.dataset.wildcardSrc === raw) {
            img.style.display = '';
            img.src = url;
          }
        });
      });
    };
    MW.imgAttrs = (key, cls, extra = '') => {
      const raw = String(key || '').trim();
      if (!raw || MW.isBuiltinMedia(raw)) return '';
      if (MW.hasWildcard(raw)) {
        return `<img class="${cls || ''}" data-wildcard-src="${esc(raw)}" alt="" ${extra}>`;
      }
      return `<img class="${cls || ''}" src="${esc(MW.assetURL(raw))}" alt="" ${extra}>`;
    };

    /** 素材地址：绝对路径 / @/ / ./ 相对路径统一走本地只读通道；内置逻辑键返回空 */
    MW.assetURL = (key) => {
      if (!key) return '';
      let k = String(key).trim();
      if (!k || MW.isBuiltinMedia(k)) return '';
      // 程序化背景、内置配乐/音效与内置音色不是磁盘图片，不能拼成 portraits/*.png。
      if (/^(?:bg|bgm|sfx|tone):/i.test(k)) return /^(?:bgm|sfx):/i.test(k) ? (MW.builtinAudioURL?.(k) || '') : '';
      if (/^(?:音乐_|音效_)/.test(k)) return MW.builtinAudioURL?.(k) || '';
      if (/^char:/i.test(k)) { k = k.slice(5); if (k === 'bai' || k === 'hei') k += '-normal'; }
      // 「读取剧集」也会暂时让服务登记另一本工程，正在排练的 @/ 素材仍应来自当前工程。
      if(k.startsWith('@/') && S.source?.path){
        const file = S.source.path.replace(/\\/g,'/');
        if(file.includes('/'))k=file.slice(0,file.lastIndexOf('/')+1)+k.slice(2);
      }
      if (/^(https?:|data:|blob:)/i.test(k)) return k;
      if (/^[A-Za-z]:[\\/]/.test(k) || k.startsWith('/') || k.startsWith('@/') || /^\.[\\/]/.test(k)) {
        return '/api/asset?path=' + encodeURIComponent(k.replace(/\\/g, '/'));
      }
      // 字体文件同样是可读素材：相对路径的 .otf/.ttf(.woff2) 必须走本地素材通道，
      // 否则会被误拼成 assets/portraits/*.png 导致 FontFace 加载失败、预览字体不一致。
      if (/\.(png|jpe?g|webp|gif|bmp|wav|mp3|ogg|m4a|flac|aac|opus|wma|aiff|aif|m4b|mp4|webm|mov|otf|ttf|woff2?)$/i.test(k)) return '/api/asset?path=' + encodeURIComponent(k.replace(/\\/g, '/'));
      return 'assets/portraits/' + k + '.png';
    };
    MW.isFilePath = (key) => {
      const k = String(key || '').trim();
      if (!k || MW.isBuiltinMedia(k)) return false;
      return /^[A-Za-z]:[\\/]/.test(k) || k.startsWith('@/') || /^\.[\\/]/.test(k);
    };


    return { request, baseURL, timingInput, projectContext, compileForPreview, exportDoc, API };
  }

  MW.Features.Core.createCoreApi = createCoreApi;
})();
