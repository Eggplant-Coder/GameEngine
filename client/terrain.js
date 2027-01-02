// Rendering only. Rust owns walkability, pathfinding, collision and sight.
function playerConfig(){
  const {geometry,items,champions,abilities,unit_groups,selection,jungle,tick_ms,seat_roles}=RiftContent;
  return {geometry,items,champions,abilities,unit_groups,selection,jungle,tick_ms,seat_roles}
}
const Ridge=(()=>{
  const {meta,heights,layout}=RiftTerrainData;
  const {heightWidth:w,heightHeight:h,heightSpacing:[sx,sy],minimum}=meta;
  const raw=typeof Buffer!=='undefined'?Uint8Array.from(Buffer.from(heights,'base64')):
    Uint8Array.fromBase64?Uint8Array.fromBase64(heights):Uint8Array.from(atob(heights),c=>c.charCodeAt(0));
  if(raw.byteLength!==w*h*4)throw Error('Invalid terrain height table');
  const values=new DataView(raw.buffer,raw.byteOffset,raw.byteLength);
  const sample=(x,y)=>values.getFloat32(4*(y*w+x),true);
  const half=layout.half;
  function heightAt(p){
    // Same centered X/Y coordinates and bilinear interpolation as Rift::height.
    const x=Math.min(w-1,Math.max(0,(p.x+half-minimum[0])/sx));
    const y=Math.min(h-1,Math.max(0,(half-p.y-minimum[2])/sy));
    const i=Math.floor(x),j=Math.floor(y),right=Math.min(w-1,i+1),bottom=Math.min(h-1,j+1);
    const a=sample(i,j),b=sample(i,bottom);
    const top=a+(sample(right,j)-a)*(x-i),low=b+(sample(right,bottom)-b)*(x-i);
    return top+(low-top)*(y-j)
  }
  const structures=[...layout.turrets,...layout.structures].map(v=>({
    model:v.kind||'turret',team:Number(v.team==='red'),transform:v.transform
  }));
  return {half,structures,grid:{heightAt}}
})();
if(typeof module!=='undefined')module.exports=Ridge;
