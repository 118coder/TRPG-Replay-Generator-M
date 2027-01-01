/* 摸工坊 · 皮肤登记表（自动生成，不要手改）
   生成命令：python tools/ui_skin/skin_registry.py
   加新皮肤 = 在 frontend/skins/ 下放一个文件夹（skin.json + tokens.css + skin.css），再跑一次上面的命令。
   注意：index.html 里 <link data-skin> 必须排在本脚本前面——本脚本靠改那条链接的地址来换皮肤，
   排反了的话脚本执行时链接还没被解析到，启动时就不会换皮肤（skin_registry.py --check 会查）。 */
window.MOW_SKINS = {
  default: "echo",
  skins: [
    { id: "echo", name: "回声工坊主题", accent: "#158cba", schemes: ["light", "dark"], enhance: false, desc: "回声工坊（RplGen Studio）源码风格的桌面主题：浅灰容器 + 白底输入框、蓝色主操作、深灰导航栏带蓝色选中竖条、实心色块标签。界面字体为思源黑体。默认主题。", entry: "skin.css", preview: {"app": "#f0f0f0", "surface": "#f0f0f0", "accent": "#158cba", "ink": "#3b3b3b"} },
    { id: "macos", name: "macOS · 桌面质感", accent: "#007aff", schemes: ["light", "dark"], enhance: false, desc: "贴近 macOS Sequoia / AppKit 的原生桌面质感：浅灰窗口画布配白色面板、半透明磨砂侧栏与源列表、圆角矩形分段控件、系统绿开关与白钮滑杆、Mac 推式白按钮；监看器采用深色外框，弹窗为白底圆角 Sheet 配柔和阴影。", entry: "skin.css", preview: {"app": "#ececee", "surface": "#ffffff", "accent": "#006ee6", "ink": "#1d1d1f"} },
    { id: "studio", name: "剪辑台 · PR/AE 风格", accent: "#3b63fb", schemes: ["light", "dark"], enhance: true, desc: "对标 Premiere Pro / After Effects 的现代 Spectrum 桌面工作台：紧凑 38px 顶栏工作区标签、深石墨图标轨、1px 暗缝无缝 dock 面板、亮暗一致的深色监看工具条；按钮为平面灰块，输入框暗内凹，配色取自 Adobe Spectrum 官方蓝灰阶。", entry: "skin.css", preview: {"app": "#d4d4d4", "surface": "#ececec", "accent": "#3b63fb", "ink": "#1f1f1f"} }
  ]
};

/* 启动引导：在首帧画出来之前，把皮肤和明暗挂到 <html> 上，并把皮肤样式表指到对应文件夹。
   优先级：网址参数 ?skin= &theme=  >  上次的选择  >  默认皮肤 / 跟随系统 */
(function () {
  var reg = window.MOW_SKINS;
  if (!reg) return;
  var q;
  try { q = new URLSearchParams(location.search); } catch (e) { q = null; }
  function saved(k) { try { return localStorage.getItem(k); } catch (e) { return null; } }
  var byId = {};
  (reg.skins || []).forEach(function (s) { byId[s.id] = s; });
  var id = (q && q.get('skin')) || saved('mw.skin') || reg.default;
  if (!byId[id]) id = reg.default;
  var pref = (q && q.get('theme')) || saved('mw.theme') || 'auto';
  if (pref !== 'auto' && pref !== 'light' && pref !== 'dark') pref = 'auto';
  var schemes = (byId[id] && byId[id].schemes) || ['light'];
  var resolved = pref === 'auto'
    ? (window.matchMedia && matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light')
    : pref;
  if (schemes.indexOf(resolved) < 0) resolved = schemes[0];
  var root = document.documentElement;
  root.setAttribute('data-skin', id);
  root.setAttribute('data-theme', resolved);
  root.setAttribute('data-theme-pref', pref);
  var link = document.querySelector('link[data-skin]');
  if (link) link.setAttribute('href', 'skins/' + id + '/' + ((byId[id] && byId[id].entry) || 'skin.css'));
  else console.error('[skin] 没找到 <link data-skin>：index.html 里它必须排在 skins/index.js 的前面，否则启动时不会换皮肤');
  window.__MOW_SKIN_BOOT__ = { skin: id, pref: pref, resolved: resolved, fromUrl: !!(q && q.get('skin')) };
})();
