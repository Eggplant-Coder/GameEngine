"""Windows .cmd entry integration, for an isolated test checkout only.

The parent passes a temporary test runner via the documented ENGINE_PYTHON
variable. The real launch.play and multiplay.main functions configure the app.
Only the final window is replaced by a headless Chrome persistent context in
the launcher's own disposable profile. Does not exercise the desktop compositor.
"""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
from types import SimpleNamespace
from unittest.mock import patch
from urllib.parse import urldefrag

ROOT = Path(__file__).resolve().parents[1]


def browser_run(argv, **kwargs):
    from playwright.sync_api import sync_playwright
    assert '--disable-direct-composition' not in argv and '--disable-gpu' not in argv
    uri = next(arg[6:] for arg in argv if arg.startswith('--app='))
    app = urldefrag(uri).url
    assert app.split('?')[0] == (ROOT/'峽谷對戰.html').as_uri()
    profile = next(arg.split('=',1)[1] for arg in argv if arg.startswith('--user-data-dir='))
    assert Path(profile).name.startswith('rift-player-') and not any(Path(profile).iterdir())
    flags = [x for x in argv[1:] if not x.startswith(('--app=', '--user-data-dir='))]
    errors = []
    with sync_playwright() as pw:
        ctx = pw.chromium.launch_persistent_context(profile,headless=True,executable_path=argv[0],
            args=flags,viewport={'width':1920,'height':1080})
        try:
            page=ctx.pages[0]
            page.on('pageerror',lambda e: errors.append(type(e).__name__))
            page.set_default_timeout(45000)
            page.goto(uri)
            if '?' not in app:
                page.locator('#enter').click()
            page.wait_for_function("document.getElementById('lobby').hidden")
            page.wait_for_function("document.getElementById('clock').textContent.includes(':')")
            before=page.locator('#clock').text_content()
            page.wait_for_function("t=>document.getElementById('clock').textContent!==t",arg=before)
            assert not errors and page.locator('#error').is_hidden(),errors
            print('Visible game clock:',before,page.locator('#clock').text_content(),flush=True)
        finally:
            ctx.close()


def child():
    assert sys.argv[1]=='-B' and Path.cwd().resolve()==ROOT
    source = (ROOT/sys.argv[2]).resolve()
    sys.path.insert(0,str(ROOT/'python'))
    sys.argv=sys.argv[2:]
    import launch
    with patch.object(launch,'subprocess',SimpleNamespace(run=browser_run)):
        if source==ROOT/'python/launch.py':
            assert len(sys.argv)==1
            launch.play()
        elif source==ROOT/'python/multiplay.py':
            import multiplay
            mode=sys.argv[1]
            assert mode in ('play','watch')
            assert sys.argv[2:6]==['--worlds',('20' if mode=='play' else '32'),'--threads','4']
            multiplay.main()
            report=json.loads(Path(sys.argv[-1]).read_bytes())
            assert not report['lost'] and report['published'] and report['batches']>0
            assert report['background']==(20 if mode=='play' else 32)
            assert mode!='play' or report['rejoin_hash_ok']
            print('Verified native world count:',report['worlds'],flush=True)
        else:
            raise AssertionError('unexpected entry')


def main():
    assert os.name=='nt'
    if not (ROOT/'reports').is_dir() or (ROOT/'.git').exists():
        raise RuntimeError('Run the CMD smoke in an isolated checkout. It writes last-interactive and last-watch.')
    with tempfile.TemporaryDirectory(dir=ROOT/'tmp',prefix='cli-check-') as tmp:
        runner=Path(tmp)/'test-python.cmd'
        runner.write_text('@echo off\n"%ENTRY_TEST_PYTHON%" -B -u -X utf8 "tools\\trusted_entry.py" %*\n',
                          encoding='ascii')
        env=dict(os.environ,ENGINE_PYTHON=str(runner),ENTRY_TEST_PYTHON=sys.executable,
                 PYTHONDONTWRITEBYTECODE='1')
        for entry in ('啟動峽谷對戰.cmd','前台對戰與20場背景.cmd','觀戰32場.cmd'):
            print(entry, flush=True)
            subprocess.run([os.environ['COMSPEC'],'/d','/c',entry],cwd=ROOT,env=env,check=True,
                           creationflags=subprocess.CREATE_NO_WINDOW,stdin=subprocess.DEVNULL,timeout=110)


if __name__=='__main__':
    if sys.argv[1:]==['--test-commands']:
        main()
    else:
        child()
