"""Original collarbone, shoulder blade, humerus, ulna and radius. Millimetres, left side, +X toward the left.

The balls and hinges sit on the joint centres of the rig. The collarbone and the edges of the blade
lie under the lines that crates/franken-people/src/landmarks.rs raises on the skin. Sizes follow the
surveys in docs/references.md. Each joint face keeps room for the cartilage of both bones.
"""
from math import acos, asin, atan2, cos, degrees, pi, sin, sqrt
from .engine import between, bell, ellipse, loft, mix, number, profile
from .solids import oval, pipe, sections, triple
from .skeleton import ELBOW, SHOULDER, WRIST, mirror

HEAD=24.05     # radius of the ball of the shoulder before its skin is evened out, 23.8 after
CAPITULUM=12.  # its distance from the middle of the elbow, towards the thumb side


def dot(a,b):return sum(p*q for p,q in zip(a,b))
def minus(a,b):return tuple(p-q for p,q in zip(a,b))
def plus(a,b,t=1.):return tuple(p+q*t for p,q in zip(a,b))
def cross(a,b):return (a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0])
def unit(a):
    r=sqrt(dot(a,a))
    return tuple(p/r for p in a)


def square(up,side):
    """Axes across and along a bone: `side` made square to `up`, the back, and `up`."""
    up=unit(up)
    x=unit(plus(side,up,-dot(side,up)))
    return x,cross(up,x),up


# The rig bends the elbow about its X axis after it has turned the hanging arm straight down.
ARM=minus(SHOULDER,ELBOW)
LENGTH=sqrt(dot(ARM,ARM))
def hinge():
    u=unit(ARM)
    # Shortest turn from +Z to the direction of the arm, applied to X.
    a=cross((0,0,1),u)
    c=u[2]
    x=(1,0,0)
    return unit(plus(plus(mix((0,0,0),x,c),cross(a,x)),a,dot(a,x)/(1+c)))
HINGE=hinge()
UPPER=square(ARM,HINGE)
FORE=square(minus(ELBOW,WRIST),HINGE)


def put(expr,origin,axes,s):
    """Move a solid from the axes of its bone into the body. Local x is already multiplied by `s`."""
    x,y,z=axes
    x=tuple(s*v for v in mirror(x,s))
    y,z=mirror(y,s),mirror(z,s)
    turn=(degrees(atan2(y[2],z[2])),degrees(-asin(max(-1.,min(1.,x[2])))),degrees(atan2(x[1],x[0])))
    for k,angle in enumerate(turn):
        expr+=' | rot'+triple([angle if i==k else 0 for i in range(3)])
    return expr+' | move'+triple(mirror(origin,s))


def spool(table,s,wider=0.,n=40):
    """Round about local X. Rows hold the place along the axis and the radius there."""
    rows=sorted((s*x,r+wider) for x,r in table)
    return loft([(x,ellipse(0,0,r,r,n)) for x,r in rows])+' | rot'+triple((0,90,0))


def cap(centre,axis,radius,low,s,n=40,rings=14):
    """Part of a ball beyond a plane at `low` from its centre."""
    start=acos(low/radius)
    rows=[]
    for i in range(rings+1):
        a=start+(.09-start)*i/rings
        rows.append((radius*cos(a),ellipse(0,0,radius*sin(a),radius*sin(a),n)))
    x,y,z=axis
    return (loft(rows)+' | rot'+triple((0,degrees(acos(z)),0))+' | rot'+triple((0,0,degrees(atan2(y,s*x))))
            +' | move'+triple((s*centre[0],centre[1],centre[2])))


def add(base,*parts):return base+''.join(' | add('+p+')' for p in parts)
def cut(base,*parts):return base+''.join(' | cut('+p+')' for p in parts)


# Along the hinge from the inner edge of the trochlea to the outer edge of the capitulum.
ELBOW_SPOOL=[(-23,12.6),(-21.5,13.9),(-19,13.8),(-15,11.6),(-11,9.6),(-7.5,8.8),(-4,9.3),(-.5,10.2),
             (2.4,9.7),(5,9.6),(8.5,10.5),(12,10.8),(15.5,10.1),(18.3,8.2),(20,5.6)]
# Height above the hinge, centre, half width and half depth, squareness. The hinge lies in front of the
# shaft, which leaves the elbow room to close.
HUMERUS=[
    (9,-1,7.6,17,6,.9),(13,-1.5,9,25.4,7.8,.86),(22,-1.3,10.6,26.2,8,.86),(34,-.5,10.4,20.5,8.1,.88),
    (50,.5,8.8,15.2,8.7,.94),(75,2,6.2,11.9,9.9,1),(110,3,3.6,10.7,10.5,1),(160,4,1,10.9,11.2,1),
    (195,5,0,11.4,11.5,1),(235,5.5,-1,11.7,12,1),(262,6,-2,13.4,14,1),(282,6.6,-2.4,18.2,18,1),
    (298,7,-2.6,21.8,20.6,1),(312,7.6,-2.6,22.4,20.6,1),(324,8.6,-2,19.6,17.3,1),
    (331,10,-1,14.2,11.6,1),(335,11,0,6.6,5.4,1)]
