"""Render a muted local skill review from the live Client at fixed DisplayTicks."""
import base64
import subprocess
from pathlib import Path

from presentation_browser import ENGINE, launch, load, sync_playwright


def record():
    ffmpeg=ENGINE.parent/'.cuda/Scripts/ffmpeg.exe'
    script=Path(__file__).with_name("skin0_video.js")
    output=script.with_name('P4-skills.mp4')
    intermediate=output.with_suffix('.partial.mp4')
    with sync_playwright() as pw:
        browser=launch(pw)
        try:
            p,errors=load(browser,2560,1440)
            p.add_script_tag(path=str(ENGINE/'client/core.js'))
            args=[str(ffmpeg),'-loglevel','error','-y','-f','image2pipe','-framerate','60',
                  '-c:v','mjpeg','-i','pipe:0','-an','-pix_fmt','yuv420p','-c:v','libx264',
                  '-threads','4','-preset','medium','-crf','17','-movflags','+faststart',str(intermediate)]
            with subprocess.Popen(args, stdin=subprocess.PIPE, creationflags=subprocess.CREATE_NO_WINDOW) as encoder:
                frames=0
                def save(data):
                    nonlocal frames
                    encoder.stdin.write(base64.b64decode(data))
                    frames+=1
                    if frames%180==0:
                        print('Encoded', frames, flush=True)
                p.expose_function('captureFrame',save)
                try:
                    results=p.evaluate(script.read_text('utf-8'))
                finally:
                    encoder.stdin.close()
                if encoder.wait() or errors or frames!=sum(r['n'] for r in results):
                    raise RuntimeError((encoder.returncode,errors,frames))
                print(results,flush=True)
            subprocess.run([str(ffmpeg),'-v','error','-xerror','-i',str(intermediate),
                            '-f','null','-'],check=True,creationflags=subprocess.CREATE_NO_WINDOW)
            intermediate.replace(output)
            print('Verified',output.name,frames,output.stat().st_size,flush=True)
        finally:
            browser.close()


if __name__=='__main__':
    record()
