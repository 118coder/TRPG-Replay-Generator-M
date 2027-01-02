#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Demo 便携版与按文件生成的补丁。--prepare 供 CI 复用原生程序，--dry-run 只在本机打包。"""
import argparse
import json
import os
import sys
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

from demo_patch import REPO, PATCH_REPO, MANIFEST, build_release, native_key, package_portable, prepare, sha256

# Windows CI 控制台默认 cp1252，print 中文会抛 charmap 编码错误。
try:
    sys.stdout.reconfigure(encoding='utf-8')
    sys.stderr.reconfigure(encoding='utf-8')
except Exception:
    pass

API = 'https://api.github.com'
UPLOADS = 'https://uploads.github.com'


def api(path, token, method='GET', body=None, raw=False, content_type='application/json'):
    data = None
    if body is not None:
        data = body if raw else json.dumps(body).encode('utf-8')
    req = urllib.request.Request(API + path, data=data, method=method, headers={
        'Authorization': 'token ' + token,
        'Accept': 'application/vnd.github+json',
        'User-Agent': 'moworkshop-release',
        'Content-Type': content_type,
    })
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            payload = r.read()
            return json.loads(payload) if payload else {}
    except urllib.error.HTTPError as e:
        detail = e.read().decode('utf-8', 'ignore')[:500]
        raise RuntimeError(f'HTTP {e.code} {method} {path}: {detail}')


def announcement_summary(frontend: Path, version: str) -> str:
    """默认用随包公告的中文摘要，不能把旧版公告发给新版用户。"""
    path = frontend / 'guide' / 'zh-CN' / 'changelog.json'
    log = json.loads(path.read_text(encoding='utf-8'))
    versions = log.get('versions', [])
    tag = 'v' + version
    if not versions or log.get('latestVersion') != tag or versions[0].get('version') != tag:
        raise ValueError(f'{path} 的最新公告与发行版本 {tag} 不一致')
    summary = versions[0].get('summary', '').strip()
    if not summary:
        raise ValueError(f'{tag} 缺少更新公告摘要')
    return summary


def ensure_release(tag: str, version: str, token: str, notes: str) -> dict:
    """标签存在则复用，否则创建。"""
    try:
        return api(f'/repos/{REPO}/releases/tags/{tag}', token)
    except RuntimeError as error:
        if not str(error).startswith("HTTP 404 "):
            raise
    return api(f'/repos/{REPO}/releases', token, 'POST', {
        'tag_name': tag,
        'name': f'回声工坊：M {version}',
        'body': (
            f'## 回声工坊：M {version}\n\n{notes}\n\n'
            f'- 首次使用请完整解压 portable.zip，双击 `MoWorkshop-portable.exe`。\n'
            f'- 后续可在「设置 → 关于 → 检查更新」检查更新，补丁由程序自动选择，请勿手动解压覆盖。\n'
            f'- 热更新补丁仓库：https://github.com/{PATCH_REPO}（仅保留最近 10 次补丁）。'
        ),
        'draft': True,
        'prerelease': False,
    })


def upload_asset(release_id: int, path: Path, token: str, retired: list) -> dict:
    """先传临时文件并核验，再切换公开文件名。上传中断时保留原件。"""
    prefix = f'/repos/{REPO}/releases'
    page = 1
    while True:
        assets = api(f'{prefix}/{release_id}/assets?per_page=100&page={page}', token)
        old = next((a for a in assets if a.get('name') == path.name), None)
        if old or len(assets) < 100:
            break
        page += 1
    digest = 'sha256:' + sha256(path)
    if old and old.get('digest') == digest:
        return old
    name = f'pending-{uuid.uuid4().hex}-{path.name}' if old else path.name
    url = f'{UPLOADS}{prefix}/{release_id}/assets?name={urllib.parse.quote(name)}'
    req = urllib.request.Request(url, data=path.read_bytes(), method='POST', headers={
        'Authorization': 'token ' + token,
        'Accept': 'application/vnd.github+json',
        'User-Agent': 'moworkshop-release',
        'Content-Type': 'application/octet-stream',
    })
    with urllib.request.urlopen(req, timeout=300) as r:
        new = json.loads(r.read())
    if new['size'] != path.stat().st_size or (new.get('digest') and new['digest'] != digest):
        raise RuntimeError(f'上传校验失败 {path.name}')
    if not old:
        return new
    old_path = f"{prefix}/assets/{old['id']}"
    api(old_path, token, 'PATCH', {'name': f"previous-{old['id']}-{path.name}"})
    try:
        api(f"{prefix}/assets/{new['id']}", token, 'PATCH', {'name': path.name})
    except Exception:
        api(old_path, token, 'PATCH', {'name': path.name})
        raise
    # 上一份清单按资产 ID 引用旧包，必须等新清单成功发布后才能回收。
    retired.append(old_path)
    return new


