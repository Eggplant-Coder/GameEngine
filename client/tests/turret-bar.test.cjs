const test=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const vm=require('node:vm');
require('../../play/data.js');
const source=readFileSync(join(__dirname,'../view.js'),'utf8');
const View=vm.runInNewContext(source+'\n;RiftView',{RiftContent,THREE:{}});

function draw(site,hp,h){
  const rects=[];
  const ctx={
    createLinearGradient:()=>({addColorStop(){}}),
    fillRect:(x,y,width)=>rects.push({x,width})
  };
  const view={ctx,w:2*h,h,turretFrame:{},project:()=>({x:h,y:h/2})};
  View.prototype.drawTurretBar.call(view,{u:{site,hp,max_hp:9000},x:0,y:0,base:0});
  return rects;
}

test('turret dividers align with actual HP thresholds at each resolution',()=>{
  const site=RiftContent.geometry.forts.findIndex(s=>s.role==='outer-turret');
  for(const height of [720,1080,1440,2160]){
    const [bar,...lines]=draw(site,9000,height);
    const centers=lines.map(r=>r.x+r.width/2-bar.x).sort((a,b)=>a-b);
    assert.equal(centers.length,4);
    for(const [i,hp] of [2700,4950,6750,8100].entries()){
      assert.ok(Math.abs(centers[i]-bar.width*hp/9000)<=.51);
      assert.ok(Math.abs(centers[i]-draw(site,hp,height)[0].width)<=1);
    }
    assert.equal(draw(site,4500,height)[0].width,Math.round(bar.width/2));
  }
});

test('nexus turrets do not have plate dividers',()=>{
  const site=RiftContent.geometry.forts.findIndex(s=>s.role==='nexus-turret');
  assert.equal(draw(site,9000,1440).length,1);
});
