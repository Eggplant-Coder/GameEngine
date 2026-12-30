// Offline Wwise Vorbis reader for the two Skin0 profiles emitted by
// build_skill_audio.py. No transcoding: restore the mode/window bits and
// the shared setup, then give the original Vorbis packets to Web Audio.
// References and third-party notices are in tests/SKILL_AUDIO.md.
globalThis.RiftWemCodec=function RiftWemCodec(profiles){
  const check=(ok,why)=>{if(!ok)throw Error('WEM: '+why)};
  const unpack=s=>Uint8Array.fromBase64?Uint8Array.fromBase64(s):Uint8Array.from(atob(s),c=>c.charCodeAt(0));
  const headers={};
  for(const [ch,raw] of Object.entries(profiles)){
    const source=unpack(raw.source),id=unpack(raw.identification),setup=unpack(raw.setup);
    check(id.length===30&&id[11]===+ch&&id[28]===0xb8&&setup[0]===5,'codec setup');
    headers[ch]={source,id,setup}
  }
  const comment=Uint8Array.of(3,118,111,114,98,105,115,0,0,0,0,0,0,0,0,1);
  const table=new Uint32Array(256);
  for(let i=0;i<256;i++){
    let r=i<<24;
    for(let b=0;b<8;b++)r=r<0?(r<<1)^0x04c11db7:r<<1;
    table[i]=r
  }
  const clips=new Map();
  function read(id,wem){
    const view=new DataView(wem.buffer,wem.byteOffset,wem.byteLength);
    const u16=i=>view.getUint16(i,true),u32=i=>view.getUint32(i,true);
    const ch=u16(22),samples=u32(44),h=headers[ch];
    check(u32(0)===0x46464952&&u32(4)+8===wem.length&&u32(8)===0x45564157,'RIFF '+id);
    check(h&&u32(12)===0x20746d66&&u32(16)===66&&u16(20)===65535&&u32(24)===44100&&
      wem[84]===8&&wem[85]===11&&samples>0&&samples<44100*30,'format '+id);
    let data=0,size=0,loop;
    for(let n=12;n+8<=wem.length;){
      const tag=u32(n),length=u32(n+4);
      n+=8;check(n+length<=wem.length,'chunk '+id);
      if(tag===0x61746164){data=n;size=length}
      if(tag===0x6c706d73&&length>=60&&u32(n+28)){
        const from=u32(n+44),to=u32(n+48)+1;
        if(from<to&&to<=samples)loop=[from,to]
      }
      n+=length+(length&1)
    }
    const start=data+u32(64),setup=data+u32(60),end=data+size;
    check(data&&start<end&&start-setup===h.source.length&&
      h.source.every((b,i)=>wem[setup+i]===b),'unexpected setup '+id);
    return {id,view,wem,start,end,ch,samples,loop}
  }
  function add(ids,encoded){
    const bytes=typeof encoded==='string'?unpack(encoded):encoded;
    const v=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
    let off=0;
    const rows=ids.map(id=>{
      const next=off+8+v.getUint32(off+4,true);
      check(next<=bytes.length,'incomplete bank');
      const entry=read(id,bytes.subarray(off,next));off=next;
      return entry
    });
    check(off===bytes.length,'bank boundary');
    for(const row of rows)clips.set(row.id,row);
    return rows.map(({id,ch,samples,loop})=>({id,ch,samples,loop}))
  }
  function remux(id){
    const clip=clips.get(id);
    check(clip,'unknown media '+id);
    const {view,wem,start,end,ch,samples}=clip,h=headers[ch];
    // Every packet starts with a 16-bit LE size. Wwise stores one mode
    // bit here and omits the type bit and the two long-window flags.
    const packets=[];
    for(let n=start;n<end;){
      const len=view.getUint16(n,true);n+=2;
      check(len>0&&len<=8190&&n+len<=end,'packet '+id);
      packets.push({at:n,len,long:wem[n]&1});
      n+=len
    }
    check(packets.length>1,'empty stream');
    const dst=new Uint8Array(wem.length+h.setup.length+256+packets.length*6);
    const words=new DataView(dst.buffer);
    const u32=(i,n)=>words.setUint32(i,n,true);
    let offset=0,seq=0;
    function page(arr,flags,granule){
      const base=offset;
      u32(base,0x5367674f);dst[base+5]=flags;
      u32(base+6,granule);u32(base+14,id);u32(base+18,seq++);
      offset+=27;
      for(const data of arr){
        let n=data.length;
        while(n>=255){dst[offset++]=255;n-=255}
        dst[offset++]=n
      }
      const count=offset-base-27;
      check(count<=255,'page size');
      dst[base+26]=count;
      for(const data of arr){dst.set(data,offset);offset+=data.length}
      let crc=0;
      for(let n=base;n<offset;n++)crc=(crc<<8)^table[(crc>>>24)^dst[n]];
      u32(base+22,crc)
    }
    page([h.id],2,0);page([comment,h.setup],0,0);
    let prev=0,frames=0,lacing=0,group=[];
    for(let i=0;i<packets.length;i++){
      const {at,len,long}=packets[i],shift=long?3:1;
      const pkt=new Uint8Array(len+1);
      let carry=long?(2|(prev<<2)|((packets[i+1]?.long??0)<<3)):0;
      for(let j=0;j<len;j++){
        const bits=(j?wem[at+j]:wem[at]&254)<<shift;
        pkt[j]=bits|carry;carry=bits>>>8
      }
      pkt[len]=carry;
      if(i)frames+=((prev?2048:256)+(long?2048:256))>>2;
      const last=i===packets.length-1;
      group.push(pkt);lacing+=1+Math.floor(pkt.length/255);
      // Put an early, non-final granule on its own page. A single data
      // page makes some demuxers trim the start of subsecond WEMs.
      if(i===3||last||lacing>=190||group.length===32){
        // Keep the last window intact. Trim it to the WEM length in PCM.
        page(group,last?4:0,frames);
        group=[];lacing=0
      }
      prev=long
    }
    check(frames>=samples&&frames-samples<2048,'duration '+id);
    return dst.slice(0,offset).buffer
  }
  return {add,remux,remove:ids=>ids.forEach(id=>clips.delete(id))}
};
