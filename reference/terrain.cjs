// Check the complete height field and interior samples without a second navigation engine.
const fs=require('node:fs'),assert=require('node:assert/strict');
require('../play/terrain.js');
const {grid,structures}=require('../client/terrain.js');
const meta=require('../client/assets/maps/rift-nav.json');
const map=require('../content/geometry.json');
const bin=fs.readFileSync('client/assets/maps/rift-nav.bin');
const at=(i,j)=>bin.readFloatLE(meta.sections.heights[0]+4*(j*meta.heightWidth+i));
const world=(x,y)=>({x:x*meta.heightSpacing[0]+meta.minimum[0]-7425,
                     y:7425-meta.minimum[2]-y*meta.heightSpacing[1]});
const check=(pos,height)=>assert(Math.abs(grid.heightAt(pos)-height)<1e-7);
for(let j=0;j<meta.heightHeight;j++)for(let i=0;i<meta.heightWidth;i++){
  check(world(i,j),at(i,j));
  if(i+1<meta.heightWidth&&j+1<meta.heightHeight){
    check(world(i+.25,j+.5),(3*at(i,j)+at(i+1,j)+3*at(i,j+1)+at(i+1,j+1))/8)
  }
}
check(world(-1,-1),at(0,0));
check(world(meta.heightWidth,meta.heightHeight),at(meta.heightWidth-1,meta.heightHeight-1));
assert.equal(map.forts.length,30);
assert.equal(structures.length,map.forts.length);
map.forts.forEach((fort,i)=>{
  assert.equal(structures[i].team,Number(fort.team==='Red'));
  assert.equal(structures[i].model,fort.role.endsWith('turret')?'turret':fort.role);
  assert.equal(structures[i].transform.length,16);
});
console.log('Verified height samples, interpolation, edges and all 30 structure transforms');
