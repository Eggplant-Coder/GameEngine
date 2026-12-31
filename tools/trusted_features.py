"""Read-only R006 benchmark probe. No policy, optimizer, callbacks or training.

Pack a selected set of public rows in the frozen consumer's exact field order.
This is instrumentation for measuring stage boundaries, not a runtime adapter.
No scaler, sort, selection or count is allowed to read raw internal metadata.
"""
import numpy as np


def _take(data, start, count, w, t):
    n = count[w,t].astype(np.intp)
    g = np.repeat(np.arange(len(w)), n)
    i = np.arange(len(g)) + (start[w,t]+n-n.cumsum())[g]
    return g, data[i]


def _alphabet(keys):
    return np.array([0]+[sorted(keys).index(x)+1 for x in keys], np.int32)


class FrozenInputs:
    """Compare real observations to R006 History.pack, with recorded world XY."""
    def __init__(self, lab, names, count, seats):
        self.lab = lab
        self.w = np.repeat(np.arange(count),len(seats))
        self.s = np.tile(seats,count)
        self.n = len(self.s)
        self.t, self.j = np.divmod(self.s,5)
        self.r = np.arange(self.n)
        self.ix = np.tile([1,2,3,0,4,6,7,8,5,9], (self.n,1))
        pos = np.array([3,0,1,2,4])[self.j]
        self.ix[self.r,pos] = self.ix[:,0]
        self.ix[:,0] = self.j
        self.role = np.eye(5)[np.array([3,0,1,2,4])[self.ix%5]]
        self.hp_delta = np.full(self.n, np.inf)
        self.loss = np.full(self.n,-1,dtype=np.int64)
        self.spawn = np.array([[v['x'],v['y']] for v in lab.CFG['geometry']['spawns']])[self.t]
        self.price = np.zeros((len(names['champions'])+1,4,6),np.float64)
        for i,h in enumerate(lab.NAMES):
            if i not in lab.HERO_IDS:
                continue
            for j,spell in enumerate(lab.KITS[h.lower()]):
                v = spell['cost']
                if isinstance(v,dict):
                    v = v['mana']
                for level in range(1,6):
                    self.price[i+1,j,level] = v[min(level,len(v))-1]
        self.item_ids = np.zeros(65536, np.int32)
        for i,k in enumerate(lab.CFG['items']):
            self.item_ids[k['id']]=i+1
        self.monsters = len(names['monsters'])
        self.champ = _alphabet(names['champions'])
        self.kinds = _alphabet(names['units'])
        self.shots = _alphabet(names['projectiles'])

    def _hud(self,d,m):
        w,s,t = self.w,self.s,self.t
        x = np.empty((self.n,57),np.float32)
        a = d.attack_target[w,s].astype(np.float64)
        skills = d.skills[w,s].astype(np.float64)
        items = d.inventory[w,s]
        summ = d.summoners[w,s,:,1]
        hp = m[:,2]
        x[:,:2] = m[:,:2]
        x[:,2] = hp/np.maximum(1,m[:,3])
        x[:,3:5] = m[:,2:4]/1000
        x[:,5] = m[:,4]/np.maximum(1,m[:,5])
        x[:,6:11] = m[:,7:12]/100
        x[:,11] = m[:,12]
        x[:,12:14] = m[:,13:15]/[600,500]
        x[:,14:17] = m[:,[15,17,22]]/[1,10,100]
        x[:,17:23] = m[:,[6,21,18,19,20,23]]/[1000,10,5,5,5,3]
        x[:,23:27] = skills[:,:,0]/5
        x[:,27:31] = np.minimum(skills[:,:,1]/10,3.)
        x[:,31:33] = summ/300
        x[:,33:37] = m[:,[27,24,25,26]]/[120,2,30,8]
        x[:,37] = (items[:,:,0]!=0).sum(1)/6
        x[:,38] = (items[:,:,0]==1055).any(1)
        x[:,39:45] = items[:,:,1]/120
        x[:,45] = d.attack_target_mask[w,s]
        x[:,46:48] = a[:,4,None]==[1,2]
        x[:,48] = a[:,5]==1
        x[:,49:51] = a[:,:2]
        x[:,51] = a[:,2]/np.maximum(1,a[:,3])
        tick = d.tick[w].astype(np.int64)
        x[:,52] = tick*33/1000.
        x[:,53] = (items[:,:,0]==1054).any(1)
        delta = m[:,3]-m[:,2]
        self.loss[delta > self.hp_delta+.05] = tick[delta > self.hp_delta+.05]
        self.loss[hp<=0] = -1
        self.hp_delta = np.where(hp>0,delta,np.inf)
        x[:,54] = np.where(self.loss>=0,np.minimum(20.,(tick-self.loss)*.033),0)
        x[:,55] = self.loss>=0
        x[:,56] = 2*t-1

        legal = np.ones((self.n,19),bool)
        ranks = skills[:,:,0].astype(int)
        price = self.price[m[:,16].astype(int)[:,None],np.arange(4),ranks]
        legal[:,5:9] = (ranks>0) & (skills[:,:,1]==0) & (m[:,4,None]+1e-6>=price)
        legal[:,9:11] = summ==0
        legal[:,11] = (m[:,24]>0) & (m[:,27]==0)
        limits = np.broadcast_to(np.minimum(5,(m[:,17,None]+1)//2),ranks.shape).copy()
        limits[:,3] = (m[:,17,None] >= [6,11,16]).sum(1)
        legal[:,13:17] = (m[:,23,None]>0)&(ranks<limits)
        legal[:,17:] = ((m[:,6]>=450) & (x[:,37]==0) &
                         (((m[:,:2]-self.spawn)**2).sum(1)<800**2))[:,None]
        legal[hp<=0,1:]=False
        return x,legal

    def _board(self,d,m,x):
        w,t,r = self.w,self.t,self.r
        a = d.heroes[w[:,None],t[:,None],self.ix].copy()
        # Dead owners still have a private HUD. Other dead rows do not gain
        # positions, timers or data from the other team.
        absent = a[:,0,29]==0
        a[absent,0,:6]=m[absent,:6]
        a[absent,0,8]=m[absent,17]
        inv = np.zeros((self.n,10,7),np.float32)
        inv[:,:,0] = a[:,:,12]
        inv[:,:,1:] = self.item_ids[a[:,:,13:19].astype(np.intp)]
        h = np.zeros((self.n,10,39),np.float32)
        h[:,0,0]=1
        h[:,:5,1]=1
        h[:,5:,2]=1
        h[:,:,3]=a[:,:,12]!=0
        h[:,:,4]=(a[:,:,9]==1)|(a[:,:,29]!=0)
        h[:,1:5,5] = d.ally_r_ready[w[:,None],t[:,None],self.ix[:,1:5]]
        h[:,1:5,6] = 1
        h[:,:,7:12]=self.role
        shown = (a[:,:,29]>0)|(a[:,:,30]>0)
        shown[:,0] = True
        h[:,:,12:14] = a[:,:,:2]
        diff = (a[:,:,:2]-m[:,None,:2])/1000
        diff[~shown]=0
        h[:,:,14:16]=diff
        h[:,:,16]=np.log1p(np.hypot(diff[:,:,0],diff[:,:,1]))
        h[:,:,17:23]=a[:,:,[2,3,4,6,7,8]]/[1000,1000,1000,500,500,10]
        h[:,:,23]=a[:,:,30]
        h[:,:,24]=np.minimum(a[:,:,31]/60,4.)
        h[:,:,25]=a[:,:,29]
        h[:,:,26:30]=a[:,:,19,None]==[1,2,3,4]
        h[:,:,30:33]=a[:,:,20,None]==[1,3,2]
        h[:,:,33:36]=a[:,:,[21,22,23]]/[1,1,1000]
        h[:,:,36]=(a[:,:,24]+a[:,:,27])/1000
        h[:,:,37:39]=a[:,:,[26,25]]/[1000,180]
        world = np.zeros((self.n,22),np.float32)
        world[:,0]=x[:,52]/600
        world[:,1:3]=t[:,None]==[0,1]
        world[:,3:5]=h[:,5:,3:5].sum(1)/5
        world[:,5]=h[:,1:5,5].sum(1)/4
        return inv,h,world

    def _objects(self,d,m,world):
        w,t = self.w,self.t
        g,rows = _take(d.units,d.units_start,d.units_count,w,t)
        ah = d.heroes[w,t]
        own = ah[:,:,29]!=0
        own[self.r,self.j]=False
        p,j = np.nonzero(own)
        champ = np.concatenate((np.zeros(len(g),int),ah[p,j,12].astype(int)))
        rows = np.concatenate((rows,ah[p,j,:12]),axis=0)
        g = np.concatenate((g,p))
        # Stable tie handling exactly follows the legacy public keys. No ID
        # or internal ordering is used to choose a model input row.
        kinds = rows[:,10].astype(int)
        order = np.lexsort((self.champ[champ],rows[:,9],self.kinds[kinds],
                            *rows[:,7::-1].T,g))
        g = g[order]
        row = rows[order].astype(float)
        champ = champ[order]
        kinds = kinds[order]
        u = np.zeros((self.n,144,44),np.float32)
        offset = np.zeros(self.n,np.intp)
        def place(groups):
            counts = np.bincount(groups,minlength=self.n)
            pos = np.arange(len(groups)) + (offset+counts-counts.cumsum())[groups]
            offset[:] += counts
            return pos
        loc = place(g)
        u[g,loc,:2] = row[:,:2]
        u[g,loc,2]=1
        u[g,loc,row[:,9].astype(int)+2]=1
        u[g,loc,6] = np.divide(row[:,2],row[:,3],out=np.zeros(len(g)),where=row[:,3]!=0)
        u[g,loc,7:9]=row[:,2:4]/1000
        u[g,loc,9]=row[:,4]/np.maximum(1,row[:,5])
        u[g,loc,10:13]=row[:,[8,6,7]]/[10,500,500]
        u[g,loc,18+kinds]=1
        name=(champ>0)&(champ<=10)
        u[g[name],loc[name],32+champ[name]]=1
        u[g,loc,43]=row[:,11]
        nonneutral = row[:,9]<=2
        side = (row[:,9].astype(int)-1)*8+6
        near = ((row[:,:2]-m[g,:2])**2).sum(1)<1450**2
        creep = nonneutral&(kinds>=2)&(kinds<=5)
        def tally(take,field,value):
            np.add.at(world,(g[take],side[take]+field),value if np.isscalar(value) else value[take])
        tally(creep,0,.02)
        tally(creep&near,1,.1)
        tally(creep&near,2,row[:,2]/5000)
        tally(creep&near,3,(row[:,2]<=m[g,7])/5)
        tally(nonneutral&(kinds==6),4,.1)
        tally(nonneutral&(kinds==6),5,row[:,2]/50000)
        tally(nonneutral&(kinds==1),6,.2)
        tally(nonneutral&(kinds==1),7,row[:,2]/10000)
        g,b = _take(d.projectiles,d.projectiles_start,d.projectiles_count,w,t)
        order = np.lexsort((b[:,5],self.shots[b[:,6].astype(int)],*b[:,4::-1].T,g))
        g,b = g[order],b[order]
        loc = place(g)
        u[g,loc,:2]=b[:,:2]
        u[g,loc,2+b[:,5].astype(int)]=1
        u[g,loc,13:15]=b[:,2:4]
        u[g,loc,15]=b[:,4]/2000
        u[g,loc,18]=b[:,6]==1
        u[g,loc,30]=1
        u[g,loc,43]=self.monsters+b[:,6]
        g,b = _take(d.areas,d.areas_start,d.areas_count,w,t)
        order = np.lexsort((*b[:,::-1].T,g))
        g,b=g[order],b[order]
        loc = place(g)
        u[g,loc,:2]=b[:,:2]
        u[g,loc,2+b[:,3].astype(int)]=1
        u[g,loc,16]=b[:,2]/600
        u[g,loc,31]=1
        g,j = np.nonzero(ah[:,:,30])
        b = ah[g,j]
        order = np.lexsort((self.champ[b[:,12].astype(int)],b[:,1],b[:,0],b[:,31],g))
        g,b = g[order],b[order]
        loc = place(g)
        u[g,loc,:2]=b[:,:2]
        u[g,loc,4]=1
        u[g,loc,7]=b[:,2]/1000
        u[g,loc,10]=b[:,8]/10
        u[g,loc,17]=np.minimum(b[:,31]/30,5)
        u[g,loc,32]=1
        name = (b[:,12]>0)&(b[:,12]<=10)
        u[g[name],loc[name],32+b[name,12].astype(int)]=1
        if offset.max()>144:
            raise ValueError('never truncate an object sequence')
        return u,np.arange(144)<offset[:,None]

    def pack(self,d,history):
        m = d.self_state[self.w,self.s].astype(np.float64)
        x,legal = self._hud(d,m)
        inv,h,world = self._board(d,m,x)
        u,mask = self._objects(d,m,world)
        x = np.concatenate((x,history.past.numpy().reshape(self.n,-1),
                            inv.reshape(self.n,-1),h.reshape(self.n,-1),world,
                            self.t[:,None].astype(np.float32)),axis=1)
        return tuple(self.lab.torch.from_numpy(v[None]) for v in (x,u,mask,legal))
