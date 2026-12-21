"""Refine the four local six-joint GLBs. Run offline with NumPy.
The first pass stores their rest pivots and palette so regeneration is idempotent.
Coordinates in metres, Y up, +Z forward. One indexed skinned draw per actor.
"""
from pathlib import Path
import hashlib
import json
import struct
import numpy as np
from math import sin, cos, pi, radians

MODELS = Path(__file__).resolve().parents[1]/'client/assets/models'
HEROES = ('darius','ezreal','vi','morgana')
SIDES = ((-1,'L'),(1,'R'))
iron, steel, silver, bone = '212139','526078','96b3d3','e7f3fc'
leather, gold, brass, sun = '492438','e9ae4a','975024','ffed99'
night, cyan, ice, plum = '15132b','00b9ea','abffff','58298e'
rose, ruby, violet = 'f63174','af162e','bc67ff'


def unit(v):
    return v/np.maximum(1e-10,np.linalg.norm(v,axis=-1,keepdims=True))


def rgb(c):
    return np.array(list(bytes.fromhex(c)),float) if isinstance(c,str) else np.asarray(c)


def tint(c, factor):
    return np.minimum(255,rgb(c)*factor)


def source(path, meta):
    if 'sourceRig' in meta:
        return meta['sourceRig']
    data=path.read_bytes()
    assert hashlib.sha256(data).hexdigest()==meta['output']['sha256']
    doc=json.loads(data[20:20+int.from_bytes(data[12:16],'little')])
    return dict(sha256=meta['output']['sha256'],
                joints=[n for n in doc['nodes'] if 'mesh' not in n],
                colors=[m['pbrMetallicRoughness']['baseColorFactor'][:3] for m in doc['materials']])


