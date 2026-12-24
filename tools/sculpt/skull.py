"""Skull, lower jaw and teeth inside the drawn head. Millimetres, +X to the left, -Y to the front.

The braincase follows the head at the depth of the scalp. The face lies under the skin at the depths that
Sultanova, Bayramov and Maharammova measured in 300 scans, the length, the height and the breadths are held
against Kalkan and others (docs/references.md). The jaw turns about the rig's axis. That lies 22 mm below its knuckles,
so these slide forwards as the mouth opens, and the socket is an arc around the same axis.
"""
from math import cos, pi, sin
from .dentition import crown
from .engine import loft, number, power, profile
from .skeleton import mirror
from .solids import axis, oval, pipe, sections, triple
from .spine import BEAM, bar, beam, smooth
from .upper import add, cut

# Height, front and back end, half breadth, where along the head that lies, and how square the outline is
# in front and behind.
VAULT=[(1644.5,4,46,22,26,2,2),(1647,-2,55,35,27,2,2),(1653,-10,72,49,27,2,2),(1660,-20,86,56.5,26,2,2),
       (1668,-30,94,60.5,24,2,2),(1676,-37,97,62,24,2.05,1.95),(1684,-46,98.6,63.2,25,2.1,1.9),
       (1692,-62,99.3,63.8,28,2.2,1.9),(1700,-82,99.6,64.4,31,2.3,1.9),(1706,-84.6,99.6,65,31,2.35,1.88),
       (1712,-84.4,99.3,65.8,31,2.5,1.85),(1720,-82.6,98.5,66.6,30,2.6,1.84),(1730,-80,96.8,67.2,28,2.62,1.84),
       (1740,-74.6,93.0,66.9,25,2.52,1.9),(1750,-67.0,88.1,65,22,2.3,1.9),(1760,-59.5,81.6,61.4,21,2.25,1.9),
       (1768,-51.4,74.5,56.5,20,2.2,1.9),(1775,-42.9,66.9,50.6,19,2.15,1.95),(1781,-33.8,58.4,43.9,18,2.1,2),
       (1786,-23.6,49,35.4,16,2,2),(1790,-12.8,38.6,26,14,2,2),(1793,-1.5,27.6,15.6,13,2,2),(1794.3,6,20,8,13,2,2)]
# The front of the face as horizontal slices: height, then half an outline from the middle in front round the
# cheek to the middle behind. Eye sockets, nose and mouth are carved out of it.
FACE=[(1726,0,-70,6,-69.6,12,-68.6,18,-66.8,24,-64,29,-60.6,32.4,-57,33.4,-53,31,-49.6,26,-47,16,-45,0,-45),
      (1718,0,-79.8,7,-79.4,14.6,-78.6,23,-76.4,31,-72.2,38,-66.6,42.6,-60.6,44,-55,41.6,-50.4,35,-47,20,-45,0,-45),
      (1712,0,-84.4,7.6,-84.1,16,-83.6,25,-81.6,34,-76.8,42,-70.4,47.4,-63.6,49.4,-57.4,47,-51.2,39,-46.6,22,-44,0,-44),
      (1706,0,-85.7,8,-85.8,16,-85.8,25,-84.3,34,-80.8,43,-74.6,49.6,-67.2,52.6,-60,50.6,-52.6,41,-46,22,-44,0,-44),
      (1699,0,-84.4,8,-83.7,16,-83.6,25,-83,34,-80,43,-74.4,50,-67,54,-60,52,-52.5,41,-45,22,-43,0,-43),
      (1692,0,-82.5,5,-81.9,11,-81.2,22,-81,33,-78.6,43,-73.6,50,-66.6,54,-59,51,-51.5,40,-44,22,-42,0,-42),
      (1684,0,-85.8,5,-84.6,10,-82.6,21,-80.6,33,-78,43.5,-73,50.6,-65.8,54.2,-58,50.6,-50.5,39,-42,22,-42,0,-42),
      (1676,0,-93,5.6,-90,11,-84,21,-80.4,33,-78.6,44,-73,51.6,-65,55.4,-56.4,51,-49,38,-41,22,-41,0,-41),
      (1669,0,-99,7,-93.6,12.6,-85,22,-80.8,33,-79,44.4,-72,52.4,-64,56.4,-55,51.6,-48,37,-41,22,-41,0,-41),
      (1661,0,-99.4,8,-92.2,14.4,-83,22.6,-77.8,32.6,-75,43,-69.6,51,-62.6,54.4,-54,48.6,-48,36,-41,22,-40.5,0,-40.5),
      (1653,0,-92,8,-87,14.6,-80.6,21.6,-75,29,-70.4,36.6,-65.6,42,-59.6,43.6,-53,40.6,-47,34,-40.5,21,-40,0,-40),
      (1645,0,-86,7,-84.4,13.6,-80,19.6,-74.4,25,-67.6,29.4,-60.4,32.4,-53,33.4,-46.6,32.6,-41,30,-37.6,20,-37,0,-37),
      (1638,0,-83.4,7,-82.4,13.8,-79,19.8,-74,24.6,-67.4,28.4,-59.8,30.8,-52,31.8,-45.4,31.6,-40,29.4,-36.4,20,-36,0,-36),
      (1631,0,-82.4,7,-81.6,14.2,-78.8,20.8,-74.4,26,-68,29.8,-60,32.2,-52,33.2,-45,32.8,-39.4,30,-36,20,-35.4,0,-35.4),
      (1624.4,0,-82.6,7,-81.8,14.2,-79.,21,-75.,26.2,-69,30,-60.8,32.4,-52.2,33.4,-45,32.8,-39.6,30,-36.4,20,-36,0,-36)][::-1]
