"""Start the local player in a separate, disposable Chrome/Edge profile."""
import os
from pathlib import Path
import subprocess
import tempfile
import webbrowser
ROOT=Path(__file__).resolve().parents[1]
ENTRY=ROOT/'峽谷對戰.html'
def browser_path():
    for folder in ('ProgramFiles','PROGRAMFILES(X86)','LOCALAPPDATA'):
        for relative in ('Google/Chrome/Application/chrome.exe','Microsoft/Edge/Application/msedge.exe'):
            exe=Path(os.environ.get(folder,'.'))/relative
            if exe.is_file():return exe
    return None
def play(url=None):
    target=url or ENTRY.as_uri()
    program=browser_path()
    if not program:
        webbrowser.open(target);return
    # Keep Windows' default compositor in visible app windows. The headless
    # benchmark override caused a mirrored black rectangle and low FPS here.
    with tempfile.TemporaryDirectory(prefix='rift-player-',ignore_cleanup_errors=True) as profile:
        subprocess.run([str(program),'--app='+target,'--user-data-dir='+profile,
            '--no-default-browser-check','--no-first-run','--disable-background-networking','--disable-sync',
            '--start-maximized','--enable-gpu'],check=False)
if __name__=='__main__':play()
