#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""第 122 轮端到端回归：
- 28 款 Rust/WASM 3D LUT 色表 + .cube 解析往返 + basicTable；
- 29 个 WebGL2 GPU 着色器滤镜（含 12 个新增滤镜 + 6 个 GPU 加速 AE 特效）真实像素变化与软件回退；
- transform.flipX 仅水平镜像（修复前会误做 180° 旋转）、transform.flipY 仅垂直镜像（修复前无效果）；
- 6 种新增粒子、6 种新增转场、4 种新增氛围、2 种新增瞬时特效真实渲染无报错；
- 演出台「组合 · 电影胶片感」等一键滤镜组合单次撤销；
- Ctrl+Shift+P 提示与目录一致性。
"""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
from urllib.request import urlopen

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from release_paths import default_server, default_frontend  # noqa: E402


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_health(base, timeout=20):
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            with urlopen(base + "/api/health", timeout=2) as r:
                if json.load(r).get("ok"):
                    return
        except OSError:
            time.sleep(0.15)
    raise RuntimeError(f"server failed to start at {base}")


def main():
    server = Path(os.environ.get("MW_TEST_SERVER") or default_server())
    frontend = Path(os.environ.get("MW_TEST_FRONTEND") or default_frontend())
    if not server.is_file():
        raise FileNotFoundError(f"missing server: {server}")

    with tempfile.TemporaryDirectory(prefix="mw-shaders-") as tmp:
        port = free_port()
        base = f"http://127.0.0.1:{port}"
        proc = subprocess.Popen(
            [str(server), "--port", str(port), "--frontend", str(frontend), "--projects", tmp],
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        try:
            wait_health(base)
            errors = []
            with sync_playwright() as p:
                browser = p.chromium.launch(
                    channel="msedge",
                    headless=True,
                    args=["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
                )
                page = browser.new_page(viewport={"width": 1440, "height": 900})
                page.on("pageerror", lambda e: errors.append(f"pageerror: {e}"))
                page.on("console", lambda m: errors.append(f"console.{m.type}: {m.text}") if m.type == "error" else None)
                page.goto(base + "/?mode=pro", wait_until="domcontentloaded", timeout=30000)
                page.wait_for_function("() => window.MW?.Rules?.ready && window.MW?.LensPixels && window.MW?.Optics && window.MW?.SceneEngine", timeout=25000)

                # 1) Rust/WASM 3D LUT 28 款与 .cube 往返
                lut_res = page.evaluate("""() => {
                    const FC = MW.FilmColor, R = MW.Rules;
                    const rustLooks = R.call('film.looks');
                    const match = JSON.stringify(FC.looks) === JSON.stringify(rustLooks);
                    const lut0 = FC.table({ look: '原始色彩' });
                    const lutC = FC.table({ look: '克苏鲁幽绿' });
                    const lutB = FC.table({ exposure: 0.3, brightness: 0.02, contrast: 0.1, saturation: 1.2, warmth: 0.1, tone: '原色', mix: 1 });
                    const cube = FC.parseCube('LUT_3D_SIZE 2\\n0 0 0\\n1 0 0\\n0 1 0\\n1 1 0\\n0 0 1\\n1 0 1\\n0 1 1\\n1 1 1');
                    const unpacked = FC.unpack(cube);
                    const exported = FC.exportCube({ look: '克苏鲁幽绿' }, '克苏鲁幽绿');
                    const rePacked = FC.parseCube(exported.text);
                    const origLook = FC.table({ look: '克苏鲁幽绿' });
                    const reLook = FC.unpack(rePacked);
                    const exportExact = reLook && origLook && reLook.n === origLook.n && reLook.bytes.length === origLook.bytes.length && reLook.bytes.every((v, i) => v === origLook.bytes[i]);
                    return {
                        count: rustLooks.length,
                        match,
                        n0: lut0?.n, len0: lut0?.bytes?.length,
                        nC: lutC?.n, lenC: lutC?.bytes?.length,
                        nB: lutB?.n, lenB: lutB?.bytes?.length,
                        cubeHead: cube.slice(0, 6),
                        unpackedLen: unpacked?.bytes?.length,
                        exportFile: exported?.filename,
                        exportExact,
                    };
                }""")
                assert lut_res["count"] == 28 and lut_res["match"], lut_res
                assert lut_res["n0"] == 17 and lut_res["len0"] == 17**3 * 3, lut_res
                assert lut_res["nC"] == 17 and lut_res["lenC"] == 17**3 * 3, lut_res
                assert lut_res["nB"] == 33 and lut_res["lenB"] == 33**3 * 3, lut_res
                assert lut_res["cubeHead"].startswith("2:") and lut_res["unpackedLen"] == 24, lut_res
                assert lut_res["exportFile"] == "克苏鲁幽绿.cube" and lut_res["exportExact"], lut_res
                print("PASS Rust/WASM 28 款 3D LUT + .cube 导入/导出往返校验", flush=True)

                # 2) 全部 29 个 WebGL2 着色器模式 + 软件回退像素校验
                shader_res = page.evaluate("""() => {
                    const W = 256, H = 144;
                    const src = document.createElement('canvas'); src.width = W; src.height = H;
                    const sg = src.getContext('2d');
                    const grad = sg.createLinearGradient(0, 0, W, H);
                    grad.addColorStop(0, '#102040'); grad.addColorStop(0.5, '#e89030'); grad.addColorStop(1, '#fff8ea');
                    sg.fillStyle = grad; sg.fillRect(0, 0, W, H);
                    sg.fillStyle = '#ff2848'; sg.fillRect(36, 26, 68, 52);
                    sg.fillStyle = '#24e8ff'; sg.fillRect(148, 60, 74, 58);
                    sg.fillStyle = '#ffffff'; sg.beginPath(); sg.arc(128, 72, 22, 0, Math.PI * 2); sg.fill();
                    const base = sg.getImageData(0, 0, W, H).data;

                    const dst = document.createElement('canvas'); dst.width = W; dst.height = H;
                    const dg = dst.getContext('2d');
                    const modes = MW.LensPixels.modes;
                    const S = MW.Features.Stage.LensShaders;
                    const out = [];
                    const diffScore = (a, b) => {
                        let s = 0;
                        for (let i = 0; i < a.length; i += 16) {
                            s += Math.abs(a[i] - b[i]) + Math.abs(a[i+1] - b[i+1]) + Math.abs(a[i+2] - b[i+2]);
                        }
                        return s;
                    };
                    const paramsFor = (kind) => ({
                        amount: 0.85, cx: 0.5, cy: 0.5, angle: kind === 'swirl' ? 200 : 18,
                        scale: kind === 'mosaic' ? 20 : kind === 'retropal' ? 6 : kind === 'ledmatrix' ? 10 : (kind === 'inkwash' || kind === 'caustics' || kind === 'frosted' || kind === 'sketchbook' || kind === 'emboss' || kind === 'watercolor' || kind === 'blueprint' || kind === 'neonedge' || kind === 'anamorphic' || kind === 'frostedge' || kind === 'comicink') ? 1.8 : 16,
                        freq: 32, levels: 5, black: 0.12, white: 0.82, gamma: 1.25, radius: kind === 'kuwahara' ? 3 : kind === 'swirl' ? 0.65 : kind === 'tiltshift' ? 22 : kind === 'vignette' ? 0.45 : 28,
                        feather: 0.45, roundness: 1, block: 20, distance: 26, mode: kind === 'chroma' ? '横向' : '荧光绿',
                        split: 26, threshold: 0.45, segments: 6, edge: kind === 'neonedge' ? 1.8 : 0.85, balance: 0, contrast: 1.35, focus: 0.22,
                        sat: 0.4, grain: 0.65, vignette: 0.8, palette: kind === 'retropal' ? 'GameBoy 翠绿' : '铁红红外', color: kind === 'blueprint' ? '#0f386b' : '#ff4a1e', color2: kind === 'blueprint' ? '#eef6ff' : '#f4ead2',
                        look: '青橙电影', exposure: 0.35, brightness: 0.05, saturation: 1.3, warmth: 0.2, tone: '原色', mix: 1,
                        spread: kind === 'frosted' ? 18 : 0.75, wobble: 5, noise: 0.9, density: kind === 'rainglass' ? 1.1 : 0.9,
                        blur: 0.55, scratches: 0.85, flicker: 0.7, decay: kind === 'godrays' ? 0.92 : 1.6, speed: 1.0, boost: 1.3,
                        colorMix: 0.25, soft: 0.14, depth: 0.9, bgDim: 0.25, intensity: 1.3, reach: 0.78, glow: 0.85, jitter: 1.2, rings: 4.5,
                    });
                    for (let idx = 0; idx < modes.length; idx++) {
                        const kind = modes[idx];
                        const p = paramsFor(kind);
                        dg.setTransform(1, 0, 0, 1, 0, 0);
                        dg.clearRect(0, 0, W, H); dg.drawImage(src, 0, 0);
                        dg.save(); dg.scale(W / 1920, H / 1080);
                        const ok = MW.LensPixels.draw(dg, src, kind, p, 0.65);
                        dg.restore();
                        const gpuDiff = diffScore(base, dg.getImageData(0, 0, W, H).data);
                        const backend = MW.LensPixels.backend();

                        dg.setTransform(1, 0, 0, 1, 0, 0);
                        dg.clearRect(0, 0, W, H); dg.drawImage(src, 0, 0);
                        const map = idx <= 1 ? MW.FilmColor.table(p) : null;
                        S.software(dg, idx, kind, p, 0.65, map);
                        const swDiff = diffScore(base, dg.getImageData(0, 0, W, H).data);
                        out.push({ kind, ok, backend, gpuDiff, swDiff });
                    }
                    return { count: modes.length, accelerated: MW.LensPixels.accelerated(W, H), out };
                }""")
                assert shader_res["count"] == 60, shader_res
                for row in shader_res["out"]:
                    assert row["ok"], row
                    assert row["gpuDiff"] > 0, f"GPU shader produced no change: {row}"
                    assert row["swDiff"] > 0, f"Software fallback produced no change: {row}"
                print(f"PASS {shader_res['count']} 个着色器模式全部通过（accelerated={shader_res['accelerated']}）", flush=True)

                # 3) transform.flipX / transform.flipY 方向性像素校验（锁定本次修复）
                flip_res = page.evaluate("""() => {
                    const E = MW.SceneEngine, A = MW.Stage.compositeTools;
                    const mk = o => Object.assign({ id: 0, parent: 0, type: '', name: '', src: '', fx: '', target: 0, off: false, hidden: false, lock: false, flip: false, flipY: false, flipKeys: [], blend: '正常', a: 0, b: 10, p: {}, keys: [E.numKey(0, 960, 540, 100, 0, 100)], extra: {} }, o);
                    const base = { schemaVersion: 2, name: 'flip', n: 10, fps: 30, layers: [mk({ id: 1, type: '场景', src: 'bg:street', a: 0, b: 10 })] };
                    const g = document.createElement('canvas').getContext('2d'); g.canvas.width = 1920; g.canvas.height = 1080;
                    const prev = A.paintBg;
                    try {
                        A.paintBg = z => {
                            z.fillStyle = '#ff0000'; z.fillRect(0, 0, 960, 540);
                            z.fillStyle = '#00ff00'; z.fillRect(960, 0, 960, 540);
                            z.fillStyle = '#0000ff'; z.fillRect(0, 540, 960, 540);
                            z.fillStyle = '#ffff00'; z.fillRect(960, 540, 960, 540);
                        };
                        const samp = doc => {
                            E.render(g, doc, 0, false, 't');
                            const px = (x, y) => Array.from(g.getImageData(x, y, 1, 1).data).slice(0, 3);
                            return { tl: px(100, 100), tr: px(1820, 100), bl: px(100, 980), br: px(1820, 980) };
                        };
                        return {
                            base: samp(base),
                            fx: samp({ ...base, layers: [base.layers[0], mk({ id: 2, type: '效果', fx: 'transform.flipX', target: 0, a: 0, b: 10 })] }),
                            fy: samp({ ...base, layers: [base.layers[0], mk({ id: 2, type: '效果', fx: 'transform.flipY', target: 0, a: 0, b: 10 })] }),
                        };
                    } finally { A.paintBg = prev; }
                }""")
                assert flip_res["fx"]["tl"] == [0, 255, 0] and flip_res["fx"]["tr"] == [255, 0, 0] and flip_res["fx"]["bl"] == [255, 255, 0] and flip_res["fx"]["br"] == [0, 0, 255], flip_res
                assert flip_res["fy"]["tl"] == [0, 0, 255] and flip_res["fy"]["tr"] == [255, 255, 0] and flip_res["fy"]["bl"] == [255, 0, 0] and flip_res["fy"]["br"] == [0, 255, 0], flip_res
                print("PASS transform.flipX / transform.flipY 四象限精确镜像校验", flush=True)

                # 4) 新增 6 种粒子 + 6 种转场 + 4 种氛围 + 2 种瞬时特效真实渲染
                fx_res = page.evaluate("""() => {
                    const A = MW.Stage.compositeTools;
                    A.aux();
                    const mk = (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; return c; };
                    const cA = mk(1920, 1080), gA = cA.getContext('2d'); gA.fillStyle = '#182438'; gA.fillRect(0, 0, 1920, 1080);
                    const cB = mk(1920, 1080), gB = cB.getContext('2d'); gB.fillStyle = '#f2b866'; gB.fillRect(0, 0, 1920, 1080);
                    const out = mk(1920, 1080), og = out.getContext('2d');
                    const nonzero = () => {
                        const d = og.getImageData(0, 0, 1920, 1080).data;
                        let n = 0; for (let i = 3; i < d.length; i += 400) if (d[i] > 0) n++; return n;
                    };
                    const particles = ['feather', 'blood', 'snow_crystal', 'matrix', 'dandelion', 'note', 'ember', 'magic', 'bat', 'butterfly', 'spores', 'confetti', 'lantern', 'rune', 'thunder_spark', 'meteor', 'ash', 'bubble', 'talisman', 'gold_coin', 'glass_shard', 'ink_petal', 'maple', 'snow_storm'];
                    const pHits = {};
                    const id = new DOMMatrix();
                    for (const kind of particles) {
                        og.clearRect(0, 0, 1920, 1080);
                        A.drawParticles(og, [{ c: { kind: 'particle', line: 1, params: { preset: kind, amount: 80, layer: 'front', size: 1.5, speed: 1, wind: 0.4 } }, p: 0.5, lt: 18 }], 18, 'front', {}, id, id);
                        pHits[kind] = nonzero();
                    }
                    const trans = ['diamond', 'star', 'inkwipe', 'tear', 'prism', 'burn', 'curtain_lr', 'hexgrid', 'slashwipe', 'swirlwipe', 'pageflip', 'spotlight', 'shatterwipe', 'glitchbars'];
                    const tHits = {};
                    for (const eff of trans) {
                        og.clearRect(0, 0, 1920, 1080);
                        A.compositeTransition(og, cA, cB, { effect: eff, dir: 'right', color: '#ff5a1f' }, 0.5, 12);
                        const px = og.getImageData(0, 0, 1920, 1080).data;
                        let mix = 0; let onlyA = 0; let onlyB = 0;
                        for (let i = 0; i < px.length; i += 800) {
                            const isA = px[i] === 24 && px[i+1] === 36 && px[i+2] === 56;
                            const isB = px[i] === 242 && px[i+1] === 184 && px[i+2] === 102;
                            if (isA) onlyA++;
                            if (isB) onlyB++;
                            if (!isA) mix++;
                        }
                        tHits[eff] = { mix, onlyA, onlyB };
                    }
                    const fHits = {};
                    for (const kind of ['scanflash', 'shatter', 'irisflash', 'inkburst', 'critical_cross', 'heartbeat_red', 'rune_circle', 'static_burst']) {
                        og.clearRect(0, 0, 1920, 1080);
                        A.drawFxShot(og, { id: 'fx.' + kind, kind: 'fx', params: { preset: kind, strength: 1, shards: 14, dir: 'down' } }, 0.4, 8, 8, { sprites: [] });
                        fHits[kind] = nonzero();
                    }
                    const moods = ['sanloss', 'crimson', 'celestial', 'abyss', 'sunset', 'moonlit', 'toxic', 'nostalgia', 'cyberpunk', 'winter', 'golden', 'horror_bw'];
                    const mHits = {};
                    const E = MW.SceneEngine;
                    for (const m of moods) {
                        const doc = { schemaVersion: 2, name: 'm', n: 10, fps: 30, layers: [
                            { id: 1, parent: 0, type: '场景', name: 'bg', src: 'bg:street', fx: '', target: 0, hidden: false, lock: false, flip: false, flipY: false, blend: '正常', a: 0, b: 10, p: {}, keys: [E.numKey(0, 960, 540, 100, 0, 100)], extra: {} },
                            { id: 2, parent: 0, type: '效果', name: m, fx: 'fx.' + m, target: 0, hidden: false, lock: false, flip: false, flipY: false, blend: '正常', a: 0, b: 10, p: { amount: '0.9' }, keys: [E.numKey(0, 960, 540, 100, 0, 100)], extra: {} },
                        ] };
                        og.clearRect(0, 0, 1920, 1080); E.render(og, doc, 3, false, 't');
                        mHits[m] = nonzero();
                    }
                    return { pHits, tHits, fHits, mHits };
                }""")
                for k, v in fx_res["pHits"].items():
                    assert v > 0, f"particle {k} rendered empty: {fx_res['pHits']}"
                for k, v in fx_res["tHits"].items():
                    assert v["mix"] > 0 and v["onlyB"] > 0 and (k in ("swirlwipe", "spotlight") or v["onlyA"] > 0), f"transition {k} did not blend A and B at p=0.5: {fx_res['tHits']}"
                for k, v in fx_res["fHits"].items():
                    assert v > 0, f"flash {k} rendered empty: {fx_res['fHits']}"
                for k, v in fx_res["mHits"].items():
                    assert v > 0, f"mood {k} rendered empty: {fx_res['mHits']}"
                print("PASS 新增 22 粒子 + 14 转场 + 8 瞬时特效 + 12 氛围全部真实渲染通过", flush=True)

                # 5) 组合滤镜元数据与 FX Console 首字母检索
                stack_res = page.evaluate("""() => {
                    const stacks = MW.Features?.Stage?.OpticsExtra?.STACKS || [];
                    const fxc = MW.Features?.Composer?.createFxConsole({ esc: s => s });
                    const cat = MW.Cine.extend({ groups: [], effects: [], items: [] });
                    return {
                        stackCount: stacks.length,
                        glitchHit: fxc.match('gzsl', cat).some(e => e.id === 'cine.glitch'),
                        kuwaHit: fxc.match('yhbc', cat).some(e => e.id === 'cine.kuwahara'),
                        nvHit: fxc.match('ysy', cat).some(e => e.id === 'cine.nightvision'),
                        thermalHit: fxc.match('rcx', cat).some(e => e.id === 'cine.thermal'),
                        vhsHit: fxc.match('vhs', cat).some(e => e.id === 'cine.vhs'),
                        godrayHit: fxc.match('tjsg', cat).some(e => e.id === 'cine.godrays'),
                        hatchHit: fxc.match('gbsm', cat).some(e => e.id === 'cine.crosshatch'),
                        duoHit: fxc.match('ssys', cat).some(e => e.id === 'cine.duotone'),
                        anaHit: fxc.match('hqlt', cat).some(e => e.id === 'cine.anaglyph'),
                        ripHit: fxc.match('sbly', cat).some(e => e.id === 'cine.waterripple'),
                        hexHit: fxc.match('lbxmsk', cat).some(e => e.id === 'cine.hexmosaic'),
                        leakHit: fxc.match('dylg', cat).some(e => e.id === 'cine.lightleak'),
                        inkWashHit: fxc.match('smxz', cat).some(e => e.id === 'cine.inkwash'),
                        causticsHit: fxc.match('sxjs', cat).some(e => e.id === 'cine.caustics'),
                        ortonHit: fxc.match('mhrj', cat).some(e => e.id === 'cine.orton'),
                        frostedHit: fxc.match('mblwh', cat).some(e => e.id === 'cine.frosted'),
                        chromaWaveHit: fxc.match('hjbw', cat).some(e => e.id === 'cine.chromawave'),
                        sketchHit: fxc.match('cqhb', cat).some(e => e.id === 'cine.sketchbook'),
                        embossHit: fxc.match('fdyy', cat).some(e => e.id === 'cine.emboss'),
                        solarizeHit: fxc.match('affz', cat).some(e => e.id === 'cine.solarize'),
                        retroPalHit: fxc.match('fgsb', cat).some(e => e.id === 'cine.retropal'),
                        focusPulseHit: fxc.match('hxjj', cat).some(e => e.id === 'cine.focuspulse'),
                        watercolorHit: fxc.match('scsh', cat).some(e => e.id === 'cine.watercolor'),
                        blueprintHit: fxc.match('lttz', cat).some(e => e.id === 'cine.blueprint'),
                        neonEdgeHit: fxc.match('nhmb', cat).some(e => e.id === 'cine.neonedge'),
                        anamorphicHit: fxc.match('kymyb', cat).some(e => e.id === 'cine.anamorphic'),
                        frostEdgeHit: fxc.match('shnj', cat).some(e => e.id === 'cine.frostedge'),
                        infraredHit: fxc.match('hwjp', cat).some(e => e.id === 'cine.infrared'),
                        ledMatrixHit: fxc.match('leddz', cat).some(e => e.id === 'cine.ledmatrix'),
                        filmWeaveHit: fxc.match('pmwd', cat).some(e => e.id === 'cine.filmweave'),
                        prismTunnelHit: fxc.match('ljsd', cat).some(e => e.id === 'cine.prismtunnel'),
                        comicInkHit: fxc.match('rmwd', cat).some(e => e.id === 'cine.comicink'),
                        stHint: document.querySelector('#stHint')?.textContent || '',
                    };
                }""")
                assert stack_res["stackCount"] == 22, stack_res
                assert all(stack_res[k] for k in ("glitchHit", "kuwaHit", "nvHit", "thermalHit", "vhsHit", "godrayHit", "hatchHit", "duoHit", "anaHit", "ripHit", "hexHit", "leakHit", "inkWashHit", "causticsHit", "ortonHit", "frostedHit", "chromaWaveHit", "sketchHit", "embossHit", "solarizeHit", "retroPalHit", "focusPulseHit", "watercolorHit", "blueprintHit", "neonEdgeHit", "anamorphicHit", "frostEdgeHit", "infraredHit", "ledMatrixHit", "filmWeaveHit", "prismTunnelHit", "comicInkHit")), stack_res
                assert "Ctrl+K 命令" not in stack_res["stHint"], stack_res
                print("PASS 22 组一键滤镜组合 + FX Console 拼音别名 + 快捷键提示文案校验", flush=True)

                # 6) 透明图层着色器光晕与防黑边校验（halation / bloomgpu / kuwahara / prism / tiltshift）
                alpha_res = page.evaluate("""() => {
                    const W = 256, H = 144;
                    const src = document.createElement('canvas'); src.width = W; src.height = H;
                    const sg = src.getContext('2d');
                    sg.clearRect(0, 0, W, H);
                    sg.fillStyle = '#fff5e0';
                    sg.fillRect(108, 52, 40, 40);
                    const dst = document.createElement('canvas'); dst.width = W; dst.height = H;
                    const dg = dst.getContext('2d');
                    const run = (kind, p) => {
                        dg.setTransform(1, 0, 0, 1, 0, 0);
                        dg.clearRect(0, 0, W, H);
                        dg.save(); dg.scale(W / 1920, H / 1080);
                        MW.LensPixels.draw(dg, src, kind, p, 0);
                        dg.restore();
                        const px = (x, y) => Array.from(dg.getImageData(x, y, 1, 1).data);
                        return { outer: px(102, 72), edgeIn: px(109, 72), center: px(128, 72) };
                    };
                    return {
                        halation: run('halation', { amount: 0.9, threshold: 0.3, radius: 64, color: '#ff4a1e' }),
                        bloomgpu: run('bloomgpu', { amount: 0.9, threshold: 0.3, radius: 64, color: '#ffeed2' }),
                        kuwahara: run('kuwahara', { amount: 1, radius: 3, scale: 2 }),
                        prism: run('prism', { amount: 1, distance: 18, angle: 0 }),
                        tiltshift: run('tiltshift', { amount: 1, focus: 0.1, radius: 32, angle: 0, sat: 0 }),
                        godrays: run('godrays', { amount: 0.9, threshold: 0.25, density: 1.0, decay: 0.93, color: '#ffe2a8', cx: 0.5, cy: 0.5 }),
                        radialblur: run('radialblur', { amount: 0.9, spread: 0.85, cx: 0.5, cy: 0.5 }),
                        anaglyph: run('anaglyph', { amount: 0.9, distance: 56, angle: 0 }),
                        chromawave: run('chromawave', { amount: 0.9, freq: 18, split: 48, speed: 1.0 }),
                    };
                }""")
                assert alpha_res["halation"]["outer"][3] > 0, f"halation halo clipped on transparent layer: {alpha_res['halation']}"
                assert alpha_res["bloomgpu"]["outer"][3] > 0, f"bloomgpu glow clipped on transparent layer: {alpha_res['bloomgpu']}"
                assert alpha_res["godrays"]["outer"][3] > 0, f"godrays shaft clipped on transparent layer: {alpha_res['godrays']}"
                assert alpha_res["anaglyph"]["outer"][3] > 0, f"anaglyph stereo ghost clipped on transparent layer: {alpha_res['anaglyph']}"
                assert alpha_res["chromawave"]["center"][3] > 200 and min(alpha_res["chromawave"]["center"][:3]) > 180, f"chromawave darkened/clipped transparent sprite: {alpha_res['chromawave']}"
                assert min(alpha_res["kuwahara"]["edgeIn"][:3]) > 200, f"kuwahara black fringe on sprite edge: {alpha_res['kuwahara']}"
                assert alpha_res["kuwahara"]["center"][3] == 255, alpha_res["kuwahara"]
                assert min(alpha_res["prism"]["center"][:3]) > 200, f"prism darkened white sprite: {alpha_res['prism']}"
                assert alpha_res["tiltshift"]["center"][3] == 255 and min(alpha_res["tiltshift"]["center"][:3]) > 200, alpha_res["tiltshift"]
                assert alpha_res["radialblur"]["center"][3] == 255 and min(alpha_res["radialblur"]["center"][:3]) > 200, alpha_res["radialblur"]
                print("PASS 透明图层着色器光晕扩散与防黑边校验通过", flush=True)

                # 7) 28 款程序化跑团背景全部可绘且色彩互不相同（走真实 SceneEngine.render 路径）
                bg_res = page.evaluate("""() => {
                    const keys = ['street', 'hall', 'study', 'window', 'library', 'forest', 'shrine', 'tavern', 'hospital', 'train', 'classroom', 'court', 'cathedral', 'harbor', 'office', 'attic', 'dungeon', 'rooftop', 'cemetery', 'museum', 'observatory', 'bamboo', 'castle', 'bridge', 'subway', 'lab', 'bazaar', 'ocean'];
                    const E = MW.SceneEngine;
                    const full = document.createElement('canvas'); full.width = 1920; full.height = 1080;
                    const fg = full.getContext('2d');
                    const sm = document.createElement('canvas'); sm.width = 160; sm.height = 90;
                    const sg = sm.getContext('2d');
                    const sigs = {};
                    for (const k of keys) {
                        const doc = { schemaVersion: 2, name: 'bg', n: 10, fps: 30, layers: [
                            { id: 1, parent: 0, type: '场景', name: k, src: 'bg:' + k, fx: '', target: 0, hidden: false, lock: false, flip: false, flipY: false, blend: '正常', a: 0, b: 10, p: {}, keys: [E.numKey(0, 960, 540, 100, 0, 100)], extra: {} },
                        ] };
                        fg.setTransform(1, 0, 0, 1, 0, 0);
                        fg.clearRect(0, 0, 1920, 1080);
                        E.render(fg, doc, 3, false, 'bg_' + k);
                        sg.clearRect(0, 0, 160, 90);
                        sg.drawImage(full, 0, 0, 160, 90);
                        const d = sg.getImageData(0, 0, 160, 90).data;
                        let r = 0, gg = 0, b = 0, n = 0;
                        for (let i = 0; i < d.length; i += 40) { r += d[i]; gg += d[i+1]; b += d[i+2]; n++; }
                        sigs[k] = [Math.round(r/n), Math.round(gg/n), Math.round(b/n)];
                    }
                    return sigs;
                }""")
                assert len(bg_res) == 28 and len({tuple(v) for v in bg_res.values()}) == 28, bg_res
                print("PASS 28 款程序化跑团背景渲染互异校验通过", flush=True)

                # 8) 8 款新增剧场幕布模式真实渲染（iris / diamond / shutter / velvet / diag / blinds / barndoor / heart）
                cur_res = page.evaluate("""() => {
                    const A = MW.Stage.compositeTools;
                    const c = document.createElement('canvas'); c.width = 1920; c.height = 1080;
                    const g = c.getContext('2d');
                    const out = {};
                    for (const [mode, color] of [['iris', '#000000'], ['diamond', '#08090f'], ['shutter', '#0b0d14'], ['velvet', '#5e1224'], ['diag', '#0a0c12'], ['blinds', '#0d1016'], ['barndoor', '#08090e'], ['heart', '#180a14']]) {
                        g.clearRect(0, 0, 1920, 1080);
                        A.drawCurtain(g, { cover: 0.55, mode, color, size: 0 });
                        const d = g.getImageData(0, 0, 1920, 1080).data;
                        let opaque = 0, clear = 0;
                        for (let i = 3; i < d.length; i += 4000) {
                            if (d[i] > 200) opaque++;
                            else if (d[i] < 20) clear++;
                        }
                        out[mode] = { opaque, clear };
                    }
                    return out;
                }""")
                for m, v in cur_res.items():
                    assert v["opaque"] > 0 and v["clear"] > 0, f"curtain {m} invalid at cover=0.55: {cur_res}"
                print("PASS 8 款新增剧场幕布渲染校验通过", flush=True)

                # 9) 8 款新增角色动作 actFor 数值校验（breathe / shiver / float / spin / shake_head / bounce / recoil / bow）
                act_res = page.evaluate("""() => {
                    const A = MW.Stage.compositeTools;
                    const test = (preset, p) => A.actFor('小白', [{ c: { id: 'act.' + preset, kind: 'act', target: '小白', params: { preset, strength: 1 } }, p, lt: 10 }], '小白');
                    return {
                        breathe: test('breathe', 0.25),
                        shiver: test('shiver', 0.036),
                        float: test('float', 0.25),
                        spin: test('spin', 0.5),
                        shake_head: test('shake_head', 0.0625),
                        bounce: test('bounce', 0.16),
                        recoil: test('recoil', 0.2),
                        bow: test('bow', 0.5),
                    };
                }""")
                assert act_res["breathe"]["scale"] > 1.01 and act_res["breathe"]["dy"] < 0, act_res
                assert abs(act_res["shiver"]["dx"]) > 5, act_res
                assert act_res["float"]["dy"] < -20, act_res
                assert abs(act_res["spin"]["rot"] - 3.14159) < 0.25, act_res
                assert abs(act_res["shake_head"]["dx"]) > 10, act_res
                assert act_res["bounce"]["dy"] < -15, act_res
                assert act_res["recoil"]["dx"] < -20, act_res
                assert act_res["bow"]["dy"] > 30, act_res
                print("PASS 8 款新增角色动作数值校验通过", flush=True)

                browser.close()
            assert not errors, f"Browser errors: {errors}"
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()


if __name__ == "__main__":
    main()
