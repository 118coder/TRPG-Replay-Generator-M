/* Layer: feature (library)
 * Responsibility: Inspector HTML builders for project, video, replay, dialogue content, fade track, effects, audio, and more panel.
 * Depends on: injected ctx from panels.js controller.
 * Exposes: MW.Features.Library.createInspRender(ctx) -> { renderInspector, projectHTML, videoHTML, setVideoParams, replayEditor, changeReplay, contentHTML, methodOptions, fadeTrack, fxHTML, audioInspHTML, moreHTML, fxAmount, fxName, fxIcon }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Library = MW.Features.Library || {};

  function createInspRender(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const { st, esc, assetPath, audios, bgs, bubbles, musics, $, $$ } = ctx;

    function renderInspector() {
      if (!MW.S.doc || MW.S.mode!=='pro') return;
      const active = document.activeElement;
      const curLine = MW.S.selection.line;
      if (active && $('#inspBody').contains(active) && ['INPUT', 'TEXTAREA'].includes(active.tagName) && curLine === st.lastInspLine) {
        // 正在编辑当前同一行就不重绘，避免光标丢失；切到别的行时仍刷新显示
        return;
      }
      st.lastInspLine = curLine;
      const line = curLine;
      const body = $('#inspBody');
      if (body && body.style.overflowAnchor !== 'none') body.style.overflowAnchor = 'none';
      const kind = $('#inspKind'), title = $('#inspTitle');
      const tabs = $('#inspTabs');
      if (!line) {
        kind.textContent = '工程';
        title.textContent = MW.S.doc.meta.name || '未命名工程';
        title.title = title.textContent;
        tabs.hidden = true;
        const projHtml = projectHTML();
        const y0 = body.scrollTop;
        if (body._lastInspHtml !== projHtml) { body.innerHTML = projHtml; body._lastInspHtml = projHtml; body.scrollTop = y0; }
        const footHtml = `<button class="btn small ghost" data-act="save"><svg><use href="#i-save"/></svg>保存</button>
          <button class="btn small ghost" data-act="open-rgpj"><svg><use href="#i-folder"/></svg>打开工程</button>
          <button class="btn small primary" data-act="export" style="margin-left:auto">导出</button>`;
        const footEl = $('#inspFoot');
        if (footEl && footEl._lastInspFootHtml !== footHtml) { footEl.innerHTML = footHtml; footEl._lastInspFootHtml = footHtml; }
        $$('#inspTabs .insp-tab').forEach((b) => b.classList.toggle('active', b.dataset.itab === MW.S.ui.inspTab));
        return;
      }
      const raw = MW.getLine(line);
      const p = MW.parseLine(raw);
      const seg = MW.segmentOfLine(line);
      const diag = MW.diagFor(line);
      kind.textContent = p.type === 'dialog' ? '台词' : p.type === 'place' ? (p.what === 'background' ? '背景' : p.what === 'animation' ? '立绘' : '气泡') : p.type === 'fx' ? '演出' : p.type === 'command' ? '命令' : p.type === 'comment' ? '注释' : '行';
      title.textContent = seg ? seg.label : `第 ${line} 行`;
      title.title = title.textContent;
      tabs.hidden = false;
      $$('#inspTabs .insp-tab').forEach((b) => b.classList.toggle('active', b.dataset.itab === MW.S.ui.inspTab));
      const tab = MW.S.ui.inspTab;
      let nextHtml = '';
      if (tab === 'content') nextHtml = contentHTML(line, raw, p, seg, diag);
      else if (tab === 'fx') nextHtml = fxHTML(line, raw, p, seg);
      else if (tab === 'audio') nextHtml = audioInspHTML(line, p, seg);
      else nextHtml = moreHTML(line, raw, p, seg);
      // HTML 未变不重写 innerHTML（保住滚动、输入焦点、下拉展开）；有变也保留原 scrollTop 不跳顶
      // overflow-anchor: none 下同元素 innerHTML 替换原生保留 scrollTop；不在这里读/写 scrollTop 避免强排
      if (body._lastInspHtml !== nextHtml) { body.innerHTML = nextHtml; body._lastInspHtml = nextHtml; }
      const section = MW.Timeline?.selectedSection?.(line);
      const footHtml = `<button class="btn small ghost" data-act="reset">${section?.startsWith('小节') ? '还原小节' : '重置调整'}</button>
        <button class="btn small ghost" data-act="duplicate">复制</button>
        <button class="btn small ghost danger" data-act="delete" style="margin-left:auto">${section ? (section.startsWith('大节') ? '删整段' : '删小节') : '删除'}</button>`;
      const footEl = $('#inspFoot');
      if (footEl && footEl._lastInspFootHtml !== footHtml) { footEl.innerHTML = footHtml; footEl._lastInspFootHtml = footHtml; }
      const bub = (seg && seg.scene.bubbles && seg.scene.bubbles[0]) || null;
      const quote = body.querySelector('[data-role="dlgtext"]');
      if (quote && seg && bub) quote.dataset.bubble = bub.media;
    }

    function projectHTML() {
      const st = MW.S.summary.stats;
      const seg = MW.segAt(MW.S.time) || (MW.S.tl && MW.S.tl.segments.find((s) => s.frames > 0));
      const coverKey = seg && seg.scene.background ? seg.scene.background.key : '';
      const realCover = coverKey && (MW.isFilePath(coverKey) || /\.(png|jpe?g|webp)$/i.test(coverKey));
      const cover = realCover
        ? `<img src="${esc(MW.assetURL(coverKey))}" loading="lazy" alt="" style="width:100%;height:100%;object-fit:cover">`
        : coverKey ? `<canvas data-cover="${esc(coverKey)}" width="320" height="180"></canvas>` : '';
      const src = MW.S.source;
      return `<div class="project-card">
        <div class="cover">${cover}</div>
        <div class="pn">${esc(MW.S.doc.meta.name)}</div>
        <div class="pd">${esc(MW.S.doc.meta.describe || '把跑团日志变成有画面的视频。')}</div>
        <div class="stat-grid">
          <div class="stat-cell"><div class="k">时长</div><div class="v">${MW.fmtTime(st.totalFrames, MW.S.tl ? MW.S.tl.fps : 30)}</div></div>
          <div class="stat-cell"><div class="k">台词</div><div class="v">${st.dialogueCount}<small>句</small></div></div>
          <div class="stat-cell"><div class="k">行数</div><div class="v">${st.lines}</div></div>
          <div class="stat-cell"><div class="k">角色</div><div class="v">${st.characters}</div></div>
        </div>
      </div>
      <div class="insp-sec" style="margin-top:12px"><div class="insp-sec-head"><span class="t">工程</span></div>
        <div class="field"><label>名称</label><input class="input" data-bind="meta.name" value="${esc(MW.S.doc.meta.name)}"></div>
        <div class="field-row" style="margin-top:8px">
          <div class="field"><label>宽</label><input class="input" data-bind="config.width" value="${MW.S.doc.config.width}"></div>
          <div class="field"><label>高</label><input class="input" data-bind="config.height" value="${MW.S.doc.config.height}"></div>
        </div>
        <div class="field-row" style="margin-top:8px">
          <div class="field"><label>帧率</label><input class="input" data-bind="config.frameRate" value="${MW.S.doc.config.frameRate}"></div>
          <div class="field"><label>风格</label><select class="select" data-bind="meta.look">${((MW.S.catalog && MW.S.catalog.looks) || []).map((l) => `<option value="${l.id}" ${l.id === MW.S.doc.meta.look ? 'selected' : ''}>${esc(l.name)}</option>`).join('')}</select></div>
        </div>
        ${src ? `<div class="insp-sec" style="margin-top:14px"><div class="insp-sec-head"><span class="t">来源</span></div>
          <div class="kv-table"><table><tr><td>格式</td><td>回声工坊 .rgpj</td></tr>
          <tr><td>文件</td><td class="mono ellipsis" title="${esc(src.path)}">${esc(src.path)}</td></tr>
          <tr><td>剧集</td><td>${esc(src.episode)}（共 ${src.episodes.length} 集）</td></tr></table></div>
          <button class="btn small ghost" data-act="episodes" style="margin-top:8px;width:100%"><svg><use href="#i-book"/></svg>切换剧集</button></div>` : ''}
      </div>
      <div class="insp-sec"><div class="insp-sec-head"><span class="t">节奏</span></div>
        <div class="toggle-row"><div><div class="t">字幕烧录</div><div class="d">把台词烧进画面底部</div></div><div class="toggle ${MW.S.view.subtitles ? 'on' : ''}" data-act="toggle-subtitles"></div></div>
        <div class="toggle-row"><div><div class="t">安全区</div><div class="d">显示 90% / 80% 构图框</div></div><div class="toggle ${MW.S.view.safe ? 'on' : ''}" data-act="toggle-safe"></div></div>
        <div class="toggle-row"><div><div class="t">自动保存</div><div class="d">改动后 1.6 秒写入 projects</div></div><div class="toggle ${localStorage.getItem('mw.autosave') !== 'off' ? 'on' : ''}" data-act="toggle-autosave"></div></div>
      </div>`;
    }

    function videoHTML(cue,raw) {
      const p=cue.params, fps=MW.S.tl.fps;
      const locked=MW.TrackState.isLocked(cue.track);
      const mode=({bg:'背景视频',insert:'画中画',play:'整屏视频'})[p.mode] || '视频';
      const input=(k,name,v,min,max,step='any')=>`<label class="field">${name}<input class="input" type="number" min="${min}" max="${max}" step="${step}" data-video-field="${k}" value="${esc(String(v))}"></label>`;
      const key=p.key||'none';
      const keyOpts=[['none','不抠像'],['green','绿幕'],['blue','蓝幕'],['custom','自定义颜色']];
      return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">${mode}</span><span>${cue.frames} 帧</span></div>
        <div class="form-note" title="${esc(p.src)}">${esc(p.src.split(/[\\/]/).pop().replace(/-[a-f0-9]{16}(?=\.)/i,''))}</div>
        ${locked?'<p>轨道已锁定，解锁后可编辑。</p>':''}
        <fieldset class="mw-video-fields" data-video-line="${cue.line}" ${locked?'disabled':''}>
          ${input('dur','时长（秒）',+(cue.frames/fps).toFixed(3),1/fps,36000)}
          ${input('in','入点（秒）',p.in||0,0,36000)}
          ${input('rate','速度（倍）',p.rate||1,.25,4,.05)}
          ${input('volume','音量（%）',p.volume??0,0,100,1)}
          ${input('track','轨道（0 自动）',cue.track,0,64,1)}
          ${p.mode==='insert'?input('scale','大小（倍）',p.scale,.05,4)+input('x','水平位置',p.x,0,1920,1)+input('y','垂直位置',p.y,0,1080,1):''}
          <div class="insp-subsec" data-superkey="${cue.line}">
            <div class="insp-sec-head"><span class="t">超级键 · Ultra Key</span><span class="avg-badge">${key==='none'?'未启用':'已启用'}</span></div>
            <div class="form-note">视频绿幕/蓝幕背景抠除；循环播放可让选中视频在片段内反复播放。</div>
            <div class="field-row">
              <label class="field">循环方式<select class="select" data-video-field="loop"><option value="0" ${p.loop!=='1'&&p.loop!=='2'?'selected':''}>不循环</option><option value="1" ${p.loop==='1'?'selected':''}>从头循环</option><option value="2" ${p.loop==='2'?'selected':''}>倒退循环</option></select></label>
              <label class="field">静音<select class="select" data-video-field="mute"><option value="0" ${p.mute!=='1'?'selected':''}>保留声音</option><option value="1" ${p.mute==='1'?'selected':''}>始终静音</option></select></label>
              <label class="field">抠像方式<select class="select" data-video-field="key">${keyOpts.map(([v,n])=>`<option value="${v}" ${key===v?'selected':''}>${n}</option>`).join('')}</select></label>
            </div>
            <div class="field-row">
              <label class="field">抠像颜色<input class="input" type="color" data-video-field="keycolor" value="${esc(/^#[0-9a-f]{6}$/i.test(p.keycolor||'')?p.keycolor:'#00b140')}"></label>
              ${input('tolerance','容差（0–100）',p.tolerance??35,0,100,1)}
            </div>
            <div class="field-row">
              ${input('softness','柔边（0–100）',p.softness??12,0,100,1)}
              ${input('spill','溢色抑制（0–100）',p.spill??40,0,100,1)}
            </div>
            <div class="field-row">
              ${input('edge','边缘收缩（-100–100）',p.edge??0,-100,100,1)}
              ${input('feather','边缘羽化（0–100）',p.feather??0,0,100,1)}
            </div>
          </div>
          <button class="btn small" data-act="video-trim" title="先在视频片段内点一下，保留播放头之前的部分">裁到播放头</button>
        </fieldset>
        <details><summary>查看指令</summary><textarea class="textarea mono" data-raw-body="raw" ${locked?'readonly':''}>${esc(MW.CommandZh.show(raw))}</textarea></details></div>`;
    }
    /** 更新某一视频行的参数（超级键 / 循环 / 位置等），保留其它参数与顺序。 */
    function setVideoParams(line, patch) {
      const raw = MW.getLine(line), S = MW.ShowSyntax;
      const a = S?.parseInternalLine(raw);
      if (!a || !a.action.startsWith('video.') || a.action === 'video.stop') return false;
      const keys = Object.keys(patch);
      if (!keys.length) return false;
      const out = [], seen = new Set();
      for (const tok of S.splitTop(a.body || '', ',，').map(t => t.trim()).filter(Boolean)) {
        const eq = S.splitEq(tok), k = eq ? eq[0].trim() : '';
        if (k && Object.hasOwn(patch, k)) { out.push(k + '=' + S.quoteVal(patch[k])); seen.add(k); }
        else out.push(tok);
      }
      for (const k of keys) if (!seen.has(k)) out.push(k + '=' + S.quoteVal(patch[k]));
      const next = S.internalLine(a.def, a.target, out.join(','));
      MW.replaceLine(line, next, '调整视频超级键');
      return true;
    }
    MW.setVideoParams = setVideoParams;
    function replayEditor(line,raw,p){
      const dice=p.type==='dice',labels=dice?['检定名称','面数','目标','出目']:['角色或说明','上限','起点','终点'];
      const rows=[];let rest=p.body.trim();
      while(rest){
        const match=rest.match(dice?/^\((.+?),(\d+),(\d+|NA),(\d+)\)/:/^\((.+?),(\d+),(\d+),(-?\d+)\)$/);
        if(!match)break;
        const [,name,max,begin,end]=match;
        rows.push([name,max,begin==='NA'?'':begin,end.startsWith('-')?String(+begin+Number(end)):end]);
        rest=rest.slice(match[0].length).trimStart();if(!rest.startsWith(',')||rest===',')break;
        rest=rest.slice(1).trimStart();
      }
      const locked=MW.TrackState.isLocked(MW.stmtOfLine(line)?.track||0);
      const source=`<details><summary>查看指令</summary><textarea class="textarea mono" data-raw-body="raw" ${locked?'readonly':''}>${esc(MW.CommandZh.show(raw))}</textarea></details>`;
      if(rest||!rows.length)return `<div class="insp-sec">请检查这行的${labels.join('、')}。${source.replace('<details>','<details open>')}</div>`;
      const rule={COC:'出目 ≤ 目标成功',DND:'出目 ≥ 目标成功',ruleless:'只显示出目'}[MW.Preferences.current.diceMode];
      return `<div class="insp-sec replay-editor" data-replay-line="${line}" data-original="${esc(raw)}">
        <div class="insp-sec-head"><span class="t">${dice?'骰子检定':'血量变化'}</span>${dice?'<button class="btn small ghost" data-roll="rules">设置规则</button>':''}</div>
        <div class="form-note">${locked?'轨道已锁定。':dice?rule+'。目标留空则不判定。':'终点比起点低为受伤，高为治疗。'}</div>
        ${rows.map((r,i)=>`<fieldset ${locked?'disabled':''}>${r.map((v,n)=>`<label>${labels[n]}<input class="input" data-value="${n}" value="${esc(v)}" ${n?`type="number" step="1" min="${n===1?1:0}"`:''} ${dice&&n===2?'placeholder="无"':'required'}></label>`).join('')}
        ${rows.length>1?`<button class="btn small ghost" data-roll="remove" aria-label="移除第 ${i+1} 项">移除</button>`:''}</fieldset>`).join('')}
        <p role="status"></p>
        ${dice&&!locked&&rows.length<4?'<button class="btn small" data-roll="add">＋ 增加检定</button>':''}
        ${rows.length>4?'<p class="form-note">只显示前四项，其余仍保留在剧本中。</p>':''}${source}</div>`;
    }
    function changeReplay(el,action){
      const root=el.closest('.replay-editor'),line=Number(root.dataset.replayLine),status=root.querySelector('[role=status]');
      if(action==='rules')return MW.Dialogs.openSettings('replay');
      if(line!==MW.S.selection.line||MW.getLine(line)!==root.dataset.original||MW.TrackState.isLocked(MW.stmtOfLine(line)?.track||0))return renderInspector();
      const type=MW.parseLine(root.dataset.original).type,dice=type==='dice',rows=[];
      const warn=msg=>{status.textContent=msg+'，尚未写入。';};
      for(const row of root.querySelectorAll('fieldset')){
        if(action==='remove'&&row.contains(el))continue;
        const fields=Array.from(row.querySelectorAll('input'));
        if(fields.some(f=>!f.checkValidity()))return warn('请按要求填入非负整数和名称');
        const [name,a,b,c]=fields.map(f=>f.value.trim());
        if(!name||name.includes(',')||name.includes('\n'))return warn('请填写名称，避免英文逗号');
        if(![a,b,c].every(s=>Number.isSafeInteger(+s)))return warn('数值超出范围');
        if(+b>+a||+c>+a)return warn(dice?'目标和出目不能超过面数':'起点和终点不能超过上限');
        if(!dice&&+b===+c)return warn('起点和终点不能相同');
        rows.push(`(${name},${+a},${b===''?'NA':+b},${+c})`);
      }
      if(action==='add'&&rows.length<4)rows.push('(新检定,20,10,12)');
      if(!rows.length)return;
      const next=`<${type}>:${rows.join(',')}`;
      root.dataset.original=next;status.textContent='';
      MW.replaceLine(line,next,dice?'调整检定':'调整血量');
    }
    function contentHTML(line, raw, p, seg, diag) {
      if(p.cmd==='compose'){const c=MW.ShowSyntax?.composeInfo(raw);return `<div class="insp-sec"><b>${esc(c?.name||'')}</b><div class="form-note">演出模板 · ${c?.frames||0} 帧。图层和动作随剧本保存。</div><p>${esc(MW.SceneEngine.describe(raw))}</p><button class="btn primary" data-act="compose">编辑图层和关键帧</button></div>`;}
      const video=MW.S.tl?.cues.find(c=>c.kind==='video' && c.line===line);
      if(video) return videoHTML(video,raw);
      if (p.type === 'dialog') {
        const first = p.speakers[0] || {};
        const info = MW.charInfo(first.name, first.subtype) || {};
        const variants = MW.variantsOf(first.name);
        const bubs = bubbles();
        const ov = MW.getOv(line);
        const autoDur = seg ? Math.round(seg.frames / (MW.S.tl.fps || 30) * 10) / 10 : 0;
        const diagBlock = [...diag.errors, ...diag.warnings].map((e) => `<div class="diag-row ${diag.errors.includes(e) ? '' : 'warn'}" style="margin-top:6px"><span class="diag-msg">${esc(e.message)}</span><span class="dcode">${esc(e.code)}</span></div>`).join('');
        return `<div class="quote-card" style="--sp:${info.color || 'var(--kind-dialog)'}"><div class="who">${esc(first.name)}${first.subtype && first.subtype !== 'default' ? ' · ' + esc(first.subtype) : ''}</div>
          <div class="insp-quote-sub">第 ${line} 行 · ${autoDur}s · ${seg ? MW.fmtTime(seg.start, MW.S.tl.fps) : ''}</div></div>
        <div class="insp-sec"><div class="insp-sec-head"><span class="t">台词</span><span class="tiny" id="inspCharCount">${p.text.length} 字</span></div>
          <div class="text-tools" data-role="richtools" data-line="${line}">
            <button data-rich="b" title="加粗"><b>B</b></button><button data-rich="i" title="斜体"><i>I</i></button><button data-rich="u" title="下划线"><u>U</u></button><button data-rich="x" title="删除线"><s>S</s></button>
            <span class="divider vert"></span>
            <button data-rich="fg:#E8B45A" title="跳色"><span class="insp-rich-fg">A</span></button>
            <button data-rich="fs:44" title="加大字号">A+</button>
            <button data-rich="a" title="清除样式"><svg><use href="#i-eraser"/></svg></button>
            <span class="native">回声标记</span>
          </div>
          <textarea class="textarea" data-role="dlgtext" data-line="${line}" spellcheck="false">${esc(p.text)}</textarea>
          <div class="form-note">可直接用 [b] [i] [fg:#色] [fs:字号]；Enter 换行会写成 ^，与回声工坊一致。</div>
          ${diagBlock}
        </div>
        <div class="insp-sec"><div class="insp-sec-head"><span class="t">说话人</span></div>
          <div class="field-row">
            <div class="field"><select class="select" data-speaker="name">${(() => { const list = MW.uniqueCharNames(); const opts = list.map((n) => `<option ${n === first.name ? 'selected' : ''}>${esc(n)}</option>`); if (first.name && !list.includes(first.name)) opts.unshift(`<option value="${esc(first.name)}" selected>${esc(first.name)}（未登记）</option>`); return opts.join(''); })()}</select></div>
            <div class="field"><select class="select" data-speaker="sub">${variants.map((v) => `<option value="${esc(v)}" ${v === (first.subtype || 'default') ? 'selected' : ''}>${esc(v === 'default' ? '默认' : v)}</option>`).join('')}</select></div>
          </div>
          <div class="field-row" style="margin-top:8px">
            <button class="btn small ghost" data-act="add-portrait" style="height:26px"><svg><use href="#i-image"/></svg>立绘</button>
            <button class="btn small ghost" data-act="copy-line" style="height:26px"><svg><use href="#i-copy"/></svg>复制这句</button>
            <button class="btn small ghost" data-act="char-studio" style="height:26px"><svg><use href="#i-user"/></svg>表情管理</button>
          </div>
        </div>
        ${MW.CharStage && MW.CharStage.posSectionHTML ? MW.CharStage.posSectionHTML(line) : ''}
        <div class="insp-sec"><div class="insp-sec-head"><span class="t">气泡</span><button class="btn small" data-sw-dialog>对话框设计</button></div>
          <select class="select" data-bind="bubble" title="跟随角色面板（当前句是否继承角色默认气泡/语速）"><option value="">跟随角色表${bubs.length ? '' : '（无）'}</option>${bubs.map((b) => `<option value="${esc(b)}" ${ov.bubble === b ? 'selected' : ''}>${esc(b)}</option>`).join('')}</select>
          <div class="field-row" style="margin-top:8px">
            <div class="field"><label>时长</label><input class="input" type="number" min="1" data-bind="duration" value="${ov.duration || ''}" placeholder="${Math.round(autoDur * (MW.S.tl.fps || 30))}"></div>
            <div class="field"><label>语速（字/分）</label><input class="input" type="number" min="60" step="10" data-bind="textSpeed" value="${ov.textSpeed || ''}" placeholder="${Math.round(seg ? (seg.dialogue ? seg.dialogue.speed : 0) : 0) || '自动'}"></div>
          </div>
          <div class="field" style="margin-top:8px"><div class="lab"><span>不透明度</span><span class="v">${ov.alpha ?? 100}%</span></div>
            <input type="range" min="0" max="100" value="${ov.alpha ?? 100}" data-bind="alpha" data-live="1"></div>
        </div>`;
      }
      if (p.type === 'place') {
        if (p.what === 'background') {
          const list = bgs();
          const realBg = MW.isFilePath(p.target) || /\.(png|jpe?g|webp)$/i.test(p.target);
          return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">背景</span><span class="tiny">第 ${line} 行</span></div>
            <div class="field"><label>对象</label><select class="select" data-raw-target="bg">${list.map((n) => `<option ${n === p.target ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select></div>
            <div class="field" style="margin-top:8px"><label>切换方式</label><select class="select" data-raw-method>${methodOptions(p.method)}</select></div>
            <div class="preview-box" style="margin-top:10px"><div class="ph">预览</div>
              ${realBg ? `<img src="${esc(MW.assetURL(assetPath(p.target)))}" loading="lazy" alt="" style="width:100%;height:auto;display:block">` : `<canvas data-bg-thumb="${esc(assetPath(p.target))}" width="160" height="90" style="width:100%;height:auto;display:block"></canvas>`}
            </div>
            <button class="btn small ghost" data-act="media" style="margin-top:8px;width:100%">打开媒体定义</button>
          </div>`;
        }
        if (p.what === 'bubble') {
          return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">气泡</span></div>
            <div class="field"><label>对象</label><select class="select" data-raw-target="bubble">${bubbles().map((n) => `<option ${n === p.target ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select></div>
            <div class="field" style="margin-top:8px"><label>方式</label><select class="select" data-raw-method>${methodOptions(p.method)}</select></div>
            <div class="form-note">整图气泡的正文由画面上的位置决定；这段没有台词文本，适合放「地点」「章节」小条。</div>
          </div>`;
        }
        return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">立绘 / 物件</span></div>
          <div class="field"><label>对象</label><input class="input" value="${esc(p.target)}" data-raw-body="animation"></div>
          <div class="field" style="margin-top:8px"><label>入场方式</label><select class="select" data-raw-method>${methodOptions(p.method)}</select></div>
          <div class="form-note">回声工坊的 Animation 媒体用原图像素 × 缩放；可回到舞台直接拖动改位置。</div></div>`;
      }
      if (p.type === 'command' && (p.cmd === 'BGM' || p.cmd === 'bgm')) {
        const list = musics();
        return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">背景音乐</span></div>
          <div class="field"><select class="select" data-raw-body="music"><option value="stop" ${p.body === 'stop' ? 'selected' : ''}>停止</option>${list.map((n) => `<option ${n === p.body ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select></div>
          <button class="btn small ghost" data-act="preview" data-name="${esc(p.body)}" style="margin-top:8px;width:100%"><svg><use href="#i-play"/></svg>试听</button></div>`;
      }
      if (p.type === 'command' && p.cmd === 'wait') {
        return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">等待</span></div>
          <div class="field"><label>帧数</label><input class="input" type="number" min="1" value="${esc(p.body)}" data-raw-body="wait"></div>
          <div class="form-note">${(Number(p.body) / (MW.S.tl.fps || 30)).toFixed(2)} 秒</div></div>`;
      }
      if (p.type==='dice'||p.type==='hitpoint')return replayEditor(line,raw,p);
      if (p.type === 'fx' && p.action) {
        const S = MW.ShowSyntax, def = S?.find(p.action);
        const title = def ? (S.displayName(def, 'zh-CN') || def.name) : '特效';
        return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">${esc(title)}</span><span class="tiny">统一特效动作</span></div>
          <div class="field"><label>整行指令（可继续 Tab 补全）</label><input class="input mono" value="${esc(MW.CommandZh.show(raw))}" data-raw-body="showline"></div>
          <div class="form-note">写法：<span class="mono">${esc(MW.CommandZh.show('<fx:fx.shake>:time=(0,24),strength=(16,16),dir=xy'))}</span>。参数写成 键=值 / 键=(起始,结束)。</div></div>`;
      }
      if (p.type === 'comment') {
        return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">注释</span></div>
          <div class="field"><input class="input" value="${esc(p.text)}" data-raw-body="comment"></div></div>`;
      }
      return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">编辑指令</span></div>
        <textarea class="textarea mono" data-raw-body="raw">${esc(MW.CommandZh.show(raw))}</textarea>
        <div class="form-note">可直接修改指令，中文和原文都能识别。</div></div>`;
    }

    function methodOptions(cur) {
      const list = (MW.S.catalog && MW.S.catalog.methodPresets) || [];
      const c = (cur || '').replace(/^</, '').replace(/>$/, '');
      return `<option value="">默认</option>` + list.map((m) => `<option value="${esc(m.token)}" ${c.startsWith(m.token.split('_')[0]) ? 'selected' : ''}>${esc(m.name)}${MW.CommandZh.enabled ? '' : ' · '+esc(m.token)}</option>`).join('');
    }

    function fadeTrack(fade,line){
      if(!fade.frames)return '';
      const keys=MW.fadeKeys(fade),last=keys.length-1;
      return `<details ${MW.S.ui.opacityLine===line?'open':''} data-opacity-line="${line}"><summary>透明度轨道 · ${keys.length} 个关键帧</summary>
        <div class="form-note">本句说话角色 · 相对帧 / 透明度 % / 到下一点的曲线</div>
        ${keys.map((k,i)=>`<div class="field-row" data-opacity-index="${i}">
          <input class="input" type="number" aria-label="第 ${i+1} 点帧数" data-opacity="t" value="${Number(k.t)}" min="${(keys[i-1]?.t??-1)+1}" max="${(keys[i+1]?.t??fade.frames+1)-1}" ${!i||i===last?'disabled':''}>
          <input class="input" type="number" aria-label="第 ${i+1} 点透明度" data-opacity="o" min="0" max="100" value="${Number(k.o)}" ${i===last?'disabled':''}>
          ${i===last?'到达':`<select class="input" aria-label="第 ${i+1} 点曲线" data-opacity="e">${Object.keys(MW.SceneEngine.curves).map(e=>`<option ${e===k.e?'selected':''}>${e}</option>`).join('')}</select>`}
          ${i&&i!==last?`<button class="btn" data-act="fade-remove" data-index="${i}">删</button>`:''}</div>`).join('')}
        <button class="btn btn-secondary" data-act="fade-insert" ${last>=fade.frames?'disabled':''}>加中间点</button>
        <button class="btn" data-act="fade-reset">重置曲线</button></details>`;
    }
    function fxHTML(line, raw, p, seg) {
      const ov = MW.getOv(line) || {};
      const cam = ov.camera || {};
      const scene = seg ? seg.scene : { camera: {}, weather: {} };
      const fxs = ov.fx || [];
      const presets = (MW.S.catalog && MW.S.catalog.presets) || [];
      const fxRow = (f, i) => `<div class="fx-item"><span class="fx-ico"><svg><use href="#i-${fxIcon(f.kind)}"/></svg></span>
        <span class="fx-name">${esc(fxName(f.kind))}</span>
        ${f.kind === 'flash' ? `<input class="input fx-color" type="text" value="${esc(/^#([0-9a-f]{3,8})$/i.test(f.color || '') ? f.color : '#fff8ea')}" data-fx-color="${i}" maxlength="24" title="闪白颜色代码，例如 #fff8ea 或 #ff0000" aria-label="闪白颜色代码" style="width:76px;height:24px;padding:0 4px;font-size:11px">` : ''}
        <input type="range" min="0" max="${f.kind === 'shake' ? 24 : 1.6}" step="${f.kind === 'shake' ? 1 : 0.05}" value="${f.amount}" data-fx-index="${i}" data-fx-kind="${esc(f.kind)}">
        <span class="fx-amt">${Number(f.amount).toFixed(2)}</span>
        <button class="icon-btn" data-act="remove-fx" data-index="${i}"><svg><use href="#i-close"/></svg></button></div>`;
      const fade=ov.fade||{};
      const isDialogue=p?.type==='dialog';
      const fadeFrames=Number(fade.frames)||0;
      const fadeControl=isDialogue?`<div class="insp-sec"><div class="insp-sec-head"><span class="t">本句演出</span><span class="tiny">仅当前句说话角色</span></div>
        <div class="field-row"><div class="field"><label>立绘淡入时长（帧）</label><input class="input" type="number" min="0" max="600" step="1" value="${fadeFrames}" data-line-fade></div>
        <div class="field" style="align-self:end"><button class="btn btn-secondary" type="button" data-act="line-fade-clear">移除淡入</button></div></div>
        ${fadeFrames?`<div class="field"><label>时间锚点<select class="input" data-fade-anchor>${Object.entries({'dialogue-start':'从句首开始','dialogue-end':'到句尾完成','voice-start':'从语音开始','voice-end':'到语音结束时完成'}).map(([v,label])=>`<option value="${v}" ${fade.anchor===v?'selected':''}>${label}</option>`).join('')}</select></label></div>`:''}
        <div class="form-note">仅作用于本句说话角色。未标语音时长时，语音结束按句尾计算。</div>${fadeTrack(fade,line)}</div>`:'';
      return `${fadeControl}<div class="insp-sec"><div class="insp-sec-head"><span class="t">镜头</span><span class="tiny">作用于本句</span></div>
        <div class="ov-field"><div class="lab"><span>推近</span><span class="v">${(cam.push || scene.camera.push || 1).toFixed(2)}×</span></div>
          <input type="range" min="1" max="1.6" step="0.01" value="${cam.push || 1}" data-cam="push"></div>
        <div class="ov-field" style="margin-top:8px"><div class="lab"><span>震屏</span><span class="v">${cam.shake || 0}</span></div>
          <input type="range" min="0" max="18" step="1" value="${cam.shake || 0}" data-cam="shake"></div>
        <div class="field-row" style="margin-top:8px">
          <div class="field"><label>横向平移</label><input class="input" type="number" value="${cam.panX || 0}" data-cam="panX"></div>
          <div class="field"><label>纵向平移</label><input class="input" type="number" value="${cam.panY || 0}" data-cam="panY"></div>
        </div>
        <div class="field" style="margin-top:8px"><label>调色</label>
          <div class="pill-row">${['none', 'cold', 'warm', 'noir', 'sepia', 'bleach'].map((g) => `<button class="pill ${((cam.grade || 'none') === g) ? 'active' : ''}" data-act="grade" data-grade="${g}">${({ none: '原色', cold: '冷调', warm: '暖调', noir: '黑白', sepia: '泛黄', bleach: '褪色' })[g]}</button>`).join('')}</div>
        </div>
      </div>
      <div class="insp-sec"><div class="insp-sec-head"><span class="t">天气与粒子</span></div>
        <div class="field-row">
          ${[['rain', '雨'], ['snow', '雪'], ['fog', '雾'], ['dust', '浮尘']].map(([k, n]) => `<div class="field"><label>${n}</label><input class="input" type="number" min="0" max="1.6" step="0.1" value="${fxAmount(fxs, k)}" data-weather="${k}"></div>`).join('')}
        </div>
      </div>
      <div class="insp-sec"><div class="insp-sec-head"><span class="t">效果栈</span><span class="tiny">${fxs.length} 层</span></div>
        <div class="fx-stack">${fxs.map(fxRow).join('') || '<div class="dim insp-dim" style="padding:4px 0">还没有叠加效果</div>'}</div>
        <div class="fx-add-grid">
          ${[['shake', '震屏'], ['flash', '闪白'], ['vignette', '暗角'], ['glitch', '故障'], ['dim', '压暗'], ['grade', '调色']].map(([k, n]) => `<button class="fx-add" data-act="add-fx" data-kind="${k}"><svg><use href="#i-plus"/></svg>${n}</button>`).join('')}
        </div>
      </div>
      <div class="insp-sec"><div class="insp-sec-head"><span class="t">预设</span></div>
        <div class="pill-row">${presets.map((x) => `<button class="pill" data-act="preset" data-id="${x.id}">${esc(x.name)}</button>`).join('')}</div>
      </div>`;
    }

    function audioInspHTML(line, p, seg) {
      const list = musics(), sfx = audios();
      const ov = MW.getOv(line);
      const music = (seg && seg.scene.music) || '';
      return `<button class="btn" data-act="magic"><svg><use href="#i-sliders-horizontal"/></svg>音效魔术与节奏音</button>
      <div class="insp-sec"><div class="insp-sec-head"><span class="t">音乐</span></div>
        <div class="field"><select class="select" data-bind="music"><option value="">保持不变</option><option value="stop">停止</option>${list.map((n) => `<option value="${esc(n)}" ${ov.music === n ? 'selected' : ''}>${esc(n)}</option>`).join('')}</select></div>
        <div class="form-note">当前场景：${music ? esc(music) : '无 BGM'}</div>
        <div class="field" style="margin-top:8px"><div class="lab"><span>本句音量</span><span class="v">${Math.round((ov.volume ?? 1) * 100)}%</span></div>
          <input type="range" min="0" max="1" step="0.02" value="${ov.volume ?? 1}" data-bind="volume" data-live="1"></div>
      </div>
      <div class="insp-sec"><div class="insp-sec-head"><span class="t">音效</span><span class="tiny">${(seg && seg.scene.sfx ? seg.scene.sfx.length : 0)} 个</span></div>
        ${(seg && seg.scene.sfx || []).map((s) => `<div class="audio-item"><span class="waveform is-sfx"><i></i><i></i><i></i><i></i></span><span class="an mono">${esc(s)}</span>
          <button class="icon-btn" data-act="preview" data-name="${esc(s)}" title="试听 / 停止 ${esc(s)}" aria-label="试听 ${esc(s)}"><svg><use href="#i-play"/></svg></button></div>`).join('') || '<div class="dim insp-dim">本句没有音效</div>'}
        <div class="pill-row" style="margin-top:8px">${sfx.slice(0, 6).map((n) => `<button class="pill" data-act="add-sfx" data-name="${esc(n)}">+ ${esc(n)}</button>`).join('')}${sfx.length > 6 ? `<button class="pill" data-act="sfx-more" title="打开音频素材库查看全部 ${sfx.length} 个音效">…+${sfx.length - 6}</button>` : ''}</div>
        <div class="form-note">预览播放真实语音需要打开右下角声音开关；首次播放会被浏览器要求先点一下。</div>
      </div>`;
    }

    function moreHTML(line, raw, p, seg) {
      const ov = MW.getOv(line);
      return `<div class="insp-sec"><div class="insp-sec-head"><span class="t">时间</span></div>
        <div class="kv-table"><table>
          <tr><td>起始</td><td class="mono">${seg ? seg.start : '—'} 帧 · ${seg ? MW.fmtTime(seg.start, MW.S.tl.fps) : '—'}</td></tr>
          <tr><td>结束</td><td class="mono">${seg ? seg.end : '—'} 帧</td></tr>
          <tr><td>时长</td><td class="mono">${seg ? (seg.frames / MW.S.tl.fps).toFixed(2) + 's' : '—'}${ov.duration ? '（手动）' : '（自动）'}</td></tr>
          <tr><td>轨道偏移</td><td class="mono">${ov.offset || 0} 帧</td></tr>
        </table></div>
        <div class="field-row" style="margin-top:8px">
          <div class="field"><label>偏移（帧）</label><input class="input" type="number" value="${ov.offset || 0}" data-bind="offset"></div>
          <div class="field"><label>时长（帧）</label><input class="input" type="number" min="1" value="${ov.duration || ''}" placeholder="自动" data-bind="duration"></div>
        </div></div>
      <div class="insp-sec"><div class="insp-sec-head"><span class="t">备注</span></div>
        <textarea class="textarea" data-bind="note" placeholder="给自己留一句提示，不会出现在画面里">${esc(ov.note || '')}</textarea>
        <div class="toggle-row" style="margin-top:6px"><div><div class="t">在预览中隐藏</div><div class="d">保留这一行，但不参与画面</div></div><div class="toggle ${ov.hidden ? 'on' : ''}" data-act="hide"></div></div>
      </div>
      <div class="insp-sec"><div class="insp-sec-head"><span class="t">剧本行</span><button class="btn small ghost" data-act="open-code">源码</button></div>
        <textarea class="textarea mono insp-raw-text" data-raw-body="raw" style="min-height:64px">${esc(MW.CommandZh.show(raw))}</textarea>
        <div class="form-note">可直接修改剧本，改完会重新编译。</div>
      </div>`;
    }

    function fxAmount(fxs, kind) { const f = (fxs || []).find((x) => x.kind === kind); return f ? f.amount : 0; }
    function fxName(k) { return ({ rain: '雨', snow: '雪', fog: '雾', dust: '浮尘', shake: '震屏', flash: '闪白', vignette: '暗角', glitch: '故障', dim: '压暗', grade: '调色' })[k] || k; }
    function fxIcon(k) { return ({ rain: 'weather', snow: 'weather', fog: 'weather', dust: 'weather', shake: 'camera', flash: 'wand', vignette: 'film', glitch: 'wand', dim: 'film', grade: 'wand' })[k] || 'wand'; }


    return { renderInspector, projectHTML, videoHTML, setVideoParams, replayEditor, changeReplay, contentHTML, methodOptions, fadeTrack, fxHTML, audioInspHTML, moreHTML, fxAmount, fxName, fxIcon };
  }

  MW.Features.Library.createInspRender = createInspRender;
})();
