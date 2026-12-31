"""Benchmark arm B. Project the frozen LSB 2.2 structured batch using only NumPy.

This separate oracle runs outside the player API. It uses the ALREADY filtered
team frames, never the other team's seats to fill fog or missing names. One
matrix per team, all ten HUDs. The V6 tests compare this result with the pipe.
"""
from types import SimpleNamespace
import numpy as np

NA = 2**32-1
NAMES = ('heroes', 'self_state', 'ally_r_ready', 'skills', 'inventory', 'summoners',
         'attack_target', 'attack_target_mask', 'units', 'projectiles', 'areas',
         'units_start', 'units_count', 'projectiles_start', 'projectiles_count',
         'areas_start', 'areas_count', 'tick')


def _relative(absolute, team):
    return np.where(absolute == 2, 3, np.where(absolute == team%2, 1, 2))


def _start(count):
    return np.cumsum(count, dtype=np.int64).reshape(count.shape)-count


def _public(v):
    return np.where(v==NA, 0, v+np.uint32(1))


def _visuals(content):
    out = np.zeros((len(content['abilities'])+1,5,9), np.float32)
    for i, kit in enumerate(content['abilities'],1):
        for j, spell in enumerate(kit['spells'],1):
            shape = spell.get('indicator')
            if shape:
                s = spell['stats']
                row = out[i,j]
                row[0] = j
                row[1] = ('ring','cone','line').index(shape)+1
                if shape == 'line':
                    row[7:9] = (s['range'][0], 2*s['radius'][0])
                else:
                    row[4] = s['radius'][0]
                    if shape == 'ring':
                        row[5] = s['inner'][0]
                    else:
                        row[6] = s['angle'][0]
    return out


