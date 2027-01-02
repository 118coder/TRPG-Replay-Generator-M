"""Offline full-frame battle checks in Edge. No live project or server is used.

Run with --wasm PATH to select an isolated rules build. By default a second
copy of the painter with a fresh mesh per frame is the reference. To make
a genuine before/after measurement, supply the previous battle-scene.js
with --before PATH and opt in to --benchmark. No timing threshold in CI.
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
import math
from pathlib import Path
import statistics
import tempfile

from test_battle_fx import FRONT, build_gallery, encode

FIXTURE = Path(__file__).parent / 'fixtures/battle-draw.js'
CURRENT = FRONT / 'js/features/stage/battle-scene.js'
DOCUMENT = FRONT / 'js/features/composer/battle-document.js'


def prepare(context, gallery, before, errors):
    page = context.new_page()
    page.on('pageerror', lambda exc: errors.append(str(exc)))
    page.goto(gallery.as_uri(), wait_until='domcontentloaded')
    page.wait_for_function("()=>document.documentElement.dataset.ready==='true'")
    page.add_style_tag(url=(FRONT / 'skins/echo/fonts.css').as_uri())
    page.evaluate("""()=>document.fonts.load('600 24px "Source Han Sans CN"')""")
    page.evaluate("""()=>{
      cancelAnimationFrame(task);playing=false;MW.Features={Composer:{},Scene:{}};
      window.previewScene=MW.BattleScene;
    }""")
    for file in [FRONT / 'js/features/stage/scene-prop-tracks.js',
                 FRONT / 'js/scene-engine.js', DOCUMENT]:
        page.add_script_tag(path=str(file))
    page.evaluate("()=>{window.previewDoc=MW.Features.Composer.BattleDocument}")
    page.add_script_tag(path=str(before or CURRENT))
    page.add_script_tag(path=str(DOCUMENT))
    page.evaluate("""hasBefore=>{
      window.hasBefore=hasBefore;window.referenceDoc=MW.Features.Composer.BattleDocument;
      MW.Features.Composer.BattleDocument=previewDoc;MW.BattleScene=previewScene;
    }""", bool(before))
    page.add_script_tag(path=str(FIXTURE))
    page.evaluate("async()=>{window.asset=await DrawChecks.texture()}")
    return page


def compare_movie(page, wasm, errors):
    samples = page.evaluate("()=>DrawChecks.samples()")
    portraits = page.evaluate("""()=>Object.fromEntries(
        ['bai-normal','hei-normal'].map(key=>[key,images.get(key).img.src]))""")
    page.evaluate("async portraits=>{await DrawChecks.texture(portraits)}", portraits)
    expected = page.evaluate("data=>DrawChecks.movieHashes(data)", samples)
    movie = page.context.new_page()
    movie.on('pageerror', lambda exc: errors.append(str(exc)))
    try:
        movie.goto((FRONT / 'movie.html').as_uri())
        movie.evaluate("""()=>document.fonts.load('600 24px "Source Han Sans CN"')""")
        movie.evaluate("data=>MW.Rules.init(Uint8Array.from(atob(data),b=>b.charCodeAt(0)))",
                       encode(wasm.read_bytes()))
        movie.add_script_tag(path=str(FIXTURE))
        movie.evaluate("async portraits=>{await DrawChecks.texture(portraits)}", portraits)
        actual = movie.evaluate("data=>DrawChecks.movieHashes(data)", samples)
        assert actual == expected, 'movie.html 与预览整帧不一致'
        return actual
    finally:
        movie.close()


def verify(pw, gallery, args, report):
    # Hold the CPU rasterizer constant for exact channel comparisons. This is
    # a correctness pass, separate from the normal-browser benchmark below.
    browser = pw.chromium.launch(channel='msedge', headless=True,
                                 args=['--disable-gpu', '--disable-accelerated-2d-canvas'])
    errors = []
    try:
        page = prepare(browser.new_context(offline=True), gallery, args.before, errors)
        report['browser'] = browser.version
        report['cache'] = page.evaluate("()=>DrawChecks.invalidation(asset)")
        print('PASS 缓存刷新与素材依赖', len(report['cache']), flush=True)
        report['preview'] = page.evaluate("()=>DrawChecks.comparePreview()")
        print('PASS 1920×1080 编辑器整帧逐像素比对',
              sum(len(item['times']) for item in report['preview']), flush=True)
        report['movie'] = compare_movie(page, args.wasm, errors)
        print('PASS 960×540 离线成片与预览整帧', len(report['movie']), flush=True)
        if args.out:
            data = page.evaluate("()=>DrawChecks.sheet()")
            (args.out / '战棋六镜头实帧.webp').write_bytes(base64.b64decode(data))
        assert not errors, errors
    finally:
        browser.close()


def summary(times):
    p95 = sorted(times)[math.ceil(len(times) * .95) - 1]
    return dict(medianMs=round(statistics.median(times), 3), p95Ms=p95, samplesMs=times)


def benchmark(pw, gallery, args, report):
    errors, rows = [], []
    browser = pw.chromium.launch(channel='msedge', headless=True)
    try:
        page = prepare(browser.new_context(offline=True), gallery, args.before, errors)
        for i in range(page.evaluate("()=>DrawChecks.cases.length")):
            result = page.evaluate("args=>DrawChecks.measure(args)", [i, args.frames, args.rounds])
            a, b = map(summary, result['elapsed'])
            rows.append(dict(test=result['test'], before=a, after=b))
            print(result['test'], a['medianMs'], '->', b['medianMs'], 'ms', flush=True)
        assert not errors, errors
        report['benchmark'] = dict(browser=browser.version, frames=args.frames,
                                   rounds=args.rounds, warmupPerRun=4, rows=rows,
                                   scope='1920×1080 BattleDocument.preview + getImageData(0,0,1,1)')
    finally:
        browser.close()


def digest(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def main():
    from playwright.sync_api import sync_playwright
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--wasm', type=Path, default=FRONT / 'assets/moworkshop-rules.wasm')
    cli.add_argument('--out', type=Path, help='Save the report and a six-shot contact sheet')
    cli.add_argument('--before', type=Path, help='Trusted pre-change battle-scene.js')
    cli.add_argument('--benchmark', action='store_true')
    cli.add_argument('--frames', type=int, default=24)
    cli.add_argument('--rounds', type=int, default=4)
    args = cli.parse_args()
    if args.benchmark and (not args.before or args.frames < 4 or args.rounds < 2 or args.rounds % 2):
        cli.error('benchmark needs --before, at least four frames and an even number of paired runs')
    if args.out:
        args.out.mkdir(parents=True, exist_ok=True)
    report = dict(before=digest(args.before) if args.before else 'fresh mesh',
                  after=digest(CURRENT), wasm=digest(args.wasm))
    with tempfile.TemporaryDirectory(prefix='mw-draw-') as tmp, sync_playwright() as pw:
        gallery = build_gallery(args.wasm, Path(tmp))
        verify(pw, gallery, args, report)
        if args.benchmark:
            benchmark(pw, gallery, args, report)
    if args.out:
        (args.out / '战棋整帧验收.json').write_text(json.dumps(report, ensure_ascii=False, indent=2), 'utf-8')


if __name__ == '__main__':
    main()
