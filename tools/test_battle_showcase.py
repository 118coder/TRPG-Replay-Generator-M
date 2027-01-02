"""Read-only battle examples and exclusive .emprojects creation, with disposable files only."""
import os
from pathlib import Path

import test_round92_layout as layout


def exercise(page, url):
    q, ev, wait = page.locator, page.evaluate, page.wait_for_function
    proof = os.environ.get("MW_SHOWCASE_PROOF")
    out = Path(proof) if proof else None
    if out:
        out.mkdir(parents=True, exist_ok=True)
    page.set_default_timeout(15000)
    created = []

    def save_response(response):
        if response.url.endswith("/api/project/save"):
            data = response.request.post_data_json
            if data.get("action") == "createIndependent":
                created.append((response.status, data, response.json()))

    def screenshot(name):
        if out:
            page.mouse.move(2, 2)
            page.screenshot(path=str(out / (name + ".png")))

    def cmd(key):
        q(f'[data-bt="{key}"]').click()

    def open_story(key):
        q(f'[data-bs-story="{key}"]').click()
        wait("()=>document.querySelector('#btShowcase canvas[aria-busy=false]')")
        layout.idle(page, 140)

    def raw():
        return ev("()=>MW.S.doc.rgl")

    def load(title):
        ev("async name=>{await MW.replaceProject(()=>MW.api.load(name));await MW.setMode('battle')}", title)
        q("#btDatabase").wait_for()
        layout.idle(page)

    def create(title, duplicate=False):
        q("#bsCopy").click()
        q("#bsName").fill(title)
        before = len(created)
        q("#bsCreate").click()
        if duplicate:
            q("#bsStatus.bs-error").wait_for()
            assert "同名" in q("#bsStatus").inner_text()
            assert q("#bsName").input_value() != title
            q("#bsCancel").click()
        else:
            q("#bsSave").wait_for(state="hidden")
            assert title in q("#bsStatus").inner_text()
        assert len(created) == before + 1
        status, posted, result = created[-1]
        assert status == (409 if duplicate else 200)
        assert sorted(posted) == ["action", "doc", "name"]
        if not duplicate:
            assert result["name"] == title and result["bundle"] and len(result["episodes"]) == 1
            path = Path(result["path"])
            assert path.resolve().is_relative_to((layout.ROOT / ".build-tmp").resolve())
            payload = path.read_bytes()
            assert path.name == title + ".emprojects" and payload[:8] == b"EMPROJ3\n"
            if out:
                (out / path.name).write_bytes(payload)

    def fit(width, height):
        page.set_viewport_size(dict(width=width, height=height))
        layout.idle(page, 120)
        overflow = ev("""()=>[...document.querySelectorAll(
          '.bt-showcase-modal,.bt-showcase-modal .modal-foot,.bs-body,.bs-player,.bs-list,#bsSave,.bs-picks')]
          .filter(e=>e.scrollWidth>e.clientWidth+2).map(e=>[e.className,e.id,e.clientWidth,e.scrollWidth])""")
        assert not overflow, (width, height, overflow)
        for bi in ["#bsPlay", "#bsStep", "#bsStart", "#bsCopy", "#bsCreate", "#bsCancel"]:
            if not q(bi).is_visible():
                continue
            assert q(bi).evaluate("""n=>{const b=n.getBoundingClientRect();
                return b.top>=0&&b.bottom<=innerHeight&&b.right<=innerWidth&&n.contains(
                  document.elementFromPoint(b.left+b.width/2,b.top+b.height/2))}"""), (width, height, bi)

    page.on("response", save_response)
    page.goto(url+"?mode=battle&tauri=1", wait_until="domcontentloaded")
    q("#btShowExamples").wait_for()
    wait("()=>MW.Rules.ready&&!MW.S.ui.compileBusy")
    assert not q("#btContinue,#battleEditor,#btShowcase").count()
    initial = raw()
    cmd("item:0")
    q("#btName").fill("原来的小白")
    q("#btName").blur()
    cmd("closeCard")
    page.keyboard.press("Control+s")
    wait("()=>MW.S.ui.lastSaved&&!MW.S.ui.saving&&!MW.S.ui.dirty")
    owner = ev("()=>MW.S.doc.meta.name")
    q("#btCreate").click()
    cmd("lineup")
    assert not q("#btMap [data-unit]").count()
    q('[data-bt-cell="B4"]').click()
    q('[data-bt-cell="F2"]').click()
    cmd("home")
    cmd("database")
    assert q("#btContinue").inner_text() == "返回当前排演"
    ev("""()=>{window.bsBefore={doc:MW.S.doc,undo:MW.S.undo,redo:MW.S.redo,
      library:MW.EditWorkspace.battleLibrary,source:MW.S.localBundle,
      signature:MW.EditWorkspace.signature(MW.S.doc),line:MW.S.selection.line}}""")
    q("#btShowExamples").click()
    wait("()=>!document.querySelector('#toastRoot')?.innerText.trim()")
    assert q("[data-bs-story]").count() == 3
    for size in [(720, 630), (1024, 680), (1440, 900)]:
        fit(*size)
    q("#bsCopy").click()
    fit(720, 630)
    q("#bsName").fill("../bad")
    q("#bsCreate").click()
    assert q("#bsStatus.bs-error").count()
    q("#bsCancel").click()
    assert not created
    fit(1440, 900)
    page.keyboard.press("Escape")
    q("#modalRoot[aria-hidden=true]:not(.open)").wait_for(state="attached")
    assert raw() == initial and not ev("()=>MW.hasUnsavedDocChanges()")
    print("PASS empty board, pending placement, compact and desktop layouts, cancel, invalid name", flush=True)

    projects = [("snow", "雪关问剑", 11), ("bamboo", "竹间归蝶", 11), ("aether", "云港末班船", 12)]
    q("#btShowExamples").click()
    for i, (key, title, count) in enumerate(projects):
        if i == 1:
            ev("()=>{MW.Skin.use('studio',{save:false});MW.Skin.setTheme('dark')}")
            fit(1280, 760)
        if i == 2:
            ev("()=>{MW.Skin.use('echo',{save:false});MW.Skin.setTheme('light')}")
            fit(1440, 900)
        open_story(key)
        assert q("[data-bs-shot]").count() == count and q(".bs-list h4").count() == 3
        screenshot(f"0{i+1}-{key}")
        values = ev("""()=>Array.from(document.querySelectorAll('[data-bs-shot]'),b=>{
           b.click();if(b.getAttribute('aria-pressed')!=='true')throw Error('wrong active cue');
           return document.querySelector('#bsSeek').valueAsNumber;
        })""")
        assert len(set(values)) == count and sorted(values) == values
        q("[data-bs-shot='0']").click()
        q("#bsStep").click()
        wait("()=>document.querySelector('#bsPlay').textContent==='播放'")
        assert q("[data-bs-shot='0']").get_attribute("aria-pressed") == "true"
        q("#bsStart").click()
        wait("()=>document.querySelector('#bsSeek').valueAsNumber>3")
        q("#bsPlay").click()
        assert q("#bsPlay").inner_text() == "播放"
        q("#bsSeek").press("End")
        assert q("#bsPlay").inner_text() == "重播"
        q("#bsPlay").click()
        wait("()=>document.querySelector('#bsSeek').valueAsNumber<90")
        q("#bsPlay").click()
        create(title)
    create(projects[0][1], duplicate=True)
    page.keyboard.press("Escape")
    q("#modalRoot[aria-hidden=true]:not(.open)").wait_for(state="attached")
    assert ev("""()=>{const b=bsBefore;
        return b.doc===MW.S.doc&&b.library===MW.EditWorkspace.battleLibrary&&
          b.undo===MW.S.undo&&b.redo===MW.S.redo&&b.source===MW.S.localBundle&&
          b.signature===MW.EditWorkspace.signature(MW.S.doc)&&b.line===MW.S.selection.line}""")
    assert raw() == initial and not ev("()=>MW.hasUnsavedDocChanges()")
    q("#btUndo").click()
    assert ev("()=>MW.EditWorkspace.battleLibrary.cast[0].name") == "小白"
    q("#btRedo").click()
    assert ev("()=>MW.EditWorkspace.battleLibrary.cast[0].name") == "原来的小白"
    q("#btContinue").click()
    cmd("lineup")
    assert q('[data-bt-cell="B4"]').get_attribute("data-unit") == "1"
    assert q('[data-bt-cell="F2"]').get_attribute("data-unit") == "2"
    q("#btUndo").click()
    assert not q('[data-bt-cell="F2"]').get_attribute("data-unit")
    q("#btRedo").click()
    assert q('[data-bt-cell="F2"]').get_attribute("data-unit") == "2"
    cmd("home")
    cmd("database")
    cmd("item:0")
    q("#btName").fill("仍然是原工程")
    q("#btName").blur()
    cmd("closeCard")
    page.keyboard.press("Control+s")
    wait("()=>!MW.S.ui.saving&&!MW.S.ui.dirty")
    assert raw() == initial
    persisted = ev("""async name=>{const r=await MW.api.load(name,undefined,true);
      return [r.doc.rgl, MW.EditWorkspace.state(r.doc).battleLibrary.cast[0].name]}""", owner)
    assert persisted == [initial, "仍然是原工程"]
    print("PASS 34 cue jumps, replay, three independent v3 files, HTTP 409, original save, placement and undo", flush=True)

    seen, cameras, texts = set(), set(), []
    for key, title, count in projects:
        load(title)
        texts.append(raw())
        assert ev("()=>MW.S.selection.line") == 1 and q("#btContinue").count() == 1
        data = ev("""()=>{const d=MW.SceneEngine.decode(MW.S.doc.rgl), log=d.layers[0].extra.battleLog;
           return {log,library:MW.EditWorkspace.battleLibrary,n:d.n,frames:MW.S.tl.totalFrames,
             errors:MW.S.diags.errors,total:MW.BattleScene.compile(log,d.fps).total}}""")
        log = data["log"]
        assert data["total"] == data["frames"] == data["n"] and not data["errors"]
        assert log["appearance"]["scenery"] == key and len(log["moves"]) == count
        assert log["skills"] == data["library"]["skills"]
        assert all("x" not in member and "z" not in member for member in data["library"]["cast"])
        assert len(log["skills"]) == 4 and any(m["kind"] == "walk" for m in log["moves"])
        seen.update(s["preset"] for s in log["skills"])
        cameras.update(m["shot"] for m in log["moves"])
        q("#btContinue").click()
        q("#btPost").wait_for()
        assert not ev("()=>MW.S.ui.dirty||MW.hasUnsavedDocChanges()||!!MW.EditWorkspace.draft")
        assert q("#btPost").inner_text() == "更新并回专业模式"
        assert q("[data-bt-row]").count() == count
        if key == "aether":
            wait("()=>!document.querySelector('#toastRoot')?.innerText.trim()")
            screenshot("04-continue")
        cmd("row:1")
        original = q("#btText").input_value()
        changed = title + "，再来一次。"
        q("#btText").fill(changed)
        cmd("edit")
        assert changed in q('[data-bt-row="1"]').inner_text()
        q("#btUndo").click()
        assert original in q('[data-bt-row="1"]').inner_text()
        q("#btRedo").click()
        assert changed in q('[data-bt-row="1"]').inner_text()
        assert raw() == texts[-1]
        q("#btPost").click()
        q("dialog.cm-review-dialog[open] [data-review-ok]").click()
        wait("()=>MW.S.mode==='pro'&&!MW.S.ui.compileBusy&&MW.getLine(1).includes('<compose>')")
        assert changed in raw() and raw().count("<compose>") == 1
        page.keyboard.press("Control+s")
        wait("()=>MW.S.ui.lastSaved&&!MW.S.ui.saving&&!MW.S.ui.dirty")
        load(title)
        assert changed in raw() and raw().count("<compose>") == 1
    assert len(seen) == 12 and len(cameras) == 6
    print("PASS 12 skill presets, 6 cameras, reopen, edit, undo/redo, write back and second reload", flush=True)

    def choose_line(script, line, draft=False):
        ev("""async ([text,line,draft])=>{
            const packet=await MW.api.sample(), doc=packet.doc;
            doc.rgl=text;doc.overrides.lines={};
            const source=MW.EditWorkspace.ensure(doc).sources.script;source.line=line;
            if(draft)source.draft={rgl:text.split('\\n').at(-1),head:0,selected:1};
            await MW.replaceProject(async()=>packet);await MW.setMode('battle');
        }""", [script, line, draft])
        q("#btDatabase").wait_for()
        assert ev("()=>MW.S.selection.line") == line

    script = "[小白]:开门吧。\n" + texts[1]
    choose_line(script, 1)
    assert not q("#btContinue").count()
    choose_line(script, 2, True)
    assert not q("#btContinue").count()
    choose_line(script, 2)
    assert q("#btContinue").count() == 1
    ev("()=>{MW.S.doc.rgl=MW.S.doc.rgl.replace('竹间归蝶','已修改的原稿')}")
    q("#btContinue").click()
    assert "变化" in q("#btStatus").inner_text() and "已修改的原稿" in raw()
    choose_line(script, 2)
    ev("()=>MW.selectLine(1)")
    q("#btContinue").click()
    assert "变化" in q("#btStatus").inner_text() and raw() == script
    choose_line(script, 2)
    q("#btContinue").click()
    q("#btPost").wait_for()
    assert ev("()=>MW.Composer.linkedLine") == 2
    cmd("home")
    cmd("database")
    q("#btContinue").click()
    q("#battleEditor").wait_for()
    assert raw() == script and ev("()=>MW.Composer.linkedLine") == 2
    print("PASS selected line, untouched prose, draft priority, stale selection guard, return to session", flush=True)


if __name__ == "__main__":
    if os.environ.get("MW_SHOWCASE_PROOF"):
        layout.ROOT = layout.REPORT = Path(os.environ["MW_SHOWCASE_PROOF"])
    layout.run(exercise)