# The ball looks inwards, up and 28 degrees back.
BALL=(-sin(.84)*cos(.49),sin(.84)*sin(.49),cos(.84))


def humerus(s):
    def shape(z,u,v):
        a=atan2(v,s*u)
        def around(at,width):return bell((a-at+pi)%(2*pi)-pi,0,width)
        r=1.
        # Groove for the long tendon of the biceps between the two tubercles.
        r-=.19*around(-1.02,.23)*between(z,232,286)*between(z,332,318)
        r+=.13*around(-1.66,.42)*bell(z,303,15)
        # Rough lateral area where the deltoid ends, and the spiral groove below and behind it.
        r+=.17*around(-.2,.55)*bell(z,196,34)
        r-=.08*around(1.3-.012*(z-150),.45)*bell(z,146,42)
        return r*u,r*v
    place=[(z,s*x,*rest) for z,x,*rest in HUMERUS]
    top=(0,0,LENGTH)
    solid=add(sections(place,40,5,shape),cap(top,BALL,HEAD,-8.5,s),spool(ELBOW_SPOOL,s),
              oval((-25.4*s,8.8,13),(8.4,6.2,9.6),24,(0,-24*s,0)),oval((22.6*s,8,12),(6,6.4,10.4),24),
              oval((11*s,6.4,9),(12,7,9.4),24),oval((-20*s,5.4,11),(7.5,6,8),24))
    # The coronoid process enters the anterior fossa a little medial
    # to the centre of the trochlea at the end of flexion. Leave the
    # bridge of bone to the olecranon fossa intact.
    solid=cut(solid,oval((-8.6*s,19.5,12.5),(16.2,13.1,15.5),28),oval((-11.6*s,-3.6,17.4),(14.25,9.2,10),28),
              oval((12.5*s,-4.4,18.4),(11,8,9),28))
    return put(solid,ELBOW,UPPER,s)


# Height from the hinge. The hook embraces the trochlea, the head carries no part of the wrist.
ULNA=[
    (-261,-1,15,4.6,4.6),(-258,-1,15,7.6,7.4),(-252,-1,15,8.1,7.9),(-243,-1,15,6.4,6.4),
    (-220,-1.5,14.5,5.3,5.5),(-180,-2.7,14.2,5.6,6.2),(-130,-4.6,13.8,6.1,7.1),(-80,-6.4,11.8,7,8.1),
    (-50,-7.2,10.6,7.8,8.6),(-34,-7.8,10,9.2,10),(-22,-8,8.6,10.8,12.8),(-12,-8,11.4,11.3,12.4),
    (0,-8,15.4,11.4,10.9),(10,-8,16.6,11,10),(17,-8,16.4,9,8.2),(20.5,-8,16.2,4.8,4.4)]
RADIUS=[
    (-264,1,-7,8.6,11.6),(-262.5,1,-7,11.4,14.4),(-258,1,-6.6,12.4,15.8),(-248,1.5,-6.5,12.3,15.4),
    (-233,3,-7,10.8,12.4),(-210,6,-6.8,8.8,8.6),(-180,9.7,-7,7.7,7),(-135,12.6,-6,7.2,6.5),
    (-95,12.4,-2,7.2,7.2),(-60,11,-.4,7.1,7.4),(-44,10.6,0,7.3,7.7),(-36,11.6,0,6.9,6.9),
    (-27,12,0,7.5,7.5),(-23,12,0,10.9,10.7),(-20,12,0,11.7,11.4),(-14.6,12,0,11.5,11.2),(-13,12,0,10.2,9.9)]
WRIST_HEAD=(-1,15)