class Reference:
    def __init__(self, content):
        self.ms = content['tick_ms']
        self.visuals = _visuals(content)

    def __call__(self,b):
        n = len(b.results)
        tick = b.results['tick'].astype(np.int64)
        a = b.seats
        teams = b.teams.ravel()
        groups = np.arange(2*n)
        view = lambda kind: np.repeat(groups, teams[kind+'_count'].astype(np.intp))
        def cd(until):
            t = tick.reshape((n,)+(1,)*(until.ndim-1))
            return np.maximum(until-t,0)*self.ms/1000.
        z = SimpleNamespace(tick=tick)
        heroes = np.zeros((2*n,10,33),np.float32)
        absolute = (np.arange(10)+5*groups[:,None])%10
        heroes[:,:,9] = np.repeat([1,2],5)
        heroes[:,:,12] = _public(teams['tab_champions'][groups[:,None],absolute])
        heroes[:,:,13:19] = teams['tab_items'].reshape(2*n,10,6)[groups[:,None],absolute]
        z.ally_r_ready = ((teams['ally_ultimate_ready'][:,None] >> absolute[:,:5]) & 1).astype(bool).reshape(n,2,5)

        v = b.units
        group = view('unit')
        live = v['hp']>0
        hero = v['seat']!=NA
        values = np.empty((len(v),12),np.float32)
        for i,name in enumerate(('x','y','hp','max_hp','mana','max_mana','shield','magic_shield','level')):
            values[:,i] = v[name]
        values[:,9] = _relative(v['team'],group)
        values[:,10] = v['kind']+1
        values[:,11] = _public(v['monster'])
        visible = hero & live
        g = group[visible]
        seat = v['seat'][visible]
        j = (seat+g*5)%10
        heroes[g,j,:12] = values[visible]
        heroes[g,j,29] = 1
        slots = teams['cast_slot'][g,seat]
        if slots.any():
            pick = slots>0
            gg, jj, ss = g[pick], j[pick], seat[pick]
            cue = self.visuals[heroes[gg,jj,12].astype(np.intp),slots[pick]]
            face = teams['cast_facing'].reshape(2*n,10,2)[gg,ss]
            direction = cue[:,1]>1
            cue[direction,2:4] = face[direction]
            cue[direction & ~face.any(axis=1)] = 0
            cue[:,0] = slots[pick]
            heroes[gg,jj,19:28] = cue
        if len(b.ghosts):
            gg = view('ghost')
            jj = (b.ghosts['seat']+5*gg)%10
            for k,name in ((0,'x'),(1,'y'),(2,'hp'),(8,'level')):
                heroes[gg,jj,k] = b.ghosts[name]
            heroes[gg,jj,30] = 1
            heroes[gg,jj,31] = (tick[gg//2]-b.ghosts['tick'])*self.ms/1000.
        z.heroes = heroes.reshape(n,2,10,33)
        keep = ~hero & live
        z.units = values[keep]
        z.units_count = np.bincount(group[keep], minlength=2*n).reshape(n,2).astype(np.int64)
        z.units_start = _start(z.units_count)
        z.projectiles = np.empty((len(b.missiles),7),np.float32)
        z.areas = np.empty((len(b.areas),4),np.float32)
        for prefix,rows,data,names in (
                ('shot', b.missiles, z.projectiles, ('x','y','dx','dy','speed')),
                ('area', b.areas, z.areas, ('x','y','radius'))):
            for col,k in enumerate(names):
                data[:,col] = rows[k]
            data[:,len(names)] = _relative(rows['team'],view(prefix))
        z.projectiles[:,6] = b.missiles['kind']+1
        for key,src in (('projectiles','shot'), ('areas','area')):
            for suffix in ('_start','_count'):
                setattr(z,key+suffix,b.teams[src+suffix].astype(np.int64))

        hud = np.empty((n,10,28),np.float32)
        for i,k in enumerate('x y hp max_hp mana max_mana gold ad bonus_ad ap armor mr attack_speed attack_range ms crit'.split()):
            hud[:,:,i]=a[k]
        hud[:,:,16] = heroes[:,:5,12].reshape(n,10)
        for i,k in enumerate(('level','kills','deaths','assists','cs'),17):
            hud[:,:,i]=a[k]
        need = a['next_level_xp']
        hud[:,:,22] = np.clip(np.divide(100.*a['xp'].astype(float),need,where=need>0,
                                         out=np.full((n,10),100.)),0,100)
        hud[:,:,23] = a['skill_points']
        hud[:,:,24] = a['wards']
        for i,k in enumerate(('respawn','recall','ward_ready'),25):
            hud[:,:,i]=cd(a[k])
        z.self_state = hud
        z.skills = np.stack((a['rank'],cd(a['ready'])),-1).astype(np.float32)
        z.inventory = np.stack((a['items'],cd(a['item_ready'])),-1).astype(np.float32)
        z.summoners = np.zeros((n,10,2,4),np.float32)
        z.summoners[:,:,:,0] = (1,2)
        z.summoners[:,:,0,1] = cd(a['flash_ready'])
        z.summoners[:,:,1,1] = cd(a['heal_ready'])
        z.summoners[:,2::5,1,:] = z.summoners[:,2::5,0,:]
        z.summoners[:,2::5,0,0] = 3
        z.summoners[:,2::5,0,1] = cd(a['smite_ready'][:,2::5])
        z.summoners[:,2::5,0,2] = a['smites'][:,2::5]
        z.summoners[:,2::5,0,3] = 1

        # Resolve locked target first, using a team-local dense join. Slot is
        # only a temporary lookup. Compare generation, team and attackability.
        mine = hero & (v['team']==group%2)
        own = group[mine]*5+v['seat'][mine]%5
        locked = np.full((n*10,2),NA,np.uint32)
        locked[own,0] = v['locked_target'][mine]
        locked[own,1] = v['locked_generation'][mine]
        windup = locked[:,0]!=NA
        a = a.ravel()
        valid = (windup | (a['order']==4)) & (a['hp']>0)
        target = np.zeros((n*10,8),np.float32)
        if valid.any():
            mask = np.flatnonzero(valid)
            ids = np.where(windup,locked[:,0],a['order_target'])[mask]
            gens = np.where(windup,locked[:,1],a['order_generation'])[mask]
            # Rows need no global sort. Match only within the requested view.
            base = teams['unit_start'][mask//5,None]
            total = teams['unit_count'][mask//5,None]
            step = np.arange(total.max())
            ix = base + np.minimum(step,total-1)
            match = ((step<total) & (v['id'][ix]==ids[:,None]) &
                     (v['generation'][ix]==gens[:,None]) & live[ix] & (v['can_target'][ix]!=0))
            rows,cols = np.nonzero(match)
            take, dest = ix[rows,cols], mask[rows]
            target[dest,:4] = values[take,:4]
            target[dest,4] = np.where(windup[dest],1,2)
            target[dest,5] = values[take,10]
            target[dest,6] = _public(v['champion'][take])
            target[dest,7] = values[take,11]
        z.attack_target = target.reshape(n,10,8)
        z.attack_target_mask = z.attack_target[:,:,4]>0
        return z
