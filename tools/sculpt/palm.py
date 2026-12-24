"""Original bones of the wrist and hand. Millimetres, left side, +X toward the left.

Every ball sits on a finger joint of the rig and every hinge runs through one. The eight bones of the
wrist start as ovals that overlap. Each pair is parted by the plane halfway between them, which gives
the flat faces that real ones have. docs/references.md lists the surveys behind the sizes.
"""
from math import acos, asin, atan2, degrees, sqrt
from .engine import between, mix, number
from .skeleton import THUMB, WRIST, finger_point
from .solids import oval, sections, triple
from .upper import add, cross, cut, dot, minus, plus, put, square, unit

# Toward the little finger, out of the back of the hand, and down the hand.
DOWN=unit((.23,-.035,-1))
BACK=unit(plus((1,0,0),DOWN,-DOWN[0]))
HAND=(cross(BACK,DOWN),BACK,DOWN)
SPACE=1.3      # between two bones of the wrist, filled by the cartilage of both
JOINT=1.2      # between a ball and its cup
# The pad of the thumb faces the little finger. The same direction as PAD in crates/franken-people/src/hand.rs.
PAD=plus(plus((0,0,0),DOWN,-.18),plus(tuple(.945*v for v in HAND[0]),BACK,-.273))

# Centre toward the thumb, down from the wrist and to the back, then the radii in the same order,
# then the lean of the long axis: toward the thumb and to the back for each step down.
CARPALS={
    'scaphoid':((10.6,-1.2,-.4),(7.2,11.2,7.4),(.62,-.34)),
    'lunate':((-3,-3.2,.6),(8.8,6.6,8.6),(0,0)),
    'triquetrum':((-16.4,2.6,1.2),(7.4,8.8,6.8),(-.25,0)),
    'trapezium':((17,9.4,-3.8),(8,8,8),(.4,-.2)),
    'trapezoid':((9.6,20.4,3.2),(6.4,9.2,6.8),(.1,0)),
    'capitate':((-1.2,16.2,1),(8.4,15.8,9),(.04,0)),
    'hamate':((-15.6,18.4,.4),(10.4,12.8,8.4),(-.16,0))}
# Base of each metacarpal in the same directions, then half width and half depth there, half width
# and half depth of the shaft, and the radius of the head.
PALM=[((12.6,29.4,1.4),(7,7.8),(4.2,4.5),7.3),((-1.2,30.8,1.6),(5.8,8),(4.2,4.6),7.4),
      ((-12.6,30.2,.8),(5.1,6.4),(3.5,3.9),6.5),((-22.4,28.4,-1),(5.1,5.8),(3.5,3.7),6.1)]
# Half width and half depth of the base, the shaft and the head of the three bones of each finger.
FINGERS=[[((6.9,5.6),(4.4,3.5),(5.1,4.1)),((5.8,4.6),(3.7,2.9),(4.3,3.2)),((4.9,3.5),(2.5,2.1),(3.6,2))],
         [((7.2,5.9),(4.6,3.7),(5.4,4.3)),((6.1,4.8),(3.9,3),(4.5,3.4)),((5.2,3.7),(2.6,2.2),(3.8,2.1))],
         [((6.7,5.5),(4.2,3.4),(5,4)),((5.7,4.5),(3.6,2.8),(4.2,3.2)),((4.9,3.5),(2.5,2.1),(3.6,2))],
         [((5.8,4.8),(3.6,2.9),(4.3,3.4)),((4.8,3.8),(3,2.4),(3.6,2.8)),((4.3,3.1),(2.1,1.9),(3.1,1.8))]]
FIRST=((7,6.8),(5.2,4.2),6.9)
THUMBS=[((6,5.1),(4.1,3.4),(5.2,4.2)),((6.2,4.3),(3.6,2.7),(4.6,2.4))]
# The thumb turns about its saddle joint both ways, so its base is round there.
DOME=[(-3,.18),(-2.75,.4),(-2,.62),(-.6,.81),(1.2,.94)]
# Flesh beyond the end bones of the thumb and the fingers.
TIPS=[5.7,3.8,3.9,3.9,3.7]
NAMES=['index','middle','ring','little']


def place(at):
    """From the directions of the tables to those of HAND."""
    return -at[0],at[2],at[1]


def body(p):
    return tuple(w+sum(p[k]*HAND[k][i] for k in range(3)) for i,w in enumerate(WRIST))


def shaft(z,u,v):
    """A long bone is flat toward the palm."""
    return u,v*(1-.16*between(v,0,-1))


