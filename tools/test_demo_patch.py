"""离线验证 Demo 发布脚本。--fixture 同时为 Rust 更新器提供真实的跨语言输入。"""
from pathlib import Path
from unittest.mock import patch
import argparse
import json
import io
import os
import sys
import tempfile
import zipfile

import demo_patch as dp
import release_update as release


def fixture(work):
    art, dist, live = work / 'art', work / 'dist', work / 'live'
    (art / 'frontend/assets').mkdir(parents=True)
    for name in (dp.EXE, *dp.TOOLS, dp.WASM, 'frontend/index.html', 'frontend/历史.css'):
        (art / name).write_bytes(('base-' + name).encode())
    (art / 'projects').mkdir()
    (art / 'projects/private.emprojects').write_bytes(b'private')
    (art / 'settings.json').write_bytes(b'private')
    (art / 'MoWorkshop-single-file.exe').write_bytes(b'not for demo')

    def make(v, prev):
        files = dp.build_release(art, dist, v, '中文更新摘要', prev, 'native-1')
        assert files[-1].name == dp.MANIFEST
        manifest = json.loads(files[-1].read_text('utf-8'))
        assert all(i['kind'] in ('portable', 'patch') for i in manifest['assets'])
        for p in files[:-1]:
            asset = next(i for i in manifest['assets'] if i['name'] == p.name)
            assert dp.sha256(p) == asset['sha256'] and p.stat().st_size == asset['size']
        return manifest, files

    base, first = make('0.2.1', {'version': '0.2.0', 'assets': []})
    assert len(first) == 2 and base['revision'] == 0
    with zipfile.ZipFile(first[0]) as z:
        assert set(z.namelist()) == set(base['files']) | {dp.STATE}
        assert not any('private' in f or 'single-file' in f or 'settings' in f for f in z.namelist())
        z.extractall(live)
    # 旧版更新器只会复制 frontend、主程序和配套工具。
    assert dp.STATE.startswith('frontend/') and dp.inventory(live) == base['files']
    assert json.loads((live / dp.STATE).read_text('utf-8'))['files'] == base['files']
    (live / dp.EXE).rename(live / '摸工坊.exe')
    (live / 'projects').mkdir()
    (live / 'projects/第一集.emprojects').write_bytes(b'my work')
    (live / 'settings.json').write_bytes(b'my settings')
    (live / 'frontend/local.txt').write_bytes(b'my own file')
    (art / 'frontend/index.html').write_bytes(b'updated')
    (art / 'frontend/历史.css').unlink()
    with patch.object(dp, 'ROOT', art), patch.object(dp.urllib.request, 'urlopen', return_value=first[0].open('rb')):
        assert not dp.prepare(work / 'other', base, 'native-2')
        assert dp.prepare(work / 'reuse', base, 'native-1')
        assert (work / 'reuse/frontend/index.html').read_bytes() == b'updated'
        assert (work / 'reuse' / dp.EXE).read_bytes() == (art / dp.EXE).read_bytes()
    hot, second = make('0.2.1', base)
    assert hot['revision'] == 1
    with zipfile.ZipFile(second[1]) as z:
        assert z.namelist() == ['frontend/index.html']
    # 在继续生成 r2 之前把 r1 清单固化成 hot.json：后面 make() 会原地覆盖 dist/update-manifest.json
    (work / 'hot.json').write_bytes(second[-1].read_bytes())
    assert not dp.build_release(art, dist, '0.2.1', '', hot, 'native-1')
    # 沿用的历史补丁必须改写为补丁仓库地址并丢弃主仓库 api_id（更名前旧地址会被更新器白名单拒绝）
    stale = json.loads(json.dumps(hot))
    stale['assets'].append(dict(kind='patch', name='MoWorkshop-patch-x.zip', size=1, sha256='0' * 64, api_id=9,
                                url='https://github.com/118coder/echo-workshop-m/releases/download/v0.2.1/MoWorkshop-patch-x.zip',
                                base='0.2.1-r0', target='0.2.1-r1'))
    (art / dp.EXE).write_bytes(b'again-exe')
    r2, _ = make('0.2.1', stale)
    carried = next(a for a in r2['assets'] if a['name'] == 'MoWorkshop-patch-x.zip')
    assert 'api_id' not in carried
    assert carried['url'] == f'https://github.com/{dp.PATCH_REPO}/releases/download/patch-0.2.1-r0-to-0.2.1-r1/MoWorkshop-patch-x.zip'
    assert r2['revision'] == 2
    (art / dp.EXE).write_bytes(b'updated-exe')
    (art / 'frontend/新增.js').write_bytes(b'new')
    final, third = make('0.2.2', hot)
    assert len(final['assets']) == 3 and final['revision'] == 0
    with zipfile.ZipFile(third[1]) as z:
        assert set(z.namelist()) == {dp.EXE, 'frontend/新增.js'}
    assert sum(a['size'] for a in final['assets'][1:]) < final['assets'][0]['size']
    assert not list(dist.glob('*single*'))
    # 验证补丁仓库 URL 与最近 10 次保留上限
    assert dp.KEEP == 10
    assert dp.PATCH_REPO == '118coder/TRPG-Replay-Generator-M-patches'
    assert dp.REPO == '118coder/TRPG-Replay-Generator-M'
    print('PASS 旧清单过渡、复用、热补丁、相同内容跳过、跨版本、工程排除')


