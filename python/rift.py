"""Local, synchronous Rust match coordinator. No renderer or policy dependency.

Each request owns one immutable bytes buffer. Numpy views obtained from a
Batch keep that buffer alive even if the host receives another frame.
One coordinator may multiplex N worlds. Do not share the admin pipe with a
remote controller: give it only a filtered, ID-free player view.
"""
from __future__ import annotations
import dataclasses
from enum import IntEnum
from functools import cached_property, lru_cache
from types import MappingProxyType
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
SCHEMA_BYTES = (Path(__file__).resolve().parents[1] / 'protocol/schema.json').read_bytes()
SCHEMA = json.loads(SCHEMA_BYTES)
SECTIONS = SCHEMA['sections']
COLUMNS = {k: IntEnum(s['enum'], {c: i for i, c in enumerate(s['columns'])}, module=__name__)
           for k,s in SECTIONS.items() if 'columns' in s}
globals().update({t.__name__: t for t in COLUMNS.values()})
CATEGORY_NAMES = MappingProxyType({
    k: (None, *SCHEMA[k]) for k in
    ('units', 'monsters', 'champions', 'projectiles', 'summoners', 'indicators', 'target_sources')
})
ALL = (1<<10)-1
FIXED = {name: tuple(spec['dims']) for name,spec in SECTIONS.items() if spec.get('dims')}
WORLD = {name: tuple(spec['world_dims']) for name,spec in SECTIONS.items() if 'world_dims' in spec}
FIXED.update(WORLD)
FIXED.update(meta_teams=(2,), meta_seats=(10,), meta_heroes=(2,10))
LENGTHS = {name: int(np.prod(shape)) for name,shape in FIXED.items()}
DYNAMIC = dict(live=('unit_values','meta_units'), shot=('shot_values','meta_projectiles'),
               area=('area_values','meta_areas'), event=('events',), death=('meta_deaths',), ghost=('ghosts',),
               inactive=('inactive',))
VARIABLE = tuple(key for section in DYNAMIC.values() for key in section)
PERMITTED = set(FIXED) | set(VARIABLE) | {'merge','results','receipts'}
TYPES = {name: np.dtype([(field, '<'+fmt, (n,)) if n>1 else (field, '<'+fmt)
                        for field,fmt,n in spec['fields']])
         for name,spec in {**SECTIONS, **SCHEMA['compatibility']}.items()}
EMPTY = {k: np.frombuffer(b'', dtype=t) for k,t in TYPES.items()}


VERSION=(SCHEMA['major'],SCHEMA['minor'])
PLAYER_API_VERSION = 3
STAMP=hashlib.sha256(SCHEMA_BYTES).digest()
HEADER=struct.Struct(SCHEMA['header'])
DIR=struct.Struct('<4I')
LIMIT=SCHEMA['max_bytes']
PACK={name:struct.Struct(spec['format']) for name,spec in {**SECTIONS, **SCHEMA["compatibility"]}.items()}
IDS={name:spec['id'] for name,spec in SCHEMA['sections'].items()}
NAMES={n:name for name,n in IDS.items()}
assert all(t.itemsize==PACK[k].size for k,t in TYPES.items())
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
    revision:int=0
    submitted:int=0
    released:bool=False
    checked_out:bool=False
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

def readonly(a):
    a.flags.writeable = False
    return a


def _prefix(count):
    # Always widen before accumulating indices, including for malformed packets.
    return (np.cumsum(count, dtype=np.int64).reshape(count.shape) - count).astype(np.int64, copy=False)


@lru_cache(maxsize=1)
def _blank_buffer():
    # An explicitly unobserved batch has no numeric bytes on the wire.
    # These read-only zero views let legacy callers retain fixed shapes.
    return bytes(256 * max(TYPES[k].itemsize * length for k,length in LENGTHS.items()))