# The room for the brain above its floor. The three hollows below are balls.
ROOM=[(1700,-18,87,49,32,2,2),(1705,-32,90,52,29,2.1,2),(1710,-64,91.4,55,27,2.4,1.9),(1714,-77,91.8,56.8,28,2.5,1.85),
      (1722,-75.6,91.4,59.6,28,2.4,1.8),(1730,-72.4,89.8,60.6,27,2.4,1.8),(1740,-66.4,86,60.3,25,2.35,1.9),
      (1750,-59.3,81,58.3,22,2.3,1.9),(1760,-51,74,54.4,21,2.2,1.9),(1768,-42.6,66.6,49.2,20,2.15,1.95),
      (1775,-33,57.8,42,19,2.1,2),(1781,-21.6,47,33,17,2,2),(1785.5,-9,35.6,22.6,15,2,2),(1788,3,23,9,13,2,2)]
# Eye sockets from the opening of the nerve to well in front of the face: how far forward, centre, half
# breadth and half height.
ORBIT=[(-20,14.5,1692,3,3),(-26,16,1692,5,5.6),(-36,20.4,1691.3,9.4,10.8),(-46,25,1690.4,13.4,14.6),(-56,29.4,1689.4,17.3,17),
       (-64,31.3,1688.7,18.9,17.6),(-72,31.6,1688.3,19.2,17.3),(-80,32.4,1687.6,20.2,17.5),(-92,34,1686,23.6,19),(-106,36,1684,28,22)]
# Middle line of the bone that holds the upper teeth, and of the one that holds the lower ones.
UPPER=[(0,-80.8),(5,-80.2),(11.5,-77.7),(16.5,-74.0),(20.7,-68.8),(23.7,-62.8),(26.2,-55),(27.9,-46),(28.2,-37)]
# The ledge around the roots of the lower teeth follows the middle of their row.
LEDGE=[(-3.4,-77.5,1602.4),(2.4,-77.6,1602.4),(8.4,-75.9,1602.2),(13.9,-72.4,1602.2),(18.3,-67.4,1602.4),(21.3,-61.6,1602.8),(24.4,-53.6,1603.8),(27.,-45.,1605.4),(29.4,-37,1607.6)]
LOWER=[(2.2,-76.,1596.6),(6.4,-75.4,1596.6),(12.5,-72.6,1596.8),(19.4,-65.2,1597.4),(24.6,-56,1598.6),(29.7,-46,1600.6),
       (34.3,-36,1603.6),(36.8,-28,1606.6),(37.6,-20,1610)]