class Rig:
    def __init__(self, hero, src):
        self.hero=hero
        self.points,self.colors,self.faces,self.weights=[],[],[],[]
        self.nodes,self.pos,self.ids=[],{},{}
        self.palette=[np.array(c)*255 for c in src['colors']]
        joints=src['joints']
        for i,node in enumerate(joints):
            parent=next((n['name'] for n in joints if i in n.get('children',[])),None)
            self.joint(node['name'],parent,self.pos.get(parent,np.zeros(3))+node.get('translation',[0,0,0]))
        self.heavy=hero=='darius'
        self.winged=hero=='morgana'
        self.width=.42 if self.heavy else (.33 if hero=='vi' else .30)
        for s,k in SIDES:
            # Fit existing shoulder pivots to the widths of the four costumes.
            a='Arm'+k
            self.pos[a][0]=s*self.width
            self.nodes[self.ids[a]]['translation']=(self.pos[a]-self.pos['Torso']).tolist()
            self.joint('Elbow'+k,a,[s*self.width,1.225,0])
            self.joint('Grip'+k,'Elbow'+k,[s*self.width,.911,0])
            self.joint('Hip'+k,'Pelvis',[s*.145,.923,0])
            self.joint('Knee'+k,'Hip'+k,[s*.18,.525,.04])
            self.joint('Foot'+k,'Knee'+k,[s*.20,.124,-.015])
            self.joint('Mantle'+k,'Torso',[s*.16,1.54,-.12])

    def joint(self,name,parent,pos):
        i=len(self.nodes)
        self.ids[name]=i
        self.pos[name]=np.array(pos,float)
        t=self.pos[name].copy()
        if parent:
            self.nodes[self.ids[parent]].setdefault('children',[]).append(i)
            t-=self.pos[parent]
        self.nodes.append(dict(name=name,translation=t.tolist()))

    def loft(self,j,rows,n=10,axis=(0,1,0),ripple=0):
        """Section = center, horizontal and depth radii, edge paint."""
        axis=unit(np.array(axis,float))
        side=unit(np.cross(axis,[0,0,1] if abs(axis[2])<.97 else [0,1,0]))
        depth=np.cross(side,axis)
        angle=np.arange(n)*2*pi/n
        wave=1+ripple*np.cos(angle*(n//2))
        cx=(np.cos(angle)*wave)[:,None]*side
        cz=(np.sin(angle)*wave)[:,None]*depth
        start=len(self.points)
        for p,w,d,col in rows:
            self.points.extend(p+cx*w+cz*d)
            self.colors.extend([rgb(col)]*n)
            self.weights.extend([self.ids[j]]*n)
        for k in range(len(rows)-1):
            for i in range(n):
                a=start+k*n+i
                b=start+k*n+(i+1)%n
                self.faces.extend(((a,a+n,b),(b,a+n,b+n)))
        end=start+(len(rows)-1)*n
        for i in range(1,n-1):
            self.faces.extend(((start,start+i,start+i+1),(end,end+i+1,end+i)))

    def profile(self,j,rows,n=12,x=0,z=0,ripple=0):
        self.loft(j,[((x,y,z),w,d,c) for y,w,d,c in rows],n,ripple=ripple)

    def gem(self,j,p,r,c,n=8):
        x,y,z=p
        a,b,d=r
        self.loft(j,[((x,y+b*h,z),a*k,d*k,tint(c,f)) for h,k,f in
                     [(-.98,.18,.45),(-.56,.82,.77),(.06,1,1),(.68,.76,1.16),(.98,.20,1.29)]],n)

    def rod(self,j,a,b,r,c,end=None,n=8):
        a,b=np.array(a),np.array(b)
        q=end if end is not None else r
        self.loft(j,[(a,r*.85,r*.85,tint(c,.58)),(a*.9+b*.1,r,r,c),
                     (a*.1+b*.9,q,q,tint(c,1.1)),(b,q*.82,q*.82,tint(c,1.23))],n,b-a)

    def lock(self,j,path,width,c,tip=None,depth=.56,n=6):
        # Tapered, curved ribbons for hair, feathers and fluted metal edges.
        a=np.asarray(path)
        self.loft(j,[(p,width*w,width*w*depth,tint(c if i<3 or tip is None else tip,f))
                     for i,(p,w,f) in enumerate(zip(a,[.48,1,.69,.025],[.57,1.14,.97,1.18]))],n,a[-1]-a[0])

    def buffer(self):
        pos=np.asarray(self.points)
        idx=np.asarray(self.faces)
        a,b,c=pos[idx].transpose(1,0,2)
        normals=np.zeros_like(pos)
        for corners in idx.T:
            np.add.at(normals,corners,unit(np.cross(b-a,c-a)))
        normals=unit(normals)
        # Painted cool bounce and a narrow rim on upward-facing bevels.
        light=normals@unit(np.array([-.35,.75,.52]))
        paint=np.array(self.colors)*(.92+.15*light[:,None])
        paint+=np.maximum(light[:,None],0)**12*[17,18,22]
        paint=np.clip(paint/255,0,1)
        linear=np.where(paint<=.04045,paint/12.92,((paint+.055)/1.055)**2.4)
        joint=np.zeros((len(pos),4),np.uint8)
        joint[:,0]=self.weights
        weight=np.zeros_like(joint)
        weight[:,0]=255
        assert len(pos)<65535
        return pos,normals,linear,joint,weight,idx


def face(r):
    j='Head'
    dark=r.heavy
    pale=r.winged
    skin='c99bca' if pale else ('ca8364' if dark else 'ffb78b')
    blush='93567f' if pale else 'ac5546'
    hair={'ezreal':'efaa30','vi':'d62063','darius':'2e2836','morgana':'2c164a'}[r.hero]
    shine={'ezreal':'fff098','vi':'ff6398','darius':'838290','morgana':'965de2'}[r.hero]
    r.rod('Torso',(0,1.54,0),(0,1.74,0),.096,skin)
    r.loft(j,[((0,y,z),w,d,c) for y,z,w,d,c in [
        (1.62,.09,.067,.076,blush),(1.664,.056,.14 if dark else .118,.133,skin),
        (1.76,.027,.177,.164,skin),(1.83,.014,.18,.171,skin),
        (1.933,.01,.162,.16,skin),(1.97,0,.1,.12,hair)]],16)
    r.loft(j,[((0,1.725,.19),.021,.013,blush),((0,1.736,.199),.021,.018,skin),
              ((0,1.805,.178),.009,.009,skin)],6)
    r.gem(j,(0,1.692,.187),(.049,.005,.006),blush if not pale else plum)
    r.gem(j,(0,1.911,-.043),(.203,.154,.212),hair,14)
    eye='ed9cff' if pale else ('ff7356' if dark else '41dbff')
    for s,k in SIDES:
        r.gem(j,(.179*s,1.76,.012),(.034,.064,.042),skin)
        r.gem(j,(s*.077,1.787,.171),(.054,.023,.015),night)
        r.gem(j,(s*.076,1.784,.181),(.044,.015,.01),bone)
        r.gem(j,(s*.068,1.785,.194),(.017,.015,.009),eye,6)
        r.gem(j,(s*.066,1.785,.203),(.008,.013,.004),night,5)
        r.rod(j,(s*.032,1.816,.185),(s*.127,1.837,.149),.012 if dark else .008,hair if not pale else night,.006,5)
        if dark:
            r.lock(j,[(s*.145,1.83,.065),(s*.18,1.776,.06),(s*.147,1.68,.105),(s*.034,1.618,.157)],.038,hair)
            r.lock(j,[(s*.135,1.82,.046),(s*.17,1.946,-.02),(s*.18,1.99,-.12),(s*.162,2,-.206)],.05,shine)
        if pale:
            r.rod(j,(s*.037,1.91,.186),(s*.28,2.098,.023),.041,brass,.008)
            r.rod(j,(s*.166,1.87,.074),(s*.368,2.225,-.06),.066,iron,.004)
            r.gem(j,(s*.196,1.69,.041),(.022,.082,.029),violet)
        if r.hero=='vi':
            r.rod(j,(s*.148,1.79,.019),(s*.227,1.79,.019),.082,brass,.065)
            r.gem(j,(s*.223,1.79,.019),(.019,.047,.047),gold)
        if r.hero=='ezreal':
            r.gem(j,(s*.098,1.951,.148),(.104,.08,.048),leather)
            r.gem(j,(s*.096,1.949,.166),(.086,.066,.048),gold)
            r.gem(j,(s*.095,1.951,.181),(.065,.05,.046),'217a9c')
    for i in range(11):
        x=(i-5)*.034
        h=.037*cos(13*i)+.026*sin(7*i)
        sway=-.118 if r.hero=='vi' else (.012 if dark else .047*cos(i*.58))
        r.lock(j,[(x*.7,1.94,.025),(x,2.012+h*.24,.044),(x+sway,2.043+h,-.08),
                  (x*1.31+1.45*sway,2.07+h+(.12 if r.hero=='vi' else .02)*sin(i*.26),-.175-.047*cos(i))],.077,tint(hair,1+.17*(i%3)),shine,.82)
    if not dark:
        for i in range(7):
            x=(i-3)*.053
            low=1.866+.044*sin(i*4)-.113*abs(i-3)/3
            if pale: low-=.48*(abs(i-3)/3)**4
            if r.hero=='ezreal':low+=.027
            sweep=-.094 if r.hero=='vi' else .035*cos(1.31*i)
            r.lock(j,[(x-sweep,2.014,.065),(x,1.972,.122),(x+sweep,1.896,.166-.032*abs(i-3)),
                      (x+sweep*1.45,low,.219-.035*abs(i-3))],.064,tint(hair,1+.13*(i%3)),shine,.63)
    if pale:
        r.gem(j,(0,1.919,.21),(.041,.089,.028),gold)
        r.gem(j,(0,1.92,.229),(.03,.06,.018),violet)
        for i in range(-4,5):
            x=i*.051
            r.lock(j,[(x*.54,1.98,-.105),(x,1.765,-.2),(x*1.45,1.46,-.325),
                      (x*1.94,1.05+.1*cos(i),-.59)],.105,hair,shine)

def outfit(r):
    heavy,wing=r.heavy,r.winged
    vi=r.hero=='vi'
    ez=r.hero=='ezreal'
    base,trim=r.palette[:2]
    edge=silver if heavy else gold
    j='Torso'
    w=r.width
    accent='e02837' if heavy else (violet if wing else (rose if vi else cyan))
    r.gem('Pelvis',(0,.921,0),(.29 if heavy else .235,.205,.18),iron)
    r.profile(j,[(.948,.195,.146,night),(1.06,.22,.16,base),(1.17,.20,.155,night),
        (1.365,w,.215,base),(1.495,w*1.09,.218,tint(base,1.3)),(1.57,w,.166,base),
        (1.61,.153,.117,iron)],16)
    r.profile('Pelvis',[(.923,.263,.206,brass),(.94,.266,.21,leather),
        (1.023,.264,.21,leather),(1.039,.259,.208,edge)],12)
    r.gem('Pelvis',(0,.985,.22),(.092,.08,.03),edge,6)
    r.gem('Pelvis',(0,.985,.245),(.046,.049,.02),accent,6)
    r.profile(j,[(1.504,.224,.204,night),(1.555,.27,.228,trim if heavy else leather),
                 (1.61,.225,.168,accent if heavy else edge),(1.637,.194,.147,night)],14)
    if heavy or vi:
        for i in range(4):
            y=1.02+.082*i
            a=.23+i*.017
            r.profile(j,[(y,a,.18,iron),(y+.024,a,.195,steel),(y+.094,a+.017,.18,iron)],12)
    if ez:
        r.rod(j,(-.245,1.53,.127),(.18,1.04,.162),.057,leather)
        r.gem(j,(-.13,1.4,.2),(.052,.069,.032),gold,6)
        r.profile(j,[(1.465,.11,.224,leather),(1.542,.325,.24,'c45624'),
                     (1.627,.266,.205,'ff9937'),(1.679,.214,.188,'ef7129')],14)
    for s,k in SIDES:
        # Faceted front panels and collar piping.
        r.lock(j,[(s*w*.93,1.53,.092),(s*w*.58,1.468,.174),(s*.095,1.37,.214),
                  (0,1.28,.195)],.135 if heavy else .082,steel if heavy else base,edge,.4)
        r.rod(j,(s*w*.75,1.546,.165),(s*.026,1.352,.232),.023,edge,.012)
        for i in range(3):
            r.gem(j,(s*(.069+i*.014),1.14+i*.078,.193),(.017,.018,.014),edge,5)
        arm,fore,hand='Arm'+k,'Elbow'+k,'Grip'+k
        x=s*w
        r.rod(arm,(x,1.56,0),(x,1.22,0),.134 if heavy else .096,base if not wing else 'c385c4',.094)
        r.gem(arm,(x,1.235,0),(.114,.115,.11),iron if not wing else plum)
        r.rod(fore,(x,1.24,0),(x,.934,0),.108,iron if not wing else plum,.071)
        for y in [1.19,1.075,.964]:
            r.rod(fore,(x,y-.024,0),(x,y+.024,0),.123-(1.19-y)*.121,edge)
        r.gem(hand,(x,.889,0),(.105,.121,.096),leather if not wing else 'd097ce')
        if not vi:
            for i in range(4):
                r.rod(hand,(x+s*.062,.932-i*.03,.026),(x+s*.051,.919-i*.032,.09),.022,
                      steel if heavy else ('ebb0db' if wing else leather),.017)
        if heavy:
            for i in range(3):
                y=1.394+.086*i
                a=.224+.017*i
                r.profile(arm,[(y,a,.232,iron),(y+.025,a+.008,.246,silver),
                    (y+.047,a,.242,steel),(y+.133,a*.78,.193,iron),(y+.175,.08,.105,steel)],10,x+s*.059)
            for i in range(3):
                z=(i-1)*.115
                r.rod(arm,(x+s*.1,1.681,z),(x+s*(.39-.065*abs(i-1)),1.97-.078*abs(i-1),z*1.53),.086,steel,.006,6)
            r.gem(arm,(x+s*.099,1.591,.237),(.094,.106,.029),iron,6)
            r.gem(arm,(x+s*.099,1.591,.264),(.034,.084,.019),accent,6)
        elif not wing:
            r.gem(arm,(x,1.51,0),(.159,.136,.151),leather if ez else iron)
            r.profile(arm,[(1.41,.178,.171,brass),(1.439,.196,.19,gold),
                (1.56,.178,.169,base),(1.636,.118,.116,steel if vi else leather)],10,x)
            r.gem(arm,(x+s*.121,1.53,.121),(.042,.046,.03),edge)
        else:
            r.gem(arm,(x,1.524,0),(.13,.105,.155),plum)
            r.rod(arm,(x,1.51,0),(x+s*.231,1.77,-.04),.087,gold,.003,5)
        if vi or (ez and s<0):
            # Layered brass cuff, articulated fist, inset hexagonal power cell.
            a=.199 if vi else .149
            r.profile(fore,[(.913,a,.88*a,brass),(.954,a*1.11,a,gold),(.979,a,a,iron),
                (1.05,a*1.06,a,brass),(1.13,a,a,brass),(1.155,a*1.12,a*1.05,sun),
                (1.192,a*1.12,a*1.05,gold),(1.204,a*.92,a,iron)],10,x)
            for i in range(8):
                dx,dz=cos(i*pi/4)*a,sin(i*pi/4)*a
                r.rod(fore,(x+dx,.983,dz),(x+dx,1.145,dz),.033,gold,.041,5)
            for v in [(0,1),(1,0)]:
                dx,dz=v[0]*s,v[1]
                for q,m,c in [(.89,.76,iron),(1.15,.56,gold),(1.26,.42,cyan),(1.35,.23,ice)]:
                    r.rod(fore,(x+a*q*dx,1.078,a*q*dz),(x+a*(q+.1)*dx,1.078,a*(q+.1)*dz),a*m,c,n=6)
            if vi:
                r.gem(hand,(x,.82,0),(.234,.22,.215),brass)
                for i in range(4):
                    z=(i-1.5)*.091
                    r.rod(hand,(x+s*.183,.88,z),(x+s*.169,.714,z),.076,gold,.065,6)
                    r.rod(hand,(x+s*.169,.701,z),(x-s*.015,.63,z),.071,steel,.061,6)
                r.rod(hand,(x-s*.163,.89,.11),(x-s*.154,.735,.14),.092,gold)
        # Boots, greaves, buckles and hip panels.
        if not wing:
            hip,knee,foot='Hip'+k,'Knee'+k,'Foot'+k
            a=.145 if heavy else .108
            r.rod(hip,(s*.145,.958,0),(s*.18,.515,.04),a*1.19,iron,a*.84)
            r.rod(knee,(s*.18,.523,.04),(s*.2,.128,-.015),a,steel if heavy else leather,a*.71)
            r.gem(knee,(s*.18,.498,.118),(a,.147,.082),steel if heavy else brass,8)
            r.lock(knee,[(s*.18,.569,.176),(s*.18,.46,.178),(s*.19,.35,.122),(s*.198,.155,.084)],.044,edge)
            for y in (.18,.367):
                r.profile(knee,[(y-.026,a,.14,iron),(y,a*1.02,.144,edge),(y+.023,a,.14,brass)],10,s*.194)
            r.gem(foot,(s*.2,.107,.063),(a*1.08,.114,.234),iron)
            r.gem(foot,(s*.2,.105,.184),(a,.081,.137),steel if heavy else brass)
            r.lock('Pelvis',[(s*.164,1.02,.076),(s*.237,.907,.084),(s*.267,.753,.089),
                            (s*.348,.594,.107)],.154,base,edge,.64)
        if heavy or ez:
            cloak='a51f34' if heavy else 'e67724'
            for i in range(5 if heavy else 2):
                x=s*(i+.43)*.106
                r.lock('Mantle'+k,[(x*.52,1.57,-.131),(x*.86,1.364,-.292),
                    (x*1.23,.75 if heavy else 1.19,-.56),(x*1.38,.16+.1*cos(i) if heavy else .98,-.76-.08*sin(i))],
                    .153 if heavy else .086,tint(cloak,1+.18*(i%2)),trim,.49)
    r.gem(j,(0,1.407,.233),(.072,.116,.047),edge,6)
    r.gem(j,(0,1.413,.277),(.043,.078,.026),accent,6)
    if wing:
        r.profile('Pelvis',[(.066,.697,.531,plum),(.113,.671,.509,violet),(.182,.63,.492,base),
             (.434,.48,.39,night),(.75,.337,.278,base),(.96,.228,.182,night)],32,ripple=.079)
        for i in range(14):
            x,z=sin(i*pi/7),cos(i*pi/7)
            r.lock('Pelvis',[(x*.22,1,z*.161),(x*.31,.844,z*.233),
                   (x*.44,.576,z*.356),(x*.716,.16+.11*cos(i*3),z*.562)],.091,plum,violet)
        for s,k in SIDES:
            j='Mantle'+k
            r.rod(j,(s*.16,1.55,-.124),(s*.673,1.965,-.28),.095,plum,.082)
            # Fan five overlapping pairs of primary feathers around the shoulder.
            # Each pair folds by a different angle, keeping the tips behind the arms.
            for i in range(10):
                if i%2==0:
                    feather='Quill'+k+str(i//2)
                    r.joint(feather,j,r.pos[j])
                t=i/9
                p=[(s*.233,1.56,-.16),(s*(.65-.22*t),1.92-.422*t,-.292),
                   (s*(1-.354*t),2.028-.809*t,-.435),(s*(1.45-.72*t),2.06-1.375*t,-.527)]
                r.lock(feather,p,.133,tint(plum,1.26-.59*t),violet)
                r.lock(feather,[(x,y+.021,z+.047) for x,y,z in p],.047,tint(violet,1-.48*t),violet)
            for i in range(5):
                r.lock(j,[(s*.16,1.53,-.135),(s*.476,1.43,-.12),(s*.586,1.69-i*.092,-.23),
                    (s*.821,1.915-i*.149,-.225)],.092,night,violet)
            r.rod(j,(s*.45,1.77,-.222),(s*.742,2.133,-.193),.069,gold,.006,5)
    if heavy:
        j='GripR'
        x,y=w,.886
        r.rod(j,(x,y,-.521),(x,y,1.218),.046,leather)
        for z in [-.53,-.41,.118,.44,.696,.793,1.13]:
            r.rod(j,(x,y,z),(x,y,z+.064),.066,silver)
        r.rod(j,(x,y,.858),(x,y,1.141),.131,iron)
        r.rod(j,(x,y,1.09),(x,y,1.411),.107,silver,.004,6)
        # Crescent axe blades. Share the bevel vertices along the curved edge.
        for side,scale in [(-1,1),(1,.62)]:
            start=len(r.points)
            for i in range(19):
                t=i/9-1
                edge_y=scale*(.56-.11*t*t)
                for dx,dy,dz,col in [(0,.049,.155,iron),(.071,.088,.183,steel),(.056,.23,.258,iron),
                                     (.046,.24,.28,ruby),(.046,.26,.292,iron),(.031,.37,.438,steel),
                                     (.029,.38,.457,bone),(0,.44,.57,silver),
                                     (-.029,.38,.457,bone),(-.031,.37,.438,steel),(-.046,.26,.292,iron),
                                     (-.046,.24,.28,ruby),(-.056,.23,.258,iron),(-.071,.088,.183,steel)]:
                    r.points.append((x+dx,y+side*edge_y*dy/.44,1+t*dz))
                    r.colors.append(rgb(col))
                    r.weights.append(r.ids[j])
                if not i:
                    continue
                for q in range(14):
                    m=start+14*(i-1)+q
                    b=start+14*(i-1)+(q+1)%14
                    r.faces.extend([(m,b,m+14),(b,b+14,m+14)] if side<0 else [(m,m+14,b),(b,m+14,b+14)])
            for q in range(1,13):
                m=start+18*14
                r.faces.extend([(start,start+q,start+q+1),(m,m+q+1,m+q)])
        for s in [-1,1]:
            r.gem(j,(x+s*.104,y,.99),(.045,.153,.165),steel)
            r.gem(j,(x+s*.141,y,.99),(.035,.086,.089),ruby)

# Angles in degrees, parent-local yaw, roll, then pitch. Negative pitch
# raises an arm toward the opponent. Quaternions retain the shortest arc.
def rotation(x,y,z):
    a,b,c=map(lambda v:radians(v)*.5,(x,y,z))
    A,B,C=cos(a),cos(b),cos(c)
    a,b,c=sin(a),sin(b),sin(c)
    return np.array([a*B*C+A*b*c,A*b*C+a*B*c,A*B*c-a*b*C,A*B*C-a*b*c])


def wings(p,spread,breath=0):
    # Positive yaw sweeps the tips behind the back. Leave enough clearance
    # above the skirt even at the lowest point in the hover cycle.
    for s,k in SIDES:
        p['Mantle'+k]=(4-9*spread,s*(16-21*spread+breath*3),s*(-23+36*spread+breath*3))
        for i,angle in enumerate((-58,-40,-23,-9,6)):
            p['Quill'+k+str(i)]=(0,0,s*angle*(1-spread))


def stance(r,phase=0):
    z=sin(phase*2*pi)
    p={'lift':.013*z,'Torso':(4+2*z,-10,0),'Head':(-3,10+z*4,0)}
    for s,k in SIDES:
        p['Hip'+k]=(-s*9,0,s*8)
        p['Knee'+k]=(7,0,0)
        p['Foot'+k]=(s*9-7,s*12,-s*8)
        p['Arm'+k]=(8,-12*s,s*(13+z*2))
        p['Elbow'+k]=(-37+4*z,0,0)
        p['Mantle'+k]=(5+4*z,s*(9+4*z),s*4)
    if r.heavy:
        p.update(ArmR=(11,14,19),ElbowR=(-68+3*z,0,0),GripR=(4,52,-14))
    if r.hero=='vi':
        p.update(Torso=(9+z*2,-18,0),Head=(-9,18,0),ArmR=(20,-9,30),ArmL=(-13,12,-26),
                 ElbowR=(-103+4*z,0,0),ElbowL=(-82+5*z,0,0))
    if r.hero=='ezreal':
        p.update(ArmL=(-9,24,-18),ElbowL=(-49+6*z,0,0),GripL=(12,0,-16))
    if r.winged:
        p.update(lift=.085+.058*z,Torso=(-3,10,0),Head=(4,-11,0))
        for s,k in SIDES:
            p['Arm'+k]=(6,s*12,s*(41+z*5))
            p['Elbow'+k]=(-42-8*z,0,0)
        wings(p,0,z)
    return p


def keys(r,clip,duration):
    rest=stance(r)
    if clip in ('idle1','run','channel','charge'):
        for i in range(13):
            t=i/12
            f=sin(2*pi*t)
            p=stance(r,t)
            if clip=='run':
                p.update(lift=.027-.039*cos(4*pi*t),Torso=(17+2*f,11*f,3*f),Head=(-13,-7*f,0))
                for s,k in SIDES:
                    cycle=t+(s+1)*.25
                    stride=sin(2*pi*cycle)
                    bend=18+49*max(0,cos(2*pi*cycle))
                    p['Hip'+k]=(42*stride-17,0,s*3)
                    p['Knee'+k]=(bend,0,0)
                    p['Foot'+k]=(-25*stride-bend*.38,0,0)
                    if not r.winged:
                        p['Arm'+k]=(-stride*(19 if r.heavy else 34)+12,0,21*s)
                        p['Elbow'+k]=(-69+12*stride,0,0)
                        p['Mantle'+k]=(30+7*f,0,s*4)
                if r.winged:
                    wings(p,.07,f)
            if clip=='channel':
                p.update(lift=.08+.075*f,Head=(-23,0,0),Torso=(-10,0,0),
                         ArmL=(-60,0,-70),ArmR=(-60,0,70),ElbowL=(-55,0,0),ElbowR=(-55,0,0))
            if clip=='charge':
                p.update(lift=-.119+.01*f,Torso=(32+3*f,39,-6),Head=(-29,-36,0),
                         HipL=(-52,0,-14),HipR=(-19,0,16),KneeL=(52,0,0),KneeR=(59,0,0),
                         ArmR=(49,14,36),ElbowR=(-111,0,0),ArmL=(-53,22,-19),ElbowL=(-52,0,0))
            yield t*duration,p
        return
    if clip=='death':
        yield 0,rest
        yield .19,dict(rest,Torso=(-32,0,8),ArmL=(-48,0,-72),ArmR=(-35,0,72))
        yield .58,dict(rest,lift=-.35,Torso=(41,-23,0),HipL=(-42,0,0),KneeL=(119,0,0))
        prone=dict(rest,lift=-.695,Pelvis=(86,0,0),Torso=(4,0,0),ArmL=(0,0,-57),ArmR=(0,0,42),
                   ElbowL=(0,0,0),ElbowR=(0,0,0),Head=(0,64,0))
        yield 1.04,prone
        yield duration,prone
        return
    contact={'spell1':.70,'spell2':.30,'spell3':.55,'spell4':.70}.get(clip,.45)
    wind=dict(rest,lift=-.064,Torso=(-9,34,5),Head=(5,-28,0),HipL=(-28,0,-12),KneeL=(35,0,0))
    hit=dict(rest,lift=-.029,Torso=(17,-28,-4),Head=(-12,22,0))
    follow=dict(rest,lift=-.042,Torso=(19,-39,0))
    # Different anticipation and follow-through for each silhouette.
    if r.heavy:
        if clip=='spell1':
            wind.update(Torso=(7,75,-11),ArmR=(-30,0,73),ElbowR=(-46,0,0),GripR=(58,0,0))
            hit.update(Torso=(7,-51,0),ArmR=(-72,0,67),ElbowR=(-11,0,0),GripR=(90,0,0))
            yield 0,rest
            yield .29,wind
            yield .39,dict(hit,Torso=(9,62,0))
            for i,angle in enumerate([-51,-164,-272,-365]):
                yield .46+i*.08,dict(hit,Pelvis=(0,angle+22,0),Torso=(8,-22,0),ArmL=(-46,0,-67),
                                    MantleL=(19,-22,5),MantleR=(17,-16,9))
            yield .79,dict(hit,Torso=(12,-413,3),ElbowR=(-38,0,0))
            yield duration,rest
            return
        wind.update(ArmR=(-103,0,41),ElbowR=(-59,0,0),GripR=(61,0,0),ArmL=(-38,0,-37))
        hit.update(ArmR=(-73,12,12),ElbowR=(-18,0,0),GripR=(90,0,0))
        follow.update(ArmR=(-38,-23,12),ElbowR=(-22,0,0),GripR=(80,0,0))
        if clip=='spell2':
            wind.update(ArmR=(-57,0,76),Torso=(-5,62,-13))
            hit.update(Torso=(23,-39,0),ArmR=(-66,10,31))
        if clip=='spell3':
            wind.update(ArmR=(-86,0,22),ElbowR=(-15,0,0),GripR=(67,0,0))
            hit.update(Torso=(25,-21,0),ArmR=(-92,0,8),GripR=(108,0,0))
            follow.update(Torso=(-16,33,-10),ArmR=(53,0,21),ElbowR=(-94,0,0),GripR=(34,0,0))
        if clip=='spell4':
            wind.update(lift=.505,Torso=(-22,16,0),ArmR=(-131,0,14),ArmL=(-133,0,-12),
                        GripR=(44,0,0),HipR=(-57,0,12),KneeR=(78,0,0))
            hit.update(lift=-.162,Torso=(42,-21,0),ArmR=(-102,0,11),GripR=(94,0,0),
                       HipR=(-61,0,15),HipL=(-46,0,-12),KneeR=(81,0,0),KneeL=(63,0,0))
    elif r.hero=='vi':
        wind.update(ArmR=(44,0,46),ElbowR=(-116,0,0))
        hit.update(Torso=(17,-34,0),ArmR=(-101,0,17),ElbowR=(-12,0,0),ArmL=(24,0,-36))
        follow.update(ArmR=(-72,0,34),ElbowR=(-63,0,0))
        if clip=='spell1':
            yield 0,next(keys(r,'charge',1))[1]
            yield .093,dict(hit,Torso=(40,-22,0),ArmR=(-119,0,13),Head=(-30,15,0))
            yield .31,hit
            yield .52,follow
            yield duration,rest
            return
        if clip in ('spell3','crit'):
            wind.update(Torso=(-12,-46,14),ArmL=(21,0,-54),ElbowL=(-124,0,0))
            hit.update(Torso=(20,31,12),ArmR=(-68,-22,33),ArmL=(-123,0,-17),ElbowL=(-12,0,0))
        if clip=='spell4':
            wind.update(lift=-.144,Torso=(29,44,-14),ElbowR=(-44,0,0))
            hit.update(ArmR=(-82,0,21),ArmL=(-84,0,-21),ElbowL=(-48,0,0))
            follow.update(lift=.19,ArmR=(-157,0,14),ElbowR=(-17,0,0),Torso=(-17,-27,0))
    elif r.hero=='ezreal':
        wind.update(Torso=(-7,-37,8),ArmL=(8,21,-49),ElbowL=(-103,0,0))
        hit.update(Torso=(13,27,0),Head=(-8,-24,0),ArmL=(-93,-6,-14),ElbowL=(-14,0,0),ArmR=(43,0,39))
        follow.update(ArmL=(-87,17,-28),ElbowL=(-43,0,0),Torso=(-6,27,6))
        if clip=='spell1':
            wind.update(ArmL=(-43,6,-21),ElbowL=(-87,0,0))
            hit.update(Torso=(24,24,-11),ArmL=(-101,0,-8))
        if clip=='spell2':
            wind.update(ArmL=(-68,0,-72),ArmR=(-51,0,76))
            hit.update(Torso=(9,0,0),ArmR=(-74,-16,13),ElbowR=(-33,0,0))
        if clip=='spell3':
            wind.update(lift=-.121,Torso=(20,-45,14),ArmR=(-62,-31,15))
            hit.update(lift=.247,Torso=(-19,42,21),HipR=(-56,0,18),KneeR=(64,0,0),ArmR=(-72,0,77))
        if clip=='spell4':
            wind.update(Torso=(-8,54,-8),ArmL=(-82,-21,-32),ElbowL=(-18,0,0),
                        ArmR=(-21,-64,75),ElbowR=(-136,0,0),Head=(5,-49,0))
            hit.update(lift=.114,ArmL=(-112,-4,-12),ArmR=(64,0,72))
            follow.update(Torso=(-24,31,0),ArmR=(45,0,74),ArmL=(-131,0,-27))
    else:
        wind.update(ArmR=(-59,0,62),ElbowR=(-84,0,0))
        hit.update(ArmR=(-89,0,18),ElbowR=(-27,0,0),ArmL=(0,0,-71))
        follow.update(ArmR=(-59,0,43))
        if clip=='spell1':
            wind.update(Torso=(-10,51,-17),ArmR=(11,0,85))
            hit.update(Torso=(22,-31,0),ArmR=(-107,0,11),ElbowR=(-9,0,0))
        if clip=='spell2':
            wind.update(ArmL=(-115,0,-21),ArmR=(-119,0,23))
            hit.update(Torso=(24,0,0),ArmL=(-55,0,-36),ArmR=(-55,0,36))
        if clip=='spell3':
            wind.update(ArmL=(-51,62,-26),ElbowL=(-74,0,0))
            hit.update(Torso=(-6,19,0),ArmL=(-93,0,-13),ElbowL=(-28,0,0))
        if clip=='spell4':
            wind.update(lift=-.039,Torso=(26,0,0),ArmL=(-38,65,-12),ArmR=(-38,-65,12))
            hit.update(lift=.316,Torso=(-12,0,0),Head=(-22,0,0),ArmL=(0,0,-108),ArmR=(0,0,108),
                       ElbowL=(-21,0,0),ElbowR=(-21,0,0))
            follow.update(lift=.21,ArmL=(0,0,-89),ArmR=(0,0,89))
            # Spread over the whole windup and hold the contact silhouette.
            wings(wind,.38)
            wings(hit,1)
            wings(follow,1)
            yield 0,rest
            yield contact*.42,wind
            yield contact,hit
            yield contact+.42*(duration-contact),follow
            yield duration,rest
            return
        wings(wind,0,-1)
        wings(hit,.10)
        wings(follow,.04)
    yield 0,rest
    yield contact*.22,dict(rest,lift=-.074,KneeR=(34,0,0),HipR=(-22,0,12))
    yield contact*.66,wind
    yield contact*.81,dict(wind,lift=wind['lift']*.86)
    yield contact,hit
    yield contact+.42*(duration-contact),follow
    yield duration,rest

def export(r,clips):
    blob=bytearray()
    doc=dict(asset=dict(version='2.0',generator='hero_art.py'),scene=0,scenes=[dict(nodes=[0,len(r.nodes)])],
             nodes=r.nodes,animations=[],bufferViews=[],accessors=[],materials=[dict(name='Enamel',
             doubleSided=True,pbrMetallicRoughness=dict(metallicFactor=0,roughnessFactor=.72))])

    def add(data,kind,ctype=5126,norm=False,bounds=False):
        arr=np.asarray(data,dtype={5126:'<f4',5123:'<u2',5121:'u1'}[ctype])
        assert np.isfinite(arr).all()
        idx=len(doc['accessors'])
        blob.extend(bytes(-len(blob)%4))
        doc['bufferViews'].append(dict(buffer=0,byteOffset=len(blob),byteLength=arr.nbytes))
        blob.extend(arr.tobytes())
        acc=dict(bufferView=idx,componentType=ctype,count=len(arr),type=kind)
        if norm:
            acc['normalized']=True
        if bounds:
            acc.update(min=np.atleast_1d(arr.min(axis=0)).tolist(),max=np.atleast_1d(arr.max(axis=0)).tolist())
        doc['accessors'].append(acc)
        return idx

    pos,norm,col,joint,weight,idx=r.buffer()
    attr=dict(POSITION=add(pos,'VEC3',bounds=True),NORMAL=add(norm,'VEC3'),COLOR_0=add(col,'VEC3'),
              JOINTS_0=add(joint,'VEC4',5121),WEIGHTS_0=add(weight,'VEC4',5121,True))
    doc['meshes']=[dict(primitives=[dict(attributes=attr,material=0,indices=add(idx.flatten(),'SCALAR',5123))])]
    ibm=np.repeat(np.eye(4)[None],len(r.pos),axis=0)
    ibm[:,3,:3]=-np.array(list(r.pos.values()))
    doc['skins']=[dict(skeleton=0,joints=list(r.ids.values()),inverseBindMatrices=add(ibm,'MAT4'))]
    doc['nodes'].append(dict(name=r.hero+'-base-skinned',mesh=0,skin=0))
    for clip in clips:
        name=clip['name']
        times,poses=zip(*keys(r,name,clip['durationSeconds']))
        assert all(b>a for a,b in zip(times,times[1:]))
        inp=add(times,'SCALAR',bounds=True)
        samplers,channels=[],[]
        for j,index in r.ids.items():
            if j=='Root':
                continue
            if j=='Pelvis':
                lifts=[r.nodes[index]['translation']+np.array([0,p['lift'],0]) for p in poses]
                channels.append(dict(sampler=len(samplers),target=dict(node=index,path='translation')))
                samplers.append(dict(input=inp,output=add(lifts,'VEC3')))
            values=[rotation(*p.get(j,(0,0,0))) for p in poses]
            for i in range(1,len(values)):
                if values[i-1]@values[i]<0:
                    values[i]*=-1
            channels.append(dict(sampler=len(samplers),target=dict(node=index,path='rotation')))
            samplers.append(dict(input=inp,output=add(values,'VEC4')))
        doc['animations'].append(dict(name=name,samplers=samplers,channels=channels))
    blob.extend(bytes(-len(blob)%4))
    doc['buffers']=[dict(byteLength=len(blob))]
    header=json.dumps(doc,separators=(',',':')).encode()
    header+=b' '*(-len(header)%4)
    return (struct.pack('<4sIII4s',b'glTF',2,len(header)+len(blob)+28,len(header),b'JSON')+
            header+struct.pack('<I4s',len(blob),b'BIN\0')+blob)


def build(hero):
    path=MODELS/(hero+'-base.glb')
    info=path.with_suffix('.json')
    meta=json.loads(info.read_bytes())
    src=source(path,meta)
    r=Rig(hero,src)
    face(r)
    outfit(r)
    clips=meta['clips']
    if hero=='vi' and not any(c['name']=='charge' for c in clips):
        clips.append(dict(name='charge',durationSeconds=.55))
    data=export(r,clips)
    meta.update(sourceRig=src,triangles=len(r.faces),joints=len(r.ids),
                provenance='local refinement of authored-local-milestone6',
                status='Local vertex-painted rig and clips. Regenerate with tools/hero_art.py.')
    meta['output'].update(bytes=len(data),sha256=hashlib.sha256(data).hexdigest())
    path.write_bytes(data)
    info.write_text(json.dumps(meta,indent=2)+'\n',encoding='utf8',newline='\n')
    print(hero,len(r.faces),'triangles',len(data),'bytes',len(clips),'clips')


if __name__=='__main__':
    for name in HEROES:
        build(name)