def metacarpal(length,base,shank,r,dome=()):
    (w,d),(a,b)=base,shank
    rows=[(z,0,0,k*w,k*d,1) for z,k in dome] or [(-.9,0,0,.72*w,.74*d,.8),(.3,0,0,.95*w,.95*d,.78)]
    rows+=[(3 if dome else 2.4,0,0,w,d,.8),(7,0,.3,.9*w,.9*d,.88),
          (15,0,.9,.5*(w+a)-.6,.5*(d+b)-.6,1),(.45*length,0,1.5,a,b,1),(length-17,0,.9,a+.7,b+.4,1),
          (length-8,0,.1,r-.8,r-.9,.94),(length-3,0,0,r,r+.1,.95)]
    rows+=[(length+r*z,0,0,r*w,r*w,1) for z,w in ((0,1),(.3,.954),(.55,.835),(.75,.661),(.9,.436),(.985,.17))]
    return sections(rows,24,3.5,shaft)


def phalanx(length,start,size):
    """`start` is where the base begins beyond the joint above it, `length` where the hinge below it lies."""
    (w,d),(a,b),(h,r)=size
    rows=[(start,0,0,.93*w,.93*d,.86),(start+1,0,0,w,d,.86),(start+4,0,.2,.93*w,.93*d,.9),
          (start+.27*(length-start),0,.7,.5*(w+a)-.4,.5*(d+b)-.3,1),(start+.6*(length-start),0,.9,a,b,1),
          (length-6,0,.4,.5*(a+h),.5*(b+r),.96),(length-2,0,0,h,r,.86)]
    rows+=[(length+r*z,0,0,h*(.55+.45*w),r*w,.84) for z,w in ((.2,.98),(.5,.866),(.75,.661),(.9,.436),(.99,.14))]
    return sections(rows,24,3,shaft)


def tip(length,start,size):
    (w,d),(a,b),(h,r)=size
    rows=[(start,0,0,.93*w,.93*d,.86),(start+.8,0,0,w,d,.86),(start+3,0,.1,.86*w,.86*d,.92),
          (start+.5*(length-start),0,.4,a,b,1),(length-3.2,0,.1,h,r,.9),(length-1.1,0,-.2,.86*h,.74*r,.94),
          (length,0,-.3,.42*h,.3*r,1)]
    return sections(rows,24,2,shaft)


def beyond(point,normal,s,size=60):
    """A block that starts at a plane."""
    x,y,z=unit(normal)
    x*=s
    return (f'box({size},{size},{size}) | align_z0(0) | rot'+triple((0,degrees(acos(max(-1.,min(1.,z)))),0))
            +' | rot'+triple((0,0,degrees(atan2(y,x))))+' | move'+triple((s*point[0],point[1],point[2])))


def carpals(s,bases):
    """Ovals, parted halfway. `bases` holds the ends of the metacarpals that each one carries."""
    egg={}
    for name,(at,radii,(side,rise)) in CARPALS.items():
        z=unit(place((side,1,rise)))
        egg[name]=(place(at),(radii[0],radii[2],radii[1]),square(z,(1,0,0)))
    def level(name,p):
        """Below 1 inside the oval, and the direction in which that grows."""
        c,r,axes=egg[name]
        q=[dot(minus(p,c),a)/k for a,k in zip(axes,r)]
        grow=(0,0,0)
        for a,k,v in zip(axes,r,q):grow=plus(grow,a,v/k)
        return sqrt(dot(q,q)),grow
    out={}
    for name,(c,r,(x,y,z)) in egg.items():
        turn=(degrees(atan2(y[2],z[2])),degrees(-asin(max(-1.,min(1.,x[2])))),degrees(atan2(x[1],x[0])))
        solid='sphere(1,segs=32,rings=20) | scale'+triple(r)
        for k,angle in enumerate(turn):
            solid+=' | rot'+triple([(angle if k==0 else s*angle) if i==k else 0 for i in range(3)])
        solid+=' | move'+triple((s*c[0],c[1],c[2]))
        for other,(d,_,_) in egg.items():
            if other==name:continue
            lo,hi=0.,1.
            for _ in range(40):
                t=(lo+hi)/2
                p=mix(c,d,t)
                lo,hi=(t,hi) if level(name,p)[0]<level(other,p)[0] else (lo,t)
            if level(name,p)[0]<1.16:
                away=unit(minus(level(name,p)[1],level(other,p)[1]))
                solid=cut(solid,beyond(plus(p,away,-SPACE/2),away,s))
        for at,way in bases.get(name,()):
            solid=cut(solid,beyond(plus(at,way,(DOME[0][0]-.3 if name=='trapezium' else -.9)-SPACE),way,s))
        out[name]=solid
    # The hook of the hamate and the pea-shaped bone hold the roof of the carpal tunnel.
    out['hamate']=add(out['hamate'],oval((s*12.6,-9.4,21),(2.5,6.4,4.6),20))
    out['pisiform']=oval((s*17.8,-9.9,4.4),(4.3,3.2,5.2),24)
    return out


