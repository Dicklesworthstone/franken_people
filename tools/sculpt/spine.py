"""Original vertebrae, discs and sacrum. Millimetres, +X to the left, -Y to the front.

Sizes by level are the means of Panjabi and others 1991 and 1992, as far as Tan, Teo and Chua 2004
print them (docs/references.md), enlarged by one factor to a man of 1800 mm. Each vertebra stands on a curve through the middles of the bodies and leans with it. Both
faces of a joint are placed from the same point between two bones, so the gap between them is known.
"""
from math import atan, atan2, cos, degrees, dist, pi, radians, sin, sqrt
from .engine import between, bell, loft, mix, number, power, profile
from .solids import axis, oval, pipe, triple
from .pelvis import SACRUM
from .upper import add, cross, cut, dot, minus, plus, unit

# Our man is taller than most people in a survey.
GROWN=1.05
# Table 1 of Tan over one plus the difference in table 2. The front height keeps Tan's wedge, and the
# spinous processes of the lumbar spine are Tan's own: Panjabi's are a quarter longer and would reach the skin.
# Upper and lower plate width, upper and lower plate depth, front and back height, canal width and
# depth, pedicle height and width, back edge of the body to the spinous tip, tip to tip of the side processes.
SIZES={
    'C3':(15.8,17.2,15.0,15.6,10.4,11.6,22.9,16.2,7.4,5.6,29.6,50.3),
    'C4':(17.2,17.0,15.3,15.9,10.0,11.4,24.7,17.7,7.4,5.4,30.3,48.5),
    'C5':(17.5,19.4,15.2,17.9,9.7,11.4,24.9,17.4,7.0,5.6,28.5,46.4),
    'C6':(18.5,22.0,16.4,18.5,10.0,10.9,26.0,18.1,7.3,5.9,34.2,49.5),
    'C7':(21.8,23.4,18.1,16.8,12.1,12.8,24.5,15.2,7.5,6.6,45.7,66.6),
    'T1':(24.5,27.8,18.5,19.7,12.9,14.1,21.8,16.4,9.6,8.4,50.1,75.3),
    'T2':(24.9,27.8,19.6,21.6,14.6,15.6,19.5,15.3,11.4,8.2,52.1,69.4),
    'T3':(24.6,27.4,22.7,23.3,15.5,16.3,18.3,15.9,11.9,6.7,51.7,60.8),
    'T4':(24.5,25.9,23.3,24.5,15.1,16.2,17.0,16.2,12.1,6.2,51.1,56.9),
    'T5':(24.9,26.0,24.3,25.8,15.0,16.2,17.1,16.3,11.3,6.0,52.1,62.1),
    'T6':(26.2,28.2,26.0,26.9,15.9,17.4,17.3,16.5,11.8,6.0,53.8,61.3),
    'T7':(27.8,29.1,27.4,28.5,15.8,18.2,17.3,16.1,12.0,5.8,50.5,60.4),
    'T8':(29.5,30.5,27.9,29.4,16.9,18.7,17.7,15.9,12.5,6.7,52.8,59.9),
    'T9':(30.6,33.0,29.3,31.0,17.7,19.3,17.9,15.7,13.8,7.7,51.7,57.2),
    'T10':(31.9,35.4,30.5,31.6,18.5,20.2,18.2,15.5,14.9,9.0,49.3,58.4),
    'T11':(34.9,39.1,31.9,31.8,18.3,21.3,19.4,16.0,17.3,9.7,45.6,52.2),
    'T12':(39.0,42.1,32.8,33.4,18.5,21.3,22.2,18.1,16.7,8.7,47.4,46.9),
    'L1':(41.2,43.3,34.1,35.3,21.5,23.8,23.7,19.0,15.9,8.6,51.5,71.2),
    'L2':(42.6,45.5,34.6,34.9,21.9,24.3,23.8,18.2,15.0,8.2,54.4,76.1),
    'L3':(44.1,48.0,35.2,34.8,23.0,23.8,24.3,17.5,14.4,10.2,57.6,85.7),
    'L4':(46.6,49.5,35.5,33.9,24.1,24.1,25.4,18.6,15.5,14.0,55.1,79.4),
    'L5':(47.3,49.4,34.7,33.2,25.2,22.9,27.1,19.7,19.6,18.6,50.6,92.5)}
ORDER=[f'{g}{i}' for g,n in (('L',5),('T',12),('C',7)) for i in range(n,0,-1)]
# How far each spinous process points down from the plane of its body, in degrees. Drawn by eye.
DOWN={'C3':16,'C4':20,'C5':22,'C6':36,'C7':46,'T1':53,'T2':56,'T3':57.5,'T4':57,'T5':57,'T6':57,'T7':55,
      'T8':52,'T9':45,'T10':35,'T11':22,'T12':16,'L1':12,'L2':7,'L3':7,'L4':9,'L5':14}