# The back teeth behind the visible six: middle, breadth along the row and across, height of the crown,
# number of roots, and how far their ends lean towards the tongue.
BACK={'upper':(('first premolar',21.3,-71.1,6.4,8.8,8.4,1,3.4),('second premolar',24.05,-64.8,6.6,8.8,8.,1,2.6),
               ('first molar',26.3,-56.7,9.8,10.8,7.6,3,1.6),('second molar',28.,-46.9,9.4,10.6,7.2,3,1.2)),
      'lower':(('first premolar',18.2,-68.3,6.1,7.6,8.2,1,0.),('second premolar',21.1,-62.3,7.,8.,8.,1,-.6),
               ('first molar',24.35,-53.85,10.1,10.2,7.6,2,-2.4),('second molar',27.1,-42.8,10.,9.8,7.2,2,-5.2))}
FRONT=('central incisor','lateral incisor','canine')
# Edges of both rows, where the drawn front teeth end.
BITE={'upper':1615.6,'lower':1614.9}
# The rig's jaw joint. The knuckle and the socket are arcs around this line.
PIVOT=(-5.,1638.)
KNUCKLE=(48.,-5.6,1660.)


def ring(front,back,half,middle,e,f,n=72):
    """Outline of the head seen from above."""
    out=[]
    for i in range(n):
        a=2*pi*i/n
        k=e if sin(a)<0 else f
        x,y=power(cos(a),2/k),power(sin(a),2/k)
        out.append((half*x,middle+y*(back-middle if y>0 else middle-front)))
    return out


def shell(table,n=72,step=4.):
    rows=[]
    for (a,*_),(b,*_) in zip(table,table[1:]):
        k=max(1,round((b-a)/step))
        rows+=[a+(b-a)*i/k for i in range(k)]
    return loft([(z,ring(*profile(table,z),n)) for z in rows+[table[-1][0]]])


def tunnel(rows,s=1,n=36,e=1.):
    """A hole that runs from the back to the front: distance along the head, centre, half breadth, half height."""
    out=[]
    for y,x,z,rx,rz in sorted(rows,key=lambda r:-r[0]):
        out.append((-y,[(s*x+rx*power(cos(2*pi*i/n),e),z+rz*power(sin(2*pi*i/n),e)) for i in range(n)]))
    return loft(out)+' | rot(90,0,0)'


def arch(line,out,back):
    """Closed outline of a row of teeth, moved outwards by `out`, or inwards. It ends straight at the back."""
    left=[]
    for i,(x,y) in enumerate(line):
        (ax,ay),(bx,by)=line[max(i-1,0)],line[min(i+1,len(line)-1)]
        if i==0:ax,ay=-bx,by
        u,v=bx-ax,by-ay
        size=(u*u+v*v)**.5
        d=out[i] if isinstance(out,(list,tuple)) else out
        left.append((x+v/size*d,y-u/size*d))
    left=[p for p in left if p[1]<back]
    left.append((left[-1][0],back))
    return [(-x,y) for x,y in left[:0:-1]]+left


def mask(step=3.5,fine=4):
    """The solid front of the face. The outline runs smoothly through the points of each slice."""
    rows=[]
    for (a,*_),(b,*_) in zip(FACE,FACE[1:]):
        k=max(1,round((b-a)/step))
        rows+=[a+(b-a)*i/k for i in range(k)]
    out=[]
    for z in rows+[FACE[-1][0]]:
        flat=profile(FACE,z)
        half=list(zip(flat[::2],flat[1::2]))
        ring_=half+[(-x,y) for x,y in half[-2:0:-1]]
        n=len(ring_)
        row=[]
        for i in range(n):
            p,q,r,t=(ring_[(i+k)%n] for k in (-1,0,1,2))
            for j in range(fine):
                u=j/fine
                row.append(tuple(.5*(2*q[k]+(r[k]-p[k])*u+(2*p[k]-5*q[k]+4*r[k]-t[k])*u*u+(3*q[k]-p[k]-3*r[k]+t[k])*u**3) for k in (0,1)))
        out.append((z,row))
    return loft(out)


