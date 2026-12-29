/* Layer: feature (stage)
 * Responsibility: Four additional deterministic procedural TRPG backdrops (20 -> 24 total):
 *                 observatory (星空天文台), bamboo (月下竹林), castle (古堡悬崖), bridge (雾夜石拱桥).
 *                 Zero shadowBlur, deterministic seeded placement, suitable for live stage & offline movie render.
 * Depends on: injected ctx { width, height, seeded }.
 * Exposes: MW.Features.Stage.createNightBackgrounds(ctx) -> { paintObservatory, paintBamboo, paintCastle, paintBridge }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createNightBackgrounds(ctx = {}) {
    const W = Number(ctx.width) || 1920, H = Number(ctx.height) || 1080;
    const seeded = typeof ctx.seeded === 'function'
      ? ctx.seeded
      : (i, k = 1) => { const x = Math.sin((i + 1) * 12.9898 + k * 78.233) * 43758.5453; return x - Math.floor(x); };

    function paintObservatory(g, t = 0) {
      // 深邃星夜穹顶缝 + 银河微光 + 黄铜天文望远镜剪影 + 红色值班控制台微光
      const sky = g.createLinearGradient(0, 0, 0, H);
      sky.addColorStop(0, '#040814'); sky.addColorStop(0.58, '#0c1830'); sky.addColorStop(1, '#121828');
      g.fillStyle = sky; g.fillRect(0, 0, W, H);

      // 银河斜带
      g.save();
      g.translate(960, 360); g.rotate(-0.42);
      const milky = g.createRadialGradient(0, 0, 40, 0, 0, 560);
      milky.addColorStop(0, 'rgba(138,176,245,0.22)');
      milky.addColorStop(0.45, 'rgba(104,96,196,0.12)');
      milky.addColorStop(1, 'rgba(10,16,38,0)');
      g.fillStyle = milky; g.fillRect(-620, -240, 1240, 480);
      g.restore();

      // 星海
      for (let i = 0; i < 160; i++) {
        const sx = 320 + seeded(i, 1) * 1280;
        const sy = seeded(i, 2) * 700;
        const tw = 0.45 + 0.55 * Math.sin(t * 0.08 + i * 1.7);
        const r = seeded(i, 3) > 0.9 ? 2.6 : 1.1 + seeded(i, 4) * 1.2;
        g.fillStyle = `rgba(232,242,255,${(tw * 0.85).toFixed(3)})`;
        g.beginPath(); g.arc(sx, sy, r, 0, Math.PI * 2); g.fill();
      }
      // 土星光环小景
      g.save(); g.translate(1140, 220); g.rotate(-0.28);
      g.strokeStyle = 'rgba(238,214,172,0.58)'; g.lineWidth = 4;
      g.beginPath(); g.ellipse(0, 0, 42, 11, 0, 0, Math.PI * 2); g.stroke();
      g.fillStyle = '#e8d09e'; g.beginPath(); g.arc(0, 0, 18, 0, Math.PI * 2); g.fill();
      g.restore();

      // 左右拱形金属观测穹顶壳体
      g.fillStyle = '#11151f';
      g.beginPath(); g.moveTo(0, 0); g.lineTo(680, 0);
      g.quadraticCurveTo(500, 380, 460, 810); g.lineTo(0, 810); g.closePath(); g.fill();
      g.beginPath(); g.moveTo(W, 0); g.lineTo(1240, 0);
      g.quadraticCurveTo(1420, 380, 1460, 810); g.lineTo(W, 810); g.closePath(); g.fill();
      // 穹顶缝隙黄铜肋条
      g.strokeStyle = '#3c4356'; g.lineWidth = 10;
      g.beginPath(); g.moveTo(680, 0); g.quadraticCurveTo(500, 380, 460, 810); g.stroke();
      g.beginPath(); g.moveTo(1240, 0); g.quadraticCurveTo(1420, 380, 1460, 810); g.stroke();
      for (const y of [170, 350, 540, 720]) {
        g.strokeStyle = 'rgba(130,150,185,0.16)'; g.lineWidth = 3;
        g.beginPath(); g.moveTo(0, y); g.lineTo(640 - y * 0.2, y); g.stroke();
        g.beginPath(); g.moveTo(1280 + y * 0.2, y); g.lineTo(W, y); g.stroke();
      }

      // 中央观测平台地面
      const floor = g.createLinearGradient(0, 790, 0, H);
      floor.addColorStop(0, '#1e2432'); floor.addColorStop(1, '#0c0f16');
      g.fillStyle = floor; g.fillRect(0, 790, W, H - 790);
      g.fillStyle = '#2d3548'; g.fillRect(0, 782, W, 12);

      // 巨型折射望远镜剪影
      g.fillStyle = '#171c28';
      g.beginPath(); g.moveTo(860, 830); g.lineTo(930, 580); g.lineTo(1000, 580); g.lineTo(1060, 830); g.closePath(); g.fill();
      g.save();
      g.translate(960, 575); g.rotate(-0.62);
      const tube = g.createLinearGradient(0, -48, 0, 48);
      tube.addColorStop(0, '#3a4258'); tube.addColorStop(0.35, '#202636'); tube.addColorStop(1, '#10141e');
      g.fillStyle = tube;
      g.fillRect(-260, -34, 520, 68);
      // 黄铜镜箍
      g.fillStyle = '#9e7c44';
      for (const bx of [-240, -60, 120, 236]) g.fillRect(bx, -38, 18, 76);
      g.restore();

      // 暗红仪器控制台微光（天文观测保护暗适应）
      const redGlow = g.createRadialGradient(260, 740, 12, 260, 740, 220);
      redGlow.addColorStop(0, 'rgba(255,68,54,0.38)'); redGlow.addColorStop(1, 'rgba(255,40,30,0)');
      g.fillStyle = redGlow; g.fillRect(40, 520, 440, 420);
      g.fillStyle = '#17151c'; g.fillRect(140, 710, 220, 110);
      g.fillStyle = '#ff5442';
      for (let i = 0; i < 6; i++) g.fillRect(162 + i * 30, 728, 16, 10);
      g.fillStyle = '#4ad0ff'; g.fillRect(162, 750, 96, 22);
    }

    function paintBamboo(g, t = 0) {
      // 幽翠月夜竹林 + 斜照月光柱 + 层叠竹节剪影 + 青石灯笼微光
      const bg = g.createLinearGradient(0, 0, 0, H);
      bg.addColorStop(0, '#07181a'); bg.addColorStop(0.52, '#113030'); bg.addColorStop(1, '#091818');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);

      // 右上方冷月光晕
      const moonHalo = g.createRadialGradient(1480, 180, 36, 1480, 180, 420);
      moonHalo.addColorStop(0, 'rgba(220,252,240,0.68)');
      moonHalo.addColorStop(0.32, 'rgba(110,188,170,0.22)');
      moonHalo.addColorStop(1, 'rgba(10,40,40,0)');
      g.fillStyle = moonHalo; g.fillRect(1020, 0, 900, 620);
      g.fillStyle = '#e8fff6'; g.beginPath(); g.arc(1480, 180, 72, 0, Math.PI * 2); g.fill();

      // 斜射竹林月光柱
      g.save();
      for (let i = 0; i < 4; i++) {
        const bx = 920 + i * 190;
        const beam = g.createLinearGradient(bx + 260, 0, bx - 180, H);
        beam.addColorStop(0, 'rgba(182,242,226,0.14)');
        beam.addColorStop(0.7, 'rgba(110,192,174,0.06)');
        beam.addColorStop(1, 'rgba(110,192,174,0)');
        g.fillStyle = beam;
        g.beginPath(); g.moveTo(bx + 240, 0); g.lineTo(bx + 360, 0);
        g.lineTo(bx - 120, H); g.lineTo(bx - 280, H); g.closePath(); g.fill();
      }
      g.restore();

      // 三层远→近竹竿与竹节
      const layers = [
        { count: 18, wMin: 10, wMax: 18, col: '#143836', node: '#1c4d49', fog: 0.42 },
        { count: 14, wMin: 18, wMax: 28, col: '#0e2b29', node: '#163f3c', fog: 0.25 },
        { count: 9, wMin: 28, wMax: 44, col: '#071716', node: '#0f2826', fog: 0 },
      ];
      layers.forEach((L, li) => {
        for (let i = 0; i < L.count; i++) {
          const x = seeded(i + li * 40, 5) * (W + 80) - 40;
          const bw = L.wMin + seeded(i + li * 40, 6) * (L.wMax - L.wMin);
          const tilt = (seeded(i + li * 40, 7) - 0.5) * 0.08;
          g.save();
          g.translate(x, H); g.rotate(tilt);
          g.fillStyle = L.col; g.fillRect(-bw / 2, -H - 80, bw, H + 120);
          // 边缘月光高光条
          g.fillStyle = 'rgba(190,248,232,0.12)'; g.fillRect(bw * 0.22, -H - 80, Math.max(2, bw * 0.16), H + 120);
          // 竹节环
          g.fillStyle = L.node;
          for (let y = 90 + (i % 4) * 32; y < H + 60; y += 135) {
            g.fillRect(-bw * 0.65, -y, bw * 1.3, 6);
            // 细竹叶簇
            if (seeded(i + y, li + 2) > 0.48) {
              g.beginPath();
              g.ellipse(bw * 1.1, -y - 12, bw * 1.3, bw * 0.28, -0.35, 0, Math.PI * 2);
              g.ellipse(-bw * 0.9, -y - 24, bw * 1.0, bw * 0.22, 0.42, 0, Math.PI * 2);
              g.fill();
            }
          }
          g.restore();
        }
        if (L.fog) {
          const mf = g.createLinearGradient(0, 520, 0, H);
          mf.addColorStop(0, 'rgba(62,118,112,0)');
          mf.addColorStop(1, `rgba(62,118,112,${L.fog})`);
          g.fillStyle = mf; g.fillRect(0, 520, W, H - 520);
        }
      });

      // 右侧青石小路与暖色石灯笼
      g.fillStyle = '#0c1c1a'; g.fillRect(0, 860, W, H - 860);
      const lx = 640, ly = 755;
      const glow = g.createRadialGradient(lx, ly, 8, lx, ly, 230);
      glow.addColorStop(0, 'rgba(255,214,126,0.58)');
      glow.addColorStop(0.32, 'rgba(255,152,66,0.18)');
      glow.addColorStop(1, 'rgba(255,120,40,0)');
      g.fillStyle = glow; g.fillRect(lx - 240, ly - 240, 480, 480);
      g.fillStyle = '#202b2a';
      g.fillRect(lx - 26, ly + 115, 52, 22);
      g.fillRect(lx - 14, ly + 28, 28, 90);
      g.fillRect(lx - 24, ly - 16, 48, 44);
      g.fillStyle = '#ffe69e'; g.fillRect(lx - 12, ly - 6, 24, 24);
      g.fillStyle = '#182221';
      g.beginPath(); g.moveTo(lx - 48, ly - 14); g.lineTo(lx, ly - 44); g.lineTo(lx + 48, ly - 14); g.closePath(); g.fill();
    }

    function paintCastle(g, t = 0) {
      // 暴风骤雨赤月天穹 + 远山峭壁 + 哥特尖顶古堡剪影 + 琥珀高窗灯火 + 峡谷浓雾
      const sky = g.createLinearGradient(0, 0, 0, 820);
      sky.addColorStop(0, '#0c0814'); sky.addColorStop(0.45, '#2b1024');
      sky.addColorStop(0.82, '#5a222a'); sky.addColorStop(1, '#26141e');
      g.fillStyle = sky; g.fillRect(0, 0, W, 820);

      // 巨大血月
      const mx = 960, my = 290;
      const mGlow = g.createRadialGradient(mx, my, 80, mx, my, 460);
      mGlow.addColorStop(0, 'rgba(255,176,120,0.72)');
      mGlow.addColorStop(0.35, 'rgba(186,62,54,0.34)');
      mGlow.addColorStop(1, 'rgba(90,18,24,0)');
      g.fillStyle = mGlow; g.fillRect(mx - 460, my - 460, 920, 920);
      g.fillStyle = '#f8c298'; g.beginPath(); g.arc(mx, my, 128, 0, Math.PI * 2); g.fill();

      // 飘过血月的厚重黑云带
      for (let i = 0; i < 6; i++) {
        const cx = ((i * 420 + t * 0.28) % (W + 600)) - 300;
        const cy = 140 + i * 54;
        g.fillStyle = 'rgba(18,8,18,0.62)';
        g.beginPath(); g.ellipse(cx, cy, 290 + seeded(i, 9) * 140, 26 + seeded(i, 10) * 16, 0, 0, Math.PI * 2); g.fill();
      }

      // 远景山脊
      g.fillStyle = '#180d18';
      g.beginPath(); g.moveTo(0, H); g.lineTo(0, 620);
      g.lineTo(280, 500); g.lineTo(540, 610); g.lineTo(960, 440);
      g.lineTo(1380, 590); g.lineTo(1640, 480); g.lineTo(W, 600); g.lineTo(W, H); g.closePath(); g.fill();

      // 悬崖台座与古堡剪影
      g.fillStyle = '#0c080e';
      g.beginPath(); g.moveTo(560, H); g.lineTo(660, 630); g.lineTo(740, 560);
      g.lineTo(1180, 560); g.lineTo(1260, 640); g.lineTo(1360, H); g.closePath(); g.fill();

      // 主堡与五座哥特尖塔
      g.fillRect(770, 390, 380, 200);
      const towers = [
        [740, 250, 74, 340], [848, 175, 62, 240], [926, 120, 72, 300],
        [1020, 200, 60, 220], [1110, 260, 76, 330],
      ];
      for (const [tx, ty, tw, th] of towers) {
        g.fillRect(tx, ty + 78, tw, th - 78);
        g.beginPath(); g.moveTo(tx - 10, ty + 82); g.lineTo(tx + tw / 2, ty); g.lineTo(tx + tw + 10, ty + 82); g.closePath(); g.fill();
      }
      // 温暖微弱烛光高窗
      g.fillStyle = '#ffbe68';
      for (const [wx, wy] of [[768, 360], [872, 295], [954, 245], [954, 315], [1042, 320], [1142, 372], [840, 455], [1065, 455]]) {
        g.fillRect(wx, wy, 14, 26);
      }

      // 前景枯岩护岸与峡谷漩雾
      const fog = g.createLinearGradient(0, 680, 0, H);
      fog.addColorStop(0, 'rgba(92,46,56,0)');
      fog.addColorStop(0.6, 'rgba(64,34,46,0.48)');
      fog.addColorStop(1, 'rgba(18,10,18,0.88)');
      g.fillStyle = fog; g.fillRect(0, 680, W, H - 680);
    }

    function paintBridge(g, t = 0) {
      // 雾夜河岸 + 维多利亚煤气路灯 + 三孔石拱桥 + 河面竖向金波倒影
      const sky = g.createLinearGradient(0, 0, 0, 620);
      sky.addColorStop(0, '#0a1220'); sky.addColorStop(0.62, '#1c2a3a'); sky.addColorStop(1, '#314252');
      g.fillStyle = sky; g.fillRect(0, 0, W, 620);

      // 河面暗水
      const water = g.createLinearGradient(0, 620, 0, H);
      water.addColorStop(0, '#162432'); water.addColorStop(1, '#080e16');
      g.fillStyle = water; g.fillRect(0, 620, W, H - 620);

      // 远景城市雾影
      g.fillStyle = '#141e2a';
      for (let i = 0; i < 16; i++) {
        const bw = 90 + seeded(i, 12) * 80;
        const bh = 80 + seeded(i, 13) * 140;
        g.fillRect(i * 124 - 10, 610 - bh, bw, bh + 18);
      }

      // 石拱桥桥体与三孔拱洞
      g.fillStyle = '#1e242e';
      g.fillRect(0, 520, W, 118);
      g.fillStyle = '#2d3544'; g.fillRect(0, 506, W, 18);
      for (const ax of [380, 960, 1540]) {
        g.fillStyle = '#0e1824';
        g.beginPath(); g.arc(ax, 665, 165, Math.PI, 0, false); g.lineTo(ax + 165, 675); g.lineTo(ax - 165, 675); g.closePath(); g.fill();
        g.strokeStyle = '#3d4759'; g.lineWidth = 10;
        g.beginPath(); g.arc(ax, 665, 168, Math.PI, 0, false); g.stroke();
      }
      // 桥栏杆
      g.fillStyle = '#161c24';
      for (let x = 0; x < W; x += 48) g.fillRect(x, 456, 8, 52);
      g.fillRect(0, 454, W, 10);

      // 四盏复古煤气路灯 + 水面金色涟漪倒影
      const lamps = [220, 680, 1240, 1700];
      lamps.forEach((lx, i) => {
        const ly = 335;
        g.fillStyle = '#11161e'; g.fillRect(lx - 6, ly, 12, 172);
        const halo = g.createRadialGradient(lx, ly - 10, 6, lx, ly - 10, 230);
        halo.addColorStop(0, 'rgba(255,232,162,0.82)');
        halo.addColorStop(0.28, 'rgba(255,174,82,0.28)');
        halo.addColorStop(1, 'rgba(255,140,40,0)');
        g.fillStyle = halo; g.fillRect(lx - 230, ly - 240, 460, 460);
        g.fillStyle = '#fff0b8'; g.beginPath(); g.arc(lx, ly - 10, 15, 0, Math.PI * 2); g.fill();
        // 水面波光竖条
        for (let r = 0; r < 14; r++) {
          const ry = 650 + r * 28;
          const rw = 22 + r * 5 + Math.sin(t * 0.1 + r + i) * 14;
          const alpha = Math.max(0, 0.34 - r * 0.022);
          g.fillStyle = `rgba(255,204,118,${alpha.toFixed(3)})`;
          g.fillRect(lx - rw / 2, ry, rw, 8);
        }
      });

      // 河面漂浮薄雾
      for (let i = 0; i < 6; i++) {
        const fx = ((i * 390 + t * 0.25) % (W + 520)) - 260;
        const fg = g.createRadialGradient(fx, 610, 24, fx, 610, 340);
        fg.addColorStop(0, 'rgba(182,202,222,0.16)'); fg.addColorStop(1, 'rgba(182,202,222,0)');
        g.fillStyle = fg; g.fillRect(fx - 340, 420, 680, 360);
      }
    }

    return { paintObservatory, paintBamboo, paintCastle, paintBridge };
  }

  MW.Features.Stage.createNightBackgrounds = createNightBackgrounds;
})();
