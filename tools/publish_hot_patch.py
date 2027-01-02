#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""回声工坊：M · 热更新补丁仓库同步与裁剪工具。

职责：
1. 读取主仓库（118coder/TRPG-Replay-Generator-M）最新已发布 Release 的 update-manifest.json。
2. 将增量热补丁同步/发布到独立公开补丁仓库（118coder/TRPG-Replay-Generator-M-patches），每个补丁独立一个 Release：
   tag_name = patch-<base>-to-<target>
   附带该补丁 ZIP 与最新的 update-manifest.json。
3. 严格裁剪：仅保留最近 10 次补丁 Release 与对应 Git Tag，超出自动删除旧 Release 与 Tag。
4. 自动更新补丁仓库 main 分支的 update-manifest.json 与 README.md（补丁索引表）。
5. 主仓库 Release 上的 update-manifest.json 是更新器的兜底来源：其中补丁地址若仍是更名前旧地址，
   用主仓库令牌（GITHUB_TOKEN）改写为补丁仓库地址后回写；已规范时不做任何写操作。

用法：
  py -3 -B tools/publish_hot_patch.py --sync
  py -3 -B tools/publish_hot_patch.py --build-from-release --work .build-tmp/hot-patch
"""
import argparse
import base64
import json
import os
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request
import zipfile
from datetime import datetime, timezone
from pathlib import Path

from demo_patch import KEEP, MANIFEST, PATCH_REPO, REPO, build_id, pack, patch_repo_asset, sha256

try:
    sys.stdout.reconfigure(encoding='utf-8')
    sys.stderr.reconfigure(encoding='utf-8')
except Exception:
    pass

API = 'https://api.github.com'
UPLOADS = 'https://uploads.github.com'
RAW = 'https://raw.githubusercontent.com'


def token():
    for key in ('PATCH_REPO_TOKEN', 'GITHUB_TOKEN', 'GH_TOKEN', 'GITHUB_API_TOKEN'):
        v = os.environ.get(key, '').strip()
        if v:
            return v
    return ''


def main_token():
    """回写主仓库清单只能用主仓库自己的写权限令牌（PATCH_REPO_TOKEN 仅授权补丁仓库）。"""
    for key in ('GITHUB_TOKEN', 'GH_TOKEN', 'GITHUB_API_TOKEN'):
        v = os.environ.get(key, '').strip()
        if v:
            return v
    return ''


def normalize_main_manifest(main_manifest):
    """主仓库清单是更新器的兜底来源，补丁地址同样要过更新器白名单：统一改写为补丁仓库地址。"""
    return dict(main_manifest, assets=[
        patch_repo_asset(a) if a.get('kind') == 'patch' else a for a in main_manifest.get('assets', [])
    ])


def refresh_main_manifest(main_rel, main_manifest, tok, work_dir, dry_run=False):
    fixed = normalize_main_manifest(main_manifest)
    if fixed == main_manifest:
        return False
    if dry_run:
        print('[DRY-RUN] 主仓库清单存在旧补丁地址，将改写为补丁仓库地址。')
        return True
    if not tok:
        print('缺少主仓库写权限令牌（GITHUB_TOKEN），跳过主仓库清单刷新。')
        return False
    out_dir = work_dir / 'main'
    out_dir.mkdir(parents=True, exist_ok=True)
    path = out_dir / MANIFEST
    path.write_bytes((json.dumps(fixed, ensure_ascii=False, separators=(',', ':')) + '\n').encode('utf-8'))
    upload_release_asset(REPO, main_rel['id'], path, tok)
    print(f'已刷新主仓库清单的补丁地址：{build_id(fixed)}')
    return True


def api(path, tok='', method='GET', body=None, accept='application/vnd.github+json', raw=False):
    headers = {
        'Accept': accept,
        'User-Agent': 'TRPG-Replay-Generator-M-patch-publisher',
    }
    if tok:
        headers['Authorization'] = 'token ' + tok
    data = None
    if body is not None:
        data = body if raw else json.dumps(body).encode('utf-8')
        headers['Content-Type'] = 'application/json'
    req = urllib.request.Request(API + path, data=data, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            payload = r.read()
            if raw:
                return payload
            return json.loads(payload) if payload else {}
    except urllib.error.HTTPError as e:
        detail = e.read().decode('utf-8', 'ignore')[:400]
        raise RuntimeError(f'HTTP {e.code} {method} {path}: {detail}')


def download_url(url, dst: Path, tok=''):
    headers = {'User-Agent': 'TRPG-Replay-Generator-M-patch-publisher'}
    if tok and url.startswith(API):
        headers['Authorization'] = 'token ' + tok
        headers['Accept'] = 'application/octet-stream'
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=300) as src, dst.open('wb') as out:
        while True:
            chunk = src.read(1 << 20)
            if not chunk:
                break
            out.write(chunk)


def fetch_json_from_release(repo, tag, asset_name, tok=''):
    path = f'/repos/{repo}/releases/latest' if tag == 'latest' else f'/repos/{repo}/releases/tags/{tag}'
    rel = api(path, tok)
    entry = next((a for a in rel.get('assets', []) if a.get('name') == asset_name), None)
    if not entry:
        return rel, None
    data = api(f'/repos/{repo}/releases/assets/{entry["id"]}', tok, accept='application/octet-stream', raw=True)
    return rel, json.loads(data.decode('utf-8'))


def fetch_patch_manifest(tok=''):
    try:
        raw = urllib.request.urlopen(
            urllib.request.Request(
                f'{RAW}/{PATCH_REPO}/main/{MANIFEST}',
                headers={'User-Agent': 'TRPG-Replay-Generator-M-patch-publisher', 'Cache-Control': 'no-cache'},
            ),
            timeout=30,
        ).read()
        return json.loads(raw.decode('utf-8'))
    except Exception:
        pass
    try:
        _, m = fetch_json_from_release(PATCH_REPO, 'latest', MANIFEST, tok)
        return m or {}
    except RuntimeError as e:
        if 'HTTP 404' in str(e):
            return {}
        raise


def patch_tag(base, target):
    return f'patch-{base}-to-{target}'


def format_size(size):
    if size >= 1024 * 1024:
        return f'{size / 1024 / 1024:.2f} MB'
    return f'{max(1, round(size / 1024))} KB'


def ensure_patch_release(tag, base, target, notes, tok):
    try:
        return api(f'/repos/{PATCH_REPO}/releases/tags/{tag}', tok)
    except RuntimeError as e:
        if 'HTTP 404' not in str(e):
            raise
    body = (
        f'## 回声工坊：M 热更新补丁\n\n'
        f'- 补丁路径：`{base}` → `{target}`\n'
        f'- 更新摘要：{notes or "增量热更新补丁"}\n\n'
        f'> 请勿手动解压补丁到程序目录。打开软件「设置 → 关于 → 检查更新」即可自动校验并应用。\n'
        f'> 本仓库仅保留最近 **{KEEP}** 次补丁，历史补丁将自动清理。\n'
    )
    return api(f'/repos/{PATCH_REPO}/releases', tok, 'POST', {
        'tag_name': tag,
        'name': f'补丁 {base} → {target}',
        'body': body,
        'draft': True,
        'prerelease': False,
    })


def upload_release_asset(repo, release_id, path: Path, tok):
    assets = api(f'/repos/{repo}/releases/{release_id}/assets?per_page=100', tok)
    old = next((a for a in assets if a.get('name') == path.name), None)
    digest = 'sha256:' + sha256(path)
    if old and old.get('digest') == digest:
        return old
    if old:
        api(f'/repos/{repo}/releases/assets/{old["id"]}', tok, 'DELETE')
    url = f'{UPLOADS}/repos/{repo}/releases/{release_id}/assets?name={urllib.parse.quote(path.name)}'
    req = urllib.request.Request(url, data=path.read_bytes(), method='POST', headers={
        'Authorization': 'token ' + tok,
        'Accept': 'application/vnd.github+json',
        'User-Agent': 'TRPG-Replay-Generator-M-patch-publisher',
        'Content-Type': 'application/octet-stream',
    })
    with urllib.request.urlopen(req, timeout=300) as r:
        res = json.loads(r.read())
    if res['size'] != path.stat().st_size:
        raise RuntimeError(f'补丁上传大小校验失败：{path.name}')
    return res


def prune_patch_releases(tok, keep=KEEP):
    """仅保留最近 keep 个补丁 Release 及其对应 Git Tag，超出自动删除。"""
    rels = []
    page = 1
    while True:
        batch = api(f'/repos/{PATCH_REPO}/releases?per_page=100&page={page}', tok)
        rels.extend(batch)
        if len(batch) < 100:
            break
        page += 1
    published = [r for r in rels if not r.get('draft')]
    published.sort(key=lambda r: (r.get('published_at') or r.get('created_at') or '', r.get('id', 0)), reverse=True)
    kept = published[:keep]
    removed = published[keep:]
    for r in removed:
        tag = r.get('tag_name')
        print(f'裁剪旧补丁 Release: {tag}')
        api(f'/repos/{PATCH_REPO}/releases/{r["id"]}', tok, 'DELETE')
        if tag:
            try:
                api(f'/repos/{PATCH_REPO}/git/refs/tags/{urllib.parse.quote(tag, safe="")}', tok, 'DELETE')
            except RuntimeError as e:
                if 'HTTP 404' not in str(e):
                    print(f'  警告：删除标签 {tag} 失败: {e}')
    return kept, removed


def render_patch_readme(manifest):
    now = datetime.now(timezone.utc).strftime('%Y-%m-%d %H:%M UTC')
    ver = manifest.get('version', '-')
    rev = manifest.get('revision', 0)
    patches = [a for a in manifest.get('assets', []) if a.get('kind') == 'patch']
    portable = next((a for a in manifest.get('assets', []) if a.get('kind') == 'portable'), None)
    rows = []
    for a in reversed(patches):
        base = a.get('base', '-')
        target = a.get('target', '-')
        name = a.get('name', '-')
        url = a.get('url', '#')
        size = format_size(a.get('size', 0))
        sha = (a.get('sha256', '')[:12] + '…') if a.get('sha256') else '-'
        rows.append(f'| `{base}` → `{target}` | [`{name}`]({url}) | {size} | `{sha}` |')
    table = '\n'.join(rows) if rows else '| 暂无补丁 | - | - | - |'
    portable_line = f'[{portable["name"]}]({portable["url"]})（{format_size(portable.get("size", 0))}）' if portable else f'[主仓库 Releases](https://github.com/{REPO}/releases/latest)'
    return f'''# 回声工坊：M · 热更新补丁仓库

本仓库专门用于分发 **[回声工坊：M（TRPG-Replay-Generator-M）](https://github.com/{REPO})** 的增量热更新补丁，由主仓库在每次发版后 **3 小时内自动编译并推送**。

> **保留策略**：本仓库**仅保留最近 {KEEP} 次补丁**，超过 {KEEP} 次的历史补丁 Release 与 Tag 会自动清理。

## 当前状态

- 最新版本：**`{ver}`**（补丁修订 `r{rev}`）
- 最新摘要：{manifest.get('notes', '') or '—'}
- 完整便携包（回退源）：{portable_line}
- 更新清单：[`update-manifest.json`](https://raw.githubusercontent.com/{PATCH_REPO}/main/{MANIFEST})
- 最近同步：{now}

## 当前保留的补丁（最多 {KEEP} 个）

| 路径 | 补丁文件 | 大小 | SHA-256 |
| --- | --- | ---: | --- |
{table}

## 使用说明

- 请勿手动下载补丁解压覆盖程序目录。
- 请在软件内打开 **「设置 → 关于 → 检查更新」**，客户端会自动校验本地版本并选择最小更新路径。
- 如果错过太多补丁或完整包更小，软件会自动回退至主仓库下载完整便携包。
'''


def put_repo_file(repo, path, content_bytes, message, tok):
    api_path = f'/repos/{repo}/contents/{path}'
    sha = None
    try:
        cur = api(api_path, tok)
        sha = cur.get('sha')
        if base64.b64decode(cur.get('content', '')) == content_bytes:
            return False
    except RuntimeError as e:
        if 'HTTP 404' not in str(e):
            raise
    body = {
        'message': message,
        'content': base64.b64encode(content_bytes).decode('ascii'),
        'branch': 'main',
    }
    if sha:
        body['sha'] = sha
    api(api_path, tok, 'PUT', body)
    return True


def sync_from_main(tok, work_dir: Path, dry_run=False):
    """同步主仓库最新发布中的补丁；若主仓库有新修订但未附带对应补丁，则自动下载便携包做差分补丁。"""
    main_rel, main_manifest = fetch_json_from_release(REPO, 'latest', MANIFEST, tok)
    if not main_manifest:
        print('主仓库最新 Release 缺少 update-manifest.json，跳过。')
        return 0
    existing = fetch_patch_manifest(tok)
    refresh_main_manifest(main_rel, main_manifest, main_token(), work_dir, dry_run)
    main_state = (main_manifest.get('version'), int(main_manifest.get('revision', 0)), main_manifest.get('files', {}))
    cur_state = (existing.get('version'), int(existing.get('revision', 0)), existing.get('files', {}))
    if existing and main_state[0] == cur_state[0] and main_state[1] == cur_state[1] and main_state[2] == cur_state[2]:
        print(f'补丁仓库已是最新状态：{build_id(existing)}')
        return 0

    work_dir.mkdir(parents=True, exist_ok=True)
    main_assets = main_manifest.get('assets', [])
    portable = next((a for a in main_assets if a.get('kind') == 'portable'), None)
    if not portable:
        raise RuntimeError('主仓库清单缺少 portable 资产')
    # 确保 portable URL 指向当前主仓库
    portable_out = dict(portable)
    portable_out['url'] = f'https://github.com/{REPO}/releases/download/v{main_manifest["version"]}/{portable["name"]}'

    # 收集并排序所有可用补丁（保留最近 KEEP 个）
    main_patches = [a for a in main_assets if a.get('kind') == 'patch']
    existing_patches = [a for a in existing.get('assets', []) if a.get('kind') == 'patch']
    by_pair = {(a.get('base'), a.get('target')): a for a in existing_patches}

    # 若主仓库自带补丁且尚未入补丁仓，逐个镜像进补丁仓
    remote_main_assets = {a['name']: a for a in main_rel.get('assets', [])}
    mirrored = []
    for p in main_patches[-KEEP:]:
        pair = (p.get('base'), p.get('target'))
        tag = patch_tag(pair[0], pair[1])
        if pair in by_pair and by_pair[pair].get('sha256') == p.get('sha256'):
            continue
        src_asset = remote_main_assets.get(p['name'])
        if not src_asset:
            continue
        local = work_dir / p['name']
        print(f'下载主仓库补丁：{p["name"]}')
        download_url(src_asset['url'], local, tok)
        if sha256(local) != p['sha256']:
            raise RuntimeError(f'补丁校验失败：{p["name"]}')
        entry = dict(p)
        entry['url'] = f'https://github.com/{PATCH_REPO}/releases/download/{tag}/{p["name"]}'
        entry.pop('api_id', None)
        mirrored.append((tag, local, entry))

    # 如果没有任何现成补丁能连接到当前主版本且存在上一份完整文件清单，则自动做一次差分补丁
    target_id = build_id(main_manifest)
    have_target = any(e.get('target') == target_id for _, _, e in mirrored) or any(
        a.get('target') == target_id for a in by_pair.values()
    )
    if existing.get('files') and not have_target:
        old_files = existing['files']
        new_files = main_manifest.get('files', {})
        changed = [name for name, digest in new_files.items() if old_files.get(name) != digest]
        if changed:
            base_id = build_id(existing)
            patch_name = f'MoWorkshop-patch-{base_id}-to-{target_id}.zip'
            remote_portable = remote_main_assets.get(portable['name'])
            if not remote_portable:
                raise RuntimeError('找不到主仓库便携包资产用于计算差分')
            port_zip = work_dir / portable['name']
            print(f'生成差分补丁 {base_id} → {target_id}（变更 {len(changed)} 个文件）')
            download_url(remote_portable['url'], port_zip, tok)
            if sha256(port_zip) != portable['sha256']:
                raise RuntimeError('主仓库便携包校验失败')
            extract_dir = work_dir / 'portable-root'
            with zipfile.ZipFile(port_zip) as z:
                z.extractall(extract_dir)
            patch_path = pack(work_dir / patch_name, extract_dir, changed)
            tag = patch_tag(base_id, target_id)
            if patch_path.stat().st_size < portable['size']:
                entry = dict(
                    kind='patch',
                    name=patch_name,
                    size=patch_path.stat().st_size,
                    sha256=sha256(patch_path),
                    url=f'https://github.com/{PATCH_REPO}/releases/download/{tag}/{patch_name}',
                    base=base_id,
                    target=target_id,
                )
                mirrored.append((tag, patch_path, entry))
            else:
                print('差分补丁体积不小于完整包，跳过补丁生成。')

    # 按时间顺序合并补丁列表并严格保留最近 KEEP 个，同时统一归一为当前补丁仓库 URL
    final_patches = []
    seen = set()
    for a in [*existing_patches, *(e for _, _, e in mirrored)]:
        pair = (a.get('base'), a.get('target'))
        tag = patch_tag(pair[0], pair[1])
        norm = dict(a)
        norm['url'] = f'https://github.com/{PATCH_REPO}/releases/download/{tag}/{a["name"]}'
        if pair in seen:
            final_patches = [norm if (x.get('base'), x.get('target')) == pair else x for x in final_patches]
        else:
            final_patches.append(norm)
            seen.add(pair)
    final_patches = final_patches[-KEEP:]

    new_manifest = dict(
        version=main_manifest['version'],
        revision=main_manifest.get('revision', 0),
        files=main_manifest.get('files', {}),
        native=main_manifest.get('native', ''),
        notes=main_manifest.get('notes', ''),
        patchRepo=PATCH_REPO,
        keepPatches=KEEP,
        assets=[portable_out, *final_patches],
    )
    manifest_path = work_dir / MANIFEST
    manifest_bytes = (json.dumps(new_manifest, ensure_ascii=False, separators=(',', ':')) + '\n').encode('utf-8')
    manifest_path.write_bytes(manifest_bytes)

    if dry_run:
        print(f'[DRY-RUN] 将发布 {len(mirrored)} 个补丁，最终保留 {len(final_patches)} 个补丁。')
        return 0

    for idx, (tag, local, entry) in enumerate(mirrored):
        rel = ensure_patch_release(tag, entry['base'], entry['target'], new_manifest['notes'], tok)
        remote = upload_release_asset(PATCH_REPO, rel['id'], local, tok)
        entry['api_id'] = remote['id']
        # 仅最新补丁或最终状态写入清单，确保 latest 始终指向最新可用 manifest
        if idx == len(mirrored) - 1:
            manifest_bytes = (json.dumps(new_manifest, ensure_ascii=False, separators=(',', ':')) + '\n').encode('utf-8')
            manifest_path.write_bytes(manifest_bytes)
            upload_release_asset(PATCH_REPO, rel['id'], manifest_path, tok)
        if rel.get('draft'):
            api(f'/repos/{PATCH_REPO}/releases/{rel["id"]}', tok, 'PATCH', {'draft': False, 'make_latest': 'true'})
        print(f'已发布补丁 Release：{tag}')

    # 同步最新 Release 上附带的 update-manifest.json（确保 PATCH_API/latest 与 main 分支一致）
    if not mirrored:
        latest_rel = api(f'/repos/{PATCH_REPO}/releases/latest', tok)
        upload_release_asset(PATCH_REPO, latest_rel['id'], manifest_path, tok)
    put_repo_file(
        PATCH_REPO,
        MANIFEST,
        manifest_bytes,
        f'chore: update manifest for {build_id(new_manifest)} (keep latest {KEEP} patches)',
        tok,
    )
    readme = render_patch_readme(new_manifest).encode('utf-8')
    put_repo_file(
        PATCH_REPO,
        'README.md',
        readme,
        f'docs: update patch index for {build_id(new_manifest)}',
        tok,
    )
    kept, removed = prune_patch_releases(tok, KEEP)
    print(f'完成同步：当前补丁仓库保留 {len(kept)} 个 Release，清理 {len(removed)} 个旧 Release。')
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--sync', action='store_true', help='从主仓库最新 Release 同步并生成增量补丁到补丁仓库')
    ap.add_argument('--work', type=Path, default=None, help='临时工作目录')
    ap.add_argument('--dry-run', action='store_true')
    args = ap.parse_args()
    tok = token()
    if not args.dry_run and not tok:
        raise RuntimeError('缺少 PATCH_REPO_TOKEN / GITHUB_TOKEN')
    if not args.sync:
        ap.error('请指定 --sync')
    if args.work:
        return sync_from_main(tok, args.work, args.dry_run)
    with tempfile.TemporaryDirectory(prefix='ewm-patch-') as tmp:
        return sync_from_main(tok, Path(tmp), args.dry_run)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except Exception as e:
        print(f'[FAIL] {e}', file=sys.stderr)
        sys.exit(1)