def checked_tables(n, sections):
    """Validate fixed counts and dynamic bounds before taking any world slices."""
    if (not n or len(sections.get('results', ())) != n or len(sections.get('merge', ())) != 1
            or not PERMITTED.issuperset(sections)):
        raise ValueError('missing or unexpected batch section')
    s = dict(sections)
    for key in (*VARIABLE, 'receipts'):
        s.setdefault(key, EMPTY[key])
    res = s['results']
    if (int(res['command_count'].sum()) != len(s['receipts']) or
            (res['mask'] > ALL).any() or (res['status'] * res['mask']).any()):
        raise ValueError('invalid receipt count or seat mask')
    if not (set(sections) & FIXED.keys()):
        if res['mask'].any() or not set(sections) <= {'merge','results','receipts'} or n>256:
            raise ValueError('malformed status-only response')
        for name,length in LENGTHS.items():
            s[name] = np.frombuffer(_blank_buffer(), dtype=TYPES[name],count=n*length)
    elif s['merge']['overflow'][0]:
        raise ValueError('unexpected observation on overflow')
    for name,length in LENGTHS.items():
        if len(s.get(name, ())) != n*length:
            raise ValueError('wrong number of '+name+' rows')
    team = s['meta_teams']
    for segment,names in DYNAMIC.items():
        count = team[segment+'_count']
        start = team[segment+'_start']
        # A zero-length interval can also use the local world origin.
        total = len(s[names[0]])
        if (any(len(s[k]) != total for k in names[1:]) or
                int(count.sum()) != total or
                (start > total).any() or
                ((start != _prefix(count)) & (count != 0)).any()):
            raise ValueError('invalid '+segment+' interval')
    mixed = team['unit_count']
    if (int(mixed.sum()) != len(s['meta_units']) + len(s['inactive']) +
            np.count_nonzero(s['meta_heroes']['present']) or
            ((team['unit_start'] != _prefix(mixed)) & (mixed!=0)).any()):
        raise ValueError('invalid compatibility index')
    _validate_public(s)
    return s