# Height of the disc below each body before the column is closed to its full length.
DISC={'L5':9.5,'L4':10.5,'L3':10.5,'L2':9.5,'L1':8.5,'T12':7.5,'T11':7,'T10':6.5,'T9':6.5,'T8':5.5,'T7':5.5,
      'T6':5.5,'T5':5.5,'T4':4.5,'T3':4.5,'T2':4.5,'T1':4.5,'C7':5,'C6':5,'C5':5,'C4':5,'C3':5,'C2':5}
# Height from the soles and the middle of the bodies there. The canal keeps its place behind the ribs.
MIDDLE=[(1038,23),(1052,16),(1083,6.5),(1115,1),(1147,3),(1177,11.5),(1204,21),(1229,28),(1253,34.5),
        (1277,40.5),(1301,45),(1325,48.8),(1349,51.3),(1373,52.6),(1397,51.9),(1421,49.4),(1446,44.8),(1470,38.4),
        (1491,31),(1511,23.5),(1530,17.5),(1549,14),(1568,12.3),(1590,12),(1650,13.5)]
# The tooth of the axis ends 4 mm below the opening of the skull. The surveys behind skull.py put that
# opening 139 mm below the crown and about 25 mm below the ear canal.
BASE,AXIS_BASE=1038.,1603.5


# Three spinous processes are drawn a little shorter than measured, or only 1 to 4 mm of skin would cover them.
SHORTER={'T1':.965,'T2':.93,'L1':.975}


def spine_joint(z):
    """The joint of the rig that carries whatever lies at this height."""
    for i,upper in enumerate((1026,1090,1154,1220,1290,1358,1433,1512,1545,1581)):
        if z<upper:return 0 if i==0 else 40+i if i<8 else 92+i
    return 102


def middle(z):return profile(MIDDLE,z)[0]


class Frame:
    """A place on the column. `at` takes left, back and up from it into the body."""
    def __init__(self,y,z,lean):
        self.y,self.z,self.lean=y,z,lean
        self.c,self.s=cos(lean),sin(lean)

    def at(self,p):
        x,b,u=p
        return x,self.y+b*self.c+u*self.s,self.z-b*self.s+u*self.c

    def turn(self,v):
        x,b,u=v
        return x,b*self.c+u*self.s,-b*self.s+u*self.c

    def put(self,expr):
        return expr+' | rot'+triple((-degrees(self.lean),0,0))+' | move'+triple((0,self.y,self.z))


def walk():
    """Points along the curve by the length travelled."""
    out=[(0.,BASE)]
    z=BASE
    while z<1650:
        y0,y1=middle(z),middle(z+.25)
        out.append((out[-1][0]+(.0625+(y1-y0)**2)**.5,z+.25))
        z+=.25
    return out


# What the smooth skin takes away or adds, in millimetres by the place of the size above.
TRIM={'T2':{1:.6,7:-.6}}


def size(name):
    """Sizes on the grown person: width, depth and height of the body and what stands behind it."""
    a=[v*GROWN for v in SIZES[name]]
    for i,v in TRIM.get(name,{}).items():a[i]+=v
    return dict(wu=a[0],wl=a[1],du=a[2],dl=a[3],h=(a[4]+a[5])/2,ha=a[4],hp=a[5],cw=a[6],cd=a[7],ph=a[8],pw=a[9],tip=a[10],side=a[11],
                d=(a[2]+a[3])/2)


def column():
    """Frame of every level at the middle of its body, of the sacrum's plate, and the scale of the discs."""
    path=walk()
    def reach(s):
        k=next(i for i,(t,_) in enumerate(path) if t>=s)
        return path[k][1]
    long=next(s for s,z in path if z>=AXIS_BASE)
    solid=sum(size(n)['h'] for n in SIZES)
    pad=(long-solid)/sum(DISC.values())
    frames={'S1':Frame(middle(BASE),BASE,radians(-27))}
    s=0.
    for name in ORDER[:-2]:
        h=size(name)['h']
        s+=DISC[name]*pad+h/2
        z=reach(s)
        frames[name]=Frame(middle(z),z,atan((middle(z+4)-middle(z-4))/8))
        s+=h/2
    s+=DISC['C2']*pad+9.5
    z=reach(s)
    frames['C2']=Frame(middle(z),z,0.)
    frames['C1']=Frame(middle(z),z+18.5,0.)
    return frames,pad


def contour(w,d,name,n=48,back=None):
    """Outline of a body seen from above. It is hollow behind, wide and square in the neck and
    heart shaped in the chest."""
    group=name[0]
    square={'C':.72,'T':.94,'L':.88,'S':.9}[group]
    hollow={'C':.02,'T':.06,'L':.05,'S':.05}[group]
    narrow={'C':0.,'T':.13,'L':.02,'S':.04}[group]
    out=[]
    for i in range(n):
        a=2*pi*i/n
        u,v=power(cos(a),square),power(sin(a),square)
        deep=d if v<0 or back is None else back
        out.append((w/2*u*(1-narrow*max(0.,-v)**2),deep/2*(v-hollow*bell(u,0,.42)*max(0.,v))))
    return out


