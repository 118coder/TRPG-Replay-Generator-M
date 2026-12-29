/* Layer: feature (stage)
 * Responsibility: Four additional deterministic procedural TRPG backdrops (24 -> 28 total):
 *                 subway (末班地铁站), lab (秘密地下实验室), bazaar (灯笼夜市), ocean (深海舷窗).
 *                 Zero shadowBlur, deterministic seeded placement, suitable for live stage & offline movie render.
 * Depends on: injected ctx { width, height, seeded }.
 * Exposes: MW.Features.Stage.createUrbanBackgrounds(ctx) -> { paintSubway, paintLab, paintBazaar, paintOcean }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createUrbanBackgrounds(ctx = {}) {
    const W = Number(ctx.width) || 1920, H = Number(ctx.height) || 1080;
    const seeded = typeof ctx.seeded === 'function'
      ? ctx.seeded
      : (i, k = 1) => { const x = Math.sin((i + 1) * 12.9898 + k * 78.233) * 43758.5453; return x - Math.floor(x); };

    function paintSubway(g, t = 0) {
      // 透视磁砖地铁站台 + 日光灯带 + 黄色盲道警示线 + 黑暗隧道与进站双灯
      const wall = g.createLinearGradient(0, 0, 0, 720);
      wall.addColorStop(0, '#141a20'); wall.addColorStop(0.55, '#253238'); wall.addColorStop(1, '#1a2228');
      g.fillStyle = wall; g.fillRect(0, 0, W, 720);

      // 瓷砖竖横纹
      g.strokeStyle = 'rgba(0,0,0,0.22)'; g.lineWidth = 2;
      for (let x = 0; x < W; x += 96) { g.beginPath(); g.moveTo(x, 120); g.lineTo(x, 620); g.stroke(); }
      for (let y = 120; y < 620; y += 64) { g.beginPath(); g.moveTo(0, y); g.lineTo(W, y); g.stroke(); }

      // 左侧黑暗隧道口与列车双灯
      g.fillStyle = '#070a0d'; g.fillRect(0, 160, 440, 560);
      const pulse = 0.88 + 0.12 * Math.sin(t * 0.18);
      for (const lx of [165, 295]) {
        const hl = g.createRadialGradient(lx, 495, 8, lx, 495, 210 * pulse);
        hl.addColorStop(0, 'rgba(255,250,214,0.88)');
        hl.addColorStop(0.32, 'rgba(255,212,130,0.28)');
        hl.addColorStop(1, 'rgba(255,190,80,0)');
        g.fillStyle = hl; g.fillRect(lx - 210, 285, 420, 420);
        g.fillStyle = '#fffce8'; g.beginPath(); g.arc(lx, 495, 16, 0, Math.PI * 2); g.fill();
      }

      // 站台广告灯箱
      for (const ax of [580, 1080, 1520]) {
        g.fillStyle = '#14191e'; g.fillRect(ax - 12, 230, 284, 210);
        const ad = g.createLinearGradient(ax, 242, ax + 260, 428);
        ad.addColorStop(0, '#2a566e'); ad.addColorStop(1, '#1b3648');
        g.fillStyle = ad; g.fillRect(ax, 242, 260, 186);
        g.fillStyle = 'rgba(235,248,255,0.22)'; g.fillRect(ax + 24, 270, 140, 16); g.fillRect(ax + 24, 304, 96, 12);
      }

      // 顶棚日光灯管
      for (const lx of [280, 820, 1360, 1780]) {
        const glow = g.createRadialGradient(lx, 88, 12, lx, 140, 290);
        glow.addColorStop(0, 'rgba(218,246,242,0.52)');
        glow.addColorStop(1, 'rgba(120,180,175,0)');
        g.fillStyle = glow; g.fillRect(lx - 290, 0, 580, 380);
        g.fillStyle = '#e8fffb'; g.fillRect(lx - 90, 68, 180, 16);
      }

      // 站台水泥地面与亮黄警示线
      const floor = g.createLinearGradient(0, 720, 0, H);
      floor.addColorStop(0, '#363d42'); floor.addColorStop(1, '#181c20');
      g.fillStyle = floor; g.fillRect(0, 720, W, H - 720);
      g.fillStyle = '#e0b024'; g.fillRect(0, 756, W, 22);
      g.fillStyle = '#1d2226';
      for (let x = 0; x < W; x += 48) g.fillRect(x, 760, 18, 14);
      // 金属柱
      for (const px of [900, 1400]) {
        const pg = g.createLinearGradient(px - 28, 0, px + 28, 0);
        pg.addColorStop(0, '#1e2428'); pg.addColorStop(0.4, '#445058'); pg.addColorStop(1, '#1a2024');
        g.fillStyle = pg; g.fillRect(px - 28, 0, 56, 860);
      }
    }

    function paintLab(g, t = 0) {
      // 秘密地下实验室：青灰舱壁 + 中央发光培养槽 + 示波器机柜 + 格栅湿地反光
      const bg = g.createLinearGradient(0, 0, 0, 790);
      bg.addColorStop(0, '#0a141c'); bg.addColorStop(0.6, '#142630'); bg.addColorStop(1, '#0d1a22');
      g.fillStyle = bg; g.fillRect(0, 0, W, 790);

      // 钢板接缝
      g.strokeStyle = 'rgba(0,0,0,0.4)'; g.lineWidth = 4;
      for (let x = 240; x < W; x += 240) { g.beginPath(); g.moveTo(x, 0); g.lineTo(x, 790); g.stroke(); }
      g.beginPath(); g.moveTo(0, 260); g.lineTo(W, 260); g.stroke();
      g.beginPath(); g.moveTo(0, 580); g.lineTo(W, 580); g.stroke();

      // 两侧监控机柜
      for (const rx of [220, 1420]) {
        g.fillStyle = '#0e171f'; g.fillRect(rx, 240, 280, 550);
        g.fillStyle = '#182b36'; g.fillRect(rx + 18, 270, 244, 130);
        // 示波波形
        g.strokeStyle = '#38f2c8'; g.lineWidth = 3; g.beginPath();
        for (let i = 0; i <= 40; i++) {
          const sx = rx + 26 + i * 5.7;
          const sy = 335 + Math.sin(i * 0.48 + t * 0.14) * 28;
          if (i === 0) g.moveTo(sx, sy); else g.lineTo(sx, sy);
        }
        g.stroke();
        // 指示灯矩阵
        for (let r = 0; r < 5; r++) for (let c = 0; c < 6; c++) {
          const on = seeded(r * 11 + c, 4) > 0.35;
          g.fillStyle = !on ? '#142028' : (c === 0 && r === 2) ? '#ff5448' : '#40e8d0';
          g.fillRect(rx + 32 + c * 38, 438 + r * 36, 22, 12);
        }
      }

      // 中央发光玻璃培养舱
      const cx = W / 2;
      const halo = g.createRadialGradient(cx, 440, 60, cx, 440, 440);
      halo.addColorStop(0, 'rgba(72,248,218,0.44)');
      halo.addColorStop(0.5, 'rgba(28,158,154,0.16)');
      halo.addColorStop(1, 'rgba(10,40,48,0)');
      g.fillStyle = halo; g.fillRect(cx - 440, 0, 880, 920);
      const vat = g.createLinearGradient(cx - 140, 180, cx + 140, 180);
      vat.addColorStop(0, '#0f5c5c'); vat.addColorStop(0.5, '#3ef2dc'); vat.addColorStop(1, '#0e4c52');
      g.fillStyle = vat; g.fillRect(cx - 140, 180, 280, 500);
      // 上升气泡
      g.fillStyle = 'rgba(220,255,250,0.62)';
      for (let i = 0; i < 20; i++) {
        const bx = cx - 108 + seeded(i, 7) * 216;
        const by = 660 - ((seeded(i, 8) * 460 + t * (1.2 + seeded(i, 9))) % 460);
        g.beginPath(); g.arc(bx, by, 4 + seeded(i, 10) * 9, 0, Math.PI * 2); g.fill();
      }
      // 金属底座与顶盖
      g.fillStyle = '#26343e';
      g.fillRect(cx - 175, 130, 350, 56);
      g.fillRect(cx - 185, 675, 370, 118);

      // 金属格栅地板
      const fl = g.createLinearGradient(0, 790, 0, H);
      fl.addColorStop(0, '#12262e'); fl.addColorStop(1, '#070e12');
      g.fillStyle = fl; g.fillRect(0, 790, W, H - 790);
      const ref = g.createRadialGradient(cx, 880, 20, cx, 880, 320);
      ref.addColorStop(0, 'rgba(64,242,216,0.22)'); ref.addColorStop(1, 'rgba(0,0,0,0)');
      g.fillStyle = ref; g.fillRect(cx - 320, 790, 640, 290);
      g.strokeStyle = 'rgba(0,0,0,0.45)'; g.lineWidth = 3;
      for (let y = 820; y < H; y += 52) { g.beginPath(); g.moveTo(0, y); g.lineTo(W, y); g.stroke(); }
    }

    function paintBazaar(g, t = 0) {
      // 深靛暮色夜市 + 层叠木檐 + 成串绯红金边纸灯笼 + 暖光石板街道倒影
      const sky = g.createLinearGradient(0, 0, 0, 740);
      sky.addColorStop(0, '#0f1024'); sky.addColorStop(0.58, '#261e3a'); sky.addColorStop(1, '#4a2c38');
      g.fillStyle = sky; g.fillRect(0, 0, W, 740);

      // 远景建筑与瓦檐剪影
      g.fillStyle = '#181322';
      g.fillRect(0, 220, 420, 560); g.fillRect(1500, 210, 420, 570);
      g.fillRect(420, 340, 280, 440); g.fillRect(1220, 330, 280, 450);
      // 暖色店铺窗格与木格子门帘
      for (const [wx, wy, ww, wh] of [[80, 560, 240, 150], [450, 590, 190, 120], [1280, 590, 190, 120], [1600, 560, 240, 150]]) {
        const wg = g.createLinearGradient(wx, wy, wx, wy + wh);
        wg.addColorStop(0, '#ffd480'); wg.addColorStop(1, '#d87a2e');
        g.fillStyle = wg; g.fillRect(wx, wy, ww, wh);
        // 绯红短暖帘
        g.fillStyle = '#7e2022'; g.fillRect(wx - 4, wy, ww + 8, 30);
        // 竖横木格
        g.strokeStyle = '#2a1816'; g.lineWidth = 5; g.strokeRect(wx, wy, ww, wh);
        for (let gx = wx + 46; gx < wx + ww; gx += 46) {
          g.beginPath(); g.moveTo(gx, wy + 30); g.lineTo(gx, wy + wh); g.stroke();
        }
        g.beginPath(); g.moveTo(wx, wy + wh * 0.58); g.lineTo(wx + ww, wy + wh * 0.58); g.stroke();
      }
      // 挂灯笼绳弧
      g.strokeStyle = '#1a121c'; g.lineWidth = 4;
      const ropes = [200, 320];
      ropes.forEach((ry) => {
        g.beginPath(); g.moveTo(0, ry - 40); g.quadraticCurveTo(W / 2, ry + 130, W, ry - 40); g.stroke();
      });

      // 成串红金纸灯笼
      const sway = Math.sin(t * 0.08) * 6;
      ropes.forEach((ry, ri) => {
        const cnt = 9;
        for (let i = 0; i < cnt; i++) {
          const u = (i + 0.5) / cnt;
          const lx = u * W + sway;
          const ly = (1 - u) * (1 - u) * (ry - 40) + 2 * (1 - u) * u * (ry + 130) + u * u * (ry - 40) + 26;
          const halo = g.createRadialGradient(lx, ly, 8, lx, ly, 120);
          halo.addColorStop(0, 'rgba(255,196,94,0.52)');
          halo.addColorStop(0.45, 'rgba(232,72,54,0.2)');
          halo.addColorStop(1, 'rgba(220,40,30,0)');
          g.fillStyle = halo; g.fillRect(lx - 120, ly - 120, 240, 240);
          g.fillStyle = (i + ri) % 3 === 0 ? '#f6b842' : '#d8382c';
          g.beginPath(); g.ellipse(lx, ly, 24, 30, 0, 0, Math.PI * 2); g.fill();
          g.fillStyle = '#241618'; g.fillRect(lx - 12, ly - 32, 24, 6); g.fillRect(lx - 10, ly + 28, 20, 6);
        }
      });

      // 青石板地面与暖倒影
      const fl = g.createLinearGradient(0, 740, 0, H);
      fl.addColorStop(0, '#2c1e28'); fl.addColorStop(1, '#120d14');
      g.fillStyle = fl; g.fillRect(0, 740, W, H - 740);
      for (let i = 0; i < 6; i++) {
        const rx = 200 + i * 310;
        const refl = g.createRadialGradient(rx, 890, 12, rx, 890, 180);
        refl.addColorStop(0, 'rgba(255,168,78,0.24)'); refl.addColorStop(1, 'rgba(255,120,40,0)');
        g.fillStyle = refl; g.fillRect(rx - 180, 750, 360, 280);
      }
    }

    function paintOcean(g, t = 0) {
      // 深海潜艇铆钉黄铜舷窗 + 幽蓝深渊海面微光 + 巨型未知黑影 + 上升气泡群
      const sea = g.createLinearGradient(0, 0, 0, H);
      sea.addColorStop(0, '#0a4864'); sea.addColorStop(0.45, '#052236'); sea.addColorStop(1, '#020b14');
      g.fillStyle = sea; g.fillRect(0, 0, W, H);

      // 穿透海面的微弱天光柱
      for (let i = 0; i < 5; i++) {
        const bx = 560 + i * 210 + Math.sin(t * 0.03 + i) * 32;
        const ray = g.createLinearGradient(bx, 0, bx - 90, 760);
        ray.addColorStop(0, 'rgba(130,224,255,0.22)');
        ray.addColorStop(1, 'rgba(20,90,130,0)');
        g.fillStyle = ray;
        g.beginPath(); g.moveTo(bx - 42, 0); g.lineTo(bx + 68, 0);
        g.lineTo(bx - 160, 760); g.lineTo(bx - 320, 760); g.closePath(); g.fill();
      }

      // 远方深海巨影（克苏鲁/利维坦剪影）
      g.fillStyle = 'rgba(2,10,18,0.68)';
      g.beginPath();
      g.moveTo(320, 620); g.quadraticCurveTo(780, 410, 1280, 560);
      g.quadraticCurveTo(1480, 620, 1620, 760); g.lineTo(320, 760); g.closePath(); g.fill();

      // 生物荧光点与气泡
      for (let i = 0; i < 28; i++) {
        const bx = 420 + seeded(i, 3) * 1080;
        const by = 860 - ((seeded(i, 4) * 760 + t * (1 + seeded(i, 5))) % 760);
        g.fillStyle = i % 4 === 0 ? 'rgba(100,255,220,0.65)' : 'rgba(190,242,255,0.42)';
        g.beginPath(); g.arc(bx, by, 3 + seeded(i, 6) * 8, 0, Math.PI * 2); g.fill();
      }

      // 潜艇舱壁与圆形舷窗遮罩
      g.save();
      g.beginPath(); g.rect(0, 0, W, H);
      g.arc(W / 2, H / 2 - 18, 418, 0, Math.PI * 2, true);
      g.fillStyle = '#121820'; g.fill();
      g.restore();

      // 左右钢板焊缝、管线与红青仪表盘
      g.strokeStyle = '#1d2732'; g.lineWidth = 4;
      for (const x of [210, 420, 1500, 1710]) { g.beginPath(); g.moveTo(x, 0); g.lineTo(x, H); g.stroke(); }
      g.fillStyle = '#1b242e';
      g.fillRect(0, 240, 410, 26); g.fillRect(0, 790, 430, 34);
      g.fillRect(1510, 300, 410, 28); g.fillRect(1490, 760, 430, 30);
      // 左侧深度压力表
      g.fillStyle = '#1d242e'; g.beginPath(); g.arc(240, 520, 66, 0, Math.PI * 2); g.fill();
      g.strokeStyle = '#6c5a3c'; g.lineWidth = 8; g.stroke();
      g.strokeStyle = '#5ee8d0'; g.lineWidth = 3;
      g.beginPath(); g.moveTo(240, 520); g.lineTo(278, 488); g.stroke();
      g.fillStyle = '#ff5448'; g.beginPath(); g.arc(1660, 480, 9, 0, Math.PI * 2); g.fill();
      g.fillStyle = '#3ef2c8'; g.beginPath(); g.arc(1660, 525, 9, 0, Math.PI * 2); g.fill();

      // 黄铜铆钉窗圈
      g.strokeStyle = '#5c4b32'; g.lineWidth = 44;
      g.beginPath(); g.arc(W / 2, H / 2 - 18, 418, 0, Math.PI * 2); g.stroke();
      g.strokeStyle = '#9e804e'; g.lineWidth = 6;
      g.beginPath(); g.arc(W / 2, H / 2 - 18, 400, 0, Math.PI * 2); g.stroke();
      g.fillStyle = '#c4a46c';
      for (let i = 0; i < 16; i++) {
        const ang = (i / 16) * Math.PI * 2;
        g.beginPath();
        g.arc(W / 2 + Math.cos(ang) * 418, H / 2 - 18 + Math.sin(ang) * 418, 9, 0, Math.PI * 2);
        g.fill();
      }
    }

    return { paintSubway, paintLab, paintBazaar, paintOcean };
  }

  MW.Features.Stage.createUrbanBackgrounds = createUrbanBackgrounds;
})();
