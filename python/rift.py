"""Local, synchronous Rust match coordinator. No renderer or policy dependency.

Each request owns one immutable bytes buffer. Numpy views obtained from a
Batch keep that buffer alive even if the host receives another frame.
One coordinator may multiplex N worlds. Do not share the admin pipe with a
remote controller: give it only a filtered, ID-free player view.
"""
from __future__ import annotations
import dataclasses
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
from threading import RLock
from time import perf_counter_ns
import numpy as np

ROOT=Path(__file__).resolve().parents[1]
SCHEMA_BYTES=(ROOT/'protocol'/'schema.json').read_bytes()
SCHEMA=json.loads(SCHEMA_BYTES)
VERSION=(SCHEMA['major'],SCHEMA['minor'])
STAMP=hashlib.sha256(SCHEMA_BYTES).digest()
HEADER=struct.Struct(SCHEMA['header'])
DIR=struct.Struct('<4I')
LIMIT=SCHEMA['max_bytes']
PACK={name:struct.Struct(spec['format']) for name,spec in SCHEMA['sections'].items()}
IDS={name:spec['id'] for name,spec in SCHEMA['sections'].items()}
NAMES={n:name for name,n in IDS.items()}
TYPES={name:np.dtype([(field,'<'+fmt,(n,)) if n>1 else (field,'<'+fmt) for field,fmt,n in spec['fields']]) for name,spec in SCHEMA['sections'].items()}
assert all(t.itemsize==PACK[k].size for k,t in TYPES.items())
ALL=(1<<10)-1
NA=2**32-1
OPS={k:i for i,k in enumerate(SCHEMA['op'])}
COMMANDS={k:i for i,k in enumerate(SCHEMA['command'])}
def reason(n):
    return SCHEMA['codes'][int(n)] if 0<=n<len(SCHEMA['codes']) else 'ProtocolError'

class EngineError(RuntimeError):
    """Before-dispatch error or an administrative command failure."""

class BatchError(EngineError):
    """Check .batch before retrying. Individual valid worlds already advanced."""
    def __init__(self,frame):
        self.batch=frame
        self.codes=[reason(k) for k in frame.results['status']]
        super().__init__(', '.join(f"world {int(row['match_id'])}: {self.codes[i]}" for i,row in enumerate(frame.results) if row['status']))

@dataclasses.dataclass(frozen=True,slots=True)
class Order:
    route:tuple
    payload:bytes

@dataclasses.dataclass(slots=True,eq=False)
class World:
    match_id:int
    generation:int
    _tick:int=0
    tick_ms:int=0
    winner:str|None=None
    truncated:bool=False
    @property
    def tick(self):return self._tick
    seq:list=dataclasses.field(default_factory=lambda:[0]*10)
    epoch:list=dataclasses.field(default_factory=lambda:[1]*10)
    after:list=dataclasses.field(default_factory=lambda:[0,0])
    owner:object=None
    @property
    def route(self):
        return (self.owner,self.match_id,self.generation)

    def command(self,seat,op,*,slot=0,point=(0.,0.),target=None,item=0,tick=None):
        """Build one order. Use (slot, generation) from this world and seat's visible entities()."""
        if not 0<=seat<10:raise ValueError("seat must be 0..9")
        if isinstance(slot,str):slot='QWER'.index(slot.upper())
        self.seq[seat]+=1
        entity,gen=target if target is not None else (0,0)
        payload=PACK['commands'].pack(seat,COMMANDS[op],slot,int(target is not None),self.tick if tick is None else tick,
                                      self.seq[seat],entity,gen,*point,item,self.epoch[seat])
        return Order(self.route,payload)

    def _task(self,steps=0,mask=0,first=0,count=0,after=None):
        return PACK['tasks'].pack(self.match_id,self.generation,self.tick,steps,mask,first,count,*(self.after if after is None else after))

