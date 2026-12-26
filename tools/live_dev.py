"""Workspace-only live server. Do not replace packaged executables or tracked WASM."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import threading
import time
import urllib.request
import webbrowser

ROOT = Path(__file__).resolve().parents[1]
LIVE = ROOT / '本地开发' / 'runtime'
CACHE = ROOT / '.build-tmp' / 'mw-live-cargo'
SERVER = 'moworkshop-server.exe'
WASM = 'moworkshop-rules.wasm'


def sources():
    for directory in ('crates/kernel/src', 'crates/server/src', 'crates/rules-wasm/src'):
        yield from (ROOT / directory).rglob('*.rs')
    yield ROOT/'crates/server/src/voice_catalog.tsv'
    yield from (ROOT / 'crates').glob('*/Cargo.toml')
    yield ROOT / 'Cargo.toml'
    yield ROOT / 'Cargo.lock'


def fingerprint():
    h = hashlib.sha256()
    for p in sorted(sources()):
        h.update(p.relative_to(ROOT).as_posix().encode() + b'\0' + p.read_bytes().replace(b'\r\n', b'\n'))
    return h.hexdigest()


def tree():
    paths = list(sources()) + [ROOT / 'frontend/index.html', ROOT / 'frontend/movie.html']
    for d in ('js', 'css', 'skins'):
        paths.extend(p for p in (ROOT / 'frontend' / d).rglob('*') if p.suffix in ('.css', '.js', '.html', '.json'))
    return {p: p.stat().st_mtime_ns for p in paths if p.is_file()}


def rust_env():
    env = dict(os.environ)
    registry=Path(ROOT.anchor)/'mw-build/cargo-home'
    if (registry/'registry/src').is_dir(): env['CARGO_HOME']=str(registry)
    tmp = CACHE / 'tmp'
    tmp.mkdir(exist_ok=True, parents=True)
    env.update(TMP=str(tmp), TEMP=str(tmp), CARGO_TARGET_DIR=str(CACHE / 'target'),
               CARGO_PROFILE_DEV_DEBUG='0', CARGO_INCREMENTAL='1', CARGO_PROFILE_DEV_OPT_LEVEL='0')
    # Use the installed MSVC toolchain directly, including when rustup is absent from PATH.
    tools = Path.home() / '.rustup/toolchains/stable-x86_64-pc-windows-msvc/bin'
    if tools.is_dir():
        env['PATH'] = str(tools) + os.pathsep + env['PATH']
    if not shutil.which('cargo', path=env['PATH']):
        raise RuntimeError('未找到 Cargo，旧版继续运行。')
    if os.name == 'nt' and not env.get('VCINSTALLDIR'):
        # Some installations have only vcvars64.bat, not the vcvarsall it invokes.
        # Use the installed binaries and libraries directly instead of running a shell.
        roots=[Path('D:/Program Files'),Path(env.get('ProgramFiles','C:/Program Files'))]
        kits=[Path('D:/Windows Kits/10/Lib'),Path(env.get('ProgramFiles(x86)','C:/Program Files (x86)'))/'Windows Kits/10/Lib']
        vc=next((p.parents[3] for root in roots for p in sorted(root.glob('Microsoft Visual Studio/*/*/VC/Tools/MSVC/*/bin/Hostx64/x64/link.exe'),reverse=True) if (p.parents[3]/'lib/x64/libcmt.lib').is_file()),None)
        sdk=next((p.parents[2] for root in kits for p in sorted(root.glob('*/um/x64/kernel32.lib'), reverse=True) if (p.parents[2]/'ucrt/x64/ucrt.lib').is_file()),None)
        if vc and sdk:
            env['PATH']=str(vc/'bin/Hostx64/x64')+os.pathsep+env['PATH']
            env['LIB']=os.pathsep.join(str(p) for p in (vc/'lib/x64',sdk/'um/x64',sdk/'ucrt/x64'))
    return env


def build(changed, token, done):
    try:
        env = rust_env()
        cargo = shutil.which('cargo', path=env['PATH'])
        targets = [(SERVER, 'moworkshop-server', [])]
        if any('server' not in p.parts for p in changed):
            targets.append((WASM, 'moworkshop-rules-wasm', ['--target','wasm32-unknown-unknown']))
        for name, package, extra in targets:
            subprocess.run([cargo,'build','--offline','--locked','-p',package,*extra],env=env,cwd=ROOT,check=True)
            target = CACHE / 'target'
            src = (target / 'wasm32-unknown-unknown/debug/moworkshop_rules_wasm.wasm' if extra else target / 'debug' / SERVER)
            shutil.copyfile(src,LIVE / (name+'.next'))
        if fingerprint() == token:
            done.update(token=token, files=[x[0] for x in targets])
        else:
            done['stale'] = True
    except Exception as e:
        print('编译失败，保留原服务：',e,flush=True)
        done['error'] = True


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--port',type=int,default=18789)
    parser.add_argument('--no-browser',action='store_true')
    args = parser.parse_args()
    os.chdir(ROOT)
    LIVE.mkdir(parents=True,exist_ok=True)
    url = f'http://127.0.0.1:{args.port}'
    status = LIVE / 'status.json'
    ready = LIVE / 'ready'
    stamp = LIVE / 'sources.sha256'
    def publish(**patch):
        state.update(patch)
        tmp = status.with_suffix('.tmp')
        tmp.write_text(json.dumps(state),encoding='utf-8')
        tmp.replace(status)
    def start():
        env = dict(os.environ, MW_LIVE_DIR=str(LIVE))
        for file in ('ffmpeg','ffprobe'):
            exe = ROOT / (file+'.exe')
            if exe.is_file(): env['MW_'+file.upper()] = str(exe)
        p = subprocess.Popen([str(LIVE/SERVER),'--port',str(args.port),'--frontend',str(ROOT/'frontend'),
                              '--projects',str(ROOT/'projects')],env=env,cwd=ROOT)
        for _ in range(80):
            if p.poll() is not None: break
            try:
                with urllib.request.urlopen(url+'/__live',timeout=0.35) as r:
                    if json.load(r)['session']==state['session'] and p.poll() is None: return p
            except (OSError,ValueError,KeyError): time.sleep(.075)
        stop(p)
        raise RuntimeError('开发服务启动失败，请检查端口和本地运行文件。')
    def stop(p):
        if p and p.poll() is None:
            p.terminate()
            p.wait(timeout=8)
    def open_ui():
        if args.no_browser: return
        for base in ('ProgramFiles(x86)','ProgramFiles','LOCALAPPDATA'):
            exe = Path(os.environ.get(base,''))/'Microsoft/Edge/Application/msedge.exe'
            if exe.is_file():
                subprocess.Popen([str(exe),'--app='+url,'--no-first-run','--no-default-browser-check',
                    '--user-data-dir='+str(LIVE.parent/'WebView'),'--disk-cache-size=16777216'])
                return
        webbrowser.open(url)
    with socket.socket() as s:
        try: s.bind(('127.0.0.1',args.port))
        except OSError:
            try:
                with urllib.request.urlopen(url+'/__live',timeout=1) as r:
                    if json.load(r).get('session')==json.loads(status.read_text())['session']:
                        print('实时开发已在运行，请切回现有窗口。'); return
            except (OSError,KeyError,ValueError): pass
            raise RuntimeError('端口已占用；请关闭占用程序或指定 --port。') from None
    if not all((LIVE/n).is_file() for n in (SERVER,WASM)):
        raise RuntimeError('请先放入与当前源码配套的开发运行文件。')
    state = dict(session=time.time_ns()//1000,css=0,page=0,generation=0,building=False,failed=False,styles=[])
    ready.unlink(missing_ok=True)
    publish()
    previous = tree()
    pending = set() if stamp.exists() and stamp.read_text().strip()==fingerprint() else set(sources())
    worker = None
    done = {}
    last = 0
    process = start()
    print('实时开发：',url,'   保存后自动更新；停止服务按 Ctrl+C。',flush=True)
    try:
        open_ui()
        while process.poll() is None:
            time.sleep(.22)
            try: current = tree()
            except OSError: continue
            delta = {p for p in set(previous)|set(current) if previous.get(p)!=current.get(p)}
            previous = current
            if delta:
                last = time.monotonic()
                ui = {p for p in delta if 'frontend' in p.parts}
                if ui:
                    key = 'css' if all(p.suffix=='.css' for p in ui) else 'page'
                    publish(**{key:state[key]+1},styles=[p.relative_to(ROOT/'frontend').as_posix() for p in ui])
                if delta-ui:
                    if state['failed'] or state['generation']: pending.update(sources())
                    pending.update(delta-ui)
                    publish(generation=0,building=True,failed=False)
            if worker and not worker.is_alive():
                worker = None
                if done.get('error'):
                    if build_token==fingerprint():
                        pending.clear()
                        publish(failed=True,building=False)
                    else: pending.update(sources())
                elif not done.get('stale') and done['token']==fingerprint():
                    pending.clear()
                    publish(generation=time.time_ns()//1000,building=False,failed=False)
            if pending and not worker and time.monotonic()-last>.35:
                done = {}
                publish(building=True,failed=False,generation=0)
                build_token=fingerprint()
                worker = threading.Thread(target=build,args=(pending.copy(),build_token,done))
                worker.start()
            if state['generation'] and ready.exists() and ready.read_text().strip()==str(state['generation']):
                if fingerprint()!=done['token']:
                    pending.update(sources()); publish(generation=0); continue
                stop(process)
                replaced = []
                try:
                    for name in done['files']:
                        shutil.copyfile(LIVE/name,LIVE/(name+'.prev'))
                        (LIVE/(name+'.next')).replace(LIVE/name)
                        replaced.append(name)
                    # Do not let a client acknowledge the new page before the process and its
                    # content fingerprint are committed. A health request can beat start().
                    publish(generation=0,building=True)
                    process = start()
                    staged_stamp=stamp.with_suffix('.next')
                    staged_stamp.write_text(done['token'])
                    staged_stamp.replace(stamp)
                    publish(page=state['page']+1,building=False)
                    print('Rust 服务已切换',flush=True)
                except Exception as e:
                    stop(process)
                    for name in replaced: (LIVE/(name+'.prev')).replace(LIVE/name)
                    stamp.unlink(missing_ok=True)
                    publish(generation=0,building=False,failed=True)
                    process = start()
                    print('切换失败，已退回上一版本：',e,flush=True)
                finally:
                    for name in replaced: (LIVE/(name+'.prev')).unlink(missing_ok=True)
    except KeyboardInterrupt: pass
    finally:
        stop(process)
        if worker: worker.join()
        for filename in (status,ready,stamp.with_suffix('.next'),LIVE/(SERVER+'.next'),LIVE/(WASM+'.next')): filename.unlink(missing_ok=True)
        if CACHE.exists() and CACHE.resolve()==ROOT.resolve()/'.build-tmp'/'mw-live-cargo':
            shutil.rmtree(CACHE)


if __name__=='__main__': main()