# Share of the body's height from its middle, and breadth there. The rims stand out over a waist.
RIMS=[(-1,.93),(-.93,.985),(-.84,1),(-2/3,.965),(-1/3,.913),(0,.895),(1/3,.913),(2/3,.965),(.84,1),(.93,.985),(1,.93)]


def body(q,name):
    """Drawn as a block and bent into a wedge, higher in front or behind as in life."""
    rings=[]
    for t,k in RIMS:
        f=(t+1)/2
        w,d=(q['wl']+(q['wu']-q['wl'])*f)*k,q['dl']+(q['du']-q['dl'])*f
        # The operator cuts at six even heights, which are whole numbers here. The wall towards the canal is nearly flat.
        rings.append((round(t*30,9),contour(w,d*(1-(1-k)*.8),name,back=d*(1-(1-k)*.2))))
    low,high=([end(p[k] for _,row in rings for p in row) for k in (0,1)] for end in (min,max))
    corners=[((low,high)[i&1][0],(low,high)[i>>1&1][1],(i>>2)*q[('ha','hp')[i>>1&1]]-q[('ha','hp')[i>>1&1]]/2) for i in range(8)]
    return loft(rings)+' | deform("lattice",corners=['+','.join(map(triple,corners))+'])'


BEAM=[(0,.72,.72,0,0),(.05,.93,.93,0,0),(.16,1,1,0,0),(.84,1,1,0,0),(.95,.93,.93,0,0),(1,.72,.72,0,0)]
BLUNT=[(0,.8,.8,0,0),(.08,1,1,0,0),(.6,.93,.86,0,0),(.86,.98,1,0,0),(.95,.86,.9,0,0),(1,.5,.55,0,0)]
FACE=[(0,.55,.55,0,0),(.3,.9,.9,0,0),(.72,1,1,0,0),(1,.96,.96,0,0)]


def beam(a,b,tall,thick,curve=BEAM,n=20):
    """A bar from a to b. `tall` is half its size in the upright plane through it, `thick` across that."""
    return axis(a,b,tall,thick,curve,n=n)


def joint(name,upper):
    """The pair of faces between a body and the one above it, in the frame of the disc: place on the left,
    direction from the lower face to the upper one, half height and half width of a face, and the gap."""
    group,k=upper[0],int(upper[1:])
    q=size(name) if name in SIZES else dict(cw=30.,cd=13.,d=33.)
    back=q['d']/2+q['cd']
    # The skin fills the pocket in front of a face by .3 to .7 mm, so the drawn gaps are wider than the finished ones.
    if upper=='C2':return (18.5,back-6,0),(0,.62,.78),5.6,5.8,2.4
    if group=='C':
        steep=.66 if k<7 else .86
        return ((19.8 if k<6 else 19.4) if k<7 else 17.6,back-(5. if k<7 else 1.5),0),(0,steep,(1-steep**2)**.5),5.6,5.6,2.5
    if group=='T' and k<12:
        return (12.4 if k<11 else 11.8,back+4.2,0),unit((.14,.95,.28)),6.2,5.2,3.
    at={'T12':(12.6,24),'L1':(13.2,25),'L2':(14.2,28),'L3':(15.8,35),'L4':(18.2,43),'L5':(21.5,50)}[upper]
    a=radians(at[1])
    return (at[0],back+3.6,1.),(-cos(a),sin(a),0),8.,6.8,2.6


def between_frames(low,high,ql,qh):
    """Middle of the disc between two bodies, leaning half way."""
    a,b=low.at((0,0,ql/2)),high.at((0,0,-qh/2))
    m=mix(a,b,.5)
    return Frame(m[1],m[2],(low.lean+high.lean)/2)


def faces(frames,low,high,s):
    """Where the upper face of the bone `low` and the lower face of the bone `high` begin, on side s."""
    ql=0. if low=='S1' else (size(low)['h'])
    qh=19. if high=='C2' else size(high)['h']
    f=between_frames(frames[low],frames[high],ql,qh)
    (x,b,u),n,tall,wide,gap=joint(low,high)
    middle_=f.at((s*x,b,u))
    n=f.turn((s*n[0],n[1],n[2]))
    return middle_,n,tall,wide,gap


def face(at,n,tall,wide,gap,way,thick=5.2):
    """One flat joint face. `way` is -1 for the bone below and +1 for the bone above."""
    front=plus(at,n,way*gap/2)
    back=plus(front,n,way*thick)
    return beam(back,front,tall,wide,FACE,24),plus(front,n,way*thick*.62)


# How far the room behind a joint face reaches. Shorter ones leave crumbs of bone between the bars.
BEHIND={'C':9.6,'T':12.2,'L':9.6,'S':9.6}