def check_publish(root):
    """只模拟 GitHub，确认清单最后上线，失败时旧文件仍可用。"""
    file = root / 'dist' / dp.MANIFEST
    old = dict(name=file.name, id=11)
    new = dict(size=file.stat().st_size, id=12, digest='sha256:' + dp.sha256(file))
    def response():
        return io.BytesIO(json.dumps(new).encode())
    with patch.object(release, 'api', side_effect=[[old], {}, RuntimeError('rename'), {}]) as api, \
            patch.object(release.urllib.request, 'urlopen', return_value=response()):
        try:
            release.upload_asset(1, file, 'test', [])
        except RuntimeError as e:
            assert str(e) == 'rename'
        else:
            raise AssertionError('应拒绝失败的切换')
        assert api.call_args.args[-1] == {'name': file.name} and api.call_args.args[0].endswith('/11')
        assert all('DELETE' not in c.args for c in api.call_args_list)
    with patch.object(release, 'api', side_effect=[[old], {}, {}, {}]) as api, \
            patch.object(release.urllib.request, 'urlopen', return_value=response()):
        retired = []
        assert release.upload_asset(1, file, 'test', retired)['id'] == 12
        assert len(retired) == 1 and retired[0].endswith('/11')
        assert all('DELETE' not in c.args for c in api.call_args_list)
    conf = root / 'test-conf.json'
    conf.write_text('{"version":"0.2.1"}', 'utf-8')
    argv = ['publish', '--conf', str(conf), '--artifacts-dir', str(root / 'art'),
            '--dist-dir', str(root / 'publish'), '--previous', str(root / 'hot.json')]
    sent = []
    def send(rid, path, token, retired):
        sent.append(path.name)
        if path.name.endswith('-portable.zip'):
            retired.append('/old-bundle')
        return dict(id=100 + len(sent))
    with patch.dict(os.environ, {'GITHUB_TOKEN': 'offline-test'}), patch.object(sys, 'argv', argv), \
            patch.object(release, 'ensure_release', return_value=dict(id=1, draft=True, html_url='offline')), \
            patch.object(release, 'upload_asset', side_effect=send), patch.object(release, 'api') as api, \
            patch.object(release.urllib.request, 'urlopen', side_effect=AssertionError('no network')):
        assert release.main() == 0
        assert len(sent) == 3 and sent[-1] == dp.MANIFEST and 'patch-' in sent[1]
        published = json.loads((root / 'publish' / dp.MANIFEST).read_text('utf-8'))
        assert published['assets'][0]['api_id'] == 101 and published['assets'][-1]['api_id'] == 102
        assert api.call_args_list[0].args[-1]['draft'] is False
        assert api.call_args.args == ('/old-bundle', 'offline-test', 'DELETE')
        api.reset_mock()
        def fail_manifest(rid, path, token, retired):
            if path.name == dp.MANIFEST:
                raise RuntimeError('manifest failed')
            return send(rid, path, token, retired)
        with patch.object(release, 'upload_asset', side_effect=fail_manifest):
            try:
                release.main()
            except RuntimeError as error:
                assert str(error) == 'manifest failed'
            else:
                raise AssertionError('清单上传失败应中止发布')
        api.assert_not_called()
    # 主仓库兜底清单：补丁地址改写后才回写；已规范或无写权限时不上传
    import publish_hot_patch as php
    main = dict(version='0.2.1', revision=13, files={}, native='n', notes='', assets=[
        dict(kind='portable', name='MoWorkshop-0.2.1-portable.zip', url='https://github.com/118coder/TRPG-Replay-Generator-M/releases/download/v0.2.1/MoWorkshop-0.2.1-portable.zip'),
        dict(kind='patch', name='MoWorkshop-patch-0.2.1-r3-to-0.2.1-r4.zip', url='https://github.com/118coder/moworkshop-tauri/releases/download/v0.2.1/MoWorkshop-patch-0.2.1-r3-to-0.2.1-r4.zip', api_id=979480095, base='0.2.1-r3', target='0.2.1-r4'),
    ])
    assert php.normalize_main_manifest(php.normalize_main_manifest(main)) == php.normalize_main_manifest(main)
    with patch.object(php, 'upload_release_asset') as upload:
        assert php.refresh_main_manifest(dict(id=7), main, 'gh', root) and upload.call_count == 1
        assert upload.call_args.args[0] == dp.REPO and upload.call_args.args[1:] == (7, root / 'main' / dp.MANIFEST, 'gh')
        written = json.loads((root / 'main' / dp.MANIFEST).read_text('utf-8'))
        assert written['assets'][0] == main['assets'][0]
        assert 'api_id' not in written['assets'][1] and written['assets'][1]['url'].startswith(f'https://github.com/{dp.PATCH_REPO}/')
        assert not php.refresh_main_manifest(dict(id=7), written, 'gh', root) and upload.call_count == 1
        assert not php.refresh_main_manifest(dict(id=7), main, '', root) and upload.call_count == 1
        assert php.refresh_main_manifest(dict(id=7), main, '', root, True) and upload.call_count == 1
    print('PASS 主仓库兜底清单补丁地址归一与回写条件')
    print('PASS 模拟发布、清单顺序、临时文件切换及失败还原')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--fixture', type=Path)
    args = parser.parse_args()
    if args.fixture:
        fixture(args.fixture)
        return
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        fixture(root)
        guide = root / 'art/frontend/guide/zh-CN'
        guide.mkdir(parents=True)
        for tag, text in [('v0.2.0', '旧公告'), ('v0.2.1', ' '), ('v0.2.1', '新公告')]:
            log = dict(latestVersion=tag, versions=[dict(version=tag, summary=text)])
            (guide / 'changelog.json').write_text(json.dumps(log), 'utf-8')
            try:
                result = release.announcement_summary(root / 'art/frontend', '0.2.1')
            except ValueError:
                assert text != '新公告'
            else:
                assert result == '新公告'
        check_publish(root)
    print('PASS 更新摘要校验')


if __name__ == '__main__':
    main()
