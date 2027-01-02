"""Demo 便携版文件清单、热补丁和原生构建复用。仅打包受管文件。"""
import hashlib
import json
import os
import shutil
import tempfile
import urllib.request
import zipfile
from pathlib import Path

REPO = '118coder/TRPG-Replay-Generator-M'
PATCH_REPO = '118coder/TRPG-Replay-Generator-M-patches'
ROOT = Path(__file__).resolve().parents[1]
EXE = 'MoWorkshop-portable.exe'
TOOLS = ('ffmpeg.exe', 'ffprobe.exe', 'FFMPEG-LICENSE.txt')
WASM = 'frontend/assets/moworkshop-rules.wasm'
# 旧便携版更新器只复制程序、工具和 frontend，版本记录要随 frontend 一起迁移。
STATE = 'frontend/.mw-version.json'
MANIFEST = 'update-manifest.json'
KEEP = 10


def sha256(path):
    with open(path, 'rb') as f:
        h = hashlib.sha256()
        for chunk in iter(lambda: f.read(1 << 20), b''):
            h.update(chunk)
    return h.hexdigest()


def native_key():
    # 与前端无关的构建输入变更时，必须重编。WASM 由 Rust 源码生成，复用时沿用同一产物。
    names = ['Cargo.toml', 'Cargo.lock', 'tools/fetch_ffmpeg.py', 'tools/build_rules.py',
             '.github/workflows/build-tauri.yml']
    for folder in ('src-tauri', 'crates'):
        for directory, dirs, filenames in os.walk(ROOT / folder):
            dirs[:] = [d for d in dirs if d not in ('target', 'resources', 'gen', '__pycache__')]
            names.extend((Path(directory) / f).relative_to(ROOT).as_posix() for f in filenames)
    h = hashlib.sha256()
    for name in sorted(names):
        h.update(name.encode() + b'\0' + sha256(ROOT / name).encode())
    return h.hexdigest()


def inventory(art):
    # Windows 的临时目录可能含 RUNNER~1 等短名。先统一根目录，再逐项检查链接。
    art = art.resolve(strict=True)
    paths = [EXE, *TOOLS[:2]]
    for name in paths + ['frontend/index.html']:
        if not (art / name).is_file():
            raise RuntimeError(f'便携版缺少 {name}')
    if (art / TOOLS[2]).is_file():
        paths.append(TOOLS[2])
    for name in [*paths, 'frontend']:
        p = art / name
        if p.is_symlink() or p.resolve() != p:
            raise ValueError(f'不打包链接 {p}')
    for p in sorted((art / 'frontend').rglob('*')):
        if p.is_symlink() or p.resolve() != p:
            raise ValueError(f'不打包链接 {p}')
        if p.is_file() and p.relative_to(art).as_posix().lower() != STATE:
            paths.append(p.relative_to(art).as_posix())
    return {name: sha256(art / name) for name in paths}


def build_id(state):
    return f"{state['version']}-r{state['revision']}"


def pack(path, art, names, state=None):
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for name in sorted(names):
            z.write(art / name, name)
        if state is not None:
            z.writestr(STATE, json.dumps(state, ensure_ascii=False, separators=(',', ':')))
    return path


def package_portable(artifacts, version, out_dir=None, state=None):
    dest = Path(out_dir or artifacts)
    dest.mkdir(parents=True, exist_ok=True)
    state = state or dict(version=version, revision=0, files=inventory(artifacts))
    return pack(dest / f'MoWorkshop-{version}-portable.zip', artifacts, state['files'], state)


def asset(path, version, kind, repo=None, tag=None, **extra):
    target_repo = repo or REPO
    target_tag = tag or f'v{version}'
    return dict(kind=kind, name=path.name, size=path.stat().st_size, sha256=sha256(path),
                url=f'https://github.com/{target_repo}/releases/download/{target_tag}/{path.name}', **extra)


def patch_repo_asset(a):
    entry = {k: v for k, v in a.items() if k != 'api_id'}
    entry['url'] = f'https://github.com/{PATCH_REPO}/releases/download/patch-{a["base"]}-to-{a["target"]}/{a["name"]}'
    return entry


def build_release(art, dist, version, notes, previous, native):
    files = inventory(art)
    old = previous.get('files', {})
    same = previous.get('version') == version
    if previous and tuple(map(int, previous['version'].split('.'))) > tuple(map(int, version.split('.'))):
        raise ValueError('不允许用旧版覆盖最新发行版')
    if same and old == files:
        return []
    rev = int(previous.get('revision', 0)) + 1 if same else 0
    state = dict(version=version, revision=rev, files=files)
    full = package_portable(art, version, dist, state)
    uploads = [full]
    assets = [asset(full, version, 'portable')]
    if old and 'revision' in previous:
        changed = [name for name, digest in files.items() if old.get(name) != digest]
        base, target = build_id(previous), build_id(state)
        patch = pack(dist / f'MoWorkshop-patch-{base}-to-{target}.zip', art, changed)
        if patch.stat().st_size < full.stat().st_size:
            uploads.append(patch)
            # 沿用的历史补丁已镜像进补丁仓库：统一改写为补丁仓库地址，并丢弃主仓库的 api_id，
            # 否则更名前的旧地址会被更新器的来源白名单拒绝。
            history = [patch_repo_asset(a) for a in previous.get('assets', []) if a.get('kind') == 'patch']
            assets += history[-(KEEP - 1):]
            assets.append(asset(patch, version, 'patch', base=base, target=target))
            print(f'补丁 {base} → {target}，变更 {len(changed)} 份，退役 {len(old.keys() - files.keys())} 份，{patch.stat().st_size} 字节')
        else:
            patch.unlink()
    manifest = dist / MANIFEST
    manifest.write_text(json.dumps(dict(**state, native=native, notes=notes, assets=assets),
                                   ensure_ascii=False, separators=(',', ':')) + '\n', 'utf-8')
    return uploads + [manifest]


def prepare(art, previous, native):
    """仅供云端。完整包由构建机下载、核对并复用，客户端只取匹配的补丁。"""
    if previous.get('native') != native or not previous.get('files'):
        return False
    full = next(a for a in previous['assets'] if a['kind'] == 'portable')
    version = previous['version']
    expected = f'https://github.com/{REPO}/releases/download/v{version}/MoWorkshop-{version}-portable.zip'
    if full['url'] != expected:
        raise ValueError('基础包来源不匹配')
    with tempfile.TemporaryDirectory() as d:
        path = Path(d) / 'base.zip'
        req = (urllib.request.Request(f"https://api.github.com/repos/{REPO}/releases/assets/{int(full['api_id'])}",
                                      headers={'Accept': 'application/octet-stream'})
               if full.get('api_id') else expected)
        with urllib.request.urlopen(req, timeout=180) as src, path.open('wb') as dst:
            shutil.copyfileobj(src, dst)
        if path.stat().st_size != full['size'] or sha256(path) != full['sha256']:
            raise ValueError('基础包校验失败')
        art.mkdir(parents=True, exist_ok=True)
        shutil.copytree(ROOT / 'frontend', art / 'frontend')
        with zipfile.ZipFile(path) as z:
            for name in (EXE, *TOOLS, WASM):
                if name == TOOLS[2] and name not in previous['files']:
                    continue
                with z.open(name) as src, (art / name).open('wb') as dst:
                    shutil.copyfileobj(src, dst)
                if sha256(art / name) != previous['files'][name]:
                    raise ValueError(f'基础包文件不匹配 {name}')
    return True
