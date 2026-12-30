/* Layer: feature (composer)
 * Responsibility: 演出台时间轴 AE Video Copilot FX Console 式快捷特效面板（Ctrl+Space 呼出）：
 *                 - 支持中文名、英文 ID、分类名与中文拼音首字母搜索（如 sx→色相、bhd→饱和度、bg→曝光、tztc→调整图层、zp→震屏）。
 *                 - 动态读取 cat.effects / MW.Cine.adjustments / AePanels.motionPresets / 我的预设，零写死效果列表。
 *                 - 最近使用记录存 localStorage.mw.fxConsole.recent；Enter 立即添加并关闭，Shift+Enter 连续叠加不关闭。
 * Depends on: 注入的 esc / icon / getCatalog / getMotionPresets / getTarget / onApply
 * Exposes: MW.Features.Composer.createFxConsole(ctx) -> { open, close, toggle, isOpen, match, initials }
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Composer = MW.Features.Composer || {};

  const RECENT_KEY = 'mw.fxConsole.recent';
  const MAX_RECENT = 8;
  const MAX_SHOW = 24;
  const MAX_CAT_SHOW = 64;
  const CATS = [
    ['all', '全部'],
    ['shader', '着色器/调色'],
    ['trans', '转场'],
    ['particle', '粒子'],
    ['fx', '氛围/特效'],
    ['curtain', '幕布'],
    ['act', '动作'],
    ['preset', '预设'],
  ];

  function entryCategory(e) {
    const id = String(e.id || '');
    if (e.kind === 'mine' || e.kind === 'userPreset') return 'preset';
    if (id.startsWith('trans.')) return 'trans';
    if (id.startsWith('particle.')) return 'particle';
    if (id.startsWith('curtain.')) return 'curtain';
    if (id.startsWith('act.') || id.startsWith('transform.') || e.kind === 'motion') return 'act';
    if (e.kind === 'color' || e.kind === 'adjustLayer' || e.kind === 'memoryStack' || id.startsWith('cine.')) return 'shader';
    return 'fx';
  }

  // 多音字与常用剪辑缩写补充（避免 Collator 分区因多音字导致搜不到常用词）
  const DISPLAY_INI = {
    'adjust.layer': 'tztc',
    'memory.stack': 'tztchysd',
    'color.exposure': 'bg',
    'transform.flipX': 'spfz',
    'transform.flipY': 'czfz',
  };
  const EXTRA_ALIASES = {
    'transform.flipX': ['spfz', 'flipx', 'flip', 'hflip', '水平翻转', '镜像', '翻转'],
    'transform.flipY': ['czfz', 'flipy', 'vflip', '垂直翻转', '镜像', '翻转'],
    'adjust.layer': ['tztc', 'tz', 'dtc', 'adj', 'adjustment', 'adjust'],
    'memory.stack': ['hysd', 'hy', 'memory', 'retro', '回忆', '复古'],
    'color.hue': ['sx', 'hue', 'sexiang', '色相'],
    'color.saturation': ['bhd', 'bh', 'sat', 'saturation', '饱和'],
    'color.exposure': ['bg', 'pg', 'exp', 'exposure', 'liangdu', 'ld', '曝光', '亮度'],
    'color.blur': ['mh', 'gs', 'blur', 'mohu', 'gauss', '高斯', '模糊'],
    'color.glow': ['fg', 'wg', 'glow', 'faguang', '发光', '辉光'],
    'fx.shake': ['zp', 'zd', 'shake', 'zhenping', '抖动', '震屏'],
    'fx.mono': ['hb', 'hd', 'mono', 'bw', '黑白', '灰度'],
    'fx.flash': ['sg', 'sb', 'flash', '闪光', '闪白'],
    'fx.vignette': ['aj', 'yj', 'vignette', '暗角'],
    'fx.glitch': ['gz', 'glitch', '故障'],
    'fx.zoomblur': ['jjmh', 'zbmh', 'zoomblur', '径向模糊'],
    'cine.gblur': ['gsmh', 'gblur', 'gaussian', 'blur', '高斯模糊', '模糊'],
    'cine.dropshadow': ['ty', 'yy', 'dropshadow', 'shadow', '投影', '阴影'],
    'cine.aeglow': ['hg', 'fg', 'glow', 'aeglow', '辉光', '发光'],
    'cine.chroma': ['rgb', 'sc', 'chroma', 'chromatic', '色差', '色散'],
    'cine.vignette': ['aj', 'yj', 'vignette', 'ccvignette', '暗角'],
    'cine.levels': ['sj', 'levels', '色阶'],
    'cine.tint': ['ssd', 'tint', '双色调', '着色'],
    'cine.mosaic': ['msk', 'mosaic', '马赛克', '像素化'],
    'cine.linearwipe': ['xxcc', 'linearwipe', 'wipe', '线性擦除', '擦除'],
    'cine.radialwipe': ['jxcc', 'radialwipe', '扇形擦除', '径向擦除'],
    'cine.turbulence': ['tlzh', 'turbulence', 'displace', '湍流置换', '扭曲'],
    'cine.ramp': ['jbdj', 'ramp', 'gradient', '渐变叠加', '渐变'],
    'cine.glitch': ['gzsl', 'gz', 'glitch', 'san', '故障', '撕裂', '掉san'],
    'cine.halation': ['jpgy', 'halation', 'film', '光晕', '胶片光晕'],
    'cine.kuwahara': ['yhbc', 'kuwahara', 'oil', 'paint', '油画', '水彩', '笔触'],
    'cine.swirl': ['xwnq', 'swirl', 'vortex', '漩涡', '扭曲', '催眠'],
    'cine.kaleido': ['wht', 'kaleido', 'kaleidoscope', '万花筒', '镜像'],
    'cine.prism': ['ljss', 'prism', 'rainbow', 'dispersion', '棱镜', '色散', '彩虹'],
    'cine.posterize': ['mhfs', 'posterize', 'comic', 'cel', '漫画', '分色', '色调分离'],
    'cine.splittoning': ['flsd', 'split', 'toning', '分离色调', '达芬奇'],
    'cine.tiltshift': ['yzwx', 'tiltshift', 'miniature', 'dof', '移轴', '微缩', '景深'],
    'cine.nightvision': ['ysy', 'nv', 'nightvision', '夜视', '夜视仪', '侦查'],
    'cine.thermal': ['rcx', 'thermal', 'infrared', '热成像', '红外'],
    'cine.bloomgpu': ['dyrg', 'bloomgpu', 'bloom', 'glow', '柔光', '泛光'],
    'cine.radialblur': ['jxcjmh', 'jxmh', 'radialblur', 'zoom', 'impact', '径向', '冲击', '暴击'],
    'cine.vhs': ['vhs', 'cd', 'tape', 'analog', '磁带', '录像', '伪纪录片'],
    'cine.godrays': ['tjsg', 'sg', 'godrays', 'tyndall', '神光', '丁达尔', '圣光'],
    'cine.rainglass': ['ydbl', 'rain', 'rainglass', 'glass', '雨滴', '玻璃', '雨窗'],
    'cine.crosshatch': ['gbsm', 'sm', 'hatch', 'crosshatch', 'sketch', '钢笔', '素描', '排线', '手记'],
    'cine.oldfilm': ['ldy', 'oldfilm', 'film', 'scratch', '老电影', '划痕', '放映机'],
    'cine.duotone': ['ssys', 'duotone', 'duo', 'poster', '双色', '映射', '海报'],
    'cine.anaglyph': ['hqlt', 'anaglyph', 'stereo', '3d', '红青', '立体', '重影'],
    'cine.waterripple': ['sbly', 'ripple', 'water', 'dream', '水波', '涟漪', '梦境'],
    'cine.hexmosaic': ['lbxmsk', 'hex', 'hexmosaic', '蜂巢', '六边形', '马赛克'],
    'cine.lightleak': ['dylg', 'lightleak', 'leak', 'flare', '漏光', '回忆'],
    'cine.inkwash': ['smxz', 'ink', 'inkwash', 'sumi', '水墨', '宣纸', '古风'],
    'cine.caustics': ['sxjs', 'caustics', 'underwater', '水下', '焦散', '深海'],
    'cine.orton': ['mhrj', 'orton', 'glow', 'dream', '梦幻', '柔焦', '告白'],
    'cine.frosted': ['mblwh', 'frosted', 'glass', 'blur', '毛玻璃', '磨砂', '雾化'],
    'cine.chromawave': ['hjbw', 'chromawave', 'psychedelic', 'wave', '幻觉', '波纹', 'san'],
    'cine.sketchbook': ['cqhb', 'sketchbook', 'pencil', 'diary', '彩铅', '绘本', '手帐'],
    'cine.emboss': ['fdyy', 'emboss', 'relief', 'stone', '浮雕', '压印', '拓印'],
    'cine.solarize': ['affz', 'solarize', 'sabattier', '暗房', '反转', '中途曝光'],
    'cine.retropal': ['fgsb', 'retropal', 'gameboy', 'pixel', '复古', '色板', '像素'],
    'cine.focuspulse': ['hxjj', 'focuspulse', 'breathe', 'pulse', '呼吸', '聚焦'],
    'cine.watercolor': ['scsh', 'watercolor', 'paint', '水彩', '湿画'],
    'cine.blueprint': ['lttz', 'blueprint', 'cyanotype', '蓝图', '图纸', '建筑'],
    'cine.neonedge': ['nhmb', 'neonedge', 'neon', 'cyber', '霓虹', '描边'],
    'cine.anamorphic': ['kymyb', 'anamorphic', 'flare', '宽银幕', '耀斑', '眩光'],
    'cine.frostedge': ['shnj', 'frostedge', 'frost', 'ice', '霜花', '凝镜', '冰霜'],
    'cine.infrared': ['hwjp', 'infrared', 'aerochrome', '红外', '假彩'],
    'cine.ledmatrix': ['leddz', 'ledmatrix', 'led', 'matrix', '点阵', '巨幕'],
    'cine.filmweave': ['pmwd', 'filmweave', 'projector', '片门', '放映'],
    'cine.prismtunnel': ['ljsd', 'prismtunnel', 'tunnel', '棱镜', '隧道', '穿越'],
    'cine.comicink': ['rmwd', 'comicink', 'manga', 'screentone', '日漫', '网点', '漫画'],
    'fx.sanloss': ['dsan', 'san', 'sanloss', '掉san', '疯狂', '克苏鲁'],
    'fx.crimson': ['fhzy', 'crimson', '战意', '绯红'],
    'fx.celestial': ['sjwg', 'celestial', '圣洁', '微光'],
    'fx.abyss': ['shhy', 'abyss', '深海', '寒渊'],
    'fx.sunset': ['lryh', 'sunset', '落日', '余晖', '黄昏'],
    'fx.moonlit': ['ysqh', 'moonlit', 'moon', '月色', '清辉'],
    'fx.toxic': ['zqdw', 'toxic', 'poison', '瘴气', '毒雾'],
    'fx.nostalgia': ['hpjm', 'nostalgia', 'amber', '琥珀', '旧梦'],
    'fx.scanflash': ['sms', 'scanflash', '扫描闪'],
    'fx.shatter': ['sps', 'shatter', '碎屏'],
    'particle.feather': ['ym', 'feather', '羽毛'],
    'particle.blood': ['fhy', 'blood', '绯红雨', '血雨'],
    'particle.snow_crystal': ['bjxh', 'snowcrystal', '冰晶', '雪花'],
    'particle.matrix': ['sjl', 'matrix', 'data', '数据流', '黑客'],
    'particle.dandelion': ['pgy', 'dandelion', '蒲公英'],
    'particle.note': ['yf', 'note', 'music', '音符'],
    'particle.bat': ['bfq', 'bat', '蝙蝠', '古堡'],
    'particle.butterfly': ['yd', 'butterfly', '幽蝶', '灵蝶', '蝴蝶'],
    'particle.spores': ['ylbz', 'spore', 'spores', '孢子', '菌孢'],
    'particle.confetti': ['qdzx', 'confetti', '纸屑', '彩纸', '庆典'],
    'particle.lantern': ['td', 'kmd', 'lantern', '天灯', '孔明灯', '祈愿'],
    'particle.rune': ['asfw', 'rune', 'magic', '奥术', '符文', '法阵'],
    'particle.thunder_spark': ['lddh', 'thunder', 'spark', 'lightning', '雷电', '电弧', '静电'],
    'particle.meteor': ['lxy', 'meteor', 'shootingstar', '流星', '流星雨'],
    'fx.irisflash': ['jjsh', 'iris', 'irisflash', '聚焦', '闪环'],
    'fx.inkburst': ['mjbj', 'ink', 'inkburst', '墨迹', '迸溅'],
    'curtain.iris_close': ['ykbm', 'iris', '圆孔', '闭幕', '光孔'],
    'curtain.diamond_close': ['lxbm', 'diamond', '菱形', '闭幕'],
    'curtain.shutter_snap': ['kmhp', 'shutter', '快门', '合拍'],
    'curtain.velvet_drop': ['jcwm', 'velvet', 'curtain', '剧场', '帷幕', '红绒'],
    'act.breathe': ['hxqf', 'breathe', '呼吸', '起伏'],
    'act.shiver': ['jc', 'shiver', '惊颤', '哆嗦'],
    'act.float': ['xfpy', 'float', 'levitate', '悬浮', '漂移'],
    'act.spin': ['xsyq', 'spin', '旋转', '旋身'],
    'trans.curtain_lr': ['sfdk', 'curtain', 'door', '双扉', '对开', '剧场'],
    'trans.hexgrid': ['fcjz', 'hex', 'hexgrid', '蜂巢', '六边形'],
    'trans.slashwipe': ['jqzq', 'slash', 'katana', '剑气', '斩切'],
    'trans.swirlwipe': ['xwjq', 'swirl', 'vortex', '漩涡', '卷切'],
    'trans.pageflip': ['syfj', 'pageflip', 'book', '翻页', '书页'],
    'trans.spotlight': ['jgzc', 'spotlight', 'stage', '聚光', '圆斑'],
    'trans.shatterwipe': ['jmsl', 'shatter', 'mirror', '碎裂', '镜面'],
    'trans.glitchbars': ['xhhq', 'glitchbars', 'scan', '信号', '横切'],
    'particle.talisman': ['hfz', 'talisman', '符纸', '黄符', '道士'],
    'particle.gold_coin': ['jby', 'coin', 'gold', '金币', '发财'],
    'particle.glass_shard': ['sbl', 'glass', 'shard', '碎玻璃'],
    'particle.ink_petal': ['hy', 'inkpetal', '黑樱', '暗夜花瓣'],
    'particle.maple': ['hye', 'maple', '红叶', '秋枫'],
    'particle.snow_storm': ['bfx', 'blizzard', 'snowstorm', '暴风雪'],
    'particle.constellation': ['xzlx', 'constellation', '星座', '星空', '占卜'],
    'particle.paper_crane': ['qzh', 'crane', '纸鹤', '折纸'],
    'particle.koi': ['lgjl', 'koi', '锦鲤', '金鱼'],
    'particle.ripples': ['ylly', 'ripples', '水波', '涟漪', '水花'],
    'particle.aurora': ['jgpd', 'aurora', '北极光', '光幕'],
    'particle.fireworks': ['xyhh', 'fireworks', '花火', '烟花', '焰火'],
    'fx.critical_cross': ['szbj', 'crit', 'cross', '十字暴击', '大成功'],
    'fx.heartbeat_red': ['cmbd', 'heartbeat', '赤脉', '搏动'],
    'fx.rune_circle': ['fzsx', 'rune', 'circle', '法阵', '召唤'],
    'fx.static_burst': ['dxhb', 'static', '电雪花', '断讯'],
    'fx.cyberpunk': ['sbnh', 'cyberpunk', '赛博', '霓虹'],
    'fx.winter': ['ldhs', 'winter', '凛冬', '寒霜'],
    'fx.golden': ['hjsk', 'golden', '黄金时刻'],
    'fx.horror_bw': ['mpjh', 'horrorbw', '默片', '惊魂'],
    'curtain.split_diag': ['xlbm', 'diag', '斜裂', '闭幕'],
    'curtain.blinds_shut': ['bybh', 'blinds', '百叶'],
    'curtain.barn_door': ['sfth', 'barndoor', '双扉', '推合'],
    'curtain.heart_iris': ['xxbm', 'heart', '心形', '闭幕'],
    'act.shake_head': ['yt', 'shakehead', '摇头'],
    'act.bounce': ['hhqy', 'bounce', '欢呼', '雀跃'],
    'act.recoil': ['jthy', 'recoil', '惊退', '后仰'],
    'act.bow': ['jgzy', 'bow', '鞠躬', '致意'],
  };

  const localInitialsCache = new Map();
  let localCollator = null;
  const starts = [...'阿八擦搭蛾发噶哈击喀垃妈拿哦啪七然撒塌挖昔压匝'];
  const latin = 'abcdefghjklmnopqrstwxyz';

  function initials(text) {
    const raw = String(text || '');
    if (localInitialsCache.has(raw)) return localInitialsCache.get(raw);
    const out = MW.AvgTools?.initials
      ? MW.AvgTools.initials(raw)
      : (() => {
          if (!localCollator) localCollator = new Intl.Collator('zh-CN-u-co-pinyin', { sensitivity: 'base' });
          return [...raw].map((ch) => {
            if (!/\p{Script=Han}/u.test(ch)) return ch.toLowerCase();
            let i = 0;
            for (let n = 1; n < starts.length; n++) {
              if (localCollator.compare(ch, starts[n]) < 0) break;
              i = n;
            }
            return latin[i];
          }).join('');
        })();
    if (localInitialsCache.size > 1024) localInitialsCache.clear();
    localInitialsCache.set(raw, out);
    return out;
  }

  function compactIni(text) {
    return initials(text).replace(/[^a-z0-9]/g, '');
  }

  function loadRecent() {
    try {
      const arr = JSON.parse(localStorage.getItem(RECENT_KEY) || '[]');
      return Array.isArray(arr) ? arr.filter((x) => typeof x === 'string') : [];
    } catch (_) { return []; }
  }

  function saveRecent(key) {
    try {
      const list = [key, ...loadRecent().filter((x) => x !== key)].slice(0, MAX_RECENT);
      localStorage.setItem(RECENT_KEY, JSON.stringify(list));
    } catch (_) {}
  }

  function isSubsequence(q, target) {
    let qi = 0;
    for (let i = 0; i < target.length && qi < q.length; i++) {
      if (target[i] === q[qi]) qi++;
    }
    return qi === q.length;
  }

  function scoreEntry(entry, rawQ) {
    const q = rawQ.trim().toLowerCase();
    if (!q) return 1;
    const qc = q.replace(/\s+/g, '');
    const nameL = entry.nameL;
    const idL = entry.idL;
    const ini = entry.ini;
    const aliases = entry.aliases;

    if (nameL === q || ini === qc || aliases.includes(qc)) return 1000;
    if (ini.startsWith(qc)) return 900 - Math.min(200, ini.length - qc.length);
    if (aliases.some((a) => a.startsWith(qc))) return 860;
    if (nameL.startsWith(q)) return 820;
    if (nameL.includes(q)) return 700 - nameL.indexOf(q);
    if (ini.includes(qc)) return 640 - ini.indexOf(qc);
    if (aliases.some((a) => a.includes(qc))) return 600;
    if (idL.includes(qc)) return 520;
    if (entry.groupL.includes(q) || entry.groupIni.includes(qc)) return 360;
    if (qc.length >= 2 && isSubsequence(qc, ini)) return 300 - ini.length;
    if (entry.docL.includes(q)) return 180;
    return 0;
  }

  function buildEntries(cat, motionPresets, userPresets) {
    const entries = [];
    const groupNames = new Map();
    for (const g of cat?.groups || []) groupNames.set(g.id, g.name || g.id);

    const push = (e) => {
      const nameL = String(e.name || '').toLowerCase();
      const idL = String(e.id || '').toLowerCase();
      const groupL = String(e.groupName || '').toLowerCase();
      const docL = String(e.doc || '').toLowerCase();
      const ini = DISPLAY_INI[e.id] || compactIni(e.name);
      const groupIni = compactIni(e.groupName || '');
      const extra = EXTRA_ALIASES[e.id] || [];
      const aliases = [...new Set([...extra.map((x) => x.toLowerCase()), idL.split('.').pop() || ''])].filter(Boolean);
      entries.push({ ...e, nameL, idL, groupL, docL, ini, groupIni, aliases });
    };

    push({
      key: 'adjust:layer',
      kind: 'adjustLayer',
      id: 'adjust.layer',
      name: '调整图层',
      groupName: '常用合成',
      doc: '单层集中调节色相/饱和度/曝光/对比度/模糊/发光，作用于下方全部图层',
      badge: '◐',
      badgeCls: 'adj',
      global: true,
    });
    push({
      key: 'preset:memoryStack',
      kind: 'memoryStack',
      id: 'memory.stack',
      name: '调整图层 · 回忆色调',
      groupName: '常用合成',
      doc: '创建低饱和暖光发光调整图层（不拆分成多个色相/饱和度层）',
      badge: '◐',
      badgeCls: 'adj',
      global: true,
    });
    push({
      key: 'flip:flipX',
      kind: 'fx',
      id: 'transform.flipX',
      name: '水平翻转',
      groupName: '变换预设',
      doc: '新增独立特效图层：水平镜像下方全部画面，可单独启停、排序与裁剪时间区间',
      badge: '⇋',
      badgeCls: 'fx',
      global: true,
    });
    push({
      key: 'flip:flipY',
      kind: 'fx',
      id: 'transform.flipY',
      name: '垂直翻转',
      groupName: '变换预设',
      doc: '新增独立特效图层：垂直镜像下方全部画面，可单独启停、排序与裁剪时间区间',
      badge: '⇵',
      badgeCls: 'fx',
      global: true,
    });

    const seenFx = new Set();
    for (const fx of cat?.effects || []) {
      if (!fx || !fx.id || seenFx.has(fx.id)) continue;
      seenFx.add(fx.id);
      const isColor = !!MW.Cine?.adjustments?.has(fx.id) || String(fx.id).startsWith('color.');
      const isTitle = fx.tag === 'title' || !!fx.sample;
      push({
        key: (isColor ? 'color:' : 'fx:') + fx.id,
        kind: isColor ? 'color' : 'fx',
        id: fx.id,
        name: fx.name || fx.id,
        groupName: groupNames.get(fx.group) || (isColor ? '调色与光效' : isTitle ? '文字演出' : '演出效果'),
        doc: fx.doc || '',
        badge: isTitle ? 'T' : 'fx',
        badgeCls: isColor ? 'color' : isTitle ? 'text' : 'fx',
        global: !isColor && !String(fx.id).startsWith('act.'),
      });
    }

    for (const mp of motionPresets || []) {
      push({
        key: 'motion:' + mp.id,
        kind: 'motion',
        id: 'motion.' + mp.id,
        name: mp.name,
        groupName: '动作预设',
        doc: mp.desc || '',
        badge: '◆',
        badgeCls: 'motion',
        global: false,
      });
    }

    const items = cat?.items || [];
    items.forEach((it, idx) => {
      if (!it || it.kind === 'template') return;
      push({
        key: 'mine:' + (it.id || idx),
        kind: 'mine',
        idx,
        id: it.effectId || ('mine.' + idx),
        name: it.name || it.effectId || '预设',
        groupName: '我的预设',
        doc: it.builtIn ? '内置预设' : '用户保存预设',
        badge: '★',
        badgeCls: 'mine',
        global: true,
      });
    });

    for (const up of userPresets || []) {
      if (!up || !up.id) continue;
      push({
        key: 'userPreset:' + up.id,
        kind: 'userPreset',
        presetId: up.id,
        id: 'user.' + up.id,
        name: up.name || '动画预设',
        groupName: '我的动画预设',
        doc: `${up.effects?.length || 0} 个效果 · ${up.hasAnim ? '含动画' : '静态'}`,
        badge: '★',
        badgeCls: 'mine',
        global: false,
      });
    }

    return entries;
  }

  function createFxConsole(ctx = {}) {
    const esc = ctx.esc || ((s) => String(s == null ? '' : s));
    const getCatalog = ctx.getCatalog || (() => null);
    const getMotionPresets = ctx.getMotionPresets || (() => []);
    const getTarget = ctx.getTarget || (() => null);
    const onApply = ctx.onApply || (() => {});

    const getUserPresets = ctx.getUserPresets || (() => []);
    let overlay = null;
    let query = '';
    let activeCat = 'all';
    let activeIdx = 0;
    let entries = [];
    let entriesCat = null;
    let entriesSig = '';
    let visible = [];
    let prevFocus = null;

    function resolveEntries(cat) {
      const mps = getMotionPresets();
      const ups = getUserPresets();
      const sig = `${(cat?.items || []).map((x) => `${x?.id || ''}:${x?.name || ''}`).join('|')}#${mps.length}#${ups.map((x) => `${x?.id || ''}:${x?.name || ''}`).join('|')}`;
      if (entriesCat === cat && entriesSig === sig && entries.length) return entries;
      entriesCat = cat;
      entriesSig = sig;
      entries = buildEntries(cat, mps, ups);
      return entries;
    }

    function filtered() {
      const q = query.trim();
      const pool = activeCat === 'all' ? entries : entries.filter((e) => entryCategory(e) === activeCat);
      const limit = activeCat === 'all' ? MAX_SHOW : MAX_CAT_SHOW;
      const recent = loadRecent();
      const recentRank = new Map(recent.map((k, i) => [k, recent.length - i]));
      if (!q) {
        const picked = [];
        const used = new Set();
        for (const k of recent) {
          const hit = pool.find((e) => e.key === k);
          if (hit && !used.has(hit.key)) { picked.push({ entry: hit, recent: true }); used.add(hit.key); }
        }
        const defaults = ['adjust:layer', 'color:color.hue', 'color:color.saturation', 'color:color.exposure', 'color:color.blur', 'color:color.glow', 'preset:memoryStack', 'flip:flipX', 'flip:flipY', 'fx:fx.shake', 'fx:cine.sill', 'fx:cine.rain', 'fx:cine.dust', 'fx:cine.plume'];
        for (const k of defaults) {
          const hit = pool.find((e) => e.key === k);
          if (hit && !used.has(hit.key)) { picked.push({ entry: hit, recent: false }); used.add(hit.key); }
        }
        for (const e of pool) {
          if (picked.length >= limit) break;
          if (!used.has(e.key)) { picked.push({ entry: e, recent: false }); used.add(e.key); }
        }
        return { rows: picked.slice(0, limit), total: pool.length };
      }
      const matched = pool
        .map((e) => ({ entry: e, s: scoreEntry(e, q), r: recentRank.get(e.key) || 0, recent: recentRank.has(e.key) }))
        .filter((x) => x.s > 0)
        .sort((a, b) => b.s - a.s || b.r - a.r || a.entry.name.length - b.entry.name.length);
      return { rows: matched.slice(0, limit), total: matched.length };
    }

    function renderList() {
      if (!overlay) return;
      const res = filtered();
      visible = res.rows;
      if (activeIdx >= visible.length) activeIdx = Math.max(0, visible.length - 1);
      const listEl = overlay.querySelector('.cm-fxc-list');
      const countEl = overlay.querySelector('.cm-fxc-count');
      const target = getTarget();
      const targetName = target ? target.name : '未选中图层';
      overlay.querySelectorAll('[data-fxc-cat]').forEach((btn) => {
        const on = btn.dataset.fxcCat === activeCat;
        btn.classList.toggle('is-on', on);
        btn.setAttribute('aria-pressed', String(on));
      });
      if (countEl) {
        const catLabel = (CATS.find((c) => c[0] === activeCat) || CATS[0])[1];
        countEl.textContent = query.trim()
          ? `${catLabel} · 匹配 ${res.total} 项`
          : (activeCat === 'all'
            ? (visible.some((x) => x.recent) ? `最近使用 · 常用推荐（共 ${entries.length} 项）` : `常用推荐（共 ${entries.length} 项）`)
            : `${catLabel} · 显示 ${visible.length}/${res.total} 项`);
      }
      if (!visible.length) {
        listEl.innerHTML = `<div class="cm-fxc-empty">未找到「${esc(query)}」对应的特效，试试输入首字母（如 sx、bhd、bg、zp、tztc）</div>`;
        return;
      }
      const qLow = query.trim().toLowerCase().replace(/\s+/g, '');
      listEl.innerHTML = visible.map((row, idx) => {
        const e = row.entry;
        const hitIni = qLow && e.ini.includes(qLow);
        const dest = e.global ? '新建图层' : `→ ${targetName}`;
        return `<button type="button" class="cm-fxc-item${idx === activeIdx ? ' on' : ''}" data-fxc-idx="${idx}" role="option" aria-selected="${idx === activeIdx}">
          <em class="cm-fxc-badge is-${esc(e.badgeCls)}" aria-hidden="true">${esc(e.badge)}</em>
          <span class="cm-fxc-main">
            <b>${esc(e.name)}${row.recent ? '<small class="cm-fxc-rec">最近</small>' : ''}</b>
            <small class="cm-fxc-doc">${esc(e.groupName)}${e.doc ? ' · ' + esc(e.doc) : ''}</small>
          </span>
          <span class="cm-fxc-ini${hitIni ? ' hit' : ''}">${esc(e.ini)}</span>
          <span class="cm-fxc-dest">${esc(dest)}</span>
        </button>`;
      }).join('');
      const onEl = listEl.querySelector('.cm-fxc-item.on');
      if (onEl) onEl.scrollIntoView({ block: 'nearest' });
    }

    function applyIndex(idx, keepOpen = false) {
      const row = visible[idx];
      if (!row) return;
      saveRecent(row.entry.key);
      if (!keepOpen) close();
      try {
        onApply(row.entry);
      } catch (err) {
        MW.toast?.(err?.message || String(err), 'warn');
      }
      if (keepOpen) renderList();
    }

    function close() {
      if (!overlay) return;
      overlay.remove();
      overlay = null;
      window.removeEventListener('keydown', onWinKey, true);
      if (prevFocus && typeof prevFocus.focus === 'function') {
        try { prevFocus.focus({ preventScroll: true }); } catch (_) {}
      }
      prevFocus = null;
    }

    function onWinKey(e) {
      if (!overlay) return;
      if (e.isComposing) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        close();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && (e.code === 'Space' || e.key === ' ')) {
        e.preventDefault();
        e.stopPropagation();
        close();
        return;
      }
      if (!visible.length) return;
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        activeIdx = (activeIdx + 1) % visible.length;
        renderList();
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        activeIdx = (activeIdx - 1 + visible.length) % visible.length;
        renderList();
      } else if (e.key === 'Home') {
        e.preventDefault();
        activeIdx = 0;
        renderList();
      } else if (e.key === 'End') {
        e.preventDefault();
        activeIdx = visible.length - 1;
        renderList();
      } else if (e.key === 'Enter') {
        e.preventDefault();
        e.stopPropagation();
        applyIndex(activeIdx, !!e.shiftKey);
      }
    }

    function open() {
      const cat = getCatalog();
      if (!cat) {
        MW.toast?.('效果目录尚未加载完成', 'warn');
        return;
      }
      if (overlay) {
        const inp = overlay.querySelector('.cm-fxc-input');
        if (inp) { inp.focus(); inp.select(); }
        return;
      }
      prevFocus = document.activeElement;
      entries = resolveEntries(cat);
      query = '';
      activeCat = 'all';
      activeIdx = 0;

      const catCounts = {};
      for (const e of entries) {
        const c = entryCategory(e);
        catCounts[c] = (catCounts[c] || 0) + 1;
      }
      overlay = document.createElement('div');
      overlay.id = 'cmFxConsole';
      overlay.className = 'cm-fxc-backdrop';
      overlay.setAttribute('role', 'dialog');
      overlay.setAttribute('aria-modal', 'true');
      overlay.setAttribute('aria-label', 'FX 控制台');
      overlay.innerHTML = `<div class="cm-fxc-box">
        <div class="cm-fxc-top">
          <em class="cm-fxc-logo" aria-hidden="true">fx</em>
          <input type="text" class="cm-fxc-input" autocomplete="off" spellcheck="false" placeholder="搜索特效或首字母（sx 色相 / bhd 饱和度 / bg 曝光 / tztc 调整图层）" aria-label="搜索特效">
          <span class="cm-fxc-kbd">Ctrl+Space</span>
        </div>
        <div class="cm-fxc-cats" role="toolbar" aria-label="特效分类筛选">${CATS.map(([id, lbl]) => {
          const n = id === 'all' ? entries.length : (catCounts[id] || 0);
          return `<button type="button" class="cm-fxc-cat${id === 'all' ? ' is-on' : ''}" data-fxc-cat="${id}" aria-pressed="${id === 'all'}">${esc(lbl)} <i>${n}</i></button>`;
        }).join('')}</div>
        <div class="cm-fxc-meta"><span class="cm-fxc-count"></span><span class="grow"></span><span>↑↓ 选择 · Enter 添加 · Shift+Enter 连续添加 · Esc 关闭</span></div>
        <div class="cm-fxc-list" role="listbox"></div>
      </div>`;
      document.body.appendChild(overlay);
      window.addEventListener('keydown', onWinKey, true);

      overlay.addEventListener('click', (e) => {
        if (e.target === overlay) { close(); return; }
        const catBtn = e.target.closest('[data-fxc-cat]');
        if (catBtn) {
          activeCat = catBtn.dataset.fxcCat || 'all';
          activeIdx = 0;
          renderList();
          overlay.querySelector('.cm-fxc-input')?.focus();
          return;
        }
        const btn = e.target.closest('[data-fxc-idx]');
        if (btn) applyIndex(+btn.dataset.fxcIdx, !!e.shiftKey);
      });
      overlay.addEventListener('pointermove', (e) => {
        const btn = e.target.closest('[data-fxc-idx]');
        if (!btn) return;
        const idx = +btn.dataset.fxcIdx;
        if (idx !== activeIdx && overlay) {
          activeIdx = idx;
          overlay.querySelectorAll('.cm-fxc-item').forEach((el, i) => {
            const on = i === activeIdx;
            el.classList.toggle('on', on);
            el.setAttribute('aria-selected', String(on));
          });
        }
      });
      const input = overlay.querySelector('.cm-fxc-input');
      input.addEventListener('input', () => {
        query = input.value;
        activeIdx = 0;
        renderList();
      });

      renderList();
      requestAnimationFrame(() => input.focus());
    }

    function toggle() {
      if (overlay) close();
      else open();
    }

    function warm() {
      const cat = getCatalog();
      if (!cat) return;
      resolveEntries(cat);
    }

    return {
      open,
      close,
      toggle,
      warm,
      isOpen: () => !!overlay,
      initials,
      match: (q, cat) => buildEntries(cat || getCatalog(), getMotionPresets(), getUserPresets()).filter((e) => scoreEntry(e, q) > 0),
    };
  }

  MW.Features.Composer.createFxConsole = createFxConsole;
})();
