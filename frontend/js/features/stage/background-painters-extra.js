/* Layer: feature (stage)
 * Responsibility: 4 extra deterministic procedural TRPG backgrounds:
 *                 library（古籍书阁）/ forest（迷雾森林）/ shrine（和风神社）/ tavern（暮色酒馆）.
 * Depends on: injected { width, height, seeded }.
 * Exposes: MW.Features.Stage.createExtraBackgrounds(ctx) -> { paintLibrary, paintForest, paintShrine, paintTavern }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createExtraBackgrounds(ctx = {}) {
    const W = Number(ctx.width) || 1920;
    const H = Number(ctx.height) || 1080;
    const seeded = typeof ctx.seeded === 'function'
      ? ctx.seeded
      : (i, s = 1) => { const x = Math.sin(i * 12.9898 + s * 78.233) * 43758.5453; return x - Math.floor(x); };

    // 古籍书阁：对称高大书架 + 拱形月光窗 + 丁达尔斜射光束 + 浮尘
    function paintLibrary(g, t) {
      const bg = g.createLinearGradient(0, 0, 0, H);
      bg.addColorStop(0, '#0f0e16'); bg.addColorStop(0.65, '#1e1918'); bg.addColorStop(1, '#0b0908');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);
      // 拱形高窗
      g.save();
      g.beginPath(); g.moveTo(760, 560); g.lineTo(760, 260); g.arc(960, 260, 200, Math.PI, 0); g.lineTo(1160, 560); g.closePath();
      const sky = g.createLinearGradient(0, 60, 0, 560);
      sky.addColorStop(0, '#1e355e'); sky.addColorStop(1, '#5d7ca8');
      g.fillStyle = sky; g.fill();
      g.strokeStyle = '#181312'; g.lineWidth = 10;
      g.beginPath(); g.moveTo(960, 60); g.lineTo(960, 560); g.moveTo(760, 320); g.lineTo(1160, 320); g.stroke();
      g.fillStyle = '#f2ecd6'; g.beginPath(); g.arc(1030, 190, 40, 0, 7); g.fill();
      g.restore();
      // 两侧书架
      for (const sx of [0, 300, 1320, 1620]) {
        g.fillStyle = '#15100c'; g.fillRect(sx, 0, 280, 920);
        for (let r = 0; r < 6; r++) {
          const y = 135 + r * 130;
          g.fillStyle = '#241a13'; g.fillRect(sx + 8, y, 264, 12);
          for (let x = sx + 18; x < sx + 258; x += 18) {
            const hh = 56 + ((x * 7 + r * 19) % 44);
            const cols = ['#4f2a2a', '#2b3a42', '#4a3d28', '#332d45', '#5a4630'];
            g.fillStyle = cols[Math.floor(seeded(x, r + 3) * cols.length)];
            g.fillRect(x, y - hh, 13, hh);
            g.fillStyle = 'rgba(232,196,120,0.28)';
            g.fillRect(x + 2, y - hh + 12, 9, 3);
          }
        }
      }
      // 木梯
      g.strokeStyle = '#4c3622'; g.lineWidth = 9;
      g.beginPath(); g.moveTo(1265, 160); g.lineTo(1355, 920); g.moveTo(1345, 160); g.lineTo(1435, 920); g.stroke();
      g.lineWidth = 5;
      for (let i = 0; i < 8; i++) {
        const y = 240 + i * 82, dx = i * 9;
        g.beginPath(); g.moveTo(1274 + dx, y); g.lineTo(1354 + dx, y); g.stroke();
      }
      // 地板与斜射月光
      const fl = g.createLinearGradient(0, 880, 0, H);
      fl.addColorStop(0, '#1e1610'); fl.addColorStop(1, '#0c0907');
      g.fillStyle = fl; g.fillRect(0, 880, W, H - 880);
      g.save(); g.globalCompositeOperation = 'screen';
      const beam = g.createLinearGradient(960, 80, 740, H);
      beam.addColorStop(0, 'rgba(180,210,255,0.22)'); beam.addColorStop(1, 'rgba(120,160,220,0)');
      g.fillStyle = beam;
      g.beginPath(); g.moveTo(760, 120); g.lineTo(1160, 120); g.lineTo(1280, H); g.lineTo(520, H); g.closePath(); g.fill();
      for (let i = 0; i < 42; i++) {
        const x = 620 + seeded(i, 11) * 620 + Math.sin(t * 0.015 + i) * 35;
        const y = 160 + seeded(i, 12) * 820 + Math.cos(t * 0.012 + i) * 20;
        g.fillStyle = `rgba(235,240,255,${0.18 + 0.32 * Math.abs(Math.sin(t * 0.04 + i))})`;
        g.beginPath(); g.arc(x, y, 1.5 + seeded(i, 13) * 2.5, 0, 7); g.fill();
      }
      g.restore();
      const vg = g.createRadialGradient(960, 520, 260, 960, 520, 1160);
      vg.addColorStop(0, 'transparent'); vg.addColorStop(1, 'rgba(0,0,0,0.68)');
      g.fillStyle = vg; g.fillRect(0, 0, W, H);
    }

    // 迷雾森林：明月悬空 + 远近分层针叶林剪影 + 地面冷雾 + 萤火
    function paintForest(g, t) {
      const sky = g.createLinearGradient(0, 0, 0, H);
      sky.addColorStop(0, '#071320'); sky.addColorStop(0.45, '#17384a'); sky.addColorStop(0.78, '#1e4249'); sky.addColorStop(1, '#091518');
      g.fillStyle = sky; g.fillRect(0, 0, W, H);
      // 星点与明月
      for (let i = 0; i < 42; i++) {
        const a = 0.18 + 0.45 * Math.abs(Math.sin(t * 0.025 + i));
        g.fillStyle = `rgba(220,242,248,${a.toFixed(3)})`;
        g.fillRect(seeded(i, 15) * W, seeded(i, 16) * 340, 2, 2);
      }
      const mg = g.createRadialGradient(960, 235, 30, 960, 235, 480);
      mg.addColorStop(0, 'rgba(228,248,252,0.72)'); mg.addColorStop(0.22, 'rgba(138,200,214,0.28)'); mg.addColorStop(1, 'transparent');
      g.fillStyle = mg; g.fillRect(460, 0, 1000, 720);
      g.fillStyle = 'rgba(238,250,252,0.92)'; g.beginPath(); g.arc(960, 235, 68, 0, 7); g.fill();
      // 辅助画一棵松柏（保留中央月光通道）
      const drawPine = (x, baseY, height, width, col, lean) => {
        g.fillStyle = col;
        g.beginPath();
        g.moveTo(x - width * 0.08, baseY);
        g.lineTo(x + width * 0.08, baseY);
        g.lineTo(x + lean + width * 0.02, baseY - height);
        g.lineTo(x + lean - width * 0.02, baseY - height);
        g.closePath(); g.fill();
        const tiers = 5;
        for (let k = 0; k < tiers; k++) {
          const frac = k / tiers;
          const ty = baseY - height * (0.28 + frac * 0.64);
          const tw = width * (1.0 - frac * 0.58);
          const tx = x + lean * (0.3 + frac * 0.7);
          const th = height * 0.28;
          g.beginPath();
          g.moveTo(tx, ty - th * 0.78);
          g.lineTo(tx - tw * 0.56, ty + th * 0.35);
          g.lineTo(tx - tw * 0.22, ty + th * 0.22);
          g.lineTo(tx, ty + th * 0.38);
          g.lineTo(tx + tw * 0.22, ty + th * 0.22);
          g.lineTo(tx + tw * 0.56, ty + th * 0.35);
          g.closePath(); g.fill();
        }
      };
      // 远山丘陵与远景松林
      g.fillStyle = '#142f39';
      g.beginPath(); g.moveTo(0, 730); g.quadraticCurveTo(460, 620, 960, 680); g.quadraticCurveTo(1460, 600, W, 710); g.lineTo(W, H); g.lineTo(0, H); g.closePath(); g.fill();
      for (let i = 0; i < 24; i++) {
        const x = seeded(i, 21) * W;
        if (Math.abs(x - 960) < 110) continue;
        drawPine(x, 720, 220 + seeded(i, 22) * 190, 70 + seeded(i, 23) * 45, '#122c36', (seeded(i, 24) - 0.5) * 12);
      }
      const fog1 = g.createLinearGradient(0, 500, 0, H);
      fog1.addColorStop(0, 'transparent'); fog1.addColorStop(0.55, 'rgba(155,212,218,0.20)'); fog1.addColorStop(1, 'rgba(16,34,38,0.42)');
      g.fillStyle = fog1; g.fillRect(0, 500, W, H - 500);
      // 中景树林（两侧错落）
      for (let i = 0; i < 14; i++) {
        const side = i % 2 === 0 ? -1 : 1;
        const x = 960 + side * (210 + seeded(i, 51) * 740);
        drawPine(x, 960, 420 + seeded(i, 52) * 320, 120 + seeded(i, 53) * 75, '#0b1e25', (seeded(i, 54) - 0.5) * 16);
      }
      const fog2 = g.createLinearGradient(0, 640, 0, H);
      fog2.addColorStop(0, 'transparent'); fog2.addColorStop(0.5, 'rgba(115,175,185,0.16)'); fog2.addColorStop(1, 'rgba(8,18,22,0.52)');
      g.fillStyle = fog2; g.fillRect(0, 640, W, H - 640);
      // 前景左右画框大树（不挡画面中心）
      for (const [fx, fw, col] of [[42, 76, '#050d11'], [205, 48, '#071216'], [1710, 52, '#071216'], [1875, 84, '#050d11']]) {
        g.fillStyle = col;
        g.beginPath(); g.moveTo(fx - fw * 0.65, H); g.lineTo(fx + fw * 0.65, H); g.lineTo(fx + fw * 0.38, 0); g.lineTo(fx - fw * 0.38, 0); g.closePath(); g.fill();
        g.beginPath(); g.moveTo(fx, 180); g.quadraticCurveTo(fx + (fx < 960 ? 150 : -150), 220, fx + (fx < 960 ? 290 : -290), 140); g.lineTo(fx + (fx < 960 ? 280 : -280), 162); g.quadraticCurveTo(fx + (fx < 960 ? 140 : -140), 245, fx, 215); g.closePath(); g.fill();
      }
      // 飘动萤火
      for (let i = 0; i < 30; i++) {
        const x = seeded(i, 111) * W + Math.sin(t * 0.015 + i * 2) * 65;
        const y = 380 + seeded(i, 112) * 620 + Math.cos(t * 0.02 + i) * 35;
        const a = 0.25 + 0.72 * Math.abs(Math.sin(t * 0.05 + i));
        g.fillStyle = `rgba(198,255,155,${(a * 0.32).toFixed(3)})`; g.beginPath(); g.arc(x, y, 11, 0, 7); g.fill();
        g.fillStyle = `rgba(238,255,210,${a.toFixed(3)})`; g.beginPath(); g.arc(x, y, 2.8, 0, 7); g.fill();
      }
    }

    // 和风神社：暮紫星空 + 翘檐鸟居 + 石灯笼暖光 + 树枝樱瓣
    function paintShrine(g, t) {
      const sky = g.createLinearGradient(0, 0, 0, H);
      sky.addColorStop(0, '#16122e'); sky.addColorStop(0.48, '#55295d'); sky.addColorStop(0.76, '#d87058'); sky.addColorStop(1, '#261420');
      g.fillStyle = sky; g.fillRect(0, 0, W, H);
      // 夕暮余晖光晕
      const glow = g.createRadialGradient(960, 700, 40, 960, 700, 620);
      glow.addColorStop(0, 'rgba(255,168,118,0.34)'); glow.addColorStop(1, 'transparent');
      g.fillStyle = glow; g.fillRect(200, 120, 1520, 760);
      for (let i = 0; i < 56; i++) {
        const a = 0.22 + 0.65 * Math.abs(Math.sin(t * 0.03 + i));
        g.fillStyle = `rgba(255,244,225,${a.toFixed(3)})`;
        g.fillRect(seeded(i, 201) * W, seeded(i, 202) * H * 0.48, 2.2, 2.2);
      }
      // 远山层叠与石阶
      g.fillStyle = '#2d192f';
      g.beginPath(); g.moveTo(0, 680); g.quadraticCurveTo(380, 510, 820, 620); g.quadraticCurveTo(1320, 460, W, 640); g.lineTo(W, H); g.lineTo(0, H); g.closePath(); g.fill();
      g.fillStyle = '#201222';
      g.beginPath(); g.moveTo(0, 750); g.quadraticCurveTo(500, 570, 960, 680); g.quadraticCurveTo(1420, 550, W, 730); g.lineTo(W, H); g.lineTo(0, H); g.closePath(); g.fill();
      g.fillStyle = '#32222f';
      g.beginPath(); g.moveTo(610, H); g.lineTo(835, 690); g.lineTo(1085, 690); g.lineTo(1310, H); g.closePath(); g.fill();
      for (let i = 0; i < 11; i++) {
        const y = 708 + i * 36, half = 128 + i * 21;
        g.fillStyle = i % 2 ? 'rgba(255,215,190,0.06)' : 'rgba(0,0,0,0.16)';
        g.fillRect(960 - half, y, half * 2, 18);
        g.strokeStyle = 'rgba(255,215,190,0.16)'; g.lineWidth = 2;
        g.beginPath(); g.moveTo(960 - half, y); g.lineTo(960 + half, y); g.stroke();
      }
      // 翘檐鸟居
      g.fillStyle = '#b1282c';
      g.fillRect(722, 290, 44, 440); g.fillRect(1154, 290, 44, 440);
      g.fillStyle = '#1b0f14';
      g.fillRect(712, 692, 64, 42); g.fillRect(1144, 692, 64, 42);
      g.fillStyle = '#b1282c';
      g.fillRect(658, 336, 604, 26);
      // 顶部翘曲笠木
      g.beginPath();
      g.moveTo(575, 226); g.quadraticCurveTo(960, 266, 1345, 226);
      g.lineTo(1332, 274); g.quadraticCurveTo(960, 306, 588, 274);
      g.closePath(); g.fill();
      g.fillStyle = '#1d1015';
      g.beginPath();
      g.moveTo(568, 212); g.quadraticCurveTo(960, 254, 1352, 212);
      g.lineTo(1346, 232); g.quadraticCurveTo(960, 270, 574, 232);
      g.closePath(); g.fill();
      // 扁额
      g.fillStyle = '#1f1318'; g.fillRect(932, 278, 56, 78);
      g.strokeStyle = '#c89e4e'; g.lineWidth = 3; g.strokeRect(936, 282, 48, 70);
      // 两侧石灯笼与暖光
      for (const lx of [490, 1430]) {
        g.fillStyle = '#261e26';
        g.fillRect(lx - 38, 868, 76, 36);
        g.fillRect(lx - 18, 710, 36, 160);
        g.fillRect(lx - 48, 694, 96, 20);
        g.fillRect(lx - 36, 636, 72, 60);
        g.beginPath(); g.moveTo(lx - 76, 638); g.quadraticCurveTo(lx, 594, lx + 76, 638); g.closePath(); g.fill();
        g.beginPath(); g.arc(lx, 598, 12, 0, 7); g.fill();
        const lg = g.createRadialGradient(lx, 666, 8, lx, 666, 260);
        lg.addColorStop(0, 'rgba(255,224,132,0.88)'); lg.addColorStop(0.24, 'rgba(255,156,78,0.24)'); lg.addColorStop(1, 'transparent');
        g.fillStyle = lg; g.fillRect(lx - 260, 406, 520, 520);
        g.fillStyle = '#ffebb0'; g.fillRect(lx - 20, 648, 40, 34);
        g.strokeStyle = '#261e26'; g.lineWidth = 4; g.beginPath(); g.moveTo(lx, 648); g.lineTo(lx, 682); g.stroke();
      }
      // 上角暗枝剪影（樱/松构图框景）
      g.strokeStyle = '#140c14'; g.lineWidth = 14;
      g.beginPath(); g.moveTo(-20, 140); g.quadraticCurveTo(180, 190, 380, 90); g.stroke();
      g.beginPath(); g.moveTo(W + 20, 170); g.quadraticCurveTo(1710, 210, 1520, 105); g.stroke();
      for (let i = 0; i < 24; i++) {
        const x = (seeded(i, 215) * W + t * 1.4) % W;
        const y = (seeded(i, 216) * H + t * 0.9) % H;
        g.save(); g.translate(x, y); g.rotate(t * 0.04 + i);
        g.fillStyle = 'rgba(255,192,212,0.72)'; g.beginPath(); g.ellipse(0, 0, 8, 4, 0, 0, 7); g.fill();
        g.restore();
      }
    }

    // 暮色酒馆：暖琥珀吊灯 + 独立夜窗明月 + 木质吧台酒架与酒杯
    function paintTavern(g, t) {
      const bg = g.createLinearGradient(0, 0, 0, H);
      bg.addColorStop(0, '#1e120c'); bg.addColorStop(0.65, '#331c11'); bg.addColorStop(1, '#140b07');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);
      // 木墙板纹理
      for (let x = 0; x < W; x += 64) {
        g.fillStyle = (x / 64) % 2 ? 'rgba(255,190,120,0.03)' : 'rgba(0,0,0,0.12)';
        g.fillRect(x, 0, 32, 740);
      }
      // 独立夜窗明月（与吊灯错开避免遮挡）
      g.fillStyle = '#0c162c'; g.fillRect(110, 185, 300, 355);
      const wg = g.createRadialGradient(220, 275, 10, 220, 275, 160);
      wg.addColorStop(0, 'rgba(180,210,255,0.28)'); wg.addColorStop(1, 'transparent');
      g.fillStyle = wg; g.fillRect(110, 185, 300, 355);
      g.fillStyle = '#f4e7c0'; g.beginPath(); g.arc(220, 275, 28, 0, 7); g.fill();
      g.fillStyle = '#1c2b48'; g.fillRect(110, 465, 300, 75);
      g.strokeStyle = '#1b0f09'; g.lineWidth = 10; g.strokeRect(110, 185, 300, 355);
      g.beginPath(); g.moveTo(260, 185); g.lineTo(260, 540); g.moveTo(110, 362); g.lineTo(410, 362); g.stroke();
      // 吧台后酒架
      g.fillStyle = '#24120a'; g.fillRect(620, 160, 1080, 520);
      for (let r = 0; r < 3; r++) {
        const y = 310 + r * 145;
        g.fillStyle = '#472617'; g.fillRect(640, y, 1040, 14);
        for (let i = 0; i < 18; i++) {
          const x = 664 + i * 54, bh = 54 + Math.floor(seeded(i, r + 31) * 32);
          const cols = ['#5a8e4a', '#a84f2b', '#c6933b', '#3f6282', '#7a3444'];
          g.fillStyle = cols[Math.floor(seeded(i + r * 7, 32) * cols.length)];
          g.fillRect(x, y - bh, 22, bh); g.fillRect(x + 6, y - bh - 18, 10, 18);
          g.fillStyle = 'rgba(255,245,210,0.34)'; g.fillRect(x + 4, y - bh + 8, 4, bh - 16);
        }
      }
      // 吧台桌面与护板
      const bar = g.createLinearGradient(0, 720, 0, H);
      bar.addColorStop(0, '#62351d'); bar.addColorStop(0.08, '#3f2111'); bar.addColorStop(0.18, '#28140a'); bar.addColorStop(1, '#140a05');
      g.fillStyle = bar; g.fillRect(0, 720, W, H - 720);
      g.fillStyle = 'rgba(255,210,136,0.22)'; g.fillRect(0, 720, W, 5);
      for (let x = 90; x < W; x += 220) {
        g.strokeStyle = 'rgba(0,0,0,0.32)'; g.lineWidth = 4; g.strokeRect(x, 790, 160, 210);
      }
      // 吧台酒杯剪影
      g.fillStyle = 'rgba(245,215,165,0.25)';
      g.fillRect(1310, 682, 26, 38); g.fillRect(1346, 690, 22, 30);
      g.fillStyle = '#e5a448'; g.fillRect(1313, 696, 20, 22);
      // 暖琥珀吊灯（与夜窗完全错开）
      for (const [i, lx] of [580, 1020, 1460].entries()) {
        const pulse = 0.86 + 0.14 * Math.sin(t * 0.04 + i * 1.7);
        g.strokeStyle = '#140c08'; g.lineWidth = 4; g.beginPath(); g.moveTo(lx, 0); g.lineTo(lx, 205); g.stroke();
        g.fillStyle = '#2e1d14'; g.beginPath(); g.moveTo(lx - 58, 248); g.lineTo(lx - 18, 204); g.lineTo(lx + 18, 204); g.lineTo(lx + 58, 248); g.closePath(); g.fill();
        g.fillStyle = '#ffe7a6'; g.beginPath(); g.arc(lx, 250, 12, 0, Math.PI); g.fill();
        const lg = g.createRadialGradient(lx, 256, 8, lx, 320, 490);
        lg.addColorStop(0, `rgba(255,220,140,${(0.62 * pulse).toFixed(3)})`);
        lg.addColorStop(0.28, `rgba(255,165,80,${(0.18 * pulse).toFixed(3)})`);
        lg.addColorStop(1, 'transparent');
        g.fillStyle = lg; g.fillRect(lx - 490, 100, 980, 760);
      }
      const vg = g.createRadialGradient(960, 500, 260, 960, 500, 1180);
      vg.addColorStop(0, 'transparent'); vg.addColorStop(1, 'rgba(0,0,0,0.58)');
      g.fillStyle = vg; g.fillRect(0, 0, W, H);
    }

    // 废旧医院：冷青透视走廊 + 闪烁日光灯带 + 磨砂双开门与红光安全出口
    function paintHospital(g, t) {
      const bg = g.createLinearGradient(0, 0, 0, H);
      bg.addColorStop(0, '#0a1416'); bg.addColorStop(0.5, '#172c2e'); bg.addColorStop(1, '#0d1a1c');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);
      // 透视天花板、墙面与地面
      g.fillStyle = '#1e3638';
      g.beginPath(); g.moveTo(0, 0); g.lineTo(660, 290); g.lineTo(660, 760); g.lineTo(0, H); g.closePath(); g.fill();
      g.beginPath(); g.moveTo(W, 0); g.lineTo(1260, 290); g.lineTo(1260, 760); g.lineTo(W, H); g.closePath(); g.fill();
      g.fillStyle = '#122224'; g.fillRect(660, 290, 600, 470);
      // 地面瓷砖透视网格
      const fl = g.createLinearGradient(0, 760, 0, H);
      fl.addColorStop(0, '#16282a'); fl.addColorStop(1, '#091214');
      g.fillStyle = fl; g.beginPath(); g.moveTo(0, H); g.lineTo(660, 760); g.lineTo(1260, 760); g.lineTo(W, H); g.closePath(); g.fill();
      g.strokeStyle = 'rgba(130,190,185,0.12)'; g.lineWidth = 2;
      for (let i = 0; i <= 6; i++) {
        const bx = i * (W / 6), tx = 660 + i * 100;
        g.beginPath(); g.moveTo(bx, H); g.lineTo(tx, 760); g.stroke();
      }
      for (let r = 1; r <= 6; r++) {
        const y = 760 + Math.pow(r / 6, 1.45) * 320;
        const left = 660 - (y - 760) * (660 / 320);
        g.beginPath(); g.moveTo(left, y); g.lineTo(W - left, y); g.stroke();
      }
      // 两侧墙裙线与门框
      g.strokeStyle = 'rgba(110,165,160,0.22)'; g.lineWidth = 4;
      g.beginPath(); g.moveTo(0, 680); g.lineTo(660, 560); g.moveTo(W, 680); g.lineTo(1260, 560); g.stroke();
      // 尽头双开磨砂门
      g.fillStyle = '#0e1b1d'; g.fillRect(820, 380, 280, 380);
      g.fillStyle = 'rgba(135,195,190,0.24)';
      g.fillRect(844, 420, 102, 160); g.fillRect(974, 420, 102, 160);
      g.strokeStyle = '#0a1214'; g.lineWidth = 6; g.beginPath(); g.moveTo(960, 380); g.lineTo(960, 760); g.stroke();
      // 红色安全出口灯牌
      const exGlow = 0.8 + 0.2 * Math.sin(t * 0.08);
      const rg = g.createRadialGradient(960, 330, 8, 960, 330, 210);
      rg.addColorStop(0, `rgba(255,64,72,${(0.55 * exGlow).toFixed(3)})`); rg.addColorStop(1, 'transparent');
      g.fillStyle = rg; g.fillRect(750, 120, 420, 420);
      g.fillStyle = '#c82a34'; g.fillRect(910, 314, 100, 32);
      g.fillStyle = '#ffd6d9'; g.font = 'bold 18px sans-serif'; g.textAlign = 'center'; g.fillText('EXIT', 960, 336);
      // 顶部闪烁日光灯带
      const flick = (Math.sin(t * 0.45) > 0.88 && Math.sin(t * 1.9) > 0.2) ? 0.35 : 0.92;
      for (const [y0, w0] of [[68, 420], [182, 260], [250, 150]]) {
        const lg = g.createRadialGradient(960, y0, 10, 960, y0 + 120, w0);
        lg.addColorStop(0, `rgba(210,250,245,${(0.45 * flick).toFixed(3)})`); lg.addColorStop(1, 'transparent');
        g.fillStyle = lg; g.fillRect(960 - w0, y0 - 60, w0 * 2, 340);
        g.fillStyle = `rgba(232,255,252,${flick.toFixed(3)})`; g.fillRect(960 - w0 * 0.38, y0, w0 * 0.76, 12);
      }
      const vg = g.createRadialGradient(960, 520, 240, 960, 520, 1140);
      vg.addColorStop(0, 'transparent'); vg.addColorStop(1, 'rgba(0,0,0,0.68)');
      g.fillStyle = vg; g.fillRect(0, 0, W, H);
    }

    // 夜行列车：暖胡桃木卧铺包厢 + 飞驰城市灯影车窗 + 雨丝与黄铜台灯
    function paintTrain(g, t) {
      const bg = g.createLinearGradient(0, 0, 0, H);
      bg.addColorStop(0, '#18100d'); bg.addColorStop(0.65, '#2b1b13'); bg.addColorStop(1, '#120a07');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);
      // 车窗外飞驰夜景
      g.save();
      g.beginPath(); g.roundRect ? g.roundRect(190, 185, 1540, 465, 22) : g.rect(190, 185, 1540, 465);
      g.clip();
      const sky = g.createLinearGradient(0, 185, 0, 650);
      sky.addColorStop(0, '#070e20'); sky.addColorStop(0.65, '#132440'); sky.addColorStop(1, '#1b2b42');
      g.fillStyle = sky; g.fillRect(190, 185, 1540, 465);
      // 飞驰楼影
      g.fillStyle = '#090f1d';
      for (let i = 0; i < 14; i++) {
        const x = ((seeded(i, 301) * 2000 - t * 6.5) % 2000 + 2000) % 2000 - 200;
        const bh = 110 + seeded(i, 302) * 190, bw = 80 + seeded(i, 303) * 110;
        g.fillRect(x, 650 - bh, bw, bh);
      }
      // 拖尾路灯光斑
      for (let i = 0; i < 18; i++) {
        const x = ((seeded(i, 308) * 2200 - t * 18) % 2200 + 2200) % 2200 - 200;
        const y = 510 + seeded(i, 309) * 110;
        const col = i % 3 === 0 ? 'rgba(255,205,120,0.72)' : 'rgba(130,200,255,0.5)';
        g.fillStyle = col; g.fillRect(x, y, 52 + seeded(i, 310) * 65, 5);
      }
      // 斜向雨丝
      g.strokeStyle = 'rgba(210,232,255,0.22)'; g.lineWidth = 2;
      for (let i = 0; i < 40; i++) {
        const rx = 190 + ((seeded(i, 315) * 1540 - t * 5) % 1540 + 1540) % 1540;
        const ry = 185 + ((seeded(i, 316) * 465 + t * 9) % 465);
        g.beginPath(); g.moveTo(rx, ry); g.lineTo(rx - 14, ry + 34); g.stroke();
      }
      g.restore();
      g.strokeStyle = '#3c2416'; g.lineWidth = 18; g.strokeRect(190, 185, 1540, 465);
      g.fillStyle = '#25150c'; g.fillRect(948, 185, 24, 465);
      // 顶部行李架
      g.strokeStyle = '#9c7848'; g.lineWidth = 6;
      g.beginPath(); g.moveTo(150, 128); g.lineTo(1770, 128); g.moveTo(150, 108); g.lineTo(1770, 108); g.stroke();
      // 车窗下木桌与台灯
      const desk = g.createLinearGradient(0, 720, 0, H);
      desk.addColorStop(0, '#5a321c'); desk.addColorStop(0.14, '#361c0f'); desk.addColorStop(1, '#140a05');
      g.fillStyle = desk; g.fillRect(0, 720, W, H - 720);
      g.fillStyle = '#c89b4e'; g.fillRect(938, 610, 44, 110);
      g.fillStyle = '#f2ce78'; g.beginPath(); g.moveTo(892, 616); g.lineTo(920, 560); g.lineTo(1000, 560); g.lineTo(1028, 616); g.closePath(); g.fill();
      const lg = g.createRadialGradient(960, 620, 12, 960, 660, 440);
      lg.addColorStop(0, 'rgba(255,220,145,0.68)'); lg.addColorStop(0.32, 'rgba(255,162,78,0.2)'); lg.addColorStop(1, 'transparent');
      g.fillStyle = lg; g.fillRect(520, 260, 880, 760);
      // 两侧红绒窗帘
      g.fillStyle = '#3b1518'; g.fillRect(150, 165, 115, 510); g.fillRect(1655, 165, 115, 510);
      const vg = g.createRadialGradient(960, 500, 280, 960, 500, 1180);
      vg.addColorStop(0, 'transparent'); vg.addColorStop(1, 'rgba(0,0,0,0.58)');
      g.fillStyle = vg; g.fillRect(0, 0, W, H);
    }

    // 夕阳教室：金色斜阳窗户 + 墨绿黑板 + 木质课桌透视 + 浮尘
    function paintClassroom(g, t) {
      const bg = g.createLinearGradient(0, 0, W, H);
      bg.addColorStop(0, '#5a3228'); bg.addColorStop(0.5, '#3b2422'); bg.addColorStop(1, '#1d1314');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);
      // 左侧高窗与晚霞
      const sky = g.createLinearGradient(0, 80, 0, 660);
      sky.addColorStop(0, '#e87e42'); sky.addColorStop(0.55, '#ffc072'); sky.addColorStop(1, '#ffe4a6');
      g.fillStyle = sky; g.fillRect(0, 100, 390, 560);
      g.strokeStyle = '#2d1c16'; g.lineWidth = 14;
      for (const wy of [100, 285, 470, 660]) { g.beginPath(); g.moveTo(0, wy); g.lineTo(395, wy); g.stroke(); }
      for (const wx of [130, 260, 390]) { g.beginPath(); g.moveTo(wx, 100); g.lineTo(wx, 660); g.stroke(); }
      // 中央墨绿黑板
      g.fillStyle = '#5c3c24'; g.fillRect(510, 175, 1140, 440);
      g.fillStyle = '#1f4232'; g.fillRect(534, 199, 1092, 392);
      g.strokeStyle = 'rgba(245,240,220,0.22)'; g.lineWidth = 3;
      g.beginPath(); g.moveTo(610, 268); g.lineTo(960, 268); g.moveTo(610, 316); g.lineTo(840, 316); g.moveTo(610, 364); g.lineTo(1040, 364); g.stroke();
      g.fillStyle = '#6a462a'; g.fillRect(534, 588, 1092, 18);
      // 地板与木质课桌剪影
      const fl = g.createLinearGradient(0, 720, 0, H);
      fl.addColorStop(0, '#3a2216'); fl.addColorStop(1, '#1a0e09');
      g.fillStyle = fl; g.fillRect(0, 720, W, H - 720);
      for (const [dx, dy, dw] of [[420, 760, 240], [820, 760, 260], [1260, 760, 240], [260, 860, 320], [790, 860, 340], [1340, 860, 320]]) {
        g.fillStyle = '#5e3820'; g.fillRect(dx, dy, dw, 28);
        g.fillStyle = '#2b1a12'; g.fillRect(dx + 16, dy + 28, 14, 120); g.fillRect(dx + dw - 30, dy + 28, 14, 120);
        g.fillStyle = 'rgba(255,205,130,0.22)'; g.fillRect(dx, dy, dw, 5);
      }
      // 金色斜阳丁达尔光束与浮尘
      g.save(); g.globalCompositeOperation = 'screen';
      const beam = g.createLinearGradient(80, 140, 1380, H);
      beam.addColorStop(0, 'rgba(255,196,112,0.34)'); beam.addColorStop(0.65, 'rgba(255,152,78,0.12)'); beam.addColorStop(1, 'transparent');
      g.fillStyle = beam;
      g.beginPath(); g.moveTo(0, 100); g.lineTo(390, 100); g.lineTo(1560, H); g.lineTo(420, H); g.closePath(); g.fill();
      for (let i = 0; i < 36; i++) {
        const x = 180 + seeded(i, 401) * 1240 + Math.sin(t * 0.015 + i) * 28;
        const y = 160 + seeded(i, 402) * 820 + Math.cos(t * 0.012 + i) * 18;
        g.fillStyle = `rgba(255,232,175,${(0.18 + 0.35 * Math.abs(Math.sin(t * 0.04 + i))).toFixed(3)})`;
        g.beginPath(); g.arc(x, y, 1.8 + seeded(i, 403) * 2.5, 0, 7); g.fill();
      }
      g.restore();
    }

    // 庄严法庭：深胡桃木对称护墙 + 拱窗冷光 + 高耸法官席与铜徽
    function paintCourt(g, t) {
      const bg = g.createLinearGradient(0, 0, 0, H);
      bg.addColorStop(0, '#161110'); bg.addColorStop(0.6, '#281b15'); bg.addColorStop(1, '#120b08');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);
      // 两侧高拱冷光窗
      for (const wx of [180, 1520]) {
        g.fillStyle = '#1b2b42';
        g.beginPath(); g.moveTo(wx, 520); g.lineTo(wx, 220); g.arc(wx + 110, 220, 110, Math.PI, 0); g.lineTo(wx + 220, 520); g.closePath(); g.fill();
        g.strokeStyle = '#1a110d'; g.lineWidth = 10; g.stroke();
        g.beginPath(); g.moveTo(wx + 110, 110); g.lineTo(wx + 110, 520); g.moveTo(wx, 340); g.lineTo(wx + 220, 340); g.stroke();
        const beam = g.createLinearGradient(wx + 110, 180, 960, 880);
        beam.addColorStop(0, 'rgba(175,208,245,0.2)'); beam.addColorStop(1, 'transparent');
        g.save(); g.globalCompositeOperation = 'screen'; g.fillStyle = beam;
        g.beginPath(); g.moveTo(wx, 180); g.lineTo(wx + 220, 180); g.lineTo(wx + 360 + (wx < 960 ? 180 : -360), H); g.lineTo(wx - 40 + (wx < 960 ? 80 : -260), H); g.closePath(); g.fill();
        g.restore();
      }
      // 中央深色护墙与金色天平徽记
      g.fillStyle = '#1e130e'; g.fillRect(540, 110, 840, 720);
      g.strokeStyle = 'rgba(206,168,94,0.38)'; g.lineWidth = 4; g.strokeRect(560, 130, 800, 680);
      g.beginPath(); g.arc(960, 290, 62, 0, 7); g.stroke();
      // 金色天平徽记
      g.beginPath(); g.moveTo(960, 246); g.lineTo(960, 328); g.moveTo(940, 328); g.lineTo(980, 328);
      g.moveTo(918, 266); g.lineTo(1002, 266);
      g.moveTo(918, 266); g.lineTo(908, 294); g.lineTo(928, 294); g.closePath();
      g.moveTo(1002, 266); g.lineTo(992, 294); g.lineTo(1012, 294); g.closePath(); g.stroke();
      // 高耸法官席
      const bench = g.createLinearGradient(0, 560, 0, H);
      bench.addColorStop(0, '#4a2c1c'); bench.addColorStop(0.18, '#2d1a10'); bench.addColorStop(1, '#140b07');
      g.fillStyle = bench; g.fillRect(420, 560, 1080, 320);
      g.fillStyle = '#3c2315'; g.fillRect(220, 780, 1480, 300);
      g.strokeStyle = 'rgba(206,168,94,0.18)'; g.lineWidth = 3;
      for (const px of [470, 700, 930, 1160]) g.strokeRect(px, 600, 190, 150);
      // 暖色黄铜台灯呼吸微光
      for (const lx of [640, 1280]) {
        const p = 0.9 + 0.1 * Math.sin(t * 0.03 + lx);
        const lg = g.createRadialGradient(lx, 550, 8, lx, 550, 240);
        lg.addColorStop(0, `rgba(255,214,128,${(0.45 * p).toFixed(3)})`); lg.addColorStop(1, 'transparent');
        g.fillStyle = lg; g.fillRect(lx - 240, 310, 480, 480);
        g.fillStyle = '#d4a64c'; g.fillRect(lx - 26, 540, 52, 16); g.fillRect(lx - 6, 556, 12, 12);
      }
      const vg = g.createRadialGradient(960, 500, 280, 960, 500, 1180);
      vg.addColorStop(0, 'transparent'); vg.addColorStop(1, 'rgba(0,0,0,0.6)');
      g.fillStyle = vg; g.fillRect(0, 0, W, H);
    }

    return { paintLibrary, paintForest, paintShrine, paintTavern, paintHospital, paintTrain, paintClassroom, paintCourt };
  }

  MW.Features.Stage.createExtraBackgrounds = createExtraBackgrounds;
})();