def plate(outline,inner,outer,s):
    """An upright plate seen from the side: a convex outline of distance along the head and height."""
    cy,cz=(sum(p[k] for p in outline)/len(outline) for k in (0,1))
    rows=[]
    for t,k in ((0,.9),(.12,.97),(.35,1),(.65,1),(.88,.97),(1,.9)):
        x=inner+(outer-inner)*t
        rows.append((s*x,[(cy+(y-cy)*k,cz+(z-cz)*k) for y,z in outline]))
    return loft(rows if s>0 else rows[::-1])+' | rot(90,0,0) | rot(0,0,90)'


def cranium():
    parts=[]
    for s in (1,-1):
        def m(p):return mirror(p,s)
        # The cheek arch.
        parts+=[pipe(smooth([m(p) for p in ((49,-58,1662.4),(55.6,-49,1663.4),(59.8,-37,1665),(61.4,-24,1667),(60.8,-10,1668.8),(59,5,1669.8))],4.),2.7,5.5,16),
                oval(m((53,-52,1662.8)),(4.8,13,8.8),28,(0,0,s*-32))]
        parts+=[
            # Wing of the wedge bone, from the side of the head to the back of the eye socket.
            beam(m((22,-30,1684)),m((50,-42,1696)),11.,5.,BEAM,24),
            beam(m((44,-46,1694)),m((51.4,-59,1693)),9.,3.2,BEAM,20),
            # The rock that holds the ear, the root of the cheek arch and the knob behind the ear.
            beam(m((12,-14,1662)),m((52,12,1663)),8.4,8.6,BEAM,24),
            oval(m((56.4,2,1669)),(5.6,13,5.6),28),oval(m((49,-16,1668)),(12.4,13,7.6),32),oval(m((43.4,-44.6,1690.4)),(5.6,5.2,9.4),24),
            oval(m((52.4,25,1656)),(9.6,14.5,16),32,(0,s*-10,0)),oval(m((50.6,22,1646)),(6.8,8.6,9.4),28,(0,s*-10,0)),
            oval(m((41,42,1664)),(18.5,25,14.6),36),
            # Two thin plates behind the upper jaw.
            beam(m((12.6,-31,1672)),m((11.4,-34.5,1641)),4.6,1.7,BEAM,16),
            beam(m((14,-31,1671)),m((19,-32,1643)),6.4,1.7,BEAM,16),
            # Knuckle that rests on the first neck vertebra.
            oval(m((16.8,13.6,1644.7)),(5.4,9.2,6.4),28,(0,s*22,0)),
            axis(m((35,13,1652)),m((30.4,3.6,1631)),2.7,None,[(0,1.6,1.6,0,0),(.2,1,1,0,0),(.8,.8,.8,0,0),(1,.5,.5,0,0)],n=14)]
    parts+=[
        # From the front edge of the opening for the spine to the floor below the brain.
        beam((0,7.6,1649),(0,-26,1674),5.6,12.5,BEAM,24),oval((0,-30,1684),(17,17,13),28),
        # Between the eye sockets.
        beam((0,-34,1684),(0,-79,1692),13.,8.6,[(0,1,1.2,0,0),(.5,1,1.1,0,0),(.85,1,1.1,0,0),(1,.8,.9,0,0)],24),
        mask(),
        oval((0,-79.4,1642.4),(2.6,6.6,2.6),16),
        oval((0,90.4,1669),(16,5,8),28)]
    solid=add(shell(VAULT),*parts)
    holes=[shell(ROOM),oval((0,46,1688),(49,42.6,35.4),40),
           sections([(1630,0,27,18,21),(1640,0,27,16.4,19),(1647,0,27,15.2,17.8),(1656,0,28,16,18.6),(1664,0,30,20,22)],32,4),
           # Mouth below its roof.
           loft([(z,arch(UPPER,d,-20)) for z,d in ((1612,-4.2),(1626,-4.6),(1631,-5.6),(1635.4,-8),(1638.2,-13.5))]),
           # The opening of the nose is a pear. Behind it lie two passages.
           tunnel([(-110,0,1650,12.2,9.),(-76,0,1650,11.8,8.8),(-60,0,1650,12.,8.),(-34,0,1652,10.5,8.),(-26,0,1652,9.,7.)]),
           tunnel([(-110,0,1658.6,8.8,11.4),(-80,0,1658,8.6,11.2),(-60,0,1662,8.,12.),(-42,0,1664,7.,10.)]),
           # Arc for the knuckles of the jaw.
           f'cyl(28.2,24,segs=96) | rot(0,90,0) | move({number(KNUCKLE[0])},{number(PIVOT[0])},{number(PIVOT[1])}) | intersect(box(40,40,60) | move(48,-21,1660))',
           f'cyl(28.2,24,segs=96) | rot(0,90,0) | move({number(-KNUCKLE[0])},{number(PIVOT[0])},{number(PIVOT[1])}) | intersect(box(40,40,60) | move(-48,-21,1660))']
    for s in (1,-1):
        def m(p):return mirror(p,s)
        holes+=[tunnel(ORBIT,s,40,.88),oval(m((30.4,-8,1691)),(17.6,20,18),32),
                beam(m((70,10.6,1662.6)),m((34,8,1662)),3.7,3.4,[(0,1.3,1.3,0,0),(.3,1,1,0,0),(1,1,1,0,0)],20)]
    septum=['box(1.8,42,34) | move(0,-55,1656)',*(oval(mirror((9.6,-56,1649),s),(3.2,15,3.6),20) for s in (1,-1))]
    return add(cut(solid,*holes),*septum)


