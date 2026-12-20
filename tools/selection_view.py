"""Check normal and high-DPI picking against the rendered debug layer."""
from browser import ROOT, launch, sync_playwright
from display_bench import opens, enter


def verify(page, width, height, scale):
    errors = opens(page, (ROOT / "峽谷對戰.html").as_uri() + "?measure=1&seed=9911")
    page.add_script_tag(path=str(ROOT / "client/core.js"))
    result = page.evaluate("""() => {
      const view=RiftTest.view;
      const check=(ok,msg)=>{if(!ok)throw Error(msg)};
      const w=new WasmRift(Uint8Array.from(atob(RiftRuntime.wasm), c=>c.charCodeAt(0)));
      w.start(9911,null);w.run(3098);
      const frame=w.delta(0);
      const t=frame.tick*1000/60;
      view.frameIn(frame,t,true);view.locked=false;view.focus={x:0,y:0};
      view.render(t,0,null);
      const enemies=view.records.filter(r=>r.u.kind==='Caster'&&r.u.attackable&&r.u.lane===1);
      check(enemies.length===3,'missing mid wave');
      const r=enemies[1], pointer=view.pickCenter(r);
      check(view.hit(pointer.x,pointer.y,'enemy')===r.u,'unexpected caster at center');
      const old=view.hit(pointer.x,pointer.y,'enemy');
      check(!view.pickDebug,'debug should be off by default');
      const overlay=Object.create(view), canvas=document.createElement('canvas');
      canvas.width=view.w;canvas.height=view.h;
      overlay.ctx=canvas.getContext('2d',{willReadFrequently:true});
      RiftSelection.draw(overlay,old);
      // Compare the gold mask with target selection in a crowded lane.
      // Avoid the exact edges, where the outline is antialiased.
      const size=Math.ceil(115*view.h/1080),x0=Math.floor(pointer.x)-size,y0=Math.floor(pointer.y)-size;
      const bytes=overlay.ctx.getImageData(x0,y0,2*size,2*size).data;
      let inside=0,excluded=0;
      for(let j=2;j<2*size-2;j+=5)for(let i=2;i<2*size-2;i+=5){
        const x=x0+i+.5,y=y0+j+.5;
        const winner=view.hit(x,y,'enemy');
        if(!winner)continue;
        if([[2,0],[-2,0],[0,2],[0,-2]].some(([dx,dy])=>view.hit(x+dx,y+dy,'enemy')!==winner))continue;
        const k=(j*2*size+i)*4;
        if(bytes[k+3]>105)continue; // Outline or center marker
        const gold=bytes[k+3]>50 && bytes[k]>230 && bytes[k+1]>185;
        check(gold===(winner===old),'highlight disagrees at '+[x,y]);
        if(gold)inside++;
        else if(Math.hypot(x-pointer.x,y-pointer.y)<r.r*1.8)excluded++;
      }
      check(inside>0 && excluded>0,'no overlapping points measured');
      view.pickDebug=true;view.render(t,0,pointer);
      check(view.hit(pointer.x,pointer.y,'enemy')===old,'debug changed target');
      view.pickDebug=false;
      // Controlled measurement at the screen center on level ground.
      const probe=Object.create(view);
      const unit=probe.record(r.u,0,0,0,probe.project(0,0,0));
      probe.records=[unit];
      const p=probe.pickCenter(unit);
      let lo=0,hi=view.w/2;
      for(let i=0;i<24;i++){
        const d=(lo+hi)/2;
        if(probe.hit(p.x+d,p.y,'enemy')===unit.u)lo=d;else hi=d;
      }
      check(Math.abs(lo*1080/view.h-75.3)<.2,'wrong cursor scale');
      w.check({op:'close',route:w.route});
      return {width:innerWidth,height:innerHeight,scale:devicePixelRatio,
              radiusCSS:+lo.toFixed(2),radiusDevice:+(lo*devicePixelRatio).toFixed(2),inside,excluded};
    }""")
    assert (result["width"], result["height"], result["scale"]) == (width, height, scale)
    enter(page)
    button = page.locator("#pickDebug")
    assert button.get_attribute("aria-pressed") == "false"
    page.keyboard.press("v")
    assert page.locator("#pickLegend").is_visible()
    assert page.evaluate("RiftTest.view.pickDebug")
    button.click()
    assert page.locator("#pickLegend").is_hidden()
    assert page.evaluate("!RiftTest.view.pickDebug && !RiftTest.stats.inputs.length")
    assert not errors, errors
    print(result, flush=True)


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = launch(pw, default_compositor=True)
        try:
            for width, height, scale in [(2560, 1440, 1), (3840, 2160, 1), (2560, 1440, 1.5)]:
                page = browser.new_page(viewport={"width": width, "height": height},
                                        device_scale_factor=scale)
                try:
                    verify(page, width, height, scale)
                finally:
                    page.close()
        finally:
            browser.close()