def previous_release(token):
    try:
        release = api(f'/repos/{REPO}/releases/latest', token)
    except RuntimeError as error:
        if str(error).startswith('HTTP 404 '):
            return {}
        raise
    tag = release['tag_name']
    entry = next((a for a in release['assets'] if a['name'] == MANIFEST), None)
    if not entry:
        raise RuntimeError('当前发行版缺少更新清单，请核对上次发布')
    req = urllib.request.Request(f"{API}/repos/{REPO}/releases/assets/{entry['id']}",
                                 headers={'Accept': 'application/octet-stream'})
    with urllib.request.urlopen(req, timeout=60) as response:
        previous = json.load(response)
    if 'v' + previous['version'] != tag:
        raise ValueError('上一版的标签和更新清单不一致')
    return previous


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--artifacts-dir', type=Path, required=True)
    ap.add_argument('--dist-dir', type=Path, default=Path('dist'))
    ap.add_argument('--conf', type=Path, default=Path('src-tauri/tauri.conf.json'))
    ap.add_argument('--notes', help='默认读取本版本更新公告摘要')
    ap.add_argument('--previous', type=Path, help='上一份更新清单')
    modes = ap.add_mutually_exclusive_group()
    modes.add_argument('--prepare', action='store_true')
    modes.add_argument('--dry-run', action='store_true')
    args = ap.parse_args()
    token = os.environ.get('GITHUB_TOKEN', '').strip()
    if not args.dry_run and not token:
        raise RuntimeError('GITHUB_TOKEN 未设置')
    if args.prepare:
        if not args.previous:
            ap.error('--prepare 需要 --previous 保存对照清单')
        previous = previous_release(token)
        args.previous.write_text(json.dumps(previous, ensure_ascii=False), 'utf-8')
        reused = prepare(args.artifacts_dir, previous, native_key())
        print('复用已校验的桌面程序和工具' if reused else '需要重新构建桌面程序')
        if os.environ.get('GITHUB_OUTPUT'):
            with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as file:
                print('reused=' + str(reused).lower(), file=file)
        return 0
    previous = (json.loads(args.previous.read_text('utf-8')) if args.previous else
                {} if args.dry_run else previous_release(token))
    version = json.loads(args.conf.read_text(encoding='utf-8'))['version']
    summary = announcement_summary(args.artifacts_dir / 'frontend', version)
    notes = args.notes or summary
    uploads = build_release(args.artifacts_dir, args.dist_dir, version, notes, previous, native_key())
    if not uploads:
        print('内容与已发布版本完全相同，跳过重复发布')
        return 0
    for p in uploads:
        print(p.name, p.stat().st_size, 'bytes')
    if args.dry_run:
        return 0
    release = ensure_release('v' + version, version, token, notes)
    manifest = uploads[-1]
    data = json.loads(manifest.read_text('utf-8'))
    retired = []
    for path in uploads[:-1]:
        remote = upload_asset(release['id'], path, token, retired)
        entry = next(a for a in data['assets'] if a['name'] == path.name)
        entry['api_id'] = remote['id']
    manifest.write_text(json.dumps(data, ensure_ascii=False, separators=(',', ':')) + '\n', 'utf-8')
    upload_asset(release['id'], manifest, token, retired)
    if release['draft']:
        api(f"/repos/{REPO}/releases/{release['id']}", token, 'PATCH', {'draft': False, 'make_latest': 'true'})
    for old_path in retired:
        api(old_path, token, 'DELETE')
    print('已发布', release['html_url'])
    return 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except Exception as e:
        print(f'[FAIL] {e}', file=sys.stderr)
        sys.exit(1)