def forearm(s):
    def place(table):return [(z,s*x,*rest) for z,x,*rest in table]
    def ridged(z,u,v):
        # Sharp edges face each other, where the membrane between the bones is attached.
        f=1+.22*bell(atan2(v+.7,s*u-.7),0,.5)*bell(z,-140,70)
        return u*f,v*f
    ulna=add(sections(place(ULNA),32,5,ridged),oval((-8*s,-.4,-21),(10.6,10.4,14),28),oval((-8.4*s,-6.8,-16.4),(10.4,7.4,6.6),28),
             oval((-1.6*s,20.6,-261.5),(3.5,3.4,6.6),20))
    ulna=cut(put(ulna,ELBOW,FORE,s),put(spool(ELBOW_SPOOL,s,1.5),ELBOW,UPPER,s),
             put(f'cyl(13.5,14,segs=36) | move{triple((s*CAPITULUM,0,-19))}',ELBOW,FORE,s))

    def tuber(z,u,v):
        # The biceps pulls on a knob that faces the ulna and turns forward with the palm up.
        a=atan2(v,s*u)
        f=1+.32*bell((a+2.75+pi)%(2*pi)-pi,0,.62)*bell(z,-43,9)
        f+=.2*bell((a-2.2+pi)%(2*pi)-pi,0,.45)*bell(z,-140,68)
        return u*f,v*f
    radius=add(sections(place(RADIUS),32,5,tuber),oval((.6*s,-18.6,-263.5),(6.2,4.8,8.4),24))
    x,y=WRIST_HEAD
    radius=cut(radius,oval((12*s,0,0),(15.6,15.6,15.6),36),oval((1*s,-6.4,-277),(13,17,14.6),32),
               f'cyl(10.2,17,segs=32) | move{triple((s*x,y,-254))}')
    return ulna,put(radius,ELBOW,FORE,s)


# Middle line under the skin, half height and half depth. The inner two thirds bow forward.
CLAVICLE=[
    ((28.6,-71.6,1457),8.4,7),((29.6,-72,1457),10.6,9),((31.4,-72.7,1457.2),11.2,9.4),((37,-75,1458.4),9.8,8.8),((50,-76.4,1461),7.2,7.2),((70,-72.6,1464),5.9,6.3),
    ((90,-64.4,1467.6),5.7,6),((110,-53,1473),5.6,6.2),((128,-41.4,1479),5.4,7.2),((143,-31,1486),5.1,9),
    ((154,-23,1492.4),4.9,10),((160,-18.8,1496.4),4.4,8.9),((161.6,-17.7,1497.2),2.8,6.8)]


def clavicle(s):
    """Upright sections that move forward and back along X."""
    rows=[]
    knots=[(p[0],p[1],p[2],a,b) for p,a,b in CLAVICLE]
    lo,hi=knots[0][0],knots[-1][0]
    for i in range(34):
        x=lo+(hi-lo)*i/33
        y,z,tall,deep=profile(knots,x)
        rows.append((s*x,[(-z-q,y+p) for p,q in ellipse(0,0,deep,tall,28)]))
    # A loft rises along Z, and a quarter turn lays it down along X.
    return loft(sorted(rows))+' | rot'+triple((0,90,0))


# From the joint centre towards the socket: inwards and backwards along the blade.
SOCKET=unit((-.812,.572,-.09))
GLENOID=plus(SHOULDER,SOCKET,HEAD+3.4)
# Height, inner edge, outer edge, bow to the back in the middle and half thickness of the outer edge.
BLADE=[
    (1317,(92,84.6),(99,81),0,2.6),(1321,(87,86),(105,77.6),.6,3.4),(1332,(82.6,88),(114.6,70.6),1.8,4.6),
    (1356,(76,90.4),(127.6,55),4.2,5.2),(1384,(71.6,90),(138.6,42.6),6,5.2),(1412,(68.6,87),(148.4,33),6.6,5.2),
    (1436,(67,85),(155,26),6,5.4),(1452,(66.4,79.4),(155,25.4),5,4.4),(1462,(66.8,75.4),(150,29),4.2,3),
    (1470,(68,72),(140,35),3,2.2),(1478,(70,69),(118,47),1.4,2),(1483.5,(74,66),(91,59.6),.4,1.9)]
# The free edge of the spine and its root on the blade, from the inner border outwards.
SPINE=[((70,87.4,1440),(70,80,1441)),((90,86,1446.6),(90,67,1445.6)),((112,76.4,1453),(112,53,1450)),
       ((132,66,1461),(130,41,1455)),((148,59.4,1470),(145,31.6,1460))]
# Outer and inner edge of the acromion from back to front, halfway through its thickness.
ROOF=[((172,47,1490),(160,52,1486.4)),((184,40,1494.6),(160,46,1490.6)),((191,30,1498.4),(162.6,36,1497.4)),
      ((194.4,17,1501.4),(166,24,1502.4)),((194,3,1503),(168.2,11,1504.4)),((190,-8,1502.4),(168.4,0,1504.6)),
      ((184,-15,1500.8),(169,-8,1503.6)),((177.6,-18.6,1499.6),(171.4,-14,1501.2))]


def blade_axes():
    out=mix((0,0,0),SOCKET,-1.)
    return square(out,(-.5,-.8,.05))


