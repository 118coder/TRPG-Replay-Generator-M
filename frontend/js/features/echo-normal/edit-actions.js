/* Layer: feature (echo-normal)
 * Responsibility: Media/character property edit action dispatch (`editAction`) and media type help text (`typeHelp`).
 * Depends on: injected callbacks/state ctx from echo-normal.js controller.
 * Exposes: MW.Features.EchoNormal.createEditActions(ctx) -> { editAction, typeHelp }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.EchoNormal = MW.Features.EchoNormal || {};

  function createEditActions(ctx = {}) {
    const MW = ctx.MW || window.MW;
    const S = ctx.S;
    const activeTab = ctx.activeTab;
    const patchMedia = ctx.patchMedia;
    const render = ctx.render;
    const pickPathFor = ctx.pickPathFor;
    const charField = ctx.charField;
    const setCharCell = ctx.setCharCell;
    const normalizePropertyPath = ctx.normalizePropertyPath;
    const openVoiceChooser = ctx.openVoiceChooser;
    const addCustomColumn = ctx.addCustomColumn;
    const deleteCustomColumn = ctx.deleteCustomColumn;
    const charTableHead = ctx.charTableHead;
    const renameMedia = ctx.renameMedia;
    const renameChar = ctx.renameChar;
    const renameDiff = ctx.renameDiff;
    const addDiff = ctx.addDiff;
    const diffsOf = ctx.diffsOf;
    const animMediaOf = ctx.animMediaOf;
    const deleteCharOrDiff = ctx.deleteCharOrDiff;
    const pickNativePath = ctx.pickNativePath;
    const filePickerSpec = ctx.filePickerSpec;
    const portraitOf = ctx.portraitOf;

    function typeHelp(ty) {
      const H = {
        Background: '整屏背景图，pos 为左上角坐标，scale 缩放；剧本里用 <background>:名字。',
        Animation: '立绘（支持静图、APNG、GIF、PNG 序列，也兼容 Spine 与 Live2D 封装）；剧本里用 <animation>:名字。',
        Sprite: '简易精灵立绘：身体底图 + 眼睛/嘴部透明图层，支持随机眨眼与主发言人口型同步。详见「引导与文档 → 精灵立绘与动图详解」。',
        GroupedAnimation: '组合立绘：将多张子立绘按各自坐标叠为一个整体，通过 subanimation_list / subanimation_current_pos 控制。',
        BuiltInAnimation: '内置动画：引用工程或内建的动画资源/预设，可调缩放、位置、拍率与循环播放。',
        Bubble: '对话框素材，绑定字体与文本位置，剧本里用 <bubble>:名字。',
        Text: '纯字体材料，用于主文本，字号与单行字数在样式里调。',
        RichText: '富文本材料，支持行内标记与图标化关键字。',
        StrokeText: '描边字体材料，适合做标题。',
        Audio: '音效，剧本里用 {名字} 播放，音量按 0–100。',
        BGM: '背景音乐，剧本里用 <BGM>:名字 切换。',
        FreePos: '位置定义，可被 <set:...> 或脚本引用，用来复用一个坐标。',
      };
      return H[ty] || '该类型暂未登记说明。';
    }

    async function editAction(a) {
      const m = S.sel;
      const t = activeTab();
      if (a.indexOf('help:') === 0) {
        const ty = a.slice(5);
        return MW.toast(`类型 ${ty}：${typeHelp(ty)}`, 'ok', 3600);
      }
      if (a.indexOf('editList:') === 0) {
        if (!m) return;
        const key = a.slice(9);
        const cur = m.args[key];
        const v = await MW.native.prompt(`编辑「${key}」列表（JSON 数组，例如 ["left"] 或 [[100,100]]）`, JSON.stringify(cur == null ? [] : cur));
        if (v == null) return;
        try {
          const parsed = JSON.parse(v);
          if (!Array.isArray(parsed)) throw new Error('not array');
          patchMedia(m.name, { [key]: parsed }, '设置' + key);
          render();
        } catch (e) { MW.toast('JSON 格式不对，需要数组', 'warn'); }
        return;
      }
      if (a.indexOf('pickFile:') === 0) {
        if (!m) return;
        void pickPathFor(a.slice(9));
        return;
      }
      if (a.indexOf('pickRGBA:') === 0) {
        if (!m) return;
        const key = a.slice(9);
        const cur = Array.isArray(m.args[key]) ? m.args[key] : [0, 0, 0, 255];
        const inp = document.createElement('input'); inp.type = 'color';
        inp.value = '#' + cur.slice(0, 3).map((x) => Number(x).toString(16).padStart(2, '0')).join('');
        inp.style.cssText = 'position:fixed;left:-100px;top:0';
        document.body.appendChild(inp);
        inp.addEventListener('input', async () => {
          const hex = inp.value.replace('#', '');
          const rgb = [parseInt(hex.slice(0, 2), 16), parseInt(hex.slice(2, 4), 16), parseInt(hex.slice(4, 6), 16)];
          const al = await MW.native.prompt('透明度 0-255', String(cur[3] == null ? 255 : cur[3]));
          if (al == null) { inp.remove(); return; }
          patchMedia(m.name, { [key]: rgb.concat([MW.Shared.clamp(Number(al) || 0, 0, 255)]) }, '设置颜色');
          inp.remove();
        });
        inp.click();
        setTimeout(() => inp.remove(), 20000);
        return;
      }
      if (a.indexOf('num:') === 0) {
        const key = a.slice(4);
        const tc = activeTab();
        if (tc && tc.kind === 'char' && ['SpeechRate', 'PitchRate'].includes(key)) {
          const d = S.selDiff ? S.selDiff.diff : 'default';
          const v0 = await MW.native.prompt('输入 ' + key + ' 的数值（-500 ~ 500）', charField(tc.name, d, key) || '0');
          if (v0 == null) return;
          const n0 = MW.Shared.clamp(Number(v0), -500, 500);
          if (isNaN(n0)) return MW.toast('请输入数字', 'warn');
          setCharCell(tc.name, d, key, String(n0));
          return render();
        }
        const v = await MW.native.prompt('输入 ' + key + ' 的数值', m && m.args[key] != null ? m.args[key] : '');
        if (v == null) return;
        const n = Number(v);
        if (isNaN(n)) return MW.toast('请输入数字', 'warn');
        return patchMedia(m.name, { [key]: n }, '设置' + key);
      }
      if (a.indexOf('charcol:') === 0) {
        const tc = activeTab();
        if (!tc || tc.kind !== 'char') return;
        const key = a.slice(8);
        const d = S.selDiff ? S.selDiff.diff : 'default';
        const v = await MW.native.prompt('自定义列「' + key + '」的值', charField(tc.name, d, key) || '');
        if (v == null) return;
        setCharCell(tc.name, d, key, v);
        return render();
      }
      if (a.indexOf('pickIconFiles:') === 0) {
        if (!m) return;
        const key = a.slice(14);
        const spec = { title: '选择图标文件（可多选）', filter: '图片文件 (*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp)|*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp|所有文件 (*.*)|*.*' };
        let picked = [];
        try {
          picked = await MW.native.pickFiles('image', true, { title: spec.title, filter: spec.filter });
        } catch (e) { return MW.toast('未能打开文件选择框：' + (e && e.message ? e.message : e), 'warn'); }
        if (!picked.length) return;
        const vals = picked.map((p) => normalizePropertyPath(p)).filter(Boolean);
        if (!vals.length) return;
        patchMedia(m.name, { [key]: vals }, '设置' + key);
        render();
        return;
      }
      if (a === 'voice') {
        const tc = activeTab();
        if (!tc || tc.kind !== 'char') return;
        return openVoiceChooser(tc.name, S.selDiff ? S.selDiff.diff : 'default');
      }
      if (a === 'addCharCol') {
        const tc = activeTab();
        if (!tc || tc.kind !== 'char') return;
        const v = await MW.native.prompt('请输入自定义列名', '', '新建自定义列');
        if (v == null) return;
        const r = addCustomColumn(v);
        if (!r.ok) return MW.toast(r.error, 'warn');
        render();
        MW.toast(`已添加自定义列「${r.column}」`, 'ok', 1600);
        return;
      }
      if (a === 'delCharCol') {
        const tc = activeTab();
        if (!tc || tc.kind !== 'char') return;
        const std = ['Name', 'Subtype', 'Animation', 'Bubble', 'Voice', 'SpeechRate', 'PitchRate'];
        const custom = charTableHead().filter((h) => !std.includes(h));
        if (!custom.length) return MW.toast('没有自定义列可删除', 'warn');
        const v = await MW.native.prompt('要删除的自定义列：\n' + custom.join('\n'), custom[0], '删除自定义列');
        if (v == null) return;
        const key = String(v).trim();
        if (!custom.includes(key)) return MW.toast('没有这个自定义列', 'warn');
        if (!await MW.native.confirm(`删除自定义列「${key}」？\n所有角色这一列的数据都会移除。`, '删除自定义列')) return;
        const r = deleteCustomColumn(key);
        if (!r.ok) return MW.toast(r.error, 'warn');
        render();
        MW.toast(`已删除自定义列「${key}」`, 'ok', 1600);
        return;
      }
      switch (a) {
        case 'edit:marker': {
          if (!m) return;
          const v = await MW.native.prompt('标记格式（A/B 会被替换为当前/最大值）', m.args.marker || 'A/B');
          if (v != null && v !== '') patchMedia(m.name, { marker: v }, '设置标记格式');
          break;
        }
        case 'rename': {
          if (!m && !(t && t.kind === 'char')) return;
          const old = m ? m.name : '';
          const v = await MW.native.prompt('新的媒体名（会同步更新剧本与角色表引用）', old);
          if (v && v !== old) void renameMedia(old, v);
          break;
        }
        case 'pickLabelColor': {
          if (!m) return;
          const hint = MW.EchoLabels?.LIST ? MW.EchoLabels.LIST.map((x) => `${x.zh}`).join(' / ') : 'Lavender / Violet / Forest';
          const curLbl = MW.EchoLabels?.resolve ? MW.EchoLabels.resolve(m.args.label_color) : null;
          const v = await MW.native.prompt(`输入标色名（可选：${hint}）`, curLbl ? curLbl.zh : (m.args.label_color || '薰衣草粉'));
          if (v) {
            const hit = MW.EchoLabels?.resolve ? MW.EchoLabels.resolve(v) : null;
            patchMedia(m.name, { label_color: hit ? hit.key : v }, '设置标色');
          }
          break;
        }
        case 'browsePath': case 'browseFont': {
          if (!m) return;
          const key = a === 'browseFont' ? 'fontfile' : 'filepath';
          await pickPathFor(key);
          break;
        }
        case 'pickPos': case 'pickTextPos': {
          const key = a.indexOf(':') > 0 ? a.slice(a.indexOf(':') + 1) : (a === 'pickTextPos' ? 'mt_pos' : 'pos');
          S.pickPos = true; S.pickKey = key; render();
          MW.toast(`在画布上点一下设置${key}（Esc 取消）`, 'ok', 1800); break;
        }
        case 'pickColor': {
          if (!m) return;
          const v = await MW.native.prompt('颜色，格式 r,g,b,a', Array.isArray(m.args.color) ? m.args.color.join(',') : '255,255,255,255');
          if (!v) return;
          const arr = v.split(',').map((x) => Number(x.trim())).filter((n) => !isNaN(n));
          if (arr.length) patchMedia(m.name, { color: arr }, '设置颜色');
          break;
        }
        case 'pickFont': {
          if (!m) return;
          const fonts = S.media.filter((x) => ['Text', 'RichText', 'StrokeText'].indexOf(x.type) >= 0).map((x) => x.name);
          if (!fonts.length) return MW.toast('工程里还没有字体材料', 'warn');
          const v = await MW.native.prompt('绑定字体材料：\n' + fonts.slice(0, 20).join('\n'), m.args.font || fonts[0]);
          if (v) patchMedia(m.name, { font: v }, '绑定字体');
          break;
        }
        case 'pickAlign': {
          const v = await MW.native.prompt('水平对齐：居中对齐 / 左对齐 / 右对齐', m.args.align || '居中对齐');
          if (v) patchMedia(m.name, { align: v }, '设置对齐');
          break;
        }
        case 'toggleLoop': {
          if (!m) return;
          patchMedia(m.name, { loop: !(m.args.loop === false) }, '切换循环');
          break;
        }
        case 'renameChar': {
          if (!t || t.kind !== 'char') return;
          void renameChar(t.name);
          break;
        }
        case 'renameDiff': {
          if (!t || t.kind !== 'char') return;
          const diff = S.selDiff ? S.selDiff.diff : 'default';
          if (diff === 'default') return MW.toast('default 是初始立绘，不能重命名', 'warn');
          void renameDiff(t.name, diff);
          break;
        }
        case 'newDiff': {
          if (!t || t.kind !== 'char') return;
          const sub = addDiff(t.name, '新建差分');
          if (sub) {
            const id = 'char-' + t.name;
            S.active = S.tabs.some((x) => x.id === id) ? id : S.active;
            S.selDiff = { name: t.name, diff: sub };
            S.sel = animMediaOf(t.name, sub);
            render();
            MW.toast(`已新增差分「${sub}」`, 'ok', 1600);
          }
          break;
        }
        case 'delDiff': {
          if (!t || t.kind !== 'char') return;
          const d = S.selDiff ? S.selDiff.diff : 'default';
          if (d === 'default') return MW.toast('默认差分不能删除', 'warn');
          if (!await MW.native.confirm(`删除差分「${t.name}.${d}」？台词引用不会自动删除。`, '删除差分')) return;
          if (deleteCharOrDiff(t.name, d, false)) {
            S.selDiff = { name: t.name, diff: diffsOf(t.name)[0] || 'default' };
            S.sel = animMediaOf(t.name, S.selDiff.diff);
            render();
            MW.toast('差分已删除', 'ok', 1500);
          }
          break;
        }
        case 'delChar': {
          if (!t || t.kind !== 'char') return;
          if (!await MW.native.confirm(`删除整个角色「${t.name}」及其全部差分？台词引用不会自动删除。`, '删除角色')) return;
          if (deleteCharOrDiff(t.name, null, true)) {
            S.tabs = S.tabs.filter((x) => x.id !== 'char-' + t.name);
            S.active = S.tabs.length ? S.tabs[S.tabs.length - 1].id : '';
            S.sel = null; S.selDiff = null;
            render();
            MW.toast('角色已删除', 'ok', 1500);
          }
          break;
        }
        case 'pickDiff': {
          if (!t || t.kind !== 'char') return;
          const ds = diffsOf(t.name);
          const v = await MW.native.prompt('选择差分：\n' + ds.join('\n'), S.selDiff ? S.selDiff.diff : ds[0]);
          if (v && ds.indexOf(v) >= 0) { S.selDiff = { name: t.name, diff: v }; S.sel = animMediaOf(t.name, v); render(); }
          break;
        }
        case 'browseDiff': {
          if (!t || t.kind !== 'char') return;
          const d = S.selDiff ? S.selDiff.diff : (diffsOf(t.name)[0] || 'default');
          let picked;
          try { picked = await pickNativePath(filePickerSpec('Animation', 'filepath'), portraitOf(t.name, d) || ''); }
          catch (e) { return MW.toast('未能打开文件选择框：' + e.message, 'warn'); }
          if (!picked) return;
          const v = normalizePropertyPath(picked);
          if (v) { MW.setPortrait && MW.setPortrait(t.name, d, v); render(); }
          break;
        }
        case 'pickDiffMedia': {
          if (!t || t.kind !== 'char') return;
          const d = S.selDiff ? S.selDiff.diff : (diffsOf(t.name)[0] || 'default');
          const v = await MW.native.prompt('这个差分对应哪个立绘材料名？', (animMediaOf(t.name, d) || {}).name || '');
          if (!v) return;
          MW.setPortrait && MW.setPortrait(t.name, d, v);
          render();
          break;
        }
        default: break;
      }
    }

    return { editAction, typeHelp };
  }

  MW.Features.EchoNormal.createEditActions = createEditActions;
})();
