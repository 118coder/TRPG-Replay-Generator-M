#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""演示阶段前端热更：把最新 frontend/ 同步到演示目录，替换 frontend/ 后重启 EXE 即可生效。

两种来源：
  本地（默认）  --source local            直接用当前工作树的 frontend/，几秒完成，不联网
  云端热更包    --source cloud [--run ID]  下载 frontend-hot.yml 最新（或指定 run）的 MoWorkshop-Frontend artifact

用法：
  py -3 -B tools/demo_hot_update.py --to "E:\\demo\\摸工坊演示"
  py -3 -B tools/demo_hot_update.py --to "E:\\demo\\摸工坊演示" --source cloud

目标目录就是放着 MoWorkshop-single-file.exe 或便携版 exe 的目录；脚本只会同步该目录下的 frontend/。
便携版本就读同目录 frontend/；单文件版读到同目录 frontend/index.html 时会优先用它（无需重编 EXE）。
"""
import argparse
import json
import os
import shutil
import sys
import tempfile
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LOCAL_FRONTEND = ROOT / 'frontend'
REPO = '118coder/TRPG-Replay-Generator-M'
API = 'https://api.github.com'
WORKFLOW_PATH = '.github/workflows/frontend-hot.yml'
ARTIFACT_NAME = 'MoWorkshop-Frontend'


def token():
    for key in ('GITHUB_TOKEN', 'GH_TOKEN', 'GITHUB_API_TOKEN'):
        value = os.environ.get(key, '').strip()
        if value:
            return value
    raise SystemExit('云端热更需要环境变量 GITHUB_TOKEN（或 GH_TOKEN）')


def api_get(path, tok):
    req = urllib.request.Request(API + path, headers={
        'Authorization': 'Bearer ' + tok,
        'Accept': 'application/vnd.github+json',
        'User-Agent': 'moworkshop-demo-hot',
    })
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def find_workflow_id(tok):
    for wf in api_get(f'/repos/{REPO}/actions/workflows', tok)['workflows']:
        if wf['path'] == WORKFLOW_PATH:
            return wf['id']
    raise SystemExit('远端找不到工作流 ' + WORKFLOW_PATH + '（先把本流程合并到 tauri2）')


def download_cloud_frontend(run_id, tok, dest):
    """下载云端前端热更包并解压到 dest（目录里含 frontend/）。"""
    if not run_id:
        wf_id = find_workflow_id(tok)
        runs = api_get(f'/repos/{REPO}/actions/workflows/{wf_id}/runs?status=success&per_page=5', tok)['workflow_runs']
        if not runs:
            raise SystemExit('还没有成功的 frontend-hot.yml 运行记录，先推送一次 frontend 改动或手动 dispatch')
        run_id = runs[0]['id']
    print('云端热更 run:', run_id)
    arts = api_get(f'/repos/{REPO}/actions/runs/{run_id}/artifacts?per_page=100', tok)['artifacts']
    art = next((a for a in arts if a['name'] == ARTIFACT_NAME and not a['expired']), None)
    if not art:
        raise SystemExit(f'run {run_id} 里没有未过期的 {ARTIFACT_NAME} artifact')
    url = f'{API}/repos/{REPO}/actions/artifacts/{art["id"]}/zip'
    req = urllib.request.Request(url, headers={
        'Authorization': 'Bearer ' + tok,
        'Accept': 'application/vnd.github+json',
        'User-Agent': 'moworkshop-demo-hot',
    })
    try:
        urllib.request.build_opener(NoRedirect).open(req, timeout=30)
        raise SystemExit('意料之外的直连结果')
    except urllib.error.HTTPError as exc:
        if exc.code not in (301, 302, 303, 307, 308) or not exc.headers.get('Location'):
            raise SystemExit(f'下载热更包失败：HTTP {exc.code}')
        location = exc.headers['Location']
    dest.mkdir(parents=True, exist_ok=True)
    zpath = dest / 'frontend-hot.zip'
    with urllib.request.urlopen(location, timeout=120) as src, open(zpath, 'wb') as out:
        shutil.copyfileobj(src, out)
    print(f'已下载 frontend-hot.zip：{zpath.stat().st_size} 字节', flush=True)
    with zipfile.ZipFile(zpath) as z:
        z.extractall(dest)
    zpath.unlink(missing_ok=True)
    inner = dest / 'frontend-hot.zip'
    if not (dest / 'frontend' / 'index.html').is_file() and inner.is_file():
        # GitHub artifact 会把上传的 frontend-hot.zip 再包一层 zip，这里解开内层。
        with zipfile.ZipFile(inner) as z:
            z.extractall(dest)
        inner.unlink(missing_ok=True)
    src_dir = dest / 'frontend'
    if not (src_dir / 'index.html').is_file():
        raise SystemExit('热更包里没有 frontend/index.html')
    return src_dir


def sync_tree(src, dst, dry=False):
    """把 src 目录镜像同步到 dst：新增/改动覆盖，源里没有的旧文件删除。"""
    src = src.resolve()
    dst = dst.resolve()
    if not (src / 'index.html').is_file():
        raise SystemExit(f'源目录不是 frontend：{src}')
    copied = removed = skipped = 0
    src_files = {p.relative_to(src).as_posix(): p for p in src.rglob('*') if p.is_file()}
    if dst.exists():
        for p in sorted(dst.rglob('*')):
            if not p.is_file():
                continue
            rel = p.relative_to(dst).as_posix()
            if rel not in src_files:
                if not dry:
                    p.unlink()
                removed += 1
        for d in sorted((p for p in dst.rglob('*') if p.is_dir()), key=lambda x: len(x.parts), reverse=True):
            if not any(d.iterdir()):
                if not dry:
                    d.rmdir()
    dst.mkdir(parents=True, exist_ok=True)
    for rel, sp in src_files.items():
        dp = dst / rel
        if dp.is_file():
            st_s, st_d = sp.stat(), dp.stat()
            if st_s.st_size == st_d.st_size and int(st_s.st_mtime) == int(st_d.st_mtime):
                skipped += 1
                continue
        if not dry:
            dp.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(sp, dp)
        copied += 1
    return copied, removed, skipped


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--to', required=True, help='演示目录（放着单文件版 exe 或便携版 exe 的目录）')
    ap.add_argument('--source', choices=('local', 'cloud'), default='local')
    ap.add_argument('--run', type=int, default=None, help='--source cloud 时指定 run id；不填取最新成功的一次')
    ap.add_argument('--dry-run', action='store_true')
    args = ap.parse_args()
    target = Path(args.to).expanduser().resolve()
    if not target.is_dir():
        raise SystemExit(f'演示目录不存在：{target}')
    with tempfile.TemporaryDirectory(prefix='mw-demo-hot-', dir=str(ROOT / '.build-tmp') if (ROOT / '.build-tmp').is_dir() else None) as tmp:
        if args.source == 'cloud':
            tok = token()
            src_dir = download_cloud_frontend(args.run, tok, Path(tmp))
        else:
            src_dir = LOCAL_FRONTEND
        dst_dir = target / 'frontend'
        copied, removed, skipped = sync_tree(src_dir, dst_dir, args.dry_run)
    action = '将' if args.dry_run else '已'
    print(f'{action}同步 frontend → {dst_dir}')
    print(f'{action}更新 {copied} 个文件，{action}删除 {removed} 个旧文件，未变化 {skipped} 个')
    print('现在重启演示目录里的回声工坊：M EXE 即可看到效果（单文件版会优先读同目录 frontend/）。')


if __name__ == '__main__':
    main()