def hand(cat):
    for side,s in (('L',1),('R',-1)):
        cat.pair(side,'hand')
        wrist=54 if s==1 else 80
        # Thumb: its frame has the pad on the palm side.
        line=[finger_point(0,t) for t in THUMB]
        frame=[square(minus(b,a),cross(minus(b,a),PAD)) for a,b in zip(line,line[1:])]
        base,shank,r=FIRST
        long=lambda a,b:sqrt(dot(minus(b,a),minus(b,a)))
        inside=lambda p:tuple(dot(minus(p,WRIST),a) for a in HAND)
        saddle=[(inside(line[0]),unit(tuple(dot(frame[0][2],a) for a in HAND)))]
        bases={'trapezium':saddle}
        roots=[]
        for k,(at,*_) in enumerate(PALM):
            start,end=place(at),inside(finger_point(k+1,0))
            way=unit(minus(end,start))
            roots.append((start,way))
            bases.setdefault(['trapezoid','capitate','hamate','hamate'][k],[]).append((start,way))
        groups=('hand','wrist')
        for name,expr in carpals(s,bases).items():
            cat.add(name,name,'bone',put(expr,WRIST,HAND,s),wrist,groups,skin=(1.3,None))
        def bone(key,name,expr,joint,axes,origin,*cups):
            solid=put(expr,origin,axes,s)
            for cup,at,turn in cups:solid=cut(solid,put(cup,at,turn,s))
            cat.add(key,name,'bone',solid,joint,('hand',))
        ball=lambda r:oval((0,0,0),(r+JOINT,)*3,32)
        roll=lambda r:f'cyl({number(r+JOINT)},40,segs=36,axis=x)'
        d=wrist+1
        bone('metacarpal_1','metacarpal of the thumb',metacarpal(long(line[0],line[1]),base,shank,r,DOME),d,frame[0],line[0])
        near,far=THUMBS
        bone('proximal_phalanx_1','proximal phalanx of the thumb',phalanx(long(line[1],line[2]),r-1,near),d+1,
             frame[1],line[1],(ball(r),line[1],frame[1]))
        bone('distal_phalanx_1','distal phalanx of the thumb',tip(long(line[2],line[3])-TIPS[0],near[2][1]-.4,far),d+2,
             frame[2],line[2],(roll(near[2][1]),line[2],frame[1]))
        for name,x in (('outer',-2.4),('inner',3.7)):
            at=(s*x,-r-1.1,long(line[0],line[1])-1.2)
            cat.add(name+'_sesamoid',name+' sesamoid of the thumb','bone',
                    put(oval(at,(2,1.2,2.4),16),line[0],frame[0],s),d,('hand',))
        for k,(at,base,shank,r) in enumerate(PALM):
            start=body(roots[k][0])
            joints=[finger_point(k+1,t) for t in (0,.48,.76,1)]
            out=square(minus(joints[0],start),HAND[0])
            first=d+4+4*k      # the first joint of this finger; its metacarpal comes one before
            bone(f'metacarpal_{k+2}',f'metacarpal of the {NAMES[k]} finger',
                 metacarpal(long(start,joints[0]),base,shank,r),first-1,out,start)
            axes=[square(minus(b,a),HAND[0]) for a,b in zip(joints,joints[1:])]
            size=FINGERS[k]
            spans=[long(a,b) for a,b in zip(joints,joints[1:])]
            bone(f'proximal_phalanx_{k+2}',f'proximal phalanx of the {NAMES[k]} finger',
                 phalanx(spans[0],r-1,size[0]),first,axes[0],joints[0],(ball(r),joints[0],axes[0]))
            bone(f'middle_phalanx_{k+2}',f'middle phalanx of the {NAMES[k]} finger',
                 phalanx(spans[1],size[0][2][1]-.4,size[1]),first+1,axes[1],joints[1],
                 (roll(size[0][2][1]),joints[1],axes[0]))
            bone(f'distal_phalanx_{k+2}',f'distal phalanx of the {NAMES[k]} finger',
                 tip(spans[2]-TIPS[k+1],size[1][2][1]-.4,size[2]),first+2,axes[2],joints[2],
                 (roll(size[1][2][1]),joints[2],axes[1]))
