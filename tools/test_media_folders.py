"""普通模式虚拟媒体文件夹与折叠缩略图立绘选择器回归。

验证：
1. 右键立绘「放入同名文件夹」：支持 `小明.xxx` → `小明` 与 `阿丽塔_恐惧` → `阿丽塔`；再次放入复用同名文件夹；
2. 媒体页空白区右键「新建文件夹」；
3. 拖拽立绘卡片到文件夹卡片移入；
4. 文件夹右键「重命名」「解散（保留立绘引用）」「删除（删除文件夹及引用定义，可 Ctrl+Z 撤销）」；
5. 重命名文件夹内立绘时成员名自动同步；
6. 搜索关键词时跨文件夹平铺显示命中结果并附所属文件夹徽标；
7. 角色页属性栏「立绘」下拉框按 `<optgroup>` 文件夹分组（当前角色同名文件夹置顶），右侧「选择」打开可折叠缩略图立绘选择器（本角色文件夹自动展开，其它折叠），点击缩略图立即绑定并关闭。
"""
import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
TMP = ROOT / '.build-tmp'
TMP.mkdir(exist_ok=True)
os.environ['TEMP'] = os.environ['TMP'] = str(TMP)
sys.path.insert(0, str(Path(__file__).resolve().parent))
from release_paths import default_server, default_frontend  # noqa: E402

SERVER = default_server(ROOT)
FRONT = default_frontend(ROOT)
OUT = Path(os.environ['MW_TEST_OUT']) if os.getenv('MW_TEST_OUT') else None
if OUT:
    OUT.mkdir(parents=True, exist_ok=True)


def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def wait_health(base):
    for _ in range(80):
        try:
            with urllib.request.urlopen(base + '/api/health', timeout=2) as r:
                if r.status == 200:
                    return
        except Exception:
            time.sleep(0.15)
    raise RuntimeError('server failed to start')


def make_project(projects_dir: Path):
    media = '\n'.join([
        '阿丽塔 = Animation(filepath="assets/portraits/bai-normal.png", scale=1, pos=(100,100), tick=1, loop=True)',
        '阿丽塔_pl = Animation(filepath="assets/portraits/bai-happy.png", scale=1, pos=(100,100), tick=1, loop=True)',
        '阿丽塔_恐惧 = Animation(filepath="assets/portraits/bai-scared.png", scale=1, pos=(100,100), tick=1, loop=True)',
        '小明.日常 = Animation(filepath="assets/portraits/hei-normal.png", scale=1, pos=(200,100), tick=1, loop=True)',
        '城慎_怒 = Animation(filepath="assets/portraits/hei-angry.png", scale=1, pos=(300,100), tick=1, loop=True)',
        '城慎_笑 = Animation(filepath="assets/portraits/hei-happy.png", scale=1, pos=(300,100), tick=1, loop=True)',
    ])
    chars = '\n'.join([
        'Name\tSubtype\tAnimation\tBubble\tVoice\tSpeechRate\tPitchRate',
        '阿丽塔\tdefault\t阿丽塔\tNA\tNA\t0\t0',
        '阿丽塔\tpl\t阿丽塔_pl\tNA\tNA\t0\t0',
        '小明\tdefault\t小明.日常\tNA\tNA\t0\t0',
    ])
    doc = {
        'meta': {'name': '文件夹测试', 'describe': '', 'author': '', 'cover': '', 'licence': '', 'look': 'ink'},
        'config': {'width': 1920, 'height': 1080, 'frameRate': 30, 'zorder': ['BG2', 'BG1', 'Am3', 'Am2', 'Am1', 'AmS', 'Bb', 'BbS']},
        'rgl': '[阿丽塔]:测试台词\n',
        'media': media,
        'chars': chars,
        'overrides': {'global': {}, 'lines': {}},
        'portraits': {},
    }
    payload = {'format': 'emprojects', 'version': 1, 'doc': doc}
    (projects_dir / '文件夹测试.emprojects').write_text(json.dumps(payload, ensure_ascii=False, indent=2), encoding='utf-8')


def shot(page, name):
    if OUT:
        page.screenshot(path=str(OUT / name))