def mandible():
    parts=[oval((0,-75.2,1591.6),(13.4,9.2,7.4),36),oval((0,-75.8,1598.4),(9,7.2,7.4),32),beam((-5.6,-75.6,1596.4),(5.6,-75.6,1596.4),10.2,4.9,[(0,1,1,0,0),(.5,1,1.02,0,0),(1,1,1,0,0)],28)]
    for s in (1,-1):
        def m(p):return mirror(p,s)
        path=smooth([m(p) for p in LOWER],4.)
        long=sum(sum((a-b)**2 for a,b in zip(p,q))**.5 for p,q in zip(path,path[1:]))
        def outline(d):
            """Thick below, thinner around the roots of the teeth."""
            t=d/long
            tall,low,wide=10.6+1.6*t,10.8+1.4*t,5.2+.7*t
            row=[]
            for i in range(28):
                a=2*pi*i/28
                u,v=power(cos(a),.8),power(sin(a),.8)
                row.append((wide*u*(1-.16*(v+1)/2),(tall if v>0 else low)*v))
            return row
        ledge=smooth([m(p) for p in LEDGE],4.)
        parts+=[bar(path,outline,s),oval(m((8.4,-75.,1589.6)),(6.4,5.8,5.),24),
                bar(ledge,lambda d:[((4.5+.03*d)*power(cos(2*pi*i/28),.7),6.*power(sin(2*pi*i/28),.7)) for i in range(28)],s),
                # The branch that rises behind the teeth, and its two horns with the notch between them.
                plate([(-6.4,1641),(-8.,1620),(-9.6,1610),(-14.,1603),(-21,1600.4),(-31,1599.8),(-38.4,1605),(-38.6,1618),(-36.6,1630),(-36.,1641)][::-1],37.,42.5,s),
                oval(m((40.6,-17,1606.4)),(3.2,12.,8.4),28),
                plate([(-3.4,1651),(-5.4,1636),(-24,1636),(-20,1643.4),(-10.8,1652.6)][::-1],38.,43.4,s),
                plate([(-17,1637),(-37,1637),(-36.2,1650),(-34.4,1658.6),(-32.4,1658.8),(-27,1650.6)][::-1],38.,42.8,s),
                axis(m((43.4,-8.4,1640)),m(KNUCKLE),3.6,6.,[(0,.95,1.05,0,0),(.45,1,.86,0,0),(.8,1.1,.74,0,0),(1,1.1,.7,0,0)],n=20),
                oval(m(KNUCKLE),(9.4,4.3,4.4),28,(0,0,s*8))]
    return add(*parts)