def spaces(frames,name):
    """Room in front of the joint faces of a bone, for the gap and the face across it. The bars behind a
    face are thicker than the face, so without this they would stand out past it."""
    i=0 if name=='S1' else ORDER.index(name)+1
    chain=['S1',*ORDER]
    out=[]
    for s in (1,-1):
        for low,high,way in ((name,chain[i+1] if i<23 else None,1),(chain[i-1],name,-1)):
            if high in (None,'C1') or name=='S1' and way<0:continue
            at,n,tall,wide,gap=faces(frames,low,high,s)
            front=plus(at,n,-way*gap/2)
            out.append(beam(front,plus(front,n,way*BEHIND.get(name,BEHIND[name[0]])),tall+3.,wide+3.,[(0,1,1,0,0),(1,1,1,0,0)],26))
    return out


def crest(q,name):
    """Main bar of a spinous process in the frame of its body: root, tip, half height and half thickness."""
    group,k,h,back=name[0],int(name[1:]),q['h'],q['d']/2+q['cd']
    if name=='C2':return (0,back+1.6,-1.6),(0,back+15.,-6.),6.,3.4
    down=radians(DOWN[name])
    root=(0,back+2.2,-.04*h)
    long=q['tip']*SHORTER.get(name,1.)
    tip=(0,q['d']/2+long*cos(down),root[2]-long*sin(down)*.86)
    if group=='L':return root,tip,.39*h,3.1
    if group=='T':return (0,root[1]-.4,root[2]+1.),tip,4.4+4.2*between(k,9,12),2.9
    return (root,(0,tip[1]-3.4,tip[2]+1.),4.1 if k<5 else 3.7,2.5) if k<7 else (root,tip,4.8,3.)


def under_crest(frames,name):
    """Room below the spinous process of the next bone up, which lies on this one like a roof tile. It
    starts behind the arch, which has to stay whole. On the neck it also dents the upper edge of the arch."""
    above=ORDER[ORDER.index(name)+1]
    if above=='C1':return []
    root,tip,tall,thick=crest(AXIS if above=='C2' else size(above),above)
    f,on=frames[above],unit(minus(tip,root))
    q=size(name)
    top=.08*q['h']-45 if name[0]=='C' else 0
    arch=frames[name].put('box(60,60,90) | move'+triple((0,q['d']/2+q['cd']+2.9-30,top)))
    return [cut(beam(f.at(root),f.at(plus(tip,on,3.)),tall+2.3,thick+2.4,[(0,1,1,0,0),(1,1,1,0,0)],24),arch)]


def processes(frames,name,q,f):
    """Arch, joints and processes of one level."""
    group,k=name[0],int(name[1:])
    order=ORDER.index(name)
    below='S1' if order==0 else ORDER[order-1]
    above=ORDER[order+1]
    h,back=q['h'],q['d']/2+q['cd']
    parts=[]
    root,tip,tall_,thick_=crest(q,name)
    for s in (1,-1):
        inner=s*(q['cw']/2+q['pw']/2)
        rise=.5*h-q['ph']/2-.8 if group!='C' else .04*h
        # The pedicle grows out of the rear corner of the body, however much wider the canal is.
        root_x=min(abs(inner)*(.84 if group!='C' else .62),(q['wu']+q['wl'])/4-.3*q['pw'])
        start,end=(s*root_x,q['d']/2-4.-.45*q['pw'],rise),(inner,q['d']/2+q['cd']*.55,rise-.4)
        parts.append(beam(f.at(start),f.at(end),q['ph']/2,q['pw']/2))
        high,n_high,*rest_high=faces(frames,name,above,s) if above!='C1' else (None,None)
        plate_up,grip_up=face(high,n_high,*rest_high,-1)
        low,n_low,*rest_low=faces(frames,below,name,s)
        plate_down,grip_down=face(low,n_low,*rest_low,1)
        parts+=[plate_up,plate_down]
        if group=='C':
            # Joint faces lie at both ends of one pillar beside the canal.
            parts.append(beam(grip_up,grip_down,5.4,5.6))
            hold=mix(grip_up,grip_down,.5)
            parts.append(beam(f.at(end),hold,q['ph']/2,3.2))
            parts.append(beam(hold,f.at((0,back+1.6,-.10*h)),.42*h,2.0))
        else:
            hold=f.at((inner*.98,back-1.,.10*h))
            parts.append(beam(f.at(end),hold,q['ph']/2-.6,max(3.2,q['pw']/2)))
            parts.append(oval(hold,(max(3.8,q['pw']/2),4.6,q['ph']*.44),20))
            parts.append(beam(hold,grip_up,4.6 if group=='T' else 5.6,4.2 if group=='T' else 5.))
            # The arch meets in the middle line and carries the lower joint faces.
            tall=.44*h+(1.4 if group=='T' else 0.)
            plate=f.at((s*(q['cw']/2+.4),back-2.2,-.03*h)),f.at((0,back+2.6,-.10*h))
            parts.append(beam(*plate,tall,2.9 if group=='T' else 3.3))
            parts.append(beam(mix(*plate,.34),grip_down,4.8 if group=='T' else 5.8,3.6 if group=='T' else 4.6))
        parts+=side_process(q,f,group,k,s,end,back)
    if group=='L':
        # A broad upright plate with a thick lower back corner.
        parts.append(beam(f.at(root),f.at(tip),tall_,thick_,BLUNT,24))
        parts.append(oval(f.at((0,tip[1]-4.6,tip[2]-.12*h)),(3.9,4.4,.26*h),20,(-degrees(f.lean),0,0)))
    elif group=='T':
        lower=between(k,9,12)
        parts.append(beam(f.at(root),f.at(tip),tall_,thick_,BLUNT,24))
        parts.append(oval(f.at((0,tip[1]-2.6,tip[2]+1.2)),(3.3,3.5,3.7+2.4*lower),20))
    elif k<7:
        # The tip is split in two.
        parts.append(beam(f.at(root),f.at(tip),tall_,thick_,BEAM,20))
        for s in (1,-1):
            parts.append(beam(f.at((0,tip[1]-3.1,tip[2]+.4)),f.at((s*4.2,tip[1]+3.4,tip[2]-1.6)),3.,2.1,BLUNT,16))
    else:
        parts.append(beam(f.at(root),f.at(tip),tall_,thick_,BLUNT,20))
        parts.append(oval(f.at((0,tip[1]-2.8,tip[2]+.6)),(4.2,3.8,4.4),20))
    return parts


