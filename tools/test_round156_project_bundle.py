# -*- coding: utf-8 -*-
"""整本存档 → 真改名/另存 → 回声和 ZIP 分别在另一工程库还原。全程隔离。"""
import base64
import json
import tempfile
import wave
import zipfile
from pathlib import Path

from playwright.sync_api import sync_playwright
from test_round62_stage_station_ae_entry import start_server
from test_round116_portable_export import init_page


def run():
    with tempfile.TemporaryDirectory(prefix='mw-bundle-') as temp:
        work = Path(temp)
        a, b = work/'a', work/'b'
        a.mkdir(); b.mkdir()
        servers = []
        try:
            for folder in (a, b):
                servers.append(start_server(str(folder)))
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel='msedge', headless=True)
                try:
                    p, q = [init_page(browser.new_context(), url) for _, url in servers]
                    check(p, q, a, b, work)
                finally:
                    browser.close()
        finally:
            for proc, _ in servers:
                proc.terminate(); proc.wait(timeout=10)


def check(p, q, a, b, work):
    errors = []
    for page in (p, q):
        page.on('pageerror', lambda error: errors.append(str(error)))
    order = ['剧本', '终章', '序幕']
    tracks = []
    for i in range(4):
        folder = a / f'声音{i}'
        folder.mkdir()
        path = folder / '同名.wav'
        with wave.open(str(path), 'wb') as wav:
            wav.setparams((1, 2, 8000, 0, 'NONE', ''))
            wav.writeframes(bytes([i+1, 0])*800)
        tracks.append(path.as_posix())
    p.evaluate('''async()=>{await MW.replaceProject(()=>MW.api.sample());MW.S.doc.meta.name='总工程';}''')
    for i, ep in enumerate(order):
        if i:
            p.locator('[data-act="newEp"]').first.evaluate('b=>b.click()')
            p.locator('#episodeName').fill(ep)
            p.locator('#episodeCreate').click()
            p.wait_for_function('ep=>MW.currentEpisode()===ep&&!MW.S.ui.compileBusy', arg=ep)
        p.evaluate('''async ([ep,i,tracks])=>{
            MW.mark('写入分集'); MW.applyScript(`[小白]:正文-${ep}\n<BGM>:"${tracks[i]}"\n<BGM>:"${tracks[3]}"`);
            MW.S.doc.overrides.markers=[{t:i+1,name:'标记-'+ep}]; MW.emit('doc');await MW.compileNow();await MW.saveProject(true);
        }''', [ep, i, tracks])
    assert [f.name for f in a.glob('*.emprojects')] == ['总工程.emprojects']
    # A local bundle has no Echo source. The title bar must still show the
    # current script and switch via the same guarded path as the project menu.
    assert p.locator('#swEpisodes span').text_content() == '序幕'
    p.locator('#swEpisodes').click()
    assert p.locator('.episode-list [aria-current=true]').get_attribute('data-ep') == '序幕'
    p.locator('.episode-list [data-ep="终章"]').click()
    p.wait_for_function("()=>MW.currentEpisode()==='终章'&&!MW.S.ui.compileBusy")
    assert p.locator('#swEpisodes span').text_content() == '终章'
    assert '正文-终章' in p.evaluate('MW.S.doc.rgl')
    p.evaluate("()=>MW.Dialogs.openProject()")
    p.locator('#projName').fill('新工程')
    p.locator('#projSave').click()
    p.wait_for_function("()=>MW.S.localBundle?.name==='新工程'&&!MW.S.ui.saving")
    assert not (a/'总工程.emprojects').exists() and (a/'新工程.emprojects').is_file()
    assert p.evaluate('MW.S.episodes') == order
    assert '总工程' not in p.evaluate('MW.Home.rows().map(x=>x.name)')
    new = (a/'新工程.emprojects').read_bytes()
    assert p.evaluate("async()=> (await MW.api.projectBackups('新工程')).backups.length") > 0
    stale=p.evaluate("""async()=>{try{await MW.api.save('总工程',MW.S.doc,'',{action:'save',projectName:'总工程',episode:'终章',episodes:MW.S.episodes})}catch(e){return e.code}}""")
    assert stale=='E_CONFLICT' and not (a/'总工程.emprojects').exists()
    assert p.evaluate("async()=>{try{await MW.api.load('新工程','不存在',true)}catch(e){return e.code}}")== 'E_PROJECT_404'
    p.evaluate("async()=>await MW.saveProject(true,'副本')")
    assert (a/'新工程.emprojects').read_bytes() == new
    assert (a/'副本.emprojects').is_file()
    for ep in order:
        row = p.evaluate("ep=>MW.api.load('副本',ep,true)", ep)
        assert row['episodes'] == order and '正文-'+ep in row['doc']['rgl'], row['episode']
        assert row['doc']['meta']['name'] == '副本' and row['doc']['overrides']['markers'][0]['name'] == '标记-'+ep
    conflict = p.evaluate('''async()=>{try{await MW.saveProject(true,'新工程',{action:'rename'});}catch(e){return e.code;}}''')
    assert conflict == 'E_CONFLICT' and (a/'新工程.emprojects').read_bytes() == new
    assert p.evaluate('MW.S.localBundle.name') == '副本'
    p.evaluate("""()=>{MW.mark('未存修改');MW.applyScript(MW.S.doc.rgl+'\\n# LIVE-ONLY');} """)
    echo = p.evaluate("async()=>(await MW.api.exportDoc(MW.S.doc,'rgpj')).content")
    payload = json.loads(echo)
    assert list(payload['logfile']) == order and payload['_moworkshop']['activeEpisode'] == '终章'
    assert 'LIVE-ONLY' in str(payload['logfile']['终章']) and 'LIVE-ONLY' not in str(payload['logfile']['剧本'])
    packed = p.evaluate('()=>MW.api.projectPack(MW.S.doc)')
    assert packed['files'] == 4 and packed['rehearsal']['passed'] and packed['rehearsal']['episodes'] == order, packed
    with zipfile.ZipFile(packed['path']) as archive:
        assert archive.testzip() is None
        sounds = [n for n in archive.namelist() if n.endswith('.wav')]
        assert len(sounds) == 4 and {archive.read(n) for n in sounds} == {Path(t).read_bytes() for t in tracks}
        archive.extractall(work/'unpacked')
    # 使用真实磁盘路径打开回声文件，不经本地副本，仍要导出整本并保留原件。
    src=work/'单独导出.rgpj'
    src.write_text(echo,encoding='utf-8',newline='')
    q.evaluate("path=>MW.replaceProject(()=>MW.api.rgpjOpen(path,'序幕'),{source:true})",str(src))
    again=json.loads(q.evaluate("async()=>(await MW.api.exportDoc(MW.S.doc,'rgpj')).content"))
    assert list(again['logfile'])==order and again['_moworkshop']['activeEpisode']=='序幕'
    assert src.read_bytes()==echo.encode() and not list(b.glob('*.emprojects'))
    # 不允许靠原素材过关；读回路径必须来自刚解压的文件夹。
    for path in tracks:
        Path(path).unlink()
    em = next((work/'unpacked').rglob('*.emprojects'))
    original = em.read_bytes()
    q.evaluate('path=>MW.replaceProject(()=>MW.api.rgpjOpen(path),{source:true})', str(em))
    assert q.evaluate('MW.S.episodes') == order and not list(b.glob('*.emprojects'))
    for i, ep in enumerate(order):
        state = q.evaluate('''async ep=>{await MWEcho.openEpisode(ep);const {doc}=MW.S;
            const files=[...doc.rgl.matchAll(/<BGM>:"([^"]+)"/g)].map(m=>m[1]);
            const bytes=await Promise.all(files.map(async f=>(new Uint8Array(await (await fetch('/api/asset?path='+encodeURIComponent(f))).arrayBuffer()))[44]));
            return {ep:MW.currentEpisode(),rgl:doc.rgl,bytes};}''', ep)
        assert state['ep']==ep and '正文-'+ep in state['rgl'] and state['bytes']==[i+1,4], state
        assert ('LIVE-ONLY' in state['rgl']) == (ep=='终章')
    assert not list(b.glob('*.emprojects'))
    saved = q.evaluate('()=>MW.saveProject(true)')
    assert saved['episodes']==order and em.read_bytes()==original
    for ep in order:
        assert '正文-'+ep in q.evaluate("async ep=>(await MW.api.load('副本',ep,true)).doc.rgl", ep)
    encoded = base64.b64encode(echo.encode()).decode()
    result = q.evaluate("data=>MW.api.projectOpenBytes('回声导入.rgpj',data)", encoded)
    assert result['episodes']==order and result['episode']=='终章', result['episodes']
    for ep in order:
        row = q.evaluate("ep=>MW.api.load('回声导入',ep,true)", ep)
        assert '正文-'+ep in row['doc']['rgl'] and row['doc']['overrides']['markers'][0]['name']=='标记-'+ep, row['doc']['rgl']
    del payload['logfile']['序幕']
    missing=base64.b64encode(json.dumps(payload).encode()).decode()
    assert q.evaluate("async data=>{try{await MW.api.projectOpenBytes('漏集.rgpj',data)}catch(e){return e.code}}", missing)=='E_PROJECT'
    assert not (b/'漏集.emprojects').exists()
    payload['logfile']['序幕'] = None
    bad = base64.b64encode(json.dumps(payload).encode()).decode()
    assert q.evaluate("async data=>{try{await MW.api.projectOpenBytes('损坏.rgpj',data)}catch(e){return e.code}}", bad)=='E_PROJECT'
    assert not (b/'损坏.emprojects').exists() and not errors, errors
    # 练习稿开两次也必须可自动保存，不能用同名覆盖上一份本机文件。
    original_name=p.evaluate("async()=>{await MW.replaceProject(()=>MW.api.sample());return (await MW.saveProject(true)).name}")
    original_file=a/(original_name+'.emprojects')
    before=original_file.read_bytes()
    second=p.evaluate("async()=>{await MW.replaceProject(()=>MW.api.sample());return (await MW.saveProject(true)).name}")
    assert second!=original_name and original_file.read_bytes()==before and (a/(second+'.emprojects')).is_file()
    print('PASS 3 scripts / 4 unique WAVs: create, rename, copy, conflict, unsaved edit, Echo, ZIP, isolated playback, resave, malformed sibling')


if __name__ == '__main__':
    run()
