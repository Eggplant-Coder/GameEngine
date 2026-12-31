"""Offline public-input and selection metamorphic checks on real LSB3 payloads."""
import argparse
import dataclasses
from pathlib import Path
import struct
import sys
import zlib

import numpy as np
from trusted_bench import packages
from trusted_features import FrozenInputs


def frames(api, path):
    data=zlib.decompress(path.read_bytes())
    at=0
    while at < len(data):
        step,length=struct.unpack_from('<II',data,at)
        at+=8
        msg=memoryview(data)[at:at+length]
        at+=length
        magic,major,minor,stamp,_,_,size,n,op,tags,code=api.HEADER.unpack_from(msg)
        assert (magic,major,minor,stamp,size,op,code)==(b'LSB3',3,0,api.STAMP,length-api.HEADER.size,9,0)
        body=msg[api.HEADER.size:]
        sections={}
        for i in range(tags):
            tag,where,count,width=api.DIR.unpack_from(body,i*api.DIR.size)
            key=api.NAMES[tag]
            assert api.TYPES[key].itemsize==width
            sections[key]=np.frombuffer(body,dtype=api.TYPES[key],count=count,offset=where)
        yield step,api.Batch(n,sections,op='step')
    assert at==len(data)


def alternate(raw,seats,rng):
    own=seats[0]//5
    assert all(j//5==own for j in seats)
    changes={'meta':None}   # neither slot nor generation available to the input probe
    for name in ('self_state','inventory','skills','summoners','attack_target','attack_target_mask'):
        value=getattr(raw,name).copy()
        foreign=[j for j in range(10) if j not in seats]
        value[:,foreign]=value[::-1,foreign]
        changes[name]=value
    for name in ('heroes','ally_r_ready'):
        value=getattr(raw,name).copy()
        value[:,1-own]=value[::-1,1-own]
        changes[name]=value
    for name in ('units','projectiles','areas'):
        value=getattr(raw,name).copy()
        start,count=getattr(raw,name+'_start'),getattr(raw,name+'_count')
        for w,side in np.ndindex(start.shape):
            i=start[w,side]
            rng.shuffle(value[i:i+count[w,side]])
        changes[name]=value
    return dataclasses.replace(raw,**changes)


def main(args):
    sys.path.insert(0,str(args.consumer.resolve()))
    import lane
    lane.torch.set_num_threads(1)
    api,pa=packages(args.root,'candidate')
    # The frozen wrapper must still receive exactly one step per batch.
    with api.Host.published(threads=2) as host:
        capture=lane.Capture(host)
        ws=host.create([801,802])
        player=pa.PlayerAdapter(capture,ws)
        player.observe_raw()
        counter=host._id
        player.step([{1:dict(op='Stop')},{}],ticks=4)
        raw=player.observe_raw()
        assert host._id==counter+1 and capture.latest.raw is raw
        assert [len(x) for x in capture.last_orders]==[1,0]
        assert len(raw.meta.receipts)==1
        print('Capture.latest and last_orders share the single Step response')
    rng=np.random.default_rng(710)
    totals=0
    for step,b in frames(api,args.capture):
        raw=b.raw
        for seats in ((1,),(6,),(0,4)):
            n=len(raw.tick)
            def encode(obs):
                return FrozenInputs(lane,api.SCHEMA,n,seats).pack(
                    obs,lane.History(n*len(seats),world=True))
            actual=encode(raw)
            other=encode(alternate(raw,seats,rng))
            for a,c in zip(actual,other,strict=True):
                np.testing.assert_array_equal(a.numpy(),c.numpy(),err_msg=f'step {step}, seats {seats}')
            totals+=n*len(seats)
        # Reorder the packed dynamic records in lockstep. Original ordinals
        # preserve the A001 click order even when centers tie exactly.
        s=dict(b._sections)
        for k in ('unit_values','meta_units'):
            s[k]=s[k].copy()
        for t in raw.meta.teams.ravel():
            start,count=(int(t[k]) for k in ('live_start','live_count'))
            perm=start+rng.permutation(count)
            for k in ('unit_values','meta_units'):
                s[k][start:start+count]=s[k][perm]
        shuffled=api.Batch(len(raw.tick),s)
        assert b.units.tobytes()==shuffled.units.tobytes()
    print(totals,'unchanged player inputs without metadata, foreign HUD and team changes, randomized rows')


if __name__=='__main__':
    p=argparse.ArgumentParser()
    for k in ('root','capture','consumer'):
        p.add_argument('--'+k,type=Path,required=True)
    main(p.parse_args())