def side_process(q,f,group,k,s,end,back):
    half=q['side']/2
    if group=='C':
        # Two bars around the opening for the artery, joined at the tip.
        x0,x1=s*(q['wl']/2-1.5),s*(half-2.6)
        front,rear=q['d']/2-6.5,q['d']/2+3.
        return [beam(f.at((x0,front,-1)),f.at((x1,front+2.4,-1.8)),3.,2.1,BEAM,16),
                beam(f.at((s*(q['cw']/2+3.),rear+.6,-1)),f.at((x1,rear,-2.2)),2.9,2.2,BEAM,16),
                beam(f.at((x1,front+1.6,-1.8)),f.at((x1,rear+.4,-2.2)),2.9,2.5,BEAM,16)]
    if group=='T':
        # Stout and swept back behind the rib, whose tubercle rests on its tip.
        small=between(k,9.5,12.)
        swept=back+(6.6-5.4*small)
        a,b=(s*(q['cw']/2+1.),back-1.4,1.4),(s*(half-3.6),swept,1.8+1.2*(1-small))
        return [beam(f.at(a),f.at(b),4.9-.9*small,3.7-.5*small),
                oval(f.at(b),(4.4-.9*small,3.9-.7*small,5.3-.9*small),20)]
    # Long and flat. The fifth is the thickest.
    stout=1.6 if k==5 else 0.
    a=(s*(q['cw']/2+q['pw']*.5),q['d']/2+q['cd']*.45,.14*q['h'])
    b=(s*half,q['d']/2+q['cd']*.95,.2*q['h'])
    return [beam(f.at(a),f.at(b),5.+stout,2.7+stout,BLUNT)]


def seat(q,k,s):
    """Head, neck and knob of the rib that belongs to a thoracic level, in the frame of its body."""
    back=q['d']/2+q['cd']
    small=between(k,9.5,12.)
    # The first rib and the last three sit on their own body, the others also reach the one above.
    up=.5 if 1<k<10 else .22
    wide=(q['wl']+(q['wu']-q['wl'])*(up+.5))/2
    # Where the body and the side process bulge most, the rib keeps farther away.
    off={1:2.8,2:1.4,11:1.5,12:4.6}.get(k,.4)
    head=(s*(wide*.9+5.+off),q['d']*.3,up*q['h'])
    tip=(q['side']/2-3.6,back+(6.6-5.4*small)-(3.9-.7*small))
    # The last rib has no joint with the side process and passes it at a distance.
    knob=(s*(tip[0]+(3.4 if k==12 else .8)),tip[1]-6.8-(2.8 if k==1 else 0.),1.8+1.2*(1-small))
    return head,knob


def canal(q,f,long=44.):
    ring=[(q['cw']/2*cos(2*pi*i/32),q['d']/2+q['cd']/2+q['cd']/2*sin(2*pi*i/32)) for i in range(32)]
    return f.put(loft([(-long/2,ring),(long/2,ring)]))


def rims(q,f,more=0.):
    """The raised side rims on top of a neck vertebra."""
    return [oval(f.at((s*(q['wu']/2-1.9),1.2,q['h']/2-.6)),(1.9+more,q['d']*.36+more,3.2+more),20) for s in (1,-1)]


def vertebra(frames,name):
    if name=='C1':return atlas(frames)
    if name=='C2':return pivot(frames)
    q,f=size(name),frames[name]
    # The skin rounds the flared lower rims in the lower neck by about a twentieth.
    drawn=dict(q,wl=q['wl']*{'C5':1.08,'C6':1.05,'C7':1.05}.get(name,1.))
    solid=add(f.put(body(drawn,name)),*processes(frames,name,q,f))
    holes=[canal(q,f),*spaces(frames,name),*under_crest(frames,name)]
    if name[0]=='C':
        x=q['side']/2-7.1
        solid=add(solid,*rims(q,f))
        if name!='C7':
            holes+=[f.put(f'cyl(2.7,40,segs=20) | move'+triple((s*x,q['d']/2-1.6,0))) for s in (1,-1)]
    return cut(solid,*holes)


