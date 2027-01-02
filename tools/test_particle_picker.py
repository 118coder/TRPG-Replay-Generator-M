"""Exercise the Rust particle picker in real Edge with a disposable project."""
import os
from pathlib import Path

import test_round92_layout as layout


def exercise(page, url):
    q, ev, wait = page.locator, page.evaluate, page.wait_for_function
    out = Path(os.getenv("MW_PARTICLE_PROOF", layout.REPORT / "particle-picker"))
    out.mkdir(parents=True, exist_ok=True)
    page.set_default_timeout(25000)
    page.emulate_media(color_scheme="light", reduced_motion="no-preference")
    page.goto(url + "?mode=stage&tauri=1", wait_until="domcontentloaded")
    wait("()=>!!window.MW?.S?.tl?.segments?.length && MW.Rules.ready")
    if q("#modalRoot.open").count():
        q("#modalRoot .modal-close").first.click()
    ev("()=>{delete document.body.dataset.home}")
    layout.open_mode(page, "stage")

    def state():
        return ev("""()=>{
            const c=MW.Composer;
            return [c.doc,c.head,c.layer?.id,c.canUndo,c.canRedo,c.unsaved,MW.S.doc.rgl];
        }""")

    def templates():
        return ev("""async()=>Object.fromEntries((await MW.api.perfCatalog()).items
            .filter(i=>i.kind==='template'&&!i.builtIn).map(i=>[i.name,i.line]))""")

    def set_field(selector, value):
        q(selector).fill(str(value))
        q(selector).blur()

    def pick(kind):
        q(f'[data-pp-id="particle.{kind}"]').click()

    def set_frame(n):
        q(".pp-player input").evaluate("""(el,n)=>{
            el.value=n;el.dispatchEvent(new Event('input',{bubbles:true}));
        }""", n)

    def proof(name):
        page.mouse.move(2, 2)
        wait("()=>!document.querySelector('#toastRoot')?.innerText.trim()")
        q(".pp-dialog").screenshot(path=str(out / f"{name}.png"), animations="disabled")

    def check_layout(width, height):
        page.set_viewport_size(dict(width=width, height=height))
        layout.idle(page, 170)
        bad = ev("""()=>{
            const parts=['.pp-dialog','.pp-dialog .modal-body','#particlePicker','.pp-detail',
                '.pp-library','.pp-params','.pp-player','.pp-dialog .modal-foot'];
            return parts.filter(s=>{
                const n=document.querySelector(s);
                return n.scrollWidth>n.clientWidth+2||n.scrollHeight>n.clientHeight+2;
            });
        }""")
        assert not bad, (width, height, bad)
        assert q("#ppApply").evaluate("""n=>{
            const b=n.getBoundingClientRect();
            return b.right<=innerWidth && b.bottom<=innerHeight &&
                n.contains(document.elementFromPoint(b.x+b.width/2,b.y+b.height/2));
        }""")
        assert q(".pp-screen canvas").evaluate("c=>Math.abs(c.clientWidth/c.clientHeight-16/9)<0.02")

    assert not q("#particlePicker").count()
    original = state()
    q(".cm-particle-open").click()
    assert q("#particlePicker canvas").count() == 1
    wait("()=>+document.querySelector('.pp-player input').value>0")
    q("#ppPlay").click()
    assert q("#ppPlay").get_attribute("aria-label") == "播放"
    set_frame(20)
    # Read only the real canvas. This also catches a stale service / WASM pair.
    report = ev("""async()=>{
        const effects=(await MW.api.perfCatalog()).effects.filter(e=>e.tag==='particle'&&e.kind!=='stop');
        const kinds=MW.Rules.call('particle.kinds');
        const buttons=new Map([...document.querySelectorAll('[data-pp-id]')].map(b=>[b.dataset.ppId,b]));
        const g=document.querySelector('.pp-screen canvas').getContext('2d');
        const failures=[];
        for(const e of effects){
            if(!buttons.has(e.id)||!kinds.includes(e.kind)){failures.push([e.id,'missing']);continue;}
            buttons.get(e.id).click();
            const fields=Object.fromEntries([...document.querySelectorAll('[data-pp-param]')]
                .map(el=>[el.dataset.ppParam,el.value]));
            for(const p of [...e.macroParams,...e.params]){
                if(p.key in fields&&fields[p.key]!==p.default)failures.push([e.id,p.key,fields[p.key],p.default]);
            }
            if(Object.keys(fields).length!==6||document.querySelector('#ppApply').disabled)failures.push([e.id,'controls']);
            if(!new Uint32Array(g.getImageData(0,0,g.canvas.width,g.canvas.height).data.buffer).some(x=>x))
                failures.push([e.id,'blank']);
        }
        return {failures,expected:effects.length,found:buttons.size,stop:buttons.has('particle.stop')};
    }""")
    assert report["expected"] == report["found"] >= 45 and not report["stop"] and not report["failures"], report
    assert q(".pp-player input").input_value() == "20"
    print("PASS", report["found"], "Rust effects, one canvas, precise catalog defaults", flush=True)

    search = q(".pp-search input")
    for term, kind in [("雪原", "aurora"), ("jgpd", "aurora"), ("金鱼", "koi"),
                       ("qzh", "paper_crane"), ("占卜", "constellation"), ("水波", "ripples"),
                       ("烟花", "fireworks"), ("pgy", "dandelion")]:
        search.fill(term)
        assert q(f'[data-pp-id="particle.{kind}"]:visible').count() == 1, term
    search.fill("没有这样的粒子")
    assert q("#ppApply").is_disabled() and not q("[data-pp-id]:visible").count()
    q("#ppClear").click()
    assert q("#ppApply").is_enabled() and q("[data-pp-id]:visible").count() == report["found"]
    q(".pp-filter select").select_option(label="自然")
    assert q("[data-pp-group]:visible").count() == 1
    pick("koi")
    assert q('[data-pp-id][tabindex="0"]').count() == 1
    page.keyboard.press("ArrowLeft")
    assert q('[data-pp-id="particle.koi"]').get_attribute("aria-pressed") == "false"
    page.keyboard.press("ArrowRight")
    assert q('[data-pp-id="particle.koi"]').get_attribute("aria-pressed") == "true"
    # A single step must advance and reverse the actual Rust pixels.
    def pixels():
        return ev("()=>document.querySelector('.pp-screen canvas').toDataURL()")

    before = pixels()
    q("#ppNext").click()
    assert q(".pp-player input").input_value() == "21" and pixels() != before
    q("#ppPrev").click()
    assert q(".pp-player input").input_value() == "20" and pixels() == before
    q('[data-pp-bg="day"]').click()
    assert pixels() == before
    q('[data-pp-bg="night"]').click()
    set_field('[data-pp-param="wind"]+input', -99)
    assert q('[data-pp-param="wind"]').input_value() == "-5"
    set_field('[data-pp-param="size"]+input', 1.75)
    pick("bat")
    pick("koi")
    assert q('[data-pp-param="size"]').input_value() == "1.75"
    q("#ppReset").click()
    assert pixels() == before
    set_field('[data-pp-param="size"]+input', 1.75)
    set_field('[data-pp-param="amount"]+input', 18)
    check_layout(1440, 900)
    proof("01-koi")
    q(".pp-filter select").select_option(value="")
    pick("aurora")
    q(".pp-list").hover()
    page.mouse.wheel(0, -800)
    set_frame(56)
    page.emulate_media(color_scheme="dark")
    wait("()=>document.documentElement.dataset.theme==='dark'")
    check_layout(1024, 680)
    proof("02-aurora")
    for w, h in [(720, 645), (390, 790)]:
        check_layout(w, h)
    page.keyboard.press("Escape")
    q("#modalRoot[aria-hidden=true]").wait_for(state="attached")
    assert state() == original
    # On a small desktop the presets panel uses the existing drawer.
    page.set_viewport_size(dict(width=1024, height=680))
    layout.idle(page, 350)
    if not q(".cm-particle-open").is_visible():
        q("#swDrawer").click()
    q(".cm-particle-open").click()
    q("#ppPlay").wait_for()
    page.keyboard.press("Escape")
    assert state() == original
    print("PASS search and aliases, filter, reset, pause/step, themes and compact width, cancellation", flush=True)

    page.set_viewport_size(dict(width=1440, height=900))
    page.emulate_media(color_scheme="light", reduced_motion="reduce")
    wait("()=>document.documentElement.dataset.theme==='light'")
    ev("()=>MW.Composer.run('play')")
    wait("()=>MW.Composer.head>0")
    q(".cm-particle-open").click()
    paused_at = ev("()=>MW.Composer.head")
    layout.idle(page, 180)
    assert ev("()=>MW.Composer.head") == paused_at
    page.keyboard.press("Escape")
    wait("n=>MW.Composer.head!==n", arg=paused_at)
    ev("()=>MW.Composer.stop()")
    set_field("#cmFrame", 0)
    # Keep both the ordinary quick-add path and an existing template in the test.
    set_field("#cmTitle", "粒子测试旧模板")
    ev("()=>MW.Composer.run('fx:particle.sakura')")
    ev("()=>MW.Composer.run('saveAs')")
    saved = templates()
    assert "粒子测试旧模板" in saved
    set_field("#cmFrame", 27)
    old = state()
    assert old[1] == 27 and old[0]["layers"][-1]["fx"] == "particle.sakura"
    q(".cm-particle-open").click()
    assert q("#ppPlay").get_attribute("aria-label") == "播放"
    pick("butterfly")
    assert q('[data-pp-param="speed"]').input_value() == "0.42"
    q('.pp-dialog .modal-foot [data-close]').click()
    assert state() == old
    q(".cm-particle-open").click()
    pick("constellation")
    custom = {"amount": "67", "size": "1.35", "speed": "0.47", "wind": "-1.27", "layer": "back", "area": "top"}
    for key, value in custom.items():
        selector = f'[data-pp-param="{key}"]'
        if key in ["area", "layer"]:
            q(selector).select_option(value)
        else:
            set_field(selector + "+input", value)
        assert q(selector).input_value() == value
    assert state() == old
    q("#ppApply").click()
    q("#modalRoot[aria-hidden=true]").wait_for(state="attached")
    new = state()
    layers = new[0]["layers"]
    assert len(layers) == len(old[0]["layers"]) + 1 and layers[0:1] + layers[2:] == old[0]["layers"]
    effect = layers[1]
    assert effect["fx"] == "particle.constellation" and effect["a"] == 27 and effect["b"] == new[0]["n"]
    assert all(effect["p"][k] == v for k, v in custom.items())
    assert new[-1] == original[-1] and templates() == saved
    assert ev("()=>!document.activeElement.closest('#modalRoot')")
    page.keyboard.press("Control+z")
    undone = state()
    assert undone[:3] == old[:3] and undone[4] and undone[-1] == original[-1]
    page.keyboard.press("Control+Shift+z")
    assert state()[:3] == new[:3]
    set_field("#cmTitle", "粒子测试新模板")
    ev("()=>MW.Composer.run('saveAs')")
    after = templates()
    assert after.pop("粒子测试新模板") and after == saved
    for name in ["粒子测试旧模板", "粒子测试新模板"]:
        ev("""async name=>MW.Composer.openTemplate((await MW.api.perfCatalog()).items
            .find(i=>i.kind==='template'&&!i.builtIn&&i.name===name))""", name)
        restored = state()
        assert restored[0]["name"] == name and restored[-1] == original[-1]
        expected = old[0]["layers"] if name == "粒子测试旧模板" else layers
        assert [(l["fx"], l["p"], l["a"], l["b"]) for l in restored[0]["layers"]] == [
            (l["fx"], l["p"], l["a"], l["b"]) for l in expected]
    print("PASS independent layer, undo/redo, save/reopen both templates, script unchanged", flush=True)

    # Only this explicit command inserts the sample in the disposable script.
    ev("()=>MW.Composer.run('apply')")
    wait("()=>MW.Composer.linkedLine>0&&!MW.Composer.pending")
    line = ev("()=>MW.Composer.linkedLine")
    ev("n=>MW.Composer.editTimeline(n,18)", line)
    linked = state()
    q(".cm-particle-open").click()
    pick("fireworks")
    q("#ppApply").click()
    layout.idle(page, 250)
    layer = ev("()=>MW.Composer.doc.layers.at(-1)")
    assert layer["fx"] == "particle.fireworks" and layer["a"] == 18
    assert ev("()=>MW.Composer.linkedLine") == line and state()[-1] == linked[-1]
    page.keyboard.press("Control+z")
    assert state()[:3] == linked[:3] and state()[-1] == linked[-1]
    print("PASS linked draft and undo leave the existing script line untouched", flush=True)


if __name__ == "__main__":
    layout.run(exercise)