def _validate_public(s):
    count = s['kill_feed_count']['value']
    cap = LENGTHS['kill_feed']
    if (count > cap).any() or ((count != 0) & (s['results']['mask'] == 0)).any():
        raise ValueError('invalid public feed count')
    for world in np.flatnonzero(count):
        start = world*cap
        prev = 5.
        for killer,victim,mask,age in s['kill_feed'][start:start+int(count[world])].tolist():
            if not 0 <= age <= prev or age >= 5. or not _credit_valid(killer,victim,mask):
                raise ValueError('invalid public kill')
            prev = age
    records = s['meta_deaths']
    if not len(records):
        return
    teams = s['meta_teams']
    owner = np.repeat(np.arange(len(teams)), teams['death_count'].astype(np.intp))
    last = -1
    for (index,death_id,killer,victim,mask),t in zip(records.tolist(),owner,strict=True):
        begin = int(teams['event_start'][t])
        if (not begin <= index < begin+int(teams['event_count'][t]) or index <= last
                or s['events'][index]['kind'] != DEATH_CODE or not death_id or victim >= 10
                or (killer != 255 and not _credit_valid(killer,victim,mask))
                or (killer == 255 and mask & ~(31 << (5*(1-victim//5))))):
            raise ValueError('invalid hero death in team event stream')
        last = index


DEATH_CODE = SCHEMA['events'].index('Death')


def _credit_valid(killer, victim, mask):
    if killer >= 10 or victim >= 10 or killer//5 == victim//5:
        return False
    return mask & ~((31 << (5*(killer//5))) & ~(1<<killer)) == 0


@dataclasses.dataclass(frozen=True, slots=True)
class Metadata:
    world: np.ndarray
    seats: np.ndarray
    teams: np.ndarray
    heroes: np.ndarray
    units: np.ndarray
    projectiles: np.ndarray
    areas: np.ndarray
    ghosts: np.ndarray
    inactive: np.ndarray
    events: np.ndarray
    receipts: np.ndarray
    deaths: np.ndarray


@dataclasses.dataclass(frozen=True, slots=True)
class Observation:
    layout: str
    meta: Metadata
    winner: np.ndarray
    team_kills: np.ndarray
    kill_feed: np.ndarray
    kill_feed_count: np.ndarray
    self_state: np.ndarray
    skills: np.ndarray
    inventory: np.ndarray
    summoners: np.ndarray
    attack_target: np.ndarray
    attack_target_mask: np.ndarray
    heroes: np.ndarray
    ally_r_ready: np.ndarray
    units: np.ndarray
    units_start: np.ndarray
    units_count: np.ndarray
    projectiles: np.ndarray
    projectiles_start: np.ndarray
    projectiles_count: np.ndarray
    areas: np.ndarray
    areas_start: np.ndarray
    areas_count: np.ndarray
    tick: np.ndarray
    done: np.ndarray
    status: np.ndarray
    valid: np.ndarray
    active_world_indices: np.ndarray
    event_valid: np.ndarray
    dropped: int
    overflow: bool


def observation(s, active, event_valid, dropped, overflow):
    world = s['results']
    n = len(world)
    teams = s['meta_teams'].reshape(n,2)
    meta = Metadata(world, s['meta_seats'].reshape(n,10), teams,
                    s['meta_heroes'].reshape(n,2,10), s['meta_units'],
                    s['meta_projectiles'], s['meta_areas'], s['ghosts'],
                    s['inactive'], s['events'], s['receipts'], s['meta_deaths'])
    def fixed(name):
        return s[name]['values'].reshape(n, *FIXED[name], -1)
    def flags(name):
        return s[name]['value'].view(np.bool_).reshape(n,*FIXED[name])
    def packed(name, prefix):
        return (s[name]['values'], readonly(teams[prefix+'_start'].astype(np.int64)),
                readonly(teams[prefix+'_count'].astype(np.int64)))
    return Observation(
        SCHEMA['layout'], meta, world['winner'], s['team_kills']['values'],
        s['kill_feed'].reshape(n,*WORLD['kill_feed']), s['kill_feed_count']['value'],
        fixed('self_state'), fixed('skills'), fixed('inventory'),
        fixed('summoners'), fixed('attack_target'), flags('attack_target_mask'),
        fixed('heroes'), flags('ally_r_ready'), *packed('unit_values','live'),
        *packed('shot_values','shot'), *packed('area_values','area'), world['tick'],
        readonly((world['winner'] != 2**32-1) | (world['truncated']!=0)),
        world['status'], readonly((world['status']==0) & (world['mask']==ALL)),
        readonly(np.asarray(active, dtype=np.int64)), readonly(event_valid), dropped, overflow)


@lru_cache(maxsize=None)
def _copy_plan(dst, src):
    """Collapse adjacent compatibility fields into opaque byte spans once."""
    groups = []
    for name in src.names:
        if name not in dst.fields:
            continue
        a, start = src.fields[name][:2]
        b, end = dst.fields[name][:2]
        if a != b:
            raise EngineError('mismatched field type: '+name)
        if groups and (start,end)==(groups[-1][0]+groups[-1][2],groups[-1][1]+groups[-1][2]):
            groups[-1][2] += a.itemsize
        else:
            groups.append([start,end,a.itemsize])
    return tuple((a,b,np.dtype(f'V{size}')) for a,b,size in groups)


def _fields(to, src, indices=slice(None)):
    if not src.size:
        return
    for a,b,dtype in _copy_plan(to.dtype,src.dtype):
        # Both tables use little-endian, packed scalar fields. Copies include
        # exact integers and original bits for floats, including negative zero.
        right = np.ndarray(src.shape,dtype,buffer=src,offset=a,strides=src.strides)
        left = np.ndarray(to.shape,dtype,buffer=to,offset=b,strides=to.strides)
        left[indices] = right


@lru_cache(maxsize=None)
def _missing_fields(dst, src, columns):
    return [(c.name.lower(),int(c)) for c in columns
            if c.name.lower() in dst.fields and c.name.lower() not in src.fields]


def _fill(to, values, columns, src, indices=slice(None)):
    for name, field in _missing_fields(to.dtype,src.dtype,columns):
        to[name][indices] = values[..., field]


def _combine_dtype(name, side_table, values, columns):
    out = np.empty(side_table.shape, dtype=TYPES[name])
    _fill(out, values, columns, side_table)
    _fields(out, side_table)
    return readonly(out)


class Projections:
    """LSB 2.2 record dtypes reconstructed only when an old consumer requests one."""
    @cached_property
    def seats(self):
        n = len(self.results)
        s = self._sections
        return _combine_dtype('seats', s['meta_seats'], s['self_state']['values'],
                              COLUMNS['self_state']).reshape(n,10)

    @cached_property
    def teams(self):
        n = len(self.results)
        s = self._sections
        out = np.zeros((n,2), dtype=TYPES['teams'])
        _fields(out, s['meta_teams'].reshape(n,2))
        heroes = s['heroes']['values'].reshape(n,2,10,-1)
        ready = s['ally_r_ready']['value'].reshape(n,2,5)
        cols = COLUMNS['heroes']
        for side in range(2):
            # Relative rows -> absolute public seats, without guessing names.
            h = heroes[:,side] if not side else np.roll(heroes[:,side],5,axis=1)
            target = out[:, side]
            mask = self.results['mask'] & (31 << (5*side))
            target['tab_champions'] = h[:,:,cols.CHAMPION].astype(np.uint32) - np.uint32(1)
            target['tab_champions'][mask == 0] = 0
            target['tab_items'] = h[:,:,cols.ITEM_0:cols.ITEM_5+1].reshape(n,60)
            target['cast_slot'] = h[:,:,cols.CAST_SLOT] * h[:,:,cols.VISIBLE]
            target['kills'][mask!=0] = s['team_kills']['values'][mask!=0]
            target['ally_ultimate_ready'] = ready[:,side] @ (1<<np.arange(side*5, side*5+5))
        return readonly(out)

    @cached_property
    def units(self):
        s = self._sections
        teams = s['meta_teams']
        start = teams['unit_start']
        out = np.zeros(int(teams['unit_count'].sum()), dtype=TYPES['units'])
        out['seat'] = out['champion'] = NA
        seen = np.zeros(len(out),dtype=np.uint8)
        for name, values, count in (('meta_units','unit_values','live_count'),
                                     ('inactive',None,'inactive_count'),
                                     ('meta_heroes','heroes',None)):
            src = s[name]
            if count:
                group = np.repeat(np.arange(len(teams)), teams[count].astype(np.intp))
                if values:
                    data = s[values]['values']
            else:
                which = np.flatnonzero(src['present'])
                src = src[which]
                group = which//10
                data = s[values]['values'][which]
            if (src['ordinal']>=teams['unit_count'][group]).any():
                raise EngineError('unit ordinal outside its own team')
            indices = start[group] + src['ordinal']
            seen[indices] = 1
            if values:
                _fill(out, data, COLUMNS['unit_values'], src, indices)
            _fields(out, src, indices)
        if not seen.all():
            raise EngineError("duplicate unit ordinal")
        return readonly(out)

    @cached_property
    def missiles(self):
        s = self._sections
        return _combine_dtype('missiles', s['meta_projectiles'], s['shot_values']['values'],
                              COLUMNS['shot_values'])

    @cached_property
    def areas(self):
        s = self._sections
        return _combine_dtype('areas', s['meta_areas'], s['area_values']['values'],
                              COLUMNS['area_values'])


class ObservationOverflow(BatchError):
    """Step already committed. Only results and receipts fit. Never resubmit."""
    def __init__(self, frame):
        self.batch = frame
        self.codes = [reason(k) for k in frame.results['status']]
        EngineError.__init__(self, "Observation exceeds 64 MiB. Read .batch, then observe smaller groups.")


class Batch(Projections):
    """Single-storage response. The old record arrays are lazy projections."""
    def __init__(self,n,sections,*,op='observe'):
        try:
            self._sections = checked_tables(n, sections)
        except ValueError as exc:
            raise EngineError(str(exc)) from exc
        self.results = self._sections['results']
        self.merge = self._sections['merge'][0]
        self.overflow = bool(self.merge['overflow'])
        self._meta_teams = self._sections['meta_teams'].reshape(n, 2)
        for name in ('events','ghosts','receipts'):
            setattr(self,name,self._sections[name])
        self.dropped = 0
        self.active = np.arange(n, dtype=np.int64)
        self.event_valid = ((self.results['mask'][:,None] & np.array((31,992),dtype=np.uint32)) != 0
                            if op != 'observe' else np.zeros((n,2),dtype=bool))

    @cached_property
    def raw(self):
        return observation(self._sections,self.active,self.event_valid,self.dropped,self.overflow)

    def _slice(self,row,seat,name,field):
        if not 0<=seat<10 or not 0<=row<len(self.results):raise IndexError()
        if not int(self.results[row]['mask']) & 1<<seat:raise PermissionError("seat not requested")
        team=self._meta_teams[row,seat//5]
        start=int(team[field+'_start'])
        return getattr(self,name)[start:start+int(team[field+'_count'])]
    def entities(self,row,seat):return self._slice(row,seat,'units','unit')
    def projectiles(self,row,seat):return self._slice(row,seat,'missiles','shot')
    def zones(self,row,seat):return self._slice(row,seat,'areas','area')
    def since(self,row,seat):return self._slice(row,seat,'events','event')
    def last_seen(self,row,seat):return self._slice(row,seat,'ghosts','ghost')

def compose(views, *, active, results=None, event_valid=None, receipts=None,
            dropped=0, overflow=False):
    """Rebase disjoint teams, skipped finals or failed rows. Off the hot path.

    Each reference is (batch, world index) or None. A successful event stream
    comes only from this Step. Supplemental Observe can restore state but
    cannot reconstruct an unacknowledged scoring interval.
    """
    n = len(views)
    s = {k: np.zeros(n*count, dtype=TYPES[k]) for k,count in LENGTHS.items()}
    fresh = set(range(n)) if results is None else set(range(n)).difference(active)
    if results is None:
        results = np.zeros(n, dtype=TYPES['results'])
        results['winner'] = results['rejected_index'] = NA
    world = results.copy()
    if event_valid is None:
        event_valid = np.zeros((n,2), dtype=bool)
    s['results'] = world
    s['receipts'] = receipts if receipts is not None else EMPTY['receipts']
    s['merge'] = np.zeros(1, dtype=TYPES['merge'])
    chunks = {name: [] for name in VARIABLE}
    cursor = {name: 0 for name in DYNAMIC}
    cursor['unit'] = 0
    for i,teams in enumerate(views):
        world['mask'][i] = 0
        copied_world = False
        for side,ref in enumerate(teams):
            index = 2*i + side
            dst = s['meta_teams'][index]
            if ref is not None and not world['status'][i]:
                batch, row = ref
                if i in fresh:
                    src = batch.results[row]
                    for k in ('match_id','generation','tick','winner','truncated'):
                        world[k][i] = src[k]
                if any(world[k][i]!=batch.results[row][k] for k in ('match_id','generation','tick')):
                    raise EngineError('different world or tick while joining observations')
                world['mask'][i] |= int(batch.results[row]['mask']) & (31<<(5*side))
                parts = batch._sections
                for k,qty in LENGTHS.items():
                    if k in WORLD:
                        if not copied_world:
                            s[k][i*qty:(i+1)*qty] = parts[k][row*qty:(row+1)*qty]
                        continue
                    width = qty//2
                    start = (2*row+side)*width
                    s[k][index*width:(index+1)*width] = parts[k][start:start+width]
                copied_world = True
                if not event_valid[i, side]:
                    dst['death_count'] = 0
                    dst['event_count'] = 0
                    dst['first_event'] = dst['next_event']
                for segment,keys in DYNAMIC.items():
                    count = int(dst[segment+'_count'])
                    if count:
                        start = int(dst[segment+'_start'])
                        for k in keys:
                            chunk = parts[k][start:start+count]
                            if k == 'meta_deaths':
                                chunk = chunk.copy()
                                chunk['event_row'] -= dst['event_start']
                                chunk['event_row'] += cursor['event']
                            chunks[k].append(chunk)
            for segment in cursor:
                dst[segment+'_start'] = cursor[segment]
                cursor[segment] += int(dst[segment+'_count'])
    for k,parts in chunks.items():
        s[k] = np.concatenate(parts) if parts else EMPTY[k]
    for x in s.values():
        readonly(x)
    frame = Batch(n,s)
    frame.active = np.asarray(active, dtype=np.int64)
    frame.event_valid = event_valid
    frame.dropped = dropped
    frame.overflow = overflow
    return frame


def detached(batch, row):
    """One terminal World never pins the complete active cohort."""
    result = batch.results[row:row+1]
    valid = batch.event_valid[row:row+1].copy()
    receipts = batch.receipts[batch.receipts['world']==result['match_id'][0]]
    return compose([[(batch,row),(batch,row)]], active=[0], results=result,
                   event_valid=valid, receipts=receipts)


def joined_snapshot(cache, step, failed):
    """Combine optional step results with cached views for all original indices."""
    n = len(cache)
    views = [[None if v is None or i in failed else (v.batch,v.row) for v in sides]
             for i,sides in enumerate(cache)]
    if step is None:
        return compose(views, active=range(n))
    active, rows, streams, receipts, dropped, overflow = step
    results = np.zeros(n,dtype=TYPES['results'])
    results['rejected_index'] = NA
    results[active] = rows
    valid = np.zeros((n,2),dtype=bool)
    valid[active] = streams
    return compose(views,active=active,results=results,event_valid=valid,
                   receipts=receipts,dropped=dropped,overflow=overflow)


def step_metadata(batch, active):
    # Do not retain the full previous response via a short structured slice.
    if batch is None:
        return [], EMPTY['results'], np.zeros((0,2),bool), EMPTY['receipts'], 0, False
    return (active,batch.results.copy(),batch.event_valid.copy(),
            batch.receipts.copy(),batch.dropped,batch.overflow)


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
    def published(cls,threads=12,*,manifest=ROOT/'play/version.json'):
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
                    or release['a']!=PLAYER_API_VERSION or data['schema']!=1 or data['tick_ms']!=self.tick_ms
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

    def __init__(self,threads=12,executable=None):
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
            if self.info.get("layout") != SCHEMA["layout"] or self.info.get('champions')!=names or len(self.info.get('roster',()))!=10:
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
        header=HEADER.pack(b'LSB5',*VERSION,stamp,self.rules,self._id,size,count,OPS[op],len(table),0)
        packet=b''.join([header,*table,*sections.values()])
        proc=self._proc
        proc.stdin.write(packet)
        proc.stdin.flush()
        self.bytes_sent+=len(packet)
        raw=proc.stdout.read(HEADER.size)
        if len(raw)!=HEADER.size:raise EngineError(f"pipe closed, exit code {proc.poll()}")
        magic,major,minor,schema,rules,ident,n,worlds,operation,num,status=HEADER.unpack(raw)
        if n>LIMIT or num>len(SECTIONS) or num*DIR.size>n:raise EngineError("bad return size")
        data=proc.stdout.read(n)
        read=perf_counter_ns()
        self.last_transport_ns=read-start
        self.bytes_received+=len(raw)+len(data)
        if magic != b'LSB5' or (major,minor) != VERSION:
            raise EngineError(f"Expected LSB {VERSION[0]}.{VERSION[1]}, received {magic!r} {major}.{minor}. "
                              "Use the matching Python package and sim-host executable.")
        if len(data)!=n or ident!=self._id or operation!=OPS[op]:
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
        if self._proc.stdin.closed:raise EngineError("host closed")
        if w.released:raise EngineError("world released")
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
        w.revision+=1
        w.generation=int(row['generation'])
        w._tick=0;w.winner=None;w.truncated=False;w.epoch=[1]*10;w.seq=[0]*10;w.after=[0,0]
    def transfer(self,w,seat):
        e=self._one('transfer',w,seat)['bytes'].tobytes()
        w.revision+=1
        w.epoch[seat]=int.from_bytes(e,'little')
        w.seq[seat]=0
        return w.epoch[seat]
    def release(self,w):
        self._one('close',w)
        w.released=True
        w.revision+=1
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
        if len(data)<88 or data[:4]!=b'LRP3' or int.from_bytes(data[48:52],'little')!=2:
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
        decoded=perf_counter_ns()
        frame=Batch(len(worlds),output,op=op)
        self.last_decode_ns+=perf_counter_ns()-decoded
        for i,(w,row) in enumerate(zip(worlds,frame.results,strict=True)):
            if (int(row['match_id']),int(row['generation'])) != (w.match_id,w.generation):
                raise EngineError('incorrect world route')
            if row['status']:continue
            w.winner=None if row['winner']==NA else ('Blue','Red')[int(row['winner'])]
            w.truncated=bool(row['truncated'])
            if op=='observe':continue
            w._tick=int(row['tick'])
            if op == 'submit':
                w.submitted += 1
            else:
                w.revision += 1
            for side in (0,1):
                if int(row["mask"])&(31<<(side*5)):
                    info=frame._meta_teams[i,side]
                    frame.dropped+=max(0,int(info['first_event'])-w.after[side]-1)
                    w.after[side]=int(info['next_event'])-1
        if frame.overflow:raise ObservationOverflow(frame)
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
                stream=ForegroundStream(sock,token)
                w.checked_out=True
                w.revision+=1
                return stream
            except Exception:
                self._one('detach',w)
                w.revision+=1
                raise
    def detach(self,w,stream):
        # End the peer's blocking read before waiting for the foreground join.
        stream.close()
        report=json.loads(self._one('detach',w)['bytes'].tobytes())
        w.checked_out=False
        w.revision+=1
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