class Batch:
    """Read-only arrays, including per-world statuses and explicit stream gaps."""
    def __init__(self,n,sections):
        self.results=sections['results']
        self.seats=sections['seats'].reshape(n,10)
        self.teams=sections['teams'].reshape(n,2)
        for name in ('units','missiles','events','areas','ghosts','receipts'):
            setattr(self,name,sections[name] if name in sections else np.frombuffer(b'',dtype=TYPES[name]))
        self.dropped=0
    def _slice(self,row,seat,name,field):
        if not 0<=seat<10 or not 0<=row<len(self.results):raise IndexError()
        if not int(self.results[row]['mask']) & 1<<seat:raise PermissionError("seat not requested")
        team=self.teams[row,seat//5]
        start=int(team[field+'_start'])
        return getattr(self,name)[start:start+int(team[field+'_count'])]
    def entities(self,row,seat):return self._slice(row,seat,'units','unit')
    def projectiles(self,row,seat):return self._slice(row,seat,'missiles','shot')
    def zones(self,row,seat):return self._slice(row,seat,'areas','area')
    def since(self,row,seat):return self._slice(row,seat,'events','event')
    def last_seen(self,row,seat):return self._slice(row,seat,'ghosts','ghost')

CHAMPION_INDEX={alias:i for i,name in enumerate(SCHEMA['champions']) for alias in (name,name.replace('_',''))}

def paired_roster(seed):
    """Same five independent red/blue swaps as client/roster.js."""
    x=int(seed)&0xffffffff
    x^=x>>16
    x^=x>>8
    x^=x>>5
    mask=(x*13)&31
    return [(i+5)%10 if mask & (1<<(i%5)) else i for i in range(10)]

def _config(seed,limit,map_name,roster,defaults):
    if isinstance(roster,str) and roster=='paired':
        roster=[defaults[i] for i in paired_roster(seed)]
    # JSON replays use Rust enum names (MasterYi), wire schema uses Master_Yi.
    champions=defaults if roster is None else [CHAMPION_INDEX.get(v,-1) if isinstance(v,str) else v for v in roster]
    if len(champions)!=len(defaults) or any(not isinstance(v,(int,np.integer)) or not 0<=v<len(SCHEMA['champions']) for v in champions):
        raise ValueError("roster requires ten registered champion IDs")
    return PACK['config'].pack(seed,limit,{'Rift':1,'Fixture':0,'Teamfight':2,'Barrage':3}[map_name],*champions,0)

class Host:
    @classmethod
    def published(cls,threads=4,*,manifest=ROOT/'play/version.json'):
        """Open the exact executable published with the offline player."""
        exe=ROOT/'play'/('sim-host.exe' if os.name=='nt' else 'sim-host')
        release=json.loads(Path(manifest).read_bytes())
        if release.get('wire')!=list(VERSION) or release.get('schema')!=STAMP.hex():
            raise EngineError(f"Expected LSB {VERSION} schema {STAMP.hex()}, got {release.get('wire')} schema {release.get('schema')}")
        if release.get('binary')!=hashlib.sha256(exe.read_bytes()).hexdigest():
            raise EngineError('The game executable differs from the published set. Run engine/run.ps1 release.')
        host=cls(threads,exe)
        try:
            host._bind_release(release)
        except Exception:
            host.close()
            raise
        return host

    def _bind_release(self, manifest):
        if self.rules.hex()!=manifest.get('rules') or any(self.info.get(k)!=manifest.get(k) for k in ('tick_ms','seats','map')):
            raise EngineError('The installed host and manifest disagree on game data.')
        try:
            raw=(ROOT/'play/player-data.json').read_bytes()
            if hashlib.sha256(raw).hexdigest()!=manifest['player_data_hash']:
                raise EngineError('Player data checksum mismatch')
            data=json.loads(raw)
            release=manifest['release']
            keys=[name.lower() for name in self.info['champions']]
            if (manifest['wire']!=list(VERSION) or manifest['schema']!=STAMP.hex()
                    or manifest['wire_schema_hash']!=STAMP.hex()
                    or any(type(release[k]) is not int or release[k]<=0 for k in ('r','a','b'))
                    or manifest['version']!='R{r:03d}.A{a:03d}.B{b:04d}'.format(**release)
                    or release['a']!=1 or data['schema']!=1 or data['tick_ms']!=self.tick_ms
                    or data['rules_fingerprint']!=manifest['rules_fingerprint']
                    or len(bytes.fromhex(data['rules_fingerprint']))!=32
                    or [c['key'] for c in data['champions']]!=keys
                    or [c['key'] for c in data['abilities']]!=keys
                    or any(len(c['spells'])!=4 for c in data['abilities'])):
                raise EngineError('Incompatible player table or PlayerAdapter API')
        except (KeyError,TypeError,ValueError,OSError) as exc:
            raise EngineError('Missing or invalid published player data') from exc
        self.release_version=dict(release)
        self.rules_fingerprint=data['rules_fingerprint']
        self._player_data=data

    def player_data(self):
        # A raw developer Host can also serve the adapter if the builds match.
        with self._guard:
            if self._player_data is None:
                self._bind_release(json.loads((ROOT/'play/version.json').read_bytes()))
            return self._player_data

    def __init__(self,threads=4,executable=None):
        self._player_data=None
        self._guard=RLock()
        self._id=0
        self._token=object()
        self.rules=bytes(32)
        self.bytes_sent=self.bytes_received=0
        self.last_transport_ns=self.last_decode_ns=0
        candidate=ROOT/'target'/'release'/('sim-host.exe' if os.name=='nt' else 'sim-host')
        exe=executable or (candidate if candidate.exists() else ROOT/'play'/'sim-host.exe')
        self._proc=subprocess.Popen([str(exe),'pipe',str(threads)],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                                    creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        self.pid=self._proc.pid
        try:
            self.info=json.loads(self._request('hello',0)['bytes'].tobytes())
            names=[name.replace('_','') for name in SCHEMA['champions']]
            if self.info.get('champions')!=names or len(self.info.get('roster',()))!=10:
                raise EngineError("incompatible champion registry or roster")
            self.default_roster=tuple(CHAMPION_INDEX[name] for name in self.info['roster'])
            self._tick_ms=int(self.info['tick_ms'])
            if self._tick_ms<=0:raise EngineError("invalid engine clock")
        except Exception:
            self.close()
            raise
    def __enter__(self):return self
    def __exit__(self,*args):self.close()
    def close(self):
        p=self._proc
        if p.stdin.closed:return
        try:
            if p.poll() is None and self.rules!=bytes(32):self._request('shutdown',0)
        except (EngineError,OSError):pass
        finally:
            try:p.stdin.close()
            except BrokenPipeError:pass
            try:p.wait(5)
            except subprocess.TimeoutExpired:p.terminate();p.wait()
            p.stdout.close()
    def _request(self,op,count,**sections):
        with self._guard:return self._exchange(op,count,sections)
    def _exchange(self,op,count,sections):
        start=perf_counter_ns()
        self._id+=1
        size=len(sections)*DIR.size
        table=[]
        for name,data in sections.items():
            stride=PACK[name].size
            if len(data)%stride:raise ValueError("partial row")
            table.append(DIR.pack(IDS[name],size,len(data)//stride,stride))
            size+=len(data)
        if size>LIMIT:raise EngineError("Capacity")
        stamp=STAMP if op!='hello' else bytes(32)
        header=HEADER.pack(b'LSB2',*VERSION,stamp,self.rules,self._id,size,count,OPS[op],len(table),0)
        packet=b''.join([header,*table,*sections.values()])
        proc=self._proc
        proc.stdin.write(packet)
        proc.stdin.flush()
        self.bytes_sent+=len(packet)
        raw=proc.stdout.read(HEADER.size)
        if len(raw)!=HEADER.size:raise EngineError(f"pipe closed, exit code {proc.poll()}")
        magic,major,minor,schema,rules,ident,n,worlds,operation,num,status=HEADER.unpack(raw)
        if n>LIMIT or num>=16 or num*DIR.size>n:raise EngineError("bad return size")
        data=proc.stdout.read(n)
        read=perf_counter_ns()
        self.last_transport_ns=read-start
        self.bytes_received+=len(raw)+len(data)
        if len(data)!=n or magic!=b'LSB2' or (major,minor)!=VERSION or ident!=self._id or operation!=OPS[op]:
            raise EngineError("wrong or incomplete response")
        if schema!=STAMP or (op!='hello' and rules!=self.rules):raise EngineError("Rebuild sim-host for this protocol and rules")
        if status:raise EngineError(reason(status))
        if worlds!=count:raise EngineError("world count mismatch")
        self.rules=rules
        out={}
        cursor=num*DIR.size
        for i in range(num):
            tag,offset,rows,stride=DIR.unpack_from(data,i*DIR.size)
            name=NAMES.get(tag)
            if name is None or name in out or cursor!=offset or TYPES[name].itemsize!=stride:
                raise EngineError("bad response section")
            cursor+=rows*stride
            if cursor>len(data):raise EngineError("section exceeds response")
            out[name]=np.frombuffer(data,dtype=TYPES[name],count=rows,offset=offset)
        if cursor!=len(data):raise EngineError("partial response table")
        self.last_decode_ns=perf_counter_ns()-read
        return out
    @property
    def tick_ms(self):return self._tick_ms
    def ticks_for_ms(self,ms):
        if type(ms) is not int or ms<0:raise ValueError("expected nonnegative integer milliseconds")
        return (ms+self.tick_ms-1)//self.tick_ms
    def _world(self,row):
        return World(int(row['match_id']),int(row['generation']),int(row['tick']),tick_ms=self.tick_ms,owner=self._token)
    def _check(self,w):
        if w.owner is not self._token:raise ValueError("world belongs to a different host")
    def create(self,seeds,*,limit_ms=3_600_000,map_name='Rift',roster=None):
        if isinstance(seeds,int):seeds=[seeds]
        seeds=list(seeds)
        configs=b''.join(_config(s,self.ticks_for_ms(limit_ms),map_name,roster,self.default_roster) for s in seeds)
        return [self._world(r) for r in self._request('create',len(seeds),config=configs)['results']]
    def _one(self,op,w,param=0,after=None,**more):
        self._check(w)
        return self._request(op,1,tasks=w._task(steps=param,after=after),**more)
    def pause(self,w,paused=True):self._one('pause',w,int(paused))
    def reset(self,w,seed,*,limit_ms=3_600_000,map_name='Rift',roster=None):
        row=self._one('reset',w,config=_config(seed,self.ticks_for_ms(limit_ms),map_name,roster,self.default_roster))['results'][0]
        w.generation=int(row['generation'])
        w._tick=0;w.winner=None;w.truncated=False;w.epoch=[1]*10;w.seq=[0]*10;w.after=[0,0]
    def transfer(self,w,seat):
        e=self._one('transfer',w,seat)['bytes'].tobytes()
        w.epoch[seat]=int.from_bytes(e,'little')
        w.seq[seat]=0
        return w.epoch[seat]
    def release(self,w):self._one('close',w)
    def digest(self,w):return self._one('digest',w)['hashes'].tobytes().hex()
    def inspect(self,w):
        row=self._one('inspect',w)['health'][0]
        return {k:row[k].tolist() for k in row.dtype.names}
    def render(self,w,seat=0,after=0):
        return json.loads(self._one('render',w,seat,after=(after,after))['bytes'].tobytes())
    def snapshot(self,w):return self._one('snapshot',w)['bytes'].tobytes()
    def fork(self,w):
        child=self._world(self._one('fork',w)['results'][0])
        child.winner=w.winner;child.truncated=w.truncated
        child.epoch=w.epoch.copy();child.seq=w.seq.copy();child.after=w.after.copy()
        return child
    def _load(self,op,payload):
        child=self._world(self._request(op,1,bytes=payload)['results'][0])
        view=self.observe([child])
        child.epoch=view.seats['epoch'][0].tolist()
        child.seq=view.seats['last_seq'][0].tolist()
        return child
    def restore(self,snapshot):return self._load('restore',snapshot)
    def record(self,w,enabled=True):self._one('record',w,int(enabled))
    def tape(self,w):return self._one('tape',w)['bytes'].tobytes()
    def recording_digest(self,w):
        """Digest of a recording in progress. Independent of the debug World hash."""
        data=self.tape(w)
        if len(data)<88 or data[:4]!=b'LRP3' or int.from_bytes(data[48:52],'little')!=1:
            raise EngineError('Unsupported native recording or digest')
        return data[56:88].hex()
    def replay(self,tape):return self._load('replay',tape)
    def observe(self,worlds,mask=ALL):return self._batch('observe',worlds,None,mask,0)
    def step_ticks(self,worlds,ticks,commands=None,*,mask=ALL):
        if type(ticks) is not int or not 1<=ticks<=3600:raise ValueError("ticks must be an integer in 1..3600")
        return self._batch('step',worlds,commands,mask,ticks)
    def submit(self,worlds,commands,*,mask=0):
        return self._batch('submit',worlds,commands,mask,0)
    def _batch(self,op,worlds,batches,mask,steps):
        if batches is None:batches=[()]*len(worlds)
        tasks=[]
        orders=[]
        for w,batch in zip(worlds,batches,strict=True):
            self._check(w)
            tasks.append(w._task(steps,mask,len(orders),len(batch)))
            for order in batch:
                if order.route!=w.route:raise ValueError("stale or cross-world input")
                orders.append(order.payload)
        output=self._request(op,len(worlds),tasks=b''.join(tasks),commands=b''.join(orders))
        frame=Batch(len(worlds),output)
        for i,(w,row) in enumerate(zip(worlds,frame.results,strict=True)):
            if row['status']:continue
            w.winner=None if row['winner']==NA else ('Blue','Red')[int(row['winner'])]
            w.truncated=bool(row['truncated'])
            if op=='observe':continue
            w._tick=int(row['tick'])
            for side in (0,1):
                if mask&(31<<(side*5)):
                    info=frame.teams[i,side]
                    frame.dropped+=max(0,int(info['first_event'])-w.after[side]-1)
                    w.after[side]=int(info['next_event'])-1
        if frame.results['status'].any():raise BatchError(frame)
        return frame

    def foreground(self,w):
        """Check one world out to the host's independently paced real-time thread."""
        import socket,secrets
        self._check(w)
        with socket.socket(socket.AF_INET,socket.SOCK_STREAM) as listener:
            listener.bind(('127.0.0.1',0));listener.listen();listener.settimeout(3)
            token=secrets.token_hex(24).encode('ascii')
            self._one('foreground',w,listener.getsockname()[1],bytes=token)
            try:
                sock,_=listener.accept()
                return ForegroundStream(sock,token)
            except Exception:
                self._one('detach',w)
                raise
    def detach(self,w,stream):
        # End the peer's blocking read before waiting for the foreground join.
        stream.close()
        report=json.loads(self._one('detach',w)['bytes'].tobytes())
        w._tick=report['tick']
        frame=self.observe([w])
        w.seq=frame.seats['last_seq'][0].tolist()
        w.epoch=frame.seats['epoch'][0].tolist()
        w.after=[int(v)-1 for v in frame.teams['next_event'][0]]
        return report

class ForegroundStream:
    def __init__(self,sock,proof):
        import socket,secrets
        self.socket=sock
        self.socket.setsockopt(socket.IPPROTO_TCP,socket.TCP_NODELAY,1)
        self.socket.settimeout(4)
        self.source=self.socket.makefile('rb')
        if not secrets.compare_digest(self.source.read(len(proof)),proof):
            self.close()
            raise EngineError('Foreground handshake failed')
        self.socket.settimeout(None)
        self._send=RLock()
    def send(self,obj):
        self.send_bytes(json.dumps(obj,separators=(',',':')).encode('utf8'))
    def send_bytes(self,data):
        if len(data)>=131071 or b'\n' in data:raise ValueError('invalid foreground record')
        with self._send:self.socket.sendall(data+b'\n')
    def read(self):return json.loads(self.read_bytes())
    def read_bytes(self):
        message=self.source.readline(4*1024*1024)
        if not message:raise EOFError('stream closed')
        if not message.endswith(b'\n'):raise EngineError('truncated foreground frame')
        return message
    def close(self):
        import socket
        try:self.socket.shutdown(socket.SHUT_RDWR)
        except OSError:pass
        self.source.close();self.socket.close()