# Sizes of the axis below its tooth, drawn by eye.
AXIS=dict(wu=17.6,wl=17.2,du=15.6,dl=17.4,d=16.8,cw=24.,cd=15.4,h=19.,ha=19.,hp=19.)


def pivot(frames):
    """The axis: a body with the tooth that the atlas turns around."""
    f=frames['C2']
    q=AXIS
    back=q['d']/2+q['cd']
    parts=[beam(f.at((0,-1.6,4)),f.at((0,-.6,26.5)),5.5,5.5,[(0,1,1,0,0),(.35,.86,.88,0,0),(.62,1,1,0,0),(.85,.9,.9,0,0),
                                                            (.96,.6,.6,0,0),(1,.3,.3,0,0)])]
    for s in (1,-1):
        low,n,*rest=faces(frames,'C3','C2',s)
        plate,grip=face(low,n,*rest,1)
        top=f.at((s*15.2,1.4,6.4))
        parts+=[plate,oval(top,(8.6,8.4,4.2),28,(0,s*18,0)),beam(f.at((s*6,.6,2)),f.at((s*14.5,1.4,4.4)),6.4,6.6),
                beam(f.at((s*15.,3.,4.)),grip,5.4,5.4),
                beam(grip,f.at((0,back+2.6,-2.2)),6.,3.1),
                beam(f.at((s*15.,3.,1.6)),f.at((s*25.5,5.5,-3.4)),3.4,3.2,BLUNT,16)]
    root,tip,tall,thick=crest(q,'C2')
    parts.append(beam(f.at(root),f.at(tip),tall,thick,BEAM,20))
    parts+=[beam(f.at((0,back+11.,-5.4)),f.at((s*5.4,back+18.5,-8.4)),4.2,3.1,BLUNT,16) for s in (1,-1)]
    return cut(add(f.put(body(q,'C2')),*parts),canal(q,f,36.),*spaces(frames,'C2'))


def atlas(frames):
    """A ring without a body. The skull rests on its two side masses."""
    f=frames['C1']
    parts=[]
    for s in (1,-1):
        parts+=[oval(f.at((s*17.6,1.6,0)),(6.6,9.4,6.9),28,(0,-s*10,0)),
                beam(f.at((s*17,3.6,-.6)),f.at((s*38.5,5.8,-1.4)),4.,6.6,[(0,1,1,0,0),(.62,1,1,0,0),(.85,.9,.72,0,0),(.96,.7,.5,0,0),(1,.4,.3,0,0)],24)]
    arch=[(s*x,y,z) for s in (-1,) for x,y,z in ((15.5,-5.6,-.4),(10.,-9.6,0),(4.4,-11.3,0))]
    front=arch+[(-x,y,z) for x,y,z in reversed(arch)]
    rear=[(-17.,8.8,1.),(-16.6,17.,1.6),(-11.6,25.4,1.6),(-4.4,29.4,1.),(4.4,29.4,1.),(11.6,25.4,1.6),(16.6,17.,1.6),(17.,8.8,1.)]
    solid=add(pipe([f.at(p) for p in rear],3.1,4.1,16),pipe([f.at(p) for p in front],3.,4.6,16),*parts,
              oval(f.at((0,-12.6,-.4)),(4.2,2.7,4.6),20),oval(f.at((0,30.8,.6)),(4.2,2.8,3.8),20))
    # Hollows on top for the two knuckles of the skull, and openings for the arteries.
    return cut(solid,*(oval(f.at((s*17.,1.2,12.4)),(7.,10.8,7.6),28,(0,s*22,0)) for s in (1,-1)),
               *(f.put('cyl(2.8,40,segs=20) | move'+triple((s*28.,4.6,0))) for s in (1,-1)))


def disc(frames,low,high):
    """Fills the wedge between two plates and bulges a little over their rims."""
    lower=dict(wu=48.*GROWN,du=31.*GROWN) if low=='S1' else size(low)
    upper=dict(wl=17.2,dl=17.4) if high=='C2' else size(high)
    hl,hu=0. if low=='S1' else lower['h'],19. if high=='C2' else upper['h']
    f=between_frames(frames[low],frames[high],hl,hu)
    w,d=(lower['wu']+upper['wl'])/2,(lower['du']+upper['dl'])/2
    rings=[(t*12.137,contour(w*k,d*k,high)) for t,k in ((-1,.9),(-.3,.955),(-.12,.985),(0,.995),(.12,.985),(.3,.955),(1,.9))]
    # Leave a little room to both bones, whose skin bulges by up to .7 mm, on the neck by a little more.
    under=frames[low].put('box(140,140,40) | move'+triple((0,0,hl/2-20+(1.05 if low[0]=='C' else .68))))
    over=frames[high].put('box(140,140,40) | move'+triple((0,0,-hu/2+20-.68)))
    return cut(f.put(loft(rings)),under,over,*(rims(lower,frames[low],1.) if low[0]=='C' else ()))