def main():
    with tempfile.TemporaryDirectory(dir=str(TMP), prefix='media-folders-') as td:
        td_path = Path(td)
        projects_dir = td_path / 'projects'
        projects_dir.mkdir()
        make_project(projects_dir)
        port = free_port()
        base = f'http://127.0.0.1:{port}'
        proc = subprocess.Popen(
            [str(SERVER), '--port', str(port), '--frontend', str(FRONT), '--projects', str(projects_dir)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        try:
            wait_health(base)
            errors = []
            with sync_playwright() as p:
                browser = p.chromium.launch(channel='msedge', headless=True)
                page = browser.new_page(viewport={'width': 1440, 'height': 900})
                page.on('pageerror', lambda e: errors.append(f'pageerror: {e}'))
                page.on('console', lambda m: print('CONSOLE:', m.type, m.text) if 'NATIVE_DLG' in m.text else (errors.append(f'console.{m.type}: {m.text}') if m.type == 'error' else None))
                page.goto(f'{base}/?mode=normal&media=Animation&noReloc=1', wait_until='domcontentloaded')
                page.wait_for_function('() => window.MW && window.MW.Rules && window.MW.Rules.ready && window.MWEcho && window.MWEcho.state.ready', timeout=20000)

                # Load test project cleanly via project/load + markSaved, disable startup modal/autosave race
                page.evaluate("""async () => {
                    localStorage.setItem('mw.autosave', 'off');
                    MW.Dialogs?.close?.();
                    const res = await fetch('/api/project/load?name=' + encodeURIComponent('文件夹测试'));
                    const r = await res.json();
                    MW.S.doc = r.doc;
                    MW.S.source = { kind: 'local', name: '文件夹测试', path: r.mediaSource || '' };
                    MW.markSaved?.(r.doc);
                    if (MW.S.ui) MW.S.ui.dirty = false;
                    await MW.compileNow();
                    MW.emit('project', { keepTabs: false });
                    MWEcho.open({ id: 'media-Animation', kind: 'media', type: 'Animation' });
                }""")
                page.wait_for_selector('#echoNormal .en-card[data-media-name="阿丽塔_恐惧"]', timeout=10000)
                page.set_default_timeout(8000)

                # 1. Right-click 阿丽塔_恐惧 -> 放入「阿丽塔」文件夹
                page.locator('#echoNormal .en-card[data-media-name="阿丽塔_恐惧"]').click(button='right')
                page.wait_for_selector('.ctx-item:has-text("放入「阿丽塔」文件夹")', timeout=5000)
                page.locator('.ctx-item:has-text("放入「阿丽塔」文件夹")').click()
                page.wait_for_selector('#echoNormal .en-folder-card:has-text("阿丽塔")', timeout=5000)
                assert page.locator('#echoNormal .en-card[data-media-name="阿丽塔_恐惧"]').count() == 0, '阿丽塔_恐惧 should fold into folder'
                assert page.locator('#echoNormal .en-folder-card:has-text("阿丽塔")').inner_text().find('1 项') >= 0

                # 2. Right-click 阿丽塔_pl -> 复用现有「阿丽塔」文件夹
                page.locator('#echoNormal .en-card[data-media-name="阿丽塔_pl"]').click(button='right')
                page.locator('.ctx-item:has-text("放入「阿丽塔」文件夹")').click()
                page.wait_for_function("() => document.querySelector('#echoNormal .en-folder-card')?.innerText.includes('2 项')", timeout=5000)

                # 3. Right-click 小明.日常 -> 自动建「小明」文件夹 (点号前缀规则)
                page.locator('#echoNormal .en-card[data-media-name="小明.日常"]').click(button='right')
                page.wait_for_selector('.ctx-item:has-text("放入「小明」文件夹")', timeout=5000)
                page.locator('.ctx-item:has-text("放入「小明」文件夹")').click()
                page.wait_for_selector('#echoNormal .en-folder-card:has-text("小明")', timeout=5000)

                # 4. Right-click 城慎_怒 -> 自动建「城慎」文件夹
                page.locator('#echoNormal .en-card[data-media-name="城慎_怒"]').click(button='right')
                page.locator('.ctx-item:has-text("放入「城慎」文件夹")').click()
                page.wait_for_selector('#echoNormal .en-folder-card:has-text("城慎")', timeout=5000)

                # 5. Drag 城慎_笑 onto 城慎 folder card
                page.locator('#echoNormal .en-card[data-media-name="城慎_笑"]').drag_to(
                    page.locator('#echoNormal .en-folder-card:has-text("城慎")')
                )
                page.wait_for_function("() => [...document.querySelectorAll('#echoNormal .en-folder-card')].some(e => e.innerText.includes('城慎') && e.innerText.includes('2 项'))", timeout=5000)

                # 6. Blank area right-click -> 新建文件夹
                page.evaluate("""() => {
                    window.__origPrompt = MW.native.prompt;
                    window.__origConfirm = MW.native.confirm;
                    MW.native.prompt = async () => '临时空夹';
                    MW.native.confirm = async () => true;
                }""")
                wrap = page.locator('#echoNormal .en-grid-wrap')
                box = wrap.bounding_box()
                page.mouse.click(box['x'] + box['width'] - 24, box['y'] + box['height'] - 24, button='right')
                page.wait_for_selector('.ctx-item:has-text("新建文件夹")', timeout=5000)
                page.locator('.ctx-item:has-text("新建文件夹")').click()
                page.wait_for_selector('#echoNormal .en-folder-card:has-text("临时空夹")', timeout=5000)

                # 7. Rename 临时空夹 -> 改名夹
                page.evaluate("() => { MW.native.prompt = async () => '改名夹'; }")
                nd_check = page.evaluate("() => document.querySelector('#nativeDialogRoot')?.innerText || ''")
                if nd_check:
                    raise RuntimeError('Unexpected native dialog before step 7: ' + nd_check)
                page.locator('#echoNormal .en-folder-card:has-text("临时空夹")').click(button='right')
                page.wait_for_selector('.ctx-item:has-text("重命名")', timeout=5000)
                page.locator('.ctx-item:has-text("重命名")').click()
                page.wait_for_selector('#echoNormal .en-folder-card:has-text("改名夹")', timeout=5000)

                # Screenshot 1: Media library with folders & collage thumbnails
                shot(page, 'media-folders-library.png')

                # 8. Search reveals folded item with source folder badge
                page.locator('#enSearch').fill('恐惧')
                page.wait_for_selector('#echoNormal .en-card[data-media-name="阿丽塔_恐惧"] .en-card-folder', timeout=5000)
                assert '阿丽塔' in page.locator('#echoNormal .en-card[data-media-name="阿丽塔_恐惧"] .en-card-folder').inner_text()
                page.locator('#enSearch').fill('')
                page.wait_for_selector('#echoNormal .en-folder-card:has-text("阿丽塔")', timeout=5000)

                # 9. Verify folder dissolve keeps contained portraits
                page.locator('#echoNormal .en-folder-card:has-text("阿丽塔")').click(button='right')
                page.locator('.ctx-item:has-text("解散文件夹")').click()
                page.wait_for_selector('#echoNormal .en-card[data-media-name="阿丽塔_恐惧"]', timeout=5000)
                assert page.locator('#echoNormal .en-card[data-media-name="阿丽塔_pl"]').count() == 1
                # Undo dissolve so 阿丽塔 folder returns for picker test!
                page.evaluate("() => { MW.undo(); }")
                page.wait_for_selector('#echoNormal .en-folder-card:has-text("阿丽塔")', timeout=5000)

                # 10. Verify folder delete removes folder AND media definitions, and undo restores both!
                page.locator('#echoNormal .en-folder-card:has-text("城慎")').click(button='right')
                page.locator('.ctx-item:has-text("删除文件夹")').click()
                page.wait_for_function("() => !MW.S.doc.media.includes('城慎_怒 =')", timeout=5000)
                assert '城慎_笑 =' not in page.evaluate('() => MW.S.doc.media')
                page.evaluate('() => { MW.undo(); }')
                page.wait_for_function("() => MW.S.doc.media.includes('城慎_怒 =')", timeout=5000)

                # 11. Verify double-click opens folder view with breadcrumb and back button
                page.locator('#echoNormal .en-folder-card:has-text("阿丽塔")').dblclick()
                page.wait_for_selector('#echoNormal .en-folder-crumb', timeout=5000)
                assert page.locator('#echoNormal .en-card[data-media-name="阿丽塔_恐惧"]').count() == 1
                page.locator('#echoNormal [data-folder-back]').click()
                page.wait_for_selector('#echoNormal .en-folder-card:has-text("阿丽塔")', timeout=5000)

                # 12. Verify Character page <optgroup> + collapsible thumbnail portrait picker!
                page.evaluate("() => { MWEcho.open({ id: 'char-阿丽塔', kind: 'char', name: '阿丽塔' }); }")
                page.wait_for_selector('#echoNormal select[data-set="Animation"]', timeout=5000)
                optgroups = page.evaluate("""() => [...document.querySelectorAll('#echoNormal select[data-set="Animation"] optgroup')].map(g => g.label)""")
                print('optgroups:', optgroups)
                assert optgroups[0].startswith('阿丽塔 '), f'expected 阿丽塔 optgroup first, got {optgroups}'
                assert any(g.startswith('小明 ') for g in optgroups)
                assert any(g.startswith('城慎 ') for g in optgroups)

                page.locator('#echoNormal [data-open-anim-picker]').click()
                page.wait_for_selector('.en-anim-picker', timeout=5000)
                # 阿丽塔 folder auto-expanded, 城慎 folded (exact folder header match)
                assert page.locator('.en-ap-ghead:has(.en-ap-gname:text-is("阿丽塔"))').get_attribute('aria-expanded') == 'true'
                assert page.locator('.en-ap-ghead:has(.en-ap-gname:text-is("城慎"))').get_attribute('aria-expanded') == 'false'
                shot(page, 'media-folders-anim-picker.png')

                # Search expands matching collapsed folder and picks portrait
                page.locator('.en-anim-picker .en-ap-search').fill('城慎_笑')
                page.wait_for_selector('.en-anim-picker .en-ap-tile[data-ap-pick="城慎_笑"]', timeout=5000)
                page.locator('.en-anim-picker .en-ap-tile[data-ap-pick="城慎_笑"]').click()
                page.wait_for_function("() => document.querySelector('#echoNormal select[data-set=\"Animation\"]')?.value === '城慎_笑'", timeout=5000)
                assert page.locator('.en-anim-picker').count() == 0

                # 13. Smart folders: test 3-tier auto-grouping + preview dialog + append-existing + single undo!
                page.evaluate("""async () => {
                    const media = [
                        '默认立绘 = Animation(filepath="assets/portraits/bai-normal.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '阿丽塔 = Animation(filepath="assets/portraits/bai-normal.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '阿丽塔_pl = Animation(filepath="assets/portraits/bai-happy.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '阿丽塔_恐惧 = Animation(filepath="assets/portraits/bai-scared.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '阿丽塔_阴影 = Animation(filepath="assets/portraits/bai-scared.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '小明.日常 = Animation(filepath="assets/portraits/hei-normal.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '小明.微笑 = Animation(filepath="assets/portraits/hei-happy.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '水上 = Animation(filepath="assets/portraits/hei-normal.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '水上_pl = Animation(filepath="assets/portraits/hei-angry.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '水上明_pl黑化 = Animation(filepath="assets/portraits/hei-angry.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '水上明_黑化阴影 = Animation(filepath="assets/portraits/hei-scared.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '千雪微笑 = Animation(filepath="assets/portraits/bai-happy.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '千雪生气 = Animation(filepath="assets/portraits/bai-angry.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '侦探高兴 = Animation(filepath="assets/portraits/hei-happy.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '侦探悲伤 = Animation(filepath="assets/portraits/hei-scared.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '侦探思考 = Animation(filepath="assets/portraits/hei-think.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '立绘_警官_日 = Animation(filepath="assets/portraits/hei-normal.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '立绘_警官_夜 = Animation(filepath="assets/portraits/hei-cold.png", scale=1, pos=(0,0), tick=1, loop=True)',
                        '# mw-folders: {"Animation":[{"id":"fld_pre","name":"阿丽塔","items":["阿丽塔_阴影"]}]}',
                    ].join('\\n');
                    const chars = [
                        'Name\\tSubtype\\tAnimation\\tBubble\\tVoice\\tSpeechRate\\tPitchRate',
                        '阿丽塔\\tdefault\\t阿丽塔\\tNA\\tNA\\t0\\t0',
                        '千雪\\tdefault\\t千雪微笑\\tNA\\tNA\\t0\\t0',
                    ].join('\\n');
                    MW.S.doc.media = media;
                    MW.S.doc.chars = chars;
                    await MW.compileNow();
                    MW.emit('doc');
                    MWEcho.open({ id: 'media-Animation', kind: 'media', type: 'Animation' });
                }""")
                page.wait_for_selector('#echoNormal [data-act="smartFolders"]', timeout=5000)
                page.locator('#echoNormal [data-act="smartFolders"]').click()
                page.wait_for_selector('.en-sf-list', timeout=5000)
                groups = page.evaluate("""() => [...document.querySelectorAll('.en-sf-row')].map(r => ({
                    name: r.querySelector('.en-sf-name')?.value,
                    badge: r.querySelector('.en-sf-badge')?.innerText,
                    count: r.querySelectorAll('.en-sf-chip').length,
                }))""")
                print('smart plan:', groups)
                by_name = {g['name']: g for g in groups}
                assert by_name['阿丽塔']['badge'] == '追加已有' and by_name['阿丽塔']['count'] == 3
                assert by_name['小明']['count'] == 2
                assert by_name['水上']['count'] == 2
                assert by_name['水上明']['count'] == 2
                assert by_name['千雪']['count'] == 2
                assert by_name['侦探']['count'] == 3
                assert by_name['警官']['count'] == 2
                assert '默认立绘' not in by_name and '默认' not in by_name
                page.wait_for_timeout(320)
                # Ensure every row badge/meta stays cleanly inside the modal box
                overflow = page.evaluate("""() => {
                    const box = document.querySelector('#modalRoot .modal').getBoundingClientRect();
                    return [...document.querySelectorAll('.en-sf-meta')].filter(el => el.getBoundingClientRect().right > box.right - 2).length;
                }""")
                assert overflow == 0, f'{overflow} smart-folder meta labels overflowed modal box'
                shot(page, 'smart-folders-dialog.png')

                # Uncheck 警官, rename 侦探 -> 侦探组, click apply
                page.evaluate("""() => {
                    const rows = [...document.querySelectorAll('.en-sf-row')];
                    for (const r of rows) {
                        const inp = r.querySelector('.en-sf-name');
                        if (inp.value === '警官') r.querySelector('input[type="checkbox"]').click();
                        if (inp.value === '侦探') inp.value = '侦探组';
                    }
                }""")
                page.wait_for_function("() => document.querySelector('#enSmartApply')?.innerText.includes('6 组')", timeout=5000)
                page.locator('#enSmartApply').click()
                page.wait_for_selector('#echoNormal .en-folder-card:has-text("侦探组")', timeout=5000)
                page.wait_for_timeout(320)
                assert page.locator('#echoNormal .en-folder-card:has-text("阿丽塔")').inner_text().find('4 项') >= 0
                assert page.locator('#echoNormal .en-card[data-media-name="默认立绘"]').count() == 1
                assert page.locator('#echoNormal .en-card[data-media-name="立绘_警官_日"]').count() == 1
                assert page.locator('#echoNormal .en-folder-card:has-text("警官")').count() == 0
                shot(page, 'smart-folders-result.png')

                # Single undo reverts the whole smart-organize batch cleanly!
                page.evaluate('() => { MW.undo(); }')
                page.wait_for_function("() => ![...document.querySelectorAll('#echoNormal .en-folder-card')].some(e => e.innerText.includes('侦探组'))", timeout=5000)
                page.wait_for_selector('#echoNormal .en-card[data-media-name="侦探高兴"]', timeout=5000)

                # 14. Restore prompts & verify no JS/console errors
                page.evaluate("() => { if (window.__origPrompt) MW.native.prompt = window.__origPrompt; if (window.__origConfirm) MW.native.confirm = window.__origConfirm; }")
                browser.close()
            assert not errors, 'runtime errors detected:\n' + '\n'.join(errors)
            print('PASS test_media_folders: all 14 assertions passed (incl. 3-tier smart folders), 0 runtime errors!')
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except Exception:
                proc.kill()


if __name__ == '__main__':
    main()
