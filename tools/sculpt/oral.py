"""Paired labial margins turning posteriorly into the oral vestibule.

The two lips close to a narrow slit in rest pose. Their inner surfaces
remain distinct and the section closes behind the visible margins.
The portrait continues the same section around both anterior arches.
"""
from math import hypot
from .engine import bell,between,insert_sheet,mix,profile


def lip_line(x):
    r=hypot(x,1.32)
    return (1618.73+.75*bell(r,9.4,6.3)-.44*bell(x,.5,4.74)
            -.00138*r*r+.018*x+.61*bell(x,17.1,7.3)-.31*bell(x,-15.,6.7))


# Each station along a meridian gives depth behind the roll and height
# above the fissure in millimetres. At the back the chart turns twice.
SECTION=(
    (-7.4,1.4,-7.3),(-5.8,.5,-5.1),(-4.6,.03,-3.42),
    (-3.6,0.,-1.89),(-2.9,.31,-.92),(-2.36,1.23,-.24),
    (-1.87,3.12,.08),(-1.45,6.13,-.43),(-1.12,9.41,-.52),
    (-.76,13.56,-1.11),(-.36,16.8,-2.02),(0.,18.4,0.),
    (.36,16.94,2.14),(.74,13.28,1.28),(1.11,9.64,.48),
    (1.46,6.92,.11),(1.83,4.59,.13),(2.31,2.21,.51),
    (2.76,.86,.71),(3.32,.12,1.54),(4.13,0.,2.74),
    (5.72,1.16,5.08),(7.4,2.43,7.31))


# Height rises behind the lip seal, turns at the sulcus and descends to
# the back of the recess. These extra meridional knots are for close-ups.
VESTIBULE=(
    SECTION[6],(-1.62,5.4,-.23),(-1.45,7.9,-.47),
    (-1.29,10.35,-2.4),(-1.05,11.6,-9.8),(-.9,13.4,-13.4),
    (-.75,16.1,-14.1),(-.54,22.2,-13.8),(-.36,27.7,-12.7),
    (-.18,31.4,-8.4),(0.,32.2,-1.6),(.18,31.6,5.6),
    (.36,28.3,9.7),(.54,21.5,11.3),(.75,14.7,11.6),
    (.9,10.9,10.7),(1.05,9.4,7.9),(1.29,7.82,2.4),
    (1.46,6.92,.09),(1.62,5.86,-.07),SECTION[16])


def attach(studio,solid,n,zs,*,lining,close_up=False):
    if len(solid.points)!=n*len(zs):raise ValueError('unexpected oral grid')
    rows=[i for i,z in enumerate(zs) if 1609<z<1628]
    span=n//8
    cols=range(n//2-span,n//2+span+1)
    mid=min(rows,key=lambda i:abs(zs[i]-1618.75))
    anchors={}
    for j in cols:
        x=solid.points[mid*n+j][0]
        z=lip_line(x)
        def depth(offset):
            k=min(rows,key=lambda i:abs(zs[i]-z-offset))
            return solid.points[k*n+j][1]
        anchors[j]=x,z,depth(-2.5),depth(2.4)
    design=[]
    recess={}
    for i in rows:
        q=zs[i]-zs[mid]
        interior=close_up and -1.87<q<1.83
        depth,lip=profile(SECTION,q)
        inner,lining_z=profile(VESTIBULE,q) if interior else (depth,lip)
        for j in cols:
            k=i*n+j
            p=solid.points[k]
            x,z,low,high=anchors[j]
            r=abs(x)
            # Let the reflected inner wall become a monotone arc before
            # the port narrows at either commissure. The surrounding loft
            # changes height relative to the asymmetric line of the lips.
            w=between(r,28.4,19.3)*between(abs(q),7.8,4.1)
            fold=between(r,22.35,19.2)
            h=lip+(lining_z-lip)*fold
            behind=depth+(inner-depth)*fold
            turn=between(r,23.7,19.7)
            # Close the fissure laterally before blending to the outer
            # meridian. A full-height return leaves pinholes at both ends.
            margin=.84-.63*bell(r,23.8,3.1)*between(abs(q),5.4,2.)
            height=h*turn+margin*q*(1.-turn)
            # Use a shared depth datum at the seal. The projected peaks
            # of the upper and lower rolls lie at different depths.
            y=low+(high-low)*(.5+.5*between(abs(q),1.95,3.69)*(1 if q>0 else -1))
            y+=behind*(1.-.94*between(r,19.8,24.3))
            if w:
                # A point on the inner roof has different attachment from
                # a nearby point on the mobile lip. Preserve its chart.
                arch=between(q,.28,-.25)
                aperture=max(0.,1.-(r/25.8)**2)**.72
                corner=.53*between(q,8.,-8.)
                roll=corner+(.69*between(q,1.,-1.)-corner)*aperture
                blend=between(abs(q),1.81,.98) if close_up else 0.
                weight=between(r,22.35,14.5)*between(abs(q),8.1,2.7)
                lining[k]=(roll+(arch-roll)*blend,max(weight,fold*blend))
            design.append(mix(p,(x,y,z+height),w))
            amount=w*between(behind,1.48,6.4)*between(r,22.6,18.2)
            if amount>.001:recess[k]=amount
    insert_sheet(studio,'oral_folds','vestibule',solid,rows,cols,n,design)
    return recess


def mandible(p,base):
    """Let the lower roll follow the jaw and keep the central upper lip still."""
    x,y,z=p
    if abs(x)>37 or y>-48 or not 1592<z<1629:return base
    d=z-lip_line(x)
    spread=.17+1.84*between(y,-87.,-72.)
    # The middle separates into two mobile margins. Through the corners
    # these become one continuous sheet pulling on the surrounding cheek.
    roll=.69*between(d,spread,-spread)
    corner=.56*between(d,9.,-9.)
    opening=max(0.,1.-(x/25.3)**2)**.83*between(abs(x),24.1,18.5)
    lower=corner+(roll-corner)*opening
    w=between(abs(x),37.,16.)*between(y,-48.,-73.)
    w*=between(z,1592.,1608.)*between(z,1629.,1621.)
    return base+(lower-base)*w
