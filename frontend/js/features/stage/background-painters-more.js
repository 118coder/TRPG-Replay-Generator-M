/* Layer: feature (stage)
 * Responsibility: Four additional deterministic procedural TRPG backdrops (12 -> 16 total):
 *                 cathedral (彩窗教堂), harbor (雾港码头), office (深夜侦探社), attic (阴森阁楼).
 *                 Zero shadowBlur, deterministic seeded placement, suitable for live stage & offline movie render.
 * Depends on: injected ctx { width, height, seeded }.
 * Exposes: MW.Features.Stage.createMoreBackgrounds(ctx) -> { paintCathedral, paintHarbor, paintOffice, paintAttic }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createMoreBackgrounds(ctx = {}) {
    const W = Number(ctx.width) || 1920, H = Number(ctx.height) || 1080;
    const seeded = typeof ctx.seeded === 'function'
      ? ctx.seeded
      : (i, k = 1) => { const x = Math.sin((i + 1) * 12.9898 + k * 78.233) * 43758.5453; return x - Math.floor(x); };

    function paintCathedral(g, t = 0) {
      // 深石穹顶 + 彩绘玫瑰窗 + 两侧尖拱花窗 + 地面彩色光斑 + 长椅剪影
      const bg = g.createLinearGradient(0, 0, 0, H);
      bg.addColorStop(0, '#0d1020'); bg.addColorStop(0.55, '#191a2e'); bg.addColorStop(1, '#120f1c');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);

      // 拱柱与肋架
      const pillars = [150, 440, 1480, 1770];
      for (const px of pillars) {
        const pg = g.createLinearGradient(px - 34, 0, px + 34, 0);
        pg.addColorStop(0, '#101222'); pg.addColorStop(0.45, '#25263c'); pg.addColorStop(1, '#0b0c18');
        g.fillStyle = pg; g.fillRect(px - 34, 0, 68, H * 0.78);
      }
      g.strokeStyle = 'rgba(72,70,104,0.35)'; g.lineWidth = 6;
      g.beginPath(); g.arc(W / 2, 540, 510, Math.PI * 1.06, Math.PI * 1.94); g.stroke();
      g.beginPath(); g.arc(W / 2, 580, 640, Math.PI * 1.12, Math.PI * 1.88); g.stroke();

      // 两侧高尖拱花窗
      const drawLancet = (cx, yTop, w, h, hueA, hueB) => {
        g.save();
        g.beginPath();
        g.moveTo(cx - w / 2, yTop + h);
        g.lineTo(cx - w / 2, yTop + w * 0.7);
        g.quadraticCurveTo(cx - w / 2, yTop + w * 0.12, cx, yTop);
        g.quadraticCurveTo(cx + w / 2, yTop + w * 0.12, cx + w / 2, yTop + w * 0.7);
        g.lineTo(cx + w / 2, yTop + h);
        g.closePath();
        const wg = g.createLinearGradient(cx, yTop, cx, yTop + h);
        wg.addColorStop(0, hueA); wg.addColorStop(0.55, hueB); wg.addColorStop(1, '#2d234a');
        g.fillStyle = wg; g.fill();
        g.strokeStyle = '#0e101c'; g.lineWidth = 10; g.stroke();
        // 铅框分割
        g.lineWidth = 4;
        g.beginPath(); g.moveTo(cx, yTop + 14); g.lineTo(cx, yTop + h); g.stroke();
        for (let r = 0.25; r < 0.9; r += 0.22) {
          g.beginPath(); g.moveTo(cx - w / 2, yTop + h * r); g.lineTo(cx + w / 2, yTop + h * r); g.stroke();
        }
        g.restore();
      };
      drawLancet(295, 190, 128, 430, '#3a68c8', '#7a3ab8');
      drawLancet(1625, 190, 128, 430, '#c84862', '#d88d3a');

      // 中央玫瑰彩窗
      const rcx = W / 2, rcy = 315, rr = 195;
      const halo = g.createRadialGradient(rcx, rcy, rr * 0.15, rcx, rcy, rr * 2.5);
      halo.addColorStop(0, 'rgba(255,214,132,0.28)');
      halo.addColorStop(0.45, 'rgba(130,92,210,0.14)');
      halo.addColorStop(1, 'rgba(20,16,40,0)');
      g.fillStyle = halo; g.fillRect(0, 0, W, H);

      const roseColors = ['#e05a68', '#f0a848', '#4a88e0', '#8f58d8', '#38b0a8', '#f0cf72'];
      const petals = 12;
      for (let i = 0; i < petals; i++) {
        const a0 = (i / petals) * Math.PI * 2;
        const a1 = ((i + 1) / petals) * Math.PI * 2;
        g.fillStyle = roseColors[i % roseColors.length];
        g.beginPath(); g.moveTo(rcx, rcy); g.arc(rcx, rcy, rr, a0, a1); g.closePath(); g.fill();
        g.strokeStyle = '#0e101c'; g.lineWidth = 7; g.stroke();
      }
      g.strokeStyle = '#0e101c'; g.lineWidth = 14;
      g.beginPath(); g.arc(rcx, rcy, rr, 0, Math.PI * 2); g.stroke();
      g.lineWidth = 8;
      g.beginPath(); g.arc(rcx, rcy, rr * 0.56, 0, Math.PI * 2); g.stroke();
      const core = g.createRadialGradient(rcx, rcy, 4, rcx, rcy, rr * 0.28);
      core.addColorStop(0, '#fff4cf'); core.addColorStop(0.7, '#f2b858'); core.addColorStop(1, '#c8603a');
      g.fillStyle = core; g.beginPath(); g.arc(rcx, rcy, rr * 0.28, 0, Math.PI * 2); g.fill();
      g.lineWidth = 6; g.stroke();

      // 丁达尔彩光束倾泻向石板地面
      const beam = g.createLinearGradient(rcx, rcy, rcx, H);
      beam.addColorStop(0, 'rgba(255,212,148,0.16)');
      beam.addColorStop(0.65, 'rgba(182,132,226,0.09)');
      beam.addColorStop(1, 'rgba(24,20,38,0)');
      g.fillStyle = beam;
      g.beginPath(); g.moveTo(rcx - 160, rcy + 140); g.lineTo(rcx + 160, rcy + 140); g.lineTo(W * 0.72, H); g.lineTo(W * 0.28, H); g.closePath(); g.fill();

      // 石板地面与中央红毯
      const fy = 770;
      const fl = g.createLinearGradient(0, fy, 0, H);
      fl.addColorStop(0, '#1d1c2e'); fl.addColorStop(1, '#0e0e18');
      g.fillStyle = fl; g.fillRect(0, fy, W, H - fy);
      g.fillStyle = '#4e192a';
      g.beginPath(); g.moveTo(rcx - 115, fy); g.lineTo(rcx + 115, fy); g.lineTo(rcx + 280, H); g.lineTo(rcx - 280, H); g.closePath(); g.fill();
      g.fillStyle = 'rgba(240,192,102,0.45)';
      g.beginPath(); g.moveTo(rcx - 102, fy); g.lineTo(rcx - 95, fy); g.lineTo(rcx - 245, H); g.lineTo(rcx - 255, H); g.closePath(); g.fill();
      g.beginPath(); g.moveTo(rcx + 102, fy); g.lineTo(rcx + 95, fy); g.lineTo(rcx + 245, H); g.lineTo(rcx + 255, H); g.closePath(); g.fill();

      // 两侧长椅剪影与摇曳祭坛烛光
      g.fillStyle = '#0c0b15';
      for (let i = 0; i < 4; i++) {
        const y = fy + 24 + i * 70;
        const w = 440 + i * 70;
        g.fillRect(0, y, w, 34);
        g.fillRect(W - w, y, w, 34);
      }
      const flick = 0.85 + 0.15 * Math.sin(t * 0.18);
      for (const cx of [rcx - 220, rcx - 170, rcx + 170, rcx + 220]) {
        g.fillStyle = '#d8ccb4'; g.fillRect(cx - 4, fy - 42, 8, 42);
        const cg = g.createRadialGradient(cx, fy - 50, 1, cx, fy - 50, 36 * flick);
        cg.addColorStop(0, 'rgba(255,245,190,0.92)'); cg.addColorStop(0.35, 'rgba(255,172,72,0.34)'); cg.addColorStop(1, 'rgba(255,130,40,0)');
        g.fillStyle = cg; g.beginPath(); g.arc(cx, fy - 50, 36 * flick, 0, Math.PI * 2); g.fill();
      }
      // 悬浮光尘
      for (let i = 0; i < 36; i++) {
        const mx = rcx + (seeded(i, 11) - 0.5) * 680 + Math.sin(t * 0.02 + i) * 18;
        const my = 200 + seeded(i, 12) * 660;
        const a = 0.18 + 0.35 * Math.abs(Math.sin(t * 0.04 + i * 1.3));
        g.fillStyle = `rgba(255,232,175,${a.toFixed(3)})`;
        g.beginPath(); g.arc(mx, my, 1.5 + seeded(i, 13) * 2.2, 0, Math.PI * 2); g.fill();
      }
    }

    function paintHarbor(g, t = 0) {
      // 深海雾夜天空 + 远方灯塔旋转光束 + 起伏海面 + 透视木栈桥 + 缆桩与停泊船影
      const sky = g.createLinearGradient(0, 0, 0, 560);
      sky.addColorStop(0, '#09111f'); sky.addColorStop(0.55, '#13253a'); sky.addColorStop(1, '#263d52');
      g.fillStyle = sky; g.fillRect(0, 0, W, 560);

      // 微星与低垂海雾云层
      for (let i = 0; i < 52; i++) {
        const sx = seeded(i, 21) * W, sy = seeded(i, 22) * 320;
        const a = 0.15 + 0.55 * seeded(i, 23);
        g.fillStyle = `rgba(220,238,255,${a.toFixed(3)})`;
        g.beginPath(); g.arc(sx, sy, 1 + seeded(i, 24) * 1.6, 0, Math.PI * 2); g.fill();
      }
      // 远山与岬角
      g.fillStyle = '#0e1b29';
      g.beginPath(); g.moveTo(0, 560); g.lineTo(0, 445); g.quadraticCurveTo(320, 415, 620, 470);
      g.lineTo(1180, 495); g.quadraticCurveTo(1480, 420, 1740, 405); g.lineTo(W, 430); g.lineTo(W, 560); g.closePath(); g.fill();

      // 灯塔与扫描光束
      const lx = 1525, ly = 290;
      const sweep = Math.sin(t * 0.018) * 0.12;
      g.save();
      g.translate(lx, ly);
      g.rotate(sweep);
      const beamL = g.createLinearGradient(0, 0, -980, -40);
      beamL.addColorStop(0, 'rgba(255,244,186,0.34)'); beamL.addColorStop(0.55, 'rgba(220,232,190,0.10)'); beamL.addColorStop(1, 'rgba(200,220,210,0)');
      g.fillStyle = beamL;
      g.beginPath(); g.moveTo(0, -10); g.lineTo(-1080, -125); g.lineTo(-1080, 85); g.lineTo(0, 10); g.closePath(); g.fill();
      g.restore();

      g.fillStyle = '#182434';
      g.beginPath(); g.moveTo(lx - 26, 455); g.lineTo(lx - 14, ly + 8); g.lineTo(lx + 14, ly + 8); g.lineTo(lx + 26, 455); g.closePath(); g.fill();
      g.fillStyle = '#d8d2c6'; g.fillRect(lx - 16, ly + 42, 32, 22); g.fillRect(lx - 20, ly + 102, 40, 22);
      g.fillStyle = '#0f1824'; g.beginPath(); g.moveTo(lx - 18, ly + 8); g.lineTo(lx, ly - 16); g.lineTo(lx + 18, ly + 8); g.closePath(); g.fill();
      const bulb = g.createRadialGradient(lx, ly + 4, 2, lx, ly + 4, 72);
      bulb.addColorStop(0, 'rgba(255,250,210,0.95)'); bulb.addColorStop(0.35, 'rgba(255,222,126,0.4)'); bulb.addColorStop(1, 'rgba(255,200,90,0)');
      g.fillStyle = bulb; g.beginPath(); g.arc(lx, ly + 4, 72, 0, Math.PI * 2); g.fill();

      // 海面与灯塔倒影
      const sea = g.createLinearGradient(0, 540, 0, H);
      sea.addColorStop(0, '#172b40'); sea.addColorStop(0.45, '#0f1d2c'); sea.addColorStop(1, '#081018');
      g.fillStyle = sea; g.fillRect(0, 540, W, H - 540);
      for (let i = 0; i < 28; i++) {
        const wy = 556 + i * 17;
        const wx = (i * 173 + Math.sin(t * 0.04 + i) * 32) % W;
        g.fillStyle = `rgba(170,206,232,${(0.06 + seeded(i, 27) * 0.08).toFixed(3)})`;
        g.fillRect(wx - 40, wy, 90 + seeded(i, 28) * 140, 2.5);
      }
      // 倒影波纹
      for (let i = 0; i < 16; i++) {
        const ry = 555 + i * 18;
        const rw = 26 + i * 8 + Math.sin(t * 0.07 + i) * 12;
        g.fillStyle = `rgba(255,228,150,${(0.2 - i * 0.011).toFixed(3)})`;
        g.fillRect(lx - rw / 2, ry, rw, 5);
      }

      // 停泊帆船剪影
      g.fillStyle = '#09111b';
      g.beginPath(); g.moveTo(280, 620); g.lineTo(540, 620); g.lineTo(505, 658); g.lineTo(315, 658); g.closePath(); g.fill();
      g.fillRect(408, 468, 7, 156);
      g.strokeStyle = 'rgba(20,34,48,0.8)'; g.lineWidth = 2;
      g.beginPath(); g.moveTo(411, 472); g.lineTo(300, 622); g.moveTo(411, 472); g.lineTo(528, 622); g.stroke();
      const bLan = g.createRadialGradient(340, 608, 1, 340, 608, 28);
      bLan.addColorStop(0, 'rgba(255,212,130,0.9)'); bLan.addColorStop(1, 'rgba(255,150,60,0)');
      g.fillStyle = bLan; g.beginPath(); g.arc(340, 608, 28, 0, Math.PI * 2); g.fill();

      // 透视木栈桥
      const pier = g.createLinearGradient(0, 690, 0, H);
      pier.addColorStop(0, '#2a221d'); pier.addColorStop(1, '#120e0b');
      g.fillStyle = pier;
      g.beginPath(); g.moveTo(640, 695); g.lineTo(1280, 695); g.lineTo(1880, H); g.lineTo(40, H); g.closePath(); g.fill();
      g.strokeStyle = '#0b0806'; g.lineWidth = 3;
      for (let i = 0; i < 12; i++) {
        const f = i / 12;
        const y = 695 + (H - 695) * (f * f * 0.7 + f * 0.3);
        const xL = 640 - 600 * (f * f * 0.7 + f * 0.3);
        const xR = 1280 + 600 * (f * f * 0.7 + f * 0.3);
        g.beginPath(); g.moveTo(xL, y); g.lineTo(xR, y); g.stroke();
      }
      // 栈桥木桩与缆绳
      for (const [bx, by, bw, bh] of [[650, 640, 28, 86], [1242, 640, 28, 86], [420, 745, 42, 128], [1458, 745, 42, 128], [180, 880, 56, 170], [1684, 880, 56, 170]]) {
        g.fillStyle = '#1b1411'; g.fillRect(bx, by, bw, bh);
        g.fillStyle = '#382a23'; g.fillRect(bx, by, bw, 10);
      }
      g.strokeStyle = '#2d231d'; g.lineWidth = 5;
      g.beginPath(); g.moveTo(664, 672); g.quadraticCurveTo(540, 738, 441, 780); g.quadraticCurveTo(320, 855, 208, 922); g.stroke();
      g.beginPath(); g.moveTo(1256, 672); g.quadraticCurveTo(1380, 738, 1479, 780); g.quadraticCurveTo(1600, 855, 1712, 922); g.stroke();

      // 低层流动海雾
      for (let i = 0; i < 6; i++) {
        const mx = ((i * 390 + t * 0.45) % (W + 520)) - 260;
        const mg = g.createRadialGradient(mx, 560 + (i % 2) * 35, 20, mx, 560 + (i % 2) * 35, 360);
        mg.addColorStop(0, 'rgba(182,208,224,0.16)'); mg.addColorStop(1, 'rgba(182,208,224,0)');
        g.fillStyle = mg; g.fillRect(mx - 360, 420, 720, 320);
      }
    }

    function paintOffice(g) {
      // 深夜黑色电影侦探社：百叶窗月光条纹 + 软木线索板红线 + 档案柜 + 绿色银行台灯
      const wall = g.createLinearGradient(0, 0, 0, H);
      wall.addColorStop(0, '#171920'); wall.addColorStop(0.68, '#23242c'); wall.addColorStop(1, '#121216');
      g.fillStyle = wall; g.fillRect(0, 0, W, H);

      // 木质护墙板与地板
      g.fillStyle = '#1b1512'; g.fillRect(0, 700, W, 380);
      g.fillStyle = '#2c2019'; g.fillRect(0, 694, W, 12);
      g.strokeStyle = 'rgba(0,0,0,0.35)'; g.lineWidth = 3;
      for (let x = 0; x < W; x += 120) {
        g.beginPath(); g.moveTo(x, 706); g.lineTo(x, 820); g.stroke();
      }

      // 左侧百叶窗与冷月光斜条纹
      const wx = 120, wy = 110, ww = 470, wh = 530;
      const winSky = g.createLinearGradient(wx, wy, wx, wy + wh);
      winSky.addColorStop(0, '#2a3c58'); winSky.addColorStop(1, '#101828');
      g.fillStyle = winSky; g.fillRect(wx, wy, ww, wh);
      // 窗外高楼剪影
      g.fillStyle = '#0c111a';
      g.fillRect(wx + 24, wy + 250, 96, 280);
      g.fillRect(wx + 150, wy + 185, 118, 345);
      g.fillRect(wx + 310, wy + 290, 126, 240);
      g.fillStyle = '#e5cf8e';
      for (let i = 0; i < 8; i++) {
        g.fillRect(wx + 170 + (i % 3) * 32, wy + 215 + Math.floor(i / 3) * 44, 14, 20);
      }
      // 百叶叶片
      for (let y = wy + 12; y < wy + wh; y += 22) {
        g.fillStyle = '#181a20'; g.fillRect(wx, y, ww, 11);
        g.fillStyle = 'rgba(176,204,238,0.22)'; g.fillRect(wx, y + 11, ww, 3);
      }
      g.strokeStyle = '#0f1014'; g.lineWidth = 18; g.strokeRect(wx, wy, ww, wh);

      // 投射到墙面的斜向百叶月光条纹（渐变柔和消散，避免硬截断）
      g.save();
      const slatGrad = g.createLinearGradient(wx + ww + 20, 0, wx + ww + 740, 0);
      slatGrad.addColorStop(0, 'rgba(156,192,236,0.11)');
      slatGrad.addColorStop(0.6, 'rgba(148,184,228,0.055)');
      slatGrad.addColorStop(1, 'rgba(148,184,228,0)');
      g.fillStyle = slatGrad;
      for (let i = 0; i < 16; i++) {
        const sy = 155 + i * 28;
        g.beginPath();
        g.moveTo(wx + ww + 20, sy);
        g.lineTo(wx + ww + 740, sy + 185);
        g.lineTo(wx + ww + 740, sy + 201);
        g.lineTo(wx + ww + 20, sy + 16);
        g.closePath(); g.fill();
      }
      g.restore();

      // 右侧软木线索板与红线
      const bx = 1130, by = 140, bw = 590, bh = 370;
      g.fillStyle = '#2d2017'; g.fillRect(bx - 16, by - 16, bw + 32, bh + 32);
      g.fillStyle = '#4f3a29'; g.fillRect(bx, by, bw, bh);
      const pins = [
        [bx + 90, by + 85, 86, 68, '#dfd3bc'],
        [bx + 255, by + 62, 108, 76, '#e7dcc8'],
        [bx + 440, by + 95, 92, 66, '#d8cab0'],
        [bx + 150, by + 225, 110, 74, '#eee4d0'],
        [bx + 365, by + 215, 104, 80, '#d6ccb8'],
      ];
      for (const [px, py, pw, ph, col] of pins) {
        g.save(); g.translate(px + pw / 2, py + ph / 2); g.rotate((seeded(px, 31) - 0.5) * 0.14);
        g.fillStyle = col; g.fillRect(-pw / 2, -ph / 2, pw, ph);
        g.fillStyle = 'rgba(60,52,44,0.35)'; g.fillRect(-pw / 2 + 10, -ph / 2 + 18, pw - 20, 4); g.fillRect(-pw / 2 + 10, -ph / 2 + 30, pw - 28, 4);
        g.restore();
      }
      g.strokeStyle = 'rgba(196,42,48,0.82)'; g.lineWidth = 2.5;
      const links = [[0, 1], [1, 2], [0, 3], [1, 3], [1, 4], [2, 4], [3, 4]];
      for (const [a, b] of links) {
        g.beginPath();
        g.moveTo(pins[a][0] + pins[a][2] / 2, pins[a][1] + 8);
        g.lineTo(pins[b][0] + pins[b][2] / 2, pins[b][1] + 8);
        g.stroke();
      }
      for (const [px, py, pw] of pins) {
        g.fillStyle = '#d8383c'; g.beginPath(); g.arc(px + pw / 2, py + 8, 5, 0, Math.PI * 2); g.fill();
      }

      // 前景宽大侦探办公桌与绿色台灯暖光
      g.fillStyle = '#201610'; g.fillRect(0, 822, W, 258);
      g.fillStyle = '#332319'; g.fillRect(0, 814, W, 14);
      const lampX = 1480, lampY = 740;
      const lg = g.createRadialGradient(lampX, lampY + 30, 16, lampX, lampY + 60, 420);
      lg.addColorStop(0, 'rgba(255,222,148,0.5)');
      lg.addColorStop(0.38, 'rgba(116,184,128,0.16)');
      lg.addColorStop(1, 'rgba(20,18,16,0)');
      g.fillStyle = lg; g.fillRect(lampX - 420, lampY - 260, 840, 620);
      // 银行台灯（放大比例并提亮暖绿反差）
      g.fillStyle = '#b48d42'; g.fillRect(lampX - 52, 800, 104, 15); g.fillRect(lampX - 6, lampY - 22, 12, 86);
      g.fillStyle = '#227c4e';
      g.beginPath(); g.moveTo(lampX - 72, lampY - 12); g.lineTo(lampX + 72, lampY - 12); g.lineTo(lampX + 46, lampY - 52); g.lineTo(lampX - 46, lampY - 52); g.closePath(); g.fill();
      g.fillStyle = 'rgba(255,246,204,0.85)'; g.fillRect(lampX - 62, lampY - 14, 124, 6);
    }

    function paintAttic(g, t = 0) {
      // 阴森木梁阁楼：人字屋顶椽木 + 圆形老虎窗月光柱 + 蛛网 + 古旧木箱 + 裸灯泡
      const bg = g.createLinearGradient(0, 0, 0, H);
      bg.addColorStop(0, '#0f1018'); bg.addColorStop(0.6, '#1a1820'); bg.addColorStop(1, '#100d10');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);

      // 木板背景横纹
      g.strokeStyle = 'rgba(0,0,0,0.28)'; g.lineWidth = 3;
      for (let y = 80; y < 800; y += 52) {
        g.beginPath(); g.moveTo(0, y); g.lineTo(W, y); g.stroke();
      }
      // 圆形老虎窗与银色月光
      const wx = W / 2, wy = 315, wr = 152;
      const sky = g.createRadialGradient(wx + 42, wy - 38, 12, wx, wy, wr);
      sky.addColorStop(0, '#c8daf4'); sky.addColorStop(0.32, '#445c82'); sky.addColorStop(1, '#162236');
      g.fillStyle = sky; g.beginPath(); g.arc(wx, wy, wr, 0, Math.PI * 2); g.fill();
      const mh = g.createRadialGradient(wx + 46, wy - 42, 8, wx + 46, wy - 42, 62);
      mh.addColorStop(0, 'rgba(248,252,255,0.95)');
      mh.addColorStop(0.55, 'rgba(220,236,255,0.65)');
      mh.addColorStop(1, 'rgba(180,210,245,0)');
      g.fillStyle = mh; g.beginPath(); g.arc(wx + 46, wy - 42, 62, 0, Math.PI * 2); g.fill();
      // 重建老虎窗外圈路径再描边，避免误描月亮轮廓
      g.strokeStyle = '#191412'; g.lineWidth = 14;
      g.beginPath(); g.arc(wx, wy, wr, 0, Math.PI * 2); g.stroke();
      g.lineWidth = 8;
      g.beginPath(); g.moveTo(wx - wr, wy); g.lineTo(wx + wr, wy); g.moveTo(wx, wy - wr); g.lineTo(wx, wy + wr); g.stroke();

      // 月光斜柱
      const beam = g.createLinearGradient(wx, wy, wx + 180, H);
      beam.addColorStop(0, 'rgba(196,216,248,0.18)');
      beam.addColorStop(0.6, 'rgba(156,184,224,0.08)');
      beam.addColorStop(1, 'rgba(140,170,210,0)');
      g.fillStyle = beam;
      g.beginPath(); g.moveTo(wx - 125, wy + 70); g.lineTo(wx + 125, wy + 70); g.lineTo(wx + 480, H); g.lineTo(wx - 190, H); g.closePath(); g.fill();

      // 粗重人字屋顶木梁
      g.fillStyle = '#17110e';
      g.beginPath(); g.moveTo(0, 420); g.lineTo(W / 2, -20); g.lineTo(W, 420); g.lineTo(W, 330); g.lineTo(W / 2, -110); g.lineTo(0, 330); g.closePath(); g.fill();
      g.beginPath(); g.moveTo(0, 360); g.lineTo(0, 0); g.lineTo(W / 2, 0); g.closePath(); g.fill();
      g.beginPath(); g.moveTo(W, 360); g.lineTo(W, 0); g.lineTo(W / 2, 0); g.closePath(); g.fill();
      // 侧梁与地板
      g.fillRect(0, 0, 120, H); g.fillRect(W - 120, 0, 120, H);
      const floor = g.createLinearGradient(0, 770, 0, H);
      floor.addColorStop(0, '#231914'); floor.addColorStop(1, '#0e0a08');
      g.fillStyle = floor; g.fillRect(0, 770, W, H - 770);
      g.strokeStyle = '#0c0806'; g.lineWidth = 3;
      for (let i = 0; i < 11; i++) {
        g.beginPath(); g.moveTo(960 + (i - 5) * 90, 770); g.lineTo(960 + (i - 5) * 210, H); g.stroke();
      }

      // 角落蛛网
      const drawWeb = (ox, oy, sx, sy) => {
        g.strokeStyle = 'rgba(200,204,216,0.22)'; g.lineWidth = 1.6;
        for (let r = 36; r <= 180; r += 36) {
          g.beginPath();
          for (let a = 0; a <= 4; a++) {
            const ang = (a / 4) * (Math.PI / 2);
            const px = ox + Math.cos(ang) * r * sx, py = oy + Math.sin(ang) * r * sy;
            if (a === 0) g.moveTo(px, py); else g.lineTo(px, py);
          }
          g.stroke();
        }
        for (let a = 0; a <= 4; a++) {
          const ang = (a / 4) * (Math.PI / 2);
          g.beginPath(); g.moveTo(ox, oy); g.lineTo(ox + Math.cos(ang) * 195 * sx, oy + Math.sin(ang) * 195 * sy); g.stroke();
        }
      };
      drawWeb(120, 320, 1, 1);
      drawWeb(W - 120, 320, -1, 1);

      // 古旧行李箱与杂物箱剪影
      g.fillStyle = '#1d1412'; g.fillRect(210, 680, 220, 128);
      g.fillStyle = '#291c16'; g.fillRect(245, 608, 150, 74);
      g.fillStyle = '#8b6f40'; g.fillRect(255, 680, 12, 128); g.fillRect(375, 680, 12, 128);
      g.fillStyle = '#1a1312'; g.fillRect(1490, 660, 240, 154);
      g.fillStyle = '#261a16'; g.fillRect(1540, 560, 145, 102);

      // 悬吊昏黄裸灯泡（轻微摆动）
      const sway = Math.sin(t * 0.025) * 14;
      const bx = 560 + sway, by = 225;
      g.strokeStyle = '#0c0b0c'; g.lineWidth = 3;
      g.beginPath(); g.moveTo(560, 0); g.lineTo(bx, by); g.stroke();
      const bglow = g.createRadialGradient(bx, by + 8, 2, bx, by + 8, 210);
      bglow.addColorStop(0, 'rgba(255,232,164,0.85)');
      bglow.addColorStop(0.22, 'rgba(255,184,84,0.24)');
      bglow.addColorStop(1, 'rgba(255,160,60,0)');
      g.fillStyle = bglow; g.beginPath(); g.arc(bx, by + 8, 210, 0, Math.PI * 2); g.fill();
      g.fillStyle = '#fff1c2'; g.beginPath(); g.arc(bx, by + 8, 8, 0, Math.PI * 2); g.fill();

      // 月光中漂浮的灰尘
      for (let i = 0; i < 42; i++) {
        const dx = wx - 160 + seeded(i, 41) * 560 + Math.sin(t * 0.016 + i) * 24;
        const dy = 200 + seeded(i, 42) * 680;
        const a = 0.14 + 0.28 * Math.abs(Math.sin(t * 0.03 + i));
        g.fillStyle = `rgba(218,230,248,${a.toFixed(3)})`;
        g.beginPath(); g.arc(dx, dy, 1.3 + seeded(i, 43) * 2.1, 0, Math.PI * 2); g.fill();
      }
    }

    return { paintCathedral, paintHarbor, paintOffice, paintAttic };
  }

  MW.Features.Stage.createMoreBackgrounds = createMoreBackgrounds;
})();