def tooth(row,x,y,along,across,height,roots,lean,turn):
    """Crown with cusps and its roots. `turn` lays it along the row, in degrees."""
    up=1 if row=='upper' else -1
    z=BITE[row]
    a,b=along/2,across/2
    table=[(.9,.62,.66),(1.6,.84,.86),(2.8,.96,.96),(4.6,1.,1.),(height-1.6,.9,.93),(height+.4,.8,.84),(height+2.6,.7,.74)]
    rings=[(up*d,[(a*k*power(cos(2*pi*i/28),.72),b*q*power(sin(2*pi*i/28),.72)) for i in range(28)]) for d,k,q in table]
    parts=[loft(rings if up>0 else rings[::-1])]
    spots=[(0,.46),(0,-.46)] if along<8 else [(i*.44,j*.46) for i in (1,-1) for j in (1,-1)]
    parts+=[oval((u*a*(1. if along>8 else 0),v*b,up*2.1),((a*.44 if along>8 else a*.72),b*.4,2.1),16) for u,v in spots]
    feet={1:[(0,0)],2:[(.44,0),(-.44,0)],3:[(.36,-.3),(-.36,-.3),(0,.4)]}[roots]
    parts+=[axis((u*a,v*b,up*(height-1.)),(u*a*1.15,v*b*1.1+lean,up*(height+12.)),(a*.74 if roots==1 else a*.42),(b*.72 if roots<3 else b*.4),
                 [(0,1,1,0,0),(.3,.94,.94,0,0),(.7,.66,.66,0,0),(.94,.34,.34,0,0),(1,.14,.14,0,0)],n=16) for u,v in feet]
    return add(*parts)+f' | rot(0,0,{number(turn)}) | move'+triple((x,y,z))


def front_tooth(row,s,i):
    """The crown that the portrait shows, with a root behind it."""
    # A root that starts .03 mm lower meets some crowns in points that rounding to micrometres puts together.
    x=(4.2,11.4,16.8)[i] if row=='upper' else (2.8,8.4,13.9)[i]
    if row=='upper':
        y=(-84.1,-81.4,-77.6)[i]
        root=((x*s*.99,y+3.2,1623.43),(x*s*.92,y+8.6,(1639,1638.4,1642)[i]),(2.7,2.2,2.5)[i])
    else:
        y=(-79.,-77.,-73.6)[i]
        root=((x*s,y+1.,1609.43),(x*s*.96,y+3.6,(1596,1595.6,1594)[i]),(1.8,1.9,2.2)[i])
    a,b,wide=root
    return add(crown(row=='upper',s,i),axis(a,b,wide,2.2,[(0,.9,.9,0,0),(.12,1,1,0,0),(.5,.86,.86,0,0),(.85,.5,.5,0,0),(1,.16,.16,0,0)],n=16))


def skull(cat):
    cat.pair(None,'skull')
    cat.add('cranium','skull without the lower jaw','bone',cranium(),103,('skull',),skin=(2.15,None,(5.,3.,40)))
    cat.add('mandible','lower jaw','bone',mandible(),104,('skull','jaw_joint'),skin=(1.3,None,(5.,2.2,44)))
    for side,s in (('L',1),('R',-1)):
        for row,joint in (('upper',103),('lower',104)):
            cat.pair(side,'teeth')
            for i,name in enumerate(FRONT):
                cat.add(f'{row}_{name}'.replace(' ','_'),f'{row} {name}','tooth',front_tooth(row,s,i),joint,('teeth',))
            turns=(38,24,14,8)
            for (name,x,y,along,across,height,roots,lean),turn in zip(BACK[row],turns):
                # The crown is drawn with its length along X, and the row runs backwards.
                cat.add(f'{row}_{name}'.replace(' ','_'),f'{row} {name}','tooth',
                        tooth(row,s*x,y,along,across,height,roots,lean,s*(90-turn)),joint,('teeth',))
