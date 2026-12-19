"""Isolated, temporary local Chromium profile for the 5v5 rendering tests."""
from pathlib import Path
import json
from playwright.sync_api import sync_playwright
ENGINE=Path(__file__).resolve().parents[1]
ROOT=ENGINE
def launch(p,visible=False,*,default_compositor=False):
    return p.chromium.launch(channel="chrome",headless=not visible,args=[
        "--disable-features=CalculateNativeWinOcclusion","--disable-background-timer-throttling",
        "--disable-renderer-backgrounding","--no-first-run","--no-default-browser-check","--enable-gpu",
        "--disable-background-networking","--disable-sync","--window-size=1920,1080",
        *([] if visible or default_compositor else ['--disable-direct-composition'])
    ])
def create_page(browser):
    return browser.new_page(viewport={'width':1920,'height':1080},device_scale_factor=1)
def graphics(page):
    return page.evaluate("""async()=>{
      const c=document.createElement('canvas'),gl=c.getContext('webgl2',{powerPreference:'high-performance'});
      if(!gl)return {error:'WebGL2 is unavailable'};
      const d=gl.getExtension('WEBGL_debug_renderer_info');
      const times=[];await new Promise(done=>{function tick(t){times.push(t);if(times.length<65)requestAnimationFrame(tick);else done()}requestAnimationFrame(tick)});
      const info={gpu:d&&gl.getParameter(d.UNMASKED_RENDERER_WEBGL),s3tc:!!gl.getExtension('WEBGL_compressed_texture_s3tc'),
        hz:60000/(times.at(-1)-times[4]),max:gl.getParameter(gl.MAX_TEXTURE_SIZE),agent:navigator.userAgent};
      gl.getExtension('WEBGL_lose_context')?.loseContext();return info;
    }""")
if __name__=='__main__':
    with sync_playwright() as pw:
        browser=launch(pw)
        try: print(json.dumps(graphics(create_page(browser))))
        finally: browser.close()
