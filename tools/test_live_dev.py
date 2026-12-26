"""Windows CI: exercise the launcher on a private clone of application sources, never a real project."""
import json
import os
from pathlib import Path
import shutil
import socket
import sys
import tempfile
import threading
import time
import urllib.request
import live_dev as dev


def main():
    src=dev.ROOT
    parent=src/'.build-tmp'
    parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=parent,prefix='live-smoke-') as tmp:
        root=Path(tmp)
        for f in ('Cargo.lock','Cargo.toml'):shutil.copyfile(src/f,root/f)
        shutil.copytree(src/'crates',root/'crates',ignore=shutil.ignore_patterns('target'))
        (root/'frontend/js').mkdir(parents=True)
        (root/'frontend/index.html').write_text('<body>dev</body>')
        dev.ROOT=root;dev.LIVE=root/'本地开发/runtime';dev.CACHE=root/'.build-tmp/mw-live-cargo'
        dev.LIVE.mkdir(parents=True)
        shutil.copyfile(src/'target/release'/dev.SERVER,dev.LIVE/dev.SERVER)
        shutil.copyfile(src/'frontend/assets'/dev.WASM,dev.LIVE/dev.WASM)
        (dev.LIVE/'sources.sha256').write_text(dev.fingerprint())
        with socket.socket() as s:
            s.bind(('127.0.0.1',0));port=s.getsockname()[1]
        url=f'http://127.0.0.1:{port}'
        sys.argv=['live_dev.py','--no-browser','--port',str(port)]
        end=threading.Event();state=[]
        # End the child via the same cleanup path as Ctrl+C, including removal of the test cache.
        tree=dev.tree
        def observe():
            if end.is_set():raise KeyboardInterrupt
            return tree()
        dev.tree=observe
        def run():
            try:dev.main()
            except Exception as e:state.append(e)
        def wait(predicate,seconds=180):
            until=time.monotonic()+seconds
            while time.monotonic()<until:
                if state:raise state[0]
                try:
                    with urllib.request.urlopen(url+'/__live',timeout=1) as r:status=json.load(r)
                    if predicate(status):return status
                except OSError:pass
                time.sleep(.25)
            raise AssertionError('live switch timed out')
        worker=threading.Thread(target=run);worker.start()
        try:
            wait(lambda x:not x['building'],25)
            with urllib.request.urlopen(url,timeout=3) as r:assert b'js/dev-live.js' in r.read()
            (root/'frontend/js/probe.js').write_text('// changed')
            wait(lambda s:s['page']==1,15)
            # Compile a real server, wait without interrupting the old instance, then switch.
            rust=root/'crates/server/src/main.rs'
            with rust.open('a',encoding='utf8') as f:f.write('\n// development smoke test\n')
            info=wait(lambda x:x['generation'] or x['failed'])
            assert not info['failed'],info
            with urllib.request.urlopen(url+'/api/health') as r:assert json.load(r)['ok']
            request=urllib.request.Request(url+'/api/dev/ready',data=json.dumps(info).encode(),headers={'Content-Type':'application/json','Origin':url})
            with urllib.request.urlopen(request,timeout=5) as r:assert json.load(r)['ok']
            info=wait(lambda x:x['page']>1 and not x['generation'],30)
            assert not info['failed']
            assert not info['building']
            assert (dev.LIVE/'sources.sha256').read_text()==dev.fingerprint()
            print('PASS actual offline Rust rebuild, keep old service until ready, desktop packaging not needed')
        finally:
            end.set();worker.join(200)
            os.chdir(src)
            if worker.is_alive():raise AssertionError('launcher did not stop')
            if state:raise state[0]
            assert not dev.CACHE.exists()

if __name__=='__main__':main()