def sacrum(frames):
    """The same outer faces as before for the joints with the hip bones, with a plate that leans forward,
    joint faces for the last lumbar vertebra, a crest and four pairs of openings."""
    from .solids import sections
    f=frames['S1']
    top=dict(wu=48.*GROWN,wl=44.*GROWN,du=31.*GROWN,dl=27.*GROWN,h=25.)
    core=loft([(t*12.5-12.5,contour((top['wl']+(top['wu']-top['wl'])*(t+1)/2)*k,(top['dl']+(top['du']-top['dl'])*(t+1)/2)*k,'S1'))
               for t,k in ((-1,.8),(-.6,.9),(0,.95),(.6,1),(.9,.985),(1,.95))])
    parts=[f.put(core)]
    for s in (1,-1):
        high,n,*rest=faces(frames,'S1','L5',s)
        plate,grip=face(high,n,*rest,-1)
        # Wings that carry the load out to the hip bones.
        parts+=[plate,axis((s*29.,46.,1018.),grip,10.5,9.5,[(0,1.05,1.05,0,0),(.45,.92,.95,0,0),(.8,.66,.62,0,0),(1,.5,.46,0,0)],n=24),
                beam((s*15.,30.,1022.),(s*38.,45.,1022.),12.,11.,n=28),
                beam((s*24.,55.,1030.),(0,61.,1028.),9.,3.6)]
    # Crest along the middle of the back, lower towards the tail.
    def rear(z):
        _,y,_,depth=profile(SACRUM,z)
        return y+depth
    parts+=[oval((0,rear(z)-1.4,z),(3.1,high,8.4),20,(-20,0,0)) for z,high in ((1020,6.4),(1001,6.2),(982,5.4),(964,4.6))]
    solid=add(sections(SACRUM,28,5),*parts)
    holes=[]
    for x,z,y in ((17.5,1013,49.),(15.8,993,58.),(14.2,973,65.5),(12.6,955,71.5)):
        for s in (1,-1):holes.append(beam((s*(x+2.6),y-34.,z-6.),(s*x,y+34.,z+7.),3.3,3.9,[(0,1,1,0,0),(1,1,1,0,0)],20))
    # The canal runs down behind the bodies and opens low.
    holes.append(pipe([(0,49.,1052.),(0,53.,1027.),(0,63.5,997.),(0,73.,969.)],8.6,4.4,20))
    return cut(solid,*holes,*spaces(frames,'S1'))


def spine(cat):
    """All levels, the discs between them and the sacrum. Returns joint, height, canal and plate for the ribs."""
    frames,_=column()
    cat.pair(None,'vertebra')
    levels={}
    below='S1'
    for name in ORDER:
        group=name[0]
        label={'L':'lumbar','T':'thoracic','C':'cervical'}[group]
        rig=spine_joint(frames[name].z)
        title={'C1':' (atlas)','C2':' (axis)'}.get(name,'')
        if name!='C1':
            cat.add('disc_'+name,'disc below '+name,'disc',disc(frames,below,name),rig,('intervertebral_discs',))
        cat.add(name,label+' vertebra '+name+title,'bone',vertebra(frames,name),rig,('vertebrae',label+'_spine'),
                skin=(1.7 if group=='C' else 2.1,None,(5.,1.8,36)))
        if group=='T':
            q,f=size(name),frames[name]
            levels[name]=(rig,f,q)
        below=name
    cat.add('sacrum','sacrum','bone',sacrum(frames),0,('pelvic_ring',),skin=(2.4,None,(6.,2.2,30)))
    return levels


def smooth(points,step=6.):
    """A curve through all the points with even steps (Catmull and Rom 1974)."""
    ends=[plus(points[0],minus(points[0],points[1])),*points,plus(points[-1],minus(points[-1],points[-2]))]
    out=[points[0]]
    for a,b,c,d in zip(ends,ends[1:],ends[2:],ends[3:]):
        n=max(1,round(sum((p-q)**2 for p,q in zip(b,c))**.5/step))
        for i in range(1,n+1):
            t=i/n
            out.append(tuple(.5*(2*q+(r-p)*t+(2*p-5*q+4*r-w)*t*t+(3*q-p-3*r+w)*t**3) for p,q,r,w in zip(a,b,c,d)))
    return out


