/* Layer: feature (stage)
 * Responsibility: 43 additional WebGL2 GPU shader filter definitions registered into MW.Optics (glitch, halation,
 *                 kuwahara, swirl, kaleido, prism, posterize, splittoning, tiltshift, nightvision, thermal, bloomgpu,
 *                 radialblur, vhs, godrays, rainglass, crosshatch, oldfilm, duotone, anaglyph, waterripple, hexmosaic,
 *                 lightleak, inkwash, caustics, orton, frosted, chromawave, sketchbook, emboss, solarize, retropal,
 *                 focuspulse, watercolor, blueprint, neonedge, anamorphic, frostedge, infrared, ledmatrix, filmweave,
 *                 prismtunnel, comicink).
 * Depends on: none (pure metadata consumed by optics.js / cine.js / fx-console.js / movie.html).
 * Exposes: MW.Features.Stage.OpticsExtra = { register(add, helpers), STACKS }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function register(add, { num, menu, color, center, amount, angle, scale }) {
    add(0, 'glitch', '故障撕裂 · Glitch', 1.6,
      'GPU 着色器：水平块撕裂、RGB 色道错位、扫描条带与随机闪帧，适合克苏鲁掉 SAN、赛博与信号中断。',
      amount(0.75), num('split', '色差 px', 24, 0, 90, 1), scale(34, 8, 120, '撕裂块高'),
      { key: 'speed', name: '跳变速度', default: 1.2, min: 0.1, max: 5, step: 0.05, type: 'number' },
      color('#52f2ff'));
    add(1, 'swirl', '漩涡扭曲 · Swirl', 2.4,
      'GPU 着色器：围绕指定中心平滑旋转扭曲空间，适合催眠、幻境、空间传送与精神崩溃。',
      amount(0.85), num('radius', '漩涡半径', 0.58, 0.1, 1.3, 0.01),
      num('angle', '扭曲角 °', 180, -540, 540, 5), ...center());
    add(1, 'kaleido', '万花筒 · Kaleido', 3.2,
      'GPU 着色器：极坐标 N 瓣镜像对称与旋转流速，适合梦境、咒术阵与万花筒转折。',
      amount(0.95), num('segments', '瓣数', 6, 3, 16, 1), angle(15),
      { key: 'speed', name: '旋转速度', default: 0.65, min: -4, max: 4, step: 0.05, type: 'number' },
      ...center());
    add(1, 'tiltshift', '移轴微缩 · Tilt-Shift', 4.0,
      'GPU 着色器：沿自定义焦带虚化前后景并轻提饱和度，让全景地图与建筑镜头拥有微缩模型质感。',
      amount(0.9), num('focus', '清晰带宽度', 0.24, 0.05, 0.65, 0.01),
      num('radius', '虚化半径 px', 18, 2, 48, 1), angle(0),
      num('sat', '微缩鲜艳', 0.35, 0, 1, 0.05), ...center());
    add(2, 'halation', '胶片光晕 · Halation', 3.8,
      'GPU 着色器：真实提取胶片高光并向四周溢出暖红橙光晕，大幅提升画面电影质感。',
      amount(0.75), num('threshold', '高光阈值', 0.62, 0.15, 0.95, 0.01),
      num('radius', '扩散半径 px', 28, 4, 72, 1), color('#ff4a1e'));
    add(2, 'kuwahara', '油画笔触 · Kuwahara', 3.5,
      'GPU 着色器：四象限桑原非写实滤波器，保留清晰结构轮廓并柔化色块，适合回忆与绘本剧场。',
      amount(0.95), num('radius', '笔触半径', 4, 1, 5, 1), scale(2.2, 0.8, 4, '笔触尺度'));
    add(2, 'posterize', '漫画分色 · Posterize', 3.0,
      'GPU 着色器：平滑色调分离并可选叠加墨线描边，一键切换美漫/波普分镜风格。',
      amount(0.92), num('levels', '色阶数', 5, 2, 16, 1),
      num('edge', '墨线强度', 0.38, 0, 1, 0.05), scale(1.5, 1, 6, '线宽'), color('#151320'));
    add(2, 'splittoning', '分离色调 · Split Tone', 4.0,
      'GPU 着色器：达芬奇式阴影/高光双色分离与平衡点调节，轻松建立高级电影色彩基调。',
      amount(0.85), color('#183a68'), { key: 'color2', name: '高光色', default: '#ffc27a', type: 'color' },
      num('balance', '明暗平衡', 0, -1, 1, 0.05), num('contrast', '反差微调', 0.12, -0.5, 1, 0.05));
    add(2, 'nightvision', '夜视仪 · Night Vision', 3.6,
      'GPU 着色器：磷光夜视、动态雪花颗粒、扫描线与光学圆筒暗角，跑团侦查与潜入神器。',
      amount(0.95), menu('mode', '磷光色调', ['荧光绿', '琥珀磷光', '冷蓝微光']),
      num('grain', '噪点颗粒', 0.65, 0, 1, 0.05), num('vignette', '圆筒暗角', 0.85, 0, 1, 0.05),
      { key: 'speed', name: '闪烁流速', default: 1, min: 0, max: 4, step: 0.1, type: 'number' });
    add(2, 'thermal', '热成像 · Thermal', 3.4,
      'GPU 着色器：红外伪彩色热感应映射（铁红红外 / 极光光谱 / 黑白热感），适合科幻与搜查演出。',
      amount(0.95), menu('palette', '热感色板', ['铁红红外', '极光光谱', '黑白热感']),
      num('contrast', '热感反差', 1.25, 0.5, 2.5, 0.05));
    add(3, 'prism', '棱镜色散 · Prism', 2.4,
      'GPU 着色器：六波段光谱径向折射色散，呈现梦幻彩虹边缘与觉醒张力。',
      amount(0.8), num('distance', '色散 px', 20, 1, 80, 1), angle(18), ...center());
    add(3, 'bloomgpu', '电影柔光 · GPU Bloom', 3.6,
      'GPU 着色器：多环高斯权重高光溢出泛光，比传统 2D 模糊更干净通透、可染暖/冷高光色。',
      amount(0.75), num('threshold', '高光门槛', 0.55, 0.1, 0.95, 0.01),
      num('radius', '光晕半径 px', 32, 6, 72, 1), color('#ffebd2'));
    add(1, 'radialblur', '径向冲击模糊 · Radial Blur', 1.4,
      'GPU 着色器：从画面中心向外高速放射模糊（透明层防黑边），暴击、大招、疾驰与震惊瞬间神器。',
      amount(0.78), num('spread', '冲击强度', 0.65, 0.05, 2.0, 0.05), ...center());
    add(0, 'vhs', 'VHS 磁带 · Analog Tape', 2.4,
      'GPU 着色器：模拟录像带水平晃动、滚动磁迹雪花、色度渗色与扫描线，克苏鲁/伪纪录片调查演出利器。',
      amount(0.88), num('wobble', '抖动幅度', 4.5, 0, 16, 0.5),
      num('noise', '磁迹噪点', 0.8, 0, 2, 0.05),
      { key: 'speed', name: '走带速度', default: 1, min: 0.1, max: 4, step: 0.05, type: 'number' });
    add(3, 'godrays', '体积神光 · God Rays', 4.2,
      'GPU 着色器：沿光源中心放射 14 步体积丁达尔光束（支持透明图层发光），适合觉醒、晨曦与神殿场景。',
      amount(0.8), num('threshold', '采光阈值', 0.45, 0.05, 0.95, 0.01),
      num('density', '光束密度', 0.85, 0.1, 2.0, 0.05),
      num('decay', '衰减系数', 0.92, 0.72, 0.99, 0.01),
      color('#ffe2a8'), ...center());
    add(1, 'rainglass', '雨滴玻璃 · Rain Glass', 4.0,
      'GPU 着色器：镜头玻璃上生成动态滑落雨滴、折射拖尾与轻微水汽雾化，雨夜窗口与侦探氛围神技。',
      amount(0.9), num('density', '雨滴密度', 1.0, 0.4, 2.4, 0.1),
      num('blur', '雾化柔焦', 0.55, 0, 1, 0.05),
      { key: 'speed', name: '滑落速度', default: 1, min: 0.1, max: 3, step: 0.05, type: 'number' });
    add(2, 'crosshatch', '钢笔素描 · Crosshatch', 3.4,
      'GPU 着色器：三向对角钢笔排线与墨线轮廓提取，一键把画面变成侦探手记/漫画草稿回忆分镜。',
      amount(0.94), scale(1.8, 0.8, 4.5, '排线粗细'),
      num('edge', '轮廓强度', 0.85, 0, 1.5, 0.05),
      color('#1f1a24'), { key: 'color2', name: '纸面底色', default: '#f4ead2', type: 'color' });
    add(2, 'oldfilm', '老电影划痕 · Old Film', 3.6,
      'GPU 着色器：复古放映机抖动、闪烁、竖向划痕、灰尘斑点与暖棕褪色暗角，适合历史档案与旧梦闪回。',
      amount(0.88), num('scratches', '划痕尘点', 0.75, 0, 2, 0.05),
      num('flicker', '闪烁强度', 0.65, 0, 2, 0.05),
      { key: 'speed', name: '放映帧率', default: 1, min: 0.2, max: 3, step: 0.1, type: 'number' });
    add(2, 'duotone', '双色映射 · Duotone', 3.8,
      'GPU 着色器：将明暗映射到阴影/高光双色阶，营造波普海报、闪回剪影与戏剧化章回视觉。',
      amount(0.92), color('#1b1240'), { key: 'color2', name: '高光色', default: '#ffcf6b', type: 'color' },
      num('contrast', '反差强度', 1.25, 0.4, 2.8, 0.05));
    add(0, 'anaglyph', '红青立体 · Anaglyph', 1.8,
      'GPU 着色器：电影级红青双色视差偏移重影（透明图层防黑边），惊悚、精神错乱与赛博演出利器。',
      amount(0.88), num('distance', '偏移距离 px', 18, 1, 72, 1), angle(0));
    add(1, 'waterripple', '水波涟漪 · Water Ripple', 2.6,
      'GPU 着色器：围绕中心扩散的动态同心水波折射（带阻尼衰减），适合入梦、水下与回忆转场。',
      amount(0.82), num('freq', '波纹密度', 28, 6, 80, 1),
      num('decay', '衰减系数', 1.6, 0.2, 5.0, 0.1),
      { key: 'speed', name: '扩散速度', default: 1.0, min: -4, max: 4, step: 0.1, type: 'number' },
      ...center());
    add(1, 'hexmosaic', '六边形马赛克 · Hex Mosaic', 3.0,
      'GPU 着色器：轴向六边形蜂巢采样与可选格线勾勒，适合结界、科幻屏蔽与风格化遮罩。',
      amount(0.95), scale(22, 6, 72, '六边半径'),
      num('edge', '蜂巢描边', 0.25, 0, 1, 0.05), color('#162436'));
    add(3, 'lightleak', '电影漏光 · Light Leak', 3.6,
      'GPU 着色器：柔和斜向琥珀/洋红胶片漏光扫过画框边缘，提升开场蒙太奇与怀旧回忆氛围。',
      amount(0.72), color('#ff7a2b'), { key: 'color2', name: '次漏光色', default: '#ff3d8c', type: 'color' },
      angle(32), num('spread', '扩散范围', 0.78, 0.2, 1.6, 0.05),
      { key: 'speed', name: '流动速度', default: 0.8, min: 0, max: 3, step: 0.05, type: 'number' });
    add(2, 'inkwash', '水墨宣纸 · Ink Wash', 3.8,
      'GPU 着色器：水墨阶调晕染、宣纸纤维肌理与墨线勾边，适合古风、东方怪谈与残卷闪回。',
      amount(0.92), scale(1.6, 0.6, 4.0, '纹理尺度'),
      num('edge', '墨线强度', 0.9, 0, 1.8, 0.05),
      color('#1a1822'), { key: 'color2', name: '宣纸底色', default: '#f1e6cf', type: 'color' });
    add(3, 'caustics', '水下焦散 · Caustics', 4.0,
      'GPU 着色器：双层波前干涉焦散光斑与轻微水波折射，适合深海、水族馆、拉莱耶与梦境水景。',
      amount(0.78), scale(1.2, 0.4, 3.0, '波纹尺度'),
      num('contrast', '焦散锐度', 1.6, 0.5, 3.5, 0.05),
      { key: 'speed', name: '波动速度', default: 0.9, min: 0, max: 3, step: 0.05, type: 'number' },
      color('#6ceeff'));
    add(3, 'orton', '梦幻柔焦 · Orton Glow', 3.6,
      'GPU 着色器：摄影级 Orton 叠光柔焦（多环虚化 × 柔对比筛光），营造告白、晨曦与神迹氛围。',
      amount(0.82), num('radius', '柔焦半径 px', 24, 4, 64, 1),
      num('boost', '高光增益', 1.25, 0.4, 2.5, 0.05), color('#ffe8d6'));
    add(1, 'frosted', '毛玻璃雾化 · Frosted Glass', 3.2,
      'GPU 着色器：确定性随机抖动磨砂毛玻璃与轻凝水高光，适合门外窥视、悬疑遮挡与转场揭幕。',
      amount(0.88), num('spread', '雾化扩散 px', 18, 2, 56, 1),
      scale(1.5, 0.5, 5.0, '颗粒粗糙'), color('#dbeeff'));
    add(0, 'chromawave', '幻觉波纹 · Chroma Wave', 2.2,
      'GPU 着色器：正弦波浪位移与 RGB 分相色散（透明图层防黑边），掉 SAN、催眠与精神波动神器。',
      amount(0.84), num('freq', '波频', 18, 4, 60, 1),
      num('split', '色差 px', 16, 0, 64, 1),
      { key: 'speed', name: '流动速度', default: 1.1, min: -3, max: 3, step: 0.05, type: 'number' });
    add(2, 'sketchbook', '彩铅绘本 · Sketchbook', 3.6,
      'GPU 着色器：柔化彩铅色块、暖纸纤维与双斜向排线勾边，适合日常手帐与温暖回忆章回。',
      amount(0.92), scale(1.8, 0.8, 4.5, '笔触粗细'),
      num('edge', '轮廓描边', 0.78, 0, 1.6, 0.05),
      color('#2a2232'), { key: 'color2', name: '纸面底色', default: '#f5ebd6', type: 'color' });
    add(2, 'emboss', '浮雕压印 · Emboss', 3.4,
      'GPU 着色器：方向性凹凸石雕光影浮雕，适合遗迹铭文、蜡印徽章与古墓线索揭示。',
      amount(0.92), angle(45), scale(2.4, 1.0, 8.0, '浮雕深度'),
      num('colorMix', '原色保留', 0.25, 0, 1, 0.05), color('#c8c2b4'));
    add(2, 'solarize', '暗房反转 · Solarize', 2.8,
      'GPU 着色器：曼雷式中途曝光（Sabattier）高光反转，适合梦魇、高热幻觉与超现实转场。',
      amount(0.92), num('threshold', '反转阈值', 0.5, 0.05, 0.95, 0.02),
      num('soft', '过渡柔化', 0.14, 0.02, 0.45, 0.01), color('#ffd2a8'));
    add(2, 'retropal', '复古色板 · Retro Palette', 3.2,
      'GPU 着色器：像素块量化并映射到四色复古调色板（GameBoy 翠绿 / 琥珀终端 / 冰蓝电波 / 黑白胶版）。',
      amount(0.95), menu('palette', '复古色板', ['GameBoy 翠绿', '琥珀终端', '冰蓝电波', '黑白胶版']),
      scale(6, 2, 24, '像素大小'));
    add(1, 'focuspulse', '呼吸聚焦 · Focus Pulse', 3.0,
      'GPU 着色器：周期性镜头呼吸微推拉、色差边缘与晕影聚焦，适合悬疑审讯与告白屏息瞬间。',
      amount(0.85), num('speed', '呼吸频率', 1.2, 0.2, 4.0, 0.05),
      num('depth', '呼吸强度', 0.85, 0.1, 2.0, 0.05), color('#120c1c'), ...center());
    add(2, 'watercolor', '水彩湿画 · Watercolor', 3.8,
      'GPU 着色器：有机湿画颜料晕染、边缘积色与棉浆纸纹，适合治愈日常与梦境回忆插画。',
      amount(0.92), scale(1.6, 0.6, 4.0, '晕染尺度'),
      num('edge', '积色边缘', 0.85, 0, 1.8, 0.05), color('#f5efe0'));
    add(2, 'blueprint', '蓝图图纸 · Blueprint', 3.6,
      'GPU 着色器：普鲁士蓝氰版工程蓝图、坐标网格与白色 Sobel 轮廓线，适合侦探勘察与机关解析。',
      amount(0.94), scale(1.5, 0.8, 4.0, '网格尺度'),
      num('edge', '轮廓线强', 0.9, 0, 1.8, 0.05),
      color('#0f386b'), { key: 'color2', name: '线条颜色', default: '#eef6ff', type: 'color' });
    add(0, 'neonedge', '霓虹描边 · Neon Edge', 2.6,
      'GPU 着色器：暗调背景上叠加双色发光霓虹轮廓线，赛博朋克、黑客潜入与异能觉醒利器。',
      amount(0.92), scale(1.8, 0.8, 4.0, '描边宽度'),
      num('edge', '轮廓亮度', 1.8, 0.5, 3.5, 0.1),
      num('bgDim', '底图压暗', 0.22, 0, 1, 0.05),
      color('#28f0ff'), { key: 'color2', name: '渐变副色', default: '#ff38c8', type: 'color' });
    add(3, 'anamorphic', '宽银幕耀斑 · Anamorphic', 3.2,
      'GPU 着色器：科幻电影式水平变形宽银幕眩光拉丝，一键拉升灯光与金属高光质感。',
      amount(0.84), num('threshold', '高光阈值', 0.58, 0.15, 0.95, 0.02),
      num('intensity', '眩光强度', 1.2, 0.2, 2.5, 0.05),
      scale(1.2, 0.5, 3.0, '拉丝长度'), color('#58b4ff'));
    add(3, 'frostedge', '霜花凝镜 · Frost Edge', 4.0,
      'GPU 着色器：晶莹冰霜自画框边缘蔓延并带折射与冰晶星芒，适合严冬雪夜与冰封结界。',
      amount(0.88), num('reach', '凝霜范围', 0.72, 0.15, 1.3, 0.05),
      scale(1.4, 0.6, 3.5, '冰晶尺度'), color('#d6f0ff'));
    add(2, 'infrared', '红外胶片 · Aerochrome', 3.4,
      'GPU 着色器：经典柯达红外假彩映射（绿意转为绯红、晴空化作幽暗），打造异界秘境色调。',
      amount(0.92), num('contrast', '反差强度', 1.2, 0.5, 2.2, 0.05), color('#44081a'));
    add(0, 'ledmatrix', 'LED 点阵 · LED Matrix', 3.0,
      'GPU 着色器：圆形发光二极管广告牌点阵屏幕，适合都市巨幕、监控室与赛博演出。',
      amount(0.94), scale(10, 4, 28, '点阵间距'),
      num('glow', '发光亮度', 0.8, 0, 2.0, 0.05));
    add(2, 'filmweave', '片门微抖 · Film Weave', 3.8,
      'GPU 着色器：复古电影放映机片门微抖、圆角画幅遮罩与暖色闪烁，适合历史档案回放。',
      amount(0.9), num('jitter', '抖动幅度', 1.0, 0, 3.0, 0.05));
    add(1, 'prismtunnel', '棱镜隧道 · Prism Tunnel', 2.4,
      'GPU 着色器：对数螺旋径向漩涡与三色光谱色散，适合时空穿越、失重坠落与掉 SAN 幻境。',
      amount(0.86), num('rings', '波环密度', 4.5, 1.0, 12.0, 0.1),
      num('speed', '穿梭速度', 0.85, -3.0, 3.0, 0.05), ...center());
    add(2, 'comicink', '日漫网点 · Manga Tone', 3.4,
      'GPU 着色器：双层 45° 斜向漫画网点与锐利墨线轮廓，一键呈现黑白日漫分镜张力。',
      amount(0.95), scale(1.6, 0.8, 4.0, '网点粗细'),
      num('edge', '墨线强度', 0.95, 0, 2.0, 0.05),
      color('#121018'), { key: 'color2', name: '纸面底色', default: '#f7f4eb', type: 'color' });
  }

  const STACKS = [
    {
      id: 'cinemaFilm',
      name: '组合 · 电影胶片感',
      alias: 'dyjp film halation lut',
      doc: '一键叠加「青橙电影 LUT + 胶片光晕」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '青橙电影', p: { look: '青橙电影', amount: '0.78' } },
        { fx: 'cine.halation', name: '胶片光晕', p: { amount: '0.62', threshold: '0.64', radius: '28', color: '#ff4a1e' } },
      ],
    },
    {
      id: 'sanDrop',
      name: '组合 · 克苏鲁掉SAN',
      alias: 'ksl san glitch cthulhu',
      doc: '一键叠加「克苏鲁幽绿 LUT + 故障撕裂」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '克苏鲁幽绿', p: { look: '克苏鲁幽绿', amount: '0.82' } },
        { fx: 'cine.glitch', name: '故障撕裂', p: { amount: '0.62', split: '26', scale: '30', speed: '1.3', color: '#62ffc4' } },
      ],
    },
    {
      id: 'ukiyoOil',
      name: '组合 · 和风油画绘本',
      alias: 'hfyh oil ukiyo kuwahara',
      doc: '一键叠加「和风浮世绘 LUT + 油画笔触」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '和风浮世绘', p: { look: '和风浮世绘', amount: '0.85' } },
        { fx: 'cine.kuwahara', name: '油画笔触', p: { amount: '0.82', radius: '3', scale: '1.5' } },
      ],
    },
    {
      id: 'cyberPrism',
      name: '组合 · 蒸汽波棱镜',
      alias: 'zqb cyber prism vaporwave',
      doc: '一键叠加「蒸汽波紫青 LUT + 棱镜色散」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '蒸汽波紫青', p: { look: '蒸汽波紫青', amount: '0.78' } },
        { fx: 'cine.prism', name: '棱镜色散', p: { amount: '0.65', distance: '22', angle: '18' } },
      ],
    },
    {
      id: 'miniatureMap',
      name: '组合 · 微缩沙盘镜头',
      alias: 'wxsp tiltshift map dof',
      doc: '一键添加「移轴微缩」焦点景深与轻提鲜艳',
      layers: [
        { fx: 'cine.tiltshift', name: '移轴微缩', p: { amount: '0.92', focus: '0.26', radius: '20', sat: '0.4' } },
      ],
    },
    {
      id: 'nightRecon',
      name: '组合 · 夜视侦查镜',
      alias: 'yszc nightvision recon',
      doc: '一键添加「夜视仪」荧光绿磷光与光学圆筒暗角',
      layers: [
        { fx: 'cine.nightvision', name: '夜视仪', p: { amount: '0.95', mode: '荧光绿', grain: '0.65', vignette: '0.88' } },
      ],
    },
    {
      id: 'critImpact',
      name: '组合 · 暴击冲击帧',
      alias: 'bjcjz crit impact radialblur',
      doc: '一键叠加「径向冲击模糊 + 棱镜色散 + 胶片光晕」，单次撤销',
      layers: [
        { fx: 'cine.radialblur', name: '径向冲击', p: { amount: '0.78', spread: '0.75' } },
        { fx: 'cine.prism', name: '冲击色散', p: { amount: '0.45', distance: '16', angle: '0' } },
        { fx: 'cine.halation', name: '冲击光晕', p: { amount: '0.58', threshold: '0.58', radius: '30', color: '#ff5228' } },
      ],
    },
    {
      id: 'analogTape',
      name: '组合 · VHS 异常录像',
      alias: 'vhs analog tape yclx',
      doc: '一键叠加「VHS 磁带 + 分离色调」，单次撤销',
      layers: [
        { fx: 'cine.vhs', name: 'VHS 磁带', p: { amount: '0.88', wobble: '5', noise: '0.9', speed: '1.1' } },
        { fx: 'cine.splittoning', name: '录像色调', p: { amount: '0.45', color: '#142a40', color2: '#d9c698', balance: '-0.1', contrast: '0.15' } },
      ],
    },
    {
      id: 'sacredDawn',
      name: '组合 · 圣光降临',
      alias: 'sgjl godrays sacred dawn',
      doc: '一键叠加「暮紫幻境 LUT + 体积神光 + 电影柔光」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '暮紫幻境', p: { look: '暮紫幻境', amount: '0.55' } },
        { fx: 'cine.godrays', name: '体积神光', p: { amount: '0.82', threshold: '0.42', density: '0.95', decay: '0.93', color: '#ffe4ad' } },
        { fx: 'cine.bloomgpu', name: '电影柔光', p: { amount: '0.52', threshold: '0.58', radius: '36', color: '#fff1d6' } },
      ],
    },
    {
      id: 'sketchDiary',
      name: '组合 · 侦探手记',
      alias: 'ztsj sketch diary crosshatch',
      doc: '一键叠加「老报纸泛黄 LUT + 钢笔素描」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '老报纸泛黄', p: { look: '老报纸泛黄', amount: '0.68' } },
        { fx: 'cine.crosshatch', name: '钢笔素描', p: { amount: '0.88', scale: '1.8', edge: '0.9', color: '#1f1a24', color2: '#f4ead2' } },
      ],
    },
    {
      id: 'posterDuo',
      name: '组合 · 双色海报',
      alias: 'sshb poster duotone crosshatch',
      doc: '一键叠加「双色映射 + 钢笔素描」，单次撤销',
      layers: [
        { fx: 'cine.duotone', name: '双色映射', p: { amount: '0.9', color: '#1e1042', color2: '#ffd068', contrast: '1.35' } },
        { fx: 'cine.crosshatch', name: '海报排线', p: { amount: '0.45', scale: '2.2', edge: '1.05', color: '#120a24', color2: '#fff0c8' } },
      ],
    },
    {
      id: 'dreamRipple',
      name: '组合 · 水波旧梦',
      alias: 'sbjm dream ripple lightleak',
      doc: '一键叠加「水波涟漪 + 电影漏光」，单次撤销',
      layers: [
        { fx: 'cine.waterripple', name: '水波涟漪', p: { amount: '0.72', freq: '26', decay: '1.5', speed: '0.9' } },
        { fx: 'cine.lightleak', name: '回忆漏光', p: { amount: '0.68', color: '#ff8a3d', color2: '#ff4296', angle: '28', spread: '0.85', speed: '0.6' } },
      ],
    },
    {
      id: 'scrollInk',
      name: '组合 · 古风残卷',
      alias: 'gfcj ink scroll sumi',
      doc: '一键叠加「老报纸泛黄 LUT + 水墨宣纸」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '老报纸泛黄', p: { look: '老报纸泛黄', amount: '0.52' } },
        { fx: 'cine.inkwash', name: '水墨宣纸', p: { amount: '0.88', scale: '1.5', edge: '0.95', color: '#1a1822', color2: '#f1e6cf' } },
      ],
    },
    {
      id: 'abyssCaustic',
      name: '组合 · 深海秘境',
      alias: 'shmj abyss caustic underwater',
      doc: '一键叠加「深海幽影 LUT + 水下焦散 + 体积神光」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '深海幽影', p: { look: '深海幽影', amount: '0.65' } },
        { fx: 'cine.caustics', name: '水下焦散', p: { amount: '0.78', scale: '1.2', contrast: '1.6', speed: '0.9', color: '#6ceeff' } },
        { fx: 'cine.godrays', name: '海面神光', p: { amount: '0.45', threshold: '0.48', density: '0.75', decay: '0.92', color: '#9cf2ff' } },
      ],
    },
    {
      id: 'dreamOrton',
      name: '组合 · 微光告白',
      alias: 'wggb orton dream confession',
      doc: '一键叠加「樱花粉调 LUT + 梦幻柔焦 + 电影漏光」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '樱花粉调', p: { look: '樱花粉调', amount: '0.55' } },
        { fx: 'cine.orton', name: '梦幻柔焦', p: { amount: '0.76', radius: '26', boost: '1.28', color: '#ffe8d6' } },
        { fx: 'cine.lightleak', name: '柔暖漏光', p: { amount: '0.48', color: '#ffb87a', color2: '#ff78a8', angle: '26', spread: '0.9', speed: '0.5' } },
      ],
    },
    {
      id: 'relicStone',
      name: '组合 · 古迹拓印',
      alias: 'gjty relic emboss stone',
      doc: '一键叠加「经典黑白 LUT + 浮雕压印」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '经典黑白', p: { look: '经典黑白', amount: '0.55' } },
        { fx: 'cine.emboss', name: '浮雕压印', p: { amount: '0.9', angle: '45', scale: '2.6', colorMix: '0.18', color: '#c8c2b4' } },
      ],
    },
    {
      id: 'feverDream',
      name: '组合 · 暗房异梦',
      alias: 'afym fever solarize dream',
      doc: '一键叠加「暮紫幻境 LUT + 暗房反转 + 胶片光晕」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '暮紫幻境', p: { look: '暮紫幻境', amount: '0.45' } },
        { fx: 'cine.solarize', name: '暗房反转', p: { amount: '0.88', threshold: '0.48', soft: '0.14', color: '#ffd2a8' } },
        { fx: 'cine.halation', name: '暗房光晕', p: { amount: '0.52', threshold: '0.56', radius: '28', color: '#ff5238' } },
      ],
    },
    {
      id: 'cyberNeon',
      name: '组合 · 霓虹轮廓',
      alias: 'nhlk cyber neon edge',
      doc: '一键叠加「赛博霓虹 LUT + 霓虹描边」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '赛博霓虹', p: { look: '赛博霓虹', amount: '0.55' } },
        { fx: 'cine.neonedge', name: '霓虹描边', p: { amount: '0.9', scale: '1.8', edge: '1.85', bgDim: '0.25', color: '#28f0ff', color2: '#ff38c8' } },
      ],
    },
    {
      id: 'scifiLens',
      name: '组合 · 科幻宽银幕',
      alias: 'khkym scifi anamorphic flare',
      doc: '一键叠加「冷夜色调 LUT + 宽银幕耀斑 + 胶片光晕」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '冷夜色调', p: { look: '冷夜色调', amount: '0.62' } },
        { fx: 'cine.anamorphic', name: '宽银幕耀斑', p: { amount: '0.86', threshold: '0.52', intensity: '1.35', scale: '1.3', color: '#58b4ff' } },
        { fx: 'cine.halation', name: '科幻光晕', p: { amount: '0.45', threshold: '0.62', radius: '26', color: '#3898ff' } },
      ],
    },
    {
      id: 'frozenGlass',
      name: '组合 · 凛冬霜境',
      alias: 'ldsj frozen frost snow',
      doc: '一键叠加「雪国冰蓝 LUT + 霜花凝镜」，单次撤销',
      layers: [
        { fx: 'cine.lut', name: '雪国冰蓝', p: { look: '雪国冰蓝', amount: '0.65' } },
        { fx: 'cine.frostedge', name: '霜花凝镜', p: { amount: '0.88', reach: '0.78', scale: '1.4', color: '#d6f0ff' } },
      ],
    },
    {
      id: 'aeroDream',
      name: '组合 · 红外异界',
      alias: 'hwyj infrared aerochrome',
      doc: '一键叠加「红外胶片 + 电影漏光」，单次撤销',
      layers: [
        { fx: 'cine.infrared', name: '红外胶片', p: { amount: '0.92', contrast: '1.25', color: '#44081a' } },
        { fx: 'cine.lightleak', name: '异界漏光', p: { amount: '0.42', color: '#ff4878', color2: '#ffb848', angle: '22', spread: '0.8', speed: '0.6' } },
      ],
    },
    {
      id: 'mangaDraft',
      name: '组合 · 热血漫稿',
      alias: 'rxmg manga comicink',
      doc: '一键叠加「日漫网点 + 锐化细节」，单次撤销',
      layers: [
        { fx: 'cine.comicink', name: '日漫网点', p: { amount: '0.95', scale: '1.5', edge: '1.05', color: '#121018', color2: '#f7f4eb' } },
        { fx: 'cine.sharpen', name: '线条锐化', p: { amount: '0.45', scale: '1.5' } },
      ],
    },
  ];

  MW.Features.Stage.OpticsExtra = { register, STACKS };
})();