def scapula(s):
    rows=[]
    n=20
    for i,(z,*_) in enumerate(BLADE):
        steps=max(1,round((BLADE[i+1][0]-z)/6)) if i<len(BLADE)-1 else 1
        for j in range(steps):
            at=z+(BLADE[i+1][0]-z)*j/steps if j else z
            ax,ay,bx,by,bow,edge=profile([(h,*a,*b,c,d) for h,a,b,c,d in BLADE],at)
            dx,dy=bx-ax,by-ay
            r=sqrt(dx*dx+dy*dy)
            # Normal of the section, towards the back.
            nx,ny=-dy/r,dx/r
            if ny<0:nx,ny=-nx,-ny
            def half(t):
                body=1.9+(edge-1.9)*between(t,.72,.93)-.65*bell(t,.42,.25)
                end=min(t/.03,(1-t)/.06,1.)
                return max(.3,body*sqrt(end*(2-end)))
            back,front=[],[]
            for k in range(n+1):
                t=.5-.5*cos(pi*k/n)
                x=ax+dx*t+nx*bow*sin(pi*t)
                y=ay+dy*t+ny*bow*sin(pi*t)
                h=half(t)
                back.append((s*(x+nx*h),y+ny*h))
                front.append((s*(x-nx*h),y-ny*h))
            rows.append((at,back+front[::-1]))
    solid=loft(rows)
    # The neck widens to the pear-shaped socket. Its hollow is a little flatter than the ball.
    def pear(z,u,v):
        narrow=1-.2*between(v,0,1)-.14*bell(v,.42,.2)*between(u,0,1)
        return u*narrow,v
    neck=sections([(-54,0,-2,2.6,9,1),(-46,0,-2,4.4,14,1),(-34,0,-2,6.4,19.4,.95),(-22,0,-1,9.4,23,.93),(-10,0,0,12,20.4,.95),
                   (-1.4,0,0,14.7,18.4,.97),(5.4,0,0,14.4,18,.97)],36,4,pear)
    axes=blade_axes()
    neck=put(neck,GLENOID,axes,s)
    hollow=plus(GLENOID,SOCKET,-33.)
    # A plate from the back of the blade to a thick crest, which runs out into the acromion.
    plate='sheet(['+','.join('['+','.join(triple(mirror(mix(low,crest,t),s)) for t in (0,.5,1))+']'
                             for crest,low in SPINE)+'],thickness=4.2)'
    line=[mix(SPINE[0][0],SPINE[1][0],.6)]+[p for p,_ in SPINE[1:]]+[(159,55.6,1478),(168,49.8,1486)]
    crest=pipe([mirror(p,s) for p in line],4.4,6.2,16)
    ends=[oval(mirror(line[0],s),(13,4.6,5.2),24,(0,-17*s,-8*s)),oval(mirror(line[-1],s),(9,7,4.6),24,(0,-20*s,-40*s))]
    # The roof over the ball, from the corner at the back to the joint with the collarbone.
    roof=[]
    for q,(outer,inner) in enumerate(ROOF):
        over=mix(outer,inner,.5)
        roof.append('['+','.join(triple(mirror(p,s)) for p in (outer,(over[0],over[1],over[2]+1.1),inner))+']')
    solid=add(solid,neck,plate,crest,*ends,'sheet(['+','.join(roof)+'],thickness=6.6)')
    hook=[(147,31,1470),(150,17,1481),(154,3,1486.4),(159,-11,1485.4),(162,-21,1481)]
    solid=add(solid,pipe([mirror(p,s) for p in hook],6.6,5.6,18),oval(mirror(hook[-1],s),(6.2,7.4,5.6),20),
              oval(mirror(hook[0],s),(9.6,10,9.4),20))
    return cut(solid,oval(mirror(hollow,s),(33,33,33),64)),(0,0,38*s)


def upper(cat):
    for side,s in (('L',1),('R',-1)):
        cat.pair(side,'upper')
        base=48 if s==1 else 74
        blade,flat=scapula(s)
        ulna,radius=forearm(s)
        for key,name,expr,joint,voxel,turn,groups in (
                ('clavicle','collarbone (clavicle)',clavicle(s),base,2.,None,('shoulder',)),
                ('scapula','shoulder blade (scapula)',blade,base+1,2.,flat,('shoulder',)),
                ('humerus','humerus',humerus(s),base+2,2.2,None,('shoulder','upper_arm','elbow')),
                ('ulna','ulna',ulna,base+4,2.,None,('elbow','forearm')),
                ('radius','radius',radius,base+5,2.,None,('elbow','forearm'))):
            cat.add(key,name,'bone',expr,joint,groups,skin=(voxel,turn))
