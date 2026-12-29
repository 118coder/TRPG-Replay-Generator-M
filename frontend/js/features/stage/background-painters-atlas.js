/* Layer: feature (stage)
 * Responsibility: Four additional deterministic procedural TRPG backdrops (16 -> 20 total):
 *                 dungeon (地下石牢), rooftop (黄昏天台), cemetery (月夜墓园), museum (深夜博物馆).
 *                 Zero shadowBlur, deterministic seeded placement, suitable for live stage & offline movie render.
 * Depends on: injected ctx { width, height, seeded }.
 * Exposes: MW.Features.Stage.createAtlasBackgrounds(ctx) -> { paintDungeon, paintRooftop, paintCemetery, paintMuseum }.
 */
(function () {
  'use strict';
  const MW = (window.MW = window.MW || {});
  MW.Features = MW.Features || {};
  MW.Features.Stage = MW.Features.Stage || {};

  function createAtlasBackgrounds(ctx = {}) {
    const W = Number(ctx.width) || 1920, H = Number(ctx.height) || 1080;
    const seeded = typeof ctx.seeded === 'function'
      ? ctx.seeded
      : (i, k = 1) => { const x = Math.sin((i + 1) * 12.9898 + k * 78.233) * 43758.5453; return x - Math.floor(x); };

    function paintDungeon(g, t = 0) {
      // 石砌拱顶 + 铁栅牢门 + 双壁挂火把暖光 + 潮湿石板反光与锁链
      const bg = g.createLinearGradient(0, 0, 0, H);
      bg.addColorStop(0, '#0f1218'); bg.addColorStop(0.62, '#1c2029'); bg.addColorStop(1, '#101216');
      g.fillStyle = bg; g.fillRect(0, 0, W, H);

      // 墙面错缝石砖
      for (let row = 0; row < 12; row++) {
        const y = row * 66;
        const off = (row % 2) * 70;
        for (let col = -1; col < 15; col++) {
          const x = col * 140 + off;
          const v = Math.floor(24 + seeded(row * 31 + col, 1) * 18);
          g.fillStyle = `rgb(${v},${v + 3},${v + 8})`;
          g.fillRect(x + 2, y + 2, 136, 62);
          g.fillStyle = 'rgba(255,255,255,0.025)';
          g.fillRect(x + 2, y + 2, 136, 6);
        }
      }

      // 中央石拱门洞与幽深暗廊
      const acx = W / 2, aw = 560, ayTop = 175, ayBot = 780;
      g.save();
      g.beginPath();
      g.moveTo(acx - aw / 2, ayBot);
      g.lineTo(acx - aw / 2, ayTop + aw * 0.42);
      g.arc(acx, ayTop + aw * 0.42, aw / 2, Math.PI, 0, false);
      g.lineTo(acx + aw / 2, ayBot);
      g.closePath();
      const hole = g.createLinearGradient(acx, ayTop, acx, ayBot);
      hole.addColorStop(0, '#05070c'); hole.addColorStop(0.68, '#0c131d'); hole.addColorStop(1, '#131d28');
      g.fillStyle = hole; g.fill();
      g.clip();
      // 远景冷雾
      const fog = g.createRadialGradient(acx, 650, 10, acx, 650, 290);
      fog.addColorStop(0, 'rgba(92,138,176,0.22)'); fog.addColorStop(1, 'rgba(10,16,24,0)');
      g.fillStyle = fog; g.fillRect(acx - aw / 2, ayTop, aw, ayBot - ayTop);
      // 铁栅栏
      g.fillStyle = '#181c22';
      for (let x = acx - 240; x <= acx + 240; x += 60) g.fillRect(x - 6, ayTop, 12, ayBot - ayTop);
      for (const y of [380, 560, 700]) g.fillRect(acx - aw / 2, y, aw, 14);
      g.restore();

      // 拱券石框
      g.strokeStyle = '#333946'; g.lineWidth = 28;
      g.beginPath();
      g.moveTo(acx - aw / 2, ayBot);
      g.lineTo(acx - aw / 2, ayTop + aw * 0.42);
      g.arc(acx, ayTop + aw * 0.42, aw / 2, Math.PI, 0, false);
      g.lineTo(acx + aw / 2, ayBot);
      g.stroke();

      // 潮湿石板地面
      const fl = g.createLinearGradient(0, ayBot, 0, H);
      fl.addColorStop(0, '#1e222b'); fl.addColorStop(1, '#0c0e12');
      g.fillStyle = fl; g.fillRect(0, ayBot, W, H - ayBot);
      g.strokeStyle = 'rgba(0,0,0,0.45)'; g.lineWidth = 3;
      for (let i = 0; i < 6; i++) {
        const y = ayBot + i * 54;
        g.beginPath(); g.moveTo(0, y); g.lineTo(W, y); g.stroke();
      }
      for (let i = 0; i < 11; i++) {
        g.beginPath(); g.moveTo(acx + (i - 5) * 140, ayBot); g.lineTo(acx + (i - 5) * 260, H); g.stroke();
      }

      // 两侧垂链
      g.strokeStyle = '#1b1f27'; g.lineWidth = 6;
      for (const cx of [250, 1670]) {
        for (let y = 0; y < 380; y += 26) {
          g.beginPath(); g.ellipse(cx, y + 12, 8, 13, 0, 0, Math.PI * 2); g.stroke();
        }
      }

      // 摇曳火把
      const flick = 0.9 + 0.1 * Math.sin(t * 0.24);
      for (const tx of [480, 1440]) {
        const ty = 435;
        const glow = g.createRadialGradient(tx, ty - 28, 6, tx, ty, 360 * flick);
        glow.addColorStop(0, 'rgba(255,214,120,0.58)');
        glow.addColorStop(0.28, 'rgba(255,124,38,0.22)');
        glow.addColorStop(1, 'rgba(255,90,20,0)');
        g.fillStyle = glow; g.fillRect(tx - 400, ty - 380, 800, 760);
        // 铁架与木柄
        g.fillStyle = '#14171d'; g.fillRect(tx - 10, ty + 20, 20, 64); g.fillRect(tx - 24, ty + 16, 48, 12);
        // 火焰层
        g.fillStyle = '#ff6b1a';
        g.beginPath(); g.moveTo(tx - 18, ty + 16); g.quadraticCurveTo(tx - 24, ty - 30 * flick, tx, ty - 68 * flick);
        g.quadraticCurveTo(tx + 24, ty - 30 * flick, tx + 18, ty + 16); g.closePath(); g.fill();
        g.fillStyle = '#ffe58f';
        g.beginPath(); g.moveTo(tx - 9, ty + 14); g.quadraticCurveTo(tx - 10, ty - 16 * flick, tx, ty - 42 * flick);
        g.quadraticCurveTo(tx + 10, ty - 16 * flick, tx + 9, ty + 14); g.closePath(); g.fill();
        // 湿石地面暖倒影
        const refl = g.createRadialGradient(tx, 900, 10, tx, 900, 220);
        refl.addColorStop(0, 'rgba(255,160,72,0.16)'); refl.addColorStop(1, 'rgba(255,120,40,0)');
        g.fillStyle = refl; g.fillRect(tx - 220, 790, 440, 240);
      }
    }

    function paintRooftop(g, t = 0) {
      // 落日珊瑚天际 + 远景高楼群 + 水塔 + 金属铁丝防护网 + 水泥护栏
      const sky = g.createLinearGradient(0, 0, 0, 720);
      sky.addColorStop(0, '#20264a'); sky.addColorStop(0.32, '#5c345a');
      sky.addColorStop(0.68, '#d46354'); sky.addColorStop(1, '#f7bc74');
      g.fillStyle = sky; g.fillRect(0, 0, W, 720);

      // 暮云条带
      for (let i = 0; i < 6; i++) {
        const cx = ((i * 380 + t * 0.18) % (W + 500)) - 250;
        const cy = 120 + i * 56;
        g.fillStyle = i % 2 ? 'rgba(255,196,138,0.22)' : 'rgba(210,104,104,0.18)';
        g.beginPath(); g.ellipse(cx, cy, 260 + seeded(i, 5) * 140, 22 + seeded(i, 6) * 18, 0, 0, Math.PI * 2); g.fill();
      }

      // 夕阳圆盘与光晕
      const sx = 1210, sy = 455;
      const sunHalo = g.createRadialGradient(sx, sy, 28, sx, sy, 360);
      sunHalo.addColorStop(0, 'rgba(255,244,196,0.92)');
      sunHalo.addColorStop(0.28, 'rgba(255,168,94,0.38)');
      sunHalo.addColorStop(1, 'rgba(255,100,72,0)');
      g.fillStyle = sunHalo; g.fillRect(sx - 360, sy - 360, 720, 720);
      g.fillStyle = '#fff0c2'; g.beginPath(); g.arc(sx, sy, 84, 0, Math.PI * 2); g.fill();

      // 远景城市天际线剪影
      g.fillStyle = '#2a223a';
      for (let i = 0; i < 24; i++) {
        const bw = 64 + seeded(i, 11) * 90;
        const bh = 120 + seeded(i, 12) * 230;
        const bx = i * 86 - 20;
        g.fillRect(bx, 685 - bh, bw, bh + 40);
      }
      // 左侧远方水塔剪影
      g.fillStyle = '#1b1628';
      g.fillRect(210, 320, 120, 110);
      g.beginPath(); g.moveTo(198, 320); g.lineTo(270, 268); g.lineTo(342, 320); g.closePath(); g.fill();
      g.fillRect(228, 430, 12, 190); g.fillRect(300, 430, 12, 190);
      // 零星亮窗
      g.fillStyle = 'rgba(255,222,148,0.55)';
      for (let i = 0; i < 38; i++) {
        const wx = 40 + seeded(i, 15) * (W - 80);
        const wy = 490 + seeded(i, 16) * 165;
        g.fillRect(wx, wy, 7, 11);
      }

      // 金属菱形防护网（中景）
      g.save();
      g.strokeStyle = 'rgba(30,24,38,0.52)'; g.lineWidth = 2;
      g.beginPath();
      for (let x = -480; x < W + 480; x += 38) {
        g.moveTo(x, 220); g.lineTo(x + 480, 720);
        g.moveTo(x + 480, 220); g.lineTo(x, 720);
      }
      g.stroke();
      g.restore();
      // 立柱与横梁
      g.fillStyle = '#201a28';
      g.fillRect(0, 214, W, 12);
      for (let x = 140; x < W; x += 410) g.fillRect(x - 10, 214, 20, 520);

      // 水泥护栏与天台地面
      const wall = g.createLinearGradient(0, 680, 0, 815);
      wall.addColorStop(0, '#5a4450'); wall.addColorStop(1, '#2a222c');
      g.fillStyle = wall; g.fillRect(0, 685, W, 130);
      g.fillStyle = 'rgba(255,198,132,0.45)'; g.fillRect(0, 685, W, 8);
      const deck = g.createLinearGradient(0, 815, 0, H);
      deck.addColorStop(0, '#362d38'); deck.addColorStop(1, '#18141c');
      g.fillStyle = deck; g.fillRect(0, 815, W, H - 815);
      g.strokeStyle = 'rgba(0,0,0,0.28)'; g.lineWidth = 3;
      for (let x = 0; x < W; x += 240) {
        g.beginPath(); g.moveTo(x, 815); g.lineTo((x - W / 2) * 1.45 + W / 2, H); g.stroke();
      }
    }

    function paintCemetery(g, t = 0) {
      // 深夜幽青天空 + 满月光晕 + 枯树剪影 + 铸铁门与斜立墓碑 + 贴地寒雾
      const sky = g.createLinearGradient(0, 0, 0, 740);
      sky.addColorStop(0, '#071018'); sky.addColorStop(0.55, '#122432'); sky.addColorStop(1, '#213a44');
      g.fillStyle = sky; g.fillRect(0, 0, W, 740);

      // 满月
      const mx = 1410, my = 240;
      const mhalo = g.createRadialGradient(mx, my, 40, mx, my, 360);
      mhalo.addColorStop(0, 'rgba(220,242,255,0.68)');
      mhalo.addColorStop(0.32, 'rgba(128,176,204,0.24)');
      mhalo.addColorStop(1, 'rgba(20,40,56,0)');
      g.fillStyle = mhalo; g.fillRect(mx - 360, my - 360, 720, 720);
      g.fillStyle = '#e8f4ff'; g.beginPath(); g.arc(mx, my, 82, 0, Math.PI * 2); g.fill();
      g.fillStyle = 'rgba(160,185,204,0.28)';
      g.beginPath(); g.arc(mx - 22, my - 12, 18, 0, Math.PI * 2); g.fill();
      g.beginPath(); g.arc(mx + 26, my + 20, 22, 0, Math.PI * 2); g.fill();

      // 远丘
      g.fillStyle = '#0e1b24';
      g.beginPath(); g.moveTo(0, 760); g.lineTo(0, 620);
      g.quadraticCurveTo(420, 560, 860, 640); g.quadraticCurveTo(1320, 550, W, 620);
      g.lineTo(W, 760); g.closePath(); g.fill();

      // 左侧枯树剪影（多级分叉扭曲枝干）
      g.strokeStyle = '#070d11'; g.lineCap = 'round';
      g.lineWidth = 44; g.beginPath(); g.moveTo(275, 860); g.quadraticCurveTo(235, 620, 286, 420); g.quadraticCurveTo(304, 340, 270, 275); g.stroke();
      const branches = [
        [268, 560, 128, 390, 20], [280, 490, 435, 330, 17], [282, 415, 190, 230, 13],
        [278, 340, 380, 205, 10], [185, 445, 76, 300, 9], [160, 410, 145, 290, 7],
        [365, 395, 515, 280, 9], [390, 365, 455, 235, 6], [235, 315, 150, 195, 6],
        [330, 268, 410, 165, 5], [272, 280, 240, 155, 6],
      ];
      for (const [x0, y0, x1, y1, lw] of branches) {
        g.lineWidth = lw; g.beginPath(); g.moveTo(x0, y0); g.quadraticCurveTo((x0 + x1) / 2, y0 - 34, x1, y1); g.stroke();
      }

      // 地面草坡
      const ground = g.createLinearGradient(0, 700, 0, H);
      ground.addColorStop(0, '#132128'); ground.addColorStop(1, '#060b0e');
      g.fillStyle = ground; g.fillRect(0, 700, W, H - 700);

      // 错落斜立石碑（暗岩底 + 月光顶缘高光）
      const stones = [
        [520, 770, 86, 146, -0.07], [700, 745, 70, 118, 0.05], [880, 785, 98, 168, -0.03],
        [1130, 750, 78, 136, 0.08], [1320, 792, 94, 158, -0.06], [1560, 758, 86, 148, 0.04],
      ];
      for (const [sx, sy, sw, sh, rot] of stones) {
        g.save(); g.translate(sx, sy); g.rotate(rot);
        const sg = g.createLinearGradient(0, -sh, 0, 20);
        sg.addColorStop(0, '#364a56'); sg.addColorStop(0.45, '#1e2b33'); sg.addColorStop(1, '#0f171c');
        g.fillStyle = sg;
        g.beginPath(); g.moveTo(-sw / 2, 20); g.lineTo(-sw / 2, -sh * 0.65);
        g.arc(0, -sh * 0.65, sw / 2, Math.PI, 0, false);
        g.lineTo(sw / 2, 20); g.closePath(); g.fill();
        g.strokeStyle = 'rgba(204,232,248,0.28)'; g.lineWidth = 2.5; g.stroke();
        // 墓碑刻十字/纹饰
        g.strokeStyle = '#0e161b'; g.lineWidth = 4;
        g.beginPath(); g.moveTo(0, -sh * 0.72); g.lineTo(0, -sh * 0.34);
        g.moveTo(-14, -sh * 0.56); g.lineTo(14, -sh * 0.56); g.stroke();
        g.restore();
      }

      // 前景铸铁矮栅
      g.fillStyle = '#090e12';
      for (let x = 0; x < W; x += 64) {
        g.fillRect(x, 830, 8, 250);
        g.beginPath(); g.moveTo(x - 5, 830); g.lineTo(x + 4, 804); g.lineTo(x + 13, 830); g.closePath(); g.fill();
      }
      g.fillRect(0, 870, W, 10); g.fillRect(0, 990, W, 10);

      // 流动寒雾
      for (let i = 0; i < 6; i++) {
        const fx = ((i * 380 + t * 0.4) % (W + 520)) - 260;
        const fg = g.createRadialGradient(fx, 815 + (i % 2) * 38, 24, fx, 815 + (i % 2) * 38, 360);
        fg.addColorStop(0, 'rgba(168,208,224,0.18)'); fg.addColorStop(1, 'rgba(168,208,224,0)');
        g.fillStyle = fg; g.fillRect(fx - 360, 620, 720, 380);
      }
    }

    function paintMuseum(g, t = 0) {
      // 古典对称大理石展厅 + 聚光展柜 + 黄金古物剪影 + 绯红绒绳护栏
      const wall = g.createLinearGradient(0, 0, 0, 760);
      wall.addColorStop(0, '#10131e'); wall.addColorStop(0.55, '#1d2232'); wall.addColorStop(1, '#141724');
      g.fillStyle = wall; g.fillRect(0, 0, W, 760);

      // 高大月窗（两侧）
      for (const wx of [340, 1580]) {
        g.save();
        g.beginPath(); g.moveTo(wx - 90, 560); g.lineTo(wx - 90, 210); g.arc(wx, 210, 90, Math.PI, 0, false); g.lineTo(wx + 90, 560); g.closePath();
        const wg = g.createLinearGradient(wx, 120, wx, 560);
        wg.addColorStop(0, '#3a5882'); wg.addColorStop(1, '#1a2740');
        g.fillStyle = wg; g.fill();
        g.strokeStyle = '#0e111a'; g.lineWidth = 10; g.stroke();
        g.lineWidth = 5;
        g.beginPath(); g.moveTo(wx, 120); g.lineTo(wx, 560);
        g.moveTo(wx - 90, 290); g.lineTo(wx + 90, 290);
        g.moveTo(wx - 90, 425); g.lineTo(wx + 90, 425); g.stroke();
        g.restore();
      }

      // 大理石柱列
      for (const px of [160, 520, 1400, 1760]) {
        const pg = g.createLinearGradient(px - 36, 0, px + 36, 0);
        pg.addColorStop(0, '#1a1e2c'); pg.addColorStop(0.38, '#383e52'); pg.addColorStop(1, '#141722');
        g.fillStyle = pg; g.fillRect(px - 36, 0, 72, 760);
        g.fillStyle = '#484e64'; g.fillRect(px - 48, 728, 96, 32); g.fillRect(px - 48, 0, 96, 28);
      }

      // 棋盘格大理石反光地面
      const fy = 760;
      const fl = g.createLinearGradient(0, fy, 0, H);
      fl.addColorStop(0, '#222634'); fl.addColorStop(1, '#0e1018');
      g.fillStyle = fl; g.fillRect(0, fy, W, H - fy);
      for (let row = 0; row < 5; row++) {
        const y0 = fy + row * 68;
        for (let col = 0; col < 10; col++) {
          if ((row + col) % 2 !== 0) continue;
          const x0 = W / 2 + (col - 5) * (150 + row * 22);
          const x1 = W / 2 + (col - 4) * (150 + row * 22);
          g.fillStyle = 'rgba(218,226,244,0.06)';
          g.beginPath(); g.moveTo(x0, y0); g.lineTo(x1, y0);
          g.lineTo(x1 + (col - 4) * 22, y0 + 68); g.lineTo(x0 + (col - 5) * 22, y0 + 68); g.closePath(); g.fill();
        }
      }

      // 中央顶置聚光锥
      const pulse = 0.94 + 0.06 * Math.sin(t * 0.05);
      const cone = g.createLinearGradient(W / 2, 0, W / 2, 840);
      cone.addColorStop(0, `rgba(255,238,186,${(0.32 * pulse).toFixed(3)})`);
      cone.addColorStop(0.65, `rgba(255,216,142,${(0.11 * pulse).toFixed(3)})`);
      cone.addColorStop(1, 'rgba(255,200,120,0)');
      g.fillStyle = cone;
      g.beginPath(); g.moveTo(W / 2 - 42, 0); g.lineTo(W / 2 + 42, 0);
      g.lineTo(W / 2 + 280, 840); g.lineTo(W / 2 - 280, 840); g.closePath(); g.fill();

      // 中央展柜与古物剪影
      g.fillStyle = '#2d2938'; g.fillRect(W / 2 - 110, 610, 220, 210);
      g.fillStyle = '#403b4e'; g.fillRect(W / 2 - 122, 598, 244, 18);
      // 玻璃罩
      g.fillStyle = 'rgba(182,218,242,0.12)'; g.fillRect(W / 2 - 96, 360, 192, 238);
      g.strokeStyle = 'rgba(218,238,255,0.38)'; g.lineWidth = 3; g.strokeRect(W / 2 - 96, 360, 192, 238);
      // 金色古物圣杯/面具剪影
      const relic = g.createLinearGradient(W / 2, 420, W / 2, 565);
      relic.addColorStop(0, '#ffe89c'); relic.addColorStop(1, '#c88c2c');
      g.fillStyle = relic;
      g.beginPath(); g.arc(W / 2, 470, 36, 0, Math.PI * 2); g.fill();
      g.fillRect(W / 2 - 10, 502, 20, 48); g.fillRect(W / 2 - 38, 548, 76, 14);

      // 绯红绒绳护栏
      const posts = [680, 960, 1240];
      g.strokeStyle = '#7e1a2a'; g.lineWidth = 10;
      g.beginPath();
      g.moveTo(posts[0], 770); g.quadraticCurveTo(820, 835, posts[1], 770);
      g.quadraticCurveTo(1100, 835, posts[2], 770);
      g.stroke();
      for (const px of posts) {
        g.fillStyle = '#c8a254'; g.fillRect(px - 6, 745, 12, 130);
        g.beginPath(); g.arc(px, 742, 11, 0, Math.PI * 2); g.fill();
        g.fillRect(px - 26, 870, 52, 10);
      }
    }

    return { paintDungeon, paintRooftop, paintCemetery, paintMuseum };
  }

  MW.Features.Stage.createAtlasBackgrounds = createAtlasBackgrounds;
})();