def bar(path,shape,s,extra=()):
    """A bar whose section changes along a curved path. `shape(d)` gives its outline d mm from the start
    as points outwards and upwards, seen along the path. Sculta lofts it straight and then bends it.
    The operator turns its own axes along the path, so the outlines are laid into those axes here."""
    n=len(path)
    way=[0.]
    for a,b in zip(path,path[1:]):way.append(way[-1]+dist(a,b))
    long=way[-1]
    ahead=[unit(minus(path[min(i+1,n-1)],path[max(i-1,0)])) for i in range(n)]
    side=unit(cross(ahead[0],(0,0,1) if abs(ahead[0][2])<.9 else (0,1,0)))
    axes=[(side,unit(cross(ahead[0],side)))]
    for a,b in zip(ahead,ahead[1:]):
        k=cross(a,b)
        r=sqrt(dot(k,k))
        if r>1e-9:
            k=tuple(v/r for v in k)
            angle=atan2(r,dot(a,b))
            side=unit(tuple(v*cos(angle)+w*sin(angle)+q*dot(k,side)*(1-cos(angle)) for v,w,q in zip(side,cross(k,side),k)))
        axes.append((side,unit(cross(b,side))))
    def place(d):
        i=max(0,min(n-2,next((i for i,w in enumerate(way) if w>=d),n-1)-1))
        t=min(1.,max(0.,(d-way[i])/(way[i+1]-way[i])))
        return unit(mix(ahead[i],ahead[i+1],t)),*(unit(mix(a,b,t)) for a,b in zip(axes[i],axes[i+1]))
    # The operator cuts at up to 24 even heights. Rings there and well away from there leave no slivers.
    cuts=max(8,min(24,n))
    even=[long*i/cuts for i in range(cuts+1)]
    more=[d for d in (*extra,*(long*(i+.5)/cuts for i in range(cuts))) if 0<d<long]
    heights=[]
    for d in sorted(even+[d for d in more if min(abs(d-e) for e in even)>.9]):
        if d in even or not heights or d-heights[-1]>1.2:heights.append(d)
    rings=[]
    for d in heights:
        t,u,v=place(d)
        out=unit(tuple(-s*c for c in cross(t,(0,0,1))))
        up=cross(t,out)
        if up[2]<0:up=tuple(-c for c in up)
        row=[tuple(a*p+b*q for p,q in zip(out,up)) for a,b in shape(d)]
        if s<0:row=row[::-1]
        rings.append([(dot(p,u),dot(p,v)) for p in row])
    if sum(a[0]*b[1]-a[1]*b[0] for a,b in zip(rings[9],rings[9][1:]+rings[9][:1]))<0:
        rings=[row[::-1] for row in rings]
    # It also moves the middle of the outlines onto the path. Undo that by moving the path.
    low,high=([end(p[k] for row in rings for p in row) for k in (0,1)] for end in (min,max))
    c=[(a+b)/2 for a,b in zip(low,high)]
    path=[plus(plus(p,u,c[0]),v,c[1]) for p,(u,v) in zip(path,axes)]
    # Only the share of the height counts. Whole numbers at the cuts keep them on the rings.
    return (loft([(10*even.index(d) if d in even else 10*cuts*d/long,row) for d,row in zip(heights,rings)])
            +' | deform("curve",path=['+','.join(triple(p) for p in path)+'],axis="z")')


# Distance from the head, half thickness and half height of a rib, and how far its back stands out.
def rib_shape(k,long,knob,tip,n=20):
    """Head, neck, knob, angle, shaft with the groove below on its inner side, and front end."""
    flat=k==1
    free=k>10
    neck,mid=((4.2,3.9),(6.8,3.5)) if flat else ((3.5,5.4),(3.8,6.6))
    head=(4.9,5.) if flat else (4.9,5.9)
    table=[(0,.42*head[0],.42*head[1],0),(1.2,.78*head[0],.78*head[1],0),(3.,.97*head[0],.97*head[1],0),(5.,*head,0),
           (7.6,.93*head[0],.95*head[1],0),(11.,*neck,0),(knob-7.5,*neck,0),
           (knob,mid[0],(neck[1]+mid[1])/2,0 if free else 2.6),(knob+7.5,*mid,0),
           (.3*long,mid[0]*1.06,mid[1]*1.03,0),(.7*long,mid[0]*.97,mid[1]*.96,0)]
    if free:table+=[(.9*long,mid[0]*.8,mid[1]*.68,0),(long-2.5,2.2,2.6,0),(long,1.,1.2,0)]
    else:table+=[(long-9,tip[0]*.99,tip[1]*.99,0),(long,*tip,0)]
    # The outer face looks down behind and up in front.
    turn=0. if flat else .24
    def shape(d):
        a,b,knee=profile(table,d)
        deep=0. if flat else .24*between(d,knob+8,knob+34)*between(d,.86*long,.62*long)
        lean=turn*(2*between(d,.12*long,.94*long)-1)*between(d,knob-4,knob+22)
        row=[]
        for i in range(n):
            t=2*pi*i/n
            u,v=power(cos(t),.88),power(sin(t),.88)
            dip=1-deep*bell((t-4.05+pi)%(2*pi)-pi,0,.42)
            x,y=a*u*dip+knee*max(0.,u)**1.5,b*v*dip
            row.append((x*cos(lean)+y*sin(lean),y*cos(lean)-x*sin(lean)))
        return row
    return shape,turn
